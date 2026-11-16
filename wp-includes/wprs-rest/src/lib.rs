#![forbid(unsafe_code)]
//! WP_REST_Server front controller (rest-api.php::rest_api_loaded and
//! class-wp-rest-server.php::serve_request/dispatch) for anonymous GET
//! requests on plain permalinks, plus the ported wp/v2 endpoints.
//!
//! Scope: the request may carry only the `rest_route` query parameter.
//! JSONP, envelopes, embedding, `_fields`, method overrides, CORS origins,
//! authenticated users and callbacks on object-valued REST filters are not
//! ported and raise [`RestError::Unsupported`] before any output is produced.
//! Routes that are registered by core but not ported also raise Unsupported,
//! so an unported endpoint is never reported as `rest_no_route`.
mod comments;
pub mod json;
mod params;
mod posts;
pub mod routes;
mod terms;
pub mod url;
mod users;

use indexmap::IndexMap;
use std::fmt;
use wprs_feeds::{FeedContext, FeedError, Response};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestError {
    Unsupported(String),
    Database,
}
impl fmt::Display for RestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(part) => write!(f, "REST behavior is not implemented: {part}"),
            Self::Database => f.write_str("REST database operation failed"),
        }
    }
}
impl std::error::Error for RestError {}
pub(crate) fn unsupported<T>(part: impl Into<String>) -> Result<T, RestError> {
    Err(RestError::Unsupported(part.into()))
}
impl From<FeedError> for RestError {
    fn from(error: FeedError) -> Self {
        match error {
            FeedError::Database => Self::Database,
            FeedError::Unsupported(part) => Self::Unsupported(part),
        }
    }
}
impl From<wprs_query::QueryError> for RestError {
    fn from(error: wprs_query::QueryError) -> Self {
        match error {
            wprs_query::QueryError::Database => Self::Database,
            other => Self::Unsupported(other.to_string()),
        }
    }
}
impl From<wprs_options::OptionError> for RestError {
    fn from(error: wprs_options::OptionError) -> Self {
        Self::Unsupported(error.to_string())
    }
}
impl From<wprs_php::pcre::PcreError> for RestError {
    fn from(error: wprs_php::pcre::PcreError) -> Self {
        Self::Unsupported(error.to_string())
    }
}

pub trait RestContext:
    FeedContext + wprs_auth::cookie::AuthContext + wprs_auth::cookie::SessionStore
{
    /// get_http_origin(): the request's Origin header, if any.
    fn http_origin(&self) -> Option<Vec<u8>>;
    /// Whether the request carries X-HTTP-Method-Override.
    fn method_override(&self) -> bool;
    /// `$_SERVER['REQUEST_METHOD']`.
    fn request_method(&self) -> &str;
    /// `$_COOKIE[$name]`.
    fn cookie(&self, name: &[u8]) -> Option<&[u8]>;
    /// The names of all request cookies.
    fn cookie_names(&self) -> Vec<&[u8]>;
    /// `$_SERVER['HTTP_X_WP_NONCE']`.
    fn wp_nonce_header(&self) -> Option<&[u8]>;
    /// Whether the request carries an Authorization header.
    fn has_authorization(&self) -> bool;
}

pub(crate) fn text(bytes: &[u8]) -> Value {
    Value::String(bytes.to_vec())
}
pub(crate) fn assoc(pairs: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
    }
    Value::Array(array)
}
pub(crate) fn list(items: Vec<Value>) -> Value {
    let mut array = PhpArray::new();
    for (i, item) in items.into_iter().enumerate() {
        array.insert(Key::Int(i as i64), item);
    }
    Value::Array(array)
}
pub(crate) fn string_of(value: Value, what: &str) -> Result<Vec<u8>, RestError> {
    match value {
        Value::String(s) => Ok(s),
        _ => unsupported(format!("non-string {what}")),
    }
}
/// Object-valued filters (WP_REST_Response, WP_REST_Request, WP_User, ...)
/// run only their core defaults natively; extra callbacks are not ported.
pub(crate) fn require_unhooked<C: RestContext>(ctx: &mut C, name: &str) -> Result<(), RestError> {
    if ctx.hooks().has(name, None, None).to_bool() {
        return unsupported(format!("callbacks on the {name} filter"));
    }
    Ok(())
}

/// A WP_REST_Response's links: rel => [(href, attributes)].
pub(crate) type Links = IndexMap<String, Vec<(Vec<u8>, Vec<(String, Value)>)>>;

