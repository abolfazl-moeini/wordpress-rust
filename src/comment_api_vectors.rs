//! Differential vector replay for `wp-includes/comment.php` and
//! `wp-includes/comment-template.php` helpers (golden files from
//! `harness/php/comment-golden.php`).

use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_cache::ObjectCache;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::{
    comment_api::{
        DisallowedListSubject, get_comment_statuses, get_default_comment_status,
        privacy_ping_filter, separate_comments, wp_cache_set_comments_last_changed,
        wp_check_comment_data_max_lengths, wp_check_comment_disallowed_list,
        wp_get_comment_fields_max_lengths, wp_lazyload_comment_meta,
        wp_maybe_disable_xmlrpc_pingback_for_environment, wp_should_disable_pings_for_environment,
    },
    meta_api::{MetaApiContext, MetaRegistry, MetaRow},
    meta_lazyloader::{LazyloaderContext, MetadataLazyloader},
    post_api::PostTypeSupports,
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
    decode_hex(
        v.get("hex")
            .and_then(Json::as_str)
            .ok_or("expected hex object")?,
    )
}

fn hex_out(b: &[u8]) -> Json {
    let mut s = String::with_capacity(b.len() * 2);
    for &byte in b {
        use std::fmt::Write;
        let _ = write!(&mut s, "{byte:02x}");
    }
    Json::String(s)
}

fn put(arr: &mut PhpArray, key: &str, value: Value) {
    arr.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
}

fn value_in(v: &Json) -> Result<Value, String> {
    match v {
        Json::Null => Ok(Value::Null),
        Json::Bool(b) => Ok(Value::Bool(*b)),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Value::Int(i))
            } else if let Some(f) = n.as_f64() {
                Ok(Value::Float(f))
            } else {
                Err("invalid number".into())
            }
        }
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

fn field<'a>(input: &'a Json, name: &str) -> Result<&'a Json, String> {
    input.get(name).ok_or_else(|| format!("missing {name}"))
}

#[derive(Default)]
struct CommentVecCtx {
    hooks: Hooks<Self>,
    cache: ObjectCache,
    meta_registry: MetaRegistry,
    lazyloader: MetadataLazyloader,
}

impl HookContext for CommentVecCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl MetaApiContext for CommentVecCtx {
    fn meta_registry(&mut self) -> &mut MetaRegistry {
        &mut self.meta_registry
    }
    fn object_cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
    }
    fn lookup_object_subtype(&mut self, _object_type: &str, _object_id: i64) -> String {
        String::new()
    }
    fn meta_select_for_objects(&mut self, _meta_type: &str, _object_ids: &[i64]) -> Vec<MetaRow> {
        Vec::new()
    }
    fn meta_select_by_mid(&mut self, _meta_type: &str, _meta_id: i64) -> Option<MetaRow> {
        None
    }
    fn meta_update_by_mid(&mut self, _t: &str, _id: i64, _key: &[u8], _value: &[u8]) -> bool {
        false
    }
    fn meta_delete_by_mid(&mut self, _meta_type: &str, _meta_id: i64) -> bool {
        false
    }
    fn meta_select_matching(
        &mut self,
        _meta_type: &str,
        _object_id: Option<i64>,
        _meta_key: &[u8],
        _meta_value: Option<&[u8]>,
    ) -> Vec<MetaRow> {
        Vec::new()
    }
    fn meta_delete_by_mids(&mut self, _meta_type: &str, _meta_ids: &[i64]) -> usize {
        0
    }
}

impl LazyloaderContext for CommentVecCtx {
    fn metadata_lazyloader(&mut self) -> &mut MetadataLazyloader {
        &mut self.lazyloader
    }
}

/// Hook calls the PHP oracle records: filter arguments, or `[action, args]`.
type Calls = Arc<Mutex<Vec<Json>>>;

fn args_json(args: &[Value], accepted: usize) -> Json {
    Json::Array(args.iter().take(accepted).map(transport).collect())
}

