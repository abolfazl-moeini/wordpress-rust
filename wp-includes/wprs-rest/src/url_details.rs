//! WP_REST_URL_Details_Controller (`/wp-block-editor/v1/url-details`) and
//! http.php::wp_http_validate_url.
//!
//! wprs has no outbound HTTP client yet. With WP_HTTP_BLOCK_EXTERNAL (as the
//! harness configures both sides), WP_Http::block_request() refuses every
//! request except to the site itself, so the controller answers
//! `no_response`; any request that would leave the process (a site-host
//! fetch, or with external HTTP allowed) is refused as not implemented, as
//! is a cached remote document (its metadata parsing is not ported).
use crate::{
    Outcome, RestContext, RestError, RestErrorResponse, RestResponse, assoc, list,
    require_unhooked, text, unsupported,
};
use wprs_php::{Key, PhpArray, Value};

pub(crate) const ROUTE: &str = "/wp-block-editor/v1/url-details";

fn component(url: &[u8], part: i64) -> Option<Value> {
    match wprs_formatting::url_parse::wp_parse_url(url, part) {
        Value::Null | Value::Bool(false) => None,
        value => Some(value),
    }
}

fn bytes(value: &Option<Value>) -> Option<Vec<u8>> {
    match value {
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}

/// gethostbyname(): the host's first IPv4 address, or the host itself.
fn gethostbyname(host: &str) -> String {
    use std::net::ToSocketAddrs;
    match (host, 80).to_socket_addrs() {
        Ok(addresses) => addresses
            .filter_map(|a| match a.ip() {
                std::net::IpAddr::V4(ip) => Some(ip.to_string()),
                std::net::IpAddr::V6(_) => None,
            })
            .next()
            .unwrap_or_else(|| host.to_string()),
        Err(_) => host.to_string(),
    }
}

/// The private, reserved and special-purpose IPv4 ranges
/// wp_http_validate_url() rejects unless http_request_host_is_external says
/// otherwise.
fn local_ip(ip: &str) -> bool {
    let parts: Vec<i64> = ip
        .split('.')
        .map(|p| p.parse::<i64>().unwrap_or(0))
        .collect();
    let p = |i: usize| parts.get(i).copied().unwrap_or(0);
    p(0) == 127
        || p(0) == 10
        || p(0) == 0
        || (p(0) == 172 && (16..=31).contains(&p(1)))
        || (p(0) == 192 && p(1) == 168)
        || (p(0) == 192 && p(1) == 0 && p(2) == 0)
        || (p(0) == 192 && p(1) == 0 && p(2) == 2)
        || (p(0) == 192 && p(1) == 88 && p(2) == 99)
        || (p(0) == 198 && p(1) == 51 && p(2) == 100)
        || (p(0) == 203 && p(1) == 0 && p(2) == 113)
        || (p(0) == 169 && p(1) == 254)
        || (p(0) == 100 && (64..=127).contains(&p(1)))
        || (p(0) == 198 && (18..=19).contains(&p(1)))
        || (224..=239).contains(&p(0))
        || p(0) >= 240
}

fn dotted_quad(host: &str) -> bool {
    let octet = |s: &str| {
        !s.is_empty()
            && s.bytes().all(|b| b.is_ascii_digit())
            && (s.len() == 1 || !s.starts_with('0'))
            && s.parse::<u32>().is_ok_and(|n| n <= 255)
    };
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| octet(p))
}

