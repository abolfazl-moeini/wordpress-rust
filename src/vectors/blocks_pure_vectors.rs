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

type FilterFn = std::sync::Arc<dyn Fn(&mut HookCtx, &[Value]) -> Value + Send + Sync>;

struct HookCtx {
    hooks: wprs_hooks::Hooks<Self>,
}

impl wprs_hooks::HookContext for HookCtx {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
        &mut self.hooks
    }
}

fn hook_ctx(filters: &Json) -> HookCtx {
    use std::sync::Arc;
    use wprs_hooks::Callback;
    let mut ctx = HookCtx {
        hooks: wprs_hooks::Hooks::default(),
    };
    let text = |v: &Json| v.as_str().unwrap_or("").as_bytes().to_vec();
    for (n, f) in filters
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .enumerate()
    {
        let priority = f["priority"].as_i64().unwrap_or(10);
        let id = format!("test-filter-{n}");
        let kind = f["kind"].as_str().unwrap_or("").to_string();
        let anchor = text(&f["anchor"]);
        let position = text(&f["position"]);
        let ty = text(&f["type"]);
        let add: Vec<Vec<u8>> = f["add"]
            .as_array()
            .map(|a| a.iter().map(&text).collect())
            .unwrap_or_default();
        let attrs = Value::from_json(f["attrs"].clone());
        let html = text(&f["html"]);
        let key = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
        let function: FilterFn = Arc::new(move |_, args| {
            let first = args.first().cloned().unwrap_or(Value::Null);
            match kind.as_str() {
                "types" => {
                    if args.get(2) == Some(&Value::String(anchor.clone()))
                        && args.get(1) == Some(&Value::String(position.clone()))
                    {
                        let Value::Array(types) = first else {
                            return first;
                        };
                        let merged = types
                            .iter()
                            .map(|(_, v)| v.clone())
                            .chain(add.iter().map(|a| Value::String(a.clone())));
                        let mut out = PhpArray::new();
                        for (next, v) in (0..).zip(merged) {
                            out.insert(Key::Int(next), v);
                        }
                        return Value::Array(out);
                    }
                    first
                }
                "types_clear" => {
                    if args.get(2) == Some(&Value::String(anchor.clone())) {
                        Value::Array(PhpArray::new())
                    } else {
                        first
                    }
                }
                "block_attrs" => {
                    if args.get(1) == Some(&Value::String(ty.clone()))
                        && let Value::Array(mut block) = first.clone()
                    {
                        block.insert(key("attrs"), attrs.clone());
                        return Value::Array(block);
                    }
                    first
                }
                "block_null" => {
                    if args.get(1) == Some(&Value::String(ty.clone())) {
                        Value::Null
                    } else {
                        first
                    }
                }
                _ => {
                    // PHP turns a null block into an array on assignment.
                    let mut block = match first.clone() {
                        Value::Array(block) => block,
                        Value::Null => PhpArray::new(),
                        other => return other,
                    };
                    block.insert(key("innerHTML"), Value::String(html.clone()));
                    let mut content = PhpArray::new();
                    if !html.is_empty() {
                        content.insert(Key::Int(0), Value::String(html.clone()));
                    }
                    block.insert(key("innerContent"), Value::Array(content));
                    Value::Array(block)
                }
            }
        });
        let (hook, accepted) = match f["kind"].as_str() {
            Some("types" | "types_clear") => ("hooked_block_types".to_string(), 3),
            Some("block_attrs" | "block_null") => ("hooked_block".to_string(), 2),
            _ => (
                format!(
                    "hooked_block_{}",
                    String::from_utf8_lossy(&text(&f["type"]))
                ),
                1,
            ),
        };
        ctx.hooks.add(
            &hook,
            &id,
            priority,
            Callback {
                accepted_args: accepted,
                function,
            },
        );
    }
    ctx
}

fn hooked_blocks_value(value: &Json) -> PhpArray {
    match Value::from_json(value.clone()) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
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
        "_wp_filter_post_meta_footnotes" | "_wp_footnotes_kses_init" => {
            crate::block_vectors::replay_footnotes(function, input)?
        }
        "get_dynamic_block_names" => json!(
            wprs_blocks::registry::registration_order()
                .filter(|block_type| block_type.dynamic)
                .map(|block_type| block_type.name)
                .collect::<Vec<_>>()
        ),
        "get_hooked_blocks" => crate::url_vectors::transport(&Value::Array(
            wprs_blocks::hooked_blocks::get_hooked_blocks(),
        )),
        "apply_block_hooks_to_content" => {
            use wprs_blocks::hooked_blocks::{HookCallback, apply_block_hooks_to_content};
            let callback = match input["callback"].as_str() {
                Some("set_ignored_hooked_blocks_metadata") => {
                    HookCallback::SetIgnoredHookedBlocksMetadata
                }
                Some("insert_hooked_blocks_and_set_ignored_hooked_blocks_metadata") => {
                    HookCallback::InsertHookedBlocksAndSetIgnoredHookedBlocksMetadata
                }
                _ => HookCallback::InsertHookedBlocks,
            };
            let mut ctx = hook_ctx(&input["filters"]);
            // get_stylesheet() of the reference run.
            let out = apply_block_hooks_to_content(
                &mut ctx,
                &text()?,
                &Value::Null,
                callback,
                b"twentytwentyfive",
            )
            .map_err(|e| e.to_string())?;
            json!(hex(out))
        }
        "insert_hooked_blocks" | "set_ignored_hooked_blocks_metadata" => {
            let blocks = Parser::new(&text()?).parse();
            let Some(mut anchor) = blocks.into_iter().next() else {
                return Ok(Json::Null);
            };
            let mut ctx = hook_ctx(&input["filters"]);
            let hooked = hooked_blocks_value(&input["hooked"]);
            let position = input["position"].as_str().ok_or("position")?;
            let markup = if function == "insert_hooked_blocks" {
                wprs_blocks::hooked_blocks::insert_hooked_blocks(
                    &mut ctx,
                    &mut anchor,
                    position,
                    &hooked,
                    &Value::Null,
                )
                .map_err(|e| e.to_string())?
            } else {
                wprs_blocks::hooked_blocks::set_ignored_hooked_blocks_metadata(
                    &mut ctx,
                    &mut anchor,
                    position,
                    &hooked,
                    &Value::Null,
                )
            };
            json!({
                "markup": hex(markup),
                "anchor": crate::url_vectors::transport(&wprs_blocks::render::block_value(&anchor)),
            })
        }
        other => return Err(format!("Unknown blocks vector {other}")),
    })
}
