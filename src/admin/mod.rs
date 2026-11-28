//! wp-admin entry: admin.php's bootstrap checks, auth_redirect() and the
//! authenticated screens that are ported (wp-admin/admin.php,
//! admin-header.php, menu.php, menu-header.php, admin-footer.php).
mod about;
mod ajax;
pub(crate) mod ajax_tax_media_hooks;
mod anonymous;
mod authorize_application;
mod block_editor_settings;
mod boot_pages;
mod comment;
mod comment_ajax;
mod comments_bulk;
mod comments_list;
pub(crate) mod cron;
pub(crate) mod cross_origin;
pub(crate) mod custom_background;
pub(crate) mod custom_header;
pub(crate) mod customize;
mod customize_ajax;
pub(crate) mod customize_image;
mod dashboard;
pub(crate) mod dashboard_screen_api;
mod edit;
mod edit_form_attachment;
pub(crate) mod edit_form_blocks;
mod editor;
mod export;
pub(crate) mod file_helpers;
pub(crate) mod file_ops;
pub(crate) mod file_upload_upgrader;
pub(crate) mod filesystem_direct;
pub(crate) mod filesystem_remote;
mod general;
mod iframe_assets;
pub(crate) mod image_edit;
mod importers;
pub(crate) mod links;
mod list_table;
pub(crate) mod list_table_api;
pub(crate) mod list_table_subclasses_api;
pub(crate) mod media;
pub(crate) mod media_ajax;
mod media_enqueue;
pub(crate) mod media_helpers;
pub(crate) mod media_hooks_widgets;
mod media_list;
pub(crate) mod media_list_table;
pub(crate) mod media_ops;
mod media_upload;
mod menu;
pub(crate) mod meta_boxes_tax_media;
mod misc;
pub(crate) mod misc_rewrite;
pub(crate) mod nav_menu_api;
mod nav_menus;
pub(crate) mod options;
pub(crate) mod page;
mod permalink;
mod permalink_template;
pub(crate) mod plugin_api;
mod plugin_install;
mod plugins;
pub(crate) mod post_ajax;
pub(crate) mod posts_list_table_api;
mod pre_admin;
mod privacy;
mod privacy_export;
mod privacy_requests;
pub(crate) mod profile;
mod revision;
mod routes;
pub(crate) mod screen;
mod screen_ajax;
pub(crate) mod screen_post_api;
mod screens;
mod settings;
mod site_editor;
mod site_health;
pub(crate) mod site_icon;
pub(crate) mod taxonomy_media_helpers;
pub(crate) mod template_misc_api;
pub(crate) mod terms;
pub(crate) mod terms_list_table;
mod text_diff;
pub(crate) mod theme_api;
mod theme_editor;
mod theme_install;
pub(crate) mod theme_switch;
pub(crate) mod themes;
pub(crate) mod upgrader_skins_api;
pub(crate) mod upgrader_skins_extra_api;
pub(crate) use themes::human_time_diff;
mod update;
mod update_core;
pub(crate) mod upload;
pub(crate) mod user_edit;
mod users;
pub(crate) mod utility_ajax;
mod widgets_menus_ajax;
mod widgets_screen;
mod wxr_import;

use crate::Ctx;
use wprs_feeds::Response;
use wprs_hooks::HookContext;
use wprs_php::Value;

pub use site_health::async_test as site_health_test;
pub use site_health::directory_sizes as site_health_sizes;
pub use site_health::wp_cron_scheduled_check as site_health_scheduled_check;
pub use theme_switch::check_theme_switched;
pub(crate) use themes::INSTALLED_CLASSIC_THEMES;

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

pub fn serve(ctx: &mut Ctx, path: &str, query: &str) -> Result<Option<Response>> {
    if let Some(response) = pre_admin::serve(ctx, path, query)? {
        return Ok(Some(response));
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
    if let Some(response) = utility_ajax::serve(ctx, query)? {
        return Ok(response);
    }
    if let Some(response) = comment_ajax::serve(ctx, query)? {
        return Ok(response);
    }
    if let Some(response) = post_ajax::serve(ctx, query)? {
        return Ok(response);
    }
    if let Some(response) = widgets_menus_ajax::serve(ctx, query)? {
        return Ok(response);
    }
    if let Some(response) = media_ajax::serve(ctx, query)? {
        return Ok(response);
    }
    if let Some(response) = image_edit::serve(ctx, query)? {
        return Ok(response);
    }
    if let Some(response) = customize_ajax::serve(ctx, query)? {
        return Ok(response);
    }
    terms::ajax(ctx, query)
}
