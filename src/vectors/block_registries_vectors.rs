//! Development-only JSON transport for WordPress 7.1.4 block registries,
//! bindings, editor context, parser parts, and block type classes.

use crate::comment_api_vectors::CommentVecCtx;
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_blocks::registries::{
    BlockBindingsRegistry, BlockBindingsSource, BlockEditorContext, BlockPatternCategoriesRegistry,
    BlockPatternsRegistry, BlockStylesRegistry, DoingItWrong, DynamicBlockType,
    DynamicBlockTypeRegistry, get_block_bindings_supported_attributes, register_block_pattern,
    register_block_pattern_category, register_block_style, register_block_type,
    unregister_block_pattern, unregister_block_pattern_category, unregister_block_style,
    unregister_block_type,
};
use wprs_blocks::{Block, Frame, Parser};
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::schema::rest_validate_value_from_schema;

fn fixture_html_path() -> String {
    let path = std::env::temp_dir().join("wprs-pattern-fixture.html");
    let _ = std::fs::write(
        &path,
        b"<!-- wp:paragraph --><p>From file</p><!-- /wp:paragraph -->",
    );
    path.to_string_lossy().into_owned()
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect()
}

fn br_in(v: &Json, fixture_path: &str) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        Json::String(s) => {
            if s == "__FIXTURE_HTML__" {
                Value::String(fixture_path.as_bytes().to_vec())
            } else {
                Value::String(s.as_bytes().to_vec())
            }
        }
        Json::Object(map) => {
            if let Some(h) = map.get("hex").and_then(Json::as_str) {
                let bytes = hex_decode(h);
                if bytes == b"__FIXTURE_HTML__" {
                    return Value::String(fixture_path.as_bytes().to_vec());
                }
                return Value::String(bytes);
            }
            if let Some(entries) = map.get("array").and_then(Json::as_array) {
                let mut arr = PhpArray::new();
                for pair in entries {
                    let Some(pair) = pair.as_array() else {
                        continue;
                    };
                    if pair.len() != 2 {
                        continue;
                    }
                    let k = match br_in(&pair[0], fixture_path) {
                        Value::Int(i) => Key::Int(i),
                        Value::String(s) => Key::from_bytes(s),
                        other => Key::from_bytes(other.to_string_bytes()),
                    };
                    let val = br_in(&pair[1], fixture_path);
                    arr.insert(k, val);
                }
                return Value::Array(arr);
            }
            Value::Null
        }
        Json::Array(_) => Value::Null,
    }
}

fn br_out(v: &Value, fixture_path: &str) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => {
            if s.as_slice() == fixture_path.as_bytes() {
                json!({ "hex": hex_encode(b"__FIXTURE_HTML__") })
            } else {
                json!({ "hex": hex_encode(s) })
            }
        }
        Value::Array(arr) => {
            let pairs: Vec<Json> = arr
                .iter()
                .map(|(k, val)| {
                    let kj = match k {
                        Key::Int(i) => json!(i),
                        Key::String(s) => json!({ "hex": hex_encode(s) }),
                    };
                    json!([kj, br_out(val, fixture_path)])
                })
                .collect();
            json!({ "array": pairs })
        }
        Value::Object { .. } => Json::Null,
    }
}

fn notices_json(notices: &[DoingItWrong]) -> Json {
    Json::Array(
        notices
            .iter()
            .map(|n| json!([n.function, n.message, n.version]))
            .collect(),
    )
}

fn source_out(s: &BlockBindingsSource, fp: &str) -> Json {
    json!({
        "source": {
            "name": br_out(&Value::String(s.name.clone()), fp),
            "label": br_out(&s.label, fp),
            "uses_context": br_out(&s.uses_context, fp),
        }
    })
}

fn block_type_out(bt: &DynamicBlockType, fp: &str) -> Json {
    let prop = |name: &str| {
        bt.props
            .get(&Key::from_bytes(name.as_bytes().to_vec()))
            .cloned()
            .unwrap_or(Value::Null)
    };
    json!({
        "block_type": {
            "name": br_out(&prop("name"), fp),
            "title": br_out(&prop("title"), fp),
            "api_version": br_out(&prop("api_version"), fp),
            "category": br_out(&prop("category"), fp),
            "description": br_out(&prop("description"), fp),
            "editor_script_handles": br_out(&prop("editor_script_handles"), fp),
            "script_handles": br_out(&prop("script_handles"), fp),
            "view_script_handles": br_out(&prop("view_script_handles"), fp),
            "editor_style_handles": br_out(&prop("editor_style_handles"), fp),
            "style_handles": br_out(&prop("style_handles"), fp),
            "attributes": br_out(&Value::Array(bt.get_attributes()), fp),
            "is_dynamic": bt.is_dynamic(is_known_callable),
        }
    })
}

