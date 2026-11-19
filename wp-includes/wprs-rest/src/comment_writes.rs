//! WP_REST_Comments_Controller::create_item_permissions_check and
//! create_item for logged-in users creating ordinary comments: `post`,
//! `parent`, `content` and `author_name`. Notes, `author`, `author_email`,
//! `author_url`, `author_ip`, `author_user_agent`, dates, `status` and
//! `meta` refuse, as do password-protected posts.
use crate::{
    CommentInsert, NewRestComment, Outcome, RestContext, RestError, RestErrorResponse,
    RestResponse, require_unhooked, unsupported,
};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;

fn field(row: &Row, name: &str) -> Vec<u8> {
    row.iter()
        .find(|(column, _)| column == name)
        .and_then(|(_, value)| value.clone())
        .unwrap_or_default()
}

fn arg<'a>(args: &'a PhpArray, name: &str) -> Option<&'a Value> {
    args.get(&Key::from_bytes(name.as_bytes().to_vec()))
}

/// The ported arguments; anything else this controller reads refuses.
fn check_args(args: &PhpArray) -> Result<(), RestError> {
    for name in [
        "id",
        "author",
        "author_email",
        "author_url",
        "author_ip",
        "author_user_agent",
        "date",
        "date_gmt",
        "status",
        "meta",
        "password",
    ] {
        if arg(args, name).is_some() {
            return unsupported(format!("REST comment creation with `{name}`"));
        }
    }
    match arg(args, "type") {
        None => {}
        Some(Value::String(t)) if t == b"comment" => {}
        Some(_) => return unsupported("REST comment creation with a `type`"),
    }
    for name in ["content", "author_name"] {
        match arg(args, name) {
            None | Some(Value::String(_)) => {}
            Some(_) => return unsupported(format!("REST comment `{name}` outside strings")),
        }
    }
    for name in ["post", "parent"] {
        int_arg(args, name)?;
    }
    Ok(())
}

/// An `integer` argument (default 0): JSON integers and integer strings.
fn int_arg(args: &PhpArray, name: &str) -> Result<i64, RestError> {
    match arg(args, name) {
        None => Ok(0),
        Some(Value::Int(n)) => Ok(*n),
        Some(Value::String(s))
            if !s.is_empty()
                && s.iter()
                    .enumerate()
                    .all(|(i, c)| c.is_ascii_digit() || (i == 0 && *c == b'-' && s.len() > 1)) =>
        {
            Ok(Value::String(s.clone()).to_int())
        }
        Some(_) => unsupported(format!("REST comment `{name}` outside integers")),
    }
}

/// create_item_permissions_check for a logged-in user.
pub(crate) fn create_permission<C: RestContext>(
    ctx: &mut C,
    args: &PhpArray,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    check_args(args)?;
    let post_id = int_arg(args, "post")?;
    let invalid_post = RestErrorResponse {
        code: "rest_comment_invalid_post_id",
        message: "Sorry, you are not allowed to create this comment without a post.",
        status: 403,
    };
    if post_id == 0 {
        return Ok(Err(invalid_post));
    }
    let Some(post) = crate::posts::get_post(ctx, post_id)? else {
        return Ok(Err(invalid_post));
    };
    let closed = |code| RestErrorResponse {
        code,
        message: "Sorry, you are not allowed to create a comment on this post.",
        status: 403,
    };
    match field(&post, "post_status").as_slice() {
        b"draft" => return Ok(Err(closed("rest_comment_draft_post"))),
        b"trash" => return Ok(Err(closed("rest_comment_trash_post"))),
        _ => {}
    }
    if !field(&post, "post_password").is_empty() {
        return unsupported("REST comments on password-protected posts");
    }
    if !crate::comments::check_read_post_permission_for(ctx, &post, false)? {
        return Ok(Err(RestErrorResponse {
            code: "rest_cannot_read_post",
            message: "Sorry, you are not allowed to read the post for this comment.",
            status: crate::auth_required_code(ctx),
        }));
    }
    let open = wprs_feeds::rss2::comments_open(ctx, &post)
        .map_err(|e| RestError::Unsupported(e.to_string()))?;
    if !open {
        return Ok(Err(RestErrorResponse {
            code: "rest_comment_closed",
            message: "Sorry, comments are closed for this item.",
            status: 403,
        }));
    }
    Ok(Ok(()))
}

fn bad_request(code: &'static str, message: &'static str) -> Outcome {
    Ok(Err(RestErrorResponse {
        code,
        message,
        status: 400,
    }))
}

/// PHP trim() with the default character list.
fn trim(bytes: &[u8]) -> Vec<u8> {
    let ws = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = bytes.iter().position(|c| !ws(c)).unwrap_or(bytes.len());
    let end = bytes.iter().rposition(|c| !ws(c)).map_or(start, |i| i + 1);
    bytes[start..end].to_vec()
}

