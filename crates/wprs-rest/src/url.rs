//! URL builders used by REST responses: functions.php::add_query_arg,
//! build_query/_http_build_query, urlencode_deep and rest-api.php::get_rest_url.
use crate::{RestContext, RestError, text, unsupported};
use wprs_hooks::apply_filters;
use wprs_php::{PhpArray, Value};

pub use wprs_formatting::query_arg::{rawurlencode, replace_all, urlencode};

/// formatting.php::urlencode_deep for a flat array of scalars.
pub fn urlencode_flat(array: &PhpArray) -> Result<PhpArray, RestError> {
    wprs_formatting::query_arg::urlencode_flat(array)
        .map_err(|e| RestError::Unsupported(e.0.into()))
}

/// functions.php::add_query_arg with an explicit URL.
pub fn add_query_arg<C: RestContext>(
    ctx: &mut C,
    args: &[(Vec<u8>, Value)],
    uri: &[u8],
) -> Result<Vec<u8>, RestError> {
    wprs_formatting::query_arg::add_query_arg(ctx, args, uri)
        .map_err(|e| RestError::Unsupported(e.0.into()))
}

/// rest-api.php::get_rest_url(null, $path, 'rest') on plain permalinks over HTTP.
pub fn rest_url<C: RestContext>(ctx: &mut C, path: &[u8]) -> Result<Vec<u8>, RestError> {
    let path = if path.is_empty() {
        b"/".as_slice()
    } else {
        path
    };
    let start = path.iter().position(|c| *c != b'/').unwrap_or(path.len());
    let path = [b"/".as_slice(), &path[start..]].concat();
    if wprs_options::get(ctx, "permalink_structure", None)?.to_bool() {
        return Ok(wprs_feeds::permalinks::rest_url(
            ctx,
            &String::from_utf8_lossy(&path),
        )?);
    }
    let mut url = wprs_feeds::links::home_url(ctx, b"", text(b"rest"))?;
    while matches!(url.last(), Some(b'/' | b'\\')) {
        url.pop();
    }
    url.push(b'/');
    if !url.ends_with(b"index.php") {
        url.extend_from_slice(b"index.php");
    }
    let url = add_query_arg(ctx, &[(b"rest_route".to_vec(), text(&path))], &url)?;
    match apply_filters(
        ctx,
        "rest_url",
        text(&url),
        &[text(&path), Value::Null, text(b"rest")],
    ) {
        Value::String(s) => Ok(s),
        _ => unsupported("non-string rest_url filter result"),
    }
}
