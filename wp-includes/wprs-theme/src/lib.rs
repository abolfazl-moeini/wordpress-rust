#![forbid(unsafe_code)]
//! Block-theme template resolution (template.php, block-template.php and
//! block-template-utils.php). Bundled HTML is compiled into the Rust product;
//! no PHP files are loaded. Authenticated pages use the request cookie session.
mod accordion;
extern crate self as wprs_theme;

pub mod admin_bar;
mod archives;
mod assets;
pub mod attachment;
pub mod block_templates;
pub mod blocks;
mod breadcrumbs;
pub mod bundled;
mod button;
mod calendar;
mod canonical;
pub mod canvas;
mod categories;
pub mod classic;
pub mod comment_feed;
pub mod comments;
pub mod date;
pub mod duotone;
pub mod elements;
mod excerpt;
pub mod files;
mod footnotes;
mod gallery;
pub mod gallery_shortcode;
pub mod global_styles;
mod interactivity;
mod latest_comments;
mod latest_posts;
pub mod layout;
mod media_text;
mod navigation;
mod navigation_items;
mod overlay_close;
pub mod page;
pub mod patterns;
pub mod playlist_shortcode;
pub(crate) mod post_navigation;
mod post_time_to_read;
pub(crate) mod query_loop;
mod redirect;
mod reusable_block;
pub mod script_modules;
mod search;
pub mod style_engine;
mod styles;
pub mod stylesheet;
pub mod supports;
mod tabs;
mod tag_cloud;
pub mod template;
mod term_blocks;
mod term_query;
mod term_template;
mod terms;
pub mod theme_info;
pub mod theme_json;
mod typography;
pub mod variations;
mod video;
mod widgets;

use std::fmt;
use wprs_feeds::{FeedContext, Response};
use wprs_php::Value;
pub use wprs_query::Row;
use wprs_query::wp_query::WpQuery;
pub use wprs_theme_macros::html;

