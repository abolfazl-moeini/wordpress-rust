//! Development-only JSON transport for WP_Block_Metadata_Registry, WP_Block_Supports,
//! WP_Block_List, WP_Block, remaining HTML API methods, and Walker_Nav_Menu +
//! nav-menu-template helpers.

use crate::comment_api_vectors::CommentVecCtx;
use crate::nav_menu_walker::{
    WalkerNavMenu, nav_menu_item_id_use_once, wp_nav_menu_remove_menu_item_has_children_class,
};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_blocks::block_objects::{
    BlockInstance, BlockList, BlockListItem, BlockMetadataRegistry, BlockSupports,
    excerpt_render_inner_blocks, wp_normalize_remote_block_pattern,
    wp_register_block_metadata_collection,
};
use wprs_blocks::registries::{
    BlockBindingsRegistry, DoingItWrong, DynamicBlockType, DynamicBlockTypeRegistry,
};
use wprs_formatting::kses::kses_post;
use wprs_hooks::{Callback, HookContext};
use wprs_html::processor::{OpenElements, Token};
use wprs_html::tag_processor::{
    AttributeValue, HtmlAttributeToken, HtmlTextReplacement, TagProcessor,
};
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::schema::rest_validate_value_from_schema;

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect()
}

pub(crate) fn bo_in(v: &Json) -> Value {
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
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Object(map) => {
            if let Some(h) = map.get("hex").and_then(Json::as_str) {
                return Value::String(hex_decode(h));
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
                    let k = match bo_in(&pair[0]) {
                        Value::Int(i) => Key::Int(i),
                        Value::String(s) => Key::from_bytes(s),
                        other => Key::from_bytes(other.to_string_bytes()),
                    };
                    arr.insert(k, bo_in(&pair[1]));
                }
                return Value::Array(arr);
            }
            Value::Null
        }
        Json::Array(_) => Value::Null,
    }
}

pub(crate) fn bo_out(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => json!({ "hex": hex_encode(s) }),
        Value::Array(arr) => {
            let pairs: Vec<Json> = arr
                .iter()
                .map(|(k, val)| {
                    let kj = match k {
                        Key::Int(i) => json!(i),
                        Key::String(s) => json!({ "hex": hex_encode(s) }),
                    };
                    json!([kj, bo_out(val)])
                })
                .collect();
            json!({ "array": pairs })
        }
        Value::Object { .. } => Json::Null,
    }
}

fn wp_block_out(b: &BlockInstance) -> Json {
    let inner_count = b.inner_blocks.as_ref().map_or(0, BlockList::count);
    json!({
        "wp_block": {
            "name": bo_out(&b.name),
            "context": bo_out(&Value::Array(b.context.clone())),
            "inner_html": bo_out(&Value::String(b.inner_html.clone())),
            "inner_content": bo_out(&Value::Array(b.inner_content.clone())),
            "inner_count": inner_count,
        }
    })
}

fn notices_json(notices: &[DoingItWrong], scrub: impl Fn(&str) -> String) -> Json {
    Json::Array(
        notices
            .iter()
            .map(|n| json!([n.function, scrub(&n.message), n.version]))
            .collect(),
    )
}

fn fixture_manifest_paths() -> (String, String) {
    let manifest = std::env::temp_dir().join("wprs-block-manifest.php");
    let _ = std::fs::write(
        &manifest,
        b"<?php return ['alpha' => ['name' => 'my/alpha', 'title' => 'Alpha'], 'beta' => ['name' => 'my/beta', 'title' => 'Beta']];\n",
    );
    let missing = std::env::temp_dir().join("wprs-block-manifest-does-not-exist.php");
    let _ = std::fs::remove_file(&missing);
    (
        manifest.to_string_lossy().into_owned(),
        missing.to_string_lossy().into_owned(),
    )
}

fn fixture_manifest_data() -> PhpArray {
    let mut alpha = PhpArray::new();
    alpha.insert(key("name"), Value::String(b"my/alpha".to_vec()));
    alpha.insert(key("title"), Value::String(b"Alpha".to_vec()));
    let mut beta = PhpArray::new();
    beta.insert(key("name"), Value::String(b"my/beta".to_vec()));
    beta.insert(key("title"), Value::String(b"Beta".to_vec()));
    let mut out = PhpArray::new();
    out.insert(key("alpha"), Value::Array(alpha));
    out.insert(key("beta"), Value::Array(beta));
    out
}

