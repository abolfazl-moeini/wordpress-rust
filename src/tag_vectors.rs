//! Development-only JSON transport for WP_HTML_Tag_Processor programs.
use serde_json::{Value as Json, json};
use wprs_html::tag_processor::{Attribute, AttributeValue, Query, TagProcessor};

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}
fn text(bytes: Option<Vec<u8>>) -> Json {
    bytes.map_or(Json::Null, |b| {
        String::from_utf8_lossy(&b).into_owned().into()
    })
}

fn token(p: &mut TagProcessor) -> Json {
    let attrs = p.get_attribute_names_with_prefix(b"").map(|names| {
        names
            .iter()
            .map(|name| {
                let value = match p.get_attribute(name) {
                    Some(Attribute::True) => Json::Bool(true),
                    Some(Attribute::Value(v)) => hex(v).into(),
                    None => Json::Null,
                };
                json!([hex(name), value])
            })
            .collect::<Vec<_>>()
    });
    let classes: Vec<String> = p.class_list().iter().map(hex).collect();
    json!({
        "type": text(p.get_token_type()),
        "name": text(p.get_token_name()),
        "tag": text(p.get_tag()),
        "closer": p.is_tag_closer(),
        "self_closing": p.has_self_closing_flag(),
        "text": hex(p.get_modifiable_text()),
        "comment_type": p.get_comment_type().map(|t| t.name()),
        "comment": p.get_full_comment_text().map(hex),
        "attrs": attrs,
        "classes": classes,
    })
}

fn bytes(value: &Json) -> Vec<u8> {
    value.as_str().unwrap_or_default().as_bytes().to_vec()
}

pub fn replay(input: Json) -> Result<Json, String> {
    let html = crate::url_vectors::bytes(&input["hex"])?;
    let mut ctx = crate::url_vectors::Context::default();
    let mut p = TagProcessor::new(html);
    let query = match &input["query"] {
        Json::Null => None,
        q => Some(Query {
            tag_name: q["tag_name"].as_str().map(|s| s.as_bytes().to_vec()),
            class_name: q["class_name"].as_str().map(|s| s.as_bytes().to_vec()),
            match_offset: q["match_offset"].as_u64().unwrap_or(1) as usize,
            visit_closers: q["tag_closers"].as_str() == Some("visit"),
        }),
    };
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < 64
        && if query.is_none() {
            p.next_token()
        } else {
            p.next_tag(query.as_ref())
        }
    {
        if input["subdivide"].as_bool() == Some(true) {
            p.subdivide_text_appropriately();
        }
        let mut record = token(&mut p);
        let mut results = Vec::new();
        // PHP re-encodes contiguous "0".."n" op keys as a JSON list.
        let ops = match &input["ops"] {
            Json::Array(list) => list.get(index).cloned(),
            map => map.get(index.to_string()).cloned(),
        };
        for op in ops.and_then(|o| o.as_array().cloned()).unwrap_or_default() {
            let name = op[0].as_str().unwrap_or_default();
            let result: Json = match name {
                "add_class" => p.add_class(&bytes(&op[1])).into(),
                "remove_class" => p.remove_class(&bytes(&op[1])).into(),
                "set_attribute" => {
                    let value = match &op[2] {
                        Json::Bool(b) => AttributeValue::Bool(*b),
                        v => AttributeValue::Text(bytes(v)),
                    };
                    wprs_formatting::html_api::set_attribute(
                        &mut ctx,
                        &mut p,
                        &bytes(&op[1]),
                        value,
                    )
                    .map_err(|e| e.to_string())?
                    .into()
                }
                "remove_attribute" => p.remove_attribute(&bytes(&op[1])).into(),
                "set_modifiable_text" => {
                    let kind = p.get_token_type().unwrap_or_default();
                    if kind == b"#text" || kind == b"#comment" {
                        p.set_modifiable_text(&bytes(&op[1])).into()
                    } else {
                        "skipped".into()
                    }
                }
                "set_bookmark" => p.set_bookmark(&bytes(&op[1])).into(),
                _ => return Err("Unknown tag processor operation".into()),
            };
            results.push(result);
        }
        if !results.is_empty() {
            record["results"] = results.into();
            record["after"] = token(&mut p);
        }
        tokens.push(record);
        index += 1;
    }
    let mut out = json!({
        "tokens": tokens,
        "paused": p.paused_at_incomplete_token(),
        "html": hex(p.get_updated_html()),
    });
    if let Some(name) = input["seek"].as_str() {
        out["seek"] = if p.has_bookmark(name.as_bytes()) {
            if p.seek(name.as_bytes()) {
                token(&mut p)
            } else {
                Json::Bool(false)
            }
        } else {
            Json::Null
        };
    }
    Ok(out)
}
