//! WP_REST_Comments_Controller view-context reads for a logged-out request
//! with default collection parameters, plus get_comment_link and
//! get_page_of_comment on plain permalinks.
use crate::posts::{check_read_permission as check_post_read, get_post, row_object};
use crate::url::{add_query_arg, rest_url};
use crate::{
    Links, Matched, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link,
    assoc, for_collection, list, require_unhooked, string_of, text, unsupported,
};
use wprs_feeds::content;
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::Row;
use wprs_query::wp_query::post_field;

fn field(row: &Row, name: &str) -> Vec<u8> {
    post_field(row, name).unwrap_or_default().to_vec()
}
fn int(bytes: &[u8]) -> i64 {
    Value::String(bytes.to_vec()).to_int()
}
fn quote(bytes: &[u8]) -> Result<String, RestError> {
    // Stored MySQL datetimes only; anything else is not ported.
    if !bytes
        .iter()
        .all(|c| c.is_ascii_digit() || matches!(c, b'-' | b':' | b' '))
    {
        return unsupported("non-datetime comment dates in SQL");
    }
    Ok(format!("'{}'", String::from_utf8_lossy(bytes)))
}

fn require_comment_filters_unhooked<C: RestContext>(ctx: &mut C) -> Result<(), RestError> {
    for name in [
        "get_comment",
        "pre_get_comments",
        "comments_pre_query",
        "comments_clauses",
        "the_comments",
        "found_comments_query",
        "parse_comment_query",
        "get_comment_metadata",
        "get_page_of_comment_query_args",
    ] {
        require_unhooked(ctx, name)?;
    }
    Ok(())
}

fn get_comment<C: RestContext>(ctx: &mut C, id: i64) -> Result<Option<Row>, RestError> {
    if id <= 0 {
        return Ok(None);
    }
    require_comment_filters_unhooked(ctx)?;
    let prefix = ctx.table_prefix();
    Ok(ctx
        .query_rows(&format!(
            "SELECT * FROM {prefix}comments WHERE comment_ID = {id} LIMIT 1"
        ))?
        .into_iter()
        .next())
}

/// WP_REST_Comments_Controller::check_read_post_permission for a logged-out
/// user without a password parameter.
fn check_read_post_permission<C: RestContext>(ctx: &mut C, post: &Row) -> Result<bool, RestError> {
    if !matches!(field(post, "post_type").as_slice(), b"post" | b"page") {
        return unsupported("comment reads on other post types");
    }
    if content::post_password_required(ctx, post) {
        // current_user_can('edit_post') is false for a logged-out user.
        return Ok(false);
    }
    check_post_read(ctx, post)
}

/// WP_REST_Comments_Controller::check_read_permission for a logged-out user.
fn check_read_permission<C: RestContext>(ctx: &mut C, comment: &Row) -> Result<bool, RestError> {
    let post_id = int(&field(comment, "comment_post_ID"));
    if field(comment, "comment_type") != b"note"
        && post_id != 0
        && let Some(post) = get_post(ctx, post_id)?
        && check_read_post_permission(ctx, &post)?
        && int(&field(comment, "comment_approved")) == 1
    {
        return Ok(true);
    }
    Ok(false)
}

fn invalid_id() -> RestErrorResponse {
    RestErrorResponse {
        code: "rest_comment_invalid_id",
        message: "Invalid comment ID.",
        status: 404,
    }
}

/// get_comment + get_item_permissions_check.
fn controller_comment<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
) -> Result<Result<Row, RestErrorResponse>, RestError> {
    let id = int(matched.param("id").unwrap_or_default());
    let Some(comment) = get_comment(ctx, id)? else {
        return Ok(Err(invalid_id()));
    };
    let post_id = int(&field(&comment, "comment_post_ID"));
    if post_id != 0 && get_post(ctx, post_id)?.is_none() {
        return Ok(Err(RestErrorResponse {
            code: "rest_post_invalid_id",
            message: "Invalid post ID.",
            status: 404,
        }));
    }
    Ok(Ok(comment))
}