fn run_metadata(input: &Json) -> Json {
    match input["mode"].as_str().unwrap_or("") {
        "identifier" => {
            let p = String::from_utf8_lossy(&bo_in(&input["path"]).to_string_bytes()).into_owned();
            bo_out(&Value::String(
                BlockMetadataRegistry::default_identifier_callback(&p).into_bytes(),
            ))
        }
        "valid_path" => {
            let p = String::from_utf8_lossy(&bo_in(&input["path"]).to_string_bytes()).into_owned();
            let roots: Vec<String> = input["roots"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|r| String::from_utf8_lossy(&bo_in(r).to_string_bytes()).into_owned())
                .collect();
            Json::Bool(BlockMetadataRegistry::is_valid_collection_path(&p, &roots))
        }
        _ => {
            let (manifest_path, missing_path) = fixture_manifest_paths();
            let expand = |s: &str| {
                s.replace("__PLUGINS__", "/wprs/wp-content/plugins")
                    .replace("__MUPLUGINS__", "/wprs/wp-content/mu-plugins")
                    .replace("__THEMES__", "/wprs/wp-content/themes")
                    .replace("__CONTENT__", "/wprs/wp-content")
                    .replace("__WPINC__", "/wprs/wp-includes")
                    .replace("__MANIFEST__", &manifest_path)
                    .replace("__MISSING_MANIFEST__", &missing_path)
            };
            let scrub = |s: &str| {
                s.replace("/wprs/wp-content/plugins", "__PLUGINS__")
                    .replace("/wprs/wp-content/mu-plugins", "__MUPLUGINS__")
                    .replace("/wprs/wp-content/themes", "__THEMES__")
                    .replace("/wprs/wp-content", "__CONTENT__")
                    .replace("/wprs/wp-includes", "__WPINC__")
            };
            let mut reg = BlockMetadataRegistry::new();
            let default_roots = reg.get_default_collection_roots(
                "/wprs/wp-includes",
                "/wprs/wp-content",
                "/wprs/wp-content/mu-plugins",
                "/wprs/wp-content/plugins",
                &["/themes".to_string()],
            );
            let mut ctx = CommentVecCtx::default();
            if input["filter_roots"].as_bool().unwrap_or(false) {
                ctx.hooks().add(
                    "wp_allowed_block_metadata_collection_roots",
                    "fr",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                let n = a.iter().count() as i64;
                                a.insert(
                                    Key::Int(n),
                                    Value::String(b"/wprs/wp-content/plugins/p2".to_vec()),
                                );
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let mut res = Vec::new();
            for op in input["ops"].as_array().cloned().unwrap_or_default() {
                let mut notices = Vec::new();
                let r = match op["op"].as_str().unwrap_or("") {
                    "register" => {
                        let p = expand(op["path"].as_str().unwrap_or(""));
                        let m = expand(op["manifest"].as_str().unwrap_or(""));
                        Value::Bool(reg.register_collection(
                            &mut ctx,
                            &p,
                            &m,
                            &default_roots,
                            &mut notices,
                        ))
                    }
                    "register_fn" => {
                        let p = expand(op["path"].as_str().unwrap_or(""));
                        let m = expand(op["manifest"].as_str().unwrap_or(""));
                        wp_register_block_metadata_collection(
                            &mut reg,
                            &mut ctx,
                            &p,
                            &m,
                            &default_roots,
                            &mut notices,
                        );
                        Value::Null
                    }
                    "get" => {
                        let t = expand(op["target"].as_str().unwrap_or(""));
                        reg.get_metadata(&t, |_| fixture_manifest_data())
                    }
                    "has" => {
                        let t = expand(op["target"].as_str().unwrap_or(""));
                        Value::Bool(reg.has_metadata(&t, |_| fixture_manifest_data()))
                    }
                    "files" => {
                        let p = expand(op["path"].as_str().unwrap_or(""));
                        let files = reg.get_collection_block_metadata_files(
                            &p,
                            |_| fixture_manifest_data(),
                            &mut notices,
                        );
                        let mut arr = PhpArray::new();
                        for (i, f) in files.into_iter().enumerate() {
                            arr.insert(Key::Int(i as i64), Value::String(scrub(&f).into_bytes()));
                        }
                        Value::Array(arr)
                    }
                    _ => Value::Null,
                };
                res.push(json!({ "r": bo_out(&r), "n": notices_json(&notices, scrub) }));
            }
            Json::Array(res)
        }
    }
}

fn validate_schema_val(val: &Value, schema: &Value, param: &[u8]) -> bool {
    let Value::Array(s) = schema else {
        return true;
    };
    let mut vctx = CommentVecCtx::default();
    rest_validate_value_from_schema(&mut vctx, val, s, param).is_ok()
}

fn run_supports(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    let mut sup = BlockSupports::new();
    for s in input["supports"].as_array().cloned().unwrap_or_default() {
        let mut cfg = PhpArray::new();
        if let Some(ra) = s["register_attr"].as_str() {
            cfg.insert(
                key("register_attribute"),
                Value::String(ra.as_bytes().to_vec()),
            );
        }
        if let Some(ap) = s["apply"].as_str() {
            cfg.insert(key("apply"), Value::String(ap.as_bytes().to_vec()));
        }
        sup.register(s["name"].as_str().unwrap_or("").as_bytes(), &cfg);
    }
    let mut notices = Vec::new();
    let mut bts = Vec::new();
    for bt in input["block_types"].as_array().cloned().unwrap_or_default() {
        let mut args = PhpArray::new();
        args.insert(key("supports"), bo_in(&bt["supports"]));
        if !bt["attributes"].is_null() {
            args.insert(key("attributes"), bo_in(&bt["attributes"]));
        }
        let name = bt["name"].as_str().unwrap_or("");
        bts.push(DynamicBlockType::new(
            &mut ctx,
            Value::String(name.as_bytes().to_vec()),
            &Value::Array(args),
            &mut notices,
        ));
    }
    sup.init(&mut bts, |cb, bt| {
        let supports_flag = |flag: &str| {
            matches!(
                bt.props.get(&key("supports")),
                Some(Value::Array(s)) if s.get(&key(flag)).is_some_and(Value::to_bool)
            )
        };
        let insert_attr = |bt: &mut DynamicBlockType, attr_name: &str| {
            if let Some(Value::Array(attrs)) = bt.props.get_mut(&key("attributes")) {
                let mut schema = PhpArray::new();
                schema.insert(key("type"), Value::String(b"string".to_vec()));
                attrs.insert(key(attr_name), Value::Array(schema));
            }
        };
        match cb {
            Value::String(s) if s.as_slice() == b"reg_color" && supports_flag("color") => {
                insert_attr(bt, "styleColor");
            }
            Value::String(s) if s.as_slice() == b"reg_spacing" && supports_flag("spacing") => {
                insert_attr(bt, "styleSpacing");
            }
            _ => {}
        }
    });

    let mut reg = DynamicBlockTypeRegistry::new();
    let mut after_init = PhpArray::new();
    for bt in bts {
        let nm = bt.name().to_string_bytes();
        after_init.insert(Key::from_bytes(nm), Value::Array(bt.get_attributes()));
        reg.register(
            &mut ctx,
            Ok(bt),
            &Value::Array(PhpArray::new()),
            &mut notices,
        );
    }

    let mut applied = PhpArray::new();
    for (i, rb) in input["render_blocks"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        let btr = match bo_in(rb) {
            Value::Array(a) => Some(a),
            _ => None,
        };
        let out =
            sup.apply_block_supports(btr.as_ref(), &reg, validate_schema_val, |cb, bt, attrs| {
                let supports_flag = |flag: &str| {
                    matches!(
                        bt.props.get(&key("supports")),
                        Some(Value::Array(s)) if s.get(&key(flag)).is_some_and(Value::to_bool)
                    )
                };
                let mut m = PhpArray::new();
                match cb {
                    Value::String(s) if s.as_slice() == b"apply_color" => {
                        if supports_flag("color") {
                            let tone = attrs
                                .get(&key("tone"))
                                .filter(|v| **v != Value::Null)
                                .map_or_else(|| b"none".to_vec(), Value::to_string_bytes);
                            let mut cls = b"has-color-".to_vec();
                            cls.extend(tone);
                            m.insert(key("class"), Value::String(cls));
                            m.insert(key("style"), Value::String(b"color:red;".to_vec()));
                        }
                    }
                    Value::String(s) if s.as_slice() == b"apply_spacing" => {
                        if supports_flag("spacing") {
                            m.insert(key("class"), Value::String(b"has-spacing".to_vec()));
                            m.insert(key("style"), Value::String(b"margin:4px;".to_vec()));
                        }
                    }
                    Value::String(s) if s.as_slice() == b"apply_align" => {
                        if supports_flag("align") {
                            m.insert(key("class"), Value::String(b"alignwide".to_vec()));
                        }
                    }
                    Value::String(s) if s.as_slice() == b"apply_mixed_scalars" => {
                        m.insert(key("class"), Value::Int(42));
                        m.insert(key("flag"), Value::Bool(true));
                        m.insert(key("empty"), Value::String(Vec::new()));
                        let mut x = PhpArray::new();
                        x.insert(Key::Int(0), Value::String(b"x".to_vec()));
                        m.insert(key("arr"), Value::Array(x));
                        m.insert(key("data-n"), Value::Int(0));
                    }
                    _ => {}
                }
                Value::Array(m)
            });
        applied.insert(Key::Int(i as i64), Value::Array(out));
    }

    json!({
        "same": true,
        "attrs": bo_out(&Value::Array(after_init)),
        "applied": bo_out(&Value::Array(applied)),
    })
}

fn run_block_list(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    let mut reg = DynamicBlockTypeRegistry::new();
    let mut notices = Vec::new();
    {
        let mut uc = PhpArray::new();
        uc.insert(Key::Int(0), Value::String(b"postId".to_vec()));
        let mut x_schema = PhpArray::new();
        x_schema.insert(key("type"), Value::String(b"integer".to_vec()));
        x_schema.insert(key("default"), Value::Int(0));
        let mut attrs = PhpArray::new();
        attrs.insert(key("x"), Value::Array(x_schema));
        let mut a = PhpArray::new();
        a.insert(key("uses_context"), Value::Array(uc));
        a.insert(key("attributes"), Value::Array(attrs));
        reg.register(
            &mut ctx,
            Err(Value::String(b"my/a".to_vec())),
            &Value::Array(a),
            &mut notices,
        );
    }
    {
        let mut uc = PhpArray::new();
        uc.insert(Key::Int(0), Value::String(b"postType".to_vec()));
        let mut a = PhpArray::new();
        a.insert(key("uses_context"), Value::Array(uc));
        reg.register(
            &mut ctx,
            Err(Value::String(b"my/b".to_vec())),
            &Value::Array(a),
            &mut notices,
        );
    }
    reg.register(
        &mut ctx,
        Err(Value::String(b"my/c".to_vec())),
        &Value::Array(PhpArray::new()),
        &mut notices,
    );

    let init_blocks = match bo_in(&input["blocks"]) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let init_ctx = match bo_in(&input["context"]) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let mut list = BlockList::new(&init_blocks, init_ctx);
    let mut res = Vec::new();
    let key_to_json = |k: Option<Key>| match k {
        None => Json::Null,
        Some(Key::Int(i)) => json!(i),
        Some(Key::String(s)) => json!({ "hex": hex_encode(&s) }),
    };
    let item_to_json = |item: Option<BlockListItem>| match item {
        Some(BlockListItem::Instantiated(b)) => wp_block_out(&b),
        Some(BlockListItem::Other(v)) => bo_out(&v),
        _ => Json::Null,
    };

    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let r = match op["op"].as_str().unwrap_or("") {
            "count" => json!(list.count()),
            "exists" => {
                let k = Key::Int(op["offset"].as_i64().unwrap_or(0));
                Json::Bool(list.offset_exists(&k))
            }
            "get" => {
                let k = Key::Int(op["offset"].as_i64().unwrap_or(0));
                if list.offset_exists(&k) {
                    item_to_json(list.offset_get(&mut ctx, &k, &reg, &mut validate_schema_val))
                } else {
                    Json::Null
                }
            }
            "set" => {
                let offset = op["offset"].as_i64().map(Key::Int);
                let val = match bo_in(&op["val"]) {
                    Value::Array(a) => BlockListItem::Parsed(a),
                    other => BlockListItem::Other(other),
                };
                list.offset_set(offset, val);
                json!(list.count())
            }
            "unset" => {
                let k = Key::Int(op["offset"].as_i64().unwrap_or(0));
                list.offset_unset(&k);
                json!(list.count())
            }
            "rewind" => {
                list.rewind();
                key_to_json(list.key())
            }
            "key" => key_to_json(list.key()),
            "valid" => Json::Bool(list.valid()),
            "current" => {
                if list.valid() {
                    item_to_json(list.current(&mut ctx, &reg, &mut validate_schema_val))
                } else {
                    Json::Null
                }
            }
            "next" => {
                list.next_item();
                key_to_json(list.key())
            }
            "iterate" => {
                let mut pairs = Vec::new();
                list.rewind();
                let mut idx = 0i64;
                while list.valid() {
                    let k = key_to_json(list.key());
                    let v = item_to_json(list.current(&mut ctx, &reg, &mut validate_schema_val));
                    pairs.push(json!([idx, { "array": [[0, k], [1, v]] }]));
                    idx += 1;
                    list.next_item();
                }
                json!({ "array": pairs })
            }
            _ => Json::Null,
        };
        res.push(r);
    }
    Json::Array(res)
}

fn run_wp_block(input: &Json) -> Json {
    match input["mode"].as_str().unwrap_or("") {
        "normalize_pattern" => bo_out(&Value::Array(wp_normalize_remote_block_pattern(&bo_in(
            &input["pattern"],
        )))),
        "excerpt_inner" => {
            let parsed = match bo_in(&input["parsed"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let allowed: Vec<Vec<u8>> = match bo_in(&input["allowed"]) {
                Value::Array(a) => a.iter().map(|(_, v)| v.to_string_bytes()).collect(),
                _ => Vec::new(),
            };
            let out = excerpt_render_inner_blocks(&parsed, &allowed, &mut |blk| {
                // In WP 7.1.4, render_block on static core blocks concatenates innerContent
                // and applies core's built-in `render_block_core/paragraph` class filter.
                let mut s = Vec::new();
                if let Some(Value::Array(ic)) = blk.get(&key("innerContent")) {
                    for (_, chunk) in ic.iter() {
                        if let Value::String(b) = chunk {
                            s.extend_from_slice(b);
                        }
                    }
                }
                if !s.is_empty()
                    && blk
                        .get(&key("blockName"))
                        .is_some_and(|v| v.to_string_bytes() == b"core/paragraph")
                {
                    let mut tp = TagProcessor::new(s);
                    let q = wprs_html::tag_processor::Query {
                        tag_name: Some(b"p".to_vec()),
                        ..wprs_html::tag_processor::Query::default()
                    };
                    if tp.next_tag(Some(&q)) {
                        tp.add_class(b"wp-block-paragraph");
                    }
                    return tp.get_updated_html();
                }
                s
            });
            bo_out(&Value::String(out))
        }
        "replace_html" => {
            let mut ctx = CommentVecCtx::default();
            let mut reg = DynamicBlockTypeRegistry::new();
            let mut notices = Vec::new();
            let attr_name =
                String::from_utf8_lossy(&bo_in(&input["attr_name"]).to_string_bytes()).into_owned();
            let mut attrs_schema = PhpArray::new();
            if attr_name != "missing_attr" {
                let mut def = PhpArray::new();
                def.insert(key("source"), bo_in(&input["source_kind"]));
                def.insert(key("selector"), bo_in(&input["selector"]));
                if !input["attr_attr"].is_null() {
                    def.insert(key("attribute"), bo_in(&input["attr_attr"]));
                }
                attrs_schema.insert(key(&attr_name), Value::Array(def));
            }
            let mut bt_args = PhpArray::new();
            bt_args.insert(key("attributes"), Value::Array(attrs_schema));
            reg.register(
                &mut ctx,
                Err(Value::String(b"my/test".to_vec())),
                &Value::Array(bt_args),
                &mut notices,
            );
            let mut parsed = PhpArray::new();
            parsed.insert(key("blockName"), Value::String(b"my/test".to_vec()));
            parsed.insert(key("attrs"), Value::Array(PhpArray::new()));
            parsed.insert(key("innerBlocks"), Value::Array(PhpArray::new()));
            parsed.insert(key("innerHTML"), Value::String(Vec::new()));
            parsed.insert(key("innerContent"), Value::Array(PhpArray::new()));
            let blk = BlockInstance::new(
                &mut ctx,
                parsed,
                PhpArray::new(),
                &reg,
                &mut validate_schema_val,
            );
            let html = bo_in(&input["html"]).to_string_bytes();
            let val = bo_in(&input["val"]);
            let offsets: Vec<usize> = input["offsets"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(|v| v.as_u64().map(|n| n as usize))
                .collect();
            let out = blk.replace_html(&html, &attr_name, &val, &offsets, |raw| {
                kses_post(&mut ctx, raw).unwrap_or_else(|_| raw.to_vec())
            });
            bo_out(&Value::String(out))
        }
        _ => {
            let mut ctx = CommentVecCtx::default();
            let mut reg = DynamicBlockTypeRegistry::new();
            let mut notices = Vec::new();
            let make_int_schema = |default_n: i64| {
                let mut s = PhpArray::new();
                s.insert(key("type"), Value::String(b"integer".to_vec()));
                s.insert(key("default"), Value::Int(default_n));
                Value::Array(s)
            };
            {
                let mut uc = PhpArray::new();
                uc.insert(Key::Int(0), Value::String(b"postType".to_vec()));
                let mut attrs = PhpArray::new();
                attrs.insert(key("count"), make_int_schema(5));
                let mut a = PhpArray::new();
                a.insert(key("uses_context"), Value::Array(uc));
                a.insert(key("attributes"), Value::Array(attrs));
                reg.register(
                    &mut ctx,
                    Err(Value::String(b"core/paragraph".to_vec())),
                    &Value::Array(a),
                    &mut notices,
                );
            }
            {
                let mut uc = PhpArray::new();
                uc.insert(Key::Int(0), Value::String(b"postType".to_vec()));
                let mut attrs = PhpArray::new();
                attrs.insert(key("count"), make_int_schema(2));
                let mut a = PhpArray::new();
                a.insert(key("uses_context"), Value::Array(uc));
                a.insert(key("attributes"), Value::Array(attrs));
                reg.register(
                    &mut ctx,
                    Err(Value::String(b"core/image".to_vec())),
                    &Value::Array(a),
                    &mut notices,
                );
            }
            {
                let mut uc = PhpArray::new();
                uc.insert(Key::Int(0), Value::String(b"postId".to_vec()));
                let mut pc = PhpArray::new();
                pc.insert(key("childVal"), Value::String(b"provided".to_vec()));
                let mut ps = PhpArray::new();
                ps.insert(key("type"), Value::String(b"string".to_vec()));
                ps.insert(key("default"), Value::String(b"def".to_vec()));
                let mut attrs = PhpArray::new();
                attrs.insert(key("provided"), Value::Array(ps));
                attrs.insert(key("count"), make_int_schema(1));
                let mut a = PhpArray::new();
                a.insert(key("uses_context"), Value::Array(uc));
                a.insert(key("provides_context"), Value::Array(pc));
                a.insert(key("attributes"), Value::Array(attrs));
                reg.register(
                    &mut ctx,
                    Err(Value::String(b"my/container".to_vec())),
                    &Value::Array(a),
                    &mut notices,
                );
            }

            let mut breg = BlockBindingsRegistry::new();
            for src_name in [b"my/src".as_slice(), b"core/pattern-overrides".as_slice()] {
                let mut uc = PhpArray::new();
                uc.insert(Key::Int(0), Value::String(b"postId".to_vec()));
                let mut sp = PhpArray::new();
                sp.insert(key("label"), Value::String(b"L".to_vec()));
                sp.insert(
                    key("get_value_callback"),
                    Value::String(b"binding_cb".to_vec()),
                );
                sp.insert(key("uses_context"), Value::Array(uc));
                breg.register(src_name, &sp, |_| true, &mut notices);
            }

            let parsed = match bo_in(&input["parsed"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let avail_ctx = match bo_in(&input["available_context"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let mut blk =
                BlockInstance::new(&mut ctx, parsed, avail_ctx, &reg, &mut validate_schema_val);
            let init_attrs = blk.magic_get("attributes", &mut validate_schema_val);
            let unknown = blk.magic_get("nonexistent_prop", &mut validate_schema_val);
            if input["mutate_context"].as_bool().unwrap_or(false) {
                blk.context
                    .insert(key("injected"), Value::String(b"yes".to_vec()));
                blk.refresh_context_dependents(&mut ctx, &mut validate_schema_val);
            }
            if input["mutate_parsed"].as_bool().unwrap_or(false) {
                blk.parsed_block
                    .insert(key("innerHTML"), Value::String(b"<p>Mutated</p>".to_vec()));
                blk.refresh_parsed_block_dependents(&mut validate_schema_val);
            }
            let computed =
                blk.process_block_bindings(&mut ctx, &breg, |_, sargs, blk_ctx, attr| {
                    let k = sargs
                        .get(&key("key"))
                        .filter(|v| **v != Value::Null)
                        .map_or_else(Vec::new, Value::to_string_bytes);
                    let pid = match blk_ctx {
                        Value::Array(c) => c
                            .get(&key("postId"))
                            .filter(|v| **v != Value::Null)
                            .map_or_else(|| b"none".to_vec(), Value::to_string_bytes),
                        _ => b"none".to_vec(),
                    };
                    let mut out = b"val:".to_vec();
                    out.extend(k);
                    out.extend_from_slice(b"|attr:");
                    out.extend_from_slice(attr);
                    out.extend_from_slice(b"|pid:");
                    out.extend(pid);
                    Value::String(out)
                });
            let first_child_ctx = if let Some(ref mut ib) = blk.inner_blocks
                && ib.count() > 0
            {
                match ib.offset_get(&mut ctx, &Key::Int(0), &reg, &mut validate_schema_val) {
                    Some(BlockListItem::Instantiated(child)) => {
                        bo_out(&Value::Array(child.context))
                    }
                    _ => Json::Null,
                }
            } else {
                Json::Null
            };
            json!({
                "blk": wp_block_out(&blk),
                "attrs": bo_out(&init_attrs),
                "unknown": bo_out(&unknown),
                "computed": bo_out(&Value::Array(computed)),
                "first_child_ctx": first_child_ctx,
            })
        }
    }
}

fn run_html_api(input: &Json) -> Json {
    match input["kind"].as_str().unwrap_or("") {
        "wakeup_tag_processor" => match TagProcessor::wakeup() {
            Ok(()) => json!({ "ok": true }),
            Err((cls, msg)) => json!({ "thrown": [cls, msg] }),
        },
        "wakeup_open_elements" => match OpenElements::wakeup() {
            Ok(()) => json!({ "ok": true }),
            Err((cls, msg)) => json!({ "thrown": [cls, msg] }),
        },
        "wakeup_token" => match Token::wakeup() {
            Ok(()) => json!({ "ok": true }),
            Err((cls, msg)) => json!({ "thrown": [cls, msg] }),
        },
        "select_scope" => {
            let oe = OpenElements::default();
            Json::Bool(oe.has_element_in_select_scope(&bo_in(&input["tag"]).to_string_bytes()))
        }
        "to_string" => {
            let html = bo_in(&input["html"]).to_string_bytes();
            let mut p = TagProcessor::new(html);
            if !input["attr"].is_null() && p.next_tag(None) {
                let attr = bo_in(&input["attr"]).to_string_bytes();
                let val = match bo_in(&input["val"]) {
                    Value::Bool(b) => AttributeValue::Bool(b),
                    other => AttributeValue::Text(other.to_string_bytes()),
                };
                p.set_attribute(&attr, val);
            }
            bo_out(&Value::String(p.to_string_bytes()))
        }
        "attr_token" => {
            let t = HtmlAttributeToken::new(
                bo_in(&input["name"]).to_string_bytes(),
                input["value_start"].as_i64().unwrap_or(0),
                input["value_length"].as_i64().unwrap_or(0),
                input["start"].as_i64().unwrap_or(0),
                input["length"].as_i64().unwrap_or(0),
                input["is_true"].as_bool().unwrap_or(false),
            );
            let mut a = PhpArray::new();
            a.insert(key("name"), Value::String(t.name));
            a.insert(key("value_starts_at"), Value::Int(t.value_starts_at));
            a.insert(key("value_length"), Value::Int(t.value_length));
            a.insert(key("start"), Value::Int(t.start));
            a.insert(key("length"), Value::Int(t.length));
            a.insert(key("is_true"), Value::Bool(t.is_true));
            bo_out(&Value::Array(a))
        }
        _ => {
            let r = HtmlTextReplacement::new(
                input["start"].as_i64().unwrap_or(0),
                input["length"].as_i64().unwrap_or(0),
                bo_in(&input["text"]).to_string_bytes(),
            );
            let mut a = PhpArray::new();
            a.insert(key("start"), Value::Int(r.start));
            a.insert(key("length"), Value::Int(r.length));
            a.insert(key("text"), Value::String(r.text));
            bo_out(&Value::Array(a))
        }
    }
}

fn run_nav_menu(input: &Json) -> Json {
    match input["mode"].as_str().unwrap_or("") {
        "id_use_once" => {
            let mut used = Vec::new();
            let mut res = Vec::new();
            for c in input["calls"].as_array().cloned().unwrap_or_default() {
                let mut item = PhpArray::new();
                item.insert(key("ID"), bo_in(&c["item_id"]));
                let out =
                    nav_menu_item_id_use_once(&mut used, &bo_in(&c["id_str"]), &Value::Array(item));
                res.push(bo_out(&out));
            }
            Json::Array(res)
        }
        "remove_has_children" => {
            let classes = match bo_in(&input["classes"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let args_val = if input["args_depth"] == Json::Bool(false) {
                Value::Bool(false)
            } else {
                let mut a = PhpArray::new();
                if let Some(d) = input["args_depth"].as_i64() {
                    a.insert(key("depth"), Value::Int(d));
                }
                Value::Array(a)
            };
            let depth = bo_in(&input["depth"]);
            let out = wp_nav_menu_remove_menu_item_has_children_class(&classes, &args_val, &depth);
            bo_out(&Value::Array(out))
        }
        "build_atts" => {
            let mut ctx = CommentVecCtx::default();
            let atts = match bo_in(&input["atts"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            bo_out(&Value::String(WalkerNavMenu::build_atts(&mut ctx, &atts)))
        }
        _ => {
            let mut ctx = CommentVecCtx::default();
            if input["filter_hooks"].as_bool().unwrap_or(false) {
                ctx.hooks().add(
                    "nav_menu_submenu_css_class",
                    "h1",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                let next = a
                                    .iter()
                                    .filter_map(|(k, _)| match k {
                                        Key::Int(i) => Some(*i + 1),
                                        _ => None,
                                    })
                                    .max()
                                    .unwrap_or(0)
                                    .max(0);
                                a.insert(Key::Int(next), Value::String(b"extra-sub".to_vec()));
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 1,
                    },
                );
                ctx.hooks().add(
                    "nav_menu_submenu_attributes",
                    "h2",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                a.insert(key("data-sub"), Value::String(b"1".to_vec()));
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 1,
                    },
                );
                ctx.hooks().add(
                    "nav_menu_css_class",
                    "h3",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                let next = a
                                    .iter()
                                    .filter_map(|(k, _)| match k {
                                        Key::Int(i) => Some(*i + 1),
                                        _ => None,
                                    })
                                    .max()
                                    .unwrap_or(0)
                                    .max(0);
                                a.insert(Key::Int(next), Value::String(b"extra-li".to_vec()));
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 1,
                    },
                );
                ctx.hooks().add(
                    "nav_menu_item_title",
                    "h4",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            let mut out = b"[".to_vec();
                            out.extend(args.first().map_or_else(Vec::new, Value::to_string_bytes));
                            out.push(b']');
                            Value::String(out)
                        }),
                        accepted_args: 1,
                    },
                );
                ctx.hooks().add(
                    "nav_menu_link_attributes",
                    "h5",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            if let Some(Value::Array(mut a)) = args.first().cloned() {
                                a.insert(key("data-a"), Value::String(b"2".to_vec()));
                                return Value::Array(a);
                            }
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let walker = WalkerNavMenu::new(bo_in(&input["privacy_url"]).to_string_bytes());
            let args = bo_in(&input["args"]);
            let item = bo_in(&input["item"]);
            let depth = input["depth"].as_i64().unwrap_or(0);
            let mut out = Vec::new();
            walker.start_lvl(&mut ctx, &mut out, depth, &args);
            walker.start_el(&mut ctx, &mut out, &item, depth, &args);
            walker.end_el(&mut out, &args);
            walker.end_lvl(&mut out, depth, &args);
            bo_out(&Value::String(out))
        }
    }
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    Ok(match function {
        "WP_Block_Metadata_Registry::register_collection" => run_metadata(input),
        "WP_Block_Supports::apply_block_supports" => run_supports(input),
        "WP_Block_List::__construct" => run_block_list(input),
        "WP_Block::__construct" => run_wp_block(input),
        "WP_HTML_Attribute_Token::__construct" => run_html_api(input),
        "Walker_Nav_Menu::start_el" => run_nav_menu(input),
        other => return Err(format!("unknown block objects vector: {other}").into()),
    })
}
