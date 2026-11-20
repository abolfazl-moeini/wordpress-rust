//! wp-admin entry: admin.php's bootstrap checks, auth_redirect() and the
//! authenticated screens that are ported (wp-admin/admin.php,
//! admin-header.php, menu.php, menu-header.php, admin-footer.php).
mod about;
mod ajax;
mod anonymous;
mod block_editor_settings;
mod comment;
mod comments_bulk;
mod comments_list;
mod cron;
mod cross_origin;
mod dashboard;
mod edit;
mod edit_form_attachment;
mod edit_form_blocks;
mod editor;
mod export;
mod iframe_assets;
mod importers;
mod list_table;
mod media;
mod media_ajax;
mod media_enqueue;
mod media_list;
mod menu;
mod misc;
mod nav_menus;
mod options;
mod page;
mod permalink;
mod permalink_template;
mod plugin_install;
mod plugins;
mod privacy;
mod privacy_export;
mod privacy_requests;
mod profile;
mod revision;
mod routes;
mod screen_ajax;
mod screens;
mod settings;
mod site_editor;
mod site_health;
mod terms;
mod text_diff;
mod theme_editor;
mod theme_install;
pub(crate) mod theme_switch;
mod themes;
mod update;
mod update_core;
mod upload;
mod user_edit;
mod users;
mod widgets_screen;

use crate::Ctx;
use wprs_feeds::Response;
use wprs_hooks::HookContext;
use wprs_php::Value;

pub use site_health::async_test as site_health_test;
pub use site_health::directory_sizes as site_health_sizes;
pub use theme_switch::check_theme_switched;

pub(crate) type Result<T> = std::result::Result<T, String>;

pub(crate) fn unsupported<T>(part: &str) -> Result<T> {
    Err(format!("wp-admin behavior is not implemented: {part}"))
}

pub(crate) fn text(value: &[u8]) -> Value {
    Value::String(value.to_vec())
}

pub(crate) fn require_unhooked(ctx: &mut Ctx, hook: &str) -> Result<()> {
    // default-filters.php's list_cats wptexturize is applied by the screens
    // that print category names; only other callbacks refuse.
    if hook == "list_cats"
        && ctx.hooks().callback_count(hook) == 1
        && ctx
            .hooks()
            .has(hook, Some("wptexturize"), Some(10))
            .to_bool()
    {
        return Ok(());
    }
    if ctx.hooks().has(hook, None, None).to_bool() {
        return unsupported(&format!("{hook} callbacks"));
    }
    Ok(())
}

/// wp-admin/admin-ajax.php POST requests without auth cookies.
pub fn ajax_logged_out_post(ctx: &mut Ctx, query: &str) -> Result<Response> {
    ajax::serve(ctx, query)
}

/// wp-admin files that exit at once unless included (no ABSPATH).
const GUARDED_INCLUDES: [&str; 17] = [
    "/wp-admin/admin-footer.php",
    "/wp-admin/admin-functions.php",
    "/wp-admin/admin-header.php",
    "/wp-admin/custom-background.php",
    "/wp-admin/custom-header.php",
    "/wp-admin/edit-form-advanced.php",
    "/wp-admin/edit-form-blocks.php",
    "/wp-admin/edit-form-comment.php",
    "/wp-admin/edit-link-form.php",
    "/wp-admin/edit-tag-form.php",
    "/wp-admin/link-parse-opml.php",
    "/wp-admin/menu-header.php",
    "/wp-admin/menu.php",
    "/wp-admin/options-head.php",
    "/wp-admin/site-health-info.php",
    "/wp-admin/widgets-form-blocks.php",
    "/wp-admin/widgets-form.php",
];