pub(crate) fn get_item_permission<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let comment = match controller_comment(ctx, matched)? {
        Ok(comment) => comment,
        Err(error) => return Ok(Err(error)),
    };
    if !check_read_permission(ctx, &comment)? {
        return Ok(Err(RestErrorResponse {
            code: "rest_cannot_read",
            message: "Sorry, you are not allowed to read this comment.",
            status: crate::UNAUTHORIZED,
        }));
    }
    let post_id = int(&field(&comment, "comment_post_ID"));
    if let Some(post) = get_post(ctx, post_id)?
        && !check_read_post_permission(ctx, &post)?
    {
        return Ok(Err(RestErrorResponse {
            code: "rest_cannot_read_post",
            message: "Sorry, you are not allowed to read the post for this comment.",
            status: crate::UNAUTHORIZED,
        }));
    }
    Ok(Ok(()))
}

fn option_int<C: RestContext>(ctx: &mut C, name: &str) -> Result<i64, RestError> {
    Ok(wprs_options::get(ctx, name, None)?.to_int())
}

/// comment.php::get_page_of_comment for a logged-out visitor without an
/// unapproved-comment cookie or moderation hash.
fn page_of_comment<C: RestContext>(
    ctx: &mut C,
    comment: &Row,
    per_page: i64,
) -> Result<i64, RestError> {
    let mut page = None;
    if per_page < 1 {
        page = Some(1);
    }
    let mut comment = comment.clone();
    if page.is_none() {
        let max_depth = if wprs_options::get(ctx, "thread_comments", None)?.to_bool() {
            option_int(ctx, "thread_comments_depth")?
        } else {
            -1
        };
        while max_depth > 1 && field(&comment, "comment_parent") != b"0" {
            let parent = int(&field(&comment, "comment_parent"));
            let Some(parent) = get_comment(ctx, parent)? else {
                return apply_page_filter(ctx, 0, parent);
            };
            comment = parent;
        }
        let prefix = ctx.table_prefix();
        let post_id = int(&field(&comment, "comment_post_ID"));
        let before = quote(&field(&comment, "comment_date_gmt"))?;
        let older = ctx
            .query_column(&format!(
                "SELECT COUNT(*) FROM {prefix}comments WHERE ( comment_approved = '1' ) AND comment_post_ID = {post_id} AND comment_parent = 0 AND ( {prefix}comments.comment_date_gmt < {before} ) "
            ))?
            .first()
            .map_or(0, |n| int(n));
        page = Some(if older == 0 {
            1
        } else {
            (older + 1 + per_page - 1) / per_page
        });
    }
    apply_page_filter(ctx, page.unwrap_or(1), int(&field(&comment, "comment_ID")))
}

fn apply_page_filter<C: RestContext>(ctx: &mut C, page: i64, id: i64) -> Result<i64, RestError> {
    require_unhooked(ctx, "get_page_of_comment")?;
    let _ = id;
    Ok(page)
}

/// comment-template.php::get_comment_link with default arguments outside the
/// comment loop.
fn comment_link<C: RestContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, RestError> {
    let post_id = int(&field(comment, "comment_post_ID"));
    let Some(post) = get_post(ctx, post_id)? else {
        return unsupported("comment links without a post");
    };
    let mut link = content::get_permalink(ctx, &post)?;
    let page_comments = wprs_options::get(ctx, "page_comments", None)?.to_bool();
    let per_page = if page_comments {
        option_int(ctx, "comments_per_page")?
    } else {
        0
    };
    let mut cpage = page_of_comment(ctx, comment, per_page)?;
    if wprs_options::get(ctx, "default_comments_page", None)? == text(b"oldest") && cpage == 1 {
        cpage = 0;
    }
    let using_permalinks = wprs_options::get(ctx, "permalink_structure", None)?.to_bool();
    if cpage != 0 && page_comments {
        if using_permalinks {
            // trailingslashit( $link ) . $wp_rewrite->comments_pagination_base . '-' . $cpage.
            while matches!(link.last(), Some(b'/' | b'\\')) {
                link.pop();
            }
            link.extend_from_slice(format!("/comment-page-{cpage}").as_bytes());
        } else {
            link = add_query_arg(ctx, &[(b"cpage".to_vec(), Value::Int(cpage))], &link)?;
        }
    }
    if using_permalinks {
        link = wprs_feeds::permalinks::user_trailingslashit(ctx, link, "comment")?;
    }
    let id = int(&field(comment, "comment_ID"));
    link.extend_from_slice(format!("#comment-{id}").as_bytes());
    require_unhooked(ctx, "get_comment_link")?;
    Ok(link)
}