/// `{"ret": v}` returns v, `{"pass": true}` returns the first argument; both record their arguments.
fn install_filter(
    ctx: &mut CommentVecCtx,
    hook: &str,
    spec: &Json,
    accepted: usize,
    calls: &Calls,
) -> Result<(), String> {
    if spec.is_null() {
        return Ok(());
    }
    let ret = match spec.get("ret") {
        Some(v) => Some(value_in(v)?),
        None => None,
    };
    let calls = Arc::clone(calls);
    ctx.hooks.add(
        hook,
        "oracle_filter",
        10,
        Callback {
            function: Arc::new(move |_, args| {
                calls.lock().expect("calls").push(args_json(args, accepted));
                ret.clone()
                    .unwrap_or_else(|| args.first().cloned().unwrap_or(Value::Null))
            }),
            accepted_args: accepted as i64,
        },
    );
    Ok(())
}

fn install_action(ctx: &mut CommentVecCtx, hook: &'static str, accepted: usize, calls: &Calls) {
    let calls = Arc::clone(calls);
    ctx.hooks.add(
        hook,
        "oracle_action",
        10,
        Callback {
            function: Arc::new(move |_, args| {
                calls
                    .lock()
                    .expect("calls")
                    .push(json!([hook, args_json(args, accepted)]));
                Value::Null
            }),
            accepted_args: accepted as i64,
        },
    );
}

