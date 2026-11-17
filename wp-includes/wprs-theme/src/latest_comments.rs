//! blocks/latest-comments.php: render_block_core_latest_comments and
//! wp_latest_comments_draft_or_post_title, with the get_comments query
//! (WP_Comment_Query for `number`, `status => approve`, `post_status =>
//! publish`), get_comment_excerpt, get_comment_text and date_i18n pieces it
//! calls. Filtered query arguments, localized strings and comment feeds with
//! reply prefixes refuse.
use crate::blocks::{escaped, wrap, wrapper};
use crate::comments::{
    comment_author, comment_author_url, comment_link, comment_value, field, filter, filter_string,
    get_avatar, get_post, int, option_bytes, require_unhooked, string, text,
};
use crate::widget_blocks::attr;
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_php::{PhpArray, Value};
use wprs_query::Row;

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn pcre(error: impl std::fmt::Debug) -> ThemeError {
    ThemeError::Unsupported(format!("regular expression failure: {error:?}"))
}

/// The hooks get_comments would run for this query; any callback refuses.
const QUERY_HOOKS: [&str; 9] = [
    "widget_comments_args",
    "get_comment",
    "pre_get_comments",
    "parse_comment_query",
    "comments_pre_query",
    "comments_clauses",
    "the_comments",
    "found_comments_query",
    "found_comments",
];

/// get_comments( array( 'number' => $n, 'status' => 'approve',
/// 'post_status' => 'publish' ) ): WP_Comment_Query::get_comment_ids then
/// _prime_comment_caches and get_comment for each ID, in ID-query order.
fn get_comments<C: ThemeContext>(ctx: &mut C, number: &Value) -> Result<Vec<Row>, ThemeError> {
    require_unhooked(ctx, &QUERY_HOOKS)?;
    let prefix = ctx.table_prefix();
    // absint( $this->query_vars['number'] ); 'paged' defaults to 1.
    let number = match number {
        Value::Int(_) | Value::Float(_) | Value::String(_) | Value::Bool(_) | Value::Null => {
            number.to_int().unsigned_abs()
        }
        _ => return unsupported("non-scalar latest-comments commentsToShow"),
    };
    let limits = if number != 0 {
        format!("LIMIT 0,{number}")
    } else {
        String::new()
    };
    let ids = ctx.query_column(&format!(
        "SELECT  {prefix}comments.comment_ID FROM {prefix}comments JOIN {prefix}posts ON {prefix}posts.ID = {prefix}comments.comment_post_ID WHERE ( comment_approved = '1' ) AND comment_type NOT IN ('note') AND  {prefix}posts.post_status IN ('publish') ORDER BY {prefix}comments.comment_date_gmt DESC {limits}"
    ))?;
    let ids: Vec<i64> = ids.iter().map(|id| int(id)).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let rows = ctx.query_rows(&format!(
        "SELECT {prefix}comments.* FROM {prefix}comments WHERE comment_ID IN ({list})"
    ))?;
    let mut comments = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(row) = rows.iter().find(|row| int(&field(row, "comment_ID")) == id) {
            comments.push(row.clone());
        }
    }
    Ok(comments)
}

/// get_comment_excerpt( $comment ).
fn comment_excerpt<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
    post: Option<&Row>,
) -> Result<Vec<u8>, ThemeError> {
    // post_password_required() is false when get_post() finds nothing.
    let protected = match post {
        Some(post) => content::post_password_required(ctx, post),
        None => false,
    };
    let comment_text = if protected {
        b"Password protected".to_vec()
    } else {
        let flat: Vec<u8> = field(comment, "comment_content")
            .into_iter()
            .map(|c| if c == b'\n' || c == b'\r' { b' ' } else { c })
            .collect();
        wprs_php::tags::strip_tags(&flat)
    };
    let length = filter(ctx, "comment_excerpt_length", Value::Int(20), &[])?.to_int();
    let excerpt =
        wprs_formatting::chars::wp_trim_words(ctx, &comment_text, length, Some(b"&hellip;"))
            .map_err(pcre)?;
    filter_string(
        ctx,
        "get_comment_excerpt",
        &excerpt,
        &[text(&field(comment, "comment_ID")), comment_value(comment)],
    )
}

/// get_comment_text( $comment ) outside comment feeds.
fn comment_text<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, ThemeError> {
    let comment_feed = ctx
        .theme_state()
        .main
        .as_ref()
        .is_some_and(|main| main.flags.is_comment_feed);
    if comment_feed && int(&field(comment, "comment_parent")) != 0 {
        return unsupported("comment feed reply prefixes in latest comments");
    }
    let value = filter(
        ctx,
        "get_comment_text",
        text(&field(comment, "comment_content")),
        &[comment_value(comment), Value::Array(PhpArray::new())],
    )?;
    string(value, "get_comment_text")
}

/// date_i18n( get_option( 'date_format' ), get_comment_date( 'U', $comment ) ).
fn comment_date_i18n<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, ThemeError> {
    // get_comment_date( 'U' ) returns the local timestamp with offset through
    // the get_comment_date filter; date_i18n reverses it into the local time.
    require_unhooked(ctx, &["get_comment_date", "wp_date", "date_i18n"])?;
    let format = crate::date::date_format(ctx)?;
    if format == "U" {
        return unsupported("timestamp date_format in latest comments");
    }
    let date = crate::date::post_datetime(ctx, &field(comment, "comment_date"))?;
    Ok(crate::date::format(ctx, &date, &format)?.into_bytes())
}