/// get_comment_type.
fn comment_type<C: RestContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, RestError> {
    let mut kind = field(comment, "comment_type");
    if kind.is_empty() {
        kind = b"comment".to_vec();
    }
    let value = apply_filters(
        ctx,
        "get_comment_type",
        text(&kind),
        &[
            text(&field(comment, "comment_ID")),
            row_object(comment, "WP_Comment"),
        ],
    );
    string_of(value, "get_comment_type")
}

/// The email get_avatar_data hashes for a WP_Comment.
fn avatar_email<C: RestContext>(
    ctx: &mut C,
    comment: &Row,
    kind: &[u8],
) -> Result<Option<Vec<u8>>, RestError> {
    require_unhooked(ctx, "get_avatar_comment_types")?;
    if kind != b"comment" && kind != b"note" {
        return Ok(None);
    }
    let user_id = int(&field(comment, "user_id"));
    if user_id != 0 {
        let prefix = ctx.table_prefix();
        if let Some(email) = ctx
            .query_column(&format!(
                "SELECT user_email FROM {prefix}users WHERE ID = {user_id} LIMIT 1"
            ))?
            .into_iter()
            .next()
        {
            return Ok(Some(email));
        }
    }
    Ok(Some(field(comment, "comment_author_email")))
}

fn status(approved: &[u8]) -> Vec<u8> {
    match approved {
        b"hold" | b"0" => b"hold".to_vec(),
        b"approve" | b"1" => b"approved".to_vec(),
        other => other.to_vec(),
    }
}

/// WP_REST_Comments_Controller::prepare_item_for_response in view context.
fn prepare_item<C: RestContext>(ctx: &mut C, comment: &Row) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_prepare_comment")?;
    let id = int(&field(comment, "comment_ID"));
    let object = row_object(comment, "WP_Comment");
    let rendered = content::comment_text(ctx, &field(comment, "comment_content"), object)?;
    let link = comment_link(ctx, comment)?;
    let kind = comment_type(ctx, comment)?;
    let avatars = match avatar_email(ctx, comment, &kind)? {
        Some(email) => crate::users::avatar_urls(ctx, &email)?,
        None => return unsupported("avatars for non-avatar comment types"),
    };
    let note_status = {
        let prefix = ctx.table_prefix();
        let rows = ctx.query_column(&format!(
            "SELECT meta_value FROM {prefix}commentmeta WHERE comment_id = {id} AND meta_key = '_wp_note_status' ORDER BY meta_id ASC LIMIT 1"
        ))?;
        match rows.into_iter().next() {
            None => Value::Null,
            Some(v) if v == b"resolved" || v == b"reopen" => Value::String(v),
            Some(_) => return unsupported("invalid _wp_note_status values"),
        }
    };
    let data = assoc(vec![
        ("id", Value::Int(id)),
        ("post", Value::Int(int(&field(comment, "comment_post_ID")))),
        ("parent", Value::Int(int(&field(comment, "comment_parent")))),
        ("author", Value::Int(int(&field(comment, "user_id")))),
        ("author_name", text(&field(comment, "comment_author"))),
        ("author_url", text(&field(comment, "comment_author_url"))),
        (
            "date",
            crate::posts::rfc3339(&field(comment, "comment_date"))?,
        ),
        (
            "date_gmt",
            crate::posts::rfc3339(&field(comment, "comment_date_gmt"))?,
        ),
        ("content", assoc(vec![("rendered", text(&rendered))])),
        ("link", text(&link)),
        ("status", text(&status(&field(comment, "comment_approved")))),
        ("type", text(&kind)),
        ("author_avatar_urls", avatars),
        ("meta", assoc(vec![("_wp_note_status", note_status)])),
    ]);
    let mut response = RestResponse::new(data);
    response.links = prepare_links(ctx, comment)?;
    Ok(response)
}

