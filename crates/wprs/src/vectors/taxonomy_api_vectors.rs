//! Differential vector replay for `wp-includes/taxonomy.php` core API helpers
//! and `wp-includes/post.php::_get_custom_object_labels`.

use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};
use wprs_cache::ObjectCache;
use wprs_formatting::{entities::EntityTables, escaping::EscapeContext, utf8::Utf8Context};
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::{
    meta_api::{
        _wp_register_meta_args_allowed_list, MetaApiContext, MetaRegistry, MetaRow,
        registered_meta_key_exists,
    },
    meta_lazyloader::{LazyloaderContext, MetadataLazyloader},
    taxonomy_api::{
        _get_custom_object_labels, _get_term_children, DeferTermCountingState, GetTermError,
        InitialTaxonomyEnv, TaxonomyRegistry, TermNode, clean_object_term_cache,
        create_initial_taxonomies, get_object_term_cache, get_taxonomies, get_taxonomy_labels,
        get_term, get_term_field, get_term_to_edit, is_object_in_taxonomy,
        is_taxonomy_hierarchical, is_taxonomy_viewable, is_term_publicly_viewable, new_wp_term,
        register_taxonomy, register_taxonomy_for_object_type, register_term_meta, sanitize_term,
        sanitize_term_field, taxonomy_exists, term_is_ancestor_of, unregister_taxonomy,
        unregister_taxonomy_for_object_type, unregister_term_meta, update_term_cache,
        wp_cache_set_terms_last_changed, wp_check_term_meta_support_prefilter,
        wp_defer_term_counting, wp_get_split_term, wp_get_split_terms,
        wp_get_term_taxonomy_parent_id, wp_lazyload_term_meta,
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
                    let val = value_in(&pair[1])?;
                    arr.insert(k, val);
                }
                return Ok(Value::Array(arr));
            }
            Err(format!("unsupported value_in object: {v}"))
        }
        Json::Array(items) => {
            let mut arr = PhpArray::new();
            for (idx, item) in items.iter().enumerate() {
                arr.insert(Key::Int(idx as i64), value_in(item)?);
            }
            Ok(Value::Array(arr))
        }
    }
}

fn php_array_in(v: &Json) -> Result<PhpArray, String> {
    match value_in(v)? {
        Value::Array(a) => Ok(a),
        _ => Ok(PhpArray::new()),
    }
}

#[derive(Debug)]
struct VecErr;
impl std::fmt::Display for VecErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("vector context error")
    }
}
impl std::error::Error for VecErr {}

#[derive(Default)]
struct TaxVecCtx {
    hooks: Hooks<Self>,
    cache: ObjectCache,
    meta_registry: MetaRegistry,
    lazyloader: MetadataLazyloader,
    entities: EntityTables,
    utf8_cache: Option<bool>,
}