pub(crate) fn add_link(
    links: &mut Links,
    rel: &str,
    href: Vec<u8>,
    attributes: Vec<(String, Value)>,
) {
    links
        .entry(rel.to_string())
        .or_default()
        .push((href, attributes));
}

/// WP_REST_Response state carried through dispatch.
pub(crate) struct RestResponse {
    pub status: u16,
    /// WP_REST_Response::header keyed by the given name.
    pub headers: IndexMap<String, String>,
    pub data: Value,
    pub links: Links,
    pub matched_route: Option<usize>,
}
impl RestResponse {
    pub fn new(data: Value) -> Self {
        Self {
            status: 200,
            headers: IndexMap::new(),
            data,
            links: Links::new(),
            matched_route: None,
        }
    }
    /// WP_REST_Response::header($key, $value, $replace).
    pub fn header(&mut self, key: &str, value: String, replace: bool) {
        match self.headers.get_mut(key) {
            Some(existing) if !replace => {
                existing.push_str(", ");
                existing.push_str(&value);
            }
            _ => {
                self.headers.insert(key.to_string(), value);
            }
        }
    }
    /// WP_REST_Response::link_header.
    pub fn link_header(&mut self, rel: &str, link: &[u8], attributes: &[(&str, &str)]) {
        let mut header = format!("<{}>; rel=\"{}\"", String::from_utf8_lossy(link), rel);
        for (key, value) in attributes {
            header.push_str(&format!("; {key}={value}"));
        }
        self.header("Link", header, false);
    }
}

/// A WP_Error converted by WP_REST_Server::error_to_response.
pub(crate) struct RestErrorResponse {
    pub code: &'static str,
    pub message: &'static str,
    pub status: u16,
}
impl RestErrorResponse {
    pub fn into_response(self) -> RestResponse {
        let mut response = RestResponse::new(assoc(vec![
            ("code", text(self.code.as_bytes())),
            ("message", text(self.message.as_bytes())),
            (
                "data",
                assoc(vec![("status", Value::Int(i64::from(self.status)))]),
            ),
        ]));
        response.status = self.status;
        response
    }
}
pub(crate) type Outcome = Result<Result<RestResponse, RestErrorResponse>, RestError>;

/// rest_authorization_required_code() for a logged-out request.
pub(crate) const UNAUTHORIZED: u16 = 401;
pub(crate) fn forbidden() -> RestErrorResponse {
    RestErrorResponse {
        code: "rest_forbidden",
        message: "Sorry, you are not allowed to do that.",
        status: UNAUTHORIZED,
    }
}

/// A matched route: the route-table index and its named URL parameters.
pub(crate) struct Matched {
    pub index: usize,
    pub params: Vec<(String, Vec<u8>)>,
}
impl Matched {
    pub fn param(&self, name: &str) -> Option<&[u8]> {
        self.params
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_slice())
    }
}

/// WP_REST_Server::match_request_to_handler: the first route whose pattern
/// matches and that has a handler for the method.
pub(crate) fn match_route(path: &[u8], method: &str) -> Result<Option<Matched>, RestError> {
    for (index, (pattern, methods)) in routes::ROUTES.iter().enumerate() {
        let regex = wprs_php::pcre::compile(format!("@^{pattern}$@i").as_bytes())?;
        let captures = regex
            .captures(path)
            .map_err(|e| RestError::Unsupported(e.to_string()))?;
        let Some(captures) = captures else { continue };
        if !methods.contains(&method) {
            continue;
        }
        let mut params = Vec::new();
        for (i, name) in regex.capture_names().iter().enumerate() {
            if let (Some(name), Some(m)) = (name, captures.get(i)) {
                params.push((name.clone(), m.as_bytes().to_vec()));
            }
        }
        return Ok(Some(Matched { index, params }));
    }
    Ok(None)
}

