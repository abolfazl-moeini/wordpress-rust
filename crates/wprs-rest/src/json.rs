//! PHP json_encode with the flags wp_json_encode receives from
//! WP_REST_Server::get_json_encode_options for an ordinary request (no
//! `_pretty`): slashes and non-ASCII characters escaped, lists for packed
//! zero-based arrays and objects for everything else.
use crate::{RestError, unsupported};
use wprs_php::{Key, PhpArray, Value};

pub fn encode(value: &Value) -> Result<Vec<u8>, RestError> {
    encode_with(value, Flags::default())
}

/// json_encode option flags beyond the REST server's defaults.
#[derive(Clone, Copy, Default)]
pub struct Flags {
    /// JSON_HEX_TAG: `<` and `>` as \u003C and \u003E.
    pub hex_tag: bool,
    /// JSON_UNESCAPED_SLASHES.
    pub unescaped_slashes: bool,
    /// JSON_HEX_AMP: `&` as \u0026.
    pub hex_amp: bool,
}

/// wp_json_encode( $value, JSON_HEX_TAG | JSON_UNESCAPED_SLASHES ), as the
/// block editor's inline scripts encode their data.
pub fn encode_with(value: &Value, flags: Flags) -> Result<Vec<u8>, RestError> {
    let mut out = Vec::new();
    write(value, &mut out, 0, flags)?;
    Ok(out)
}

fn is_list(array: &PhpArray) -> bool {
    array
        .iter()
        .enumerate()
        .all(|(i, (key, _))| *key == Key::Int(i as i64))
}

fn write(value: &Value, out: &mut Vec<u8>, depth: usize, flags: Flags) -> Result<(), RestError> {
    // PHP's default depth limit is 512 nested arrays/objects.
    if depth > 512 {
        return unsupported("JSON depth error");
    }
    match value {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Int(n) => out.extend_from_slice(n.to_string().as_bytes()),
        Value::Float(f) => float(*f, out)?,
        Value::String(s) => string(s, out, flags)?,
        Value::Array(array) if is_list(array) => {
            out.push(b'[');
            for (i, (_, item)) in array.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write(item, out, depth + 1, flags)?;
            }
            out.push(b']');
        }
        Value::Array(array)
        | Value::Object {
            properties: array, ..
        } => {
            out.push(b'{');
            for (i, (key, item)) in array.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                match key {
                    Key::Int(n) => string(n.to_string().as_bytes(), out, flags)?,
                    Key::String(s) => string(s, out, flags)?,
                }
                out.push(b':');
                write(item, out, depth + 1, flags)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

/// serialize_precision = -1: shortest round-trip form, with `.0` on integral
/// values. Exponent notation differs between PHP and Rust and is not ported.
fn float(f: f64, out: &mut Vec<u8>) -> Result<(), RestError> {
    if !f.is_finite() {
        return unsupported("JSON encoding of INF/NAN");
    }
    if f.fract() == 0.0 && f.abs() < 1e15 {
        // json_encode without JSON_PRESERVE_ZERO_FRACTION: 2.0 encodes as 2.
        out.extend_from_slice(format!("{f:.0}").as_bytes());
        return Ok(());
    }
    let text = format!("{f}");
    if text.contains('e') || f.abs() >= 1e15 || (f != 0.0 && f.abs() < 1e-4) {
        return unsupported("JSON exponent float formatting");
    }
    out.extend_from_slice(text.as_bytes());
    Ok(())
}

fn string(bytes: &[u8], out: &mut Vec<u8>, flags: Flags) -> Result<(), RestError> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        // wp_json_encode's _wp_json_sanity_check conversion path.
        return unsupported("JSON encoding of invalid UTF-8");
    };
    out.push(b'"');
    for c in text.chars() {
        match c {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '/' if !flags.unescaped_slashes => out.extend_from_slice(b"\\/"),
            '<' if flags.hex_tag => out.extend_from_slice(b"\\u003C"),
            '>' if flags.hex_tag => out.extend_from_slice(b"\\u003E"),
            '&' if flags.hex_amp => out.extend_from_slice(b"\\u0026"),
            '\u{8}' => out.extend_from_slice(b"\\b"),
            '\u{c}' => out.extend_from_slice(b"\\f"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\r' => out.extend_from_slice(b"\\r"),
            '\t' => out.extend_from_slice(b"\\t"),
            c if (c as u32) < 0x20 => {
                out.extend_from_slice(format!("\\u{:04x}", c as u32).as_bytes())
            }
            c if c.is_ascii() => out.push(c as u8),
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.extend_from_slice(format!("\\u{unit:04x}").as_bytes());
                }
            }
        }
    }
    out.push(b'"');
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn php_default_flags() {
        let mut a = PhpArray::new();
        a.insert(
            Key::from_bytes(b"u".to_vec()),
            Value::String("é/€😀\u{1}".into()),
        );
        a.insert(Key::Int(24), Value::Array(PhpArray::new()));
        a.insert(Key::from_bytes(b"f".to_vec()), Value::Float(2.0));
        assert_eq!(
            encode(&Value::Array(a)).unwrap(),
            br#"{"u":"\u00e9\/\u20ac\ud83d\ude00\u0001","24":[],"f":2}"#
        );
    }
}
