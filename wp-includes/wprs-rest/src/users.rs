//! WP_REST_Users_Controller view-context reads for a logged-out request with
//! default collection parameters, and link-template.php::get_avatar_data.
use crate::url::{add_query_arg, rawurlencode, rest_url};
use crate::{
    Links, Matched, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link,
    assoc, for_collection, list, require_unhooked, string_of, text, unsupported,
};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;
use wprs_query::wp_query::post_field;

/// get_post_types(['show_in_rest' => true], 'names') for the core registrations.
pub(crate) const REST_POST_TYPES: &[&str] = &[
    "post",
    "page",
    "attachment",
    "nav_menu_item",
    "wp_block",
    "wp_template",
    "wp_template_part",
    "wp_global_styles",
    "wp_navigation",
    "wp_font_family",
    "wp_font_face",
];

fn field(row: &Row, name: &str) -> Vec<u8> {
    post_field(row, name).unwrap_or_default().to_vec()
}
fn id_of(row: &Row) -> i64 {
    Value::String(field(row, "ID")).to_int()
}
fn quoted_types() -> String {
    REST_POST_TYPES
        .iter()
        .map(|t| format!("'{t}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// count_user_posts($id, REST post types) for a logged-out viewer
/// (get_posts_by_author_sql with only published posts).
fn count_user_posts<C: RestContext>(ctx: &mut C, user_id: i64) -> Result<i64, RestError> {
    let prefix = ctx.table_prefix();
    // get_posts_by_author_sql($types, true, $user_id, false).
    require_unhooked(ctx, "pub_priv_sql_capability")?;
    let viewer = wprs_auth::capabilities::CapabilityContext::current_user_id(ctx);
    let mut clauses = Vec::new();
    for t in REST_POST_TYPES {
        let Some(caps) = wprs_auth::capabilities::post_type(t.as_bytes()) else {
            continue;
        };
        let read_private = caps.get("read_private_posts").ok_or_else(|| {
            RestError::Unsupported("post types without read_private_posts".into())
        })?;
        let mut status = String::from("post_status = 'publish'");
        // Private posts count with read_private_posts, or for the author.
        if crate::can(ctx, read_private.as_bytes(), &[])?
            || (viewer != 0 && viewer as i64 == user_id)
        {
            status.push_str(" OR post_status = 'private'");
        }
        clauses.push(format!("( post_type = '{t}' AND ( {status} ) )"));
    }
    let clauses = clauses.join(" OR ");
    let count = ctx.query_column(&format!(
        "SELECT COUNT(*) FROM {prefix}posts WHERE ( {clauses} ) AND post_author = {user_id}"
    ))?;
    let count = count
        .first()
        .map_or(0, |c| Value::String(c.clone()).to_int());
    let types = list(REST_POST_TYPES.iter().map(|t| text(t.as_bytes())).collect());
    Ok(apply_filters(
        ctx,
        "get_usernumposts",
        Value::Int(count),
        &[Value::Int(user_id), types, Value::Bool(false)],
    )
    .to_int())
}

/// WP_REST_Users_Controller::get_item_permissions_check for a logged-out user.
pub(crate) fn get_item_permission<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let invalid = RestErrorResponse {
        code: "rest_user_invalid_id",
        message: "Invalid user ID.",
        status: 404,
    };
    let id = Value::String(matched.param("id").unwrap_or_default().to_vec()).to_int();
    if id <= 0 {
        return Ok(Err(invalid));
    }
    let prefix = ctx.table_prefix();
    if ctx
        .query_column(&format!(
            "SELECT ID FROM {prefix}users WHERE ID = {id} LIMIT 1"
        ))?
        .is_empty()
    {
        return Ok(Err(invalid));
    }
    let viewer = wprs_auth::capabilities::CapabilityContext::current_user_id(ctx);
    if viewer != 0
        && (viewer as i64 == id
            || crate::can(ctx, b"edit_user", &[Value::Int(id)])?
            || crate::can(ctx, b"list_users", &[])?)
    {
        return Ok(Ok(()));
    }
    if count_user_posts(ctx, id)? == 0 {
        return Ok(Err(RestErrorResponse {
            code: "rest_user_cannot_view",
            message: "Sorry, you are not allowed to list users.",
            status: crate::auth_required_code(ctx),
        }));
    }
    Ok(Ok(()))
}

/// link-template.php::get_avatar_data(...)['url'] for a WP_User.
fn avatar_url<C: RestContext>(ctx: &mut C, email: &[u8], size: i64) -> Result<Vec<u8>, RestError> {
    for name in ["pre_get_avatar_data", "get_avatar_data", "get_avatar_url"] {
        require_unhooked(ctx, name)?;
    }
    let size = if size > 0 { size } else { 96 };
    let mut default = wprs_options::get(ctx, "avatar_default", Some(text(b"mystery")))?;
    if !default.to_bool() {
        default = wprs_options::get(ctx, "avatar_default", Some(text(b"mystery")))?;
    }
    let default: Option<Vec<u8>> = match string_of(default, "avatar_default")?.as_slice() {
        b"mm" | b"mystery" | b"mysteryman" => Some(b"mm".to_vec()),
        b"gravatar_default" => None,
        b"initials" => return unsupported("initials avatars"),
        other => Some(other.to_vec()),
    };
    let rating = match wprs_options::get(ctx, "avatar_rating", None)? {
        Value::String(s) => s.to_ascii_lowercase(),
        Value::Bool(false) | Value::Null => Vec::new(),
        _ => return unsupported("non-string avatar_rating"),
    };
    let trimmed = {
        let ws = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
        let start = email.iter().position(|c| !ws(c)).unwrap_or(email.len());
        let end = email.iter().rposition(|c| !ws(c)).map_or(start, |e| e + 1);
        email[start..end].to_ascii_lowercase()
    };
    let hash = if email.is_empty() {
        String::new()
    } else {
        use sha2::Digest;
        sha2::Sha256::digest(&trimmed)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    // array_filter drops falsy values ('0' and '' included), then rawurlencode_deep.
    let mut args: Vec<(Vec<u8>, Value)> = vec![(b"s".to_vec(), text(size.to_string().as_bytes()))];
    if let Some(d) = default.filter(|d| !d.is_empty() && d != b"0") {
        args.push((b"d".to_vec(), text(&rawurlencode(&d))));
    }
    if !rating.is_empty() && rating != b"0" {
        args.push((b"r".to_vec(), text(&rawurlencode(&rating))));
    }
    let base = format!("https://secure.gravatar.com/avatar/{hash}");
    add_query_arg(ctx, &args, base.as_bytes())
}

/// rest_get_avatar_urls.
/// rest_get_avatar_urls for the email address get_avatar_data resolves.
pub(crate) fn avatar_urls<C: RestContext>(ctx: &mut C, email: &[u8]) -> Result<Value, RestError> {
    require_unhooked(ctx, "rest_avatar_sizes")?;
    let mut urls = PhpArray::new();
    for size in [24, 48, 96] {
        let url = avatar_url(ctx, email, size)?;
        urls.insert(Key::Int(size), text(&url));
    }
    Ok(Value::Array(urls))
}

/// author-template.php::get_author_posts_url on plain permalinks.
fn author_posts_url<C: RestContext>(
    ctx: &mut C,
    id: i64,
    nicename: &[u8],
) -> Result<Vec<u8>, RestError> {
    if wprs_options::get(ctx, "permalink_structure", None)?.to_bool() {
        return Ok(wprs_feeds::permalinks::get_author_posts_url(
            ctx, id, nicename,
        )?);
    }
    let home = wprs_feeds::links::home_url(ctx, b"/", Value::Null)?;
    let link = [home.as_slice(), format!("?author={id}").as_bytes()].concat();
    string_of(
        apply_filters(
            ctx,
            "author_link",
            text(&link),
            &[Value::Int(id), text(nicename)],
        ),
        "author_link",
    )
}

/// The user's single `description` meta value (WP_User::__get).
fn description<C: RestContext>(ctx: &mut C, id: i64) -> Result<Vec<u8>, RestError> {
    require_unhooked(ctx, "get_user_metadata")?;
    let prefix = ctx.table_prefix();
    let rows = ctx.query_column(&format!(
        "SELECT meta_value FROM {prefix}usermeta WHERE user_id = {id} AND meta_key = 'description' ORDER BY umeta_id ASC LIMIT 1"
    ))?;
    Ok(rows.into_iter().next().unwrap_or_default())
}

/// WP_REST_Users_Controller::prepare_item_for_response in view context.
fn prepare_item<C: RestContext>(ctx: &mut C, user: &Row) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_prepare_user")?;
    let id = id_of(user);
    let nicename = field(user, "user_nicename");
    let data = assoc(vec![
        ("id", Value::Int(id)),
        ("name", text(&field(user, "display_name"))),
        ("url", text(&field(user, "user_url"))),
        ("description", text(&description(ctx, id)?)),
        ("link", text(&author_posts_url(ctx, id, &nicename)?)),
        ("slug", text(&nicename)),
        ("avatar_urls", avatar_urls(ctx, &field(user, "user_email"))?),
        // The only registered user meta (wp_persisted_preferences) is edit-context.
        ("meta", list(Vec::new())),
    ]);
    let mut response = RestResponse::new(data);
    let mut links = Links::new();
    let self_url = rest_url(ctx, format!("wp/v2/users/{id}").as_bytes())?;
    add_link(&mut links, "self", self_url, Vec::new());
    let collection = rest_url(ctx, b"wp/v2/users")?;
    add_link(&mut links, "collection", collection, Vec::new());
    response.links = links;
    Ok(response)
}

/// WP_REST_Users_Controller::get_items with default parameters.
/// WP_REST_Users_Controller::get_items_permissions_check.
pub(crate) fn get_items_permission<C: RestContext>(
    ctx: &mut C,
    q: &crate::params::Query,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let code = crate::auth_required_code(ctx);
    for (param, message) in [
        (
            "roles",
            "Sorry, you are not allowed to filter users by role.",
        ),
        (
            "capabilities",
            "Sorry, you are not allowed to filter users by capability.",
        ),
    ] {
        if q.list(param).is_some_and(|l| !l.is_empty()) && !crate::can(ctx, b"list_users", &[])? {
            return Ok(Err(RestErrorResponse {
                code: "rest_user_cannot_view",
                message,
                status: code,
            }));
        }
    }
    if matches!(q.string("orderby"), Some(b"email" | b"registered_date"))
        && !crate::can(ctx, b"list_users", &[])?
    {
        return Ok(Err(RestErrorResponse {
            code: "rest_forbidden_orderby",
            message: "Sorry, you are not allowed to order users by this parameter.",
            status: code,
        }));
    }
    if q.string("who") == Some(b"authors") {
        // A REST post type supporting authors whose edit_posts cap the user has.
        for cap in [
            b"edit_posts".as_slice(),
            b"edit_pages",
            b"edit_theme_options",
        ] {
            if crate::can(ctx, cap, &[])? {
                return unsupported("users who=authors queries");
            }
        }
        return Ok(Err(RestErrorResponse {
            code: "rest_forbidden_who",
            message: "Sorry, you are not allowed to query users by this parameter.",
            status: code,
        }));
    }
    Ok(Ok(()))
}

fn esc<T: AsRef<[u8]>>(value: T) -> Result<String, RestError> {
    String::from_utf8(wprs_db::esc_sql(value.as_ref()))
        .map_err(|_| RestError::Unsupported("non-UTF-8 user query values".into()))
}

/// WP_REST_Users_Controller::get_items through WP_User_Query for a request
/// that cannot list_users (has_published_posts over the REST post types).
pub(crate) fn get_items<C: RestContext>(ctx: &mut C, q: &crate::params::Query) -> Outcome {
    require_unhooked(ctx, "rest_user_query")?;
    for name in [
        "pre_get_users",
        "pre_user_query",
        "users_pre_query",
        "found_users_query",
        "user_search_columns",
    ] {
        require_unhooked(ctx, name)?;
    }
    if crate::can(ctx, b"list_users", &[])? {
        return list_users_by_capability(ctx, q);
    }
    let prefix = ctx.table_prefix();
    let users = format!("{prefix}users");
    let per_page = q.per_page;
    let offset = match q.ints("offset") {
        Some([offset]) if *offset != 0 => *offset,
        _ => (q.page - 1) * per_page,
    };
    // wp_parse_id_list.
    let parse_ids = |ids: &[i64]| {
        let mut out: Vec<i64> = Vec::new();
        for id in ids {
            let id = id.unsigned_abs() as i64;
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    };
    let include = parse_ids(q.ints("include").unwrap_or_default());
    let exclude = parse_ids(q.ints("exclude").unwrap_or_default());
    let mut wheres = format!(
        "WHERE 1=1 AND {users}.ID IN ( SELECT DISTINCT {prefix}posts.post_author FROM {prefix}posts WHERE {prefix}posts.post_status = 'publish' AND {prefix}posts.post_type IN ( {} ) )",
        quoted_types()
    );
    let nicenames: Vec<String> = match q.list("slug") {
        Some(slugs) => slugs.iter().map(esc).collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    if !nicenames.is_empty() {
        wheres += &format!(" AND user_nicename IN ( '{}' )", nicenames.join("','"));
    }
    // order and orderby, as the controller maps them.
    let order = match q.string("order").unwrap_or(b"asc") {
        o if o.eq_ignore_ascii_case(b"ASC") => "ASC",
        _ => "DESC",
    };
    let orderby = match q.string("orderby").unwrap_or(b"name") {
        b"id" => Some("ID".to_string()),
        b"include" if !include.is_empty() => Some(format!(
            "FIELD( {users}.ID, {} )",
            include
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",")
        )),
        b"include" => None,
        b"name" => Some("display_name".into()),
        b"registered_date" => Some("user_registered".into()),
        b"slug" => Some("user_nicename".into()),
        b"include_slugs" => Some(format!(
            "FIELD( user_nicename, '{}' )",
            nicenames.join("','")
        )),
        b"email" => Some("user_email".into()),
        _ => Some("user_url".into()),
    };
    let orderby = match orderby {
        Some(clause) if q.string("orderby") == Some(b"include_slugs") => clause,
        Some(clause) => format!("{clause} {order}"),
        None => format!("user_login {order}"),
    };
    // The controller wraps a search in '*' wildcards; WP_User_Query then
    // searches both-wild over the non-list_users columns.
    if let Some(search) = q.string("search").filter(|s| !s.is_empty() && *s != b"0") {
        let mut term = [b"*".as_slice(), search, b"*"].concat();
        term = wprs_auth::pluggable::php_trim(&term).to_vec();
        let start = term.iter().position(|c| *c != b'*').unwrap_or(term.len());
        let end = term
            .iter()
            .rposition(|c| *c != b'*')
            .map_or(start, |e| e + 1);
        let term = term[start..end].to_vec();
        let mut like = Vec::new();
        for c in &term {
            if matches!(c, b'_' | b'%' | b'\\') {
                like.push(b'\\');
            }
            like.push(*c);
        }
        let like = esc([b"%".as_slice(), &like, b"%"].concat())?;
        let exact = esc(&term)?;
        wheres += &format!(
            " AND (ID = '{exact}' OR user_login LIKE '{like}' OR user_nicename LIKE '{like}' OR display_name LIKE '{like}')"
        );
    }
    if !include.is_empty() {
        let ids = include
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        wheres += &format!(" AND {users}.ID IN ({ids})");
    } else if !exclude.is_empty() {
        let ids = exclude
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        wheres += &format!(" AND {users}.ID NOT IN ({ids})");
    }
    let ids = ctx.query_column(&format!(
        "SELECT SQL_CALC_FOUND_ROWS {users}.ID\n\t\t\t\t FROM {users}\n\t\t\t\t {wheres}\n\t\t\t\t ORDER BY {orderby}\n\t\t\t\t LIMIT {offset}, {per_page}"
    ))?;
    let total = ctx
        .query_column("SELECT FOUND_ROWS()")?
        .first()
        .map_or(0, |n| Value::String(n.clone()).to_int());
    let ids: Vec<i64> = ids
        .into_iter()
        .map(|id| Value::String(id).to_int())
        .collect();
    let mut items = Vec::new();
    if !ids.is_empty() {
        let joined = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        let rows = ctx.query_rows(&format!(
            "SELECT * FROM {prefix}users WHERE ID IN ({joined})"
        ))?;
        for id in &ids {
            if let Some(row) = rows.iter().find(|r| id_of(r) == *id) {
                let mut response = prepare_item(ctx, row)?;
                if q.embed {
                    response.data = crate::embed_view(response.data, EMBED);
                }
                items.push(for_collection(ctx, response)?);
            }
        }
    }
    let mut response = RestResponse::new(list(items));
    response.header("X-WP-Total", total.to_string(), true);
    let max_pages = (total + per_page - 1) / per_page;
    response.header("X-WP-TotalPages", max_pages.to_string(), true);
    // A zero total re-counts without paging, which yields the same zero.
    let page = (offset as f64 / per_page as f64 + 1.0).ceil() as i64;
    crate::pagination_links(ctx, &mut response, q, b"wp/v2/users", page, max_pages)?;
    Ok(Ok(response))
}

/// WP_REST_Users_Controller::get_user: Some(id) when the user exists.
fn user_exists<C: RestContext>(ctx: &mut C, id: i64) -> Result<bool, RestError> {
    if id <= 0 {
        return Ok(false);
    }
    let prefix = ctx.table_prefix();
    Ok(!ctx
        .query_column(&format!(
            "SELECT ID FROM {prefix}users WHERE ID = {id} LIMIT 1"
        ))?
        .is_empty())
}

/// update_item_permissions_check / delete_item_permissions_check (no roles).
pub(crate) fn write_permission<C: RestContext>(
    ctx: &mut C,
    id: i64,
    delete: bool,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if !user_exists(ctx, id)? {
        return Ok(Err(RestErrorResponse {
            code: "rest_user_invalid_id",
            message: "Invalid user ID.",
            status: 404,
        }));
    }
    let (cap, code, message): (&[u8], _, _) = if delete {
        (
            b"delete_user",
            "rest_user_cannot_delete",
            "Sorry, you are not allowed to delete this user.",
        )
    } else {
        (
            b"edit_user",
            "rest_cannot_edit",
            "Sorry, you are not allowed to edit this user.",
        )
    };
    if crate::can(ctx, cap, &[Value::Int(id)])? {
        Ok(Ok(()))
    } else {
        Ok(Err(RestErrorResponse {
            code,
            message,
            status: crate::auth_required_code(ctx),
        }))
    }
}

/// WP_REST_Users_Controller::get_current_item.
pub(crate) fn get_current_item<C: RestContext>(ctx: &mut C, q: &crate::params::Query) -> Outcome {
    let id = wprs_auth::capabilities::CapabilityContext::current_user_id(ctx);
    if id == 0 {
        return Ok(Err(RestErrorResponse {
            code: "rest_not_logged_in",
            message: "You are not currently logged in.",
            status: 401,
        }));
    }
    let prefix = ctx.table_prefix();
    let Some(user) = ctx
        .query_rows(&format!(
            "SELECT * FROM {prefix}users WHERE ID = {id} LIMIT 1"
        ))?
        .into_iter()
        .next()
    else {
        return crate::unsupported("a current user without a users row");
    };
    let mut response = if q.edit {
        prepare_item_edit(ctx, &user)?
    } else {
        prepare_item(ctx, &user)?
    };
    if q.embed {
        response.data = crate::embed_view(response.data, EMBED);
    }
    Ok(Ok(response))
}

/// WP_REST_Users_Controller::get_item (permission already checked).
/// Fields the users controller keeps in the embed context.
const EMBED: &[(&str, &[&str])] = &[
    ("id", &[]),
    ("name", &[]),
    ("url", &[]),
    ("description", &[]),
    ("link", &[]),
    ("slug", &[]),
    ("avatar_urls", &[]),
];

pub(crate) fn get_item<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    q: &crate::params::Query,
) -> Outcome {
    let id = Value::String(matched.param("id").unwrap_or_default().to_vec()).to_int();
    let prefix = ctx.table_prefix();
    let Some(user) = ctx
        .query_rows(&format!(
            "SELECT * FROM {prefix}users WHERE ID = {id} LIMIT 1"
        ))?
        .into_iter()
        .next()
    else {
        return Ok(Err(RestErrorResponse {
            code: "rest_user_invalid_id",
            message: "Invalid user ID.",
            status: 404,
        }));
    };
    let mut response = prepare_item(ctx, &user)?;
    if q.embed {
        response.data = crate::embed_view(response.data, EMBED);
    }
    Ok(Ok(response))
}

/// A user's single meta value (get_user_meta( $id, $key, true )).
fn user_meta<C: RestContext>(
    ctx: &mut C,
    id: i64,
    key: &str,
) -> Result<Option<Vec<u8>>, RestError> {
    require_unhooked(ctx, "get_user_metadata")?;
    let prefix = ctx.table_prefix();
    let rows = ctx.query_column(&format!(
        "SELECT meta_value FROM {prefix}usermeta WHERE user_id = {id} AND meta_key = '{key}' ORDER BY umeta_id ASC LIMIT 1"
    ))?;
    Ok(rows.into_iter().next())
}

/// A non-empty PHP array as `(object)`; an empty one would encode as `{}`.
fn object_of(array: PhpArray, what: &str) -> Result<Value, RestError> {
    if array.is_empty() {
        return crate::unsupported(format!("users with empty {what}"));
    }
    Ok(Value::Array(array))
}

/// WP_REST_Users_Controller::prepare_item_for_response in the edit context.
fn prepare_item_edit<C: RestContext>(ctx: &mut C, user: &Row) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_prepare_user")?;
    let id = id_of(user);
    let nicename = field(user, "user_nicename");
    let first_name = user_meta(ctx, id, "first_name")?.unwrap_or_default();
    let last_name = user_meta(ctx, id, "last_name")?.unwrap_or_default();
    let nickname = user_meta(ctx, id, "nickname")?.unwrap_or_default();
    // get_user_locale(): the user's locale meta, else get_locale().
    for hook in ["locale", "pre_determine_locale", "determine_locale"] {
        require_unhooked(ctx, hook)?;
    }
    let locale = match user_meta(ctx, id, "locale")? {
        Some(locale) if !locale.is_empty() => locale,
        _ => match wprs_options::get(ctx, "WPLANG", None)? {
            Value::String(site) if !site.is_empty() => site,
            _ => b"en_US".to_vec(),
        },
    };
    // gmdate( 'c', strtotime( $user->user_registered ) ) in UTC.
    let registered = field(user, "user_registered");
    let registered = std::str::from_utf8(&registered)
        .ok()
        .and_then(|r| chrono::NaiveDateTime::parse_from_str(r, "%Y-%m-%d %H:%M:%S").ok())
        .ok_or_else(|| RestError::Unsupported("non-datetime user_registered".into()))?
        .format("%Y-%m-%dT%H:%M:%S+00:00")
        .to_string();
    let caps_user = wprs_auth::capabilities::get_userdata(ctx, &Value::Int(id))
        .map_err(|e| RestError::Unsupported(format!("{e:?}")))?
        .ok_or_else(|| RestError::Unsupported("a current user without capabilities".into()))?;
    let roles = list(
        caps_user
            .roles
            .iter()
            .map(|role| match role {
                Key::String(s) => text(s),
                Key::Int(n) => Value::Int(*n),
            })
            .collect(),
    );
    // The registered user meta: wp_persisted_preferences (an object).
    let prefix = ctx.table_prefix();
    let preferences = match user_meta(ctx, id, &format!("{prefix}persisted_preferences"))? {
        None => list(Vec::new()),
        Some(stored) => match wprs_php::storage::decode_stored(&stored) {
            value @ Value::Array(_) => value,
            _ => return crate::unsupported("non-array persisted preferences"),
        },
    };
    let data = assoc(vec![
        ("id", Value::Int(id)),
        ("username", text(&field(user, "user_login"))),
        ("name", text(&field(user, "display_name"))),
        ("first_name", text(&first_name)),
        ("last_name", text(&last_name)),
        ("email", text(&field(user, "user_email"))),
        ("url", text(&field(user, "user_url"))),
        ("description", text(&description(ctx, id)?)),
        ("link", text(&author_posts_url(ctx, id, &nicename)?)),
        ("locale", text(&locale)),
        ("nickname", text(&nickname)),
        ("slug", text(&nicename)),
        ("roles", roles),
        ("registered_date", text(registered.as_bytes())),
        (
            "capabilities",
            object_of(caps_user.allcaps, "capabilities")?,
        ),
        (
            "extra_capabilities",
            object_of(caps_user.caps, "extra capabilities")?,
        ),
        ("avatar_urls", avatar_urls(ctx, &field(user, "user_email"))?),
        ("meta", assoc(vec![("persisted_preferences", preferences)])),
    ]);
    let mut response = RestResponse::new(data);
    let mut links = Links::new();
    let self_url = rest_url(ctx, format!("wp/v2/users/{id}").as_bytes())?;
    add_link(&mut links, "self", self_url, Vec::new());
    let collection = rest_url(ctx, b"wp/v2/users")?;
    add_link(&mut links, "collection", collection, Vec::new());
    response.links = links;
    Ok(response)
}

/// get_items for a user who can list_users, with only a `capabilities`
/// filter: WP_User_Query's capability__in becomes role__in (the roles that
/// have one of the capabilities, plus the capability names themselves),
/// LIKE-matched against the serialized `capabilities` user meta.
fn list_users_by_capability<C: RestContext>(ctx: &mut C, q: &crate::params::Query) -> Outcome {
    for name in [
        "search",
        "exclude",
        "include",
        "offset",
        "order",
        "orderby",
        "slug",
        "roles",
        "who",
        "has_published_posts",
        "search_columns",
    ] {
        if q.raw
            .get(&Key::from_bytes(name.as_bytes().to_vec()))
            .is_some()
        {
            return unsupported(format!("user collections for list_users with {name}"));
        }
    }
    let Some(capabilities) = q.list("capabilities").filter(|c| !c.is_empty()) else {
        return unsupported("user collections for list_users without a capability filter");
    };
    let capabilities: Vec<Vec<u8>> = capabilities.to_vec();
    let prefix = ctx.table_prefix();
    // $wp_roles->roles: the <prefix>user_roles option.
    let roles = match wprs_options::get(ctx, &format!("{prefix}user_roles"), None)? {
        Value::Array(roles) => roles,
        _ => return unsupported("a non-array user_roles option"),
    };
    let mut role_in: Vec<Vec<u8>> = Vec::new();
    for (role, data) in roles.iter() {
        let Key::String(role) = role else { continue };
        let caps = match data {
            Value::Array(data) => match data.get(&Key::from_bytes(b"capabilities".to_vec())) {
                Some(Value::Array(caps)) => caps.clone(),
                _ => PhpArray::new(),
            },
            _ => PhpArray::new(),
        };
        let has = capabilities.iter().any(|cap| {
            caps.get(&Key::from_bytes(cap.clone()))
                .is_some_and(Value::to_bool)
        });
        if has {
            role_in.push(role.clone());
        }
    }
    for cap in &capabilities {
        if !role_in.contains(cap) {
            role_in.push(cap.clone());
        }
    }
    let mut clauses = Vec::new();
    for role in &role_in {
        let mut like = Vec::new();
        for c in role {
            if matches!(c, b'_' | b'%' | b'\\') {
                like.push(b'\\');
            }
            like.push(*c);
        }
        let like = esc([b"%\"".as_slice(), &like, b"\"%"].concat())?;
        clauses.push(format!(
            "( {prefix}usermeta.meta_key = '{prefix}capabilities' AND {prefix}usermeta.meta_value LIKE '{like}' )"
        ));
    }
    let users = format!("{prefix}users");
    let per_page = q.per_page;
    let offset = (q.page - 1) * per_page;
    let ids = ctx.query_column(&format!(
        "SELECT SQL_CALC_FOUND_ROWS DISTINCT {users}.ID FROM {users} INNER JOIN {prefix}usermeta ON ( {users}.ID = {prefix}usermeta.user_id ) WHERE 1=1 AND ( {} ) ORDER BY display_name ASC LIMIT {offset}, {per_page}",
        clauses.join(" OR ")
    ))?;
    let total = ctx
        .query_column("SELECT FOUND_ROWS()")?
        .first()
        .map_or(0, |n| Value::String(n.clone()).to_int());
    let mut items = Vec::new();
    for id in ids {
        let id = Value::String(id).to_int();
        let rows = ctx.query_rows(&format!("SELECT * FROM {users} WHERE ID = {id}"))?;
        if let Some(row) = rows.first() {
            let mut response = prepare_item(ctx, row)?;
            if q.embed {
                response.data = crate::embed_view(response.data, EMBED);
            }
            items.push(for_collection(ctx, response)?);
        }
    }
    let mut response = RestResponse::new(list(items));
    response.header("X-WP-Total", total.to_string(), true);
    let max_pages = (total + per_page - 1) / per_page;
    response.header("X-WP-TotalPages", max_pages.to_string(), true);
    crate::pagination_links(ctx, &mut response, q, b"wp/v2/users", q.page, max_pages)?;
    Ok(Ok(response))
}

/// rest_parse_date's pattern, for strings strtotime() also accepts.
fn is_rest_date(value: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(value) else {
        return false;
    };
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| {
        b.get(r.clone())
            .is_some_and(|d| d.iter().all(u8::is_ascii_digit))
    };
    if b.len() < 19
        || !digits(0..4)
        || b[4] != b'-'
        || !digits(5..7)
        || b[7] != b'-'
        || !digits(8..10)
        || !matches!(b[10], b'T' | b't' | b' ')
        || !digits(11..13)
        || b[13] != b':'
        || !digits(14..16)
        || b[16] != b':'
        || !digits(17..19)
    {
        return false;
    }
    let num = |r: std::ops::Range<usize>| s[r].parse::<u32>().unwrap_or(99);
    if !(1..=12).contains(&num(5..7))
        || !(1..=31).contains(&num(8..10))
        || num(11..13) > 23
        || num(14..16) > 59
        || num(17..19) > 59
    {
        return false;
    }
    let mut rest = &b[19..];
    if let Some(frac) = rest.strip_prefix(b".") {
        let n = frac.iter().take_while(|c| c.is_ascii_digit()).count();
        if n == 0 {
            return false;
        }
        rest = &frac[n..];
    }
    match rest {
        b"" | b"Z" => true,
        [b'+' | b'-', h1, h2] => h1.is_ascii_digit() && h2.is_ascii_digit(),
        [b'+' | b'-', h1, h2, b':', m1, m2] => [h1, h2, m1, m2].iter().all(|c| c.is_ascii_digit()),
        _ => false,
    }
}

/// Text that the pre_user_* name filters (sanitize_text_field,
/// wp_filter_kses, _wp_specialchars) return unchanged.
fn stable_name(value: &[u8]) -> bool {
    value.iter().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, b' ' | b'_' | b'.' | b',' | b'-' | b'@' | b'\'')
    }) && !value.starts_with(b" ")
        && !value.ends_with(b" ")
        && !value.windows(2).any(|w| w == b"  ")
}