fn block_to_value(b: &Block) -> Value {
    let mut a = PhpArray::new();
    a.insert(
        Key::from_bytes(b"blockName".to_vec()),
        b.name
            .as_ref()
            .map_or(Value::Null, |n| Value::String(n.clone())),
    );
    a.insert(Key::from_bytes(b"attrs".to_vec()), b.attrs.clone());
    let mut inner_blocks = PhpArray::new();
    for (i, ib) in b.inner_blocks.iter().enumerate() {
        inner_blocks.insert(Key::Int(i as i64), block_to_value(ib));
    }
    a.insert(
        Key::from_bytes(b"innerBlocks".to_vec()),
        Value::Array(inner_blocks),
    );
    a.insert(
        Key::from_bytes(b"innerHTML".to_vec()),
        Value::String(b.inner_html.clone()),
    );
    let mut inner_content = PhpArray::new();
    for (i, ic) in b.inner_content.iter().enumerate() {
        inner_content.insert(
            Key::Int(i as i64),
            ic.as_ref()
                .map_or(Value::Null, |s| Value::String(s.clone())),
        );
    }
    a.insert(
        Key::from_bytes(b"innerContent".to_vec()),
        Value::Array(inner_content),
    );
    Value::Array(a)
}

fn frame_to_value(f: &Frame) -> Value {
    let mut a = PhpArray::new();
    a.insert(Key::from_bytes(b"block".to_vec()), block_to_value(&f.block));
    a.insert(
        Key::from_bytes(b"token_start".to_vec()),
        Value::Int(f.token_start as i64),
    );
    a.insert(
        Key::from_bytes(b"token_length".to_vec()),
        Value::Int(f.token_length as i64),
    );
    a.insert(
        Key::from_bytes(b"prev_offset".to_vec()),
        Value::Int(f.previous as i64),
    );
    a.insert(
        Key::from_bytes(b"leading_html_start".to_vec()),
        f.leading.map_or(Value::Null, |l| Value::Int(l as i64)),
    );
    Value::Array(a)
}

fn is_known_callable(v: &Value) -> bool {
    matches!(
        v,
        Value::String(s)
            if matches!(
                s.as_slice(),
                b"cb_key" | b"cb_const" | b"cb_render" | b"cb_empty" | b"cb_vars"
            )
    )
}

fn php_value_to_sorted_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => Json::String(String::from_utf8_lossy(s).into_owned()),
        Value::Array(arr) => {
            let mut keys: Vec<(String, &Value)> = arr
                .iter()
                .map(|(k, val)| {
                    let ks = match k {
                        Key::Int(i) => i.to_string(),
                        Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                    };
                    (ks, val)
                })
                .collect();
            keys.sort_by(|a, b| a.0.cmp(&b.0));
            let mut map = serde_json::Map::new();
            for (k, val) in keys {
                map.insert(k, php_value_to_sorted_json(val));
            }
            Json::Object(map)
        }
        Value::Object { .. } => Json::Null,
    }
}

fn invoke_render_cb(cb: &Value, attrs: &PhpArray, content: &[u8]) -> Value {
    match cb {
        Value::String(s) if s.as_slice() == b"cb_render" => {
            let obj = php_value_to_sorted_json(&Value::Array(attrs.clone()));
            let json_str = serde_json::to_string(&obj).unwrap_or_default();
            let mut out = b"R:".to_vec();
            out.extend_from_slice(json_str.as_bytes());
            out.push(b'|');
            out.extend_from_slice(content);
            Value::String(out)
        }
        Value::String(s) if s.as_slice() == b"cb_empty" => Value::String(Vec::new()),
        _ => Value::String(Vec::new()),
    }
}

fn invoke_variation_cb(cb: &Value) -> Option<Value> {
    match cb {
        Value::String(s) if s.as_slice() == b"cb_vars" => {
            let mut item = PhpArray::new();
            item.insert(
                Key::from_bytes(b"name".to_vec()),
                Value::String(b"from-cb".to_vec()),
            );
            item.insert(
                Key::from_bytes(b"title".to_vec()),
                Value::String(b"From Callback".to_vec()),
            );
            let mut list = PhpArray::new();
            list.insert(Key::Int(0), Value::Array(item));
            Some(Value::Array(list))
        }
        _ => None,
    }
}