/// The permission_callback of each ported route handler, for an anonymous
/// request with only URL parameters (used by dispatch and rest_send_allow_header).
fn permission<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    method: &str,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let route = routes::ROUTES[matched.index].0;
    match (route, method) {
        (
            "/wp/v2/posts" | "/wp/v2/pages" | "/wp/v2/users" | "/wp/v2/categories" | "/wp/v2/tags"
            | "/wp/v2/comments",
            "GET",
        ) => Ok(Ok(())),
        (r"/wp/v2/comments/(?P<id>[\d]+)", "GET") => comments::get_item_permission(ctx, matched),
        (r"/wp/v2/categories/(?P<id>[\d]+)", "GET") => {
            terms::get_item_permission(ctx, &terms::CATEGORY, matched)
        }
        (r"/wp/v2/tags/(?P<id>[\d]+)", "GET") => {
            terms::get_item_permission(ctx, &terms::POST_TAG, matched)
        }
        (r"/wp/v2/posts/(?P<id>[\d]+)", "GET") => {
            posts::get_item_permission(ctx, &posts::POST, matched)
        }
        (r"/wp/v2/pages/(?P<id>[\d]+)", "GET") => {
            posts::get_item_permission(ctx, &posts::PAGE, matched)
        }
        (r"/wp/v2/users/(?P<id>[\d]+)", "GET") => users::get_item_permission(ctx, matched),
        // Every write permission check requires a capability (create_posts,
        // edit_post, delete_post, create_users, edit_user, delete_user and the
        // taxonomy edit/assign/delete term caps, edit_comment); a logged-out
        // user has none, so each returns a WP_Error. Anonymous comment creation
        // is refused unless rest_allow_anonymous_comments is filtered to true.
        (
            "/wp/v2/posts" | "/wp/v2/pages" | "/wp/v2/users" | "/wp/v2/categories" | "/wp/v2/tags"
            | "/wp/v2/comments",
            "POST",
        )
        | (
            r"/wp/v2/posts/(?P<id>[\d]+)"
            | r"/wp/v2/pages/(?P<id>[\d]+)"
            | r"/wp/v2/users/(?P<id>[\d]+)"
            | r"/wp/v2/categories/(?P<id>[\d]+)"
            | r"/wp/v2/tags/(?P<id>[\d]+)"
            | r"/wp/v2/comments/(?P<id>[\d]+)",
            "POST" | "PUT" | "PATCH" | "DELETE",
        ) => Ok(Err(forbidden())),
        _ => unsupported(format!("REST route {method} {route}")),
    }
}

/// rest_send_allow_header's method list for a matched route.
pub(crate) fn allowed_methods<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
) -> Result<Vec<&'static str>, RestError> {
    let mut allowed = Vec::new();
    for method in routes::ROUTES[matched.index].1 {
        if permission(ctx, matched, method)?.is_ok() {
            allowed.push(*method);
        }
    }
    Ok(allowed)
}

/// WP_REST_Server::get_target_hints_for_link for a self link built by core.
pub(crate) fn target_hints<C: RestContext>(
    ctx: &mut C,
    href: &[u8],
) -> Result<Option<Value>, RestError> {
    let query = href
        .iter()
        .position(|c| *c == b'?')
        .map_or(&[][..], |at| &href[at + 1..]);
    let parsed = wprs_php::functions::parse_str(query).unwrap_or_default();
    let route = match parsed.get(&Key::from_bytes(b"rest_route".to_vec())) {
        Some(Value::String(route)) if !route.is_empty() => route.clone(),
        _ => return Ok(None),
    };
    require_unhooked(ctx, "rest_request_from_url")?;
    let Some(matched) = match_route(&route, "GET")? else {
        return Ok(None);
    };
    let allowed = allowed_methods(ctx, &matched)?;
    if allowed.is_empty() {
        return Ok(None);
    }
    Ok(Some(assoc(vec![(
        "allow",
        list(allowed.into_iter().map(|m| text(m.as_bytes())).collect()),
    )])))
}

/// WP_REST_Server::get_compact_response_links with the default `wp` curie.
pub(crate) fn compact_links<C: RestContext>(
    ctx: &mut C,
    links: &Links,
) -> Result<Value, RestError> {
    require_unhooked(ctx, "rest_response_link_curies")?;
    let mut data: IndexMap<String, Value> = IndexMap::new();
    for (rel, items) in links {
        let mut out = Vec::new();
        for (href, attributes) in items {
            let mut item: Vec<(&str, Value)> = attributes
                .iter()
                .map(|(k, v)| (k.as_str(), v.clone()))
                .collect();
            item.retain(|(k, _)| *k != "href");
            item.push(("href", text(href)));
            if rel == "self"
                && !attributes.iter().any(|(k, _)| k == "targetHints")
                && let Some(hints) = target_hints(ctx, href)?
            {
                item.push(("targetHints", hints));
            }
            out.push(assoc(item));
        }
        data.insert(rel.clone(), list(out));
    }
    let prefix = "https://api.w.org/";
    let mut used = false;
    let rels: Vec<String> = data.keys().cloned().collect();
    for rel in rels {
        if let Some(name) = rel.strip_prefix(prefix)
            && !name.is_empty()
        {
            let items = data.shift_remove(&rel).expect("present");
            data.insert(format!("wp:{name}"), items);
            used = true;
        }
    }
    if used {
        data.insert(
            "curies".into(),
            list(vec![assoc(vec![
                ("name", text(b"wp")),
                ("href", text(b"https://api.w.org/{rel}")),
                ("templated", Value::Bool(true)),
            ])]),
        );
    }
    let mut array = PhpArray::new();
    for (k, v) in data {
        array.insert(Key::from_bytes(k.into_bytes()), v);
    }
    Ok(Value::Array(array))
}

