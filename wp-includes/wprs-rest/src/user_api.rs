//! `wp-includes/user.php` helpers: `validate_username`, `wp_get_password_hint`,
//! `wp_get_user_contact_methods`, `_wp_get_user_contactmethods`,
//! `_get_additional_user_keys`, `get_user_count`, `wp_is_large_user_count`,
//! `wp_is_password_reset_allowed_for_user`, `get_blogs_of_user`,
//! `is_user_member_of_blog`, `add_user_meta`, `update_user_meta`,
//! `delete_user_option` and `get_users`.

use crate::post_writes::model_error;
use crate::{RestContext, RestError};
use wprs_hooks::apply_filters;
use wprs_model::meta::{self, MetaType};
use wprs_php::{Key, PhpArray, Value};

fn put(arr: &mut PhpArray, key: &str, value: Value) {
    arr.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn user_id_u64(id: i64) -> u64 {
    u64::try_from(id).unwrap_or(0)
}

/// `validate_username( $username )`.
pub fn validate_username<C: RestContext>(ctx: &mut C, username: &[u8]) -> Result<Value, RestError> {
    let sanitized = wprs_formatting::slug::sanitize_user::<C, ()>(ctx, username, true)
        .map_err(|_| RestError::Unsupported("sanitize_user".into()))?;
    let valid = sanitized == username && !sanitized.is_empty() && sanitized != b"0";
    Ok(apply_filters(
        ctx,
        "validate_username",
        Value::Bool(valid),
        &[Value::String(username.to_vec())],
    ))
}

/// `wp_get_password_hint()`.
pub fn wp_get_password_hint<C: RestContext>(ctx: &mut C) -> Value {
    let hint = text(
        "Hint: The password should be at least twelve characters long. To make it stronger, use upper and lower case letters, numbers, and symbols like ! \" ? $ % ^ &amp; ).",
    );
    apply_filters(ctx, "password_hint", hint, &[])
}

/// `wp_get_user_contact_methods( $user = null )`.
pub fn wp_get_user_contact_methods<C: RestContext>(ctx: &mut C, user: &Value) -> Value {
    apply_filters(
        ctx,
        "user_contactmethods",
        Value::Array(PhpArray::new()),
        std::slice::from_ref(user),
    )
}

/// `_get_additional_user_keys( $user )`.
pub fn get_additional_user_keys<C: RestContext>(ctx: &mut C, user: &Value) -> Value {
    let mut keys = PhpArray::new();
    let mut next = 0i64;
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
        keys.insert(Key::Int(next), text(key));
        next += 1;
    }
    if let Value::Array(methods) = wp_get_user_contact_methods(ctx, user) {
        for (key, _) in methods.iter() {
            keys.insert(
                Key::Int(next),
                match key {
                    Key::Int(n) => Value::Int(*n),
                    Key::String(s) => Value::String(s.clone()),
                },
            );
            next += 1;
        }
    }
    Value::Array(keys)
}

/// `get_user_count()` on a single site: `(int) get_option( 'user_count', -1 )`.
pub fn get_user_count<C: RestContext>(ctx: &mut C) -> Result<i64, RestError> {
    Ok(match wprs_options::get(ctx, "user_count", None)? {
        Value::Null | Value::Bool(false) => -1,
        other => other.to_int(),
    })
}

/// `wp_is_large_user_count()` on a single site.
pub fn wp_is_large_user_count<C: RestContext>(ctx: &mut C) -> Result<Value, RestError> {
    let count = get_user_count(ctx)?;
    Ok(apply_filters(
        ctx,
        "wp_is_large_user_count",
        Value::Bool(count > 10000),
        &[Value::Int(count), Value::Null],
    ))
}

/// `wp_is_password_reset_allowed_for_user( $user )` for a user ID.
pub fn wp_is_password_reset_allowed_for_user<C: RestContext>(
    ctx: &mut C,
    user: &Value,
) -> Result<Value, RestError> {
    let Some(found) =
        wprs_auth::capabilities::get_userdata(ctx, user).map_err(|_| RestError::Database)?
    else {
        return Ok(Value::Bool(false));
    };
    Ok(apply_filters(
        ctx,
        "allow_password_reset",
        Value::Bool(true),
        &[Value::Int(found.id)],
    ))
}

/// `get_blogs_of_user( $user_id, $all = false )` on a single site.
pub fn get_blogs_of_user<C: RestContext>(
    ctx: &mut C,
    user_id: &Value,
    all: bool,
) -> Result<Value, RestError> {
    let id = user_id.to_int();
    if id == 0 {
        return Ok(Value::Array(PhpArray::new()));
    }
    let sites = apply_filters(
        ctx,
        "pre_get_blogs_of_user",
        Value::Null,
        &[Value::Int(id), Value::Bool(all)],
    );
    if !matches!(sites, Value::Null) {
        return Ok(sites);
    }
    let prefix = ctx.table_prefix();
    // get_user_meta( $user_id ) reads absint( $user_id ).
    let meta_id = id.unsigned_abs();
    let has_meta = !ctx
        .query_column(&format!(
            "SELECT umeta_id FROM {prefix}usermeta WHERE user_id = {meta_id} LIMIT 1"
        ))?
        .is_empty();
    if !has_meta {
        return Ok(Value::Array(PhpArray::new()));
    }
    let mut site = PhpArray::new();
    put(&mut site, "userblog_id", Value::Int(1));
    put(
        &mut site,
        "blogname",
        wprs_options::get(ctx, "blogname", None)?,
    );
    put(&mut site, "domain", text(""));
    put(&mut site, "path", text(""));
    put(&mut site, "site_id", Value::Int(1));
    put(
        &mut site,
        "siteurl",
        wprs_options::get(ctx, "siteurl", None)?,
    );
    put(&mut site, "archived", Value::Int(0));
    put(&mut site, "spam", Value::Int(0));
    put(&mut site, "deleted", Value::Int(0));
    let mut sites = PhpArray::new();
    sites.insert(
        Key::Int(1),
        Value::Object {
            class: "stdClass".to_owned(),
            properties: site,
        },
    );
    Ok(Value::Array(sites))
}