fn run_in_action<F, R>(ctx: &mut CommentVecCtx, action: Option<&str>, f: F) -> R
where
    F: FnOnce(&mut CommentVecCtx) -> R + Send + 'static,
    R: Send + 'static,
{
    let Some(act) = action else {
        return f(ctx);
    };
    let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(f)));
    let out = std::sync::Arc::new(std::sync::Mutex::new(None));
    let slot_c = Arc::clone(&slot);
    let out_c = Arc::clone(&out);
    ctx.hooks().add(
        act,
        "wprs_br_action",
        10,
        Callback {
            function: Arc::new(move |c, _| {
                if let Some(func) = slot_c.lock().expect("lock").take() {
                    let res = func(c);
                    *out_c.lock().expect("lock") = Some(res);
                }
                Value::Null
            }),
            accepted_args: 0,
        },
    );
    wprs_hooks::do_action(ctx, act, &[]);
    ctx.hooks().remove(act, "wprs_br_action", 10);
    out.lock().expect("lock").take().expect("action ran")
}

fn run_styles(input: &Json, fp: &str) -> Json {
    let mut reg = BlockStylesRegistry::new();
    let mut res = Vec::new();
    if input["mode"].as_str() == Some("singleton") {
        res.push(Json::Bool(true));
    }
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let mut notices = Vec::new();
        let r = match op["op"].as_str().unwrap_or("") {
            "register" => Value::Bool(reg.register(
                &br_in(&op["block"], fp),
                &br_in(&op["props"], fp),
                &mut notices,
            )),
            "register_fn" => Value::Bool(register_block_style(
                &mut reg,
                &br_in(&op["block"], fp),
                &br_in(&op["props"], fp),
                &mut notices,
            )),
            "unregister" => Value::Bool(reg.unregister(
                &br_in(&op["block"], fp),
                &br_in(&op["style"], fp),
                &mut notices,
            )),
            "unregister_fn" => Value::Bool(unregister_block_style(
                &mut reg,
                &br_in(&op["block"], fp),
                &br_in(&op["style"], fp),
                &mut notices,
            )),
            "get_registered" => {
                reg.get_registered(&br_in(&op["block"], fp), &br_in(&op["style"], fp))
            }
            "get_for_block" => {
                Value::Array(reg.get_registered_styles_for_block(&br_in(&op["block"], fp)))
            }
            "get_all" => Value::Array(reg.get_all_registered()),
            "is_registered" => {
                Value::Bool(reg.is_registered(&br_in(&op["block"], fp), &br_in(&op["style"], fp)))
            }
            _ => Value::Null,
        };
        res.push(json!({ "r": br_out(&r, fp), "n": notices_json(&notices) }));
    }
    Json::Array(res)
}

fn run_pattern_cats(input: &Json, fp: &str) -> Json {
    let mut ctx = CommentVecCtx::default();
    let mut reg = BlockPatternCategoriesRegistry::new();
    let mut res = Vec::new();
    if input["mode"].as_str() == Some("singleton") {
        res.push(Json::Bool(true));
    }
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let mut notices = Vec::new();
        let action = op["action"].as_str();
        let r = match op["op"].as_str().unwrap_or("") {
            "register" => {
                let name = br_in(&op["name"], fp);
                let props = match br_in(&op["props"], fp) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                let mut owned_reg = std::mem::take(&mut reg);
                let (returned_reg, returned_notices, ok) =
                    run_in_action(&mut ctx, action, move |c| {
                        let mut n = Vec::new();
                        let ok = owned_reg.register(c, &name, &props, &mut n);
                        (owned_reg, n, ok)
                    });
                reg = returned_reg;
                notices = returned_notices;
                Value::Bool(ok)
            }
            "register_fn" => {
                let name = br_in(&op["name"], fp);
                let props = match br_in(&op["props"], fp) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                let mut owned_reg = std::mem::take(&mut reg);
                let (returned_reg, returned_notices, ok) =
                    run_in_action(&mut ctx, action, move |c| {
                        let mut n = Vec::new();
                        let ok = register_block_pattern_category(
                            &mut owned_reg,
                            c,
                            &name,
                            &props,
                            &mut n,
                        );
                        (owned_reg, n, ok)
                    });
                reg = returned_reg;
                notices = returned_notices;
                Value::Bool(ok)
            }
            "unregister" => Value::Bool(reg.unregister(&br_in(&op["name"], fp), &mut notices)),
            "unregister_fn" => Value::Bool(unregister_block_pattern_category(
                &mut reg,
                &br_in(&op["name"], fp),
                &mut notices,
            )),
            "get_registered" => reg.get_registered(&br_in(&op["name"], fp)),
            "get_all" => {
                Value::Array(reg.get_all_registered(op["outside"].as_bool().unwrap_or(false)))
            }
            "is_registered" => Value::Bool(reg.is_registered(&br_in(&op["name"], fp))),
            _ => Value::Null,
        };
        res.push(json!({ "r": br_out(&r, fp), "n": notices_json(&notices) }));
    }
    Json::Array(res)
}