/// wp_update_user( array( 'ID' => $id ) ): the stored user and its
/// _get_additional_user_keys() meta go back through wp_insert_user(). Only
/// users whose stored values every save filter keeps are ported, so the
/// rewrite leaves the database unchanged.
fn update_user_noop<C: RestContext>(ctx: &mut C, user: &Row) -> Result<(), RestError> {
    for hook in [
        "pre_user_login",
        "pre_user_nicename",
        "pre_user_url",
        "pre_user_email",
        "pre_user_display_name",
        "pre_user_first_name",
        "pre_user_last_name",
        "pre_user_nickname",
        "pre_user_description",
        "illegal_user_logins",
        "user_contactmethods",
        "wp_pre_insert_user_data",
        "insert_user_meta",
        "insert_custom_user_meta",
        "profile_update",
        "update_user_metadata",
        "update_user_meta",
        "updated_user_meta",
        "add_user_metadata",
        "send_password_change_email",
        "send_email_change_email",
        "sanitize_user",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let id = id_of(user);
    let login = field(user, "user_login");
    if login.is_empty()
        || login.len() > 60
        || !login
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'@' | b'-'))
    {
        return unsupported("REST user updates whose login sanitize_user() would change");
    }
    let nicename = field(user, "user_nicename");
    if nicename.is_empty()
        || nicename.len() > 50
        || !nicename
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
    {
        return unsupported("REST user updates whose nicename the save filters would change");
    }
    let prefix = ctx.table_prefix();
    if !ctx
        .query_column(&format!(
            "SELECT ID FROM {prefix}users WHERE user_nicename = '{}' AND user_login != '{}' LIMIT 1",
            String::from_utf8_lossy(&nicename),
            String::from_utf8_lossy(&login)
        ))?
        .is_empty()
    {
        return unsupported("nicename suffixes on REST user updates");
    }
    let url = field(user, "user_url");
    let plain_url = url.is_empty()
        || ((url.starts_with(b"http://") || url.starts_with(b"https://"))
            && url.iter().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, b':' | b'/' | b'.' | b'-' | b'_')
            }));
    let email = field(user, "user_email");
    let plain_email = email.iter().filter(|c| **c == b'@').count() == 1
        && email
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'@' | b'.' | b'-' | b'_' | b'+'));
    let display = field(user, "display_name");
    if !plain_url || !plain_email || display.is_empty() || !stable_name(&display) {
        return unsupported("REST user updates whose stored fields the save filters would change");
    }
    for key in [
        "first_name",
        "last_name",
        "nickname",
        "description",
        "rich_editing",
        "syntax_highlighting",
        "infinite_scrolling",
        "comment_shortcuts",
        "admin_color",
        "use_ssl",
        "show_admin_bar_front",
        "locale",
    ] {
        // update_user_meta() adds a missing row.
        let Some(raw) = user_meta(ctx, id, key)? else {
            return unsupported(format!("REST user updates of users without {key} meta"));
        };
        let value = match wprs_php::storage::decode_stored(&raw) {
            Value::String(s) => s,
            _ => return unsupported("non-string user profile meta"),
        };
        let stable = match key {
            "first_name" | "last_name" | "description" => value.is_empty() || stable_name(&value),
            "nickname" => !value.is_empty() && stable_name(&value),
            "rich_editing"
            | "syntax_highlighting"
            | "infinite_scrolling"
            | "show_admin_bar_front" => !value.is_empty() && value != b"0",
            "comment_shortcuts" => value == b"true" || value == b"false",
            "admin_color" => {
                !value.is_empty()
                    && value != b"0"
                    && value.iter().all(|c| {
                        c.is_ascii_alphanumeric() || matches!(c, b' ' | b'_' | b'.' | b'-' | b'@')
                    })
            }
            "use_ssl" => value == b"0" || value == b"1",
            _ => true,
        };
        if !stable {
            return unsupported(format!(
                "REST user updates whose {key} meta the save would change"
            ));
        }
    }
    Ok(())
}

