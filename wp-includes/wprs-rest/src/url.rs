//! URL builders used by REST responses: functions.php::add_query_arg,
//! build_query/_http_build_query, urlencode_deep and rest-api.php::get_rest_url.
use crate::{RestContext, RestError, text, unsupported};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};

/// PHP urlencode.
pub fn urlencode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &c in bytes {
        if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.') {
            out.push(c);
        } else if c == b' ' {
            out.push(b'+');
        } else {
            out.extend_from_slice(format!("%{c:02X}").as_bytes());
        }
    }
    out
}

/// PHP rawurlencode.
pub fn rawurlencode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &c in bytes {
        if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'~') {
            out.push(c);
        } else {
            out.extend_from_slice(format!("%{c:02X}").as_bytes());
        }
    }
    out
}

fn scalar_text(value: &Value) -> Result<Option<Vec<u8>>, RestError> {
    Ok(match value {
        Value::Null => None,
        Value::Bool(false) => Some(b"0".to_vec()),
        Value::Bool(true) => Some(b"1".to_vec()),
        Value::Int(n) => Some(n.to_string().into_bytes()),
        Value::String(s) => Some(s.clone()),
        _ => return unsupported("nested query arguments in URL builders"),
    })
}

/// formatting.php::urlencode_deep for a flat array of scalars.
pub fn urlencode_flat(array: &PhpArray) -> Result<PhpArray, RestError> {
    let mut out = PhpArray::new();
    for (key, value) in array.iter() {
        let encoded = match value {
            Value::String(s) => Value::String(urlencode(s)),
            Value::Int(n) => Value::String(n.to_string().into_bytes()),
            Value::Array(_) | Value::Object { .. } => {
                return unsupported("nested query arguments in urlencode_deep");
            }
            // urlencode() of a non-string coerces to string.
            other => Value::String(urlencode(&scalar_text(other)?.unwrap_or_default())),
        };
        out.insert(key.clone(), encoded);
    }
    Ok(out)
}

/// functions.php::build_query (unencoded _http_build_query) for flat arrays.
fn build_query(qs: &PhpArray) -> Result<Vec<u8>, RestError> {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for (key, value) in qs.iter() {
        let Some(value) = scalar_text(value)? else {
            continue;
        };
        let key = match key {
            Key::Int(n) => n.to_string().into_bytes(),
            Key::String(s) => s.clone(),
        };
        parts.push([key.as_slice(), b"=", &value].concat());
    }
    Ok(parts.join(&b'&'))
}

/// functions.php::add_query_arg with an explicit URL.
pub fn add_query_arg<C: RestContext>(
    ctx: &mut C,
    args: &[(Vec<u8>, Value)],
    uri: &[u8],
) -> Result<Vec<u8>, RestError> {
    let (mut uri, frag) = match uri.iter().position(|c| *c == b'#') {
        Some(at) => (uri[..at].to_vec(), uri[at..].to_vec()),
        None => (uri.to_vec(), Vec::new()),
    };
    let mut protocol: &[u8] = b"";
    for candidate in [b"http://".as_slice(), b"https://".as_slice()] {
        if uri.len() >= candidate.len() && uri[..candidate.len()].eq_ignore_ascii_case(candidate) {
            protocol = candidate;
            uri = uri[candidate.len()..].to_vec();
            break;
        }
    }
    let protocol = if protocol.is_empty() {
        Vec::new()
    } else {
        // stripos matched case-insensitively; PHP keeps the literal prefix.
        protocol.to_vec()
    };
    let (base, query) = if let Some(at) = uri.iter().position(|c| *c == b'?') {
        (uri[..=at].to_vec(), uri[at + 1..].to_vec())
    } else if !protocol.is_empty() || !uri.contains(&b'=') {
        ([uri.as_slice(), b"?"].concat(), Vec::new())
    } else {
        (Vec::new(), uri.clone())
    };
    let parsed = wprs_php::functions::parse_str(&query)
        .ok_or_else(|| RestError::Unsupported("unparseable query string".into()))?;
    if ctx.hooks().has("wp_parse_str", None, None).to_bool() {
        return unsupported("wp_parse_str filter callbacks");
    }
    let mut qs = urlencode_flat(&parsed)?;
    for (key, value) in args {
        qs.insert(Key::from_bytes(key.clone()), value.clone());
    }
    let keys: Vec<Key> = qs
        .iter()
        .filter(|(_, v)| matches!(v, Value::Bool(false)))
        .map(|(k, _)| k.clone())
        .collect();
    for key in keys {
        qs.remove(&key);
    }
    let ret = build_query(&qs)?;
    let ret = trim_byte(&ret, b'?');
    let ret = wprs_php::pcre::preg_replace(b"#=(&|$)#", b"$1", ret, None)?.0;
    let mut ret = [protocol.as_slice(), &base, &ret, &frag].concat();
    while ret.last() == Some(&b'?') {
        ret.pop();
    }
    Ok(replace_all(&ret, b"?#", b"#"))
}

fn trim_byte(bytes: &[u8], byte: u8) -> &[u8] {
    let start = bytes.iter().position(|c| *c != byte).unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|c| *c != byte)
        .map_or(start, |e| e + 1);
    &bytes[start..end]
}

pub fn replace_all(text: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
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
        return unsupported("REST URLs on pretty permalinks");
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
