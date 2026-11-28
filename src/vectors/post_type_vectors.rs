//! Differential vector replay for `register_post_type`, `unregister_post_type`
//! and `create_initial_post_types` (wp-includes/post.php), with the
//! `WP_Post_Type` methods and `WP_Rewrite` registration they run. Each case
//! starts from a request with no post types and the given permalink
//! structure; the result is the returned objects plus the registration state
//! (supports, meta caps, query vars, rewrite tags and permastructs,
//! taxonomy object types, hooks), as JSON like the PHP oracle's.

use serde_json::{Value as Json, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use wprs_formatting::strings::sanitize_key;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::{
    post_api::PostStatusRegistry,
    post_type_api::{
        PostTypeState, add_endpoint, add_feed, add_permastruct, add_rewrite_tag,
        create_initial_post_types, register_post_type, unregister_post_type,
    },
};
use wprs_php::{Key, PhpArray, Value};

fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn hex_bytes(v: &Json) -> Result<Vec<u8>, String> {
    decode_hex(v.as_str().ok_or("expected hex string")?)
}

fn value_in(v: &Json) -> Result<Value, String> {
    match v {
        Json::Null => Ok(Value::Null),
        Json::Bool(b) => Ok(Value::Bool(*b)),
        Json::Number(n) => n
            .as_i64()
            .map(Value::Int)
            .or_else(|| n.as_f64().map(Value::Float))
            .ok_or_else(|| "invalid number".to_owned()),
        Json::String(s) => Ok(Value::String(s.as_bytes().to_vec())),
        Json::Object(map) => {
            if let Some(h) = map.get("hex").and_then(Json::as_str) {
                return Ok(Value::String(decode_hex(h)?));
            }
            if let Some(entries) = map.get("array").and_then(Json::as_array) {
                let mut arr = PhpArray::new();
                for pair in entries {
                    let pair = pair.as_array().ok_or("array entry must be pair")?;
                    let k = match value_in(&pair[0])? {
                        Value::Int(i) => Key::Int(i),
                        Value::String(b) => Key::from_bytes(b),
                        _ => return Err("invalid array key".into()),
                    };
                    arr.insert(k, value_in(&pair[1])?);
                }
                return Ok(Value::Array(arr));
            }
            Err("unknown object transport".into())
        }
        Json::Array(_) => Err("unexpected raw json array".into()),
    }
}

/// `json_decode( json_encode( $value ) )` for the values these cases hold.
fn plain_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(b) => json!(String::from_utf8_lossy(b)),
        Value::Array(a) => {
            let is_list = a
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, Key::Int(n) if *n == i as i64));
            if is_list {
                Json::Array(a.iter().map(|(_, v)| plain_json(v)).collect())
            } else {
                Json::Object(keyed(a))
            }
        }
        Value::Object { properties, .. } => Json::Object(keyed(properties)),
    }
}

fn keyed(a: &PhpArray) -> serde_json::Map<String, Json> {
    let mut m = serde_json::Map::new();
    for (k, v) in a.iter() {
        let name = match k {
            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
            Key::Int(i) => i.to_string(),
        };
        m.insert(name, plain_json(v));
    }
    m
}

#[derive(Default)]
struct Ctx {
    hooks: Hooks<Self>,
}

impl HookContext for Ctx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

