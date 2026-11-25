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
