//! WP_REST_Application_Passwords_Controller where application passwords are
//! unavailable.
//!
//! `wp_is_application_passwords_available()` is `is_ssl()` or a `local`
//! environment type (filterable). Every permission callback of the controller
//! starts with `get_user()`, which returns the 501 `application_passwords_disabled`
//! error while they are unavailable, so that error answers every method of
//! every route, for every role including logged-out requests, once the
//! arguments validate. The available case (the password store, the Basic
//! authentication and the handlers) is not ported and raises Unsupported.
use crate::handlers::{self, Check, Handler, Permission, Validate, Validator, Verdict};
use crate::params::{Invalid, invalid_response};
use crate::{
    Outcome, RestContext, RestError, RestErrorResponse, RestResponse, assoc, require_unhooked, text,
};
use wprs_php::{Key, Value};

pub(crate) const COLLECTION: &str = r"/wp/v2/users/(?P<user_id>(?:[\d]+|me))/application-passwords";
pub(crate) const INTROSPECT: &str =
    r"/wp/v2/users/(?P<user_id>(?:[\d]+|me))/application-passwords/introspect";
pub(crate) const ITEM: &str =
    r"/wp/v2/users/(?P<user_id>(?:[\d]+|me))/application-passwords/(?P<uuid>[\w\-]+)";

/// Whether `route` is one of the controller's routes.
pub(crate) fn is_route(route: &str) -> bool {
    matches!(route, COLLECTION | INTROSPECT | ITEM)
}

/// wp_is_application_passwords_available(): false over plain HTTP in a
/// non-local environment (the HTTP-only site the REST server runs on).
fn available<C: RestContext>(ctx: &mut C) -> Result<bool, RestError> {
    require_unhooked(ctx, "wp_is_application_passwords_available")?;
    if std::env::var_os("WP_ENVIRONMENT_TYPE").is_some() {
        return Err(RestError::Unsupported(
            "WP_ENVIRONMENT_TYPE from the environment".into(),
        ));
    }
    Ok(false)
}

/// Every permission_callback: get_user() first.
fn permission<C: RestContext>(ctx: &mut C, _: &Check<'_>) -> Verdict {
    if available(ctx)? {
        return Err(RestError::Unsupported("application passwords".into()));
    }
    Ok(Err(RestErrorResponse {
        code: "application_passwords_disabled",
        message: "Application passwords are not available.",
        status: 501,
    }))
}

fn handler<C: RestContext>(_: &mut C, _: &handlers::Call<'_>) -> Outcome {
    Err(RestError::Unsupported("application passwords".into()))
}

/// wp_is_uuid() without a version.
fn is_uuid(value: &[u8]) -> bool {
    value.len() == 36
        && value.iter().enumerate().all(|(i, byte)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

/// The create and update arguments, in the schema's registration order
/// (`app_id`, `name`): rest_validate_request_arg for each non-null value.
fn validate_body<C: RestContext>(
    _: &mut C,
    request: &Validate<'_>,
) -> Result<Option<RestResponse>, RestError> {
    let get = |name: &str| match request.args.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        None | Some(Value::Null) => None,
        Some(value) => Some(value),
    };
    let mut invalid = Vec::new();
    match get("app_id") {
        None => {}
        // oneOf: a UUID string or the empty string.
        Some(Value::String(app_id)) if app_id.is_empty() || is_uuid(app_id) => {}
        Some(_) => {
            return Err(RestError::Unsupported(
                "an application password app_id the schema rejects".into(),
            ));
        }
    }
    match get("name") {
        None => {}
        Some(Value::String(name)) => {
            let Ok(name_text) = std::str::from_utf8(name) else {
                return Err(RestError::Unsupported("a non-UTF-8 name".into()));
            };
            if name_text.is_empty() {
                invalid.push(Invalid {
                    name: "name",
                    code: "rest_too_short",
                    message: "name must be at least 1 character long.".into(),
                    data: Value::Null,
                });
            } else if name_text.chars().all(char::is_whitespace) {
                // pattern `.*\S.*` (u modifier: \S is Unicode-aware).
                if name_text.contains('\u{180e}') {
                    return Err(RestError::Unsupported("U+180E in a name".into()));
                }
                invalid.push(Invalid {
                    name: "name",
                    code: "rest_invalid_pattern",
                    message: "name does not match pattern .*\\S.*.".into(),
                    data: Value::Null,
                });
            }
        }
        Some(Value::Array(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_)) => {
            invalid.push(Invalid {
                name: "name",
                code: "rest_invalid_type",
                message: "name is not of type string.".into(),
                data: assoc(vec![("param", text(b"name"))]),
            });
        }
        Some(_) => return Err(RestError::Unsupported("an unexpected name value".into())),
    }
    Ok((!invalid.is_empty()).then(|| invalid_response(invalid)))
}

/// This module's REST handlers (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<Handler<C>> {
    vec![
        Handler::new(COLLECTION, handlers::READABLE, handler::<C>),
        Handler::new(COLLECTION, handlers::CREATABLE, handler::<C>),
        Handler::new(COLLECTION, handlers::DELETABLE, handler::<C>),
        Handler::new(INTROSPECT, handlers::READABLE, handler::<C>),
        Handler::new(ITEM, handlers::READABLE, handler::<C>),
        Handler::new(ITEM, handlers::EDITABLE, handler::<C>),
        Handler::new(ITEM, handlers::DELETABLE, handler::<C>),
    ]
}

/// The permission_callback of each endpoint.
pub(crate) fn permissions<C: RestContext>() -> Vec<Permission<C>> {
    vec![
        Permission::new(COLLECTION, handlers::READABLE, permission::<C>),
        Permission::new(COLLECTION, handlers::CREATABLE, permission::<C>),
        Permission::new(COLLECTION, handlers::DELETABLE, permission::<C>),
        Permission::new(INTROSPECT, handlers::READABLE, permission::<C>),
        Permission::new(ITEM, handlers::READABLE, permission::<C>),
        Permission::new(ITEM, handlers::EDITABLE, permission::<C>),
        Permission::new(ITEM, handlers::DELETABLE, permission::<C>),
    ]
}

/// The argument check of the endpoints that take the item schema's arguments.
pub(crate) fn validators<C: RestContext>() -> Vec<Validator<C>> {
    vec![
        Validator::new(COLLECTION, handlers::CREATABLE, validate_body::<C>),
        Validator::new(ITEM, handlers::EDITABLE, validate_body::<C>),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids() {
        assert!(is_uuid(b"123e4567-e89b-12d3-a456-426614174000"));
        assert!(!is_uuid(b"123e4567-e89b-12d3-a456-42661417400"));
        assert!(!is_uuid(b"123e4567e89b-12d3-a456-4266141740000"));
        assert!(!is_uuid(b"123e4567-e89b-12d3-a456-42661417400g"));
    }

    #[test]
    fn routes_are_distinct() {
        let routes = [COLLECTION, INTROSPECT, ITEM];
        for (i, a) in routes.iter().enumerate() {
            assert!(is_route(a));
            assert!(routes[i + 1..].iter().all(|b| a != b));
        }
    }
}
