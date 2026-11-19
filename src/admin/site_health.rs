//! wp-admin/site-health.php (Status tab) with WP_Site_Health's direct tests
//! and its `SiteHealth` script data.
//!
//! Tests about the PHP runtime report wprs facts (docs/DEVIATIONS.md, "Site
//! Health reports wprs runtime facts"); the harness compares those results by
//! structure and status (NORMALISE.md). wprs answers its own loopback
//! requests in-process ("Site Health loopback requests").
use super::options::Request;
use super::page::{self, Admin, esc_url, lossy, nonce, option};
use super::{Result, require_unhooked, unsupported};
use crate::Ctx;
use serde_json::{Map, Value as Json};
use wprs_feeds::Response;
use wprs_php::{Key, Value};
use wprs_query::QueryContext as _;

const HEADER: &str = include_str!("templates/site_health_header.html");
const STATUS: &str = include_str!("templates/site_health_status.html");

const DEFAULT_THEMES: [&str; 17] = [
    "classic",
    "default",
    "twentyten",
    "twentyeleven",
    "twentytwelve",
    "twentythirteen",
    "twentyfourteen",
    "twentyfifteen",
    "twentysixteen",
    "twentyseventeen",
    "twentynineteen",
    "twentytwenty",
    "twentytwentyone",
    "twentytwentytwo",
    "twentytwentythree",
    "twentytwentyfour",
    "twentytwentyfive",
];

/// One test result in WP_Site_Health's array shape.
fn result(
    test: &str,
    label: &str,
    status: &str,
    badge: &str,
    description: String,
    actions: Option<String>,
) -> Json {
    let mut m = Map::new();
    m.insert("label".into(), Json::String(label.into()));
    m.insert("status".into(), Json::String(status.into()));
    let mut b = Map::new();
    b.insert("label".into(), Json::String(badge.into()));
    b.insert("color".into(), Json::String("blue".into()));
    m.insert("badge".into(), Json::Object(b));
    m.insert("description".into(), Json::String(description));
    if let Some(actions) = actions {
        m.insert("actions".into(), Json::String(actions));
    }
    m.insert("test".into(), Json::String(test.into()));
    Json::Object(m)
}

fn set(r: &mut Json, key: &str, value: &str) {
    if let Json::Object(m) = r {
        m.insert(key.into(), Json::String(value.into()));
    }
}

fn append(r: &mut Json, key: &str, value: &str) {
    if let Json::Object(m) = r
        && let Some(Json::String(s)) = m.get_mut(key)
    {
        s.push_str(value);
    }
}

fn admin_link(ctx: &mut Ctx, path: &str) -> Result<String> {
    let url = crate::login::admin_url(ctx, path, "admin")?;
    esc_url(ctx, &url)
}

fn external(url: &str, text: &str) -> String {
    format!(
        "<p><a href=\"{url}\" target=\"_blank\">{text}<span class=\"screen-reader-text\"> (opens in a new tab)</span><span aria-hidden=\"true\" class=\"dashicons dashicons-external\"></span></a></p>"
    )
}

/// WP_Site_Health::maybe_create_scheduled_event().
pub(crate) fn maybe_create_scheduled_event(ctx: &mut Ctx) -> Result<()> {
    if super::cron::next_scheduled(ctx, "wp_site_health_scheduled_check")?.is_none() {
        super::cron::schedule_event_at(ctx, 86_400, "weekly", "wp_site_health_scheduled_check")?;
    }
    Ok(())
}

/// wp_get_environment_type() without WP_ENVIRONMENT_TYPE: production.
fn require_production() -> Result<()> {
    if std::env::var_os("WP_ENVIRONMENT_TYPE").is_some() {
        return unsupported("WP_ENVIRONMENT_TYPE from the environment");
    }
    Ok(())
}

fn transient_property(ctx: &mut Ctx, name: &str, property: &str) -> Result<Option<Value>> {
    let value = wprs_options::site_transients::get(ctx, name).map_err(|e| e.to_string())?;
    Ok(super::themes::stored_object(&value).and_then(|(_, p)| {
        p.get(&Key::from_bytes(property.as_bytes().to_vec()))
            .cloned()
    }))
}

fn wordpress_version(ctx: &mut Ctx) -> Result<Json> {
    let mut r = result(
        "wordpress_version",
        "",
        "",
        "Performance",
        String::new(),
        Some(String::new()),
    );
    // get_core_updates(): the stored offers, of which wprs stores none.
    match transient_property(ctx, "update_core", "updates")? {
        Some(Value::Array(a)) if a.is_empty() => {}
        Some(Value::Array(_)) => return unsupported("stored core update offers"),
        _ => {
            set(&mut r, "status", "recommended");
            set(&mut r, "label", "WordPress version 7.1.4");
            set(
                &mut r,
                "description",
                "<p>Unable to check if any new versions of WordPress are available.</p>",
            );
            let url = admin_link(ctx, "update-core.php?force-check=1")?;
            set(
                &mut r,
                "actions",
                &format!("<a href=\"{url}\">Check for updates manually</a>"),
            );
        }
    }
    Ok(r)
}

