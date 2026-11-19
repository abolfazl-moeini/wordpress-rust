//! SPEC §5.3 replacement for wp-includes/functions.php::maybe_serialize and
//! maybe_unserialize. Structured data uses JSON; PHP serialization is not read.

use crate::{Key, Value};
use serde_json::{Map, Number, Value as Json};
use std::{error::Error, fmt};

#[derive(Debug)]
pub enum StorageError {
    InvalidUtf8(std::str::Utf8Error),
    NonFiniteFloat,
    TooDeep,
    Json(serde_json::Error),
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8(error) => {
                write!(formatter, "Invalid UTF-8 in structured value: {error}")
            }
            Self::NonFiniteFloat => formatter.write_str("Nonfinite float in structured value"),
            Self::TooDeep => {
                formatter.write_str("Stored JSON exceeds the 511-container read limit")
            }
            Self::Json(error) => write!(formatter, "Stored JSON encoding failed: {error}"),
        }
    }
}

impl Error for StorageError {}

/// Adaptation of wp-includes/functions.php::maybe_unserialize per SPEC §5.3.
/// Decode exactly one JSON document only when its first byte is `{`, `[` or `"`.
/// Numeric text, leading whitespace, malformed JSON and PHP serialization remain
/// byte strings. Object keys use PHP integer-key coercion and insertion order.
pub fn decode_stored(bytes: &[u8]) -> Value {
    match guarded_json(bytes) {
        Some(json) => Value::from_json(json),
        None => Value::String(bytes.to_vec()),
    }
}

/// Adaptation of wp-includes/functions.php::maybe_serialize per SPEC §5.3.
/// Scalars retain PHP database text. Strings that would decode are JSON-quoted
/// once, so the reader restores their original bytes. Objects become data maps
/// with a recorded class name, matching the harness/import representation.
pub fn encode_stored(value: &Value) -> Result<Vec<u8>, StorageError> {
    match value {
        Value::Null | Value::Bool(false) => Ok(Vec::new()),
        Value::Bool(true) => Ok(b"1".to_vec()),
        Value::Int(value) => Ok(value.to_string().into_bytes()),
        Value::Float(value) => Ok(php_float_text(*value).into_bytes()),
        Value::String(bytes) if guarded_json(bytes).is_none() => Ok(bytes.clone()),
        Value::String(_) | Value::Array(_) | Value::Object { .. } => {
            let json = as_json(value, 0)?;
            let mut bytes = Vec::new();
            let mut encoder = serde_json::Serializer::new(&mut bytes);
            serde::Serialize::serialize(&json, serde_stacker::Serializer::new(&mut encoder))
                .map_err(StorageError::Json)?;
            Ok(bytes)
        }
    }
}

fn guarded_json(bytes: &[u8]) -> Option<Json> {
    if !matches!(bytes.first(), Some(b'{' | b'[' | b'"')) {
        return None;
    }
    // PHP json_decode's default depth is 512: at most 511 nested containers.
    // Bound depth before removing serde's lower default recursion limit.
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for byte in bytes {
        if quoted {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                quoted = false;
            }
        } else {
            match byte {
                b'"' => quoted = true,
                b'[' | b'{' => {
                    depth += 1;
                    if depth >= 512 {
                        return None;
                    }
                }
                b']' | b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    decoder.disable_recursion_limit();
    let value =
        serde::Deserialize::deserialize(serde_stacker::Deserializer::new(&mut decoder)).ok()?;
    decoder.end().ok()?;
    Some(value)
}

fn as_json(value: &Value, depth: usize) -> Result<Json, StorageError> {
    stacker::maybe_grow(64 * 1024, 2 * 1024 * 1024, || as_json_inner(value, depth))
}

fn as_json_inner(value: &Value, depth: usize) -> Result<Json, StorageError> {
    let text = |bytes: &[u8]| {
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(StorageError::InvalidUtf8)
    };
    match value {
        Value::Null => Ok(Json::Null),
        Value::Bool(value) => Ok(Json::Bool(*value)),
        Value::Int(value) => Ok(Json::Number((*value).into())),
        Value::Float(value) => Number::from_f64(*value)
            .map(Json::Number)
            .ok_or(StorageError::NonFiniteFloat),
        Value::String(bytes) => Ok(Json::String(text(bytes)?)),
        Value::Array(array) => {
            if depth >= 511 {
                return Err(StorageError::TooDeep);
            }
            let list = array
                .iter()
                .enumerate()
                .all(|(i, (key, _))| matches!(key, Key::Int(index) if *index == i as i64));
            if list {
                array
                    .iter()
                    .map(|(_, value)| as_json(value, depth + 1))
                    .collect::<Result<Vec<_>, _>>()
                    .map(Json::Array)
            } else {
                let mut map = Map::new();
                for (key, value) in array.iter() {
                    let key = match key {
                        Key::Int(key) => key.to_string(),
                        Key::String(bytes) => text(bytes)?,
                    };
                    map.insert(key, as_json(value, depth + 1)?);
                }
                Ok(Json::Object(map))
            }
        }
        Value::Object { class, properties } => {
            if depth >= 511 {
                return Err(StorageError::TooDeep);
            }
            let mut map = Map::new();
            map.insert("__php_class".into(), Json::String(class.clone()));
            map.insert(
                "__php_properties".into(),
                as_json(&Value::Array(properties.clone()), depth + 1)?,
            );
            Ok(Json::Object(map))
        }
    }
}

/// (string) $float with PHP 8.3's default precision=14.
pub fn php_float_string(value: f64) -> String {
    php_float_text(value)
}

// PHP 8.3's default precision=14 scalar cast, also used by database string binds.
// JSON encoding retains full precision independently of this scalar format.
fn php_float_text(value: f64) -> String {
    if value.is_nan() {
        return "NAN".into();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-INF"
        } else {
            "INF"
        }
        .into();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let scientific = format!("{:.13e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific format");
    let exponent: i32 = exponent.parse().expect("scientific exponent");
    let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
    if !(-4..14).contains(&exponent) {
        let fraction = if mantissa.contains('.') { "" } else { ".0" };
        return format!("{sign}{mantissa}{fraction}E{exponent:+}");
    }
    let digits = mantissa.replace('.', "");
    let point = exponent + 1;
    if point <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat((-point) as usize))
    } else if point as usize >= digits.len() {
        format!(
            "{sign}{digits}{}",
            "0".repeat(point as usize - digits.len())
        )
    } else {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{sign}{whole}.{fraction}")
    }
}