/// http.php::wp_http_validate_url: the URL when it is a safe http(s) URL.
pub(crate) fn wp_http_validate_url<C: RestContext>(
    ctx: &mut C,
    url: &Value,
) -> Result<Option<Vec<u8>>, RestError> {
    let Value::String(url) = url else {
        return Ok(None);
    };
    if url.is_empty() || Value::String(url.clone()).numeric_value().is_some() {
        return Ok(None);
    }
    for hook in ["http_request_host_is_external", "http_allowed_safe_ports"] {
        require_unhooked(ctx, hook)?;
    }
    let mut allowed = PhpArray::new();
    allowed.insert(Key::Int(0), text(b"http"));
    allowed.insert(Key::Int(1), text(b"https"));
    let cleaned = wprs_formatting::protocols::bad_protocol(url, &allowed)
        .map_err(|e| RestError::Unsupported(e.0.to_string()))?;
    if cleaned.is_empty() || !cleaned.eq_ignore_ascii_case(url) {
        return Ok(None);
    }
    // PHP_URL_HOST 1, PHP_URL_PORT 2, PHP_URL_USER 3, PHP_URL_PASS 4.
    if matches!(
        wprs_formatting::url_parse::wp_parse_url(&cleaned, -1),
        Value::Bool(false)
    ) {
        return Ok(None);
    }
    let Some(host) = bytes(&component(&cleaned, 1)).filter(|h| !h.is_empty() && h != b"0") else {
        return Ok(None);
    };
    if component(&cleaned, 3).is_some() || component(&cleaned, 4).is_some() {
        return Ok(None);
    }
    if host.iter().any(|b| b":#?[]".contains(b)) {
        return Ok(None);
    }
    let home = match wprs_options::get(ctx, "home", None)? {
        Value::String(home) => home,
        _ => Vec::new(),
    };
    let home_host = bytes(&component(&home, 1));
    let same_host = home_host
        .as_ref()
        .is_some_and(|h| h.eq_ignore_ascii_case(&host));
    let host = String::from_utf8_lossy(&host).trim_matches('.').to_string();
    if !same_host {
        let ip = if dotted_quad(&host) {
            host.clone()
        } else {
            let ip = gethostbyname(&host);
            if ip == host {
                return Ok(None);
            }
            ip
        };
        if !ip.is_empty() && local_ip(&ip) {
            return Ok(None);
        }
    }
    let Some(port) = component(&cleaned, 2)
        .map(|p| p.to_int())
        .filter(|p| *p != 0)
    else {
        return Ok(Some(cleaned));
    };
    if [80, 443, 8080].contains(&port) {
        return Ok(Some(cleaned));
    }
    if same_host && component(&home, 2).is_some_and(|p| p.to_int() == port) {
        return Ok(Some(cleaned));
    }
    Ok(None)
}

/// WP_Http::block_request with WP_HTTP_BLOCK_EXTERNAL defined (and no
/// WP_ACCESSIBLE_HOSTS): every host but localhost and the site's own.
pub(crate) fn block_request<C: RestContext>(ctx: &mut C, url: &[u8]) -> Result<bool, RestError> {
    if wprs_formatting::url_parse::wp_parse_url(url, -1) == Value::Bool(false) {
        return Ok(true);
    }
    let host = bytes(&component(url, 1)).unwrap_or_default();
    let siteurl = match wprs_options::get(ctx, "siteurl", None)? {
        Value::String(url) => url,
        _ => Vec::new(),
    };
    if host == b"localhost" || bytes(&component(&siteurl, 1)).is_some_and(|h| h == host) {
        require_unhooked(ctx, "block_local_requests")?;
        return Ok(false);
    }
    Ok(true)
}

fn error(code: &'static str, message: &'static str, status: u16) -> Outcome {
    Ok(Err(RestErrorResponse {
        code,
        message,
        status,
    }))
}

