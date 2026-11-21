//! Entity normalization from pinned wp-includes/kses.php. These byte APIs do not
//! decode or reject unrelated input bytes; UTF-8 checks belong to the caller.
use std::collections::{BTreeMap, BTreeSet};
use wprs_php::Value;

/// Explicit entity tables replace PHP's mutable globals. The owner may keep an
/// immutable boot default or clone it into a request before changing entries.
#[derive(Clone)]
pub struct EntityTables {
    /// Named HTML references and their HTML5 decoded bytes (used in XML context).
    pub html: BTreeMap<Vec<u8>, Vec<u8>>,
    /// Named references preserved as references in XML context.
    pub xml: BTreeSet<Vec<u8>>,
}
impl Default for EntityTables {
    fn default() -> Self {
        Self {
            html: crate::entity_names::HTML_ENTITIES
                .iter()
                .map(|(name, decoded)| (name.to_vec(), decoded.as_bytes().to_vec()))
                .collect(),
            xml: [b"amp".as_slice(), b"lt", b"gt", b"apos", b"quot"]
                .into_iter()
                .map(<[u8]>::to_vec)
                .collect(),
        }
    }
}

fn allowed_codepoint(value: i64) -> bool {
    matches!(value, 0x9 | 0xa | 0xd | 0x20..=0xd7ff | 0xe000..=0xfffd | 0x10000..=0x10ffff)
}

/// KSES valid_unicode uses XML's character ranges, after PHP integer conversion.
/// This differs from UTF-8 validity (for example, NUL and U+FFFF are forbidden).
pub fn valid_unicode(value: &Value) -> bool {
    allowed_codepoint(value.to_int())
}

fn replace_pass(
    input: &[u8],
    mut candidate: impl FnMut(&[u8]) -> Option<(usize, Vec<u8>)>,
) -> Vec<u8> {
    let mut output = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i..].starts_with(b"&amp;")
            && let Some((consumed, replacement)) = candidate(&input[i + 5..])
        {
            output.extend(replacement);
            i += 5 + consumed;
        } else {
            output.push(input[i]);
            i += 1;
        }
    }
    output
}

fn numeric_reference(input: &[u8], hex: bool) -> Option<(usize, Vec<u8>)> {
    let digits = if hex {
        if !input.starts_with(b"#x") && !input.starts_with(b"#X") {
            return None;
        }
        &input[2..]
    } else {
        input.strip_prefix(b"#")?
    };
    let end = digits.iter().position(|b| {
        if hex {
            !b.is_ascii_hexdigit()
        } else {
            !b.is_ascii_digit()
        }
    })?;
    if digits[end] != b';' {
        return None;
    }
    let raw = &digits[..end];
    let first = raw.iter().position(|b| *b != b'0')?;
    let significant = &raw[first..];
    if significant.len() > if hex { 6 } else { 7 } {
        return None;
    }
    let number = i64::from_str_radix(
        std::str::from_utf8(significant).ok()?,
        if hex { 16 } else { 10 },
    )
    .ok()?;
    let mut output = Vec::new();
    if allowed_codepoint(number) {
        if hex {
            output.extend(b"&#x");
            output.extend(significant);
            output.push(b';');
        } else {
            output.extend(format!("&#{number:03};").as_bytes());
        }
    } else {
        // Hex callback canonicalizes X to x even when the code point is invalid.
        output.extend(if hex {
            b"&amp;#x".as_slice()
        } else {
            b"&amp;#"
        });
        output.extend(raw);
        output.push(b';');
    }
    Some((end + if hex { 3 } else { 2 }, output))
}

/// wp_kses_normalize_entities. The three passes are intentionally ordered:
/// decimal, hexadecimal, then named. A named decode must never expose a numeric
/// reference to another pass (e.g. &amp;#x2E; must stay double encoded).
pub fn normalize_entities(content: &[u8], context: &[u8], tables: &EntityTables) -> Vec<u8> {
    if !content.contains(&b'&') {
        return content.to_vec();
    }
    let mut disarmed = Vec::with_capacity(content.len());
    for byte in content {
        if *byte == b'&' {
            disarmed.extend(b"&amp;");
        } else {
            disarmed.push(*byte);
        }
    }
    let decimal = replace_pass(&disarmed, |input| numeric_reference(input, false));
    let hex = replace_pass(&decimal, |input| numeric_reference(input, true));
    replace_pass(&hex, |input| {
        let letters = input.iter().take_while(|b| b.is_ascii_alphabetic()).count();
        if !(2..=8).contains(&letters) {
            return None;
        }
        let digits = input[letters..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        let end = letters + digits;
        if digits > 2 || input.get(end) != Some(&b';') {
            return None;
        }
        let name = &input[..end];
        let decoded = tables.html.get(name);
        let output = if context == b"xml" && tables.xml.contains(name) {
            [b"&".as_slice(), name, b";"].concat()
        } else if context == b"xml" && decoded.is_some() {
            decoded.unwrap().clone()
        } else if context != b"xml" && decoded.is_some() {
            [b"&".as_slice(), name, b";"].concat()
        } else {
            [b"&amp;".as_slice(), name, b";"].concat()
        };
        Some((end + 1, output))
    })
}
