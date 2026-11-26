//! Embed template helpers of `wp-includes/embed.php`: `wp_embed_excerpt_more`,
//! `print_embed_sharing_button`, `print_embed_comments_button`, `the_excerpt_embed`,
//! `the_embed_site_title`, `wp_maybe_enqueue_oembed_host_js`, `wp_oembed_add_host_js` and
//! `enqueue_embed_scripts`.
//!
//! The query and post state the PHP reads through globals (`is_404()`, `get_permalink()`,
//! `get_comments_number()` ...) are explicit parameters in [`EmbedPost`] and [`EmbedPage`].

use wprs_formatting::escaping::{EscapeContext, esc_html};
use wprs_formatting::url::{UrlContext, esc_url};
use wprs_hooks::{HookContext, apply_filters, do_action};
use wprs_php::Value;

fn s(text: &[u8]) -> Value {
    Value::String(text.to_vec())
}

/// The query flags the helpers read.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmbedPage {
    pub is_404: bool,
    pub is_embed: bool,
}

/// The global post, as the template tags see it.
#[derive(Debug, Clone, Default)]
pub struct EmbedPost {
    /// `get_permalink()`.
    pub permalink: Vec<u8>,
    /// `get_the_title()`.
    pub title: Vec<u8>,
    /// `get_comments_number()` after its filter.
    pub comments_number: i64,
    /// `comments_open()` after its filter.
    pub comments_open: bool,
}

fn url_display<C: UrlContext>(ctx: &mut C, url: &[u8]) -> Vec<u8> {
    esc_url(ctx, s(url), Value::Null, s(b"display"))
        .map(|v| v.to_string_bytes())
        .unwrap_or_default()
}

/// `wp_embed_excerpt_more( $more_string )`.
pub fn wp_embed_excerpt_more<C: UrlContext>(
    ctx: &mut C,
    page: EmbedPage,
    post: &EmbedPost,
    more_string: Value,
) -> Value {
    if !page.is_embed {
        return more_string;
    }
    let mut link = b"<a href=\"".to_vec();
    link.extend_from_slice(&url_display(ctx, &post.permalink));
    link.extend_from_slice(b"\" class=\"wp-embed-more\" target=\"_top\">Continue reading <span class=\"screen-reader-text\">");
    link.extend_from_slice(&post.title);
    link.extend_from_slice(b"</span></a>");
    let mut out = b" &hellip; ".to_vec();
    out.extend_from_slice(&link);
    Value::String(out)
}

/// `print_embed_sharing_button()`.
pub fn print_embed_sharing_button(page: EmbedPage) -> Vec<u8> {
    if page.is_404 {
        return Vec::new();
    }
    b"\t<div class=\"wp-embed-share\">\n\t\t<button type=\"button\" class=\"wp-embed-share-dialog-open\" aria-label=\"Open sharing dialog\">\n\t\t\t<span class=\"dashicons dashicons-share\"></span>\n\t\t</button>\n\t</div>\n\t".to_vec()
}

/// `number_format_i18n( $number )` for the English locale and no decimals.
fn number_format_i18n(number: i64) -> Vec<u8> {
    let digits = number.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if number < 0 {
        out.insert(0, '-');
    }
    out.into_bytes()
}

/// `print_embed_comments_button()`. `comments_link` is `get_comments_link()`.
pub fn print_embed_comments_button<C: UrlContext>(
    ctx: &mut C,
    page: EmbedPage,
    post: &EmbedPost,
    comments_link: &[u8],
) -> Vec<u8> {
    if page.is_404 || !(post.comments_number != 0 || post.comments_open) {
        return Vec::new();
    }
    let mut out = b"\t<div class=\"wp-embed-comments\">\n\t\t<a href=\"".to_vec();
    out.extend_from_slice(&url_display(ctx, comments_link));
    out.extend_from_slice(b"\" target=\"_top\">\n\t\t\t<span class=\"dashicons dashicons-admin-comments\"></span>\n\t\t\t");
    out.extend_from_slice(&number_format_i18n(post.comments_number));
    out.extend_from_slice(if post.comments_number == 1 {
        b" <span class=\"screen-reader-text\">Comment</span>".as_slice()
    } else {
        b" <span class=\"screen-reader-text\">Comments</span>".as_slice()
    });
    out.extend_from_slice(b"\t\t</a>\n\t</div>\n\t");
    out
}

/// `the_excerpt_embed()`; `excerpt` is `get_the_excerpt()`. The default `wptexturize`, `convert_chars`,
/// `wpautop` ... filters of the hook are registered by the caller (the oracle clears them).
pub fn the_excerpt_embed<C: HookContext>(ctx: &mut C, excerpt: Value) -> Vec<u8> {
    apply_filters(ctx, "the_excerpt_embed", excerpt, &[]).to_string_bytes()
}

/// `the_embed_site_title()`. `icon_32` and `icon_64` are `get_site_icon_url( 32|64, $fallback )`.
pub fn the_embed_site_title<C: HookContext + UrlContext + EscapeContext>(
    ctx: &mut C,
    icon_32: &[u8],
    icon_64: &[u8],
    home_url: &[u8],
    blogname: &[u8],
) -> Vec<u8> {
    let mut icon_img = Vec::new();
    if !icon_32.is_empty() && icon_32 != b"0" {
        let srcset = if !icon_64.is_empty() && icon_64 != b"0" && icon_32 != icon_64 {
            let mut v = b" srcset=\"".to_vec();
            v.extend_from_slice(&url_display(ctx, icon_64));
            v.extend_from_slice(b" 2x\"");
            v
        } else {
            Vec::new()
        };
        icon_img.extend_from_slice(b"<img src=\"");
        icon_img.extend_from_slice(&url_display(ctx, icon_32));
        icon_img.push(b'"');
        icon_img.extend_from_slice(&srcset);
        icon_img.extend_from_slice(
            b" width=\"32\" height=\"32\" alt=\"\" class=\"wp-embed-site-icon\" />",
        );
    }
    let name = esc_html(ctx, blogname)
        .map(|v| v.to_string_bytes())
        .unwrap_or_default();
    let mut title = b"<a href=\"".to_vec();
    title.extend_from_slice(&url_display(ctx, home_url));
    title.extend_from_slice(b"\" target=\"_top\">");
    title.extend_from_slice(&icon_img);
    title.extend_from_slice(b"<span>");
    title.extend_from_slice(&name);
    title.extend_from_slice(b"</span></a>");
    let mut wrapped = b"<div class=\"wp-embed-site-title\">".to_vec();
    wrapped.extend_from_slice(&title);
    wrapped.extend_from_slice(b"</div>");
    apply_filters(ctx, "embed_site_title_html", Value::String(wrapped), &[]).to_string_bytes()
}

/// `wp_maybe_enqueue_oembed_host_js( $html )`: the HTML and whether `wp-embed` is enqueued.
/// `has_host_action` is `has_action( 'wp_head', 'wp_oembed_add_host_js' )`.
pub fn wp_maybe_enqueue_oembed_host_js(html: &[u8], has_host_action: bool) -> (Vec<u8>, bool) {
    let enqueue = has_host_action
        && wprs_php::pcre::preg_match(b"/<blockquote\\s[^>]*?wp-embedded-content/", html)
            .ok()
            .flatten()
            .is_some();
    (html.to_vec(), enqueue)
}

/// `enqueue_embed_scripts()`: fires the `enqueue_embed_scripts` action.
pub fn enqueue_embed_scripts<C: HookContext>(ctx: &mut C) {
    do_action(ctx, "enqueue_embed_scripts", &[]);
}
