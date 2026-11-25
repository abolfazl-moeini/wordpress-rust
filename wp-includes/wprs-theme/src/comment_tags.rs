//! comment-template.php tags that return or print one field of a comment:
//! `get_comment_ID`, `comment_ID`, `get_comment_author_IP`, `comment_author_IP`,
//! `get_comment_author_email`, `comment_author_email`,
//! `get_comment_author_email_link`, `comment_author_email_link`,
//! `get_comment_author_url_link`, `comment_author_url_link`, `comment_author_url`,
//! `comment_author`, `get_comment_author_link`, `comment_author_link`,
//! `comment_type`, `comment_date` and `pings_open`.
//!
//! Each takes the comment (or post) row PHP would resolve with `get_comment()`
//! from its argument or the global `$comment`; the echoing tags append to the
//! innermost output buffer.
use crate::classic::echo;
use crate::comments::{self as c, comment_value, esc_html, field, filter, filter_string, text};
use crate::{ThemeContext, ThemeError};
use std::sync::Arc;
use wprs_feeds::content;
use wprs_formatting::strings::{Mt19937, antispambot_seeded};
use wprs_hooks::{Callback, Registry};
use wprs_php::Value;
use wprs_query::{Row, wp_query::post_id};

/// The generator `antispambot()` draws from (`mt_rand()`), seeded on first use
/// as PHP seeds it, or explicitly with [`seed_rng`].
#[derive(Default)]
pub struct CommentRng(Option<Mt19937>);

impl std::fmt::Debug for CommentRng {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CommentRng")
    }
}

/// `mt_srand( $seed )`.
pub fn seed_rng<C: ThemeContext>(ctx: &mut C, seed: u32) {
    ctx.theme_state().features.get_mut::<CommentRng>().0 = Some(Mt19937::new(seed));
}

fn antispambot_cb<C: ThemeContext>(ctx: &mut C, args: &[Value]) -> Value {
    let email = args.first().map(Value::to_string_bytes).unwrap_or_default();
    let state = ctx.theme_state().features.get_mut::<CommentRng>();
    let rng = state.0.get_or_insert_with(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() ^ (d.as_secs() as u32));
        Mt19937::new(nanos)
    });
    Value::String(antispambot_seeded(&email, 0, rng))
}

/// default-filters.php: `add_filter( 'comment_email', 'antispambot' )`.
pub fn register_defaults<C: ThemeContext + 'static>(registry: &mut Registry<C>) {
    registry.add(
        "comment_email",
        "antispambot",
        10,
        Callback {
            function: Arc::new(antispambot_cb::<C>),
            accepted_args: 1,
        },
    );
}

/// PHP `empty()` for a string field: `''` and `'0'`.
fn empty(value: &[u8]) -> bool {
    value.is_empty() || value == b"0"
}

fn replace_all(haystack: &[u8], needle: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(haystack.len());
    let mut at = 0;
    while at < haystack.len() {
        if haystack[at..].starts_with(needle) {
            out.extend_from_slice(with);
            at += needle.len();
        } else {
            out.push(haystack[at]);
            at += 1;
        }
    }
    out
}

fn id_arg(comment: &Row) -> Value {
    text(&field(comment, "comment_ID"))
}

/// get_comment_ID().
pub fn get_comment_id<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, ThemeError> {
    let mut id = field(comment, "comment_ID");
    if empty(&id) {
        id = b"0".to_vec();
    }
    filter_string(ctx, "get_comment_ID", &id, &[comment_value(comment)])
}

/// comment_ID().
pub fn comment_id<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<(), ThemeError> {
    let id = get_comment_id(ctx, comment)?;
    echo(ctx, id);
    Ok(())
}

/// get_comment_author_IP().
pub fn get_comment_author_ip<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
) -> Result<Vec<u8>, ThemeError> {
    filter_string(
        ctx,
        "get_comment_author_IP",
        &field(comment, "comment_author_IP"),
        &[id_arg(comment), comment_value(comment)],
    )
}

/// comment_author_IP().
pub fn comment_author_ip<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<(), ThemeError> {
    let ip = get_comment_author_ip(ctx, comment)?;
    let escaped = esc_html(ctx, &ip)?;
    echo(ctx, escaped);
    Ok(())
}

/// get_comment_author_email().
pub fn get_comment_author_email<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
) -> Result<Vec<u8>, ThemeError> {
    filter_string(
        ctx,
        "get_comment_author_email",
        &field(comment, "comment_author_email"),
        &[id_arg(comment), comment_value(comment)],
    )
}

/// comment_author_email().
pub fn comment_author_email<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<(), ThemeError> {
    let email = get_comment_author_email(ctx, comment)?;
    let filtered = filter_string(ctx, "author_email", &email, &[id_arg(comment)])?;
    echo(ctx, filtered);
    Ok(())
}

/// get_comment_author_email_link( $link_text, $before, $after, $comment ).
pub fn get_comment_author_email_link<C: ThemeContext>(
    ctx: &mut C,
    link_text: &[u8],
    before: &[u8],
    after: &[u8],
    comment: &Row,
) -> Result<Vec<u8>, ThemeError> {
    let email = filter_string(
        ctx,
        "comment_email",
        &field(comment, "comment_author_email"),
        &[comment_value(comment)],
    )?;
    if empty(&email) || email == b"@" {
        return Ok(Vec::new());
    }
    let display = if link_text.is_empty() {
        &email[..]
    } else {
        link_text
    };
    let mut mailto = b"mailto:".to_vec();
    mailto.extend_from_slice(&email);
    let href = content::esc_url(ctx, &mailto)?;
    let label = esc_html(ctx, display)?;
    let mut link = before.to_vec();
    link.extend_from_slice(b"<a href=\"");
    link.extend_from_slice(&href);
    link.extend_from_slice(b"\">");
    link.extend_from_slice(&label);
    link.extend_from_slice(b"</a>");
    link.extend_from_slice(after);
    Ok(link)
}

