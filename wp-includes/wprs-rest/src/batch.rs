//! WP_REST_Server::serve_batch_request_v1 (POST /batch/v1).

use crate::{
    Outcome, RestContext, RestError, RestErrorResponse, RestResponse, assoc, dispatch_request,
    list, match_route, require_unhooked, response_to_data, routes, send_allow_header, unsupported,
};
use wprs_php::{Key, PhpArray, Value};

/// WP_REST_Server::get_max_batch_size without a rest_get_max_batch_size filter.
pub(crate) const MAX_BATCH_SIZE: usize = 25;

/// The routes registered with `allow_batch => array( 'v1' => true )`:
/// WP_REST_Posts_Controller (and the blocks, navigation and menu-items
/// subclasses; attachments, templates, global styles and fonts opt out),
/// WP_REST_Terms_Controller (menus included), WP_REST_Users_Controller's
/// collection and item, and WP_REST_Widgets_Controller.
fn allows_batch(route: &str) -> bool {
    matches!(
        route,
        "/wp/v2/posts"
            | r"/wp/v2/posts/(?P<id>[\d]+)"
            | "/wp/v2/pages"
            | r"/wp/v2/pages/(?P<id>[\d]+)"
            | "/wp/v2/menu-items"
            | r"/wp/v2/menu-items/(?P<id>[\d]+)"
            | "/wp/v2/blocks"
            | r"/wp/v2/blocks/(?P<id>[\d]+)"
            | "/wp/v2/navigation"
            | r"/wp/v2/navigation/(?P<id>[\d]+)"
            | "/wp/v2/categories"
            | r"/wp/v2/categories/(?P<id>[\d]+)"
            | "/wp/v2/tags"
            | r"/wp/v2/tags/(?P<id>[\d]+)"
            | "/wp/v2/menus"
            | r"/wp/v2/menus/(?P<id>[\d]+)"
            | "/wp/v2/wp_pattern_category"
            | r"/wp/v2/wp_pattern_category/(?P<id>[\d]+)"
            | "/wp/v2/users"
            | r"/wp/v2/users/(?P<id>[\d]+)"
            | "/wp/v2/widgets"
            | r"/wp/v2/widgets/(?P<id>[\w\-]+)"
    )
}

/// One WP_REST_Request built from a batch item.
struct Single {
    route: Vec<u8>,
    method: String,
    /// The query parameters (from the path).
    query: PhpArray,
    /// get_params(): the query overridden by the body parameters.
    arguments: PhpArray,
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

/// The batch item as WP_REST_Request, after the route's own argument
/// validation of `requests` (has_valid_params on the batch request).
fn parse_item<C: RestContext>(ctx: &mut C, item: &Value) -> Result<Single, RestError> {
    let Value::Array(item) = item else {
        return unsupported("batch request items outside objects");
    };
    let path = match item.get(&key("path")) {
        Some(Value::String(path)) => path.clone(),
        _ => return unsupported("batch request items without a string path"),
    };
    let method = match item.get(&key("method")) {
        None => "POST".to_string(),
        Some(Value::String(m))
            if matches!(m.as_slice(), b"POST" | b"PUT" | b"PATCH" | b"DELETE") =>
        {
            String::from_utf8_lossy(m).into_owned()
        }
        Some(_) => return unsupported("batch request methods outside the schema enum"),
    };
    if item
        .get(&key("headers"))
        .is_some_and(|headers| !matches!(headers, Value::Array(h) if h.is_empty()))
    {
        return unsupported("batch request headers");
    }
    let body = match item.get(&key("body")) {
        None => PhpArray::new(),
        Some(Value::Array(body)) => body.clone(),
        Some(_) => return unsupported("batch request bodies outside objects"),
    };
    let parts = match wprs_formatting::url_parse::wp_parse_url(&path, -1) {
        Value::Array(parts) => parts,
        _ => return unsupported("batch paths wp_parse_url cannot parse"),
    };
    let route = match parts.get(&key("path")) {
        Some(Value::String(route)) => route.clone(),
        _ => return unsupported("batch paths without a path component"),
    };
    let mut query = PhpArray::new();
    if let Some(Value::String(q)) = parts.get(&key("query"))
        && !q.is_empty()
        && q != b"0"
    {
        require_unhooked(ctx, "wp_parse_str")?;
        query = wprs_php::functions::parse_str_arrays(q);
    }
    let mut arguments = query.clone();
    for (name, value) in body.iter() {
        if matches!(name, Key::String(n) if n.starts_with(b"_")) {
            return unsupported("REST server-control arguments in batch bodies");
        }
        arguments.insert(name.clone(), value.clone());
    }
    Ok(Single {
        route,
        method,
        query,
        arguments,
    })
}

/// The first pass: match_request_to_handler, the allow_batch check,
/// has_valid_params and sanitize_params. Returns the error response, with
/// the matched route when the request reached one.
fn validate<C: RestContext + 'static>(
    ctx: &mut C,
    single: &Single,
) -> Result<Option<RestResponse>, RestError> {
    let Some(matched) = match_route(ctx, &single.route, &single.method)? else {
        return Ok(Some(
            RestErrorResponse {
                code: "rest_no_route",
                message: "No route was found matching the URL and request method.",
                status: 404,
            }
            .into_response(),
        ));
    };
    if !allows_batch(routes::ROUTES[matched.index].0) {
        let mut response = RestErrorResponse {
            code: "rest_batch_not_allowed",
            message: "The requested route does not support batch requests.",
            status: 400,
        }
        .into_response();
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    dispatch_request(
        ctx,
        &single.route,
        &single.method,
        &single.arguments,
        None,
        true,
    )
}

fn is_code(response: &RestResponse, code: &[u8]) -> bool {
    matches!(&response.data, Value::Array(data)
        if matches!(data.get(&key("code")), Some(Value::String(c)) if c == code))
}

/// envelope_response( $response, false )->get_data().
fn envelope<C: RestContext + 'static>(
    ctx: &mut C,
    arguments: &PhpArray,
    response: RestResponse,
) -> Result<Value, RestError> {
    require_unhooked(ctx, "rest_envelope_response")?;
    let status = response.status;
    let mut headers = PhpArray::new();
    for (name, value) in &response.headers {
        headers.insert(key(name), Value::String(value.as_bytes().to_vec()));
    }
    // No `_embed`: the envelope is built with $embed false.
    let mut arguments = arguments.clone();
    arguments.remove(&key("_embed"));
    let body = response_to_data(ctx, &arguments, response)?;
    Ok(assoc(vec![
        ("body", body),
        ("status", Value::Int(i64::from(status))),
        ("headers", Value::Array(headers)),
    ]))
}