/// WP_REST_Controller::prepare_response_for_collection.
pub(crate) fn for_collection<C: RestContext>(
    ctx: &mut C,
    response: RestResponse,
) -> Result<Value, RestError> {
    let mut data = match response.data {
        Value::Array(a) => a,
        _ => return unsupported("non-array collection item"),
    };
    if !response.links.is_empty() {
        let links = compact_links(ctx, &response.links)?;
        data.insert(Key::from_bytes(b"_links".to_vec()), links);
    }
    Ok(Value::Array(data))
}

/// The prev/next Link headers every core collection adds:
/// add_query_arg(urlencode_deep($request->get_query_params()), $collection_url).
pub(crate) fn pagination_links<C: RestContext>(
    ctx: &mut C,
    response: &mut RestResponse,
    q: &params::Query,
    route: &[u8],
    page: i64,
    max_pages: i64,
) -> Result<(), RestError> {
    if page <= 1 && max_pages <= page {
        return Ok(());
    }
    let collection = url::rest_url(ctx, route)?;
    let encoded: Vec<(Vec<u8>, Value)> = url::urlencode_flat(&q.raw)?
        .iter()
        .map(|(k, v)| {
            let key = match k {
                Key::Int(n) => n.to_string().into_bytes(),
                Key::String(s) => s.clone(),
            };
            (key, v.clone())
        })
        .collect();
    let base = url::add_query_arg(ctx, &encoded, &collection)?;
    if page > 1 {
        let prev = (page - 1).min(max_pages);
        let link = url::add_query_arg(ctx, &[(b"page".to_vec(), Value::Int(prev))], &base)?;
        response.link_header("prev", &link, &[]);
    }
    if max_pages > page {
        let link = url::add_query_arg(ctx, &[(b"page".to_vec(), Value::Int(page + 1))], &base)?;
        response.link_header("next", &link, &[]);
    }
    Ok(())
}

/// WP_REST_Server::dispatch and respond_to_request for ported handlers.
fn dispatch<C: RestContext + 'static>(
    ctx: &mut C,
    route: &[u8],
    method: &str,
    get: &PhpArray,
) -> Result<RestResponse, RestError> {
    for name in [
        "rest_pre_dispatch",
        "rest_request_before_callbacks",
        "rest_dispatch_request",
        "rest_request_after_callbacks",
    ] {
        require_unhooked(ctx, name)?;
    }
    let Some(matched) = match_route(route, method)? else {
        return Ok(RestErrorResponse {
            code: "rest_no_route",
            message: "No route was found matching the URL and request method.",
            status: 404,
        }
        .into_response());
    };
    // has_valid_params and sanitize_params run before the permission check.
    let query = match params::validate(routes::ROUTES[matched.index].0, get)? {
        Ok(query) => query,
        Err(mut response) => {
            response.matched_route = Some(matched.index);
            return Ok(response);
        }
    };
    let outcome: Outcome = match permission(ctx, &matched, method)? {
        Err(error) => Ok(Err(error)),
        Ok(()) => {
            let route = routes::ROUTES[matched.index].0;
            match route {
                "/wp/v2/posts" => posts::get_items(ctx, &posts::POST, &query),
                "/wp/v2/pages" => posts::get_items(ctx, &posts::PAGE, &query),
                r"/wp/v2/posts/(?P<id>[\d]+)" => posts::get_item(ctx, &posts::POST, &matched),
                r"/wp/v2/pages/(?P<id>[\d]+)" => posts::get_item(ctx, &posts::PAGE, &matched),
                "/wp/v2/users" => users::get_items(ctx, &query),
                "/wp/v2/comments" => comments::get_items(ctx, &query),
                r"/wp/v2/comments/(?P<id>[\d]+)" => comments::get_item(ctx, &matched),
                "/wp/v2/categories" => terms::get_items(ctx, &terms::CATEGORY, &query),
                "/wp/v2/tags" => terms::get_items(ctx, &terms::POST_TAG, &query),
                r"/wp/v2/categories/(?P<id>[\d]+)" => {
                    terms::get_item(ctx, &terms::CATEGORY, &matched)
                }
                r"/wp/v2/tags/(?P<id>[\d]+)" => terms::get_item(ctx, &terms::POST_TAG, &matched),
                r"/wp/v2/users/(?P<id>[\d]+)" => users::get_item(ctx, &matched),
                _ => unsupported(format!("REST handler {method} {route}")),
            }
        }
    };
    let mut response = match outcome? {
        Ok(response) => response,
        Err(error) => error.into_response(),
    };
    response.matched_route = Some(matched.index);
    Ok(response)
}