/// PHP serialize() of a stored value, for files WordPress's tools read
/// (WXR exports write structured meta PHP-serialized, SPEC §6.19). Decoded
/// `{"__php_class", "__php_properties"}` maps become objects. Floats use
/// serialize_precision -1 (the shortest round-trip form).
pub fn php_serialize(value: &Value) -> Result<Vec<u8>, StorageError> {
    let mut out = Vec::new();
    write_serialized(value, &mut out, 0)?;
    Ok(out)
}

fn serialized_float(value: f64) -> Result<String, StorageError> {
    if !value.is_finite() {
        return Err(StorageError::NonFiniteFloat);
    }
    if value == 0.0 {
        return Ok(if value.is_sign_negative() { "-0" } else { "0" }.into());
    }
    // Shortest round-trip digits, then zend_gcvt()'s layout at precision 17.
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific format");
    let exponent: i32 = exponent.parse().expect("scientific exponent");
    if !(-4..17).contains(&exponent) {
        let fraction = if mantissa.contains('.') { "" } else { ".0" };
        return Ok(format!("{sign}{mantissa}{fraction}E{exponent:+}"));
    }
    let digits = mantissa.replace('.', "");
    let point = exponent + 1;
    Ok(if point <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat((-point) as usize))
    } else if point as usize >= digits.len() {
        format!(
            "{sign}{digits}{}",
            "0".repeat(point as usize - digits.len())
        )
    } else {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{sign}{whole}.{fraction}")
    })
}

fn write_key(key: &Key, out: &mut Vec<u8>) {
    match key {
        Key::Int(n) => out.extend(format!("i:{n};").into_bytes()),
        Key::String(s) => {
            out.extend(format!("s:{}:\"", s.len()).into_bytes());
            out.extend(s);
            out.extend(b"\";");
        }
    }
}

fn write_serialized(value: &Value, out: &mut Vec<u8>, depth: usize) -> Result<(), StorageError> {
    if depth >= 511 {
        return Err(StorageError::TooDeep);
    }
    match value {
        Value::Null => out.extend(b"N;"),
        Value::Bool(b) => out.extend(if *b { b"b:1;" } else { b"b:0;" }),
        Value::Int(n) => out.extend(format!("i:{n};").into_bytes()),
        Value::Float(f) => out.extend(format!("d:{};", serialized_float(*f)?).into_bytes()),
        Value::String(s) => {
            out.extend(format!("s:{}:\"", s.len()).into_bytes());
            out.extend(s);
            out.extend(b"\";");
        }
        Value::Array(array) => {
            let class = array.get(&Key::String(b"__php_class".to_vec()));
            let properties = array.get(&Key::String(b"__php_properties".to_vec()));
            if let (Some(Value::String(class)), Some(Value::Array(properties))) =
                (class, properties)
                && array.iter().count() == 2
            {
                let class = String::from_utf8_lossy(class).into_owned();
                return write_object(&class, properties, out, depth);
            }
            out.extend(format!("a:{}:{{", array.iter().count()).into_bytes());
            for (key, item) in array.iter() {
                write_key(key, out);
                write_serialized(item, out, depth + 1)?;
            }
            out.push(b'}');
        }
        Value::Object { class, properties } => write_object(class, properties, out, depth)?,
    }
    Ok(())
}

fn write_object(
    class: &str,
    properties: &crate::PhpArray,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), StorageError> {
    out.extend(
        format!(
            "O:{}:\"{class}\":{}:{{",
            class.len(),
            properties.iter().count()
        )
        .into_bytes(),
    );
    for (key, item) in properties.iter() {
        write_key(key, out);
        write_serialized(item, out, depth + 1)?;
    }
    out.push(b'}');
    Ok(())
}