fn prepare_links<C: RestContext>(ctx: &mut C, comment: &Row) -> Result<Links, RestError> {
    let id = int(&field(comment, "comment_ID"));
    let mut links = Links::new();
    let href = rest_url(ctx, format!("wp/v2/comments/{id}").as_bytes())?;
    add_link(&mut links, "self", href, Vec::new());
    let href = rest_url(ctx, b"wp/v2/comments")?;
    add_link(&mut links, "collection", href, Vec::new());
    let embeddable = || ("embeddable".to_string(), Value::Bool(true));
    let user_id = int(&field(comment, "user_id"));
    if user_id != 0 {
        let href = rest_url(ctx, format!("wp/v2/users/{user_id}").as_bytes())?;
        add_link(&mut links, "author", href, vec![embeddable()]);
    }
    let post_id = int(&field(comment, "comment_post_ID"));
    if post_id != 0
        && let Some(post) = get_post(ctx, post_id)?
    {
        let post_type = field(&post, "post_type");
        let base = match post_type.as_slice() {
            b"post" => "posts",
            b"page" => "pages",
            _ => return unsupported("comment up links for other post types"),
        };
        let href = rest_url(ctx, format!("/wp/v2/{base}/{post_id}").as_bytes())?;
        add_link(
            &mut links,
            "up",
            href,
            vec![embeddable(), ("post_type".into(), text(&post_type))],
        );
    }
    let parent = int(&field(comment, "comment_parent"));
    if parent != 0 {
        let href = rest_url(ctx, format!("wp/v2/comments/{parent}").as_bytes())?;
        add_link(&mut links, "in-reply-to", href, vec![embeddable()]);
    }
    // WP_Comment::get_children(count, type all) with the default status.
    let prefix = ctx.table_prefix();
    let children = ctx
        .query_column(&format!(
            "SELECT COUNT(*) FROM {prefix}comments WHERE ( ( comment_approved = '0' OR comment_approved = '1' ) ) AND comment_parent = {id} "
        ))?
        .first()
        .map_or(0, |n| int(n));
    if children != 0 {
        if field(comment, "comment_type") == b"note" {
            return unsupported("note children links");
        }
        let base = rest_url(ctx, b"wp/v2/comments")?;
        let href = add_query_arg(ctx, &[(b"parent".to_vec(), Value::Int(id))], &base)?;
        add_link(&mut links, "children", href, vec![embeddable()]);
    }
    Ok(links)
}

/// Fields the comments controller keeps in the embed context.
const EMBED: &[(&str, &[&str])] = &[
    ("id", &[]),
    ("author", &[]),
    ("author_name", &[]),
    ("author_url", &[]),
    ("content", &["rendered"]),
    ("date", &[]),
    ("link", &[]),
    ("parent", &[]),
    ("type", &[]),
    ("author_avatar_urls", &[]),
];

/// WP_REST_Comments_Controller::get_items_permissions_check for a logged-out
/// request whose only filter is `post`.
pub(crate) fn get_items_permission<C: RestContext>(
    ctx: &mut C,
    q: &crate::params::Query,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    for &post_id in q.post.iter().flatten() {
        let post = if post_id > 0 {
            get_post(ctx, post_id)?
        } else {
            None
        };
        if let Some(post) = post {
            if !check_read_post_permission(ctx, &post)? {
                return Ok(Err(RestErrorResponse {
                    code: "rest_cannot_read_post",
                    message: "Sorry, you are not allowed to read the post for this comment.",
                    status: crate::UNAUTHORIZED,
                }));
            }
        } else if post_id == 0 {
            return Ok(Err(RestErrorResponse {
                code: "rest_cannot_read",
                message: "Sorry, you are not allowed to read comments without a post.",
                status: crate::UNAUTHORIZED,
            }));
        }
    }
    // Protected parameters need edit_posts (a logged-out user lacks it).
    let mut forbidden = Vec::new();
    for param in ["author", "author_exclude", "author_email", "type", "status"] {
        let set = match param {
            "status" => q.string(param).unwrap_or(b"approve") != b"approve",
            "type" => q.string(param).unwrap_or(b"comment") != b"comment",
            _ => q.ints(param).is_some_and(|ids| !ids.is_empty()),
        };
        if set {
            forbidden.push(param);
        }
    }
    if !forbidden.is_empty() {
        let message = format!("Query parameter not permitted: {}", forbidden.join(", "));
        return Ok(Err(RestErrorResponse {
            code: "rest_forbidden_param",
            message: interned(message),
            status: crate::UNAUTHORIZED,
        }));
    }
    Ok(Ok(()))
}

