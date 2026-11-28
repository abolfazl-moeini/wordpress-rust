//! Differential vector replay for `wp-includes/post.php` core API helpers.

mod fields;
mod types;

use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::{collections::HashMap, sync::Arc};
use wprs_cache::ObjectCache;
use wprs_formatting::time::SiteZone;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::{
    meta_api::{
        _wp_register_meta_args_allowed_list, MetaApiContext, MetaRegistry, MetaRow,
        registered_meta_key_exists,
    },
    post_api::{
        _count_posts_cache_key, _page_traverse_name, _truncate_post_slug, _wp_relative_upload_path,
        PageNode, PostStatusRegistry, PostTypeSupports, add_post_type_support,
        get_all_post_type_supports, get_extended, get_page_children, get_page_hierarchy,
        get_page_statuses, get_post_mime_types, get_post_stati, get_post_status_object,
        get_post_statuses, get_post_type_object, get_post_types_by_support,
        is_post_status_viewable, is_post_type_hierarchical, post_type_exists, register_post_meta,
        register_post_status, remove_post_type_support, unregister_post_meta,
        wp_cache_set_posts_last_changed, wp_match_mime_types, wp_post_mime_type_where,
        wp_resolve_post_date,
    },
};
use wprs_php::{Key, PhpArray, Value};

pub(super) fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn hex_bytes(v: &Json) -> Result<Vec<u8>, String> {
    let s = v.as_str().ok_or("expected hex string")?;
    decode_hex(s)
}

fn hex_out(b: &[u8]) -> Json {
    let mut s = String::with_capacity(b.len() * 2);
    for &byte in b {
        use std::fmt::Write;
        let _ = write!(&mut s, "{byte:02x}");
    }
    Json::String(s)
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
                    let val = value_in(&pair[1])?;
                    arr.insert(k, val);
                }
                return Ok(Value::Array(arr));
            }
            Err("unknown object transport".into())
        }
        Json::Array(_) => Err("unexpected raw json array".into()),
    }
}

fn php_array_in(v: &Json) -> Result<PhpArray, String> {
    match value_in(v)? {
        Value::Array(a) => Ok(a),
        _ => Ok(PhpArray::new()),
    }
}

fn pages_in(v: &Json) -> Result<Vec<PageNode>, String> {
    let arr = v.as_array().ok_or("expected pages array")?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let id = item.get("id").and_then(Json::as_i64).unwrap_or(0);
        let post_parent = item.get("parent").and_then(Json::as_i64).unwrap_or(0);
        let post_name = hex_bytes(item.get("name").ok_or("missing page name")?)?;
        out.push(PageNode {
            id,
            post_parent,
            post_name,
        });
    }
    Ok(out)
}

#[derive(Default)]
struct PostVecCtx {
    hooks: Hooks<Self>,
    cache: ObjectCache,
    meta_registry: MetaRegistry,
}

impl PostVecCtx {
    fn new_with_default_hooks() -> Self {
        let mut ctx = Self::default();
        ctx.hooks.add(
            "register_meta_args",
            "_wp_register_meta_args_allowed_list",
            10,
            Callback {
                function: Arc::new(|_, args| {
                    let a = match args.first() {
                        Some(Value::Array(arr)) => arr,
                        _ => return args.first().cloned().unwrap_or(Value::Null),
                    };
                    let d = match args.get(1) {
                        Some(Value::Array(arr)) => arr,
                        _ => return Value::Array(a.clone()),
                    };
                    Value::Array(_wp_register_meta_args_allowed_list(a, d))
                }),
                accepted_args: 2,
            },
        );
        ctx
    }
}

