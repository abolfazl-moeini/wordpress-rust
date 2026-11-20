//! index.php: the front controller for requests that reach it through
//! the rewrite rules (and wp-trackback.php, which runs wp() itself), with
//! the helpers only it uses.
use crate::{Ctx, login, option_text};

/// revision.php::_show_post_preview.
fn show_post_preview(
    ctx: &mut Ctx,
    get: &wprs_php::PhpArray,
    logged_in: Option<&[u8]>,
) -> Result<Option<wprs_feeds::Response>, String> {
    use wprs_php::{Key, Value};
    let (Some(id), Some(nonce)) = (
        get.get(&Key::from_bytes(b"preview_id".to_vec())),
        get.get(&Key::from_bytes(b"preview_nonce".to_vec())),
    ) else {
        return Ok(None);
    };
    let Value::String(nonce) = nonce else {
        return Err("non-string preview nonces".into());
    };
    let action = Value::String(format!("post_preview_{}", id.to_int()).into_bytes());
    let token = if ctx.current_user == 0 {
        Vec::new()
    } else {
        wprs_auth::cookie::session_token(logged_in)
    };
    let user = ctx.current_user;
    let valid = wprs_auth::cookie::wp_verify_nonce(ctx, nonce, &action, user, &token)
        .map_err(|e| e.to_string())?;
    if valid.is_none() {
        // wp_die( __( 'Sorry, you are not allowed to preview drafts.' ), 403 ).
        return login::die_page(
            ctx,
            b"WordPress &rsaquo; Error",
            b"<div class=\"wp-die-message\">Sorry, you are not allowed to preview drafts.</div>",
            403,
            Vec::new(),
        )
        .map(Some);
    }
    ctx.show_post_preview = true;
    Ok(None)
}

/// functions.php::do_favicon: redirect to the site icon or the default
/// WordPress logo, after WP::send_headers and the template_redirect Link headers.
fn do_favicon(
    ctx: &mut Ctx,
    main: &wprs_query::wp_query::WpQuery,
) -> Result<wprs_feeds::Response, String> {
    wprs_hooks::do_action(ctx, "do_faviconico", &[]);
    if option_text(ctx, "site_icon") != b"" && option_text(ctx, "site_icon") != b"0" {
        return Err("Theme rendering is not implemented: site icon favicons".into());
    }
    let fallback = login::includes_url(ctx, "images/w-logo-gray-white-bg.png")?;
    let url = match wprs_hooks::apply_filters(
        ctx,
        "get_site_icon_url",
        wprs_php::Value::String(fallback),
        &[wprs_php::Value::Int(32), wprs_php::Value::Int(0)],
    ) {
        wprs_php::Value::String(url) => url,
        _ => return Err("Theme rendering is not implemented: non-string site icon URLs".into()),
    };
    let charset = String::from_utf8_lossy(&option_text(ctx, "blog_charset")).into_owned();
    let mut headers = vec![(
        "Content-Type".to_string(),
        format!("text/html; charset={charset}"),
    )];
    headers.extend(wprs_theme::page::link_headers(ctx, main).map_err(|e| e.to_string())?);
    login::redirect(ctx, headers, url, 302)
}

