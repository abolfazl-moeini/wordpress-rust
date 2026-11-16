//! Development-only JSON transport for the shared byte-oriented HTML decoder.
use serde_json::{Value, json};
use wprs_html::decoder::{self, Context};

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn replay(input: Value) -> Result<Value, String> {
    let text = crate::url_vectors::bytes(&input["hex"])?;
    let prefix = crate::url_vectors::bytes(&input["prefix"])?;
    let context = match input["context"].as_str() {
        Some("attribute") => Context::Attribute,
        Some("data") => Context::Data,
        _ => return Err("Invalid HTML context".into()),
    };
    let reference = decoder::read_character_reference(
        context,
        &text,
        input["at"].as_u64().ok_or("Missing at")? as usize,
    );
    Ok(json!({
        "data": hex(decoder::decode_text_node(&text)),
        "attribute": hex(decoder::decode_attribute(&text)),
        "decode": hex(decoder::decode(context, &text)),
        "reference": reference.as_ref().map(|r| hex(&r.bytes)),
        "length": reference.as_ref().map_or(input["length"].as_u64().ok_or("Missing length")? as usize, |r| r.length),
        "prefix": decoder::attribute_starts_with(&text, &prefix, input["insensitive"].as_bool().ok_or("Missing sensitivity")?),
        "point": hex(decoder::code_point_to_utf8_bytes(input["point"].as_i64().ok_or("Missing point")?)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_kses_attribute_states_and_filter() {
        let corpus: Value =
            serde_json::from_str(include_str!("../harness/golden/wp_kses_hair.json")).unwrap();
        assert_eq!(corpus["reference_version"], "7.1.4");
        let cases = corpus["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 1024);
        for case in cases {
            assert_eq!(
                crate::url_vectors::replay("wp_kses_hair", case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
    #[test]
    fn pinned_html_decoder_methods() {
        let corpus: Value = serde_json::from_str(include_str!(
            "../harness/golden/WP_HTML_Decoder::decode.json"
        ))
        .unwrap();
        assert_eq!(corpus["reference_version"], "7.1.4");
        let cases = corpus["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 4096);
        for case in cases {
            assert_eq!(
                replay(case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
}