/// render_block_core_latest_comments.
pub(crate) fn render<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    let locale = option_bytes(ctx, "WPLANG")?;
    if !locale.is_empty() && locale != b"en_US" {
        return unsupported("localized latest-comments strings");
    }
    // Backward compatibility: the old displayExcerpt attribute wins.
    let display_content = match crate::blocks::attribute(block, &["displayExcerpt"]) {
        Some(value) if !matches!(value, Value::Null) => Value::String(if value.to_bool() {
            b"excerpt".to_vec()
        } else {
            b"none".to_vec()
        }),
        _ => match attr(block, "displayContent") {
            Some(value) if !matches!(value, Value::Null) => value,
            _ => Value::String(b"excerpt".to_vec()),
        },
    };
    let is = |name: &[u8]| matches!(&display_content, Value::String(s) if s == name);
    let display_avatar = attr(block, "displayAvatar").is_some_and(|v| v.to_bool());
    let display_date = attr(block, "displayDate").is_some_and(|v| v.to_bool());
    let number = attr(block, "commentsToShow").unwrap_or(Value::Null);
    let comments = get_comments(ctx, &number)?;

    let mut items = Vec::new();
    // _prime_post_caches only fills caches; it has no output.
    for comment in &comments {
        items.extend(b"<li class=\"wp-block-latest-comments__comment\">");
        if display_avatar {
            // get_avatar's loading attributes depend on doing_filter(
            // 'the_content' ), which the avatar helper reads from the
            // post-content render stack.
            if ctx.hooks().doing(Some("the_content"))
                && ctx.theme_state().rendering_content.is_empty()
            {
                return unsupported(
                    "latest-comments avatars inside the_content outside post-content",
                );
            }
            let avatar = get_avatar(
                ctx,
                comment,
                48,
                b"",
                b"wp-block-latest-comments__comment-avatar",
            )?;
            if !avatar.is_empty() && avatar != b"0" {
                items.extend(avatar);
            }
        }
        items.extend(b"<article>");
        items.extend(b"<footer class=\"wp-block-latest-comments__comment-meta\">");
        let mut author_url = comment_author_url(ctx, comment)?;
        let user = int(&field(comment, "user_id"));
        if (author_url.is_empty() || author_url == b"0") && user != 0 {
            author_url = wprs_feeds::permalinks::get_author_posts_url(ctx, user, b"")?;
        }
        let author = comment_author(ctx, comment)?;
        let author_markup = if !author_url.is_empty() && author_url != b"0" {
            [
                b"<a class=\"wp-block-latest-comments__comment-author\" href=\"".as_slice(),
                &content::esc_url(ctx, &author_url)?,
                b"\">",
                &author,
                b"</a>",
            ]
            .concat()
        } else {
            [
                b"<span class=\"wp-block-latest-comments__comment-author\">".as_slice(),
                &author,
                b"</span>",
            ]
            .concat()
        };
        let link = comment_link(ctx, comment)?;
        let post = get_post(ctx, int(&field(comment, "comment_post_ID")))?;
        // wp_latest_comments_draft_or_post_title( $comment->comment_post_ID ).
        let mut title = match &post {
            Some(post) => content::get_the_title(ctx, post)?,
            None => return unsupported("latest comments without a post"),
        };
        if title.is_empty() || title == b"0" {
            title = b"(no title)".to_vec();
        }
        let post_title = [
            b"<a class=\"wp-block-latest-comments__comment-link\" href=\"".as_slice(),
            &content::esc_url(ctx, &link)?,
            b"\">",
            &title,
            b"</a>",
        ]
        .concat();
        // __( '%1$s on %2$s' ).
        items.extend(author_markup);
        items.extend(b" on ");
        items.extend(post_title);
        if display_date {
            let datetime = crate::comments::comment_date(ctx, "c", comment)?;
            let local = comment_date_i18n(ctx, comment)?;
            items.extend(b"<time datetime=\"");
            items.extend(escaped(ctx, &datetime)?);
            items.extend(b"\" class=\"wp-block-latest-comments__comment-date\">");
            items.extend(local);
            items.extend(b"</time>");
        }
        items.extend(b"</footer>");
        if is(b"full") {
            let protected = match &post {
                Some(post) => content::post_password_required(ctx, post),
                None => false,
            };
            let comment_text = if protected {
                b"Password protected".to_vec()
            } else {
                comment_text(ctx, comment)?
            };
            items.extend(b"<div class=\"wp-block-latest-comments__comment-excerpt\">");
            items.extend(wprs_formatting::autop::wpautop(&comment_text, true).map_err(pcre)?);
            items.extend(b"</div>");
        } else if is(b"excerpt") {
            let excerpt = comment_excerpt(ctx, comment, post.as_ref())?;
            items.extend(b"<div class=\"wp-block-latest-comments__comment-excerpt\">");
            items.extend(wprs_formatting::autop::wpautop(&excerpt, true).map_err(pcre)?);
            items.extend(b"</div>");
        }
        items.extend(b"</article></li>");
    }

    let mut classnames: Vec<&[u8]> = Vec::new();
    if display_avatar {
        classnames.push(b"has-avatars");
    }
    if display_date {
        classnames.push(b"has-dates");
    }
    if !is(b"none") {
        classnames.push(b"has-excerpts");
    }
    if comments.is_empty() {
        classnames.push(b"no-comments");
    }
    let attributes = wrapper(ctx, block, &classnames.join(&b' '))?;
    Ok(if comments.is_empty() {
        wrap("div", &attributes, b"No comments to show.")
    } else {
        wrap("ol", &attributes, &items)
    })
}
