//! WP_REST_Pattern_Directory_Controller (`/wp/v2/pattern-directory/patterns`).
//!
//! Proxies `https://api.wordpress.org/patterns/1.0/`. wprs has no outbound HTTP
//! client and never contacts wordpress.org: with `WP_HTTP_BLOCK_EXTERNAL` (as the
//! harness configures both sides), `WP_Http::block_request()` refuses
//! `api.wordpress.org`, returning `http_request_not_executed` with status 500.
//! Without the block the request is refused as not implemented.
use crate::{
    Outcome, RestContext, RestError, RestResponse, assoc, require_unhooked, text, unsupported,
};
use wprs_php::{Key, PhpArray, Value};

pub(crate) const ROUTE: &str = "/wp/v2/pattern-directory/patterns";

const API_URL: &[u8] = b"https://api.wordpress.org/patterns/1.0/";

fn truthy(val: &Value) -> bool {
    match val {
        Value::Null | Value::Bool(false) => false,
        Value::Int(0) => false,
        Value::Float(f) if *f == 0.0 => false,
        Value::String(s) if s.is_empty() || s == b"0" => false,
        Value::Array(a) if a.is_empty() => false,
        _ => true,
    }
}

/// get_items.
fn get_items<C: RestContext>(ctx: &mut C, get: &PhpArray) -> Outcome {
    for hook in [
        "pre_http_request",
        "http_request_args",
        "rest_pattern_directory_collection_params",
        "http_api_debug",
    ] {
        require_unhooked(ctx, hook)?;
    }
    if !(ctx.block_external_http() && crate::url_details::block_request(ctx, API_URL)?) {
        return unsupported("outbound HTTP requests (the pattern directory)");
    }

    // WP_REST_Request::get_params() merges defaults first, then overrides/appends
    // query params in request order.
    let valid_keys: &[&[u8]] = &[
        b"offset",
        b"order",
        b"orderby",
        b"page",
        b"per_page",
        b"search",
        b"slug",
    ];
    let mut merged = PhpArray::new();
    for (name, default_val) in [
        (b"page".as_slice(), Value::Int(1)),
        (b"per_page".as_slice(), Value::Int(100)),
        (b"order".as_slice(), text(b"desc")),
        (b"orderby".as_slice(), text(b"date")),
    ] {
        merged.insert(Key::String(name.to_vec()), default_val);
    }
    for (k, v) in get.iter() {
        if let Key::String(ks) = k
            && valid_keys.contains(&ks.as_slice())
        {
            merged.insert(k.clone(), v.clone());
        }
    }
    let mut query_args = PhpArray::new();
    for (k, v) in merged.iter() {
        if truthy(v) {
            query_args.insert(k.clone(), v.clone());
        }
    }

    let user = wprs_auth::capabilities::CapabilityContext::current_user_id(ctx);
    let user = i64::try_from(user).map_err(|error| RestError::Unsupported(error.to_string()))?;
    let locale = crate::users::user_locale(ctx, user)?;
    if !locale.is_empty() {
        query_args.insert(Key::String(b"locale".to_vec()), Value::String(locale));
    }
    query_args.insert(Key::String(b"wp-version".to_vec()), text(b"7.1.4"));
    if let Some(cat) = get.get(&Key::String(b"category".to_vec()))
        && truthy(cat)
    {
        query_args.insert(Key::String(b"pattern-categories".to_vec()), cat.clone());
    }
    if let Some(kw) = get.get(&Key::String(b"keyword".to_vec()))
        && truthy(kw)
    {
        query_args.insert(Key::String(b"pattern-keywords".to_vec()), kw.clone());
    }

    let query = wprs_formatting::query_arg::build_query(&query_args)
        .map_err(|error| RestError::Unsupported(error.to_string()))?;
    let message = [
        b"User has blocked requests through HTTP to the URL: https://api.wordpress.org/patterns/1.0/?".as_slice(),
        &query,
        b".",
    ]
    .concat();
    let mut response = RestResponse::new(assoc(vec![
        ("code", text(b"http_request_not_executed")),
        ("message", Value::String(message)),
        ("data", assoc(vec![("status", Value::Int(500))])),
    ]));
    response.status = 500;
    Ok(Ok(response))
}

/// This module's REST handlers (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<crate::handlers::Handler<C>> {
    use crate::handlers::{Handler, READABLE};
    vec![Handler::new(ROUTE, READABLE, |ctx, c| {
        get_items(ctx, c.args)
    })]
}
