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
    fn kses_attribute_rules_and_remaining_gaps() {
        // wp_kses_attr / wp_kses_attr_check on `<a href=x>` (kses.php).
        for (tags, expected) in [
            (json!({"a":{"style":true}}), "<a>"),
            (json!({"a":{"href":{"maxlen":10}}}), "<a href=\"x\">"),
            (json!({"a":{"href":{"maxlen":0}}}), "<a>"),
            (json!({"a":{"href":{"values":["x","y"]}}}), "<a href=\"x\">"),
            (json!({"a":{"href":{"valueless":"y"}}}), "<a>"),
            (json!({"a":{"href":{"required":true}}}), "<a href=\"x\">"),
            (json!({"a":{"title":{"required":true},"href":true}}), "<a>"),
            (json!({"a":{"data-wp-bind--href":true}}), "<a>"),
        ] {
            let actual = crate::url_vectors::replay(
                "wp_kses_data",
                json!({"hex":"3c6120687265663d783e", "tags":tags}),
            )
            .unwrap();
            assert_eq!(actual["result"]["bytes"], json!(hex(expected)), "{tags}");
        }
        let error = crate::url_vectors::replay(
            "wp_kses_data",
            json!({"hex":"3c6120687265663d783e", "tags":{"a":{"href":{"value_callback":"is_numeric"}}}}),
        )
        .unwrap_err();
        assert!(
            error.contains("KSES value callbacks other than PDF objects"),
            "{error}"
        );
    }
    #[test]
    fn pinned_kses_data_content_and_filters() {
        let corpus: Value =
            serde_json::from_str(include_str!("../../../../harness/golden/wp_kses_data.json"))
                .unwrap();
        let cases = corpus["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 1024);
        let mut failures = Vec::new();
        for case in cases {
            let actual = crate::url_vectors::replay("wp_kses_data", case["input"].clone()).unwrap();
            if actual != case["expected"] {
                let brief = |v: &Value| {
                    v["calls"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|c| c[0].as_str().unwrap())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                failures.push(format!(
                    "{}: result {} / {}; calls {} / {}",
                    case["id"],
                    actual["result"],
                    case["expected"]["result"],
                    brief(&actual),
                    brief(&case["expected"])
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "{} failures: {}",
            failures.len(),
            failures
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    #[test]
    fn pinned_kses_attribute_states_and_filter() {
        let corpus: Value =
            serde_json::from_str(include_str!("../../../../harness/golden/wp_kses_hair.json"))
                .unwrap();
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
            "../../../../harness/golden/WP_HTML_Decoder::decode.json"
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