impl HookContext for PostVecCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl MetaApiContext for PostVecCtx {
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
    fn meta_update_by_mid(
        &mut self,
        _meta_type: &str,
        _meta_id: i64,
        _meta_key: &[u8],
        _meta_value: &[u8],
    ) -> bool {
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

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    match function {
        "post_type_exists" => {
            let pt = value_in(input.get("post_type").unwrap_or(&Json::Null))?;
            Ok(Json::Bool(post_type_exists(&pt)))
        }
        "is_post_type_hierarchical" => {
            let pt = value_in(input.get("post_type").unwrap_or(&Json::Null))?;
            Ok(Json::Bool(is_post_type_hierarchical(&pt)))
        }
        "get_post_type_object" => {
            let pt = value_in(input.get("post_type").unwrap_or(&Json::Null))?;
            match get_post_type_object(&pt) {
                None => Ok(Json::Null),
                Some(obj) => Ok(json!({
                    "name": obj.name,
                    "public": obj.public,
                    "publicly_queryable": obj.publicly_queryable,
                    "exclude_from_search": obj.exclude_from_search,
                    "hierarchical": obj.hierarchical,
                    "query_var": match obj.query_var {
                        Some(qv) => Json::String(qv.to_string()),
                        None => Json::Bool(false),
                    },
                    "has_archive": obj.has_archive,
                    "_builtin": obj.builtin,
                })),
            }
        }
        "add_post_type_support" => {
            let mut supports = PostTypeSupports::initial();
            let pt = hex_bytes(input.get("post_type").ok_or("missing post_type")?)?;
            let feature = value_in(input.get("feature").unwrap_or(&Json::Null))?;
            let mut args = Vec::new();
            if let Some(arr) = input.get("args").and_then(Json::as_array) {
                for a in arr {
                    args.push(value_in(a)?);
                }
            }
            add_post_type_support(&mut supports, &pt, &feature, &args);
            Ok(transport(&Value::Array(get_all_post_type_supports(
                &supports, &pt,
            ))))
        }
        "remove_post_type_support" => {
            let mut supports = PostTypeSupports::initial();
            let pt = hex_bytes(input.get("post_type").ok_or("missing post_type")?)?;
            let feature = hex_bytes(input.get("feature").ok_or("missing feature")?)?;
            remove_post_type_support(&mut supports, &pt, &feature);
            Ok(transport(&Value::Array(get_all_post_type_supports(
                &supports, &pt,
            ))))
        }
        "get_all_post_type_supports" => {
            let supports = PostTypeSupports::initial();
            let pt = hex_bytes(input.get("post_type").ok_or("missing post_type")?)?;
            Ok(transport(&Value::Array(get_all_post_type_supports(
                &supports, &pt,
            ))))
        }
        "get_post_types_by_support" => {
            let supports = PostTypeSupports::initial();
            let feature = value_in(input.get("feature").unwrap_or(&Json::Null))?;
            let operator = hex_bytes(input.get("operator").ok_or("missing operator")?)?;
            let list = get_post_types_by_support(&supports, &feature, &operator);
            let mut arr = PhpArray::new();
            for (i, item) in list.into_iter().enumerate() {
                arr.insert(Key::Int(i as i64), Value::String(item));
            }
            Ok(transport(&Value::Array(arr)))
        }
        "register_post_status" => {
            let mut ctx = PostVecCtx::default();
            let mut reg = PostStatusRegistry::initial();
            let status = hex_bytes(input.get("status").ok_or("missing status")?)?;
            let args = value_in(input.get("args").unwrap_or(&Json::Null))?;
            let obj = register_post_status(&mut ctx, &mut reg, &status, &args);
            Ok(transport(&Value::Array(obj)))
        }
        "get_post_status_object" => {
            let reg = PostStatusRegistry::initial();
            let status = value_in(input.get("status").unwrap_or(&Json::Null))?;
            match get_post_status_object(&reg, &status) {
                None => Ok(Json::Null),
                Some(obj) => Ok(transport(&Value::Array(obj))),
            }
        }
        "get_post_stati" => {
            let reg = PostStatusRegistry::initial();
            let args = php_array_in(input.get("args").unwrap_or(&Json::Null))?;
            let output = hex_bytes(input.get("output").ok_or("missing output")?)?;
            let operator = hex_bytes(input.get("operator").ok_or("missing operator")?)?;
            let res = get_post_stati(&reg, &args, &output, &operator);
            Ok(transport(&Value::Array(res)))
        }
        "get_post_statuses" => Ok(transport(&Value::Array(get_post_statuses()))),
        "get_page_statuses" => Ok(transport(&Value::Array(get_page_statuses()))),
        "is_post_status_viewable" => {
            let mut ctx = PostVecCtx::default();
            let reg = PostStatusRegistry::initial();
            let status = value_in(input.get("status").unwrap_or(&Json::Null))?;
            if let Some(fv) = input.get("filter_val")
                && !fv.is_null()
            {
                let ret = value_in(fv)?;
                ctx.hooks.add(
                    "is_post_status_viewable",
                    "post_api_test_viewable",
                    10,
                    Callback {
                        function: Arc::new(move |_c: &mut PostVecCtx, _args| ret.clone()),
                        accepted_args: 2,
                    },
                );
            }
            Ok(Json::Bool(is_post_status_viewable(&mut ctx, &reg, &status)))
        }
        "register_post_meta" => {
            let mut ctx = PostVecCtx::new_with_default_hooks();
            let pt = String::from_utf8_lossy(&hex_bytes(
                input.get("post_type").ok_or("missing post_type")?,
            )?)
            .into_owned();
            let key = String::from_utf8_lossy(&hex_bytes(
                input.get("meta_key").ok_or("missing meta_key")?,
            )?)
            .into_owned();
            let args = php_array_in(input.get("args").unwrap_or(&Json::Null))?;
            let ok = register_post_meta(&mut ctx, &pt, &key, &args);
            let reg = registered_meta_key_exists(&mut ctx, "post", &key, &pt);
            Ok(json!({ "ok": ok, "registered": reg }))
        }
        "unregister_post_meta" => {
            let mut ctx = PostVecCtx::new_with_default_hooks();
            let pt = String::from_utf8_lossy(&hex_bytes(
                input.get("post_type").ok_or("missing post_type")?,
            )?)
            .into_owned();
            let key = String::from_utf8_lossy(&hex_bytes(
                input.get("meta_key").ok_or("missing meta_key")?,
            )?)
            .into_owned();
            let pre = input
                .get("pre_register")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            if pre {
                register_post_meta(&mut ctx, &pt, &key, &PhpArray::new());
            }
            let ok = unregister_post_meta(&mut ctx, &pt, &key);
            let still = registered_meta_key_exists(&mut ctx, "post", &key, &pt);
            Ok(json!({ "ok": ok, "still_registered": still }))
        }
        "_count_posts_cache_key" => {
            let pt = hex_bytes(input.get("type").ok_or("missing type")?)?;
            let perm = hex_bytes(input.get("perm").ok_or("missing perm")?)?;
            let user_id = input.get("user_id").and_then(Json::as_u64).unwrap_or(0);
            let can_read_private = input
                .get("can_read_private")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            Ok(hex_out(&_count_posts_cache_key(
                &pt,
                &perm,
                user_id,
                can_read_private,
            )))
        }
        "get_post_mime_types" => {
            let mut ctx = PostVecCtx::default();
            if input
                .get("add_custom")
                .and_then(Json::as_bool)
                .unwrap_or(false)
            {
                ctx.hooks.add(
                    "post_mime_types",
                    "post_api_test_mimes",
                    10,
                    Callback {
                        function: Arc::new(|_c: &mut PostVecCtx, args| {
                            let mut a = match args.first() {
                                Some(Value::Array(a)) => a.clone(),
                                _ => PhpArray::new(),
                            };
                            let mut entry = PhpArray::new();
                            entry.insert(Key::Int(0), Value::String("Custom".as_bytes().to_vec()));
                            entry.insert(
                                Key::Int(1),
                                Value::String("Manage Custom".as_bytes().to_vec()),
                            );
                            a.insert(
                                Key::from_bytes("custom/x".as_bytes().to_vec()),
                                Value::Array(entry),
                            );
                            Value::Array(a)
                        }),
                        accepted_args: 1,
                    },
                );
            }
            Ok(transport(&Value::Array(get_post_mime_types(&mut ctx))))
        }
        "wp_match_mime_types" => {
            let wild = value_in(input.get("wild").unwrap_or(&Json::Null))?;
            let real = value_in(input.get("real").unwrap_or(&Json::Null))?;
            Ok(transport(&Value::Array(wp_match_mime_types(&wild, &real))))
        }
        "wp_post_mime_type_where" => {
            let mimes = value_in(input.get("mimes").unwrap_or(&Json::Null))?;
            let alias = hex_bytes(input.get("alias").ok_or("missing alias")?)?;
            Ok(hex_out(&wp_post_mime_type_where(&mimes, &alias)))
        }
        "get_extended" => {
            let post = hex_bytes(input.get("post").ok_or("missing post")?)?;
            Ok(transport(&Value::Array(get_extended(&post))))
        }
        "_wp_relative_upload_path" => {
            let mut ctx = PostVecCtx::default();
            let path = hex_bytes(input.get("path").ok_or("missing path")?)?;
            if let Some(prefix_hex) = input.get("filter_prefix").and_then(Json::as_str) {
                let prefix = decode_hex(prefix_hex)?;
                ctx.hooks.add(
                    "_wp_relative_upload_path",
                    "post_api_test_relpath",
                    10,
                    Callback {
                        function: Arc::new(move |_c: &mut PostVecCtx, args| {
                            let mut out = prefix.clone();
                            if let Some(v) = args.first() {
                                out.extend_from_slice(&v.to_string_bytes());
                            }
                            Value::String(out)
                        }),
                        accepted_args: 2,
                    },
                );
            }
            let res = _wp_relative_upload_path(&mut ctx, &path, b"/var/www/uploads");
            Ok(transport(&res))
        }
        "_truncate_post_slug" => {
            let slug = hex_bytes(input.get("slug").ok_or("missing slug")?)?;
            let length = input.get("length").and_then(Json::as_i64).unwrap_or(200);
            Ok(hex_out(&_truncate_post_slug(&slug, length)))
        }
        "get_page_children" => {
            let page_id = input.get("page_id").and_then(Json::as_i64).unwrap_or(0);
            let pages = pages_in(input.get("pages").ok_or("missing pages")?)?;
            let ids: Vec<i64> = get_page_children(page_id, &pages)
                .into_iter()
                .map(|p| p.id)
                .collect();
            Ok(json!(ids))
        }
        "get_page_hierarchy" => {
            let page_id = input.get("page_id").and_then(Json::as_i64).unwrap_or(0);
            let pages = pages_in(input.get("pages").ok_or("missing pages")?)?;
            Ok(transport(&Value::Array(get_page_hierarchy(
                &pages, page_id,
            ))))
        }
        "_page_traverse_name" => {
            let page_id = input.get("page_id").and_then(Json::as_i64).unwrap_or(0);
            let pages = pages_in(input.get("pages").ok_or("missing pages")?)?;
            let mut children: HashMap<i64, Vec<&PageNode>> = HashMap::new();
            for p in &pages {
                children.entry(p.post_parent).or_default().push(p);
            }
            let mut result = PhpArray::new();
            _page_traverse_name(page_id, &children, &mut result);
            Ok(transport(&Value::Array(result)))
        }
        "wp_resolve_post_date" => {
            let post_date = hex_bytes(input.get("post_date").ok_or("missing post_date")?)?;
            let post_date_gmt =
                hex_bytes(input.get("post_date_gmt").ok_or("missing post_date_gmt")?)?;
            let tz_bytes = hex_bytes(input.get("tz").ok_or("missing tz")?)?;
            let tz_str = String::from_utf8_lossy(&tz_bytes);
            let (site_zone, gmt_offset) = if tz_str.is_empty() || tz_str == "UTC" {
                (SiteZone::Fixed(0), 0.0)
            } else if let Ok(tz) = tz_str.parse::<chrono_tz::Tz>() {
                (SiteZone::Named(tz), 0.0)
            } else {
                (SiteZone::Fixed(0), 0.0)
            };
            let res = wp_resolve_post_date(
                &post_date,
                &post_date_gmt,
                site_zone,
                gmt_offset,
                1_700_000_000,
            );
            Ok(transport(&res))
        }
        "wp_cache_set_posts_last_changed" => {
            let mut ctx = PostVecCtx::default();
            let prev_val = match input.get("prev").and_then(Json::as_str) {
                Some(h) => Value::String(decode_hex(h)?),
                None => Value::Bool(false),
            };
            let mut captured_group: Vec<u8> = Vec::new();
            let captured_group_ptr = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
            let captured_prev_ptr = std::sync::Arc::new(std::sync::Mutex::new(Value::Null));
            let cg = captured_group_ptr.clone();
            let cp = captured_prev_ptr.clone();
            ctx.hooks.add(
                "wp_cache_set_last_changed",
                "post_api_test_last_changed",
                10,
                Callback {
                    function: Arc::new(move |_c: &mut PostVecCtx, args| {
                        if let Some(g) = args.first() {
                            *cg.lock().unwrap() = g.to_string_bytes();
                        }
                        if let Some(p) = args.get(2) {
                            *cp.lock().unwrap() = p.clone();
                        }
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );
            let fake_time = b"0.12345600 1700000000".to_vec();
            let mut stored = Value::Null;
            let out_time = wp_cache_set_posts_last_changed(
                &mut ctx,
                fake_time,
                |_| prev_val.clone(),
                |_, v| stored = v,
            );
            captured_group.extend_from_slice(&captured_group_ptr.lock().unwrap());
            let captured_prev = captured_prev_ptr.lock().unwrap().clone();
            let stored_matches = stored == Value::String(out_time);
            Ok(json!({
                "stored_matches": stored_matches,
                "group": hex_out(&captured_group),
                "prev": transport(&captured_prev),
            }))
        }
        "sanitize_post_field"
        | "sanitize_post"
        | "get_post_field"
        | "get_post_status"
        | "get_post_type"
        | "get_post_mime_type"
        | "wp_get_post_parent_id"
        | "get_attached_file"
        | "wp_get_attachment_caption"
        | "wp_get_attachment_metadata"
        | "wp_attachment_is"
        | "get_post_custom_keys"
        | "get_post_custom_values"
        | "get_enclosed"
        | "get_pung"
        | "get_page_uri"
        | "get_post_ancestors"
        | "get_to_ping"
        | "update_post_cache"
        | "wp_get_attachment_url"
        | "wp_get_original_image_url"
        | "clean_attachment_cache"
        | "is_post_publicly_viewable"
        | "wp_transition_post_status" => fields::replay(function, input),
        "update_postmeta_cache" => {
            let mut ctx = PostVecCtx::new_with_default_hooks();
            for p in input
                .get("primed")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
            {
                let id = p.get("id").and_then(Json::as_i64).ok_or("missing id")?;
                let mut values = PhpArray::new();
                values.insert(Key::Int(0), Value::String(hex_bytes(&p["value"])?));
                let mut meta = PhpArray::new();
                meta.insert(Key::from_bytes(hex_bytes(&p["key"])?), Value::Array(values));
                let _ = ctx
                    .cache
                    .set(&Value::Int(id), Value::Array(meta), b"post_meta", 0);
            }
            let ids = value_in(input.get("ids").unwrap_or(&Json::Null))?;
            let res = wprs_model::post_cache::update_postmeta_cache(&mut ctx, &ids);
            let mut after = Vec::new();
            for id in input
                .get("touched")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .filter_map(Json::as_i64)
            {
                let got = match ctx.cache.get(&Value::Int(id), b"post_meta", false) {
                    Ok(l) if l.found => l.value,
                    _ => Value::Bool(false),
                };
                after.push(json!([id, transport(&got)]));
            }
            Ok(json!({ "result": transport(&res), "after": after }))
        }
        "wp_create_initial_post_meta" => {
            let mut ctx = PostVecCtx::new_with_default_hooks();
            if input.get("pre").and_then(Json::as_bool).unwrap_or(false) {
                let mut old = PhpArray::new();
                old.insert(
                    Key::from_bytes(b"type".to_vec()),
                    Value::String(b"integer".to_vec()),
                );
                old.insert(
                    Key::from_bytes(b"description".to_vec()),
                    Value::String(b"old".to_vec()),
                );
                register_post_meta(&mut ctx, "wp_block", "wp_pattern_sync_status", &old);
            }
            wprs_model::post_cache::wp_create_initial_post_meta(&mut ctx);
            let keys = wprs_model::meta_api::get_registered_meta_keys(&mut ctx, "post", "wp_block");
            Ok(transport(&Value::Array(keys)))
        }
        "get_post_type_labels" | "get_post_type_capabilities" | "_post_type_meta_capabilities" => {
            types::replay(function, input)
        }
        _ => Err(format!("unknown post_api vector {function}")),
    }
}