fn plugin_version(ctx: &mut Ctx) -> Result<Json> {
    // No plugins are installed (docs/DEVIATIONS.md, "No PHP plugins are
    // installed"); an active plugin cannot run.
    if option(ctx, "active_plugins")?.to_bool() {
        return unsupported("active plugins");
    }
    let manage = admin_link(ctx, "plugins.php")?;
    Ok(result(
        "plugin_version",
        "Your plugins are all up to date",
        "good",
        "Security",
        "<p>Plugins extend your site&#8217;s functionality with things like contact forms, ecommerce and much more. That means they have deep access to your site, so it&#8217;s vital to keep them up to date.</p><p>Your site does not have any active plugins.</p>".into(),
        Some(format!("<p><a href=\"{manage}\">Manage your plugins</a></p>")),
    ))
}

fn theme_version(ctx: &mut Ctx) -> Result<Json> {
    if transient_property(ctx, "update_themes", "response")?.is_some_and(|r| r.to_bool()) {
        return unsupported("stored theme update offers");
    }
    let manage = admin_link(ctx, "themes.php")?;
    let mut r = result(
        "theme_version",
        "Your themes are all up to date",
        "good",
        "Security",
        "<p>Themes add your site&#8217;s look and feel. It&#8217;s important to keep them up to date, to stay consistent with your brand and keep your site secure.</p>".into(),
        Some(format!("<p><a href=\"{manage}\">Manage your themes</a></p>")),
    );
    let themes = super::themes::installed(ctx)?;
    let name = |slug: &str| {
        themes
            .iter()
            .find(|t| t.stylesheet == slug)
            .map(|t| wprs_theme::theme_info::file_header(t, "Name"))
    };
    let stylesheet = lossy(&page::option_bytes(ctx, "stylesheet")?);
    let template = lossy(&page::option_bytes(ctx, "template")?);
    let Some(active_name) = name(&stylesheet) else {
        return unsupported("a missing active theme");
    };
    let child = stylesheet != template;
    let default = if name("twentytwentyfive").is_some() {
        Some("twentytwentyfive")
    } else {
        DEFAULT_THEMES
            .iter()
            .rev()
            .copied()
            .find(|s| name(s).is_some())
    };
    let using_default = default.is_some_and(|d| stylesheet == d || (child && template == d));
    let total = themes.len();
    let mut allowed = 1;
    if child {
        allowed += 1;
    }
    if default.is_some() && !using_default {
        allowed += 1;
    }
    let inactive = total.saturating_sub(allowed);
    let count = match total {
        1 => "<p>Your site has 1 installed theme, and it is up to date.</p>".to_string(),
        0 => "<p>Your site does not have any installed themes.</p>".to_string(),
        n => format!("<p>Your site has {n} installed themes, and they are all up to date.</p>"),
    };
    append(&mut r, "description", &count);
    if total > allowed {
        set(&mut r, "status", "recommended");
        set(&mut r, "label", "You should remove inactive themes");
        let default_name = default
            .and_then(name)
            .unwrap_or_else(|| "twentytwentyfive".into());
        let themes_word = if inactive == 1 { "theme" } else { "themes" };
        let text = if child {
            let parent = name(&template).unwrap_or_default();
            if using_default {
                format!(
                    "<p>Your site has {inactive} inactive {themes_word}. To enhance your site&#8217;s security, you should consider removing any themes you are not using. You should keep your active theme, {active_name}, and {parent}, its parent theme.</p>"
                )
            } else {
                format!(
                    "<p>Your site has {inactive} inactive {themes_word}. To enhance your site&#8217;s security, you should consider removing any themes you are not using. You should keep {default_name}, the default WordPress theme, {active_name}, your active theme, and {parent}, its parent theme.</p>"
                )
            }
        } else if using_default {
            format!(
                "<p>Your site has {inactive} inactive {themes_word}, other than {active_name}, your active theme. You should consider removing any unused themes to enhance your site&#8217;s security.</p>"
            )
        } else {
            format!(
                "<p>Your site has {inactive} inactive {themes_word}, other than {default_name}, the default WordPress theme, and {active_name}, your active theme. You should consider removing any unused themes to enhance your site&#8217;s security.</p>"
            )
        };
        append(&mut r, "description", &text);
    }
    if default.is_none() {
        set(&mut r, "status", "recommended");
        set(&mut r, "label", "Have a default theme available");
        append(
            &mut r,
            "description",
            "<p>Your site does not have any default theme. Default themes are used by WordPress automatically if anything is wrong with your chosen theme.</p>",
        );
    }
    Ok(r)
}