fn observed(result: &Value, calls: &Calls) -> Json {
    json!({"result": transport(result), "calls": calls.lock().expect("calls").clone()})
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    let calls: Calls = Arc::default();
    let mut ctx = CommentVecCtx::default();
    match function {
        "get_comment_statuses" => Ok(transport(&Value::Array(get_comment_statuses()))),
        "get_default_comment_status" => {
            install_filter(
                &mut ctx,
                "get_default_comment_status",
                field(input, "filter")?,
                3,
                &calls,
            )?;
            let options = [
                (
                    "default_comment_status",
                    value_in(field(input, "comment_status")?)?,
                ),
                (
                    "default_ping_status",
                    value_in(field(input, "ping_status")?)?,
                ),
            ];
            let supports = PostTypeSupports::initial();
            let result = get_default_comment_status(
                &mut ctx,
                &supports,
                &hex_bytes(field(input, "post_type")?)?,
                &hex_bytes(field(input, "comment_type")?)?,
                |name| {
                    options
                        .iter()
                        .find(|(n, _)| *n == name)
                        .map_or(Value::Bool(false), |(_, v)| v.clone())
                },
            );
            Ok(observed(&result, &calls))
        }
        "separate_comments" => {
            let types = field(input, "types")?.as_array().ok_or("types")?;
            let types: Vec<Vec<u8>> = types
                .iter()
                .map(|t| {
                    if t.is_null() {
                        Ok(Vec::new())
                    } else {
                        hex_bytes(t)
                    }
                })
                .collect::<Result<_, _>>()?;
            let groups = separate_comments(&types, |t| t.as_slice());
            let mut out = PhpArray::new();
            for (kind, positions) in groups {
                let mut list = PhpArray::new();
                for (n, at) in positions.into_iter().enumerate() {
                    list.insert(Key::Int(n as i64), Value::Int(at as i64));
                }
                out.insert(Key::from_bytes(kind), Value::Array(list));
            }
            Ok(transport(&Value::Array(out)))
        }
        "wp_get_comment_fields_max_lengths" => {
            install_filter(
                &mut ctx,
                "wp_get_comment_fields_max_lengths",
                field(input, "filter")?,
                1,
                &calls,
            )?;
            let result = wp_get_comment_fields_max_lengths(&mut ctx);
            Ok(observed(&result, &calls))
        }
        "wp_check_comment_data_max_lengths" => {
            install_filter(
                &mut ctx,
                "wp_get_comment_fields_max_lengths",
                field(input, "filter")?,
                1,
                &calls,
            )?;
            let Value::Array(data) = value_in(field(input, "data")?)? else {
                return Err("data must be an array".into());
            };
            let result = match wp_check_comment_data_max_lengths(&mut ctx, &data) {
                Ok(()) => Value::Bool(true),
                Err(error) => {
                    let mut e = PhpArray::new();
                    put(
                        &mut e,
                        "code",
                        Value::String(error.code.as_bytes().to_vec()),
                    );
                    put(
                        &mut e,
                        "message",
                        Value::String(error.message.as_bytes().to_vec()),
                    );
                    put(&mut e, "status", Value::Int(error.status));
                    Value::Array(e)
                }
            };
            Ok(observed(&result, &calls))
        }
        "wp_check_comment_disallowed_list" => {
            if field(input, "listen")?.as_bool() == Some(true) {
                install_action(&mut ctx, "wp_check_comment_disallowed_list", 6, &calls);
            }
            if field(input, "listen_deprecated")?.as_bool() == Some(true) {
                install_action(&mut ctx, "wp_blacklist_check", 6, &calls);
            }
            let fields: Vec<Vec<u8>> = field(input, "fields")?
                .as_array()
                .ok_or("fields")?
                .iter()
                .map(hex_bytes)
                .collect::<Result<_, _>>()?;
            let [author, email, url, comment, ip, agent] = fields.as_slice() else {
                return Err("six fields expected".into());
            };
            let keys = hex_bytes(field(input, "keys")?)?;
            let subject = DisallowedListSubject {
                author,
                email,
                url,
                comment,
                user_ip: ip,
                user_agent: agent,
            };
            let result = wp_check_comment_disallowed_list(&mut ctx, subject, &keys, false);
            Ok(observed(&Value::Bool(result), &calls))
        }
        "privacy_ping_filter" => {
            let result = privacy_ping_filter(
                value_in(field(input, "sites")?)?,
                &value_in(field(input, "blog_public")?)?,
            );
            Ok(observed(&result, &calls))
        }
        "wp_should_disable_pings_for_environment" => {
            install_filter(
                &mut ctx,
                "wp_should_disable_pings_for_environment",
                field(input, "filter")?,
                2,
                &calls,
            )?;
            let result = wp_should_disable_pings_for_environment(&mut ctx, b"production");
            Ok(observed(&result, &calls))
        }
        "wp_maybe_disable_xmlrpc_pingback_for_environment" => {
            install_filter(
                &mut ctx,
                "wp_should_disable_pings_for_environment",
                field(input, "filter")?,
                2,
                &calls,
            )?;
            let Value::Array(methods) = value_in(field(input, "methods")?)? else {
                return Err("methods must be an array".into());
            };
            let result =
                wp_maybe_disable_xmlrpc_pingback_for_environment(&mut ctx, b"production", methods);
            Ok(observed(&Value::Array(result), &calls))
        }
        "wp_cache_set_comments_last_changed" => {
            let captured = Arc::new(Mutex::new((Vec::new(), Vec::new(), Value::Null)));
            let cap = Arc::clone(&captured);
            ctx.hooks.add(
                "wp_cache_set_last_changed",
                "obs",
                10,
                Callback {
                    function: Arc::new(move |_, args| {
                        *cap.lock().expect("capture") = (
                            args.first().map(Value::to_string_bytes).unwrap_or_default(),
                            args.get(1).map(Value::to_string_bytes).unwrap_or_default(),
                            args.get(2).cloned().unwrap_or(Value::Null),
                        );
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );
            let prev = match field(input, "prev")?.as_str() {
                Some(h) => Value::String(decode_hex(h)?),
                None => Value::Bool(false),
            };
            let mut stored = Value::Null;
            let time = wp_cache_set_comments_last_changed(
                &mut ctx,
                b"0.12345600 1700000000".to_vec(),
                |_| prev.clone(),
                |_, v| stored = v,
            );
            let (group, _, captured_prev) = captured.lock().expect("capture").clone();
            Ok(json!({
                "stored_matches": stored == Value::String(time.clone()) && !time.is_empty(),
                "group": hex_out(&group),
                "prev": transport(&captured_prev),
            }))
        }
        "wp_lazyload_comment_meta" => {
            let ids: Vec<i64> = field(input, "comment_ids")?
                .as_array()
                .ok_or("comment_ids")?
                .iter()
                .filter_map(Json::as_i64)
                .collect();
            wp_lazyload_comment_meta(&mut ctx, &ids);
            Ok(json!({
                "pending": ctx.lazyloader.pending_ids("comment").to_vec(),
                "has_filter": matches!(
                    ctx.hooks.has("get_comment_metadata", None, None),
                    Value::Bool(true)
                ),
            }))
        }
        _ => Err(format!("unknown comment_api vector {function}")),
    }
}