/// Server-level header() with PHP's default replace semantics.
fn send_header(headers: &mut Vec<(String, String)>, name: &str, value: String) {
    headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
    headers.push((name.to_string(), value));
}

/// The request's authenticated user and logged-in session token.
struct Auth {
    user_id: u64,
    token: Vec<u8>,
}

/// wp_get_current_user over the request cookies (front end, plain HTTP GET).
fn authenticate<C: RestContext>(ctx: &mut C) -> Result<Auth, RestError> {
    let siteurl = string_of(wprs_options::get(ctx, "siteurl", None)?, "siteurl")?;
    let names = wprs_auth::cookie::CookieNames::new(&siteurl);
    let auth_cookie = ctx.cookie(names.auth.as_bytes()).map(<[u8]>::to_vec);
    let logged_in = ctx.cookie(names.logged_in.as_bytes()).map(<[u8]>::to_vec);
    let user_id = wprs_auth::cookie::determine_current_user(
        ctx,
        auth_cookie.as_deref(),
        logged_in.as_deref(),
        false,
        false,
    )
    .map_err(|e| match e {
        wprs_auth::cookie::AuthError::Database => RestError::Database,
        other => RestError::Unsupported(other.to_string()),
    })?;
    Ok(Auth {
        user_id,
        token: wprs_auth::cookie::session_token(logged_in.as_deref()),
    })
}

