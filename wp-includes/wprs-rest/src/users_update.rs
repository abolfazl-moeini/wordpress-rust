//! WP_REST_Users_Controller::update_item_permissions_check and update_item
//! for `/wp/v2/users/<id>`. Password, email and slug changes and meta writes
//! stay unsupported: they need the password and email change notices,
//! nicename suffixes and registered-meta updates.
use crate::users_create::{error_response, format_error, role_values};
use crate::{
    Matched, Outcome, RestContext, RestError, RestErrorResponse, require_unhooked, text,
    unsupported,
};
use wprs_model::user::{UserUpdate, add_role, email_exists, update_user};
use wprs_model::{Field, ModelError};
use wprs_php::{Key, PhpArray, Value};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn user_id(matched: &Matched) -> i64 {
    Value::String(matched.param("id").unwrap_or_default().to_vec()).to_int()
}

fn nonempty_roles(args: &PhpArray) -> bool {
    match args.get(&key("roles")) {
        Some(value) => role_values(value).is_some_and(|roles| !roles.is_empty()),
        None => false,
    }
}

pub(crate) fn permission<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    args: &PhpArray,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let id = user_id(matched);
    if !crate::users::user_exists(ctx, id)? {
        return Ok(Err(RestErrorResponse {
            code: "rest_user_invalid_id",
            message: "Invalid user ID.",
            status: 404,
        }));
    }
    if nonempty_roles(args) {
        if !crate::can(ctx, b"promote_user", &[Value::Int(id)])? {
            return Ok(Err(RestErrorResponse {
                code: "rest_cannot_edit_roles",
                message: "Sorry, you are not allowed to edit roles of this user.",
                status: crate::auth_required_code(ctx),
            }));
        }
        // Only 'id' and 'roles' (rest_route counts) need just promote_user.
        let mut params: Vec<&[u8]> = vec![b"id"];
        for (name, _) in args.iter() {
            match name {
                Key::String(name) if name.as_slice() != b"id" => params.push(name),
                Key::String(_) => {}
                Key::Int(_) => params.push(b""),
            }
        }
        params.sort();
        if params == [b"id".as_slice(), b"roles".as_slice()] {
            return Ok(Ok(()));
        }
    }
    if crate::can(ctx, b"edit_user", &[Value::Int(id)])? {
        Ok(Ok(()))
    } else {
        Ok(Err(RestErrorResponse {
            code: "rest_cannot_edit",
            message: "Sorry, you are not allowed to edit this user.",
            status: crate::auth_required_code(ctx),
        }))
    }
}

fn stored<C: RestContext>(ctx: &mut C, id: i64, column: &str) -> Result<Vec<u8>, RestError> {
    ctx.select_column("users", column, &[("ID", Field::Int(id))], "ID")
        .map_err(format_error)?
        .into_iter()
        .next()
        .ok_or(RestError::Database)
}

fn failure(status: u16, code: &str, message: &str) -> Outcome {
    Ok(Ok(error_response(
        status,
        code,
        message,
        vec![("status", Value::Int(i64::from(status)))],
    )))
}

pub(crate) fn update<C: RestContext>(ctx: &mut C, matched: &Matched, args: &PhpArray) -> Outcome {
    let id = user_id(matched);
    let field = |name: &str| match args.get(&key(name)) {
        Some(Value::String(value)) => Some(value.as_slice()),
        _ => None,
    };
    let login = stored(ctx, id, "user_login")?;
    let nicename = stored(ctx, id, "user_nicename")?;
    let email = stored(ctx, id, "user_email")?;

    if let Some(new_email) = field("email")
        && let Some(owner) = email_exists(ctx, new_email).map_err(format_error)?
        && owner as i64 != id
    {
        return failure(400, "rest_user_invalid_email", "Invalid email address.");
    }
    if let Some(username) = field("username")
        && text(username).to_bool()
        && username != login.as_slice()
    {
        return failure(
            400,
            "rest_user_invalid_argument",
            "Username is not editable.",
        );
    }
    if let Some(slug) = field("slug")
        && text(slug).to_bool()
        && slug != nicename.as_slice()
        && !ctx
            .select_column("users", "ID", &[("user_nicename", Field::text(slug))], "ID")
            .map_err(format_error)?
            .is_empty()
    {
        return failure(400, "rest_user_invalid_slug", "Invalid slug.");
    }

    let roles = match args.get(&key("roles")) {
        Some(Value::Array(roles)) => Some(roles),
        _ => None,
    };
    let mut assigned_roles = Vec::new();
    if let Some(roles) = roles {
        let current = wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) as i64;
        for (_, value) in roles.iter() {
            let Value::String(role) = value else {
                return unsupported("non-string sanitized role");
            };
            let Some(caps) = wprs_auth::roles::capabilities(ctx, role)? else {
                return failure(
                    400,
                    "rest_user_invalid_role",
                    &format!("The role {} does not exist.", String::from_utf8_lossy(role)),
                );
            };
            if current == id && !caps.get(&key("edit_users")).is_some_and(Value::to_bool) {
                return failure(
                    crate::auth_required_code(ctx),
                    "rest_user_invalid_role",
                    "Sorry, you are not allowed to give users that role.",
                );
            }
            require_unhooked(ctx, "editable_roles")?;
            assigned_roles.push(role.clone());
        }
    }

    // Changes that wp_update_user() answers with notices or suffixes.
    if matches!(args.get(&key("password")), Some(value) if !matches!(value, Value::Null)) {
        return unsupported("REST user password updates");
    }
    if field("email").is_some_and(|new_email| new_email != email.as_slice()) {
        return unsupported("REST user email updates");
    }
    if field("slug").is_some_and(|slug| slug != nicename.as_slice()) {
        return unsupported("REST user slug updates");
    }
    if let Some(Value::Array(meta)) = args.get(&key("meta"))
        && !meta.is_empty()
    {
        return unsupported("REST user meta updates");
    }
    for hook in [
        "rest_pre_insert_user",
        "rest_insert_user",
        "rest_after_insert_user",
        "rest_prepare_user",
        "profile_update",
    ] {
        require_unhooked(ctx, hook)?;
    }

    let update = UserUpdate {
        display_name: field("name"),
        first_name: field("first_name"),
        last_name: field("last_name"),
        nickname: field("nickname"),
        description: field("description"),
        url: field("url"),
        locale: field("locale"),
        clear_roles: roles.is_some(),
        ..UserUpdate::default()
    };
    match update_user(ctx, id as u64, &update) {
        Ok(()) => {}
        Err(ModelError::Invalid(code, message)) => {
            return Ok(Ok(error_response(500, code, message, Vec::new())));
        }
        Err(error) => return Err(format_error(error)),
    }
    for role in assigned_roles {
        add_role(ctx, id as u64, &role).map_err(format_error)?;
    }
    let prefix = ctx.table_prefix();
    let user = ctx
        .query_rows(&format!(
            "SELECT * FROM {prefix}users WHERE ID = {id} LIMIT 1"
        ))?
        .into_iter()
        .next()
        .ok_or(RestError::Database)?;
    Ok(Ok(crate::users::prepare_item_edit(ctx, &user)?))
}
