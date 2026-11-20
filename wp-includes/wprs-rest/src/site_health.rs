//! WP_REST_Site_Health_Controller's test routes (`/wp-site-health/v1/tests/*`).
//! The tests themselves are WP_Site_Health methods, which live with the admin
//! screens; RestContext::site_health_test runs them.
use crate::{
    Outcome, RestContext, RestError, RestErrorResponse, RestResponse, can, require_unhooked,
};
use wprs_php::Value;

/// (route, test name for validate_request_permission and the callback).
pub(crate) const TESTS: [(&str, &str); 6] = [
    (
        "/wp-site-health/v1/tests/background-updates",
        "background_updates",
    ),
    (
        "/wp-site-health/v1/tests/loopback-requests",
        "loopback_requests",
    ),
    ("/wp-site-health/v1/tests/https-status", "https_status"),
    (
        "/wp-site-health/v1/tests/dotorg-communication",
        "dotorg_communication",
    ),
    (
        "/wp-site-health/v1/tests/authorization-header",
        "authorization_header",
    ),
    ("/wp-site-health/v1/tests/page-cache", "page_cache"),
];

pub(crate) fn test_name(route: &str) -> Option<&'static str> {
    TESTS.iter().find(|(r, _)| *r == route).map(|(_, t)| *t)
}

/// validate_request_permission( $check ).
pub(crate) fn permission<C: RestContext>(
    ctx: &mut C,
    check: &str,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    require_unhooked(ctx, &format!("site_health_test_rest_capability_{check}"))?;
    if can(ctx, b"view_site_health_checks", &[])? {
        Ok(Ok(()))
    } else {
        Ok(Err(RestErrorResponse {
            code: "rest_forbidden",
            message: "Sorry, you are not allowed to do that.",
            status: crate::auth_required_code(ctx),
        }))
    }
}

/// test_{check}(): the WP_Site_Health result array.
pub(crate) fn test<C: RestContext>(ctx: &mut C, check: &str) -> Outcome {
    let result = ctx
        .site_health_test(check)
        .map_err(RestError::Unsupported)?;
    Ok(Ok(RestResponse::new(Value::from_json(result))))
}

/// This module's REST handlers (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<crate::handlers::Handler<C>> {
    use crate::handlers::{Handler, READABLE};
    TESTS
        .iter()
        .map(|(route, _)| {
            Handler::new(route, READABLE, |ctx, c| {
                test(ctx, test_name(c.route).unwrap_or_default())
            })
        })
        .collect()
}

/// The permission callback of each test route.
pub(crate) fn permissions<C: RestContext>() -> Vec<crate::handlers::Permission<C>> {
    use crate::handlers::{Permission, READABLE};
    TESTS
        .iter()
        .map(|(route, _)| {
            Permission::new(route, READABLE, |ctx, c| {
                permission(ctx, test_name(c.route).unwrap_or_default())
            })
        })
        .collect()
}