#[derive(Debug)]
pub enum ThemeError {
    Unsupported(String),
    Query(wprs_query::QueryError),
    Option(wprs_options::OptionError),
}
impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(part) => write!(f, "Theme rendering is not implemented: {part}"),
            Self::Query(error) => error.fmt(f),
            Self::Option(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for ThemeError {}
impl From<wprs_feeds::FeedError> for ThemeError {
    fn from(value: wprs_feeds::FeedError) -> Self {
        Self::Unsupported(value.to_string())
    }
}
impl From<wprs_query::QueryError> for ThemeError {
    fn from(value: wprs_query::QueryError) -> Self {
        Self::Query(value)
    }
}
impl From<wprs_options::OptionError> for ThemeError {
    fn from(value: wprs_options::OptionError) -> Self {
        Self::Option(value)
    }
}

#[derive(Debug, Default)]
pub struct ThemeState {
    pub main: Option<WpQuery>,
    /// status_header( 404 ) and the no-cache headers were issued for this
    /// request (WP::send_headers for `error=404`, WP::handle_404 or
    /// WP_Sitemaps::send_404). A WP_Query that set is_404 itself makes
    /// handle_404 bail, leaving the 200 status.
    pub sent_404: bool,
    pub template_id: String,
    pub admin_bar: bool,
    pub mobile: bool,
    /// vars.php's `$is_IE` ($is_winIE || $is_macIE) from the User-Agent.
    pub is_ie: bool,
    /// The User-Agent names Chrome Frame, whose `$is_IE` goes through a
    /// filter (not ported).
    pub chrome_frame: bool,
    /// The User-Agent matches /Macintosh|Mac OS X|Mac_PowerPC/i.
    pub apple_os: bool,
    pub rendering_content: Vec<i64>,
    pub rendering_patterns: Vec<String>,
    pub rendering_parts: Vec<String>,
    pub duotone_enabled: Option<bool>,
    pub global_data: Option<std::sync::Arc<serde_json::Value>>,
    pub layout_styles: layout::StyleStore,
    pub navigation_names: Vec<(Vec<u8>, usize)>,
    pub inside_navigation: usize,
    /// block_core_page_list_build_css_colors overlay classes from the
    /// enclosing navigation block's context.
    pub navigation_overlay_classes: Vec<u8>,
    pub unique_id: usize,
    /// WP_Interactivity_API::$state_data, namespace => state.
    pub interactivity_state: wprs_php::PhpArray,
    /// WP_Interactivity_API::$derived_state_closures, ( namespace, path ).
    pub interactivity_derived: Vec<(String, String)>,
    /// block_core_tab_panel_render's static $tab_counters.
    pub tab_counters: Vec<(Vec<u8>, i64)>,
    /// render_block_core_categories' static $block_id.
    pub categories_block_id: usize,
    /// wp_unique_prefixed_id() counters, keyed by prefix.
    pub prefixed_ids: Vec<(String, usize)>,
    pub navigation_module: bool,
    /// WP_Script_Modules::$queue.
    pub script_modules: Vec<String>,
    /// Inline CSS for the block-style-variation-styles handle, in order.
    pub variation_styles: Vec<String>,
    /// Request cache of the merged theme.json raw data.
    pub merged_data: Option<std::sync::Arc<serde_json::Value>>,
    /// Comment-template globals ($comment_alt, $comment_thread_alt, $comment_depth).
    pub comments: comments::CommentState,
    /// wp_enqueue_script() requests from rendered blocks, in order.
    pub enqueued_scripts: Vec<String>,
    /// render_block_core_block's static $seen_refs.
    pub seen_block_refs: Vec<i64>,
    /// WP_Duotone's static filter and CSS state.
    pub duotone: duotone::DuotoneState,
    /// Classic-style theme state (output buffers, included templates, supports).
    pub classic: classic::ClassicState,
    /// wp_playlist_shortcode's static $is_loaded: wp_playlist_scripts ran,
    /// so wp_footer prints wp_underscore_playlist_templates.
    pub playlist_templates: bool,
    /// WP_REST_Sidebars_Controller's $widgets_retrieved: retrieve_widgets()
    /// ran for this request.
    pub widgets_retrieved: bool,
    /// WP_Privacy_Policy_Content::$policy_content beyond core's own section:
    /// (plugin_name, policy_text) added by wp_add_privacy_policy_content().
    pub privacy_policy_content: Vec<(Vec<u8>, Vec<u8>)>,
}
pub trait ThemeContext:
    FeedContext + wprs_formatting::kses::KsesContext + wprs_options::transients::TransientContext
{
    fn theme_state(&mut self) -> &mut ThemeState;
    /// `$_COOKIE` for the current request, as (name, value) pairs.
    fn request_cookies(&self) -> Vec<(Vec<u8>, Vec<u8>)>;
    /// time() for the current request (current_time() reads it).
    fn request_time(&self) -> Result<i64, ThemeError>;
    /// WP_Navigation_Fallback::get_fallback(): the fallback wp_navigation
    /// post's ID, creating it when no menu is published.
    fn navigation_fallback(&mut self) -> Result<Option<i64>, ThemeError> {
        Err(ThemeError::Unsupported("navigation fallback posts".into()))
    }
    fn theme_can(&mut self, cap: &str, args: &[Value]) -> Result<bool, ThemeError> {
        if self.current_user_id() == 0 {
            return Ok(false);
        }
        Err(ThemeError::Unsupported(format!(
            "capability {cap} with {args:?}"
        )))
    }
    fn theme_nonce(&mut self, _action: &[u8]) -> Result<Vec<u8>, ThemeError> {
        Err(ThemeError::Unsupported(
            "authenticated nonce context".into(),
        ))
    }
    /// The compiled classic-style themes (SPEC §8.3, ADR 0014).
    fn classic_themes(&self) -> &'static [&'static dyn classic::Theme<Self>]
    where
        Self: Sized + 'static,
    {
        &[]
    }
    /// ABSPATH, with a trailing slash: the root of the notional paths that
    /// template hooks see. Template files are compiled in, never read.
    fn abspath(&self) -> Vec<u8> {
        b"/".to_vec()
    }
    /// pluggable.php::wp_hash( $data ) with the default auth scheme.
    fn theme_hash(&mut self, _data: &[u8]) -> Result<Vec<u8>, ThemeError> {
        Err(ThemeError::Unsupported("wp_hash context".into()))
    }
}

/// The wp_get_current_commenter() array.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Commenter {
    pub author: Vec<u8>,
    pub email: Vec<u8>,
    pub url: Vec<u8>,
}

/// functions.php::wp_unique_id( $prefix ).
pub fn wp_unique_id<C: ThemeContext>(ctx: &mut C, prefix: &[u8]) -> Vec<u8> {
    ctx.theme_state().unique_id += 1;
    [prefix, ctx.theme_state().unique_id.to_string().as_bytes()].concat()
}