/// version_compare( $a, $b, '<=' ) for dotted numeric versions.
fn version_le(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<i64> {
        v.split(['.', '-', '+'])
            .map_while(|p| {
                p.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .ok()
            })
            .collect()
    };
    let (a, b) = (parts(a), parts(b));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(-1),
            b.get(i).copied().unwrap_or(-1),
        );
        if x != y {
            return x < y;
        }
    }
    true
}

fn sql_server(ctx: &mut Ctx) -> Result<Json> {
    let version = lossy(
        &ctx.query_column("SELECT VERSION()")
            .map_err(|e| e.to_string())?
            .into_iter()
            .next()
            .unwrap_or_default(),
    );
    let mariadb = version.to_ascii_lowercase().contains("mariadb");
    let recommended = if mariadb { "10.11" } else { "8.0" };
    let product = if mariadb { "MariaDB" } else { "MySQL" };
    let mut r = result(
        "sql_server",
        "SQL server is up to date",
        "good",
        "Performance",
        "<p>The SQL server is a required piece of software for the database WordPress uses to store all your site&#8217;s content and settings.</p>".into(),
        Some(external("https://wordpress.org/about/requirements/", "Learn more about what WordPress requires to run.")),
    );
    if !version_le(recommended, &version) {
        set(&mut r, "status", "recommended");
        set(&mut r, "label", "Outdated SQL server");
        append(
            &mut r,
            "description",
            &format!(
                "<p>For optimal performance and security reasons, you should consider running {product} version {recommended} or higher. Contact your web hosting company to correct this.</p>"
            ),
        );
    }
    if !version_le("5.5", &version) {
        set(&mut r, "status", "critical");
        set(&mut r, "label", "Severely outdated SQL server");
        if let Json::Object(m) = &mut r {
            m.insert(
                "badge".into(),
                serde_json::json!({"label": "Security", "color": "blue"}),
            );
        }
        append(
            &mut r,
            "description",
            &format!(
                "<p>WordPress requires {product} version 5.5 or higher. Contact your web hosting company to correct this.</p>"
            ),
        );
    }
    // wp-content/db.php: wprs loads no drop-ins.
    Ok(r)
}

fn scheduled_events(ctx: &mut Ctx) -> Result<Json> {
    let mut r = result(
        "scheduled_events",
        "Scheduled events are running",
        "good",
        "Performance",
        "<p>Scheduled events are what periodically looks for updates to plugins, themes and WordPress itself. It is also what makes sure scheduled posts are published on time. It may also be used by various plugins to make sure that planned actions are executed.</p>".into(),
        Some(String::new()),
    );
    require_unhooked(ctx, "cron_schedules")?;
    let crons = super::cron::cron_array(ctx)?;
    if crons.is_empty() {
        set(&mut r, "status", "critical");
        set(
            &mut r,
            "label",
            "It was not possible to check your scheduled events",
        );
        set(
            &mut r,
            "description",
            "<p>While trying to test your site&#8217;s scheduled events, the following error was returned: No scheduled events exist on this site.</p>",
        );
        return Ok(r);
    }
    // DISABLE_WP_CRON: late below -15 minutes, missed below -1 hour.
    let (late, missed) = if ctx.disable_wp_cron {
        (-15 * 60, -3600)
    } else {
        (0, -5 * 60)
    };
    let now = wprs_auth::cookie::AuthContext::now(ctx);
    let mut events = Vec::new();
    for (time, hooks) in crons.iter() {
        let time = match time {
            Key::Int(n) => *n,
            Key::String(s) => Value::String(s.clone()).to_int(),
        };
        let Value::Array(hooks) = hooks else { continue };
        for (hook, sigs) in hooks.iter() {
            let Value::Array(sigs) = sigs else { continue };
            for _ in sigs.iter() {
                events.push((
                    time,
                    match hook {
                        Key::Int(n) => n.to_string(),
                        Key::String(s) => lossy(s),
                    },
                ));
            }
        }
    }
    if let Some((_, hook)) = events.iter().find(|(t, _)| t - now < missed) {
        set(&mut r, "status", "recommended");
        set(&mut r, "label", "A scheduled event has failed");
        set(
            &mut r,
            "description",
            &format!(
                "<p>The scheduled event, {hook}, failed to run. Your site still works, but this may indicate that scheduling posts or automated updates may not work as intended.</p>"
            ),
        );
    } else if let Some((_, hook)) = events
        .iter()
        .find(|(t, _)| t - now >= missed && t - now < late)
    {
        set(&mut r, "status", "recommended");
        set(&mut r, "label", "A scheduled event is late");
        set(
            &mut r,
            "description",
            &format!(
                "<p>The scheduled event, {hook}, is late to run. Your site still works, but this may indicate that scheduling posts or automated updates may not work as intended.</p>"
            ),
        );
    }
    Ok(r)
}

