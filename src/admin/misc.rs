//! Small core wp-admin entry points: moderation.php's redirect,
//! press-this.php and the link manager screens without their plugins, and
//! revision.php's redirect for a request that names no revision.
use super::page::{self, esc_url, lossy, nonce};
use super::routes::Screen;
use super::{Result, require_unhooked, unsupported};
use crate::Ctx;
use wprs_feeds::Response;
use wprs_php::{Key, Value};

/// moderation.php: wp-load.php, then the redirect to the moderation queue.
pub(crate) fn moderation(ctx: &mut Ctx) -> Result<Response> {
    let charset = lossy(&page::option_bytes(ctx, "blog_charset")?);
    let location =
        crate::login::admin_url(ctx, "edit-comments.php?comment_status=moderated", "admin")?;
    crate::login::redirect(
        ctx,
        vec![(
            "Content-Type".into(),
            format!("text/html; charset={charset}"),
        )],
        location,
        302,
    )
}

/// The screens this module serves.
pub(crate) const SCREENS: &[Screen] = &[
    Screen::get("press-this.php", |ctx, _, query| press_this(ctx, query)),
    Screen::get("link-manager.php", |ctx, pagenow, _| {
        link_screen(ctx, pagenow)
    }),
    Screen::get("link-add.php", |ctx, pagenow, _| link_screen(ctx, pagenow)),
    Screen::get("link.php", |ctx, pagenow, _| link_screen(ctx, pagenow)),
    Screen::get("plugin-editor.php", |ctx, _, _| plugin_editor(ctx)),
];

/// press-this.php: wp_load_press_this() without the Press This plugin.
pub(crate) fn press_this(ctx: &mut Ctx, query: &str) -> Result<Response> {
    if !query.is_empty() {
        return unsupported("press-this.php with query arguments");
    }
    let admin = match super::screens::bootstrap(ctx, "press-this.php", "")? {
        Ok(admin) => admin,
        Err(denied) => return Ok(denied),
    };
    let mut admin = admin;
    if !admin.can(ctx, "edit_posts")? {
        return super::screens::die(
            ctx,
            &admin,
            "Sorry, you are not allowed to create posts as this user.",
            Some("You need a higher level of permission."),
            403,
        );
    }
    let message = if admin.can(ctx, "activate_plugins")? {
        let url = crate::login::admin_url(
            ctx,
            "update.php?action=install-plugin&plugin=press-this&from=press-this",
            "admin",
        )?;
        let url = format!(
            "{}&_wpnonce={}",
            lossy(&url),
            nonce(ctx, "install-plugin_press-this")?
        );
        let url = esc_url(ctx, url.as_bytes())?;
        format!(
            "The Press This plugin is required.<br /><a href=\"{url}\" class=\"install-now\" data-slug=\"press-this\" data-name=\"press-this\" aria-label=\"Install Now\">Install Now</a>"
        )
    } else {
        "Press This is not available. Please contact your site administrator.".into()
    };
    super::screens::die(ctx, &admin, &message, Some("Installation Required"), 200)
}

/// link-manager.php, link-add.php and link.php with the link manager off:
/// the menu denies them and wp_link_manager_disabled_message() answers.
pub(crate) fn link_screen(ctx: &mut Ctx, pagenow: &'static str) -> Result<Response> {
    if wprs_options::get(ctx, "link_manager_enabled", None)
        .map_err(|e| e.to_string())?
        .to_bool()
    {
        return unsupported("the link manager");
    }
    let denied = match super::screens::bootstrap(ctx, pagenow, "")? {
        // link.php is in no menu: the menu admits it, and link.php's own
        // capability and action checks are not ported.
        Ok(_) => return unsupported("link.php"),
        Err(denied) => denied,
    };
    // The core user_has_cap filters grant other capabilities; manage_links
    // comes from the roles alone.
    for hook in ["admin_page_access_denied", "map_meta_cap"] {
        require_unhooked(ctx, hook)?;
    }
    // current_user_can( 'manage_links' ) with link_manager_enabled forced on.
    let user = wprs_auth::capabilities::current_user(ctx).map_err(|e| e.to_string())?;
    let really = user
        .allcaps
        .get(&Key::from_bytes(b"manage_links".to_vec()))
        .is_some_and(Value::to_bool);
    let can = |ctx: &mut Ctx, cap: &str| -> Result<bool> {
        wprs_auth::capabilities::current_user_can(ctx, cap.as_bytes(), &[])
            .map_err(|e| e.to_string())
    };
    let message = if really && can(ctx, "install_plugins")? {
        let url = crate::login::admin_url(
            ctx,
            "update.php?action=install-plugin&plugin=link-manager",
            "admin",
        )?;
        let url = format!(
            "{}&_wpnonce={}",
            lossy(&url),
            nonce(ctx, "install-plugin_link-manager")?
        );
        let url = esc_url(ctx, url.as_bytes())?;
        format!(
            "If you are looking to use the link manager, please install the <a href=\"{url}\">Link Manager plugin</a>."
        )
    } else {
        "Sorry, you are not allowed to edit the links for this site.".into()
    };
    let mut response = denied;
    let body = lossy(&response.body).replace(
        "<div class=\"wp-die-message\">Sorry, you are not allowed to access this page.</div>",
        &format!("<div class=\"wp-die-message\">{message}</div>"),
    );
    response.body = body.into_bytes();
    response.status = 500;
    Ok(response)
}