/// wp_interactivity_state( $store_namespace, $state ): array_replace_recursive
/// into the namespace's state.
pub fn interactivity_state<C: ThemeContext>(
    ctx: &mut C,
    namespace: &[u8],
    state: wprs_php::PhpArray,
) {
    fn replace(base: &mut wprs_php::PhpArray, with: wprs_php::PhpArray) {
        for (key, value) in with.iter() {
            match (base.get(key).cloned(), value) {
                (Some(Value::Array(mut old)), Value::Array(new)) => {
                    replace(&mut old, new.clone());
                    base.insert(key.clone(), Value::Array(old));
                }
                _ => {
                    base.insert(key.clone(), value.clone());
                }
            }
        }
    }
    let key = wprs_php::Key::from_bytes(namespace.to_vec());
    let mut current = match ctx.theme_state().interactivity_state.get(&key) {
        Some(Value::Array(a)) => a.clone(),
        _ => wprs_php::PhpArray::new(),
    };
    replace(&mut current, state);
    ctx.theme_state()
        .interactivity_state
        .insert(key, Value::Array(current));
}

pub fn process_interactivity<C: ThemeContext>(
    ctx: &mut C,
    block: &wprs_blocks::Block,
    content: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    let _ = block;
    // WP_Interactivity_API::add_hooks: the render_block pass runs only while
    // interactivity_process_directives is true.
    if !wprs_hooks::apply_filters(
        ctx,
        "interactivity_process_directives",
        Value::Bool(true),
        &[],
    )
    .to_bool()
    {
        return Ok(Some(content.to_vec()));
    }
    interactivity::process(ctx, content).map(Some)
}

/// The priority-10 template_redirect callbacks that can end the request with
/// a redirect: redirect_canonical (wp_old_slug_redirect is not ported and
/// refuses where it would act). render_sitemaps follows in the caller.
pub fn template_redirect<C: ThemeContext>(
    ctx: &mut C,
    main: &mut WpQuery,
) -> Result<Option<Response>, ThemeError> {
    // WP_Query::get_posts: update_post_caches() primes the main query's terms.
    wprs_feeds::terms::prime_post_terms(ctx, &main.posts)?;
    let Some(mut response) = redirect::redirect_canonical(ctx, main)? else {
        return Ok(None);
    };
    // WP::send_headers ran before template_redirect: its X-Pingback stays.
    if main.flags.is_singular
        && !main.flags.is_404
        && let Some(post) = main.posts.first().cloned()
        && let Some(header) = comment_feed::pingback_header(ctx, &post)?
    {
        response.headers.push(header);
    }
    Ok(Some(response))
}

/// template-loader.php for the theme document, after template_redirect.
pub fn serve<C: ThemeContext + 'static>(
    ctx: &mut C,
    main: &WpQuery,
) -> Result<Response, ThemeError> {
    if let Some(active) = classic::load_theme(ctx)? {
        return classic::serve(ctx, main, active);
    }
    ctx.theme_state().main = Some(main.clone());
    ctx.feed_state().post = main.posts.first().cloned();
    ctx.feed_state().wp_query = Some(std::sync::Arc::new(main.clone()));
    // get_the_block_template_html: a singular template from the active theme
    // with one post runs `while ( have_posts() ) { the_post(); ... }`.
    if main.flags.is_singular
        && main.post_count == 1
        && let Some(post) = main.posts.first()
    {
        wprs_feeds::content::setup_postdata(ctx, main, post);
    }
    ctx.theme_state().admin_bar = admin_bar::showing(ctx)?;
    let body = if main.flags.is_embed {
        page::render_embed(ctx, main)?
    } else {
        page::render(ctx, main)?
    };
    let mut headers = document_headers(ctx, main)?;
    if main.flags.is_embed {
        // header-embed.php.
        headers.push(("X-WP-embed".into(), "true".into()));
    }
    let status = if ctx.theme_state().sent_404 { 404 } else { 200 };
    Ok(Response {
        status,
        headers,
        body,
    })
}