/// WP_REST_Users_Controller::update_current_item for the request the
/// editors' preferences persistence sends: `meta.persisted_preferences`.
pub(crate) fn update_current_item<C: RestContext>(ctx: &mut C, args: &PhpArray) -> Outcome {
    for (key, _) in args.iter() {
        if !matches!(key, Key::String(k) if matches!(k.as_slice(), b"meta" | b"rest_route" | b"_locale" | b"context" | b"_fields"))
        {
            return unsupported(format!(
                "REST user updates of {} (only persisted preferences are ported)",
                match key {
                    Key::String(k) => String::from_utf8_lossy(k).into_owned(),
                    Key::Int(i) => i.to_string(),
                }
            ));
        }
    }
    let Some(Value::Array(meta)) = args.get(&Key::from_bytes(b"meta".to_vec())) else {
        return unsupported("REST user updates without a meta object");
    };
    if meta
        .iter()
        .any(|(k, _)| *k != Key::from_bytes(b"persisted_preferences".to_vec()))
    {
        return unsupported("REST user meta updates other than persisted preferences");
    }
    let preferences = match meta.get(&Key::from_bytes(b"persisted_preferences".to_vec())) {
        None => None,
        Some(Value::Array(p)) => Some(p.clone()),
        Some(_) => return unsupported("persisted preferences outside objects"),
    };
    if let Some(preferences) = &preferences {
        match preferences.get(&Key::from_bytes(b"_modified".to_vec())) {
            None => {}
            Some(Value::String(date)) if is_rest_date(date) => {
                // rest_sanitize_value_from_schema: date-time is sanitize_text_field.
                if !date.iter().all(|c| c.is_ascii_graphic()) {
                    return unsupported("persisted preference dates sanitize_text_field changes");
                }
            }
            Some(_) => return unsupported("persisted preference dates the schema rejects"),
        }
    }
    for hook in [
        "rest_insert_user",
        "rest_after_insert_user",
        "rest_pre_insert_user",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let id = wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) as i64;
    let prefix = ctx.table_prefix();
    let Some(user) = ctx
        .query_rows(&format!(
            "SELECT * FROM {prefix}users WHERE ID = {id} LIMIT 1"
        ))?
        .into_iter()
        .next()
    else {
        return unsupported("a current user without a users row");
    };
    update_user_noop(ctx, &user)?;
    if let Some(preferences) = preferences {
        let key = format!("{prefix}persisted_preferences");
        let value = Value::Array(preferences);
        let stored = ctx.query_column(&format!(
            "SELECT meta_value FROM {prefix}usermeta WHERE user_id = {id} AND meta_key = '{key}' ORDER BY umeta_id"
        ))?;
        let same = stored.len() == 1 && wprs_php::storage::decode_stored(&stored[0]) == value;
        if !same {
            require_unhooked(ctx, &format!("sanitize_user_meta_{key}"))?;
            // register_meta()'s default auth callback (__return_true) sits on
            // auth_user_meta_{key}; map_meta_cap( 'edit_user_meta' ) applies it.
            if !crate::can(
                ctx,
                b"edit_user_meta",
                &[Value::Int(id), text(key.as_bytes())],
            )? {
                return Ok(Err(RestErrorResponse {
                    code: "rest_cannot_update",
                    message: "Sorry, you are not allowed to edit the persisted_preferences custom field.",
                    status: crate::auth_required_code(ctx),
                }));
            }
            wprs_model::meta::update(
                ctx,
                wprs_model::meta::MetaType::User,
                id as u64,
                key.as_bytes(),
                value,
            )
            .map_err(|e| RestError::Unsupported(format!("user meta update: {e:?}")))?;
        }
    } else {
        return unsupported("deleting persisted preferences");
    }
    Ok(Ok(prepare_item_edit(ctx, &user)?))
}