/// The state after a case, as `wprs_pt_snapshot()` reports it.
fn snapshot(ctx: &mut Ctx, state: &PostTypeState, names: &[String]) -> Json {
    let mut taxonomies = PhpArray::new();
    for tax in state.taxonomies.iter() {
        let mut list = PhpArray::new();
        for (i, t) in tax.object_type.iter().enumerate() {
            list.insert(Key::Int(i as i64), Value::String(t.clone()));
        }
        taxonomies.insert(Key::from_bytes(tax.name.clone()), Value::Array(list));
    }
    let mut hooks = PhpArray::new();
    for name in names {
        let future = ctx
            .hooks
            .has(&format!("future_{name}"), None, None)
            .to_bool();
        let meta = ctx
            .hooks
            .has(&format!("add_meta_boxes_{name}"), None, None)
            .to_bool();
        let mut row = PhpArray::new();
        row.insert(Key::from_bytes(b"future".to_vec()), Value::Bool(future));
        row.insert(Key::from_bytes(b"meta_boxes".to_vec()), Value::Bool(meta));
        hooks.insert(Key::from_bytes(name.as_bytes().to_vec()), Value::Array(row));
    }
    let (code, replace, query) = state.rewrite.tags.to_arrays();
    let types: Vec<Json> = state
        .types
        .iter()
        .map(|t| json!(String::from_utf8_lossy(&t.name)))
        .collect();
    json!({
        "types": types,
        "features": plain_json(&Value::Array(state.supports.features.clone())),
        "meta_caps": plain_json(&Value::Array(state.meta_caps.clone())),
        "query_vars": plain_json(&Value::Array(state.query_vars.to_array())),
        "rewrite": {
            "code": plain_json(&Value::Array(code)),
            "replace": plain_json(&Value::Array(replace)),
            "query": plain_json(&Value::Array(query)),
            "permastructs": plain_json(&Value::Array(state.rewrite.extra_permastructs.clone())),
            "top": plain_json(&Value::Array(state.rewrite.extra_rules_top.clone())),
            "rules": plain_json(&Value::Array(state.rewrite.extra_rules.clone())),
            "front": String::from_utf8_lossy(&state.rewrite.front),
            "root": String::from_utf8_lossy(&state.rewrite.root),
        },
        "taxonomies": plain_json(&Value::Array(taxonomies)),
        "hooks": plain_json(&Value::Array(hooks)),
    })
}

/// The registration state after a rewrite case, as `wprs_rw_snapshot()` reports it.
fn rewrite_snapshot(ctx: &mut Ctx, state: &PostTypeState, feeds: &[String]) -> Json {
    let mut hooks = PhpArray::new();
    for feed in feeds {
        let present = ctx
            .hooks
            .has(&format!("do_feed_{feed}"), None, None)
            .to_bool();
        hooks.insert(
            Key::from_bytes(feed.as_bytes().to_vec()),
            Value::Bool(present),
        );
    }
    let (code, replace, query) = state.rewrite.tags.to_arrays();
    let mut feed_list = PhpArray::new();
    for (i, feed) in state.rewrite.feeds.iter().enumerate() {
        feed_list.insert(Key::Int(i as i64), Value::String(feed.clone()));
    }
    let mut endpoints = PhpArray::new();
    for (i, row) in state.rewrite.endpoints.iter().enumerate() {
        let mut list = PhpArray::new();
        for (j, v) in row.iter().enumerate() {
            list.insert(Key::Int(j as i64), v.clone());
        }
        endpoints.insert(Key::Int(i as i64), Value::Array(list));
    }
    json!({
        "query_vars": plain_json(&Value::Array(state.query_vars.to_array())),
        "feeds": plain_json(&Value::Array(feed_list)),
        "endpoints": plain_json(&Value::Array(endpoints)),
        "non_wp_rules": plain_json(&Value::Array(state.rewrite.non_wp_rules.clone())),
        "rules": plain_json(&Value::Array(state.rewrite.extra_rules.clone())),
        "top": plain_json(&Value::Array(state.rewrite.extra_rules_top.clone())),
        "code": plain_json(&Value::Array(code)),
        "replace": plain_json(&Value::Array(replace)),
        "query": plain_json(&Value::Array(query)),
        "permastructs": plain_json(&Value::Array(state.rewrite.extra_permastructs.clone())),
        "hooks": plain_json(&Value::Array(hooks)),
    })
}