/// wp-links-opml.php: wp-load.php only (no wp(), so no send_headers), then
/// the OPML document. Ported for sites whose link categories hold no links:
/// get_categories() hides empty terms, so the body has no outlines.
pub fn links_opml<C: ThemeContext>(ctx: &mut C) -> Result<Response, ThemeError> {
    if ctx.hooks().has("opml_head", None, None).to_bool() {
        return Err(ThemeError::Unsupported("opml_head callbacks".into()));
    }
    let prefix = ctx.table_prefix();
    let nonempty = ctx.query_column(&format!(
        "SELECT COUNT(*) FROM {prefix}term_taxonomy WHERE taxonomy = 'link_category' AND count > 0"
    ))?;
    if nonempty
        .first()
        .is_some_and(|n| Value::String(n.clone()).to_int() != 0)
    {
        return Err(ThemeError::Unsupported("OPML link outlines".into()));
    }
    let charset = match wprs_options::get(ctx, "blog_charset", None)? {
        Value::String(s) => s,
        _ => return Err(ThemeError::Unsupported("non-string blog_charset".into())),
    };
    let name = page::bloginfo_display(ctx, "name", "blogname")?;
    let name = wprs_feeds::content::esc_attr(ctx, &name)?;
    let created = wprs_php::date::gmdate("D, d M Y H:i:s", ctx.request_time()?)
        .ok_or_else(|| ThemeError::Unsupported("request time outside range".into()))?;
    let generator = wprs_feeds::rss2::the_generator_of(ctx, "comment")?;
    let mut body =
        b"<?xml version=\"1.0\"?>\n<opml version=\"1.0\">\n\t<head>\n\t\t<title>\n\t\tLinks for "
            .to_vec();
    body.extend(name);
    body.extend(b"\t\t</title>\n\t\t<dateCreated>");
    body.extend(created.into_bytes());
    body.extend(b" GMT</dateCreated>\n\t\t");
    body.extend(generator);
    body.extend(b"\t</head>\n\t<body>\n</body>\n</opml>\n");
    Ok(Response {
        status: 200,
        headers: vec![(
            "Content-Type".into(),
            format!("text/xml; charset={}", String::from_utf8_lossy(&charset)),
        )],
        body,
    })
}

/// wp-trackback.php for a GET request (no trackback fields posted): the
/// redirect to the post's permalink.
pub fn trackback<C: ThemeContext>(ctx: &mut C, main: &WpQuery) -> Result<Response, ThemeError> {
    trackback_response(ctx, main, false)
}

/// wp-trackback.php requested directly: wp( array( 'tb' => '1' ) ) without
/// template_redirect, so no Link headers.
pub fn trackback_entry<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
) -> Result<Response, ThemeError> {
    if ctx.hooks().has("wp", None, None).to_bool() {
        return Err(ThemeError::Unsupported(
            "wp action callbacks on wp-trackback.php".into(),
        ));
    }
    trackback_response(ctx, main, true)
}