pub fn serve(ctx: &mut Ctx, path: &str, query: &str) -> Result<Option<Response>> {
    // Include files that start with `if ( ! defined( 'ABSPATH' ) ) exit;`:
    // requested directly, nothing has defined ABSPATH, so PHP answers an
    // empty page with its default content type.
    if GUARDED_INCLUDES.contains(&path) {
        return Ok(Some(Response {
            status: 200,
            headers: vec![("Content-Type".into(), "text/html; charset=UTF-8".into())],
            body: Vec::new(),
        }));
    }
    // install-helper.php loads wp-load.php and only defines functions.
    if path == "/wp-admin/install-helper.php" {
        return Ok(Some(Response {
            status: 200,
            headers: vec![("Content-Type".into(), "text/html; charset=UTF-8".into())],
            body: Vec::new(),
        }));
    }
    // upgrade-functions.php calls _deprecated_file() before anything loads
    // WordPress: PHP's fatal error, as the reference's PHP prints it.
    if path == "/wp-admin/upgrade-functions.php" {
        let root = crate::login::INSTALL_ROOT
            .get()
            .and_then(|r| r.to_str().map(str::to_string))
            .ok_or("no install root")?;
        let file = format!("{root}/wp-admin/upgrade-functions.php");
        let body = format!(
            "<br />\n<b>Fatal error</b>:  Uncaught Error: Call to undefined function _deprecated_file() in {file}:11\nStack trace:\n#0 {{main}}\n  thrown in <b>{file}</b> on line <b>11</b><br />\n"
        );
        return Ok(Some(Response {
            status: 200,
            headers: vec![("Content-Type".into(), "text/html; charset=UTF-8".into())],
            body: body.into_bytes(),
        }));
    }
    // moderation.php loads wp-load.php only: no admin bootstrap.
    if path == "/wp-admin/moderation.php" && matches!(ctx.method.as_str(), "GET" | "POST") {
        return misc::moderation(ctx).map(Some);
    }
    // upgrade.php: wp-load.php only.
    if path == "/wp-admin/upgrade.php" && ctx.method == "GET" {
        return misc::upgrade(ctx, query).map(Some);
    }
    // admin-post.php: wp-load.php and admin_init, no auth_redirect().
    if path == "/wp-admin/admin-post.php" && matches!(ctx.method.as_str(), "GET" | "POST") {
        return misc::admin_post(ctx, query).map(Some);
    }
    let Some(screen) = routes::find(path) else {
        return Ok(None);
    };
    // wp-settings.php: an active classic theme's functions.php,
    // after_setup_theme, init and wp_loaded run before admin.php.
    wprs_theme::classic::load_theme(ctx).map_err(|e| e.to_string())?;
    wprs_theme::classic::init(ctx).map_err(|e| e.to_string())?;
    if ctx.method != "GET" && !(ctx.method == "POST" && screen.post) {
        return Ok(None);
    }
    if let Some(constant) = ctx.unported_login_constant {
        return Err(format!("admin auth redirect with {constant}"));
    }
    // admin.php: nocache_headers(), then the database upgrade checks.
    if wprs_options::get(ctx, "db_upgraded", None)
        .map_err(|e| e.to_string())?
        .to_bool()
    {
        return unsupported("admin bootstrap after a database upgrade");
    }
    if ctx.hooks().has("nocache_headers", None, None).to_bool() {
        return unsupported("admin nocache_headers filter");
    }
    match wprs_options::get(ctx, "siteurl", None).map_err(|e| e.to_string())? {
        Value::String(url) if url.starts_with(b"http://") => (),
        _ => return unsupported("admin redirect for HTTPS or non-string site URLs"),
    };
    // auth_redirect(): wp_validate_auth_cookie( '', '' ) reads AUTH_COOKIE
    // over plain HTTP.
    require_unhooked(ctx, "secure_auth_redirect")?;
    require_unhooked(ctx, "auth_redirect_scheme")?;
    let Some(user_id) = auth_cookie_user(ctx)? else {
        return anonymous::redirect(ctx);
    };
    ctx.current_user = user_id;
    // blocks/post-excerpt.php: `if ( is_admin() )` adds
    // block_core_post_excerpt_excerpt_length (101) at PHP_INT_MAX.
    ctx.hooks().add(
        "excerpt_length",
        "block_core_post_excerpt_excerpt_length",
        i64::MAX,
        wprs_hooks::Callback {
            function: std::sync::Arc::new(|_: &mut Ctx, _: &[Value]| Value::Int(101)),
            accepted_args: 1,
        },
    );
    wprs_hooks::do_action(
        ctx,
        "auth_redirect",
        &[Value::Int(
            i64::try_from(user_id).map_err(|_| "user IDs past i64")?,
        )],
    );
    if page::user_option(ctx, user_id, "use_ssl")?.to_bool() {
        return unsupported("the use_ssl user option redirect");
    }
    (screen.handler)(ctx, screen.file, query).map(Some)
}

/// wp_validate_auth_cookie( '', '' ) in wp-admin over plain HTTP: the user
/// of a valid AUTH_COOKIE.
fn auth_cookie_user(ctx: &mut Ctx) -> Result<Option<u64>> {
    require_unhooked(ctx, "determine_current_user")?;
    let siteurl = page::option_bytes(ctx, "siteurl")?;
    let names = wprs_auth::cookie::CookieNames::new(&siteurl);
    let auth = ctx
        .cookies
        .iter()
        .find(|(n, _)| n == names.auth.as_bytes())
        .map(|(_, v)| v.clone())
        .filter(|v| !v.is_empty());
    match auth {
        Some(cookie) => wprs_auth::cookie::wp_validate_auth_cookie(ctx, &cookie, "auth", false)
            .map_err(|e| e.to_string()),
        None => Ok(None),
    }
}

/// wp-admin/admin-ajax.php for a request carrying an auth cookie.
pub fn ajax(ctx: &mut Ctx, query: &str) -> Result<Response> {
    // The heartbeat runs the whole admin-ajax.php flow in ajax.rs: it
    // authenticates with the logged-in cookie too, within the grace hour.
    if ajax::is_heartbeat(ctx, query) {
        return ajax::serve(ctx, query);
    }
    if wprs_options::get(ctx, "db_upgraded", None)
        .map_err(|e| e.to_string())?
        .to_bool()
    {
        return unsupported("admin-ajax.php after a database upgrade");
    }
    match wprs_options::get(ctx, "siteurl", None).map_err(|e| e.to_string())? {
        Value::String(url) if url.starts_with(b"http://") => (),
        _ => return unsupported("admin-ajax.php for HTTPS or non-string site URLs"),
    };
    let Some(user_id) = auth_cookie_user(ctx)? else {
        return unsupported("admin-ajax.php with an invalid auth cookie");
    };
    ctx.current_user = user_id;
    // The media actions (query-attachments, save-attachment); every other
    // action goes to the term actions.
    if let Some(response) = screen_ajax::serve(ctx, query)? {
        return Ok(response);
    }
    if let Some(response) = media_ajax::serve(ctx, query)? {
        return Ok(response);
    }
    terms::ajax(ctx, query)
}
