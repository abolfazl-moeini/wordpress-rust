//! KSES attribute normalization. The complete allowed-HTML policy and split
//! pipeline are separate dependencies still being ported.
use crate::protocols::{self, ProtocolError};
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::{Key, PhpArray, Value};

pub fn uri_attributes<C: HookContext>(ctx: &mut C) -> Value {
    let mut names = PhpArray::new();
    for (index, name) in [
        "action",
        "archive",
        "background",
        "cite",
        "classid",
        "codebase",
        "data",
        "formaction",
        "href",
        "icon",
        "longdesc",
        "manifest",
        "poster",
        "profile",
        "src",
        "usemap",
        "xmlns",
    ]
    .iter()
    .enumerate()
    {
        names.insert(
            Key::Int(index as i64),
            Value::String(name.as_bytes().to_vec()),
        );
    }
    apply_filters(ctx, "wp_kses_uri_attributes", Value::Array(names), &[])
}
fn recode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &byte in bytes {
        out.extend_from_slice(match byte {
            b'&' => b"&amp;",
            b'<' => b"&lt;",
            b'>' => b"&gt;",
            b'\'' => b"&apos;",
            b'"' => b"&quot;",
            _ => {
                out.push(byte);
                continue;
            }
        });
    }
    out
}
/// kses.php::wp_kses_hair, including first-duplicate retention, HTML5 value
/// decoding, URI-list filtering, protocol cleanup and normalized reconstruction.
pub fn hair<C: HookContext>(
    ctx: &mut C,
    input: &[u8],
    allowed: &PhpArray,
) -> Result<PhpArray, ProtocolError> {
    let uris = uri_attributes(ctx);
    let mut fragment = b"<wp ".to_vec();
    fragment.extend_from_slice(input);
    fragment.push(b'>');
    let mut out = PhpArray::new();
    let Some(attributes) = wprs_html::attributes::parse_opening_attributes(&fragment, 4) else {
        return Ok(out);
    };
    for attr in attributes {
        let key = Key::from_bytes(attr.name.clone());
        let name_value = match &key {
            Key::Int(n) => Value::Int(*n),
            Key::String(s) => Value::String(s.clone()),
        };
        let is_bool = attr.value.is_none();
        let mut value = attr.value.unwrap_or_default();
        if !is_bool {
            let Value::Array(uris) = &uris else {
                return Err(ProtocolError("URI attributes filter must return an array"));
            };
            if uris.iter().any(|(_, uri)| uri == &name_value) {
                value = protocols::bad_protocol(&value, allowed)?;
            }
        }
        let value = recode(&value);
        let mut whole = attr.name.clone();
        if !is_bool {
            whole.extend_from_slice(b"=\"");
            whole.extend_from_slice(&value);
            whole.push(b'"');
        }
        let mut fields = PhpArray::new();
        fields.insert(Key::String(b"name".to_vec()), name_value.clone());
        fields.insert(Key::String(b"value".to_vec()), Value::String(value));
        fields.insert(
            Key::String(b"whole".to_vec()),
            if is_bool {
                name_value
            } else {
                Value::String(whole)
            },
        );
        fields.insert(
            Key::String(b"vless".to_vec()),
            Value::String(if is_bool {
                b"y".to_vec()
            } else {
                b"n".to_vec()
            }),
        );
        out.insert(key, Value::Array(fields));
    }
    Ok(out)
}