fn hex_out(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The wpdb string helpers (class-wpdb.php), as the oracle script returns them.
fn wpdb_helper(function: &str, input: &Json) -> Result<Json, String> {
    use wprs_db::helpers;
    if function == "wpdb::prepare" {
        let query = match input.get("query") {
            Some(Json::Null) | None => None,
            Some(hex) => Some(hex_bytes(hex)?),
        };
        let mut args = Vec::new();
        for arg in input
            .get("args")
            .and_then(Json::as_array)
            .ok_or("missing args")?
        {
            args.push(value_in(arg)?);
        }
        let args = if input
            .get("as_array")
            .and_then(Json::as_bool)
            .unwrap_or(false)
        {
            let mut list = PhpArray::new();
            for (i, arg) in args.into_iter().enumerate() {
                list.insert(Key::Int(i as i64), arg);
            }
            vec![Value::Array(list)]
        } else {
            args
        };
        let mut ctx = Ctx::default();
        // As long as the real one (`{` + a sha256 HMAC + `}`), so widths agree;
        // the oracle script masks its own as `<PH>`.
        let mut placeholder = vec![b'{'];
        placeholder.extend_from_slice(&[b'a'; 64]);
        placeholder.push(b'}');
        return Ok(
            match wprs_model::wpdb_prepare::prepare(&mut ctx, query.as_deref(), &args, &placeholder)
            {
                Ok(None) => Json::Null,
                Ok(Some(text)) => {
                    let mut masked = Vec::new();
                    let mut at = 0;
                    while at < text.len() {
                        if text[at..].starts_with(&placeholder) {
                            masked.extend_from_slice(b"<PH>");
                            at += placeholder.len();
                        } else {
                            masked.push(text[at]);
                            at += 1;
                        }
                    }
                    json!(hex_out(&masked))
                }
                Err(_) => json!({"exception": true}),
            },
        );
    }
    let bytes = hex_bytes(input.get("hex").ok_or("missing hex")?)?;
    Ok(match function {
        "wpdb::esc_like" => json!(hex_out(&helpers::esc_like(&bytes))),
        "wpdb::quote_identifier" => json!(hex_out(&helpers::quote_identifier(&bytes))),
        "wpdb::_escape_identifier_value" => {
            json!(hex_out(&helpers::escape_identifier_value(&bytes)))
        }
        "wpdb::_weak_escape" => json!(hex_out(&helpers::weak_escape(&bytes))),
        "wpdb::check_ascii" => json!(helpers::check_ascii(&bytes)),
        "wpdb::parse_db_host" => match helpers::parse_db_host(&bytes) {
            None => json!(false),
            Some(host) => json!([
                hex_out(&host.host),
                host.port,
                host.socket.as_deref().map(hex_out),
                host.is_ipv6
            ]),
        },
        other => return Err(format!("unknown wpdb helper {other}")),
    })
}

fn counter(ctx: &mut Ctx, hook: &str, accepted: i64) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    ctx.hooks.add(
        hook,
        "obs",
        10,
        Callback {
            function: Arc::new(move |_, _| {
                seen.fetch_add(1, Ordering::SeqCst);
                Value::Null
            }),
            accepted_args: accepted,
        },
    );
    count
}

fn merge_filter(ctx: &mut Ctx, hook: &str, extra: Value) {
    let Value::Array(extra) = extra else { return };
    ctx.hooks.add(
        hook,
        "merge",
        10,
        Callback {
            function: Arc::new(move |_, args| {
                let mut base = match args.first() {
                    Some(Value::Array(a)) => a.clone(),
                    _ => PhpArray::new(),
                };
                for (k, v) in extra.iter() {
                    base.insert(k.clone(), v.clone());
                }
                Value::Array(base)
            }),
            accepted_args: 1,
        },
    );
}