pub(crate) fn get_item<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    q: &crate::params::Query,
) -> Outcome {
    let comment = match controller_comment(ctx, matched)? {
        Ok(comment) => comment,
        Err(error) => return Ok(Err(error)),
    };
    let mut response = prepare_item(ctx, &comment)?;
    if q.embed {
        response.data = crate::embed_view(response.data, EMBED);
    }
    Ok(Ok(response))
}

/// WP_REST_Comments_Controller::get_items with default parameters.
/// A `&'static str` for one of the finitely many forbidden-parameter
/// messages (subsets of five parameter names), leaked once each.
fn interned(message: String) -> &'static str {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static MESSAGES: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let mut map = MESSAGES
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(found) = map.get(&message) {
        return found;
    }
    let leaked: &'static str = Box::leak(message.clone().into_boxed_str());
    map.insert(message, leaked);
    leaked
}

/// WP_Comment_Query::get_comment_ids' ORDER BY for one REST orderby value
/// (normalize_query_param) and order.
fn comment_orderby(prefix: &str, orderby: &[u8], order: &str, include: &[i64]) -> String {
    let comments = format!("{prefix}comments");
    let (parsed, by_id) = match orderby {
        b"id" => (format!("{comments}.comment_ID {order}"), true),
        b"include" => (
            format!(
                "FIELD( {comments}.comment_ID, {} )",
                include
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            true,
        ),
        b"post" => (format!("{comments}.comment_post_ID {order}"), false),
        b"parent" => (format!("{comments}.comment_parent {order}"), false),
        b"type" => (format!("{comments}.comment_type {order}"), false),
        b"date" => (format!("{comments}.comment_date {order}"), false),
        _ => (format!("{comments}.comment_date_gmt {order}"), false),
    };
    if by_id {
        return parsed;
    }
    // A comment_ID clause keeps the order determinate: it inherits a date
    // clause's order, else DESC (the source's str_contains( 'ASC', $clause )
    // argument order makes the fallback DESC).
    let id_order = if parsed.contains("comment_date") {
        order
    } else {
        "DESC"
    };
    format!("{parsed}, {comments}.comment_ID {id_order}")
}

/// WP_REST_Comments_Controller::get_items through WP_Comment_Query for a
/// logged-out request (approved comments, the comment type).
pub(crate) fn get_items<C: RestContext>(ctx: &mut C, q: &crate::params::Query) -> Outcome {
    require_unhooked(ctx, "rest_comment_query")?;
    require_comment_filters_unhooked(ctx)?;
    let prefix = ctx.table_prefix();
    let per_page = q.per_page;
    let offset = match q.ints("offset") {
        Some([offset]) if *offset != 0 => *offset,
        _ => per_page * (q.page - 1),
    };
    let ids_sql = |ids: &[i64]| {
        ids.iter()
            .map(|id| id.unsigned_abs().to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let include: Vec<i64> = q.ints("include").unwrap_or_default().to_vec();
    let mut where_ = String::from("WHERE ( comment_approved = '1' )");
    if !include.is_empty() {
        where_ += &format!(" AND comment_ID IN ( {} )", ids_sql(&include));
    }
    if let Some(exclude) = q.ints("exclude").filter(|e| !e.is_empty()) {
        where_ += &format!(" AND comment_ID NOT IN ( {} )", ids_sql(exclude));
    }
    if let Some(ids) = q.post.as_ref().filter(|ids| !ids.is_empty()) {
        where_ += &format!(
            " AND comment_post_ID IN ({})",
            ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
        );
    }
    if let Some(parents) = q.ints("parent").filter(|p| !p.is_empty()) {
        where_ += &format!(" AND comment_parent IN ( {} )", ids_sql(parents));
    }
    if let Some(parents) = q.ints("parent_exclude").filter(|p| !p.is_empty()) {
        where_ += &format!(" AND comment_parent NOT IN ( {} )", ids_sql(parents));
    }
    where_ += " AND comment_type IN ('', 'comment') AND comment_type NOT IN ('note')";
    if let Some(search) = q.string("search").filter(|s| !s.is_empty()) {
        let mut like = Vec::new();
        for c in search {
            if matches!(c, b'_' | b'%' | b'\\') {
                like.push(b'\\');
            }
            like.push(*c);
        }
        let like = String::from_utf8(wprs_db::esc_sql(&[b"%".as_slice(), &like, b"%"].concat()))
            .map_err(|_| RestError::Unsupported("non-UTF-8 comment search".into()))?;
        let columns = [
            "comment_author",
            "comment_author_email",
            "comment_author_url",
            "comment_author_IP",
            "comment_content",
        ];
        let searches: Vec<String> = columns
            .iter()
            .map(|c| format!("{c} LIKE '{like}'"))
            .collect();
        where_ += &format!(" AND ({})", searches.join(" OR "));
    }
    // `date_query[0]` from before/after, WP_Comment_Query's date_query
    // clause (column comment_date) with its leading AND removed.
    let mut bounds = Vec::new();
    for name in ["before", "after"] {
        if let Some(value) = q.string(name) {
            bounds.push((name, text(value)));
        }
    }
    if !bounds.is_empty() {
        let date_query = crate::list(vec![crate::assoc(bounds)]);
        let sql = wprs_query::date_query::DateQuery::new(ctx, &date_query, "comment_date")?
            .get_sql(ctx)?;
        // preg_replace( '/^\s*AND\s*/', '', ... ).
        let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r');
        let trimmed = sql.trim_start_matches(space);
        let trimmed = match trimmed.strip_prefix("AND") {
            Some(rest) => rest.trim_start_matches(space),
            None => sql.as_str(),
        };
        where_ += &format!(" AND {trimmed}");
    }
    let order = match q.string("order").unwrap_or(b"desc") {
        o if o.eq_ignore_ascii_case(b"ASC") => "ASC",
        _ => "DESC",
    };
    let orderby_value = q.string("orderby").unwrap_or(b"date_gmt");
    if orderby_value == b"include" && include.is_empty() {
        return unsupported("comment orderby=include without include (invalid SQL in PHP)");
    }
    let orderby = comment_orderby(&prefix, orderby_value, order, &include);
    let ids = ctx.query_column(&format!(
        "SELECT SQL_CALC_FOUND_ROWS {prefix}comments.comment_ID FROM {prefix}comments {where_} ORDER BY {orderby} LIMIT {offset},{per_page}"
    ))?;
    // WP_Comment_Query reads FOUND_ROWS() only when the page has comments.
    let mut total = if ids.is_empty() {
        0
    } else {
        ctx.query_column("SELECT FOUND_ROWS()")?
            .first()
            .map_or(0, |n| int(n))
    };
    if total < 1 {
        // Out of bounds: count without paging.
        total = ctx
            .query_column(&format!("SELECT COUNT(*) FROM {prefix}comments {where_} "))?
            .first()
            .map_or(0, |n| int(n));
    }
    let ids: Vec<i64> = ids.iter().map(|id| int(id)).collect();
    let mut items = Vec::new();
    if !ids.is_empty() {
        let joined = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        let rows = ctx.query_rows(&format!(
            "SELECT {prefix}comments.* FROM {prefix}comments WHERE comment_ID IN ({joined})"
        ))?;
        for id in &ids {
            let Some(comment) = rows.iter().find(|r| int(&field(r, "comment_ID")) == *id) else {
                continue;
            };
            if !check_read_permission(ctx, comment)? {
                continue;
            }
            let mut response = prepare_item(ctx, comment)?;
            if q.embed {
                response.data = crate::embed_view(response.data, EMBED);
            }
            items.push(for_collection(ctx, response)?);
        }
    }
    let max_pages = (total + per_page - 1) / per_page;
    let mut response = RestResponse::new(list(items));
    response.header("X-WP-Total", total.to_string(), true);
    response.header("X-WP-TotalPages", max_pages.to_string(), true);
    crate::pagination_links(ctx, &mut response, q, b"wp/v2/comments", q.page, max_pages)?;
    Ok(Ok(response))
}