/// comment_author_email_link( $link_text, $before, $after, $comment ).
pub fn comment_author_email_link<C: ThemeContext>(
    ctx: &mut C,
    link_text: &[u8],
    before: &[u8],
    after: &[u8],
    comment: &Row,
) -> Result<(), ThemeError> {
    let link = get_comment_author_email_link(ctx, link_text, before, after, comment)?;
    if !empty(&link) {
        echo(ctx, link);
    }
    Ok(())
}

/// get_comment_author_url_link( $link_text, $before, $after, $comment ).
pub fn get_comment_author_url_link<C: ThemeContext>(
    ctx: &mut C,
    link_text: &[u8],
    before: &[u8],
    after: &[u8],
    comment: &Row,
) -> Result<Vec<u8>, ThemeError> {
    let url = c::comment_author_url(ctx, comment)?;
    let display = if link_text.is_empty() {
        &url[..]
    } else {
        link_text
    };
    let display = replace_all(display, b"http://www.", b"");
    let mut display = replace_all(&display, b"http://", b"");
    if display.ends_with(b"/") {
        display.pop();
    }
    let mut link = before.to_vec();
    link.extend_from_slice(b"<a href=\"");
    link.extend_from_slice(&url);
    link.extend_from_slice(b"\" rel=\"external\">");
    link.extend_from_slice(&display);
    link.extend_from_slice(b"</a>");
    link.extend_from_slice(after);
    filter_string(ctx, "get_comment_author_url_link", &link, &[])
}

/// comment_author_url_link( $link_text, $before, $after, $comment ).
pub fn comment_author_url_link<C: ThemeContext>(
    ctx: &mut C,
    link_text: &[u8],
    before: &[u8],
    after: &[u8],
    comment: &Row,
) -> Result<(), ThemeError> {
    let link = get_comment_author_url_link(ctx, link_text, before, after, comment)?;
    echo(ctx, link);
    Ok(())
}

/// comment_author_url().
pub fn comment_author_url_echo<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
) -> Result<(), ThemeError> {
    let url = c::comment_author_url(ctx, comment)?;
    let filtered = filter_string(ctx, "comment_url", &url, &[id_arg(comment)])?;
    echo(ctx, filtered);
    Ok(())
}

/// comment_author().
pub fn comment_author_echo<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<(), ThemeError> {
    let author = c::comment_author(ctx, comment)?;
    let filtered = filter_string(ctx, "comment_author", &author, &[id_arg(comment)])?;
    echo(ctx, filtered);
    Ok(())
}

/// get_comment_author_link().
pub fn get_comment_author_link<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
) -> Result<Vec<u8>, ThemeError> {
    let url = c::comment_author_url(ctx, comment)?;
    let author = c::comment_author(ctx, comment)?;
    let link = if empty(&url) || url == b"http://" {
        author.clone()
    } else {
        let mut rel: Vec<&[u8]> = vec![b"ugc"];
        if !wprs_feeds::clickable::is_internal_link(ctx, &url)? {
            rel.extend([&b"external"[..], b"nofollow"]);
        }
        let rel = content::esc_attr(ctx, &rel.join(&b' '))?;
        let mut link = b"<a href=\"".to_vec();
        link.extend_from_slice(&url);
        link.extend_from_slice(b"\" class=\"url\" rel=\"");
        link.extend_from_slice(&rel);
        link.extend_from_slice(b"\">");
        link.extend_from_slice(&author);
        link.extend_from_slice(b"</a>");
        link
    };
    filter_string(
        ctx,
        "get_comment_author_link",
        &link,
        &[text(&author), id_arg(comment)],
    )
}

/// comment_author_link().
pub fn comment_author_link<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<(), ThemeError> {
    let link = get_comment_author_link(ctx, comment)?;
    echo(ctx, link);
    Ok(())
}

/// comment_type( $comment_text, $trackback_text, $pingback_text ); `None` is PHP `false`.
pub fn comment_type<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
    comment_text: Option<&[u8]>,
    trackback_text: Option<&[u8]>,
    pingback_text: Option<&[u8]>,
) -> Result<(), ThemeError> {
    let kind = c::comment_type(ctx, comment)?;
    let out = match &kind[..] {
        b"trackback" => trackback_text.unwrap_or(b"Trackback"),
        b"pingback" => pingback_text.unwrap_or(b"Pingback"),
        _ => comment_text.unwrap_or(b"Comment"),
    };
    echo(ctx, out);
    Ok(())
}

/// comment_date( $format, $comment_id ).
pub fn comment_date<C: ThemeContext>(
    ctx: &mut C,
    format: &str,
    comment: &Row,
) -> Result<(), ThemeError> {
    let date = c::comment_date(ctx, format, comment)?;
    echo(ctx, date);
    Ok(())
}

/// pings_open( $post ).
pub fn pings_open<C: ThemeContext>(ctx: &mut C, post: Option<&Row>) -> Result<Value, ThemeError> {
    let open = post.is_some_and(|post| field(post, "ping_status") == b"open");
    let id = post.map_or(0, post_id);
    filter(ctx, "pings_open", Value::Bool(open), &[Value::Int(id)])
}
