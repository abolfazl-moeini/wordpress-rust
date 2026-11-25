//! Development-only replay of the WP_Block_Processor goldens.
use serde_json::{Value as Json, json};
use wprs_blocks::block_processor::{self as bp, BlockProcessor};
use wprs_php::Value;

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

const TYPES: &[&str] = &[
    "*",
    "paragraph",
    "core/paragraph",
    "freeform",
    "core/freeform",
    "group",
    "core/group",
    "my-plugin/block-1",
    "p",
    "core/p",
    "image",
];

fn snapshot(p: &mut BlockProcessor<'_>, ret: bool) -> Json {
    let is: Vec<bool> = TYPES
        .iter()
        .map(|t| p.is_block_type(t.as_bytes()))
        .collect();
    let attrs = p.allocate_and_return_parsed_attributes();
    json!({
        "ret": ret,
        "delimiter": p.get_delimiter_type().map(|d| d.as_str()),
        "type": p.get_block_type().map(hex),
        "printable": p.get_printable_block_type().map(hex),
        "closing": p.has_closing_flag(),
        "html": p.is_html(),
        "non_ws": p.is_non_whitespace_html(),
        "content": p.get_html_content().map(hex),
        "depth": p.get_depth(),
        "crumbs": p.get_breadcrumbs().into_iter().map(hex).collect::<Vec<_>>(),
        "span": p.get_span().map(|(s, l)| json!([s, l])),
        "error": p.get_last_error(),
        "is": is,
        "opens": [
            p.opens_block(&[]),
            p.opens_block(&[b"paragraph", b"group"]),
            p.opens_block(&[b"core/freeform"]),
        ],
        "attrs": crate::url_vectors::transport(&attrs.unwrap_or(Value::Null)),
        "json_error": p.get_last_json_error(),
    })
}

pub fn replay(function: &str, input: Json) -> Result<Json, String> {
    let bytes = |key: &str| crate::url_vectors::bytes(&input[key]);
    Ok(match function {
        "WP_Block_Processor::next_token" => {
            let doc = bytes("doc")?;
            let mut p = BlockProcessor::new(&doc);
            let arg = input["arg"].as_str().map(|s| s.as_bytes().to_vec());
            let mut steps = Vec::new();
            for i in 0..400 {
                // PHP re-encodes a plan whose only key is 0 as a list.
                let planned = match &input["plan"] {
                    Json::Array(list) => list.get(i).and_then(Json::as_str),
                    plan => plan.get(i.to_string()).and_then(Json::as_str),
                };
                if planned == Some("extract") {
                    let block = p.extract_full_block_and_advance();
                    let after = snapshot(&mut p, true);
                    steps.push(
                        json!({"extract": crate::url_vectors::transport(&block), "after": after}),
                    );
                    continue;
                }
                let ret = match input["mode"].as_str() {
                    Some("delimiter") => p.next_delimiter(arg.as_deref()),
                    Some("block") => p.next_block(arg.as_deref()),
                    _ => p.next_token(),
                };
                steps.push(snapshot(&mut p, ret));
                if !ret {
                    break;
                }
            }
            json!({"steps": steps, "exception": p.get_attributes().err()})
        }
        "WP_Block_Processor::allocate_and_return_parsed_attributes" => {
            let doc = bytes("doc")?;
            let mut p = BlockProcessor::new(&doc);
            p.next_delimiter(None);
            let attrs = p.allocate_and_return_parsed_attributes();
            json!([
                crate::url_vectors::transport(&attrs.unwrap_or(Value::Null)),
                p.get_last_json_error(),
                p.get_last_error()
            ])
        }
        "WP_Block_Processor::are_equal_block_types" => {
            let n = |k: &str| input[k].as_u64().unwrap_or(0) as usize;
            json!(bp::are_equal_block_types(
                &bytes("a")?,
                n("a_at"),
                n("a_length"),
                &bytes("b")?,
                n("b_at"),
                n("b_length")
            ))
        }
        "WP_Block_Processor::normalize_block_type" => {
            json!(hex(bp::normalize_block_type(&bytes("type")?)))
        }
        other => return Err(format!("unknown block processor vector {other}")),
    })
}