/// create_item (permission already checked).
pub(crate) fn create<C: RestContext>(ctx: &mut C, args: &PhpArray) -> Outcome {
    check_args(args)?;
    for hook in [
        "rest_preprocess_comment",
        "allow_empty_comment",
        "rest_pre_insert_comment",
        "rest_insert_comment",
        "rest_after_insert_comment",
        "wp_get_comment_fields_max_lengths",
    ] {
        require_unhooked(ctx, hook)?;
    }
    // prepare_item_for_database.
    let content = match arg(args, "content") {
        Some(Value::String(content)) => trim(content),
        _ => Vec::new(),
    };
    let mut comment = NewRestComment {
        post_id: int_arg(args, "post")?,
        parent: int_arg(args, "parent")?,
        content,
        ..Default::default()
    };
    let mut author_set = false;
    if let Some(Value::String(name)) = arg(args, "author_name") {
        // The argument's sanitize_text_field callback.
        let Value::String(name) =
            wprs_formatting::text::sanitize_text_field(ctx, Value::String(name.clone()))
                .map_err(|e| RestError::Unsupported(format!("author_name sanitization: {e:?}")))?
        else {
            return unsupported("non-string sanitize_text_field result");
        };
        author_set = !name.is_empty() && name != b"0";
        comment.author = name;
    }
    // The User-Agent header is filled in by insert_rest_comment.
    // check_is_comment_content_allowed (allow_empty_comment is unhooked).
    if comment.content.is_empty() {
        return bad_request("rest_comment_content_invalid", "Invalid comment content.");
    }
    comment.date_gmt = wprs_theme::date::current_time_mysql(ctx, true)
        .map_err(|e| RestError::Unsupported(format!("current_time: {e:?}")))?
        .into_bytes();
    // A logged-in user with no author fields comments as themselves.
    let user = wprs_auth::capabilities::CapabilityContext::current_user_id(ctx);
    if user != 0 && !author_set {
        let prefix = ctx.table_prefix();
        let Some(row) = ctx
            .query_rows(&format!(
                "SELECT * FROM {prefix}users WHERE ID = {user} LIMIT 1"
            ))?
            .into_iter()
            .next()
        else {
            return unsupported("a current user without a users row");
        };
        comment.user_id = user as i64;
        comment.author = field(&row, "display_name");
        comment.email = field(&row, "user_email");
        comment.url = field(&row, "user_url");
    }
    if wprs_options::get(ctx, "require_name_email", None)?.to_bool()
        && (comment.author.is_empty()
            || comment.author == b"0"
            || comment.email.is_empty()
            || comment.email == b"0")
    {
        return bad_request(
            "rest_comment_author_data_required",
            "Creating a comment requires valid author name and email values.",
        );
    }
    // wp_check_comment_data_max_lengths with the core column lengths.
    for (value, max, code) in [
        (&comment.author, 245, "comment_author_column_length"),
        (&comment.email, 100, "comment_author_email_column_length"),
        (&comment.url, 200, "comment_author_url_column_length"),
        (&comment.content, 65525, "comment_content_column_length"),
    ] {
        if value.len() > max {
            return bad_request(code, "Comment field exceeds maximum length allowed.");
        }
    }
    let id = match ctx
        .insert_rest_comment(&comment)
        .map_err(RestError::Unsupported)?
    {
        CommentInsert::Inserted(id) => id,
        CommentInsert::Refused { code, message } => {
            let status = match code {
                "comment_duplicate" => 409,
                "comment_flood" => 400,
                _ => return unsupported(format!("wp_allow_comment error {code}")),
            };
            let message = crate::comments::interned(String::from_utf8_lossy(&message).into_owned());
            return Ok(Err(RestErrorResponse {
                code,
                message,
                status,
            }));
        }
    };
    let Some(row) = crate::comments::get_comment(ctx, id)? else {
        return Ok(Err(RestErrorResponse {
            code: "rest_comment_failed_create",
            message: "Creating comment failed.",
            status: 500,
        }));
    };
    let edit = crate::can(ctx, b"moderate_comments", &[])?;
    let mut response: RestResponse = crate::comments::prepare_item_in(ctx, &row, edit)?;
    response.status = 201;
    let location = crate::url::rest_url(ctx, format!("wp/v2/comments/{id}").as_bytes())?;
    response.header(
        "Location",
        String::from_utf8_lossy(&location).into_owned(),
        true,
    );
    Ok(Ok(response))
}

