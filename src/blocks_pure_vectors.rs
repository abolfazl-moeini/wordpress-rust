//! Development-only JSON transport for the pure helpers of blocks.php.
use serde_json::{Value as Json, json};
use wprs_blocks::block_functions as f;
use wprs_blocks::{Block, Parser, serialize};
use wprs_php::{Key, PhpArray, Value};

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn name(block: Option<&Block>) -> Vec<u8> {
    match block {
        None => b"-".to_vec(),
        Some(b) => b.name.clone().unwrap_or_else(|| b"null".to_vec()),
    }
}

type Callback = Box<dyn FnMut(&mut Block, Option<&mut Block>, Option<&Block>) -> Vec<u8>>;

fn label(kind: &str, label: &'static str) -> Option<Callback> {
    match kind {
        "none" => None,
        "tag" => Some(Box::new(move |block, parent, sibling| {
            let mut out = format!("[{label} ").into_bytes();
            out.extend(name(Some(block)));
            out.extend_from_slice(b" in ");
            out.extend(name(parent.as_deref()));
            out.extend_from_slice(b" sibling ");
            out.extend(name(sibling));
            out.push(b']');
            out
        })),
        _ => Some(Box::new(|block, parent, _| {
            set_attr(block, "seen", Value::Int(i64::from(parent.is_some())));
            if let Some(parent) = parent {
                let kids = match &parent.attrs {
                    Value::Array(a) => match a.get(&Key::from_bytes(b"kids".to_vec())) {
                        Some(Value::Int(n)) => *n,
                        _ => 0,
                    },
                    _ => 0,
                };
                set_attr(parent, "kids", Value::Int(kids + 1));
            }
            Vec::new()
        })),
    }
}

fn set_attr(block: &mut Block, key: &str, value: Value) {
    if !matches!(block.attrs, Value::Array(_)) {
        block.attrs = Value::Array(PhpArray::new());
    }
    if let Value::Array(attrs) = &mut block.attrs {
        attrs.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
    }
}

pub fn replay(function: &str, input: Json) -> Result<Json, String> {
    let text = || crate::url_vectors::bytes(&input["hex"]);
    Ok(match function {
        "remove_block_asset_path_prefix" => json!(hex(f::remove_block_asset_path_prefix(&text()?))),
        "generate_block_asset_handle" => {
            let handle = f::generate_block_asset_handle(
                input["name"].as_str().ok_or("name")?.as_bytes(),
                input["field"].as_str().ok_or("field")?.as_bytes(),
                input["index"].as_i64().ok_or("index")?,
            );
            json!(handle.map(|h| String::from_utf8_lossy(&h).into_owned()))
        }
        "get_comment_delimited_block_content" => {
            let attrs = match Value::from_json(input["attrs"].clone()) {
                Value::Array(a) => a,
                _ => return Err("attrs".into()),
            };
            let content = crate::url_vectors::bytes(&input["content"])?;
            let name = input["name"].as_str().map(str::as_bytes);
            json!(hex(
                serialize::comment_delimited(name, &attrs, &content).map_err(|e| e.to_string())?
            ))
        }
        "has_block" => json!(wprs_feeds::content::has_block(
            input["name"].as_str().ok_or("name")?.as_bytes(),
            &crate::url_vectors::bytes(&input["content"])?,
        )),
        "remove_serialized_parent_block" => json!(hex(f::remove_serialized_parent_block(&text()?))),
        "extract_serialized_parent_block" => {
            json!(hex(f::extract_serialized_parent_block(&text()?)))
        }
        "wp_migrate_old_typography_shape" => {
            let (value, notices) =
                f::wp_migrate_old_typography_shape(&Value::from_json(input["metadata"].clone()));
            json!({
                "result": crate::url_vectors::transport(&value),
                "notices": notices.iter().map(|(f, m)| json!([f, m])).collect::<Vec<_>>(),
            })
        }
        "get_block_metadata_i18n_schema" => json!(f::get_block_metadata_i18n_schema_json()),
        "traverse_and_serialize_block" => {
            let blocks = Parser::new(&text()?).parse();
            if blocks.is_empty() {
                return Ok(Json::Null);
            }
            let index = input["index"].as_u64().ok_or("index")? as usize % blocks.len();
            let mut pre = label(input["pre"].as_str().unwrap_or("none"), "pre");
            let mut post = label(input["post"].as_str().unwrap_or("none"), "post");
            json!(hex(serialize::traverse_and_serialize_block(
                &blocks[index],
                pre.as_deref_mut().map(|c| c as serialize::Visitor<'_>),
                post.as_deref_mut().map(|c| c as serialize::Visitor<'_>),
            )
            .map_err(|e| e.to_string())?))
        }
        "traverse_and_serialize_blocks" => {
            let blocks = Parser::new(&text()?).parse();
            let mut pre = label(input["pre"].as_str().unwrap_or("none"), "pre");
            let mut post = label(input["post"].as_str().unwrap_or("none"), "post");
            json!(hex(serialize::traverse_and_serialize_blocks(
                &blocks,
                pre.as_deref_mut().map(|c| c as serialize::Visitor<'_>),
                post.as_deref_mut().map(|c| c as serialize::Visitor<'_>),
            )
            .map_err(|e| e.to_string())?))
        }
        other => return Err(format!("Unknown blocks vector {other}")),
    })
}
