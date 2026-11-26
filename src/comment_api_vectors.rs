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
        CloseCheckPost, CommentCounting, CommentPagesInput, DisallowedListSubject, FloodCheck,
        check_comment_flood_db, close_comments_for_old_post, close_comments_for_old_posts,
        get_comment_pages_count, get_comment_statuses, get_default_comment_status,
        modified_cache_keys_to_clear, privacy_ping_filter, separate_comments,
        wp_cache_set_comments_last_changed, wp_check_comment_data_max_lengths,
        wp_check_comment_disallowed_list, wp_check_comment_flood, wp_create_initial_comment_meta,
        wp_defer_comment_counting, wp_get_comment_fields_max_lengths, wp_lazyload_comment_meta,
        wp_maybe_disable_outgoing_pings_for_environment,
        wp_maybe_disable_xmlrpc_pingback_for_environment, wp_should_disable_pings_for_environment,
        wp_throttle_comment_flood, wp_transition_comment_status, wp_update_comment_count,
    },
    meta_api::{MetaApiContext, MetaRegistry, MetaRow},
    meta_lazyloader::{LazyloaderContext, MetadataLazyloader},
    post_api::PostTypeSupports,
};
use wprs_php::{Key, PhpArray, Value};

pub(crate) fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

pub(crate) fn hex_bytes(v: &Json) -> Result<Vec<u8>, String> {
    decode_hex(
        v.get("hex")
            .and_then(Json::as_str)
            .ok_or("expected hex object")?,
    )
}

pub(crate) fn hex_out(b: &[u8]) -> Json {
    let mut s = String::with_capacity(b.len() * 2);
    for &byte in b {
        use std::fmt::Write;
        let _ = write!(&mut s, "{byte:02x}");
    }
    Json::String(s)
}

pub(crate) fn put(arr: &mut PhpArray, key: &str, value: Value) {
    arr.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
}

pub(crate) fn value_in(v: &Json) -> Result<Value, String> {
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

pub(crate) fn field<'a>(input: &'a Json, name: &str) -> Result<&'a Json, String> {
    input.get(name).ok_or_else(|| format!("missing {name}"))
}

#[derive(Default)]
pub(crate) struct CommentVecCtx {
    pub(crate) hooks: Hooks<Self>,
    cache: ObjectCache,
    meta_registry: MetaRegistry,
    lazyloader: MetadataLazyloader,
    utf8: Option<bool>,
    kses: wprs_formatting::kses::KsesState<VecErr>,
    protocols: wprs_formatting::protocols::ProtocolState,
    entities: wprs_formatting::entities::EntityTables,
}

#[derive(Debug)]
pub(crate) struct VecErr;
impl std::fmt::Display for VecErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("vector context error")
    }
}
impl std::error::Error for VecErr {}