fn run_patterns(input: &Json, fp: &str) -> Json {
    if input["mode"].as_str() == Some("wakeup") {
        let raw = br_in(&input["raw"], fp);
        let mut stale_entry = PhpArray::new();
        stale_entry.insert(
            Key::from_bytes(b"name".to_vec()),
            Value::String(b"stale".to_vec()),
        );
        let mut stale = PhpArray::new();
        stale.insert(
            Key::from_bytes(b"stale".to_vec()),
            Value::Array(stale_entry),
        );
        return match BlockPatternsRegistry::wakeup(&raw, stale) {
            Ok(mut reg) => {
                let mut ctx = CommentVecCtx::default();
                json!({ "ok": br_out(&Value::Array(reg.get_all_registered(&mut ctx, true)), fp) })
            }
            Err(e) => json!({ "thrown": [e.class, e.message] }),
        };
    }
    let mut ctx = CommentVecCtx::default();
    if input["hook"].as_bool().unwrap_or(false) {
        ctx.hooks().add(
            "hooked_block_types",
            "wprs_br_hook",
            10,
            Callback {
                function: Arc::new(|_, args| {
                    let first = args.first().cloned().unwrap_or(Value::Null);
                    let pos = args.get(1);
                    let anchor = args.get(2);
                    if anchor == Some(&Value::String(b"core/paragraph".to_vec()))
                        && pos == Some(&Value::String(b"after".to_vec()))
                        && let Value::Array(mut list) = first
                    {
                        let next = list.iter().count() as i64;
                        list.insert(Key::Int(next), Value::String(b"my-plugin/hooked".to_vec()));
                        return Value::Array(list);
                    }
                    first
                }),
                accepted_args: 3,
            },
        );
    }
    let mut reg = BlockPatternsRegistry::new();
    let mut res = Vec::new();
    if input["mode"].as_str() == Some("singleton") {
        res.push(Json::Bool(true));
    }
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let mut notices = Vec::new();
        let action = op["action"].as_str();
        let r = match op["op"].as_str().unwrap_or("") {
            "register" => {
                let name = br_in(&op["name"], fp);
                let props = match br_in(&op["props"], fp) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                let mut owned_reg = std::mem::take(&mut reg);
                let (returned_reg, returned_notices, ok) =
                    run_in_action(&mut ctx, action, move |c| {
                        let mut n = Vec::new();
                        let ok = owned_reg.register(c, &name, &props, &mut n);
                        (owned_reg, n, ok)
                    });
                reg = returned_reg;
                notices = returned_notices;
                Value::Bool(ok)
            }
            "register_fn" => {
                let name = br_in(&op["name"], fp);
                let props = match br_in(&op["props"], fp) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                let mut owned_reg = std::mem::take(&mut reg);
                let (returned_reg, returned_notices, ok) =
                    run_in_action(&mut ctx, action, move |c| {
                        let mut n = Vec::new();
                        let ok = register_block_pattern(&mut owned_reg, c, &name, &props, &mut n);
                        (owned_reg, n, ok)
                    });
                reg = returned_reg;
                notices = returned_notices;
                Value::Bool(ok)
            }
            "unregister" => Value::Bool(reg.unregister(&br_in(&op["name"], fp), &mut notices)),
            "unregister_fn" => Value::Bool(unregister_block_pattern(
                &mut reg,
                &br_in(&op["name"], fp),
                &mut notices,
            )),
            "get_registered" => reg.get_registered(&mut ctx, &br_in(&op["name"], fp)),
            "get_all" => Value::Array(
                reg.get_all_registered(&mut ctx, op["outside"].as_bool().unwrap_or(false)),
            ),
            "is_registered" => Value::Bool(reg.is_registered(&br_in(&op["name"], fp))),
            _ => Value::Null,
        };
        res.push(json!({ "r": br_out(&r, fp), "n": notices_json(&notices) }));
    }
    Json::Array(res)
}