/// admin-post.php for a logged-in user with no admin_post handlers
/// registered: an empty answer without an action, wp_die( '', 400 ) for any
/// named one.
pub(crate) fn admin_post(ctx: &mut Ctx, query: &str) -> Result<Response> {
    let request = super::options::Request::parse(ctx, query)?;
    if let Some(constant) = ctx.unported_login_constant {
        return Err(format!("admin-post.php with {constant}"));
    }
    if wprs_options::get(ctx, "db_upgraded", None)
        .map_err(|e| e.to_string())?
        .to_bool()
    {
        return unsupported("admin-post.php after a database upgrade");
    }
    for hook in [
        "nocache_headers",
        "admin_init",
        "allowed_http_origin",
        "wp_die_handler",
    ] {
        require_unhooked(ctx, hook)?;
    }
    if ctx.http_origin.as_ref().is_some_and(|o| !o.is_empty()) {
        return unsupported("admin-post.php with an Origin header");
    }
    // is_user_logged_in(): the auth cookie under WP_ADMIN.
    let Some(user) = super::auth_cookie_user(ctx)? else {
        return unsupported("logged-out admin-post.php requests");
    };
    ctx.current_user = user;
    super::screens::admin_init_events(ctx)?;
    let action = match request.request_value_slashed("action") {
        None => Vec::new(),
        Some(Value::String(a)) => super::options::unslash(&a),
        Some(_) => return unsupported("array admin-post.php actions"),
    };
    // sanitize_text_field() of plain action names.
    if !action
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return unsupported("admin-post.php actions outside plain names");
    }
    let empty = action.is_empty() || action == b"0";
    let hook = if empty {
        "admin_post".to_string()
    } else {
        format!("admin_post_{}", lossy(&action))
    };
    require_unhooked(ctx, &hook)?;
    let charset = lossy(&page::option_bytes(ctx, "blog_charset")?);
    if empty {
        return Ok(Response {
            status: 200,
            headers: vec![
                (
                    "Content-Type".into(),
                    format!("text/html; charset={charset}"),
                ),
                ("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()),
                (
                    "Cache-Control".into(),
                    "no-cache, must-revalidate, max-age=0, no-store, private".into(),
                ),
            ],
            body: Vec::new(),
        });
    }
    let mut response = super::screens::access_denied(ctx)?;
    let body = lossy(&response.body).replace(
        "<div class=\"wp-die-message\">Sorry, you are not allowed to access this page.</div>",
        "<div class=\"wp-die-message\"></div>",
    );
    response.body = body.into_bytes();
    response.status = 400;
    Ok(response)
}

/// upgrade.php with the database at the pinned version: "No Update
/// Required".
pub(crate) fn upgrade(ctx: &mut Ctx, query: &str) -> Result<Response> {
    let get = wprs_php::functions::parse_str(query.as_bytes()).ok_or("unparseable query")?;
    if get
        .iter()
        .any(|(key, _)| !matches!(key, Key::String(k) if k == b"step"))
        || matches!(get.get(&Key::from_bytes(b"step".to_vec())), Some(Value::String(s)) if s == b"upgrade_db")
    {
        return unsupported("upgrade.php database upgrades");
    }
    let db_version = page::option(ctx, "db_version")?.to_int();
    if db_version != 61833 {
        return unsupported("upgrade.php with an older database");
    }
    for hook in [
        "nocache_headers",
        "style_loader_src",
        "style_loader_tag",
        "print_styles_array",
        "language_attributes",
    ] {
        require_unhooked(ctx, hook)?;
    }
    // delete_site_transient( 'update_core' ) under WP_INSTALLING clears the
    // object cache only.
    let home = lossy(&page::option_bytes(ctx, "home")?);
    if home
        .bytes()
        .any(|b| matches!(b, b'"' | b'<' | b'>' | b'&' | b'\''))
    {
        return unsupported("home URLs needing escapes");
    }
    let charset = lossy(&page::option_bytes(ctx, "blog_charset")?);
    let html_type = lossy(&page::option_bytes(ctx, "html_type")?);
    let body = super::dashboard::fill(ctx, include_str!("templates/upgrade.html"))?;
    Ok(Response {
        status: 200,
        headers: vec![
            (
                "Content-Type".into(),
                format!("{html_type}; charset={charset}"),
            ),
            ("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()),
            (
                "Cache-Control".into(),
                "no-cache, must-revalidate, max-age=0, no-store, private".into(),
            ),
        ],
        body: body.into_bytes(),
    })
}

/// plugin-editor.php with no plugins installed (docs/DEVIATIONS.md, "No PHP
/// plugins are installed"): the "no plugins" notice.
pub(crate) fn plugin_editor(ctx: &mut Ctx) -> Result<Response> {
    let mut admin = match super::screens::bootstrap(ctx, "plugin-editor.php", "")? {
        Ok(admin) => admin,
        Err(denied) => return Ok(denied),
    };
    if !admin.can(ctx, "edit_plugins")? {
        return super::screens::die(
            ctx,
            &admin,
            "Sorry, you are not allowed to edit plugins for this site.",
            None,
            500,
        );
    }
    if super::page::option(ctx, "active_plugins")?.to_bool() {
        return unsupported("active plugins");
    }
    for hook in [
        "wp_admin_notice",
        "wp_admin_notice_args",
        "wp_admin_notice_markup",
    ] {
        require_unhooked(ctx, hook)?;
    }
    admin.title = "Edit Plugins".into();
    admin.parent_file = "plugins.php".into();
    let menu_html = super::menu::output(ctx, &mut admin)?;
    let mut body = page::header(ctx, &mut admin, &menu_html)?;
    body.extend(b"\t<div class=\"wrap\">\n\t\t<h1>Edit Plugins</h1>\n\t\t<div id=\"message\" class=\"notice error\"><p>No plugins are currently available.</p></div>\t</div>\n\t");
    body.extend(page::footer(ctx, &mut admin)?);
    let headers = page::response_headers(ctx, &admin)?;
    Ok(Response {
        status: 200,
        headers,
        body,
    })
}