/// The has_valid_params part of the route: `url` is required and must pass
/// wp_http_validate_url (its validate_callback). Some(response) on failure.
pub(crate) fn validate_params<C: RestContext>(
    ctx: &mut C,
    get: &PhpArray,
) -> Result<Option<RestResponse>, RestError> {
    let response = |code: &str, message: &str, data: Value| {
        let mut response = RestResponse::new(assoc(vec![
            ("code", text(code.as_bytes())),
            ("message", text(message.as_bytes())),
            ("data", data),
        ]));
        response.status = 400;
        response
    };
    let Some(url) = get.get(&Key::from_bytes(b"url".to_vec())) else {
        return Ok(Some(response(
            "rest_missing_callback_param",
            "Missing parameter(s): url",
            assoc(vec![
                ("status", Value::Int(400)),
                ("params", list(vec![text(b"url")])),
            ]),
        )));
    };
    if wp_http_validate_url(ctx, url)?.is_none() {
        return Ok(Some(response(
            "rest_invalid_param",
            "Invalid parameter(s): url",
            assoc(vec![
                ("status", Value::Int(400)),
                ("params", assoc(vec![("url", text(b"Invalid parameter."))])),
                ("details", Value::Array(PhpArray::new())),
            ]),
        )));
    }
    Ok(None)
}

/// permissions_check: edit_posts, or any show_in_rest post type's
/// edit_posts capability (edit_pages, edit_theme_options for the core ones).
pub(crate) fn permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    for cap in [
        b"edit_posts".as_slice(),
        b"edit_pages",
        b"edit_theme_options",
    ] {
        if crate::can(ctx, cap, &[])? {
            return Ok(Ok(()));
        }
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_view_url_details",
        message: "Sorry, you are not allowed to process remote URLs.",
        status: crate::auth_required_code(ctx),
    }))
}

/// parse_url_details.
pub(crate) fn parse_url_details<C: RestContext>(ctx: &mut C, get: &PhpArray) -> Outcome {
    for hook in [
        "rest_url_details_http_request_args",
        "rest_url_details_cache_expiration",
        "rest_prepare_url_details",
        "pre_http_request",
        "http_request_args",
    ] {
        require_unhooked(ctx, hook)?;
    }
    // sanitize_url( $request['url'] ), then untrailingslashit().
    let raw = match get.get(&Key::from_bytes(b"url".to_vec())) {
        Some(Value::String(url)) => url.clone(),
        _ => return unsupported("non-string url-details URLs"),
    };
    let mut url = match wprs_formatting::url::esc_url_raw(ctx, Value::String(raw), Value::Null)
        .map_err(|e| RestError::Unsupported(e.0.to_string()))?
    {
        Value::String(url) => url,
        _ => Vec::new(),
    };
    while matches!(url.last(), Some(b'/' | b'\\')) {
        url.pop();
    }
    if url.is_empty() || url == b"0" {
        return error("rest_invalid_url", "Invalid URL", 404);
    }
    let key = format!(
        "g_url_details_response_{}",
        wprs_php::functions::md5_hex(&url)
    );
    let cached = wprs_options::site_transients::get(ctx, &key)?;
    if cached.to_bool() {
        return unsupported("url-details metadata from a cached remote document");
    }
    // wp_safe_remote_get(): reject_unsafe_urls, then block_request().
    let refused = wp_http_validate_url(ctx, &Value::String(url.clone()))?.is_none()
        || (ctx.block_external_http() && block_request(ctx, &url)?);
    if !refused {
        return unsupported("outbound HTTP requests");
    }
    error(
        "no_response",
        "URL not found. Response returned a non-200 status code for this URL.",
        404,
    )
}

/// This module's REST handlers (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<crate::handlers::Handler<C>> {
    use crate::handlers::{Handler, READABLE};
    vec![Handler::new(ROUTE, READABLE, |ctx, c| {
        parse_url_details(ctx, c.args)
    })]
}

/// The argument check of each endpoint.
pub(crate) fn validators<C: RestContext>() -> Vec<crate::handlers::Validator<C>> {
    use crate::handlers::{READABLE, Validator};
    vec![Validator::new(ROUTE, READABLE, |ctx, v| {
        validate_params(ctx, v.args)
    })]
}

/// The permission_callback of each endpoint.
pub(crate) fn permissions<C: RestContext>() -> Vec<crate::handlers::Permission<C>> {
    use crate::handlers::{Permission, READABLE};
    vec![Permission::new(ROUTE, READABLE, |ctx, _| permission(ctx))]
}
