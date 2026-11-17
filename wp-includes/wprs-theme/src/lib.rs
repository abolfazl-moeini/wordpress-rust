#![forbid(unsafe_code)]
//! Block-theme template resolution (template.php, block-template.php and
//! block-template-utils.php). Bundled HTML is compiled into the Rust product;
//! no PHP files are loaded. Authenticated pages use the request cookie session.
pub mod admin_bar;
mod archives;
mod assets;
mod attachment;
pub mod blocks;
mod button;
mod canonical;
pub mod canvas;
pub mod comment_feed;
pub mod comments;
mod date;
mod excerpt;
mod files;
mod fixture_blocks;
mod font_face;
pub mod global_styles;
mod latest_comments;
mod latest_posts;
pub mod layout;
mod navigation;
mod navigation_items;
pub mod page;
pub mod patterns;
mod patterns_twentytwentythree;
mod post_navigation;
mod query_loop;
mod redirect;
mod search;
pub mod stylesheet;
mod supports;
pub mod template;
mod terms;
pub mod theme_json;
pub mod themes;
mod typography;
pub mod variations;
mod widget_blocks;

use std::fmt;
use wprs_feeds::{FeedContext, Response};
use wprs_php::Value;
use wprs_query::wp_query::WpQuery;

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
    pub template_id: String,
    pub admin_bar: bool,
    pub mobile: bool,
    pub rendering_content: Vec<i64>,
    pub rendering_patterns: Vec<String>,
    pub rendering_parts: Vec<String>,
    pub rendering_latest_posts: Vec<i64>,
    pub latest_posts_excerpt_length: i64,
    pub duotone_enabled: Option<bool>,
    pub global_data: Option<std::sync::Arc<serde_json::Value>>,
    pub layout_styles: layout::StyleStore,
    pub navigation_names: Vec<(Vec<u8>, usize)>,
    pub inside_navigation: usize,
    /// block_core_page_list_build_css_colors overlay classes from the
    /// enclosing navigation block's context.
    pub navigation_overlay_classes: Vec<u8>,
    pub unique_id: usize,
    pub navigation_module: bool,
    /// Inline CSS for the block-style-variation-styles handle, in order.
    pub variation_styles: Vec<String>,
    /// Request cache of the merged theme.json raw data.
    pub merged_data: Option<std::sync::Arc<serde_json::Value>>,
    /// Comment-template globals ($comment_alt, $comment_thread_alt, $comment_depth).
    pub comments: comments::CommentState,
    /// wp_enqueue_script() requests from rendered blocks, in order.
    pub enqueued_scripts: Vec<String>,
}
pub trait ThemeContext: FeedContext {
    fn theme_state(&mut self) -> &mut ThemeState;
    /// `$_COOKIE` for the current request, as (name, value) pairs.
    fn request_cookies(&self) -> Vec<(Vec<u8>, Vec<u8>)>;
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
}

pub fn process_interactivity<C: ThemeContext>(
    ctx: &mut C,
    block: &wprs_blocks::Block,
    content: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    navigation::process(ctx, block, content)
}

/// media.php::wp_get_attachment_image( $id, $size ), for
/// FeedContext::attachment_image (prepend_attachment in the_content).
pub fn wp_get_attachment_image<C: ThemeContext>(
    ctx: &mut C,
    id: i64,
    size: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    attachment::wp_get_attachment_image(ctx, id, size)
}

/// canonical.php::redirect_canonical as hooked to template_redirect, for
/// callbacks registered after it on the same priority (render_sitemaps).
pub fn redirect_canonical<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
) -> Result<Option<Response>, ThemeError> {
    redirect::redirect_canonical(ctx, main)
}

pub fn serve<C: ThemeContext>(ctx: &mut C, main: &WpQuery) -> Result<Response, ThemeError> {
    // WP_Query::get_posts: update_post_caches() primes the main query's terms.
    wprs_feeds::terms::prime_post_terms(ctx, &main.posts)?;
    if let Some(response) = redirect::redirect_canonical(ctx, main)? {
        return Ok(response);
    }
    // wp_redirect_admin_locations runs at priority 1000, after
    // rest_output_link_header and wp_shortlink_header (priority 11) sent
    // their Link headers.
    if let Some(target) = redirect::redirect_admin_locations(ctx, main)? {
        let links = page::link_headers(ctx, main)?;
        if let Some(mut response) = canonical::wp_redirect(ctx, main, &target, 302)? {
            let at = response
                .headers
                .iter()
                .position(|(name, _)| name == "Location" || name == "X-Redirect-By")
                .unwrap_or(response.headers.len());
            for (offset, header) in links.into_iter().enumerate() {
                response.headers.insert(at + offset, header);
            }
            return Ok(response);
        }
        // wp_redirect() returned false and the callback still exits.
        return Err(ThemeError::Unsupported(
            "admin location redirect with an empty location".into(),
        ));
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
    let body = page::render(ctx, main)?;
    let mut headers = vec![(
        "Content-Type".to_string(),
        "text/html; charset=UTF-8".to_string(),
    )];
    headers.extend(page::link_headers(ctx, main)?);
    // WP::handle_404 bails when WP_Query::parse_query already called set_404()
    // for its own '404' error (a negative p, an impossible date): no 404
    // status or nocache headers go out then, unless WP::send_headers sent them
    // for an error WP::parse_request put in the main query's vars.
    let error_404 = |vars: &wprs_php::PhpArray| {
        matches!(
            vars.get(&wprs_php::Key::from_bytes(b"error".to_vec())),
            Some(Value::String(s)) if s == b"404"
        )
    };
    let status_404 = main.flags.is_404 && !(error_404(&main.vars) && !error_404(&main.query));
    // WP::send_headers: nocache for logged-in viewers and protected singulars.
    if status_404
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
    }
    let status = if status_404 { 404 } else { 200 };
    Ok(Response {
        status,
        headers,
        body,
    })
}