fn trackback_response<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    entry: bool,
) -> Result<Response, ThemeError> {
    let document_headers =
        |ctx: &mut C, main: &WpQuery| -> Result<Vec<(String, String)>, ThemeError> {
            let headers = document_headers(ctx, main)?;
            Ok(if entry {
                headers
                    .into_iter()
                    .filter(|(name, _)| name != "Link")
                    .collect()
            } else {
                headers
            })
        };
    // Without $_GET['tb_id'] the post ID is the last REQUEST_URI segment.
    let uri = ctx.request_uri();
    let tb_id = wprs_php::functions::parse_str(
        uri.iter()
            .position(|c| *c == b'?')
            .map_or(&b""[..], |at| &uri[at + 1..]),
    )
    .and_then(|get| {
        get.get(&wprs_php::Key::from_bytes(b"tb_id".to_vec()))
            .cloned()
    });
    if tb_id.is_some_and(|v| v.to_bool()) {
        return Err(ThemeError::Unsupported("trackback tb_id requests".into()));
    }
    let last = uri.rsplit(|c| *c == b'/').next().unwrap_or_default();
    let mut post_id = Value::String(last.to_vec()).to_int();
    if main.flags.is_single || main.flags.is_page {
        post_id = main.posts.first().map_or(0, wprs_query::wp_query::post_id);
    }
    if post_id == 0 {
        // trackback_response( 1, __( 'I really need an ID for this to work.' ) ):
        // its header() replaces send_headers' Content-Type in place.
        ctx.theme_state().main = Some(main.clone());
        let mut headers = document_headers(ctx, main)?;
        let charset = match wprs_options::get(ctx, "blog_charset", None)? {
            Value::String(s) => s,
            _ => return Err(ThemeError::Unsupported("non-string blog_charset".into())),
        };
        let content_type = format!("text/xml; charset={}", String::from_utf8_lossy(&charset));
        for header in headers.iter_mut() {
            if header.0.eq_ignore_ascii_case("Content-Type") {
                header.1 = content_type.clone();
            }
        }
        let status = if ctx.theme_state().sent_404 { 404 } else { 200 };
        return Ok(Response {
            status,
            headers,
            body: b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<response>\n<error>1</error>\n<message>I really need an ID for this to work.</message>\n</response>".to_vec(),
        });
    }
    let Some(post) = crate::comments::get_post(ctx, post_id)? else {
        return Err(ThemeError::Unsupported(
            "trackback redirects for missing posts".into(),
        ));
    };
    // If it doesn't look like a trackback at all: wp_redirect( get_permalink() ).
    ctx.theme_state().main = Some(main.clone());
    let mut headers = document_headers(ctx, main)?;
    let location = wprs_feeds::content::get_permalink(ctx, &post)?;
    let location = match wprs_hooks::apply_filters(
        ctx,
        "wp_redirect",
        Value::String(location.clone()),
        &[Value::Int(302)],
    ) {
        Value::String(filtered) if filtered == location => filtered,
        _ => {
            return Err(ThemeError::Unsupported(
                "filtered trackback redirects".into(),
            ));
        }
    };
    if wprs_hooks::apply_filters(
        ctx,
        "wp_redirect_status",
        Value::Int(302),
        &[Value::String(location.clone())],
    ) != Value::Int(302)
    {
        return Err(ThemeError::Unsupported(
            "filtered trackback redirect status".into(),
        ));
    }
    if let Value::String(by) = wprs_hooks::apply_filters(
        ctx,
        "x_redirect_by",
        Value::String(b"WordPress".to_vec()),
        &[Value::Int(302), Value::String(location.clone())],
    ) {
        headers.push((
            "X-Redirect-By".into(),
            String::from_utf8_lossy(&by).into_owned(),
        ));
    }
    headers.push((
        "Location".into(),
        String::from_utf8_lossy(&location).into_owned(),
    ));
    Ok(Response {
        status: 302,
        headers,
        body: Vec::new(),
    })
}

/// WP::send_headers and the priority-11 template_redirect Link headers for a
/// theme document.
pub(crate) fn document_headers<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
) -> Result<Vec<(String, String)>, ThemeError> {
    let mut headers = vec![(
        "Content-Type".to_string(),
        "text/html; charset=UTF-8".to_string(),
    )];
    headers.extend(page::link_headers(ctx, main)?);
    // WP::send_headers: X-Pingback for a singular post that allows pings.
    if main.flags.is_singular
        && !main.flags.is_404
        && let Some(post) = main.posts.first()
        && let Some(header) = comment_feed::pingback_header(ctx, post)?
    {
        headers.push(header);
    }
    // WP::send_headers: nocache for logged-in viewers and protected singulars.
    let sent_404 = ctx.theme_state().sent_404;
    if sent_404
        || ctx.current_user_id() != 0
        || main.flags.is_singular
            && !main.flags.is_404
            && main
                .posts
                .first()
                .is_some_and(|post| !wprs_feeds::content::field(post, "post_password").is_empty())
    {
        headers.push(("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()));
        headers.push((
            "Cache-Control".into(),
            "no-cache, must-revalidate, max-age=0, no-store, private".into(),
        ));
    } else if ctx.current_user_id() == 0 && {
        // Unmoderated comments are only visible for 10 minutes via the hash.
        let get = comments::get_params(ctx)?;
        let nonempty = |name: &str| {
            get.get(&wprs_php::Key::from_bytes(name.as_bytes().to_vec()))
                .is_some_and(Value::to_bool)
        };
        nonempty("unapproved") && nonempty("moderation-hash")
    } {
        let expires = chrono::DateTime::from_timestamp(ctx.request_time()? + 600, 0)
            .ok_or_else(|| ThemeError::Unsupported("request time outside range".into()))?;
        headers.push((
            "Expires".into(),
            expires.format("%a, %d %b %Y %H:%M:%S").to_string(),
        ));
        headers.push((
            "Cache-Control".into(),
            "max-age=600, must-revalidate".into(),
        ));
    }
    Ok(headers)
}