fn http_requests() -> Json {
    // WP_HTTP_BLOCK_EXTERNAL is not defined: wprs blocks only wordpress.org.
    result(
        "http_requests",
        "HTTP requests seem to be working as expected",
        "good",
        "Performance",
        "<p>It is possible for site maintainers to block all, or some, communication to other sites and services. If set up incorrectly, this may prevent plugins and themes from working as intended.</p>".into(),
        Some(String::new()),
    )
}

/// get_test_rest_availability(): the loopback GET of wp/v2/types/post with
/// context=edit, answered in-process with the current user's session.
fn rest_availability(ctx: &mut Ctx, admin: &mut Admin) -> Result<Json> {
    for hook in [
        "rest_authentication_errors",
        "rest_pre_dispatch",
        "rest_post_dispatch",
        "rest_request_before_callbacks",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let mut r = result(
        "rest_availability",
        "The REST API is available",
        "good",
        "Performance",
        "<p>The REST API is one way that WordPress and other applications communicate with the server. For example, the block editor screen relies on the REST API to display and save your posts and pages.</p>".into(),
        Some(String::new()),
    );
    if !admin.can(ctx, "edit_posts")? {
        // rest_forbidden_context: 403 Forbidden.
        let url = page::rest_url_path(ctx, "wp/v2/types/post")?;
        let sep = if url.contains('?') { '&' } else { '?' };
        set(&mut r, "status", "recommended");
        set(
            &mut r,
            "label",
            "The REST API encountered an unexpected result",
        );
        append(
            &mut r,
            "description",
            &format!(
                "<p>When testing the REST API, an unexpected result was returned:</p><p>REST API Endpoint: {url}{sep}context=edit<br>REST API Response: (403) Forbidden</p>"
            ),
        );
    }
    Ok(r)
}

fn is_in_debug_mode() -> Json {
    // WP_DEBUG is not defined.
    result(
        "is_in_debug_mode",
        "Your site is not set to output debug information",
        "good",
        "Security",
        "<p>Debug mode is often enabled to gather more details about an error or site failure, but may contain sensitive information which should not be available on a publicly available website.</p>".into(),
        Some(external("https://developer.wordpress.org/advanced-administration/debug/debug-wordpress/", "Learn more about debugging in WordPress.")),
    )
}

fn plugin_theme_auto_updates(ctx: &mut Ctx) -> Result<Json> {
    // detect_plugin_theme_auto_update_issues(): the updater is disabled, so
    // neither type shows auto-update settings, and no filter is hooked.
    for hook in [
        "auto_update_plugin",
        "auto_update_theme",
        "plugins_auto_update_enabled",
        "themes_auto_update_enabled",
        "automatic_updater_disabled",
    ] {
        require_unhooked(ctx, hook)?;
    }
    Ok(result(
        "plugin_theme_auto_updates",
        "Plugin and theme auto-updates appear to be configured correctly",
        "good",
        "Security",
        "<p>Plugin and theme auto-updates ensure that the latest versions are always installed.</p>".into(),
        Some(String::new()),
    ))
}

fn insecure_registration(ctx: &mut Ctx) -> Result<Json> {
    let mut r = result(
        "insecure_registration",
        "Open Registration with privileged default role",
        "good",
        "Security",
        "<p>The combination of open registration setting and the default user role may lead to security issues.</p>".into(),
        Some(String::new()),
    );
    let open = option(ctx, "users_can_register")?.to_bool();
    let role = page::option_bytes(ctx, "default_role")?;
    if open && (role == b"editor" || role == b"administrator") {
        set(
            &mut r,
            "description",
            "Registration is open to anyone, and the default role is set to a privileged role.",
        );
        set(&mut r, "status", "critical");
        let url = admin_link(ctx, "options-general.php")?;
        set(
            &mut r,
            "actions",
            &format!("<p><a href=\"{url}\">Change these settings</a></p>"),
        );
    }
    Ok(r)
}

fn search_engine_visibility(ctx: &mut Ctx) -> Result<Json> {
    let url = admin_link(ctx, "options-reading.php#blog_public")?;
    let mut r = result(
        "search_engine_visibility",
        "Search engine indexing is enabled.",
        "good",
        "Privacy",
        "<p>Search engines can crawl and index your site. No action needed.</p>".into(),
        Some(format!(
            "<p><a href=\"{url}\">Review your visibility settings</a></p>"
        )),
    );
    if !option(ctx, "blog_public")?.to_bool() {
        set(&mut r, "status", "recommended");
        set(
            &mut r,
            "label",
            "Search engines are discouraged from indexing this site.",
        );
        set(
            &mut r,
            "description",
            "<p>Your site is hidden from search engines. Consider enabling indexing if this is a public site.</p>",
        );
    }
    Ok(r)
}

/// The autoloaded rows wp_load_alloptions() reads: (count, stored bytes).
fn autoloaded(ctx: &mut Ctx) -> Result<(i64, i64)> {
    let p = ctx.table_prefix();
    let row = ctx
        .query_rows(&format!(
            "SELECT COUNT(*) AS n, COALESCE(SUM(LENGTH(option_value)), 0) AS bytes FROM {p}options WHERE autoload IN ('yes', 'on', 'auto-on', 'auto')"
        ))
        .map_err(|e| e.to_string())?
        .into_iter()
        .next()
        .ok_or("no autoload row")?;
    let n = super::text(&wprs_feeds::content::field(&row, "n")).to_int();
    let bytes = super::text(&wprs_feeds::content::field(&row, "bytes")).to_int();
    Ok((n, bytes))
}

fn persistent_object_cache(ctx: &mut Ctx) -> Result<Json> {
    for hook in [
        "site_status_persistent_object_cache_url",
        "site_status_should_suggest_persistent_object_cache",
        "site_status_persistent_object_cache_thresholds",
        "site_status_persistent_object_cache_notes",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let mut m = Map::new();
    m.insert(
        "test".into(),
        Json::String("persistent_object_cache".into()),
    );
    m.insert("status".into(), Json::String("good".into()));
    m.insert(
        "badge".into(),
        serde_json::json!({"label": "Performance", "color": "blue"}),
    );
    m.insert(
        "label".into(),
        Json::String("A persistent object cache is not required".into()),
    );
    m.insert("description".into(), Json::String("<p>A persistent object cache makes your site&#8217;s database more efficient, resulting in faster load times because WordPress can retrieve your site&#8217;s content and settings much more quickly.</p>".into()));
    m.insert("actions".into(), Json::String(external(
        "https://developer.wordpress.org/advanced-administration/performance/optimization/#object-caching",
        "Learn more about persistent object caching.",
    )));
    // should_suggest_persistent_object_cache(): the alloptions count and
    // serialized size, then the tables' row estimates.
    let (count, _) = autoloaded(ctx)?;
    let alloptions = wprs_options::load_all(ctx, false).map_err(|e| e.to_string())?;
    let serialized = wprs_php::php_serialize(&alloptions)
        .map_err(|e| e.to_string())?
        .len() as i64;
    let mut suggest = count > 500 || serialized > 100_000;
    if !suggest {
        let p = ctx.table_prefix();
        let rows = ctx
            .query_column(&format!(
                "SELECT TABLE_ROWS FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME IN ('{p}comments','{p}options','{p}posts','{p}terms','{p}users')"
            ))
            .map_err(|e| e.to_string())?;
        suggest = rows.iter().any(|r| super::text(r).to_int() >= 1000);
    }
    if suggest {
        return unsupported("suggesting a persistent object cache");
    }
    Ok(Json::Object(m))
}

/// The runtime tests: wprs facts in WordPress's result shape.
fn runtime(test: &str, label: &str, badge: &str, description: &str, actions: bool) -> Json {
    result(
        test,
        label,
        "good",
        badge,
        format!("<p>{description}</p>"),
        actions.then(String::new),
    )
}

fn autoloaded_options(ctx: &mut Ctx) -> Result<Json> {
    require_unhooked(ctx, "site_status_autoloaded_options_size_limit")?;
    let (count, bytes) = autoloaded(ctx)?;
    if bytes >= 800_000 {
        return unsupported("autoloaded options over the size limit");
    }
    let size = super::media_ajax::size_format(bytes);
    Ok(result(
        "autoloaded_options",
        "Autoloaded options are acceptable",
        "good",
        "Performance",
        format!(
            "<p>Autoloaded options are configuration settings for plugins and themes that are automatically loaded with every page load in WordPress. Having too many autoloaded options can slow down your site. Your site has {count} autoloaded options (size: {size}) in the options table, which is acceptable.</p>"
        ),
        Some(String::new()),
    ))
}

/// WP_Site_Health::enqueue_scripts() on the site-health screen.
fn localize(ctx: &mut Ctx, admin: &mut Admin, status_tab: bool) -> Result<()> {
    for hook in [
        "site_status_tests",
        "site_status_test_result",
        "site_status_test_php_modules",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let issues = match super::dashboard::site_health_counts(ctx)? {
        None => serde_json::json!({"good": 0, "recommended": 0, "critical": 0}),
        Some(map) if map.is_empty() => {
            return unsupported("stored site health results that are not counts");
        }
        Some(map) => Json::Object(map),
    };
    let mut direct = Vec::new();
    let mut asynchronous = Vec::new();
    if status_tab {
        require_production()?;
        let version = env!("CARGO_PKG_VERSION");
        direct.push(wordpress_version(ctx)?);
        direct.push(plugin_version(ctx)?);
        direct.push(theme_version(ctx)?);
        direct.push(runtime("php_version", &format!("PHP is not used: wprs {version} is compiled Rust"), "Performance", "wprs runs as a compiled Rust binary, so there is no PHP version to keep up to date. Updating wprs updates the runtime.", true));
        direct.push(runtime("php_extensions", "PHP modules are not applicable", "Performance", "wprs does not load PHP extensions; everything WordPress uses them for is compiled into the binary.", true));
        direct.push(runtime(
            "php_default_timezone",
            "The server timezone is UTC",
            "Performance",
            "wprs reads the time in UTC and applies the site&#8217;s timezone setting itself.",
            true,
        ));
        direct.push(runtime(
            "php_sessions",
            "No PHP sessions detected",
            "Performance",
            "wprs does not use PHP sessions.",
            false,
        ));
        direct.push(sql_server(ctx)?);
        direct.push(runtime(
            "ssl_support",
            "Secure outbound connections are not used",
            "Security",
            "wprs makes no outbound requests to WordPress.org services.",
            true,
        ));
        direct.push(scheduled_events(ctx)?);
        direct.push(http_requests());
        direct.push(rest_availability(ctx, admin)?);
        direct.push(is_in_debug_mode());
        direct.push(runtime(
            "file_uploads",
            "Files can be uploaded",
            "Performance",
            "wprs accepts uploads of up to 2 MB.",
            true,
        ));
        direct.push(plugin_theme_auto_updates(ctx)?);
        direct.push(runtime(
            "update_temp_backup_writable",
            "Plugin and theme updates are not applicable",
            "Security",
            "wprs installs no updates, so it keeps no temporary backup directory.",
            true,
        ));
        direct.push(runtime(
            "available_updates_disk_space",
            "Updates do not need disk space",
            "Security",
            "wprs installs no updates, so no disk space is set aside for them.",
            true,
        ));
        direct.push(autoloaded_options(ctx)?);
        direct.push(insecure_registration(ctx)?);
        direct.push(search_engine_visibility(ctx)?);
        direct.push(runtime(
            "opcode_cache",
            "Opcode cache is not applicable",
            "Performance",
            "wprs is compiled ahead of time, so there is no PHP opcode cache.",
            true,
        ));
        direct.push(persistent_object_cache(ctx)?);
        for (route, headers) in [
            ("dotorg-communication", None),
            ("background-updates", None),
            ("loopback-requests", None),
            ("https-status", None),
            (
                "authorization-header",
                Some(serde_json::json!({"Authorization": "Basic dXNlcjpwd2Q="})),
            ),
            ("page-cache", None),
        ] {
            let url = page::rest_url_path(ctx, &format!("wp-site-health/v1/tests/{route}"))?;
            let mut m = Map::new();
            m.insert("test".into(), Json::String(url));
            m.insert("has_rest".into(), Json::Bool(true));
            m.insert("completed".into(), Json::Bool(false));
            m.insert("headers".into(), headers.unwrap_or(Json::Array(Vec::new())));
            asynchronous.push(Json::Object(m));
        }
    }
    let data = serde_json::json!({
        "screen": "site-health",
        "nonce": {
            "site_status": nonce(ctx, "health-check-site-status")?,
            "site_status_result": nonce(ctx, "health-check-site-status-result")?,
        },
        "site_status": {"direct": direct, "async": asynchronous, "issues": issues},
    });
    admin
        .scripts
        .localize_raw("site-health", "SiteHealth", &page::php_json(&data));
    Ok(())
}

fn get_text(request: &Request, name: &str) -> Result<Option<Vec<u8>>> {
    match request.get.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => unsupported("array site-health.php arguments"),
    }
}

pub(crate) fn serve(ctx: &mut Ctx, query: &str) -> Result<Response> {
    let request = Request::parse(ctx, query)?;
    let mut admin = match super::screens::bootstrap(ctx, "site-health.php", "")? {
        Ok(admin) => admin,
        Err(denied) => return Ok(denied),
    };
    if request.request_value("action").is_some_and(|a| a.to_bool()) {
        return unsupported("site-health.php actions");
    }
    require_unhooked(ctx, "site_health_navigation_tabs")?;
    let tab = get_text(&request, "tab")?;
    let current = tab.clone().unwrap_or_default();
    admin.title = format!(
        "Site Health - {}",
        if current == b"debug" {
            "Info"
        } else {
            "Status"
        }
    );
    if !admin.can(ctx, "view_site_health_checks")? {
        return super::screens::die(
            ctx,
            &admin,
            "Sorry, you are not allowed to access site health information.",
            None,
            403,
        );
    }
    admin.enqueue_style("site-health")?;
    admin.enqueue_script("site-health")?;
    // WP_Site_Health::get_instance().
    maybe_create_scheduled_event(ctx)?;
    admin.screen.help_tabs.push(("overview".into(), "Overview".into(), "<p>This screen allows you to obtain a health diagnosis of your site, and displays an overall rating of the status of your installation.</p><p>In the Status tab, you can see critical information about your WordPress configuration, along with anything else that requires your attention.</p><p>In the Info tab, you will find all the details about the configuration of your WordPress site, server, and database. There is also an export feature that allows you to copy all of the information about your site to the clipboard, to help solve problems on your site when obtaining support.</p>".into()));
    admin.screen.help_sidebar = "<p><strong>For more information:</strong></p><p><a href=\"https://wordpress.org/documentation/article/site-health-screen/\">Documentation on Site Health tool</a></p>".into();
    // check_wp_version_check_exists(): core hooks wp_version_check.
    if get_text(&request, "health-check-test-wp_version_check")?.is_some()
        && admin.can(ctx, "update_core")?
    {
        let headers = page::response_headers(ctx, &admin)?;
        return Ok(Response {
            status: 200,
            headers,
            body: b"yes".to_vec(),
        });
    }
    let status_tab = tab.as_ref().is_none_or(|t| t.is_empty());
    if !status_tab {
        if current == b"debug" {
            return unsupported("the Site Health Info tab");
        }
        require_unhooked(ctx, "site_health_tab_content")?;
    }
    localize(ctx, &mut admin, status_tab)?;
    // WP_Site_Health::admin_body_class().
    require_unhooked(ctx, "admin_body_class")?;
    admin.admin_body_class.push_str(" site-health");
    let mut tabs = String::new();
    for (slug, label) in [("", "Status"), ("debug", "Info")] {
        let path = if slug.is_empty() {
            "site-health.php?tab".to_string()
        } else {
            format!("site-health.php?tab={slug}")
        };
        let url = admin_link(ctx, &path)?;
        let active = if current == slug.as_bytes() {
            "active"
        } else {
            ""
        };
        tabs.push_str(&format!(
            "<a href=\"{url}\" class=\"health-check-tab {active}\">{label}</a>"
        ));
    }
    let notice = match get_text(&request, "https_updated")? {
        None => String::new(),
        Some(v) if Value::String(v.clone()).to_bool() => "<div id=\"message\" class=\"notice notice-success is-dismissible\"><p>Site URLs switched to HTTPS.</p></div>".into(),
        Some(_) => "<div id=\"message\" class=\"notice notice-error is-dismissible\"><p>Site URLs could not be switched to HTTPS.</p></div>".into(),
    };
    for hook in [
        "wp_admin_notice",
        "wp_admin_notice_args",
        "wp_admin_notice_markup",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let menu_html = super::menu::output(ctx, &mut admin)?;
    let mut body = page::header(ctx, &mut admin, &menu_html)?;
    body.extend(
        HEADER
            .replace("{{tabs}}", &tabs)
            .replace("{{notice}}", &notice)
            .into_bytes(),
    );
    if status_tab {
        body.extend(STATUS.as_bytes());
    }
    body.extend(page::footer(ctx, &mut admin)?);
    let headers = page::response_headers(ctx, &admin)?;
    Ok(Response {
        status: 200,
        headers,
        body,
    })
}

/// The WP_Site_Health test behind each `/wp-site-health/v1/tests/*` route.
pub fn async_test(ctx: &mut Ctx, check: &str) -> std::result::Result<Json, String> {
    match check {
        "loopback_requests" => {
            // can_perform_loopback(): wp-cron.php answers 200, in-process.
            require_unhooked(ctx, "https_local_ssl_verify")?;
            Ok(result(
                "loopback_requests",
                "Your site can perform loopback requests",
                "good",
                "Performance",
                "<p>Loopback requests are used to run scheduled events, and are also used by the built-in editors for themes and plugins to verify code stability.</p>".into(),
                Some(String::new()),
            ))
        }
        "https_status" => https_status(ctx),
        "authorization_header" => authorization_header(ctx),
        "dotorg_communication" => Ok(result(
            "dotorg_communication",
            "Could not reach WordPress.org",
            "critical",
            "Security",
            "<p>wprs never contacts WordPress.org services, so this site does not communicate with them.</p>".into(),
            Some(String::new()),
        )),
        "background_updates" => Ok(result(
            "background_updates",
            "Background updates are not available",
            "critical",
            "Security",
            "<p>wprs has no background updater: a new wprs release updates WordPress.</p>".into(),
            Some(String::new()),
        )),
        "page_cache" => Ok(result(
            "page_cache",
            "Page cache is not detected but the server response time is OK",
            "recommended",
            "Performance",
            "<p>wprs renders each page as it is requested; no page cache is in front of it.</p>".into(),
            Some(String::new()),
        )),
        other => Err(format!("the Site Health {other} test")),
    }
}

fn https_status(ctx: &mut Ctx) -> Result<Json> {
    for hook in [
        "pre_wp_get_https_detection_errors",
        "wp_update_https_url",
        "wp_direct_update_https_url",
    ] {
        require_unhooked(ctx, hook)?;
    }
    if std::env::var_os("WP_UPDATE_HTTPS_URL").is_some() {
        return unsupported("WP_UPDATE_HTTPS_URL");
    }
    let https = |url: &[u8]| url.starts_with(b"https://");
    let home = https(&page::option_bytes(ctx, "home")?);
    let siteurl = https(&page::option_bytes(ctx, "siteurl")?);
    let mut r = result(
        "https_status",
        "Your website is using an active HTTPS connection",
        "good",
        "Security",
        "<p>An HTTPS connection is a more secure way of browsing the web. Many services now have HTTPS as a requirement. HTTPS allows you to take advantage of new features that can increase site speed, improve search rankings, and gain the trust of your visitors by helping to protect their online privacy.</p>".into(),
        Some(external("https://developer.wordpress.org/advanced-administration/security/https/", "Learn more about why you should use HTTPS")),
    );
    if home && siteurl {
        return Ok(r);
    }
    // wprs serves plain HTTP (is_ssl() is false) and its loopback cannot
    // complete an HTTPS request, so wp_is_https_supported() is false.
    set(&mut r, "status", "recommended");
    set(&mut r, "label", "Your website does not use HTTPS");
    let general = crate::login::admin_url(ctx, "options-general.php", "admin")?;
    let site = esc_url(ctx, &[general.as_slice(), b"#siteurl"].concat())?;
    let home_link = esc_url(ctx, &[general.as_slice(), b"#home"].concat())?;
    let description = if siteurl {
        format!("<p>Your <a href=\"{home_link}\">Site Address</a> is not set up to use HTTPS.</p>")
    } else {
        format!(
            "<p>Your <a href=\"{site}\">WordPress Address</a> and <a href=\"{home_link}\">Site Address</a> are not set up to use HTTPS.</p>"
        )
    };
    set(&mut r, "description", &description);
    append(
        &mut r,
        "description",
        "<p>Talk to your web host about supporting HTTPS for your website.</p>",
    );
    Ok(r)
}

fn authorization_header(ctx: &mut Ctx) -> Result<Json> {
    use wprs_rest::RestContext as _;
    let mut r = result(
        "authorization_header",
        "The Authorization header is working as expected",
        "good",
        "Security",
        "<p>The Authorization header is used by third-party applications you have approved for this site. Without this header, those apps cannot connect to your site.</p>".into(),
        Some(String::new()),
    );
    // $_SERVER['PHP_AUTH_USER'] / ['PHP_AUTH_PW'] from a Basic header.
    let credentials = ctx.request_header("authorization").and_then(|value| {
        let value = String::from_utf8(value).ok()?;
        let encoded = value
            .strip_prefix("Basic ")
            .or_else(|| value.strip_prefix("basic "))?;
        let decoded = base64_decode(encoded.trim())?;
        let decoded = String::from_utf8(decoded).ok()?;
        let (user, password) = decoded.split_once(':')?;
        Some((user.to_string(), password.to_string()))
    });
    match credentials {
        Some((user, password)) if user == "user" && password == "pwd" => return Ok(r),
        Some(_) => set(&mut r, "label", "The authorization header is invalid"),
        None => set(&mut r, "label", "The authorization header is missing"),
    }
    set(&mut r, "status", "recommended");
    append(
        &mut r,
        "description",
        "<p>If you are still seeing this warning after having tried the actions below, you may need to contact your hosting provider for further assistance.</p>",
    );
    // got_mod_rewrite(): wprs is not Apache.
    require_unhooked(ctx, "got_rewrite")?;
    append(
        &mut r,
        "actions",
        &external(
            "https://developer.wordpress.org/rest-api/frequently-asked-questions/#why-is-authentication-not-working",
            "Learn how to configure the Authorization header.",
        ),
    );
    Ok(r)
}

fn base64_decode(input: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0;
    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        let value = ALPHABET.iter().position(|b| *b == byte)? as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}