/// rest_api_loaded + WP_REST_Server::serve_request.
pub fn serve<C: RestContext + 'static>(
    ctx: &mut C,
    rest_route: &Value,
    get: &PhpArray,
) -> Result<Response, RestError> {
    let Value::String(route) = rest_route else {
        return unsupported("non-string rest_route (wp_die)");
    };
    let mut route = route.clone();
    while matches!(route.last(), Some(b'/' | b'\\')) {
        route.pop();
    }
    if route.is_empty() || route == b"0" {
        route = b"/".to_vec();
    }
    if ctx.current_user_id() != 0 {
        return unsupported("authenticated REST requests");
    }
    // Post-password and commenter cookies change some responses; their
    // handling and application-password authentication are not ported.
    if ctx
        .cookie_names()
        .iter()
        .any(|name| name.starts_with(b"wp-postpass_") || name.starts_with(b"comment_author_"))
    {
        return unsupported("post-password and commenter cookies on REST requests");
    }
    if ctx.has_authorization() {
        return unsupported("Authorization headers on REST requests");
    }
    let jsonp_enabled = apply_filters(ctx, "rest_jsonp_enabled", Value::Bool(true), &[]).to_bool();
    let _ = jsonp_enabled;
    if get.get(&Key::from_bytes(b"_jsonp".to_vec())).is_some() {
        return unsupported("REST query parameter _jsonp");
    }
    if ctx.method_override() {
        return unsupported("X-HTTP-Method-Override");
    }
    let method = ctx.request_method().to_string();
    if method != "GET" {
        return unsupported(format!("REST {method} requests"));
    }
    let mut headers: Vec<(String, String)> = Vec::new();
    let charset = string_of(
        wprs_options::get(ctx, "blog_charset", None)?,
        "blog_charset",
    )?;
    send_header(
        &mut headers,
        "Content-Type",
        format!(
            "application/json; charset={}",
            String::from_utf8_lossy(&charset)
        ),
    );
    send_header(&mut headers, "X-Robots-Tag", "noindex".into());
    if let Some((name, value)) = wprs_feeds::links::rest_link_header(ctx)? {
        send_header(&mut headers, &name, value);
    }
    send_header(&mut headers, "X-Content-Type-Options", "nosniff".into());
    require_unhooked(ctx, "rest_enabled")?;
    let request = Value::Object {
        class: "WP_REST_Request".into(),
        properties: PhpArray::new(),
    };
    for (filter, header, defaults) in [
        (
            "rest_exposed_cors_headers",
            "Access-Control-Expose-Headers",
            &["X-WP-Total", "X-WP-TotalPages", "Link"][..],
        ),
        (
            "rest_allowed_cors_headers",
            "Access-Control-Allow-Headers",
            &[
                "Authorization",
                "X-WP-Nonce",
                "Content-Disposition",
                "Content-MD5",
                "Content-Type",
            ][..],
        ),
    ] {
        require_unhooked(ctx, filter)?;
        let _ = &request;
        send_header(&mut headers, header, defaults.join(", "));
    }
    // check_authentication: the rest_authentication_errors defaults
    // (application passwords at 90, rest_cookie_check_errors at 100).
    require_unhooked(ctx, "rest_authentication_errors")?;
    let auth = authenticate(ctx)?;
    let mut logged_in = auth.user_id != 0;
    let mut force_nocache = false;
    let mut auth_error = None;
    match ctx.wp_nonce_header().map(<[u8]>::to_vec) {
        None => logged_in = false,
        Some(nonce) => {
            let action = text(b"wp_rest");
            match wprs_auth::cookie::wp_verify_nonce(
                ctx,
                &nonce,
                &action,
                auth.user_id,
                &auth.token,
            )
            .map_err(|e| RestError::Unsupported(e.to_string()))?
            {
                None => {
                    force_nocache = true;
                    auth_error = Some(RestErrorResponse {
                        code: "rest_cookie_invalid_nonce",
                        message: "Cookie check failed",
                        status: 403,
                    });
                }
                Some(_) if auth.user_id != 0 => {
                    return unsupported("authenticated REST requests");
                }
                Some(_) => {
                    let fresh = wprs_auth::cookie::wp_create_nonce(ctx, &action, 0, &auth.token)
                        .map_err(|e| RestError::Unsupported(e.to_string()))?;
                    send_header(
                        &mut headers,
                        "X-WP-Nonce",
                        String::from_utf8_lossy(&fresh).into_owned(),
                    );
                }
            }
        }
    }
    let mut result = match auth_error {
        Some(error) => error.into_response(),
        None => dispatch(ctx, &route, &method, get)?,
    };
    // rest_post_dispatch: rest_send_allow_header, then rest_filter_response_fields
    // (a no-op without `_fields`).
    require_unhooked(ctx, "rest_post_dispatch")?;
    if let Some(index) = result.matched_route {
        let matched = match_route(&route, &method)?
            .filter(|m| m.index == index)
            .ok_or_else(|| RestError::Unsupported("rematching REST route".into()))?;
        let allowed = allowed_methods(ctx, &matched)?;
        if !allowed.is_empty() {
            result.header("Allow", allowed.join(", "), true);
        }
    }
    for (name, value) in &result.headers {
        send_header(&mut headers, name, value.clone());
    }
    let nocache = apply_filters(
        ctx,
        "rest_send_nocache_headers",
        Value::Bool(logged_in),
        &[],
    )
    .to_bool();
    if nocache || force_nocache {
        // wp_get_nocache_headers(); Last-Modified => false removes the header.
        require_unhooked(ctx, "nocache_headers")?;
        send_header(
            &mut headers,
            "Expires",
            "Wed, 11 Jan 1984 05:00:00 GMT".into(),
        );
        send_header(
            &mut headers,
            "Cache-Control",
            "no-cache, must-revalidate, max-age=0, no-store, private".into(),
        );
        headers.retain(|(name, _)| !name.eq_ignore_ascii_case("Last-Modified"));
    }
    // rest_pre_serve_request: rest_send_cors_headers, _oembed_rest_pre_serve_request.
    require_unhooked(ctx, "rest_pre_serve_request")?;
    if ctx.http_origin().is_some() {
        return unsupported("REST CORS origins");
    }
    if !logged_in {
        headers.push(("Vary".into(), "Origin".into()));
    }
    let is_error = result.status >= 400;
    let mut data = if is_error {
        result.data
    } else {
        params::filter_fields(get, result.data)?
    };
    if !result.links.is_empty() && (is_error || params::includes_links(get)?) {
        let links = compact_links(ctx, &result.links)?;
        match &mut data {
            Value::Array(a) => a.insert(Key::from_bytes(b"_links".to_vec()), links),
            _ => return unsupported("links on a non-array response"),
        }
    }
    require_unhooked(ctx, "rest_pre_echo_response")?;
    let body = json::encode(&data)?;
    Ok(Response {
        status: result.status,
        headers,
        body,
    })
}