fn error_json(code: &str, message: &str) -> Json {
    json!({"error": {"code": code, "message": message}})
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    if function.starts_with("wpdb::") {
        return wpdb_helper(function, input);
    }
    if function == "_wp_filter_taxonomy_base" {
        let base = hex_bytes(input.get("hex").ok_or("missing hex")?)?;
        let base = String::from_utf8(base).map_err(|e| e.to_string())?;
        let filtered = wprs_query::rewrite::filter_taxonomy_base(&base);
        return Ok(json!(
            filtered
                .bytes()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        ));
    }
    let structure = hex_bytes(input.get("structure").ok_or("missing structure")?)?;
    let mut state = PostTypeState::new(false, &structure);
    let mut ctx = Ctx::default();
    match function {
        "create_initial_post_types" => {
            let pages = input
                .get("attachment_pages")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            create_initial_post_types(&mut ctx, &mut state, pages);
            let mut types = serde_json::Map::new();
            for object in state.types.iter() {
                types.insert(
                    String::from_utf8_lossy(&object.name).into_owned(),
                    plain_json(&object.to_array()),
                );
            }
            let statuses = PostStatusRegistry::initial();
            let names: Vec<String> = state
                .types
                .iter()
                .map(|t| String::from_utf8_lossy(&t.name).into_owned())
                .collect();
            Ok(json!({
                "types": Json::Object(types),
                "statuses": plain_json(&Value::Array(statuses.statuses)),
                "state": snapshot(&mut ctx, &state, &names),
            }))
        }
        "WP_Rewrite::mod_rewrite_rules" => {
            let mut rewrite = wprs_model::rewrite_state::RewriteState::new(&structure);
            for pair in input
                .get("external")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
            {
                let pair = pair.as_array().ok_or("external pair")?;
                rewrite.add_external_rule(&hex_bytes(&pair[0])?, &hex_bytes(&pair[1])?);
            }
            if let Some(suffix) = input.get("filter").filter(|v| !v.is_null()) {
                let suffix = hex_bytes(suffix)?;
                ctx.hooks.add(
                    "mod_rewrite_rules",
                    "suffix",
                    10,
                    Callback {
                        function: Arc::new(move |_, args| {
                            let mut text =
                                args.first().map(Value::to_string_bytes).unwrap_or_default();
                            text.extend_from_slice(&suffix);
                            Value::String(text)
                        }),
                        accepted_args: 1,
                    },
                );
            }
            if input
                .get("deprecated")
                .and_then(Json::as_bool)
                .unwrap_or(false)
            {
                ctx.hooks.add(
                    "rewrite_rules",
                    "dep",
                    10,
                    Callback {
                        function: Arc::new(move |_, args| {
                            let mut text =
                                args.first().map(Value::to_string_bytes).unwrap_or_default();
                            text.extend_from_slice(b"#dep");
                            Value::String(text)
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let home = hex_bytes(input.get("home").ok_or("missing home")?)?;
            Ok(json!(hex_out(&rewrite.mod_rewrite_rules(&mut ctx, &home))))
        }
        "add_rewrite_endpoint" => {
            let steps = input
                .get("steps")
                .and_then(Json::as_array)
                .ok_or("missing steps")?;
            let mut results = Vec::new();
            let mut feeds: Vec<String> = Vec::new();
            for step in steps {
                let bytes = |name: &str| -> Result<Vec<u8>, String> {
                    hex_bytes(step.get(name).ok_or("missing field")?)
                };
                let value = |name: &str| -> Result<Value, String> {
                    value_in(step.get(name).unwrap_or(&Json::Null))
                };
                let mut result = Json::Null;
                match step.get("op").and_then(Json::as_str).unwrap_or_default() {
                    "endpoint" => {
                        let places =
                            Value::Int(step.get("places").and_then(Json::as_i64).unwrap_or(0));
                        add_endpoint(
                            &mut state,
                            &Value::String(bytes("name")?),
                            &places,
                            &value("query_var")?,
                        );
                    }
                    "feed" => {
                        let name = bytes("name")?;
                        feeds.push(String::from_utf8_lossy(&name).into_owned());
                        let hook = add_feed(
                            &mut ctx,
                            &mut state,
                            &Value::String(name),
                            &Value::String(bytes("callback")?),
                        );
                        result = json!(String::from_utf8_lossy(&hook));
                    }
                    "external" => state
                        .rewrite
                        .add_external_rule(&bytes("regex")?, &bytes("query")?),
                    "rule" => state.rewrite.add_rule(
                        &mut ctx,
                        &bytes("regex")?,
                        &value("query")?,
                        &Value::String(bytes("after")?),
                    ),
                    "tag" => add_rewrite_tag(
                        &mut state,
                        &bytes("tag")?,
                        &bytes("regex")?,
                        &bytes("query")?,
                    ),
                    "remove_tag" => state.rewrite.tags.remove(&bytes("tag")?),
                    "permastruct" => add_permastruct(
                        &mut state,
                        &bytes("name")?,
                        &bytes("struct")?,
                        &value("args")?,
                    ),
                    "remove_permastruct" => state.rewrite.remove_permastruct(&bytes("name")?),
                    other => return Err(format!("unknown op {other}")),
                }
                results.push(result);
            }
            feeds.dedup();
            Ok(json!({
                "results": results,
                "state": rewrite_snapshot(&mut ctx, &state, &feeds),
            }))
        }
        "register_post_type" | "unregister_post_type" => {
            let registered = counter(&mut ctx, "registered_post_type", 2);
            let unregistered = counter(&mut ctx, "unregistered_post_type", 1);
            let steps = input
                .get("steps")
                .and_then(Json::as_array)
                .ok_or("missing steps")?;
            if let Some(extra) = input.get("args_filter").filter(|v| !v.is_null()) {
                merge_filter(&mut ctx, "register_post_type_args", value_in(extra)?);
            }
            if let Some(extra) = input.get("dyn_filter").filter(|v| !v.is_null()) {
                let first = hex_bytes(steps[0].get("name").ok_or("missing name")?)?;
                let name = sanitize_key(&mut ctx, &first).to_string_bytes();
                merge_filter(
                    &mut ctx,
                    &format!("register_{}_post_type_args", String::from_utf8_lossy(&name)),
                    value_in(extra)?,
                );
            }
            let dynamic = Arc::new(AtomicUsize::new(0));
            let mut results = Vec::new();
            let mut names: Vec<String> = Vec::new();
            for step in steps {
                let name = hex_bytes(step.get("name").ok_or("missing name")?)?;
                let sanitized =
                    String::from_utf8_lossy(&sanitize_key(&mut ctx, &name).to_string_bytes())
                        .into_owned();
                if !names.contains(&sanitized) {
                    names.push(sanitized.clone());
                }
                if step.get("op").and_then(Json::as_str) == Some("unregister") {
                    results.push(match unregister_post_type(&mut ctx, &mut state, &name) {
                        Ok(()) => json!({"ok": true}),
                        Err(e) => error_json(e.code, e.message),
                    });
                    continue;
                }
                let seen = Arc::clone(&dynamic);
                ctx.hooks.add(
                    &format!("registered_post_type_{sanitized}"),
                    &format!("dyn{}", results.len()),
                    10,
                    Callback {
                        function: Arc::new(move |_, _| {
                            seen.fetch_add(1, Ordering::SeqCst);
                            Value::Null
                        }),
                        accepted_args: 2,
                    },
                );
                let args = value_in(step.get("args").unwrap_or(&Json::Null))?;
                results.push(
                    match register_post_type(&mut ctx, &mut state, &name, &args) {
                        Ok(object) => json!({"ok": plain_json(&object.to_array())}),
                        Err(e) => error_json(e.code, e.message),
                    },
                );
            }
            Ok(json!({
                "results": results,
                "counts": {
                    "registered": registered.load(Ordering::SeqCst),
                    "dynamic": dynamic.load(Ordering::SeqCst),
                    "unregistered": unregistered.load(Ordering::SeqCst),
                },
                "state": snapshot(&mut ctx, &state, &names),
            }))
        }
        other => Err(format!("unknown post type vector {other}")),
    }
}