impl wprs_formatting::utf8::Utf8Context for CommentVecCtx {
    type Error = VecErr;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl wprs_formatting::protocols::ProtocolContext for CommentVecCtx {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}

impl wprs_formatting::url::UrlContext for CommentVecCtx {
    fn url_entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}

impl wprs_formatting::kses::KsesContext for CommentVecCtx {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<VecErr> {
        &mut self.kses
    }
}

impl wprs_formatting::escaping::EscapeContext for CommentVecCtx {
    fn entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}

impl HookContext for CommentVecCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl wprs_options::OptionsContext for CommentVecCtx {
    fn cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> wprs_options::Flags {
        wprs_options::Flags::default()
    }
    fn option_rows(
        &mut self,
        _autoload: Option<&[Vec<u8>]>,
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        Ok(Vec::new())
    }
    fn option_rows_named(
        &mut self,
        _names: &[Vec<u8>],
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        Ok(Vec::new())
    }
    fn option_value(&mut self, _name: &[u8]) -> Result<Option<Vec<u8>>, wprs_options::OptionError> {
        Ok(None)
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
pub(crate) type Calls = Arc<Mutex<Vec<Json>>>;

fn args_json(args: &[Value], accepted: usize) -> Json {
    Json::Array(args.iter().take(accepted).map(transport).collect())
}

/// `{"ret": v}` returns v, `{"pass": true}` returns the first argument; both record their arguments.
pub(crate) fn install_filter(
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

pub(crate) fn install_action(
    ctx: &mut CommentVecCtx,
    hook: &'static str,
    accepted: usize,
    calls: &Calls,
) {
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

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub(crate) fn observed(result: &Value, calls: &Calls) -> Json {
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
        "wp_throttle_comment_flood" => {
            let result = wp_throttle_comment_flood(
                &value_in(field(input, "block")?)?,
                &value_in(field(input, "last")?)?,
                &value_in(field(input, "new")?)?,
            );
            Ok(transport(&result))
        }
        "wp_transition_comment_status" => {
            let log: Calls = Arc::default();
            let sink = Arc::clone(&log);
            ctx.hooks.add(
                "all",
                "oracle_all",
                10,
                Callback {
                    function: Arc::new(move |_, args| {
                        let hook = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let rest: Vec<Json> = args
                            .iter()
                            .skip(1)
                            .map(|a| match a {
                                Value::Object { properties, .. } => json!({"comment": String::from_utf8_lossy(
                                    &properties.get_bytes(b"comment_ID").map(Value::to_string_bytes).unwrap_or_default()
                                )}),
                                other => transport(other),
                            })
                            .collect();
                        sink.lock()
                            .expect("calls")
                            .push(json!([String::from_utf8_lossy(&hook), rest]));
                        Value::Null
                    }),
                    accepted_args: 99,
                },
            );
            let mut properties = PhpArray::new();
            put(
                &mut properties,
                "comment_ID",
                value_in(field(input, "comment_id")?)?,
            );
            put(
                &mut properties,
                "comment_type",
                Value::String(hex_bytes(field(input, "comment_type")?)?),
            );
            let comment = Value::Object {
                class: "WP_Comment".into(),
                properties,
            };
            wp_transition_comment_status(
                &mut ctx,
                &value_in(field(input, "new")?)?,
                &value_in(field(input, "old")?)?,
                &comment,
            );
            let calls = log.lock().expect("calls").clone();
            Ok(Json::Array(calls))
        }
        "_clear_modified_cache_on_transition_comment_status" => {
            let zones = ["server", "gmt", "blog", "other"];
            let primed: Vec<&str> = field(input, "primed")?
                .as_array()
                .ok_or("primed")?
                .iter()
                .filter_map(Json::as_str)
                .collect();
            let key =
                |zone: &str| Value::String(format!("lastcommentmodified:{zone}").into_bytes());
            for zone in &primed {
                let _ = ctx
                    .cache
                    .set(&key(zone), Value::String(b"X".to_vec()), b"timeinfo", 0);
            }
            let clear = modified_cache_keys_to_clear(
                &value_in(field(input, "new")?)?,
                &value_in(field(input, "old")?)?,
            );
            for name in clear {
                let _ = ctx
                    .cache
                    .delete(&Value::String(name.as_bytes().to_vec()), b"timeinfo");
            }
            let left: Vec<bool> = zones
                .iter()
                .map(|zone| {
                    ctx.cache
                        .get(&key(zone), b"timeinfo", false)
                        .map(|lookup| lookup.found)
                        .unwrap_or(false)
                })
                .collect();
            Ok(json!(left))
        }
        "_close_comments_for_old_post" => {
            install_filter(
                &mut ctx,
                "close_comments_for_post_types",
                field(input, "filter")?,
                1,
                &calls,
            )?;
            let post_type = hex_bytes(field(input, "post_type")?)?;
            let post_date_gmt = hex_bytes(field(input, "post_date_gmt")?)?;
            let result = close_comments_for_old_post(
                &mut ctx,
                value_in(field(input, "open")?)?,
                &CloseCheckPost {
                    post_type: &post_type,
                    post_date_gmt: &post_date_gmt,
                },
                &value_in(field(input, "close_old")?)?,
                &value_in(field(input, "days")?)?,
                now(),
            );
            Ok(observed(&result, &calls))
        }
        "_close_comments_for_old_posts" => {
            install_filter(
                &mut ctx,
                "close_comments_for_post_types",
                field(input, "filter")?,
                1,
                &calls,
            )?;
            let mut posts = Vec::new();
            for post in field(input, "posts")?.as_array().ok_or("posts")? {
                posts.push((
                    hex_bytes(field(post, "post_type")?)?,
                    hex_bytes(field(post, "post_date_gmt")?)?,
                    hex_bytes(field(post, "comment_status")?)?,
                    hex_bytes(field(post, "ping_status")?)?,
                ));
            }
            let first = posts.first().map(|p| CloseCheckPost {
                post_type: &p.0,
                post_date_gmt: &p.1,
            });
            let closed = close_comments_for_old_posts(
                &mut ctx,
                first.as_ref(),
                field(input, "singular")?.as_bool().unwrap_or(false),
                &value_in(field(input, "close_old")?)?,
                &value_in(field(input, "days")?)?,
                now(),
            );
            let mut out = PhpArray::new();
            for (n, post) in posts.iter().enumerate() {
                let (comment_status, ping_status) = if n == 0 && closed {
                    (b"closed".to_vec(), b"closed".to_vec())
                } else {
                    (post.2.clone(), post.3.clone())
                };
                let mut pair = PhpArray::new();
                pair.insert(Key::Int(0), Value::String(comment_status));
                pair.insert(Key::Int(1), Value::String(ping_status));
                out.insert(Key::Int(n as i64), Value::Array(pair));
            }
            Ok(observed(&Value::Array(out), &calls))
        }
        "get_comment_pages_count" => {
            let list = |name: &str| -> Result<Vec<Value>, String> {
                field(input, name)?
                    .as_array()
                    .ok_or_else(|| format!("{name} must be a list"))?
                    .iter()
                    .map(value_in)
                    .collect()
            };
            let comments = match field(input, "comments")? {
                Json::Null => None,
                _ => Some(list("comments")?),
            };
            let query_comments = list("query_comments")?;
            let threaded = match field(input, "threaded")? {
                Json::Null => None,
                v => Some(value_in(v)?),
            };
            let query_max = value_in(field(input, "max_pages")?)?;
            let query_var = match field(input, "query_per_page")? {
                Json::Null => Value::String(Vec::new()),
                v => value_in(v)?,
            };
            let options = [
                ("page_comments", value_in(field(input, "page_comments")?)?),
                (
                    "comments_per_page",
                    value_in(field(input, "option_per_page")?)?,
                ),
                (
                    "thread_comments",
                    value_in(field(input, "thread_comments")?)?,
                ),
            ];
            let result = get_comment_pages_count(
                &CommentPagesInput {
                    comments: comments.as_deref(),
                    per_page: field(input, "per_page")?.as_i64(),
                    threaded: threaded.as_ref(),
                    query_max_num_comment_pages: &query_max,
                    query_comments: &query_comments,
                    query_var_comments_per_page: &query_var,
                },
                |name| {
                    options
                        .iter()
                        .find(|(n, _)| *n == name)
                        .map_or(Value::Bool(false), |(_, v)| v.clone())
                },
            );
            Ok(observed(&result, &calls))
        }
        "wp_maybe_disable_outgoing_pings_for_environment" => {
            install_filter(
                &mut ctx,
                "wp_should_disable_pings_for_environment",
                field(input, "filter")?,
                2,
                &calls,
            )?;
            let names = [
                "do_all_pingbacks",
                "do_all_enclosures",
                "do_all_trackbacks",
                "generic_ping",
            ];
            for name in names {
                ctx.hooks.add(
                    "do_all_pings",
                    name,
                    10,
                    Callback {
                        function: Arc::new(|_, _| Value::Null),
                        accepted_args: 0,
                    },
                );
            }
            wp_maybe_disable_outgoing_pings_for_environment(&mut ctx, b"production");
            let left: Vec<Value> = names
                .iter()
                .map(|n| {
                    Value::Bool(
                        ctx.hooks
                            .has_action("do_all_pings", Some(n), None)
                            .to_bool(),
                    )
                })
                .collect();
            let mut list = PhpArray::new();
            for (i, v) in left.into_iter().enumerate() {
                list.insert(Key::Int(i as i64), v);
            }
            Ok(observed(&Value::Array(list), &calls))
        }
        "wp_defer_comment_counting" | "wp_update_comment_count" => {
            let mut state = CommentCounting::default();
            let log: Arc<Mutex<Vec<i64>>> = Arc::default();
            let sink = Arc::clone(&log);
            // clean_post_cache() drops the cached post, so a second update finds none.
            let mut live = vec![990001i64, 990002];
            let mut update_now = move |id: &Value| {
                let id = id.to_int();
                match live.iter().position(|p| *p == id) {
                    Some(at) => {
                        live.remove(at);
                        sink.lock().expect("log").push(id);
                        true
                    }
                    None => false,
                }
            };
            let mut results = Vec::new();
            for step in field(input, "steps")?.as_array().ok_or("steps")? {
                let step = step.as_array().ok_or("step")?;
                if step[0].as_str() == Some("defer") {
                    results.push(json!(wp_defer_comment_counting(
                        &mut state,
                        step[1].as_bool(),
                        &mut update_now,
                    )));
                } else {
                    let result = wp_update_comment_count(
                        &mut state,
                        &value_in(&step[1])?,
                        step[2].as_bool().unwrap_or(false),
                        &mut update_now,
                    );
                    results.push(transport(&result));
                }
            }
            wp_defer_comment_counting(&mut state, Some(false), &mut update_now);
            let calls = log.lock().expect("log").clone();
            Ok(json!({"results": results, "calls": calls}))
        }
        "wp_strip_inline_note_markers" => {
            let html = hex_bytes(field(input, "html")?)?;
            let out = wprs_blocks::render::wp_strip_inline_note_markers(html);
            Ok(observed(&Value::String(out), &calls))
        }
        "wp_check_widget_editor_deps" => {
            let handles = |key: &str| -> Result<Vec<String>, String> {
                Ok(field(input, key)?
                    .as_array()
                    .ok_or("handles")?
                    .iter()
                    .filter_map(|h| h.as_str().map(str::to_owned))
                    .collect())
            };
            let (scripts, styles) = (handles("scripts")?, handles("styles")?);
            install_action(&mut ctx, "doing_it_wrong_run", 3, &calls);
            wprs_model::widgets_api::wp_check_widget_editor_deps(
                &mut ctx,
                &|h| scripts.iter().any(|s| s == h),
                &|h| styles.iter().any(|s| s == h),
                false,
            );
            Ok(observed(&Value::Null, &calls))
        }
        "check_comment_flood_db" => {
            for priority in field(input, "pre")?.as_array().ok_or("pre")? {
                ctx.hooks.add(
                    "wp_is_comment_flood",
                    "wp_check_comment_flood",
                    priority.as_i64().ok_or("priority")?,
                    Callback {
                        function: Arc::new(|_, args| args.first().cloned().unwrap_or(Value::Null)),
                        accepted_args: 5,
                    },
                );
            }
            for _ in 0..field(input, "times")?.as_i64().ok_or("times")? {
                check_comment_flood_db(&mut ctx);
            }
            let mut seen = Vec::new();
            for priority in [5, 10, 15] {
                seen.push(ctx.hooks.has(
                    "wp_is_comment_flood",
                    Some("wp_check_comment_flood"),
                    Some(priority),
                ));
            }
            seen.push(
                ctx.hooks
                    .has("wp_is_comment_flood", Some("wp_check_comment_flood"), None),
            );
            seen.push(ctx.hooks.has("wp_is_comment_flood", None, None));
            seen.push(Value::Int(
                ctx.hooks.callback_count("wp_is_comment_flood") as i64
            ));
            let mut list = PhpArray::new();
            for (i, v) in seen.into_iter().enumerate() {
                list.insert(Key::Int(i as i64), v);
            }
            Ok(observed(&Value::Array(list), &calls))
        }
        "wp_create_initial_comment_meta" => {
            if field(input, "pre")?.as_bool() == Some(true) {
                let mut old = PhpArray::new();
                put(&mut old, "type", Value::String(b"integer".to_vec()));
                put(&mut old, "description", Value::String(b"old".to_vec()));
                wprs_model::meta_api::register_meta(
                    &mut ctx,
                    "comment",
                    "_wp_note_status",
                    Value::Array(old),
                    false,
                    Value::Null,
                    false,
                );
            }
            wp_create_initial_comment_meta(&mut ctx);
            let keys = wprs_model::meta_api::get_registered_meta_keys(&mut ctx, "comment", "");
            Ok(observed(&Value::Array(keys), &calls))
        }
        "wp_check_comment_flood" => {
            ctx.hooks.add(
                "comment_flood_filter",
                "wp_throttle_comment_flood",
                10,
                Callback {
                    function: Arc::new(|_, args| {
                        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
                        wp_throttle_comment_flood(&arg(0), &arg(1), &arg(2))
                    }),
                    accepted_args: 3,
                },
            );
            install_filter(
                &mut ctx,
                "comment_flood_filter",
                field(input, "filter")?,
                3,
                &calls,
            )?;
            if field(input, "listen")?.as_bool() == Some(true) {
                install_action(&mut ctx, "comment_flood_trigger", 2, &calls);
            }
            let is_flood = value_in(field(input, "is_flood")?)?;
            let date = hex_bytes(field(input, "date")?)?;
            let lasttime = match field(input, "lasttime")? {
                Json::Null => None,
                v => Some(hex_bytes(v)?),
            };
            let result = wp_check_comment_flood(
                &mut ctx,
                &FloodCheck {
                    is_flood: &is_flood,
                    can_moderate: field(input, "can_moderate")?.as_bool().unwrap_or(false),
                    avoid_die: field(input, "avoid_die")?.as_bool().unwrap_or(false),
                    date: &date,
                    lasttime: lasttime.as_deref(),
                },
            )
            .map_err(|_| "wp_die reached".to_string())?;
            Ok(observed(&result, &calls))
        }
        _ => Err(format!("unknown comment_api vector {function}")),
    }
}