/// `is_user_member_of_blog( $user_id )` on a single site: whether the user exists.
pub fn is_user_member_of_blog<C: RestContext>(
    ctx: &mut C,
    user_id: &Value,
) -> Result<bool, RestError> {
    let mut id = user_id.to_int();
    if id == 0 {
        id = i64::try_from(wprs_auth::capabilities::CapabilityContext::current_user_id(
            ctx,
        ))
        .unwrap_or(0);
    }
    if id == 0 {
        return Ok(false);
    }
    Ok(wprs_auth::capabilities::get_userdata(ctx, &Value::Int(id))
        .map_err(|_| RestError::Database)?
        .is_some())
}

/// `add_user_meta( $user_id, $meta_key, $meta_value, $unique = false )`.
pub fn add_user_meta<C: RestContext>(
    ctx: &mut C,
    user_id: &Value,
    key: &[u8],
    value: Value,
    unique: bool,
) -> Result<Value, RestError> {
    if !user_id.numeric_value().is_some() {
        return Ok(Value::Bool(false));
    }
    let id = user_id_u64(user_id.to_int().abs());
    Ok(
        match meta::add(ctx, MetaType::User, id, key, value, unique).map_err(model_error)? {
            Some(meta_id) => Value::Int(meta_id as i64),
            None => Value::Bool(false),
        },
    )
}

/// `update_user_meta( $user_id, $meta_key, $meta_value )`.
pub fn update_user_meta<C: RestContext>(
    ctx: &mut C,
    user_id: &Value,
    key: &[u8],
    value: Value,
) -> Result<Value, RestError> {
    if !user_id.numeric_value().is_some() {
        return Ok(Value::Bool(false));
    }
    let id = user_id_u64(user_id.to_int().abs());
    meta::update_value(ctx, MetaType::User, id, key, value).map_err(model_error)
}

/// `delete_user_option( $user_id, $option_name, $is_global = false )` for
/// the single site's table prefix.
pub fn delete_user_option<C: RestContext>(
    ctx: &mut C,
    user_id: &Value,
    option_name: &[u8],
    is_global: bool,
) -> Result<Value, RestError> {
    let mut name = Vec::new();
    if !is_global {
        name.extend_from_slice(ctx.table_prefix().as_bytes());
    }
    name.extend_from_slice(option_name);
    if !user_id.numeric_value().is_some() {
        return Ok(Value::Bool(false));
    }
    let id = user_id_u64(user_id.to_int().abs());
    Ok(Value::Bool(
        meta::delete(ctx, MetaType::User, id, &name).map_err(model_error)?,
    ))
}

/// `get_users( $args )` for `fields` of `ID`, `all` (the users' IDs) or a
/// single `users` column.
pub fn get_users<C: RestContext>(ctx: &mut C, args: &Value) -> Result<Value, RestError> {
    let mut parsed = wprs_formatting::query_arg::wp_parse_args(ctx, args, &Value::Null);
    put(&mut parsed, "count_total", Value::Bool(false));
    let fields = parsed.get_bytes(b"fields").cloned();
    if let Some(Value::String(name)) = &fields
        && name != b"ID"
        && name != b"id"
        && name != b"all"
    {
        // A single column: the query selects IDs, the column is read per user.
        put(&mut parsed, "fields", text("ID"));
    }
    let result = wprs_query::user_query::query(ctx, &parsed).map_err(|error| match error {
        wprs_query::QueryError::Unsupported(why) => RestError::Unsupported(why.into()),
        _ => RestError::Database,
    })?;
    let mut out = PhpArray::new();
    match fields {
        None | Some(Value::Null) => {
            for (i, id) in result.ids.iter().enumerate() {
                out.insert(Key::Int(i as i64), Value::Int(*id));
            }
        }
        Some(Value::String(name)) if name == b"ID" || name == b"id" || name == b"all" => {
            for (i, id) in result.ids.iter().enumerate() {
                let value = if name == b"all" {
                    Value::Int(*id)
                } else {
                    Value::String(id.to_string().into_bytes())
                };
                out.insert(Key::Int(i as i64), value);
            }
        }
        Some(Value::String(name)) => {
            let column = String::from_utf8_lossy(&name).into_owned();
            if !column
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                return Err(RestError::Unsupported(
                    "get_users with an arbitrary fields value".into(),
                ));
            }
            let prefix = ctx.table_prefix();
            for (i, id) in result.ids.iter().enumerate() {
                let value = ctx
                    .query_column(&format!(
                        "SELECT {column} FROM {prefix}users WHERE ID = {id}"
                    ))?
                    .into_iter()
                    .next()
                    .map_or(Value::Null, Value::String);
                out.insert(Key::Int(i as i64), value);
            }
        }
        Some(_) => {
            return Err(RestError::Unsupported(
                "get_users with an array fields value".into(),
            ));
        }
    }
    Ok(Value::Array(out))
}
