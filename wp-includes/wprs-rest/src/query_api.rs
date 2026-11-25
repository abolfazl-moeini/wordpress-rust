//! `wp-includes/query.php::wp_old_slug_redirect()`: the redirect target it
//! would send with `wp_redirect( $link, 301 )`.

use crate::{RestContext, RestError};
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::{query_tags, wp_query::WpQuery};

fn query_var(query: &WpQuery, name: &str) -> Value {
    query_tags::get_query_var(
        query,
        &Value::String(name.as_bytes().to_vec()),
        &Value::String(Vec::new()),
    )
}

/// The URL `wp_old_slug_redirect()` redirects to, or `None` when it returns
/// without redirecting.
pub fn wp_old_slug_redirect_link<C: RestContext>(
    ctx: &mut C,
    query: &WpQuery,
) -> Result<Option<Vec<u8>>, RestError> {
    let name = query_var(query, "name");
    if !query.flags.is_404 || matches!(&name, Value::String(s) if s.is_empty()) {
        return Ok(None);
    }
    let mut post_type = if query_var(query, "post_type").to_bool() {
        query_var(query, "post_type")
    } else if query_var(query, "attachment").to_bool() {
        Value::String(b"attachment".to_vec())
    } else if query_var(query, "pagename").to_bool() {
        Value::String(b"page".to_vec())
    } else {
        Value::String(b"post".to_vec())
    };
    if let Value::Array(list) = &post_type {
        if list.iter().count() > 1 {
            return Ok(None);
        }
        let first = list
            .iter()
            .next()
            .map_or(Value::Bool(false), |(_, v)| v.clone());
        post_type = first;
    }
    if wprs_model::post_api::is_post_type_hierarchical(&post_type) {
        return Ok(None);
    }
    let kind = post_type.to_string_bytes();
    let mut id = query_tags::find_post_by_old_slug(ctx, query, &kind)?;
    if id == 0 {
        id = query_tags::find_post_by_old_date(ctx, query, &kind)?;
    }
    let id = apply_filters(ctx, "old_slug_redirect_post_id", Value::Int(id), &[]).to_int();
    if id == 0 {
        return Ok(None);
    }
    let Some(row) = crate::posts::get_post(ctx, id)? else {
        return Ok(None);
    };
    let mut link =
        wprs_feeds::permalinks::get_permalink(ctx, &row).map_err(|_| RestError::Database)?;
    let paged = query_var(query, "paged");
    if paged.to_float() > 1.0 {
        let mut next = wprs_formatting::strings::trailingslashit(&link);
        next.extend_from_slice(b"page/");
        next.extend_from_slice(&paged.to_string_bytes());
        link = wprs_feeds::permalinks::user_trailingslashit(ctx, next, "")
            .map_err(|_| RestError::Database)?;
    } else if query.flags.is_embed {
        let mut next = wprs_formatting::strings::trailingslashit(&link);
        next.extend_from_slice(b"embed");
        link = wprs_feeds::permalinks::user_trailingslashit(ctx, next, "")
            .map_err(|_| RestError::Database)?;
    }
    let link = apply_filters(ctx, "old_slug_redirect_url", Value::String(link), &[]);
    if !link.to_bool() {
        return Ok(None);
    }
    Ok(Some(link.to_string_bytes()))
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

/// `wp-includes/post.php::is_local_attachment( $url )`.
pub fn is_local_attachment<C: RestContext>(ctx: &mut C, url: &[u8]) -> Result<bool, RestError> {
    let home =
        wprs_feeds::links::home_url(ctx, b"", Value::Null).map_err(|_| RestError::Database)?;
    if !contains(url, &home) {
        return Ok(false);
    }
    let attachment_url = wprs_feeds::links::home_url(ctx, b"/?attachment_id=", Value::Null)
        .map_err(|_| RestError::Database)?;
    if contains(url, &attachment_url) {
        return Ok(true);
    }
    let id = crate::oembed::url_to_postid(ctx, url)?;
    if id != 0
        && let Some(post) = crate::posts::get_post(ctx, id)?
    {
        return Ok(wprs_query::wp_query::post_field(&post, "post_type") == Some(b"attachment"));
    }
    Ok(false)
}

/// `wp-includes/post.php::wp_get_attachment_thumb_url( $post_id )`.
pub fn wp_get_attachment_thumb_url<C: RestContext>(
    ctx: &mut C,
    post_id: i64,
) -> Result<Value, RestError> {
    let url = wprs_theme::attachment::wp_get_attachment_image_url_value(
        ctx,
        post_id,
        &Value::String(b"thumbnail".to_vec()),
        false,
    )?;
    let Some(url) = url.filter(|u| !u.is_empty() && u != b"0") else {
        return Ok(Value::Bool(false));
    };
    Ok(apply_filters(
        ctx,
        "wp_get_attachment_thumb_url",
        Value::String(url),
        &[Value::Int(post_id)],
    ))
}

/// `wp-includes/post.php::wp_mime_type_icon( $mime, $preferred_ext )`.
pub fn wp_mime_type_icon<C: RestContext>(
    ctx: &mut C,
    mime: &Value,
    preferred_ext: &Value,
) -> Result<Value, RestError> {
    Ok(wprs_theme::attachment::wp_mime_type_icon(
        ctx,
        mime,
        preferred_ext,
    )?)
}
