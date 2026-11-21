//! Request-local object cache helpers mirroring WordPress core's
//! comment, post, meta, term and user cache priming and invalidation.

use crate::{QueryContext, QueryError, Row};
use wprs_cache::{CommentQueryCacheEntry, MetaGroup};
use wprs_php::Value;

fn field_i64(row: &Row, name: &str) -> i64 {
    crate::wp_query::post_field(row, name)
        .map(|b| Value::String(b.to_vec()).to_int())
        .unwrap_or(0)
}

/// wp-includes/comment.php::get_comment (WP_Comment::get_instance) backed by
/// the request-local `'comment'` object cache group.
pub fn get_comment<C: QueryContext>(ctx: &mut C, id: i64) -> Result<Option<Row>, QueryError> {
    if id <= 0 {
        return Ok(None);
    }
    if let Some(row) = ctx.cache().get_comment(id) {
        return Ok(Some(row));
    }
    let prefix = ctx.table_prefix();
    let found = ctx
        .query_rows(&format!(
            "SELECT * FROM {prefix}comments WHERE comment_ID = {id} LIMIT 1"
        ))?
        .into_iter()
        .next();
    if let Some(ref row) = found {
        ctx.cache().add_comment(id, row.clone());
    }
    Ok(found)
}

/// wp-includes/comment.php::update_comment_cache (without eager meta priming,
/// matching WP 6.3+ lazy-load behaviour).
pub fn update_comment_cache<C: QueryContext>(ctx: &mut C, comments: &[Row]) {
    let cache = ctx.cache();
    for comment in comments {
        let id = field_i64(comment, "comment_ID");
        if id > 0 {
            cache.add_comment(id, comment.clone());
        }
    }
}

/// wp-includes/comment.php::_prime_comment_caches.
pub fn prime_comment_caches<C: QueryContext>(
    ctx: &mut C,
    comment_ids: &[i64],
) -> Result<(), QueryError> {
    let mut non_cached = Vec::new();
    {
        let cache = ctx.cache();
        for &id in comment_ids {
            if id > 0 && !cache.has_comment(id) && !non_cached.contains(&id) {
                non_cached.push(id);
            }
        }
    }
    if non_cached.is_empty() {
        return Ok(());
    }
    let prefix = ctx.table_prefix();
    let joined = non_cached
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let fresh = ctx.query_rows(&format!(
        "SELECT {prefix}comments.* FROM {prefix}comments WHERE comment_ID IN ({joined})"
    ))?;
    update_comment_cache(ctx, &fresh);
    Ok(())
}

/// wp-includes/class-wp-comment-query.php count query caching in the
/// `'comment-queries'` group salted by `wp_cache_get_last_changed('comment')`.
pub fn cached_comment_count<C: QueryContext>(
    ctx: &mut C,
    cache_key: &str,
    sql: &str,
) -> Result<i64, QueryError> {
    if let Some(CommentQueryCacheEntry::Count(count)) = ctx.cache().get_comment_query(cache_key) {
        return Ok(count);
    }
    let count = ctx
        .query_column(sql)?
        .first()
        .map_or(0, |n| Value::String(n.clone()).to_int());
    ctx.cache()
        .set_comment_query(cache_key.to_owned(), CommentQueryCacheEntry::Count(count));
    Ok(count)
}

/// wp-includes/class-wp-comment-query.php row query caching in `'comment-queries'`,
/// salted by `wp_cache_get_last_changed('comment')`, priming `'comment'` cache.
pub fn cached_comment_rows<C: QueryContext>(
    ctx: &mut C,
    cache_key: &str,
    sql: &str,
) -> Result<Vec<Row>, QueryError> {
    if let Some(CommentQueryCacheEntry::Rows(rows)) = ctx.cache().get_comment_query(cache_key) {
        return Ok(rows);
    }
    let rows = ctx.query_rows(sql)?;
    update_comment_cache(ctx, &rows);
    ctx.cache().set_comment_query(
        cache_key.to_owned(),
        CommentQueryCacheEntry::Rows(rows.clone()),
    );
    Ok(rows)
}

/// wp-includes/comment.php::clean_comment_cache.
pub fn clean_comment_cache<C: QueryContext>(ctx: &mut C, ids: &[i64]) {
    ctx.cache().clean_comment_cache(ids);
}

/// Fail-safe cache invalidation for table writes through `RowContext`
/// (insert_row / update_rows / delete_rows).
pub fn invalidate_table_write(cache: &mut wprs_cache::ObjectCache, table: &str) {
    match table {
        "comments" => cache.invalidate_all_comments(),
        "commentmeta" => cache.invalidate_all_meta(MetaGroup::Comment),
        "posts" => cache.invalidate_all_posts(),
        "postmeta" => cache.invalidate_all_meta(MetaGroup::Post),
        "terms" | "term_taxonomy" | "term_relationships" => cache.invalidate_all_terms(),
        "termmeta" => cache.invalidate_all_meta(MetaGroup::Term),
        "users" => cache.invalidate_all_users(),
        "usermeta" => cache.invalidate_all_meta(MetaGroup::User),
        _ => {}
    }
}

/// Fail-safe cache invalidation for non-SELECT SQL executed through `QueryContext`.
/// Fast path: SELECT queries return immediately after inspecting leading bytes.
pub fn invalidate_sql_write(cache: &mut wprs_cache::ObjectCache, sql: &str) {
    let trimmed = sql.trim_start();
    if trimmed.len() >= 6 && trimmed[..6].eq_ignore_ascii_case("SELECT") {
        return;
    }
    let is_write = (trimmed.len() >= 6
        && (trimmed[..6].eq_ignore_ascii_case("INSERT")
            || trimmed[..6].eq_ignore_ascii_case("UPDATE")
            || trimmed[..6].eq_ignore_ascii_case("DELETE")))
        || (trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("REPLACE"));
    if !is_write {
        return;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("commentmeta") {
        cache.invalidate_all_meta(MetaGroup::Comment);
    }
    if lower.contains("comments") {
        cache.invalidate_all_comments();
    }
    if lower.contains("postmeta") {
        cache.invalidate_all_meta(MetaGroup::Post);
    }
    if lower.contains("posts") {
        cache.invalidate_all_posts();
    }
    if lower.contains("termmeta") {
        cache.invalidate_all_meta(MetaGroup::Term);
    }
    if lower.contains("terms")
        || lower.contains("term_taxonomy")
        || lower.contains("term_relationships")
    {
        cache.invalidate_all_terms();
    }
    if lower.contains("usermeta") {
        cache.invalidate_all_meta(MetaGroup::User);
    }
    if lower.contains("users") {
        cache.invalidate_all_users();
    }
}