pub(crate) fn serve_batch_request_v1<C: RestContext + 'static>(
    ctx: &mut C,
    args: &PhpArray,
) -> Outcome {
    let requires_all = match args.get(&key("validation")) {
        None => false,
        Some(Value::String(v)) if v == b"normal" => false,
        Some(Value::String(v)) if v == b"require-all-validate" => true,
        Some(_) => return unsupported("batch validation outside the schema enum"),
    };
    require_unhooked(ctx, "rest_get_max_batch_size")?;
    let items = match args.get(&key("requests")) {
        Some(Value::Array(items)) if items.iter().count() <= MAX_BATCH_SIZE => items.clone(),
        _ => return unsupported("batch requests missing or over the size limit"),
    };
    let mut requests = Vec::new();
    for (_, item) in items.iter() {
        requests.push(parse_item(ctx, item)?);
    }
    let mut validation = Vec::new();
    for single in &requests {
        validation.push(validate(ctx, single)?);
    }
    let mut responses = Vec::new();
    if requires_all && validation.iter().any(Option::is_some) {
        for error in validation {
            responses.push(match error {
                Some(mut error) => {
                    error.matched_route = None;
                    envelope(ctx, &PhpArray::new(), error)?
                }
                None => Value::Null,
            });
        }
        let mut response = RestResponse::new(assoc(vec![
            ("failed", Value::String(b"validation".to_vec())),
            ("responses", list(responses)),
        ]));
        response.status = 207;
        return Ok(Ok(response));
    }
    for (single, error) in requests.iter().zip(validation) {
        require_unhooked(ctx, "rest_pre_dispatch")?;
        let mut result = match error {
            // The request that matched no route, or a route without batch
            // support: respond_to_request with the error.
            Some(error) if error.matched_route.is_none() => error,
            Some(error) if is_code(&error, b"rest_batch_not_allowed") => {
                for name in [
                    "rest_request_before_callbacks",
                    "rest_request_after_callbacks",
                ] {
                    require_unhooked(ctx, name)?;
                }
                error
            }
            // A validation error: dispatching again returns it.
            _ => dispatch_request(
                ctx,
                &single.route,
                &single.method,
                &single.arguments,
                None,
                false,
            )?
            .ok_or_else(|| RestError::Unsupported("batch dispatch without a response".into()))?,
        };
        // rest_post_dispatch: rest_send_allow_header, rest_filter_response_fields.
        require_unhooked(ctx, "rest_post_dispatch")?;
        send_allow_header(
            ctx,
            &single.route,
            &single.method,
            &single.query,
            Some(&single.arguments),
            &mut result,
        )?;
        responses.push(envelope(ctx, &single.arguments, result)?);
    }
    let mut response = RestResponse::new(assoc(vec![("responses", list(responses))]));
    response.status = 207;
    Ok(Ok(response))
}

/// WP_REST_Server's batch route (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<crate::handlers::Handler<C>> {
    use crate::handlers::{CREATABLE, Handler};
    vec![Handler::new("/batch/v1", CREATABLE, |ctx, c| {
        serve_batch_request_v1(ctx, c.args)
    })]
}

/// The batch route registers no permission_callback.
pub(crate) fn permissions<C: RestContext>() -> Vec<crate::handlers::Permission<C>> {
    use crate::handlers::{CREATABLE, Permission};
    vec![Permission::new("/batch/v1", CREATABLE, |_, _| Ok(Ok(())))]
}
