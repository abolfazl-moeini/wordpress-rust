//! Development replay for the context-free functions.php helpers in
//! `wprs_php::functions_php`.
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use wprs_php::Value;
use wprs_php::functions_php as f;

fn hex(value: &Json) -> Result<Vec<u8>, String> {
    let input = value.as_str().ok_or("Missing hex input")?;
    if !input.is_ascii() || input.len() % 2 != 0 {
        return Err("Invalid hex input".into());
    }
    (0..input.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&input[i..i + 2], 16).map_err(|_| "Invalid hex input".into()))
        .collect()
}

fn bytes(value: Vec<u8>) -> Json {
    transport(&Value::String(value))
}

/// A JSON scalar input: an integer, null, or `{"hex": ...}` for a string.
fn scalar(value: &Json) -> Result<Value, String> {
    Ok(match value {
        Json::Null => Value::Null,
        Json::Number(n) => Value::Int(n.as_i64().ok_or("Expected an integer")?),
        other => Value::String(hex(&other["hex"])?),
    })
}

/// PHP 8 is_numeric() on a string: optional leading and trailing
/// whitespace around a decimal integer or float.
fn is_numeric(text: &[u8]) -> bool {
    let ws = |b: &u8| matches!(*b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c);
    let start = text.iter().position(|b| !ws(b)).unwrap_or(text.len());
    let end = text.iter().rposition(|b| !ws(b)).map_or(start, |i| i + 1);
    let s = std::str::from_utf8(&text[start..end]).unwrap_or("");
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = digits(int) && digits(frac) && !(int.is_empty() && frac.is_empty());
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && digits(e)
    });
    mantissa_ok && exponent_ok
}

pub fn replay(function: &str, program: Json) -> Result<Json, String> {
    let text = || hex(&program["hex"]);
    Ok(match function {
        "is_serialized" => {
            let strict = program["strict"].as_bool().ok_or("Missing strict")?;
            json!(wprs_php::is_serialized(&text()?, strict))
        }
        "is_serialized_string" => json!(f::is_serialized_string(&text()?)),
        "bool_from_yn" => json!(f::bool_from_yn(&text()?)),
        "wp_is_stream" => json!(f::wp_is_stream(&text()?)),
        "path_is_absolute" => json!(f::path_is_absolute(&text()?)),
        "wp_normalize_path" => bytes(f::wp_normalize_path(&text()?)),
        "path_join" => bytes(f::path_join(&hex(&program["base"])?, &text()?)),
        "validate_file" => {
            let allowed = program["allowed"]
                .as_array()
                .ok_or("Missing allowed")?
                .iter()
                .map(hex)
                .collect::<Result<Vec<_>, _>>()?;
            json!(f::validate_file(&text()?, &allowed))
        }
        "wp_is_uuid" => {
            let version = match scalar(&program["version"])? {
                Value::Int(v) => Some(v),
                Value::String(s) if is_numeric(&s) => Some(Value::String(s).to_int()),
                _ => None,
            };
            json!(f::wp_is_uuid(&text()?, version))
        }
        "get_status_header_desc" => json!(f::get_status_header_desc(&scalar(&program["code"])?)),
        _ => return Err(format!("Unknown functions.php function {function}")),
    })
}