/// WP_REST_Comments_Controller::update_item (permission already checked)
/// for `content`, `author_name`, `parent` and `status`.
pub(crate) fn update<C: RestContext>(
    ctx: &mut C,
    matched: &crate::Matched,
    args: &PhpArray,
) -> Outcome {
    for name in [
        "author",
        "author_email",
        "author_url",
        "author_ip",
        "author_user_agent",
        "date",
        "date_gmt",
        "meta",
        "post",
        "password",
        "type",
    ] {
        if arg(args, name).is_some() {
            return unsupported(format!("REST comment updates with `{name}`"));
        }
    }
    for name in ["content", "author_name", "status"] {
        match arg(args, name) {
            None | Some(Value::String(_)) => {}
            Some(_) => return unsupported(format!("REST comment `{name}` outside strings")),
        }
    }
    for hook in [
        "rest_preprocess_comment",
        "allow_empty_comment",
        "rest_insert_comment",
        "rest_after_insert_comment",
        "wp_get_comment_fields_max_lengths",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let id = Value::String(matched.param("id").unwrap_or_default().to_vec()).to_int();
    let Some(_) = crate::comments::get_comment(ctx, id)? else {
        return unsupported("an updated comment that disappeared");
    };
    let mut update = crate::RestCommentUpdate {
        id,
        ..Default::default()
    };
    if let Some(Value::String(content)) = arg(args, "content") {
        update.content = Some(trim(content));
    }
    if arg(args, "parent").is_some() {
        update.parent = Some(int_arg(args, "parent")?);
    }
    if let Some(Value::String(name)) = arg(args, "author_name") {
        let Value::String(name) =
            wprs_formatting::text::sanitize_text_field(ctx, Value::String(name.clone()))
                .map_err(|e| RestError::Unsupported(format!("author_name sanitization: {e:?}")))?
        else {
            return unsupported("non-string sanitize_text_field result");
        };
        update.author = Some(name);
    }
    if update.content.as_ref().is_some_and(|c| c.is_empty()) {
        return bad_request("rest_comment_content_invalid", "Invalid comment content.");
    }
    for (value, max, code) in [
        (&update.author, 245, "comment_author_column_length"),
        (&update.content, 65525, "comment_content_column_length"),
    ] {
        if value.as_ref().is_some_and(|v| v.len() > max) {
            return bad_request(code, "Comment field exceeds maximum length allowed.");
        }
    }
    if !ctx
        .update_rest_comment(&update)
        .map_err(RestError::Unsupported)?
    {
        return Ok(Err(RestErrorResponse {
            code: "rest_comment_failed_edit",
            message: "Updating comment failed.",
            status: 500,
        }));
    }
    if let Some(Value::String(status)) = arg(args, "status") {
        handle_status_param(ctx, &sanitize_key(status), id)?;
    }
    let Some(row) = crate::comments::get_comment(ctx, id)? else {
        return unsupported("an updated comment that disappeared");
    };
    Ok(Ok(crate::comments::prepare_item_in(ctx, &row, true)?))
}

/// sanitize_key: lower-case ASCII letters, digits, `_` and `-`.
fn sanitize_key(key: &[u8]) -> Vec<u8> {
    key.iter()
        .map(u8::to_ascii_lowercase)
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
        .collect()
}

/// WP_REST_Comments_Controller::handle_status_param.
fn handle_status_param<C: RestContext>(
    ctx: &mut C,
    status: &[u8],
    id: i64,
) -> Result<bool, RestError> {
    let Some(comment) = crate::comments::get_comment(ctx, id)? else {
        return Ok(false);
    };
    let old: &[u8] = match field(&comment, "comment_approved").as_slice() {
        b"1" => b"approved",
        b"0" => b"unapproved",
        b"spam" => b"spam",
        b"trash" => b"trash",
        _ => b"",
    };
    if status == old {
        return Ok(false);
    }
    use crate::comment_deletes as c;
    match status {
        b"approved" | b"approve" | b"1" => c::set_comment_status(ctx, id, b"approve"),
        b"hold" | b"0" => c::set_comment_status(ctx, id, b"hold"),
        b"spam" => c::spam_comment(ctx, id),
        b"unspam" => c::unspam_comment(ctx, id),
        b"trash" => c::trash_comment(ctx, id),
        b"untrash" => c::untrash_comment(ctx, id),
        _ => Ok(false),
    }
}

/// create_item_permissions_check for a logged-out request: notes and sites
/// requiring registration need a login, and anonymous comments need the
/// rest_allow_anonymous_comments filter (false by default).
pub(crate) fn anonymous_create_permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let login = RestErrorResponse {
        code: "rest_comment_login_required",
        message: "Sorry, you must be logged in to comment.",
        status: 401,
    };
    if wprs_options::get(ctx, "comment_registration", None)?.to_bool() {
        return Ok(Err(login));
    }
    require_unhooked(ctx, "rest_allow_anonymous_comments")?;
    Ok(Err(login))
}