fn run_bindings(input: &Json, fp: &str) -> Json {
    match input["mode"].as_str().unwrap_or("") {
        "source_wakeup" => {
            return match BlockBindingsSource::wakeup() {
                Ok(()) => json!({ "ok": true }),
                Err(e) => json!({ "thrown": [e.class, e.message] }),
            };
        }
        "registry_wakeup" => {
            let mut raw = br_in(&input["raw"], fp);
            if let Value::Array(ref mut arr) = raw {
                let keys: Vec<Key> = arr.iter().map(|(k, _)| k.clone()).collect();
                for k in keys {
                    if arr.get(&k) == Some(&Value::String(b"source_obj".to_vec())) {
                        arr.insert(
                            k,
                            Value::Object {
                                class: "WP_Block_Bindings_Source".to_string(),
                                properties: PhpArray::new(),
                            },
                        );
                    }
                }
            }
            return match BlockBindingsRegistry::wakeup(&raw) {
                Ok(()) => json!({ "ok": true }),
                Err(e) => json!({ "thrown": [e.class, e.message] }),
            };
        }
        "supported_attrs" => {
            let mut ctx = CommentVecCtx::default();
            let bt = br_in(&input["block_type"], fp);
            let filt = input["filter"].as_str().unwrap_or("none");
            if filt == "global" || filt == "both" {
                ctx.hooks().add(
                    "block_bindings_supported_attributes",
                    "f1",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                let n = a.iter().count() as i64;
                                a.insert(Key::Int(n), Value::String(b"extra-global".to_vec()));
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 2,
                    },
                );
            }
            if filt == "specific" || filt == "both" {
                let hook_name = format!(
                    "block_bindings_supported_attributes_{}",
                    String::from_utf8_lossy(&bt.to_string_bytes())
                );
                ctx.hooks().add(
                    &hook_name,
                    "f2",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                let n = a.iter().count() as i64;
                                a.insert(Key::Int(n), Value::String(b"extra-specific".to_vec()));
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let r = get_block_bindings_supported_attributes(&mut ctx, &bt);
            return br_out(&r, fp);
        }
        _ => {}
    }

    let mut ctx = CommentVecCtx::default();
    let mut reg = BlockBindingsRegistry::new();
    let mut res = Vec::new();
    if input["mode"].as_str() == Some("singleton") {
        res.push(Json::Bool(true));
    }
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let mut notices = Vec::new();
        let rj = match op["op"].as_str().unwrap_or("") {
            "register" | "register_fn" => {
                let name = br_in(&op["name"], fp).to_string_bytes();
                let props = match br_in(&op["props"], fp) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                match reg.register(&name, &props, is_known_callable, &mut notices) {
                    Some(s) => source_out(&s, fp),
                    None => Json::Bool(false),
                }
            }
            "unregister" | "unregister_fn" => {
                let name = br_in(&op["name"], fp).to_string_bytes();
                match reg.unregister(&name, &mut notices) {
                    Some(s) => source_out(&s, fp),
                    None => Json::Bool(false),
                }
            }
            "get_registered" | "get_fn" => {
                let name = br_in(&op["name"], fp).to_string_bytes();
                match reg.get_registered(&name) {
                    Some(s) => source_out(s, fp),
                    None => Json::Null,
                }
            }
            "has_in_all_fn" => {
                let name = br_in(&op["name"], fp).to_string_bytes();
                Json::Bool(reg.get_all_registered().iter().any(|(k, _)| *k == name))
            }
            "get_all" => {
                let pairs: Vec<Json> = reg
                    .get_all_registered()
                    .iter()
                    .map(|(k, s)| json!([{ "hex": hex_encode(k) }, source_out(s, fp)]))
                    .collect();
                json!({ "array": pairs })
            }
            "is_registered" => {
                let name = match br_in(&op["name"], fp) {
                    Value::Null => None,
                    other => Some(other.to_string_bytes()),
                };
                Json::Bool(reg.is_registered_bytes(name.as_deref()))
            }
            "get_value" => {
                let name = br_in(&op["name"], fp).to_string_bytes();
                if let Some(src) = reg.get_registered(&name).cloned() {
                    let sargs = match br_in(&op["args"], fp) {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    let blk = br_in(&op["block"], fp);
                    let attr = br_in(&op["attr"], fp).to_string_bytes();
                    let use_filter = op["filter"].as_bool().unwrap_or(false);
                    if use_filter {
                        ctx.hooks().add(
                            "block_bindings_source_value",
                            "f_val",
                            10,
                            Callback {
                                function: Arc::new(|_, args| {
                                    let val =
                                        args.first().map_or_else(Vec::new, Value::to_string_bytes);
                                    let nm =
                                        args.get(1).map_or_else(Vec::new, Value::to_string_bytes);
                                    let at =
                                        args.get(4).map_or_else(Vec::new, Value::to_string_bytes);
                                    let mut out = b"F[".to_vec();
                                    out.extend(val);
                                    out.push(b'|');
                                    out.extend(nm);
                                    out.push(b'|');
                                    out.extend(at);
                                    out.push(b']');
                                    Value::String(out)
                                }),
                                accepted_args: 5,
                            },
                        );
                    }
                    let val =
                        src.get_value(&mut ctx, &sargs, &blk, &attr, |cb, sa, b, a| match cb {
                            Value::String(s) if s.as_slice() == b"cb_key" => {
                                let k = sa
                                    .get(&Key::from_bytes(b"key".to_vec()))
                                    .map_or_else(Vec::new, Value::to_string_bytes);
                                let mut out = b"key:".to_vec();
                                out.extend(k);
                                out.extend_from_slice(b"|attr:");
                                out.extend_from_slice(a);
                                out.extend_from_slice(b"|blk:");
                                out.extend(b.to_string_bytes());
                                Value::String(out)
                            }
                            Value::String(s) if s.as_slice() == b"cb_const" => {
                                Value::String(b"const-val".to_vec())
                            }
                            _ => Value::Null,
                        });
                    if use_filter {
                        ctx.hooks()
                            .remove("block_bindings_source_value", "f_val", 10);
                    }
                    br_out(&val, fp)
                } else {
                    Json::Null
                }
            }
            _ => Json::Null,
        };
        res.push(json!({ "r": rj, "n": notices_json(&notices) }));
    }
    Json::Array(res)
}

fn run_editor_ctx(input: &Json, fp: &str) -> Json {
    let settings = match br_in(&input["settings"], fp) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let ec = BlockEditorContext::new(&settings);
    let mut out = PhpArray::new();
    out.insert(Key::from_bytes(b"name".to_vec()), ec.name);
    out.insert(Key::from_bytes(b"post".to_vec()), ec.post);
    br_out(&Value::Array(out), fp)
}

fn run_parser_parts(input: &Json, fp: &str) -> Json {
    match input["kind"].as_str().unwrap_or("") {
        "block_frame" => {
            let name = match br_in(&input["name"], fp) {
                Value::Null => None,
                other => Some(other.to_string_bytes()),
            };
            let attrs = br_in(&input["attrs"], fp);
            let inner_html = br_in(&input["inner_html"], fp).to_string_bytes();
            let b = Block::from_parts(
                name,
                attrs,
                Vec::new(),
                inner_html.clone(),
                vec![Some(inner_html)],
            );
            let f = Frame::new(
                b.clone(),
                input["token_start"].as_u64().unwrap_or(0) as usize,
                input["token_length"].as_u64().unwrap_or(0) as usize,
                input["prev_offset"].as_u64().map(|v| v as usize),
                input["leading_html_start"].as_u64().map(|v| v as usize),
            );
            json!({
                "block": br_out(&block_to_value(&b), fp),
                "frame": br_out(&frame_to_value(&f), fp),
            })
        }
        "freeform" => {
            let doc = br_in(&input["doc"], fp).to_string_bytes();
            let mut p = Parser::new(&doc);
            p.set_offset(input["offset"].as_u64().unwrap_or(0) as usize);
            let direct = p.freeform(&doc);
            p.add_freeform_len(input["length"].as_i64());
            let mut out_arr = PhpArray::new();
            for (i, b) in p.output().iter().enumerate() {
                out_arr.insert(Key::Int(i as i64), block_to_value(b));
            }
            json!({
                "direct": br_out(&block_to_value(&direct), fp),
                "output": br_out(&Value::Array(out_arr), fp),
            })
        }
        _ => {
            let doc = br_in(&input["doc"], fp).to_string_bytes();
            let mut p = Parser::new(&doc);
            let t_start = input["t_start"].as_u64().unwrap_or(0) as usize;
            let t_len = input["t_len"].as_u64().unwrap_or(0) as usize;
            let leading = input["leading"].as_u64().map(|v| v as usize);
            let parent_blk = Block::from_parts(
                Some(br_in(&input["parent_name"], fp).to_string_bytes()),
                Value::Array(PhpArray::new()),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            );
            p.push_frame(Frame::new(
                parent_blk,
                t_start,
                t_len,
                Some(t_start + t_len),
                leading,
            ));
            let child_blk = Block::from_parts(
                Some(br_in(&input["child_name"], fp).to_string_bytes()),
                Value::Array(PhpArray::new()),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            );
            p.add_inner_block(
                child_blk,
                input["child_start"].as_u64().unwrap_or(0) as usize,
                input["child_len"].as_u64().unwrap_or(0) as usize,
                input["last_off"].as_u64().map(|v| v as usize),
            );
            let mut after_inner = PhpArray::new();
            for (i, f) in p.stack().iter().enumerate() {
                after_inner.insert(Key::Int(i as i64), frame_to_value(f));
            }
            p.add_block_from_stack(input["end_off"].as_u64().map(|v| v as usize));
            let mut out_arr = PhpArray::new();
            for (i, b) in p.output().iter().enumerate() {
                out_arr.insert(Key::Int(i as i64), block_to_value(b));
            }
            json!({
                "after_inner": br_out(&Value::Array(after_inner), fp),
                "output": br_out(&Value::Array(out_arr), fp),
            })
        }
    }
}

fn run_block_type(input: &Json, fp: &str) -> Json {
    match input["mode"].as_str().unwrap_or("") {
        "wakeup" => {
            let mut raw = br_in(&input["raw"], fp);
            if let Value::Array(ref mut arr) = raw {
                let keys: Vec<Key> = arr.iter().map(|(k, _)| k.clone()).collect();
                for k in keys {
                    if arr.get(&k) == Some(&Value::String(b"bt_obj".to_vec())) {
                        arr.insert(
                            k,
                            Value::Object {
                                class: "WP_Block_Type".to_string(),
                                properties: PhpArray::new(),
                            },
                        );
                    }
                }
            }
            return match DynamicBlockTypeRegistry::wakeup(&raw) {
                Ok(()) => json!({ "ok": true }),
                Err(e) => json!({ "thrown": [e.class, e.message] }),
            };
        }
        "block_type" => {
            let mut ctx = CommentVecCtx::default();
            if input["filter_args"].as_bool().unwrap_or(false) {
                ctx.hooks().add(
                    "register_block_type_args",
                    "fa",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                let nm = args.get(1).map_or_else(Vec::new, Value::to_string_bytes);
                                let mut desc = b"filtered:".to_vec();
                                desc.extend(nm);
                                a.insert(
                                    Key::from_bytes(b"description".to_vec()),
                                    Value::String(desc),
                                );
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 2,
                    },
                );
            }
            if input["filter_vars"].as_bool().unwrap_or(false) {
                ctx.hooks().add(
                    "get_block_type_variations",
                    "fv",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                let nm = args.get(1).map_or_else(Vec::new, Value::to_string_bytes);
                                let mut item = PhpArray::new();
                                item.insert(
                                    Key::from_bytes(b"name".to_vec()),
                                    Value::String(b"v-filt".to_vec()),
                                );
                                item.insert(Key::from_bytes(b"for".to_vec()), Value::String(nm));
                                let n = a.iter().count() as i64;
                                a.insert(Key::Int(n), Value::Array(item));
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 2,
                    },
                );
            }
            if input["filter_ctx"].as_bool().unwrap_or(false) {
                ctx.hooks().add(
                    "get_block_type_uses_context",
                    "fc",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                let nm = args.get(1).map_or_else(Vec::new, Value::to_string_bytes);
                                let mut entry = b"ctx:".to_vec();
                                entry.extend(nm);
                                let n = a.iter().count() as i64;
                                a.insert(Key::Int(n), Value::String(entry));
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 2,
                    },
                );
            }
            let mut notices = Vec::new();
            let mut bt = DynamicBlockType::new(
                &mut ctx,
                br_in(&input["name"], fp),
                &br_in(&input["args"], fp),
                &mut notices,
            );
            let mut res =
                vec![json!({ "init": block_type_out(&bt, fp), "n": notices_json(&notices) })];
            for op in input["ops"].as_array().cloned().unwrap_or_default() {
                let mut notices = Vec::new();
                let prop = op["prop"].as_str().unwrap_or("");
                let rj = match op["op"].as_str().unwrap_or("") {
                    "get" => br_out(&bt.get_property(&mut ctx, prop, invoke_variation_cb), fp),
                    "isset" => Json::Bool(bt.isset_property(prop)),
                    "set" => {
                        bt.set_property(prop, br_in(&op["val"], fp), &mut notices);
                        Json::Null
                    }
                    "is_dynamic" => Json::Bool(bt.is_dynamic(is_known_callable)),
                    "get_attributes" => br_out(&Value::Array(bt.get_attributes()), fp),
                    "get_variations" => {
                        br_out(&bt.get_variations(&mut ctx, invoke_variation_cb), fp)
                    }
                    "get_uses_context" => br_out(&bt.get_uses_context(&mut ctx), fp),
                    "render" => {
                        let attrs = match br_in(&op["attrs"], fp) {
                            Value::Array(a) => a,
                            _ => PhpArray::new(),
                        };
                        let content = br_in(&op["content"], fp).to_string_bytes();
                        let mut vctx = CommentVecCtx::default();
                        let rendered = bt.render(
                            &attrs,
                            &content,
                            is_known_callable,
                            |val, schema, param| match schema {
                                Value::Array(s) => {
                                    rest_validate_value_from_schema(&mut vctx, val, s, param)
                                        .is_ok()
                                }
                                _ => true,
                            },
                            invoke_render_cb,
                        );
                        br_out(&Value::String(rendered), fp)
                    }
                    "set_props" => {
                        bt.set_props(&mut ctx, &br_in(&op["args"], fp), &mut notices);
                        block_type_out(&bt, fp)
                    }
                    _ => Json::Null,
                };
                res.push(json!({ "r": rj, "n": notices_json(&notices) }));
            }
            return Json::Array(res);
        }
        _ => {}
    }

    let mut ctx = CommentVecCtx::default();
    let mut reg = DynamicBlockTypeRegistry::new();
    let mut res = Vec::new();
    if input["mode"].as_str() == Some("singleton") {
        res.push(Json::Bool(true));
    }
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let mut notices = Vec::new();
        let rj = match op["op"].as_str().unwrap_or("") {
            "register" => match reg.register(
                &mut ctx,
                Err(br_in(&op["name"], fp)),
                &br_in(&op["args"], fp),
                &mut notices,
            ) {
                Some(bt) => block_type_out(&bt, fp),
                None => Json::Bool(false),
            },
            "register_fn" => match register_block_type(
                &mut reg,
                &mut ctx,
                Err(br_in(&op["name"], fp)),
                &br_in(&op["args"], fp),
                &mut notices,
            ) {
                Some(bt) => block_type_out(&bt, fp),
                None => Json::Bool(false),
            },
            "register_obj" => {
                let mut args = PhpArray::new();
                args.insert(Key::from_bytes(b"title".to_vec()), br_in(&op["title"], fp));
                let bt = DynamicBlockType::new(
                    &mut ctx,
                    br_in(&op["name"], fp),
                    &Value::Array(args),
                    &mut notices,
                );
                match reg.register(
                    &mut ctx,
                    Ok(bt),
                    &Value::Array(PhpArray::new()),
                    &mut notices,
                ) {
                    Some(bt) => block_type_out(&bt, fp),
                    None => Json::Bool(false),
                }
            }
            "unregister" => match reg.unregister(Err(&br_in(&op["name"], fp)), &mut notices) {
                Some(bt) => block_type_out(&bt, fp),
                None => Json::Bool(false),
            },
            "unregister_fn" => {
                match unregister_block_type(&mut reg, Err(&br_in(&op["name"], fp)), &mut notices) {
                    Some(bt) => block_type_out(&bt, fp),
                    None => Json::Bool(false),
                }
            }
            "unregister_obj" => {
                let bt = DynamicBlockType::new(
                    &mut ctx,
                    br_in(&op["name"], fp),
                    &Value::Array(PhpArray::new()),
                    &mut notices,
                );
                match reg.unregister(Ok(&bt), &mut notices) {
                    Some(bt) => block_type_out(&bt, fp),
                    None => Json::Bool(false),
                }
            }
            "get_registered" => match reg.get_registered(&br_in(&op["name"], fp)) {
                Some(bt) => block_type_out(bt, fp),
                None => Json::Null,
            },
            "get_all" => {
                let pairs: Vec<Json> = reg
                    .get_all_registered()
                    .iter()
                    .map(|(k, bt)| json!([{ "hex": hex_encode(k) }, block_type_out(bt, fp)]))
                    .collect();
                json!({ "array": pairs })
            }
            "is_registered" => Json::Bool(reg.is_registered(&br_in(&op["name"], fp))),
            _ => Json::Null,
        };
        res.push(json!({ "r": rj, "n": notices_json(&notices) }));
    }
    Json::Array(res)
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let fp = fixture_html_path();
    Ok(match function {
        "WP_Block_Styles_Registry::register" => run_styles(input, &fp),
        "WP_Block_Pattern_Categories_Registry::register" => run_pattern_cats(input, &fp),
        "WP_Block_Patterns_Registry::register" => run_patterns(input, &fp),
        "WP_Block_Bindings_Registry::register" => run_bindings(input, &fp),
        "WP_Block_Editor_Context::__construct" => run_editor_ctx(input, &fp),
        "WP_Block_Parser::freeform" => run_parser_parts(input, &fp),
        "WP_Block_Type_Registry::register" => run_block_type(input, &fp),
        other => return Err(format!("unknown block registries vector: {other}").into()),
    })
}
