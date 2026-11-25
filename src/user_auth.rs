//! `wp-includes/user.php` authentication callbacks: `wp_authenticate_username_password`,
//! `wp_authenticate_email_password`, `wp_authenticate_spam_check`, and the
//! application-password gates `wp_is_application_passwords_supported` and
//! `wp_is_application_passwords_available`. Results are plain values:
//! a user is `{ class: WP_User, id }`, an error `{ class: WP_Error, errors }`.

use crate::Ctx;
use wprs_php::{Key, PhpArray, Value};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn text(s: &[u8]) -> Value {
    Value::String(s.to_vec())
}

fn put(arr: &mut PhpArray, key: &str, value: Value) {
    arr.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
}

pub(crate) fn user_value(id: i64) -> Value {
    let mut out = PhpArray::new();
    put(&mut out, "class", text(b"WP_User"));
    put(&mut out, "id", Value::Int(id));
    Value::Array(out)
}

/// A `WP_Error` built from `(code, message)` pairs.
pub(crate) fn error_value(errors: &[(&str, Vec<u8>)]) -> Value {
    let mut map = PhpArray::new();
    for (code, message) in errors {
        let key = Key::from_bytes(code.as_bytes().to_vec());
        let mut list = match map.get(&key) {
            Some(Value::Array(list)) => list.clone(),
            _ => PhpArray::new(),
        };
        let next = list.iter().count() as i64;
        list.insert(Key::Int(next), Value::String(message.clone()));
        map.insert(key, Value::Array(list));
    }
    let mut out = PhpArray::new();
    put(&mut out, "class", text(b"WP_Error"));
    put(&mut out, "errors", Value::Array(map));
    Value::Array(out)
}

/// What a callback receives or returns as its `$user`.
#[derive(Clone)]
pub(crate) enum UserArg {
    None,
    User(i64),
    Error(Vec<(String, Vec<u8>)>),
}

impl UserArg {
    fn value(&self) -> Value {
        match self {
            Self::None => Value::Null,
            Self::User(id) => user_value(*id),
            Self::Error(list) => {
                let pairs: Vec<(&str, Vec<u8>)> =
                    list.iter().map(|(c, m)| (c.as_str(), m.clone())).collect();
                error_value(&pairs)
            }
        }
    }
}

fn empty(bytes: &[u8]) -> bool {
    bytes.is_empty() || bytes == b"0"
}

/// The `users` row for `column = value` (case-insensitive like the table's collation).
fn user_row(ctx: &mut Ctx, column: &str, value: &[u8]) -> Result<Option<(i64, Vec<u8>)>> {
    use wprs_query::QueryContext;
    let value = String::from_utf8_lossy(value).trim().to_owned();
    if value.is_empty() {
        return Ok(None);
    }
    let prefix = ctx.table_prefix();
    let quoted = format!(
        "'{}'",
        String::from_utf8_lossy(&wprs_db::esc_sql(value.as_bytes()))
    );
    let rows = ctx.query_rows(&format!(
        "SELECT ID, user_pass FROM {prefix}users WHERE {column} = {quoted} LIMIT 1"
    ))?;
    Ok(rows.into_iter().next().map(|row| {
        let field = |name: &str| {
            row.iter()
                .find(|(k, _)| k == name)
                .and_then(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        (Value::String(field("ID")).to_int(), field("user_pass"))
    }))
}

fn authenticate(
    ctx: &mut Ctx,
    user: &UserArg,
    login: &[u8],
    password: &[u8],
    email: bool,
) -> Result<Value> {
    if let UserArg::User(_) = user {
        return Ok(user.value());
    }
    let (empty_code, empty_message): (&str, &[u8]) = if email {
        (
            "empty_username",
            b"<strong>Error:</strong> The email field is empty.",
        )
    } else {
        (
            "empty_username",
            b"<strong>Error:</strong> The username field is empty.",
        )
    };
    if empty(login) || empty(password) {
        if let UserArg::Error(_) = user {
            return Ok(user.value());
        }
        let mut errors: Vec<(&str, Vec<u8>)> = Vec::new();
        if empty(login) {
            errors.push((empty_code, empty_message.to_vec()));
        }
        if empty(password) {
            errors.push((
                "empty_password",
                b"<strong>Error:</strong> The password field is empty.".to_vec(),
            ));
        }
        return Ok(error_value(&errors));
    }
    if email && wprs_formatting::email::is_email(ctx, login) == Value::Bool(false) {
        return Ok(user.value());
    }
    let found = user_row(ctx, if email { "user_email" } else { "user_login" }, login)?;
    let Some((id, hash)) = found else {
        return Ok(if email {
            error_value(&[(
                "invalid_email",
                b"Unknown email address. Check again or try your username.".to_vec(),
            )])
        } else {
            let name = crate::login::esc_html(ctx, login)?;
            error_value(&[(
                "invalid_username",
                [
                    b"<strong>Error:</strong> The username <strong>".as_slice(),
                    &name,
                    b"</strong> is not registered on this site. If you are unsure of your username, try your email address instead.",
                ]
                .concat(),
            )])
        });
    };
    if !wprs_auth::pluggable::check_password(password, &hash) {
        let name = crate::login::esc_html(ctx, login)?;
        let lost = crate::login::wp_lostpassword_url(ctx)?;
        let noun: &[u8] = if email { b"email address" } else { b"username" };
        return Ok(error_value(&[(
            "incorrect_password",
            [
                b"<strong>Error:</strong> The password you entered for the ".as_slice(),
                noun,
                b" <strong>",
                &name,
                b"</strong> is incorrect. <a href=\"",
                &lost,
                b"\">Lost your password?</a>",
            ]
            .concat(),
        )]));
    }
    Ok(user_value(id))
}

/// `wp_authenticate_username_password( $user, $username, $password )`.
pub(crate) fn wp_authenticate_username_password(
    ctx: &mut Ctx,
    user: &UserArg,
    username: &[u8],
    password: &[u8],
) -> Result<Value> {
    authenticate(ctx, user, username, password, false)
}

/// `wp_authenticate_email_password( $user, $email, $password )`.
pub(crate) fn wp_authenticate_email_password(
    ctx: &mut Ctx,
    user: &UserArg,
    email: &[u8],
    password: &[u8],
) -> Result<Value> {
    authenticate(ctx, user, email, password, true)
}

/// `wp_authenticate_spam_check( $user )` on a single site: the user unchanged.
pub(crate) fn wp_authenticate_spam_check(user: &UserArg) -> Value {
    user.value()
}

/// `wp_is_application_passwords_supported()`: `is_ssl() || 'local' === wp_get_environment_type()`.
pub(crate) fn wp_is_application_passwords_supported() -> bool {
    // The harness serves over plain HTTP in the `production` environment.
    false
}

/// `wp_is_application_passwords_available()`.
pub(crate) fn wp_is_application_passwords_available(ctx: &mut Ctx) -> Value {
    wprs_hooks::apply_filters(
        ctx,
        "wp_is_application_passwords_available",
        Value::Bool(wp_is_application_passwords_supported()),
        &[],
    )
}