impl TaxVecCtx {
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

impl HookContext for TaxVecCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl Utf8Context for TaxVecCtx {
    type Error = VecErr;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8_cache
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for TaxVecCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl MetaApiContext for TaxVecCtx {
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

impl LazyloaderContext for TaxVecCtx {
    fn metadata_lazyloader(&mut self) -> &mut MetadataLazyloader {
        &mut self.lazyloader
    }
}

/// `new WP_Term( (object) $props )`: declared property defaults in declaration
/// order, then the supplied properties.
fn wp_term(supplied: PhpArray) -> Value {
    let mut properties = PhpArray::new();
    put(&mut properties, "term_id", Value::Null);
    put(&mut properties, "name", Value::String(Vec::new()));
    put(&mut properties, "slug", Value::String(Vec::new()));
    put(&mut properties, "term_group", Value::String(Vec::new()));
    put(&mut properties, "term_taxonomy_id", Value::Int(0));
    put(&mut properties, "taxonomy", Value::String(Vec::new()));
    put(&mut properties, "description", Value::String(Vec::new()));
    put(&mut properties, "parent", Value::Int(0));
    put(&mut properties, "count", Value::Int(0));
    put(&mut properties, "filter", Value::String(b"raw".to_vec()));
    for (key, value) in supplied.iter() {
        properties.insert(key.clone(), value.clone());
    }
    Value::Object {
        class: "WP_Term".to_owned(),
        properties,
    }
}

/// `json_encode( WP_Error )`: public properties only.
fn wp_error_json(properties: &PhpArray) -> Json {
    let mut errors = serde_json::Map::new();
    if let Some(Value::Array(codes)) = properties.get_bytes(b"errors") {
        for (code, messages) in codes.iter() {
            let name = match code {
                Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                Key::Int(i) => i.to_string(),
            };
            let list: Vec<Json> = match messages {
                Value::Array(m) => m
                    .iter()
                    .map(|(_, v)| json!(String::from_utf8_lossy(&v.to_string_bytes())))
                    .collect(),
                _ => Vec::new(),
            };
            errors.insert(name, Json::Array(list));
        }
    }
    let errors = if errors.is_empty() {
        Json::Array(Vec::new())
    } else {
        Json::Object(errors)
    };
    json!({"errors": errors, "error_data": []})
}

fn nodes_in(v: &Json) -> Result<Vec<TermNode>, String> {
    let arr = v.as_array().ok_or("expected nodes array")?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let term_id = item.get("id").and_then(Json::as_i64).unwrap_or(0);
        let parent = item.get("parent").and_then(Json::as_i64).unwrap_or(0);
        out.push(TermNode { term_id, parent });
    }
    Ok(out)
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    match function {
        "taxonomy_exists" => {
            let reg = TaxonomyRegistry::with_core_defaults();
            let tax = value_in(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            Ok(json!(taxonomy_exists(&reg, &tax)))
        }
        "is_taxonomy_hierarchical" => {
            let reg = TaxonomyRegistry::with_core_defaults();
            let tax = value_in(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            Ok(json!(is_taxonomy_hierarchical(&reg, &tax)))
        }
        "is_taxonomy_viewable" => {
            let reg = TaxonomyRegistry::with_core_defaults();
            let tax = if let Some(pq) = input.get("obj_publicly_queryable").and_then(Json::as_bool)
            {
                let mut properties = PhpArray::new();
                put(&mut properties, "publicly_queryable", Value::Bool(pq));
                Value::Object {
                    class: "WP_Taxonomy".to_owned(),
                    properties,
                }
            } else {
                value_in(input.get("taxonomy").ok_or("missing taxonomy")?)?
            };
            Ok(json!(is_taxonomy_viewable(&reg, &tax)))
        }
        "get_taxonomies" => {
            let reg = TaxonomyRegistry::with_core_defaults();
            let args = php_array_in(input.get("args").ok_or("missing args")?)?;
            let output = hex_bytes(input.get("output").ok_or("missing output")?)?;
            let operator = hex_bytes(input.get("operator").ok_or("missing operator")?)?;
            let res = get_taxonomies(&reg, &args, &output, &operator);
            if output == b"names" {
                Ok(transport(&Value::Array(res)))
            } else {
                let mut out = serde_json::Map::new();
                for (k, v) in res.iter() {
                    let ks = match k {
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        Key::Int(i) => i.to_string(),
                    };
                    if let Value::Object { properties, .. } = v {
                        let name = properties
                            .get_bytes(b"name")
                            .map(Value::to_string_bytes)
                            .unwrap_or_default();
                        let public = properties.get_bytes(b"public").is_some_and(Value::to_bool);
                        let hierarchical = properties
                            .get_bytes(b"hierarchical")
                            .is_some_and(Value::to_bool);
                        out.insert(
                            ks,
                            json!({
                                "name": hex_out(&name),
                                "public": public,
                                "hierarchical": hierarchical,
                            }),
                        );
                    }
                }
                Ok(Json::Object(out))
            }
        }
        "is_object_in_taxonomy" => {
            let reg = TaxonomyRegistry::with_core_defaults();
            let object_type = value_in(input.get("object_type").ok_or("missing object_type")?)?;
            let taxonomy = value_in(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            Ok(json!(is_object_in_taxonomy(&reg, &object_type, &taxonomy)))
        }
        "register_taxonomy" => {
            let mut ctx = TaxVecCtx::default();
            let mut reg = TaxonomyRegistry::with_core_defaults();
            let taxonomy = hex_bytes(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            let object_type = value_in(input.get("object_type").ok_or("missing object_type")?)?;
            let args = value_in(input.get("args").ok_or("missing args")?)?;

            if let Some(desc_hex) = input.get("filter_desc").and_then(Json::as_str) {
                let desc_bytes = decode_hex(desc_hex)?;
                ctx.hooks.add(
                    "register_taxonomy_args",
                    "test_desc",
                    10,
                    Callback {
                        function: Arc::new(move |_, cb_args| {
                            let mut arr = match cb_args.first() {
                                Some(Value::Array(a)) => a.clone(),
                                _ => PhpArray::new(),
                            };
                            put(&mut arr, "description", Value::String(desc_bytes.clone()));
                            Value::Array(arr)
                        }),
                        accepted_args: 1,
                    },
                );
            }

            let action_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let ac_clone = Arc::clone(&action_count);
            ctx.hooks.add(
                "registered_taxonomy",
                "obs",
                10,
                Callback {
                    function: Arc::new(move |_, _| {
                        ac_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );

            match register_taxonomy(
                &mut ctx,
                &mut reg,
                &taxonomy,
                &object_type,
                &args,
                false,
                b"",
            ) {
                Err(e) => Ok(json!({
                    "error": {
                        "code": hex_out(e.code.as_bytes()),
                        "message": hex_out(e.message.as_bytes()),
                    }
                })),
                Ok(obj) => {
                    let ot: Vec<Json> = obj.object_type.iter().map(|b| hex_out(b)).collect();
                    Ok(json!({
                        "ok": true,
                        "name": hex_out(&obj.name),
                        "label": hex_out(&obj.label),
                        "description": hex_out(&obj.description),
                        "public": obj.public,
                        "publicly_queryable": obj.publicly_queryable,
                        "hierarchical": obj.hierarchical,
                        "show_ui": obj.show_ui,
                        "show_in_menu": obj.show_in_menu,
                        "show_in_nav_menus": obj.show_in_nav_menus,
                        "show_tagcloud": obj.show_tagcloud,
                        "show_in_quick_edit": obj.show_in_quick_edit,
                        "show_admin_column": obj.show_admin_column,
                        "show_in_rest": obj.show_in_rest,
                        "rest_namespace": transport(&obj.rest_namespace),
                        "query_var": transport(&obj.query_var),
                        "meta_box_cb": transport(&obj.meta_box_cb),
                        "meta_box_sanitize_cb": transport(&obj.meta_box_sanitize_cb),
                        "object_type": ot,
                        "registered_action_count": action_count.load(std::sync::atomic::Ordering::SeqCst),
                    }))
                }
            }
        }
        "unregister_taxonomy" => {
            let mut ctx = TaxVecCtx::default();
            let mut reg = TaxonomyRegistry::with_core_defaults();
            let taxonomy = value_in(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            let pre_register = input
                .get("pre_register")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            if pre_register && let Value::String(ref name) = taxonomy {
                let _ = register_taxonomy(
                    &mut ctx,
                    &mut reg,
                    name,
                    &Value::String(b"post".to_vec()),
                    &Value::Array(PhpArray::new()),
                    false,
                    b"",
                );
            }
            let action_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let ac_clone = Arc::clone(&action_count);
            ctx.hooks.add(
                "unregistered_taxonomy",
                "obs",
                10,
                Callback {
                    function: Arc::new(move |_, _| {
                        ac_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        Value::Null
                    }),
                    accepted_args: 1,
                },
            );
            match unregister_taxonomy(&mut ctx, &mut reg, &taxonomy) {
                Err(e) => Ok(json!({
                    "error": {
                        "code": hex_out(e.code.as_bytes()),
                        "message": hex_out(e.message.as_bytes()),
                    }
                })),
                Ok(()) => Ok(json!({
                    "ok": true,
                    "exists_after": taxonomy_exists(&reg, &taxonomy),
                    "action_count": action_count.load(std::sync::atomic::Ordering::SeqCst),
                })),
            }
        }
        "register_taxonomy_for_object_type" => {
            let mut ctx = TaxVecCtx::default();
            let mut reg = TaxonomyRegistry::with_core_defaults();
            let taxonomy = hex_bytes(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            let object_type = hex_bytes(input.get("object_type").ok_or("missing object_type")?)?;
            let action_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let ac_clone = Arc::clone(&action_count);
            ctx.hooks.add(
                "registered_taxonomy_for_object_type",
                "obs",
                10,
                Callback {
                    function: Arc::new(move |_, _| {
                        ac_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let ok = register_taxonomy_for_object_type(&mut ctx, &mut reg, &taxonomy, &object_type);
            let has_type = reg
                .get(&taxonomy)
                .is_some_and(|t| t.object_type.iter().any(|ot| ot == &object_type));
            Ok(json!({
                "ok": ok,
                "has_type": has_type,
                "action_count": action_count.load(std::sync::atomic::Ordering::SeqCst),
            }))
        }
        "unregister_taxonomy_for_object_type" => {
            let mut ctx = TaxVecCtx::default();
            let mut reg = TaxonomyRegistry::with_core_defaults();
            let taxonomy = hex_bytes(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            let object_type = hex_bytes(input.get("object_type").ok_or("missing object_type")?)?;
            let action_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let ac_clone = Arc::clone(&action_count);
            ctx.hooks.add(
                "unregistered_taxonomy_for_object_type",
                "obs",
                10,
                Callback {
                    function: Arc::new(move |_, _| {
                        ac_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let ok =
                unregister_taxonomy_for_object_type(&mut ctx, &mut reg, &taxonomy, &object_type);
            let has_type = reg
                .get(&taxonomy)
                .is_some_and(|t| t.object_type.iter().any(|ot| ot == &object_type));
            Ok(json!({
                "ok": ok,
                "has_type": has_type,
                "action_count": action_count.load(std::sync::atomic::Ordering::SeqCst),
            }))
        }
        "_get_custom_object_labels" => {
            let name = hex_bytes(input.get("name").ok_or("missing name")?)?;
            let label = match input.get("label") {
                Some(Json::Null) | None => None,
                Some(v) => Some(value_in(v)?),
            };
            let hierarchical = input
                .get("hierarchical")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let labels = php_array_in(input.get("labels").ok_or("missing labels")?)?;
            let defaults = php_array_in(input.get("defaults").ok_or("missing defaults")?)?;
            let out =
                _get_custom_object_labels(&name, label.as_ref(), hierarchical, &labels, &defaults);
            Ok(transport(&Value::Array(out)))
        }
        "get_taxonomy_labels" => {
            let mut ctx = TaxVecCtx::default();
            let name = hex_bytes(input.get("name").ok_or("missing name")?)?;
            let label = match input.get("label") {
                Some(Json::Null) | None => None,
                Some(v) => Some(value_in(v)?),
            };
            let hierarchical = input
                .get("hierarchical")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let labels = php_array_in(input.get("labels").ok_or("missing labels")?)?;
            let helps = match input.get("helps") {
                Some(Json::Null) | None => None,
                Some(v) => Some(value_in(v)?),
            };
            let no_tagcloud = match input.get("no_tagcloud") {
                Some(Json::Null) | None => None,
                Some(v) => Some(value_in(v)?),
            };
            if let Some(ov_hex) = input.get("filter_override").and_then(Json::as_str) {
                let ov_bytes = decode_hex(ov_hex)?;
                let hook_name = format!("taxonomy_labels_{}", String::from_utf8_lossy(&name));
                ctx.hooks.add(
                    &hook_name,
                    "test_ov",
                    10,
                    Callback {
                        function: Arc::new(move |_, cb_args| {
                            if let Some(Value::Object {
                                class,
                                mut properties,
                            }) = cb_args.first().cloned()
                            {
                                put(
                                    &mut properties,
                                    "all_items",
                                    Value::String(ov_bytes.clone()),
                                );
                                Value::Object { class, properties }
                            } else {
                                cb_args.first().cloned().unwrap_or(Value::Null)
                            }
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let out = get_taxonomy_labels(
                &mut ctx,
                &name,
                label.as_ref(),
                hierarchical,
                &labels,
                helps.as_ref(),
                no_tagcloud.as_ref(),
            );
            Ok(transport(&Value::Array(out)))
        }
        "register_term_meta" => {
            let mut ctx = TaxVecCtx::new_with_default_hooks();
            let taxonomy = String::from_utf8_lossy(&hex_bytes(
                input.get("taxonomy").ok_or("missing taxonomy")?,
            )?)
            .into_owned();
            let meta_key = String::from_utf8_lossy(&hex_bytes(
                input.get("meta_key").ok_or("missing meta_key")?,
            )?)
            .into_owned();
            let args = php_array_in(input.get("args").ok_or("missing args")?)?;
            let ok = register_term_meta(&mut ctx, &taxonomy, &meta_key, &args);
            let exists = registered_meta_key_exists(&mut ctx, "term", &meta_key, &taxonomy);
            Ok(json!({ "ok": ok, "exists": exists }))
        }
        "unregister_term_meta" => {
            let mut ctx = TaxVecCtx::new_with_default_hooks();
            let taxonomy = String::from_utf8_lossy(&hex_bytes(
                input.get("taxonomy").ok_or("missing taxonomy")?,
            )?)
            .into_owned();
            let meta_key = String::from_utf8_lossy(&hex_bytes(
                input.get("meta_key").ok_or("missing meta_key")?,
            )?)
            .into_owned();
            let pre_register = input
                .get("pre_register")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            if pre_register {
                let _ = register_term_meta(&mut ctx, &taxonomy, &meta_key, &PhpArray::new());
            }
            let ok = unregister_term_meta(&mut ctx, &taxonomy, &meta_key);
            let exists_after = registered_meta_key_exists(&mut ctx, "term", &meta_key, &taxonomy);
            Ok(json!({ "ok": ok, "exists_after": exists_after }))
        }
        "sanitize_term_field" => {
            let mut ctx = TaxVecCtx::default();
            let field = hex_bytes(input.get("field").ok_or("missing field")?)?;
            let value = value_in(input.get("value").ok_or("missing value")?)?;
            let term_id = input.get("term_id").and_then(Json::as_i64).unwrap_or(0);
            let taxonomy = hex_bytes(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            let context = hex_bytes(input.get("context").ok_or("missing context")?)?;
            if let Some(suf_hex) = input.get("nicename_suffix").and_then(Json::as_str) {
                let suf = decode_hex(suf_hex)?;
                ctx.hooks.add(
                    "pre_category_nicename",
                    "test_suf",
                    10,
                    Callback {
                        function: Arc::new(move |_, cb_args| {
                            let mut s = cb_args
                                .first()
                                .map(Value::to_string_bytes)
                                .unwrap_or_default();
                            s.extend_from_slice(&suf);
                            Value::String(s)
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let out = sanitize_term_field(&mut ctx, &field, value, term_id, &taxonomy, &context)
                .map_err(|e| e.to_string())?;
            Ok(transport(&out))
        }
        "sanitize_term" => {
            let mut ctx = TaxVecCtx::default();
            let term_arr = php_array_in(input.get("term").ok_or("missing term")?)?;
            let as_object = input
                .get("as_object")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let taxonomy = hex_bytes(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            let context = hex_bytes(input.get("context").ok_or("missing context")?)?;
            let term = if as_object {
                Value::Object {
                    class: "stdClass".to_owned(),
                    properties: term_arr,
                }
            } else {
                Value::Array(term_arr)
            };
            let out =
                sanitize_term(&mut ctx, term, &taxonomy, &context).map_err(|e| e.to_string())?;
            let out_arr = match out {
                Value::Object { properties, .. } | Value::Array(properties) => {
                    Value::Array(properties)
                }
                other => other,
            };
            Ok(transport(&out_arr))
        }
        "get_term_field" => {
            let mut ctx = TaxVecCtx::default();
            let field = hex_bytes(input.get("field").ok_or("missing field")?)?;
            let context = hex_bytes(input.get("context").ok_or("missing context")?)?;
            let term = match input.get("term") {
                Some(Json::Null) | None => Value::Null,
                Some(v) => wp_term(php_array_in(v)?),
            };
            let out =
                get_term_field(&mut ctx, &field, &term, &context).map_err(|e| e.to_string())?;
            if let Value::Object { properties, .. } = &out {
                return Ok(wp_error_json(properties));
            }
            Ok(transport(&out))
        }
        "get_term_to_edit" => {
            let mut ctx = TaxVecCtx::default();
            let taxonomy = hex_bytes(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            let term = match input.get("term") {
                Some(Json::Null) | None => Value::Null,
                Some(v) => wp_term(php_array_in(v)?),
            };
            let out = get_term_to_edit(&mut ctx, term, &taxonomy).map_err(|e| e.to_string())?;
            let normalized = match out {
                Value::Object { properties, .. } => Value::Array(properties),
                other => other,
            };
            Ok(transport(&normalized))
        }
        "term_is_ancestor_of" => {
            let term1 = input.get("term1").and_then(Json::as_i64).unwrap_or(0);
            let term2 = input.get("term2").and_then(Json::as_i64).unwrap_or(0);
            let nodes = nodes_in(input.get("nodes").ok_or("missing nodes")?)?;
            let by_id: HashMap<i64, TermNode> = nodes.into_iter().map(|n| (n.term_id, n)).collect();
            let res = term_is_ancestor_of(term1, term2, &|id| by_id.get(&id).cloned());
            Ok(json!(res))
        }
        "_get_term_children" => {
            let term_id = input.get("term_id").and_then(Json::as_i64).unwrap_or(0);
            let nodes = nodes_in(input.get("nodes").ok_or("missing nodes")?)?;
            let mut hierarchy: HashMap<i64, Vec<i64>> = HashMap::new();
            for n in &nodes {
                if n.parent > 0 {
                    hierarchy.entry(n.parent).or_default().push(n.term_id);
                }
            }
            let out = _get_term_children(term_id, &nodes, &hierarchy);
            Ok(json!(out))
        }
        "wp_defer_term_counting" => {
            let mut state = DeferTermCountingState::new();
            let steps = input
                .get("steps")
                .and_then(Json::as_array)
                .ok_or("missing steps")?;
            let mut out = Vec::with_capacity(steps.len());
            for step in steps {
                let arg = step.as_bool();
                out.push(wp_defer_term_counting(&mut state, arg));
            }
            Ok(json!(out))
        }
        "wp_cache_set_terms_last_changed" => {
            let mut ctx = TaxVecCtx::default();
            let cache = Rc::new(RefCell::new(ObjectCache::new(false, 1)));
            let key = Value::String(b"last_changed".to_vec());
            if let Some(prev_hex) = input.get("prev").and_then(Json::as_str) {
                let _ =
                    cache
                        .borrow_mut()
                        .set(&key, Value::String(decode_hex(prev_hex)?), b"terms", 0);
            }
            let captured = Arc::new(std::sync::Mutex::new((Vec::new(), Vec::new(), Value::Null)));
            let cap_clone = Arc::clone(&captured);
            ctx.hooks.add(
                "wp_cache_set_last_changed",
                "obs",
                10,
                Callback {
                    function: Arc::new(move |_, args| {
                        let g = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let t = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let p = args.get(2).cloned().unwrap_or(Value::Null);
                        if let Ok(mut guard) = cap_clone.lock() {
                            *guard = (g, t, p);
                        }
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );
            let c_get = Rc::clone(&cache);
            let c_set = Rc::clone(&cache);
            let k_get = key.clone();
            let k_set = key.clone();
            let _ = wp_cache_set_terms_last_changed(
                &mut ctx,
                b"0.12345600 1700000000".to_vec(),
                move |group| match c_get.borrow_mut().get(&k_get, group, false) {
                    Ok(lookup) if lookup.found => lookup.value,
                    _ => Value::Bool(false),
                },
                move |group, val| {
                    let _ = c_set.borrow_mut().set(&k_set, val, group, 0);
                },
            );
            let stored = match cache.borrow_mut().get(&key, b"terms", false) {
                Ok(lookup) if lookup.found => Some(lookup.value.to_string_bytes()),
                _ => None,
            };
            let (group, time, prev) =
                captured
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or((Vec::new(), Vec::new(), Value::Null));
            let stored_matches = stored.as_deref() == Some(time.as_slice()) && !time.is_empty();
            Ok(json!({
                "stored_matches": stored_matches,
                "group": hex_out(&group),
                "prev": transport(&prev),
            }))
        }
        "wp_check_term_meta_support_prefilter" => {
            let db_version = input.get("db_version").and_then(Json::as_i64).unwrap_or(0);
            let check = value_in(input.get("check").ok_or("missing check")?)?;
            let out = wp_check_term_meta_support_prefilter(db_version, check);
            Ok(transport(&out))
        }
        "wp_get_split_terms" => {
            let opt = value_in(input.get("split_terms").ok_or("missing split_terms")?)?;
            let old_id = input.get("old_term_id").and_then(Json::as_i64).unwrap_or(0);
            let out = wp_get_split_terms(&opt, old_id);
            Ok(transport(&Value::Array(out)))
        }
        "wp_get_split_term" => {
            let opt = value_in(input.get("split_terms").ok_or("missing split_terms")?)?;
            let old_id = input.get("old_term_id").and_then(Json::as_i64).unwrap_or(0);
            let taxonomy = hex_bytes(input.get("taxonomy").ok_or("missing taxonomy")?)?;
            let out = wp_get_split_term(&opt, old_id, &taxonomy);
            Ok(transport(&out))
        }
        "update_term_cache" => {
            let mut cache = ObjectCache::new(false, 1);
            let raw_terms = input
                .get("terms")
                .and_then(Json::as_array)
                .ok_or("missing terms")?;
            let mut terms = Vec::with_capacity(raw_terms.len());
            for t in raw_terms {
                let mut properties = PhpArray::new();
                put(
                    &mut properties,
                    "term_id",
                    Value::Int(t.get("term_id").and_then(Json::as_i64).unwrap_or(0)),
                );
                put(
                    &mut properties,
                    "name",
                    Value::String(hex_bytes(t.get("name").ok_or("missing name")?)?),
                );
                if let Some(oid) = t.get("object_id").and_then(Json::as_i64) {
                    put(&mut properties, "object_id", Value::Int(oid));
                }
                terms.push(Value::Object {
                    class: "WP_Term".to_owned(),
                    properties,
                });
            }
            update_term_cache(&mut cache, &terms);
            let query_id = input.get("query_id").and_then(Json::as_i64).unwrap_or(0);
            match cache.get(&Value::Int(query_id), b"terms", false) {
                Ok(lookup) if lookup.found => {
                    if let Value::Object { properties, .. } = lookup.value {
                        let name = properties
                            .get_bytes(b"name")
                            .map(Value::to_string_bytes)
                            .unwrap_or_default();
                        let has_object_id = properties.get_bytes(b"object_id").is_some();
                        Ok(json!({
                            "found": true,
                            "name": hex_out(&name),
                            "has_object_id": has_object_id,
                        }))
                    } else {
                        Ok(json!({
                            "found": false,
                            "name": null,
                            "has_object_id": false,
                        }))
                    }
                }
                _ => Ok(json!({
                    "found": false,
                    "name": null,
                    "has_object_id": false,
                })),
            }
        }
        "wp_queue_posts_for_term_meta_lazyload" => {
            let mut ctx = TaxVecCtx::default();
            let reg = TaxonomyRegistry::with_core_defaults();
            for row in input
                .get("cache")
                .and_then(Json::as_array)
                .ok_or("missing cache")?
            {
                let group = format!(
                    "{}_relationships",
                    String::from_utf8_lossy(&hex_bytes(row.get("taxonomy").ok_or("taxonomy")?)?)
                );
                let post_id = row.get("post_id").and_then(Json::as_i64).unwrap_or(0);
                let mut terms = PhpArray::new();
                if !row.get("raw").and_then(Json::as_bool).unwrap_or(false) {
                    for (i, term) in row
                        .get("terms")
                        .and_then(Json::as_array)
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        let value = if let Some(o) = term.get("o").and_then(Json::as_i64) {
                            let mut props = PhpArray::new();
                            props.insert(Key::from_bytes(b"term_id".to_vec()), Value::Int(o));
                            Value::Object {
                                class: "stdClass".to_owned(),
                                properties: props,
                            }
                        } else if let Some(s) = term.get("s").and_then(Json::as_str) {
                            Value::String(s.as_bytes().to_vec())
                        } else if let Some(n) = term.as_i64() {
                            Value::Int(n)
                        } else {
                            Value::String(term.as_str().unwrap_or_default().as_bytes().to_vec())
                        };
                        terms.insert(Key::Int(i as i64), value);
                    }
                }
                let _ = ctx.cache.set(
                    &Value::Int(post_id),
                    Value::Array(terms),
                    group.as_bytes(),
                    0,
                );
            }
            let mut posts = Vec::new();
            for post in input
                .get("posts")
                .and_then(Json::as_array)
                .ok_or("missing posts")?
            {
                if post.get("kind").and_then(Json::as_str) == Some("post") {
                    posts.push((
                        post.get("id").and_then(Json::as_i64).unwrap_or(0),
                        hex_bytes(post.get("type").ok_or("type")?)?,
                    ));
                }
            }
            wprs_model::taxonomy_api::wp_queue_posts_for_term_meta_lazyload(&mut ctx, &reg, &posts);
            let pending = ctx.lazyloader.pending_ids("term").to_vec();
            let has_filter = matches!(
                ctx.hooks.has("get_term_metadata", None, None),
                Value::Bool(true)
            );
            Ok(json!({"pending": pending, "has_filter": has_filter}))
        }
        "wp_lazyload_term_meta" => {
            let mut ctx = TaxVecCtx::default();
            let ids: Vec<i64> = input
                .get("term_ids")
                .and_then(Json::as_array)
                .ok_or("missing term_ids")?
                .iter()
                .filter_map(Json::as_i64)
                .collect();
            wp_lazyload_term_meta(&mut ctx, &ids);
            let pending = ctx.lazyloader.pending_ids("term").to_vec();
            let has_filter = matches!(
                ctx.hooks.has("get_term_metadata", None, None),
                Value::Bool(true)
            );
            Ok(json!({
                "pending": pending,
                "has_filter": has_filter,
            }))
        }
        "create_initial_taxonomies" => {
            let mut ctx = TaxVecCtx::new_with_default_hooks();
            let mut reg = TaxonomyRegistry::new();
            let init_done = input.get("run").and_then(Json::as_i64).unwrap_or(0) == 1;
            let env = InitialTaxonomyEnv {
                init_done,
                post_format_base: b"type".to_vec(),
                theme_supports_post_formats: true,
                ..InitialTaxonomyEnv::default()
            };
            create_initial_taxonomies(&mut ctx, &mut reg, &env);
            let mut out = serde_json::Map::new();
            for tax in reg.iter() {
                out.insert(
                    String::from_utf8_lossy(&tax.name).into_owned(),
                    plain_json(&tax.to_value()),
                );
            }
            Ok(Json::Object(out))
        }
        "get_term"
        | "wp_get_term_taxonomy_parent_id"
        | "is_term_publicly_viewable"
        | "get_object_term_cache" => {
            let mut ctx = TaxVecCtx::default();
            let reg = TaxonomyRegistry::with_core_defaults();
            let mut cache = ObjectCache::new(false, 1);
            prime_terms(&mut cache, input)?;
            prime_relationships(&mut cache, input)?;
            let taxonomy = match input.get("taxonomy") {
                Some(t) => hex_bytes(t)?,
                None => Vec::new(),
            };
            let result = match function {
                "get_term" => {
                    let term = term_arg(input)?;
                    let filter = hex_bytes(input.get("filter").ok_or("missing filter")?)?;
                    get_term(&mut ctx, &mut cache, &reg, &term, &taxonomy, &filter)
                }
                "wp_get_term_taxonomy_parent_id" => wp_get_term_taxonomy_parent_id(
                    &mut ctx,
                    &mut cache,
                    &reg,
                    &Value::Int(input.get("term_id").and_then(Json::as_i64).unwrap_or(0)),
                    &taxonomy,
                ),
                "is_term_publicly_viewable" => {
                    let term = term_arg(input)?;
                    is_term_publicly_viewable(&mut ctx, &mut cache, &reg, &term).map(Value::Bool)
                }
                _ => get_object_term_cache(
                    &mut ctx,
                    &mut cache,
                    &reg,
                    &Value::Int(input.get("id").and_then(Json::as_i64).unwrap_or(0)),
                    &taxonomy,
                ),
            };
            match result {
                Ok(v) => Ok(result_out(&v)),
                Err(GetTermError::DbMiss) => Err("term cache miss in vector".to_owned()),
                Err(GetTermError::Escape(e)) => Err(format!("{e:?}")),
            }
        }
        "clean_object_term_cache" => {
            let mut ctx = TaxVecCtx::default();
            let reg = TaxonomyRegistry::with_core_defaults();
            let mut cache = ObjectCache::new(false, 1);
            prime_relationships(&mut cache, input)?;
            let last_key = Value::String(b"last_changed".to_vec());
            let prev = b"prev-value".to_vec();
            let _ = cache.set(&last_key, Value::String(prev.clone()), b"terms", 0);
            let fired = Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
            let fired_clone = Arc::clone(&fired);
            ctx.hooks.add(
                "clean_object_term_cache",
                "obs",
                10,
                Callback {
                    function: Arc::new(move |_, args| {
                        if let Ok(mut guard) = fired_clone.lock() {
                            *guard = args.to_vec();
                        }
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let object_ids = match input.get("object_ids").ok_or("missing object_ids")? {
                Json::Array(list) => {
                    let mut arr = PhpArray::new();
                    for (i, v) in list.iter().enumerate() {
                        arr.insert(Key::Int(i as i64), Value::Int(v.as_i64().unwrap_or(0)));
                    }
                    Value::Array(arr)
                }
                other => Value::Int(other.as_i64().unwrap_or(0)),
            };
            let object_type = Value::String(hex_bytes(
                input.get("object_type").ok_or("missing object_type")?,
            )?);
            let suspend = input
                .get("suspend")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            clean_object_term_cache(
                &mut ctx,
                &mut cache,
                &reg,
                suspend,
                &object_ids,
                &object_type,
                b"0.50000000 1700000001".to_vec(),
            );
            let mut remaining = Vec::new();
            for rel in input
                .get("rel")
                .and_then(Json::as_array)
                .ok_or("missing rel")?
            {
                let id = rel.get("id").and_then(Json::as_i64).unwrap_or(0);
                let tax = hex_bytes(rel.get("taxonomy").ok_or("missing taxonomy")?)?;
                let group = format!("{}_relationships", String::from_utf8_lossy(&tax));
                let found = matches!(
                    cache.get(&Value::Int(id), group.as_bytes(), false),
                    Ok(l) if l.found
                );
                remaining.push(found);
            }
            let last = match cache.get(&last_key, b"terms", false) {
                Ok(l) if l.found => l.value.to_string_bytes(),
                _ => Vec::new(),
            };
            let args = fired.lock().map(|g| g.clone()).unwrap_or_default();
            let fired_ids = match args.first() {
                Some(Value::Array(a)) => a.iter().map(|(_, v)| v.to_int()).collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            Ok(json!({
                "remaining": remaining,
                "last_changed_updated": last != prev,
                "fired_ids": fired_ids,
                "fired_type": args.get(1).map(|v| hex_out(&v.to_string_bytes())),
            }))
        }
        other => Err(format!("unknown taxonomy_api vector: {other}")),
    }
}

fn prime_terms(cache: &mut ObjectCache, input: &Json) -> Result<(), String> {
    for t in input
        .get("primed")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        let id = t.get("id").and_then(Json::as_i64).unwrap_or(0);
        let mut props = PhpArray::new();
        put(&mut props, "term_id", Value::Int(id));
        put(
            &mut props,
            "name",
            Value::String(hex_bytes(t.get("name").ok_or("name")?)?),
        );
        put(&mut props, "slug", Value::String(b"slug".to_vec()));
        put(&mut props, "term_group", Value::Int(0));
        put(&mut props, "term_taxonomy_id", Value::Int(id));
        put(
            &mut props,
            "taxonomy",
            Value::String(hex_bytes(t.get("taxonomy").ok_or("taxonomy")?)?),
        );
        put(&mut props, "description", Value::String(Vec::new()));
        put(
            &mut props,
            "parent",
            Value::Int(t.get("parent").and_then(Json::as_i64).unwrap_or(0)),
        );
        put(&mut props, "count", Value::Int(0));
        put(&mut props, "filter", Value::String(b"raw".to_vec()));
        let _ = cache.set(&Value::Int(id), new_wp_term(&props), b"terms", 0);
    }
    Ok(())
}

fn prime_relationships(cache: &mut ObjectCache, input: &Json) -> Result<(), String> {
    for rel in input
        .get("rel")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        let id = rel.get("id").and_then(Json::as_i64).unwrap_or(0);
        let tax = hex_bytes(rel.get("taxonomy").ok_or("taxonomy")?)?;
        let mut ids = PhpArray::new();
        for (i, v) in rel
            .get("ids")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            ids.insert(Key::Int(i as i64), Value::Int(v.as_i64().unwrap_or(0)));
        }
        let group = format!("{}_relationships", String::from_utf8_lossy(&tax));
        let _ = cache.set(&Value::Int(id), Value::Array(ids), group.as_bytes(), 0);
    }
    Ok(())
}

fn term_arg(input: &Json) -> Result<Value, String> {
    let t = input.get("term").ok_or("missing term")?;
    if let Some(id) = t.get("id").and_then(Json::as_i64) {
        return Ok(Value::Int(id));
    }
    let spec = t.get("object").ok_or("missing term object")?;
    let mut props = PhpArray::new();
    put(
        &mut props,
        "term_id",
        Value::Int(spec.get("id").and_then(Json::as_i64).unwrap_or(0)),
    );
    put(
        &mut props,
        "taxonomy",
        Value::String(hex_bytes(spec.get("taxonomy").ok_or("taxonomy")?)?),
    );
    put(
        &mut props,
        "name",
        Value::String(hex_bytes(spec.get("name").ok_or("name")?)?),
    );
    put(
        &mut props,
        "parent",
        Value::Int(spec.get("parent").and_then(Json::as_i64).unwrap_or(0)),
    );
    if let Some(f) = spec.get("filter").and_then(Json::as_str) {
        put(&mut props, "filter", Value::String(decode_hex(f)?));
    }
    if spec.get("wp_term").and_then(Json::as_bool).unwrap_or(false) {
        Ok(new_wp_term(&props))
    } else {
        Ok(Value::Object {
            class: "stdClass".to_owned(),
            properties: props,
        })
    }
}

/// Normalised result shape shared with the PHP golden script.
fn result_out(v: &Value) -> Json {
    match v {
        Value::Null => json!({"kind": "null"}),
        Value::Bool(b) => json!({"kind": "bool", "v": b}),
        Value::Int(i) => json!({"kind": "int", "v": i}),
        Value::Array(list) => {
            let items: Vec<Json> = list.iter().map(|(_, t)| result_out(t)).collect();
            json!({"kind": "list", "items": items})
        }
        Value::Object { class, properties } if class == "WP_Error" => {
            let code = match properties.get_bytes(b"errors") {
                Some(Value::Array(e)) => e
                    .iter()
                    .next()
                    .map(|(k, _)| match k {
                        Key::String(b) => b.clone(),
                        Key::Int(i) => i.to_string().into_bytes(),
                    })
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            json!({"kind": "error", "code": hex_out(&code)})
        }
        Value::Object { properties, .. } => {
            json!({"kind": "term", "props": transport(&Value::Array(properties.clone()))})
        }
        other => json!({"kind": "other", "v": transport(other)}),
    }
}

/// `json_decode( json_encode( $value ) )` shape: lists become arrays, other
/// arrays and objects become objects (public properties only).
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
        if !name.starts_with('\0') {
            m.insert(name, plain_json(v));
        }
    }
    m
}