/// canonical.php::wp_redirect_admin_locations.
fn wp_redirect_admin_locations(
    ctx: &mut Ctx,
    main: &wprs_query::wp_query::WpQuery,
) -> Result<Option<wprs_feeds::Response>, String> {
    let rw = wprs_query::rewrite::Rewrite::load(ctx).map_err(|e| e.to_string())?;
    if !(main.flags.is_404 && rw.using_permalinks()) {
        return Ok(None);
    }
    let uri = ctx.request_uri.clone();
    let mut requested = uri.as_slice();
    while let Some(rest) = requested
        .strip_suffix(b"/")
        .or_else(|| requested.strip_suffix(b"\\"))
    {
        requested = rest;
    }
    let requested = requested.to_vec();
    // Headers already sent: WP::send_headers (Content-Type, 404 nocache) and
    // the priority-11 rest_output_link_header / wp_shortlink_header.
    let charset = String::from_utf8_lossy(&option_text(ctx, "blog_charset")).into_owned();
    let mut headers = vec![(
        "Content-Type".to_string(),
        format!("text/html; charset={charset}"),
    )];
    headers.push(("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()));
    headers.push((
        "Cache-Control".into(),
        "no-cache, must-revalidate, max-age=0, no-store, private".into(),
    ));
    headers.extend(wprs_theme::page::link_headers(ctx, main).map_err(|e| e.to_string())?);
    let admins = [
        login::home_url_relative(ctx, "wp-admin")?,
        login::home_url_relative(ctx, "dashboard")?,
        login::home_url_relative(ctx, "admin")?,
        login::site_url(ctx, "dashboard", Some("relative"))?,
        login::site_url(ctx, "admin", Some("relative"))?,
    ];
    if admins.contains(&requested) {
        let location = login::admin_url(ctx, "", "admin")?;
        return login::redirect(ctx, headers, location, 302).map(Some);
    }
    let logins = [
        login::home_url_relative(ctx, "wp-login.php")?,
        login::home_url_relative(ctx, "login.php")?,
        login::home_url_relative(ctx, "login")?,
        login::site_url(ctx, "login", Some("relative"))?,
    ];
    if logins.contains(&requested) {
        let location = login::wp_login_url(ctx)?;
        return login::redirect(ctx, headers, location, 302).map(Some);
    }
    Ok(None)
}

/// The PHP files in the WordPress root directory.
const ROOT_PHP_FILES: &[&str] = &[
    "/index.php",
    "/wp-activate.php",
    "/wp-blog-header.php",
    "/wp-comments-post.php",
    "/wp-config-sample.php",
    "/wp-config.php",
    "/wp-cron.php",
    "/wp-links-opml.php",
    "/wp-load.php",
    "/wp-login.php",
    "/wp-mail.php",
    "/wp-settings.php",
    "/wp-signup.php",
    "/wp-trackback.php",
    "/xmlrpc.php",
];

/// A request the web server hands to index.php (WordPress's rewrite rules
/// send what is not a file or directory there) although it looks like
/// another entry point: a root-level `.php` name that is not a file, or a
/// core directory without its trailing slash. Encoded and dot-segment
/// paths stay refused.
fn reaches_index(path: &str) -> bool {
    if matches!(path, "/wp-admin" | "/wp-content" | "/wp-includes") {
        return true;
    }
    // assets::serve answers what exists under the asset directories; a
    // request that gets this far there is not a file.
    if [
        "/wp-content/",
        "/wp-includes/",
        "/wp-admin/js/",
        "/wp-admin/css/",
        "/wp-admin/images/",
    ]
    .iter()
    .any(|prefix| path.starts_with(prefix))
    {
        return true;
    }
    path.ends_with(".php")
        && path.len() > ".php".len() + 1
        && path[1..].bytes().all(|c| c != b'/' && c != b'%')
        && !path.starts_with("/.")
        && !ROOT_PHP_FILES.contains(&path)
}

/// index.php front controller for GET requests that the ported layers cover
/// (and wp-trackback.php), after the root entry points and wp-admin have
/// declined the request.
pub(crate) fn serve(
    ctx: &mut Ctx,
    path: &str,
    query: &str,
) -> Result<Option<wprs_feeds::Response>, String> {
    // Requests that do not map to a file reach index.php through the rewrite
    // rules; other PHP entry points (wp-login.php, xmlrpc.php, wp-admin/*)
    // are not served by this front controller. Public assets were handled
    // before database checkout.
    // wp-trackback.php runs wp( array( 'tb' => '1' ) ) itself, without the
    // template loader.
    let trackback_entry = path == "/wp-trackback.php" && ctx.method == "GET";
    let other_entry_point = (path.ends_with(".php") && path != "/index.php" && !trackback_entry)
        || path.starts_with("/wp-admin")
        || path.starts_with("/wp-content/")
        || path.starts_with("/wp-includes/");
    if other_entry_point && !reaches_index(path) {
        return Ok(None);
    }
    // Array query arguments (`p[]=1`) become nested PHP arrays; code that
    // cannot handle an array value fails explicitly (Unsupported).
    let mut get = match wprs_php::functions::parse_str(query.as_bytes()) {
        Some(get) => get,
        None => {
            if trackback_entry {
                return Ok(None);
            }
            let get = wprs_php::functions::parse_str_arrays(query.as_bytes());
            if let Some(wprs_php::Value::String(route)) =
                get.get(&wprs_php::Key::from_bytes(b"rest_route".to_vec()))
                && !route.is_empty()
                && route != b"0"
                && (path == "/" || path == "/index.php")
            {
                wprs_theme::classic::load_theme(ctx).map_err(|error| error.to_string())?;
                wprs_feeds::robots::init(ctx).map_err(|error| error.to_string())?;
                wprs_theme::classic::init(ctx).map_err(|error| error.to_string())?;
                let route = wprs_php::Value::String(route.clone());
                return wprs_rest::serve(ctx, &route, &get)
                    .map(Some)
                    .map_err(|error| error.to_string());
            }
            get
        }
    };
    // wp-settings.php: the active classic theme's functions.php and
    // after_setup_theme run before init.
    wprs_theme::classic::load_theme(ctx).map_err(|error| error.to_string())?;
    wprs_feeds::robots::init(ctx).map_err(|error| error.to_string())?;
    wprs_theme::classic::init(ctx).map_err(|error| error.to_string())?;
    let post = wprs_php::PhpArray::new();
    let s_nonempty = get
        .get(&wprs_php::Key::from_bytes(b"s".to_vec()))
        .is_some_and(|v| !matches!(v, wprs_php::Value::String(s) if s.is_empty() || s == b"0"));
    let mut wp = wprs_query::wp::Wp::default();
    let mut main = wprs_query::wp_query::WpQuery::new_main(s_nonempty);
    if trackback_entry {
        // $extra_query_vars take precedence over $_GET; with no $_POST the
        // GET value is used the same way.
        get.insert(
            wprs_php::Key::from_bytes(b"tb".to_vec()),
            wprs_php::Value::String(b"1".to_vec()),
        );
    }
    wp.parse_request(
        ctx,
        &wprs_query::wp::Request {
            get: &get,
            post: &post,
            path,
            // PHP_SELF is the requested path: the reference serves /INDEX.PHP
            // from index.php on a case-insensitive file system.
            script: if trackback_entry {
                "wp-trackback.php"
            } else if path.eq_ignore_ascii_case("/index.php") {
                path.trim_start_matches('/')
            } else {
                "index.php"
            },
        },
    )
    .map_err(|e| e.to_string())?;
    if get
        .get(&wprs_php::Key::from_bytes(b"preview_id".to_vec()))
        .is_some()
        && get
            .get(&wprs_php::Key::from_bytes(b"preview_nonce".to_vec()))
            .is_some()
        && wp
            .query_vars
            .get(&wprs_php::Key::from_bytes(b"rest_route".to_vec()))
            .is_some_and(|route| route.to_bool())
    {
        return Err("preview nonces on REST requests".into());
    }
    // rest_api_loaded runs on the parse_request action.
    if let Some(route) = wp
        .query_vars
        .get(&wprs_php::Key::from_bytes(b"rest_route".to_vec()))
        .filter(|route| route.to_bool())
        .cloned()
    {
        return wprs_rest::serve(ctx, &route, &get)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    if ctx.method != "GET" {
        return Ok(None);
    }
    let names = wprs_auth::cookie::CookieNames::new(&option_text(ctx, "siteurl"));
    let cookie = |name: &str| {
        ctx.cookies
            .iter()
            .find(|(n, _)| n == name.as_bytes())
            .map(|(_, v)| v.clone())
    };
    let auth = cookie(&names.auth);
    let logged = cookie(&names.logged_in);
    ctx.current_user = wprs_auth::cookie::determine_current_user(
        ctx,
        auth.as_deref(),
        logged.as_deref(),
        false,
        false,
    )
    .map_err(|e| e.to_string())?;
    // _show_post_preview() on init: a preview_id/preview_nonce pair must
    // verify for the current session, or the request dies.
    if let Some(response) = show_post_preview(ctx, &get, logged.as_deref())? {
        return Ok(Some(response));
    }
    wp.query_posts(ctx, &mut main).map_err(|e| e.to_string())?;
    wp.handle_404(ctx, &mut main).map_err(|e| e.to_string())?;
    {
        // WP::send_headers: status_header( (int) $query_vars['error'] ).
        let error = wp
            .query_vars
            .get(&wprs_php::Key::from_bytes(b"error".to_vec()))
            .map_or(0, wprs_php::Value::to_int);
        if error != 0 && error != 404 {
            return Err(format!(
                "Theme rendering is not implemented: error={error} status headers"
            ));
        }
        let state = wprs_theme::ThemeContext::theme_state(ctx);
        state.sent_404 = wp.status == 404 || error == 404;
    }
    if trackback_entry {
        return wprs_theme::trackback_entry(ctx, &main)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    if main.flags.is_home
        && query.is_empty()
        && let Some(response) =
            wprs_feeds::canonical::plain_front_page(ctx, path).map_err(|error| error.to_string())?
    {
        return Ok(Some(response));
    }
    // template_redirect: redirect_canonical, then WP_Sitemaps::render_sitemaps
    // (both priority 10), then wp_redirect_admin_locations (priority 1000),
    // before the template loader's robots, feed and theme output.
    if let Some(response) =
        wprs_theme::template_redirect(ctx, &mut main).map_err(|error| error.to_string())?
    {
        return Ok(Some(response));
    }
    match wprs_feeds::sitemaps::render_sitemaps(ctx, &main.vars.clone())
        .map_err(|error| error.to_string())?
    {
        Some(wprs_feeds::sitemaps::Outcome::Render(response)) => return Ok(Some(response)),
        Some(wprs_feeds::sitemaps::Outcome::NotFound) => {
            // WP_Sitemaps::send_404: set_404, status_header( 404 ), nocache_headers.
            main.set_404(ctx);
            wprs_theme::ThemeContext::theme_state(ctx).sent_404 = true;
        }
        None => {}
    }
    if let Some(response) = wp_redirect_admin_locations(ctx, &main)? {
        return Ok(Some(response));
    }
    if main.flags.is_robots {
        return wprs_feeds::robots::serve(ctx)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    if main.flags.is_favicon {
        return do_favicon(ctx, &main).map(Some);
    }
    if main.flags.is_trackback && !main.flags.is_feed {
        return wprs_theme::trackback(ctx, &main)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    if !main.flags.is_feed {
        return wprs_theme::serve(ctx, &main)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    // do_feed_rdf() and do_feed_rss() load the posts templates for comment
    // feeds too.
    let posts_template = matches!(
        main.vars
            .get(&wprs_php::Key::from_bytes(b"feed".to_vec())),
        Some(wprs_php::Value::String(feed)) if feed == b"rdf" || feed == b"rss"
    );
    if main.flags.is_comment_feed && !posts_template {
        return wprs_theme::comment_feed::serve(ctx, &wp, &main)
            .map(Some)
            .map_err(|e| e.to_string());
    }
    if main.flags.is_404
        || main.flags.is_search
        || main.flags.is_home
        || main.flags.is_singular
        || main.flags.is_archive
        || main.flags.is_post_type_archive
        || main.flags.is_tax
    {
        let title = wprs_theme::page::feed_document_title(ctx, &main).map_err(|e| e.to_string())?;
        wprs_feeds::FeedContext::feed_state(ctx).document_title = Some(title);
    }
    // The feed template reads the global $wp_query, which is the feed's query.
    ctx.theme.main = Some(main.clone());
    let links = wprs_theme::page::link_headers(ctx, &main).map_err(|e| e.to_string())?;
    wprs_feeds::FeedContext::feed_state(ctx).link_headers = Some(links);
    wprs_feeds::rss2::serve(ctx, &wp, &main)
        .map(Some)
        .map_err(|e| e.to_string())
}
