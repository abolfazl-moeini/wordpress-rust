//! Differential vector replay for `wp-includes/meta.php` and
//! `wp-includes/class-wp-metadata-lazyloader.php`.

use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::{collections::HashMap, sync::Arc};
use wprs_cache::ObjectCache;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::{
    meta_api::{
        self, _get_meta_table, _wp_register_meta_args_allowed_list, MetaApiContext, MetaRegistry,
        MetaRow, delete_metadata, delete_metadata_by_mid, filter_default_metadata, get_metadata,
        get_metadata_by_mid, get_metadata_default, get_metadata_raw, get_registered_meta_keys,
        get_registered_metadata, metadata_exists, register_meta, registered_meta_key_exists,
        sanitize_meta, unregister_meta_key, update_meta_cache, update_metadata_by_mid,
    },
    meta_lazyloader::{LazyloaderContext, MetadataLazyloader, wp_metadata_lazyloader},
};
use wprs_options::{Flags, OptionError, OptionsContext, OptionsWriteContext, Rows};
use wprs_php::{Key, PhpArray, Value, functions_php::maybe_serialize};
use wprs_query::{QueryContext, QueryError, Row as QueryRow, meta_query::get_meta_sql};

fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn hex_str(v: &Json) -> Result<String, String> {
    let s = v.as_str().ok_or("expected hex string")?;
    let bytes = decode_hex(s)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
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

#[derive(Default)]
struct MetaVecCtx {
    hooks: Hooks<Self>,
    cache: ObjectCache,
    registry: MetaRegistry,
    lazyloader: MetadataLazyloader,
    flags: Flags,
    utf8: Option<bool>,
    protocols: wprs_formatting::protocols::ProtocolState,
    kses: wprs_formatting::kses::KsesState<OptionError>,
    entities: wprs_formatting::entities::EntityTables,
    wp_installing: bool,
    /// Table rows keyed by meta_type ("post", "user", "term", "comment").
    tables: HashMap<String, Vec<MetaRow>>,
    next_mid: i64,
    /// Object subtypes keyed by (object_type, object_id).
    subtypes: HashMap<(String, i64), String>,
    /// Recorded hook calls for verifying actions/filters.
    events: Vec<Json>,
}

impl MetaVecCtx {
    fn new_with_default_hooks() -> Self {
        let mut ctx = Self {
            next_mid: 1,
            ..Self::default()
        };
        // Core default-filters.php attaches _wp_register_meta_args_allowed_list at priority 10.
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

    fn seed_row(&mut self, meta_type: &str, object_id: i64, key: &[u8], val: &Value) -> i64 {
        let mid = self.next_mid;
        self.next_mid += 1;
        let serialized = match maybe_serialize(val) {
            Value::Null | Value::Bool(false) => Vec::new(),
            Value::Bool(true) => b"1".to_vec(),
            Value::Int(n) => n.to_string().into_bytes(),
            Value::Float(f) => f.to_string().into_bytes(),
            Value::String(b) => b,
            _ => Vec::new(),
        };
        self.tables
            .entry(meta_type.to_owned())
            .or_default()
            .push(MetaRow {
                meta_id: mid,
                object_id,
                meta_key: key.to_vec(),
                meta_value: serialized,
            });
        mid
    }
}

impl HookContext for MetaVecCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl wprs_formatting::utf8::Utf8Context for MetaVecCtx {
    type Error = OptionError;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl wprs_formatting::protocols::ProtocolContext for MetaVecCtx {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}

impl wprs_formatting::url::UrlContext for MetaVecCtx {
    fn url_entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}

impl wprs_formatting::escaping::EscapeContext for MetaVecCtx {
    fn entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}

impl wprs_formatting::OptionSanitizeContext for MetaVecCtx {}

impl wprs_formatting::kses::KsesContext for MetaVecCtx {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
    }
}

impl OptionsContext for MetaVecCtx {
    fn cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> Flags {
        self.flags
    }
    fn option_rows(&mut self, _autoload: Option<&[Vec<u8>]>) -> Result<Rows, OptionError> {
        Ok(Vec::new())
    }
    fn option_rows_named(&mut self, _names: &[Vec<u8>]) -> Result<Rows, OptionError> {
        Ok(Vec::new())
    }
    fn option_value(&mut self, _name: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        Ok(None)
    }
}

impl OptionsWriteContext for MetaVecCtx {
    fn autoload_candidates(
        &mut self,
        _on: &[Vec<u8>],
        _off: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, OptionError> {
        Ok(Vec::new())
    }
    fn set_autoload_rows(&mut self, _names: &[Vec<u8>], _mode: &[u8]) -> Result<bool, OptionError> {
        Ok(false)
    }
    fn insert_option_row(
        &mut self,
        _name: &[u8],
        _value: &[u8],
        _autoload: &[u8],
    ) -> Result<bool, OptionError> {
        Ok(true)
    }
    fn update_option_row(
        &mut self,
        _name: &[u8],
        _value: &[u8],
        _autoload: Option<&[u8]>,
    ) -> Result<bool, OptionError> {
        Ok(true)
    }
    fn delete_option_row(&mut self, _name: &[u8]) -> Result<bool, OptionError> {
        Ok(false)
    }
    fn option_autoload(&mut self, _name: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        Ok(None)
    }
}

impl QueryContext for MetaVecCtx {
    fn query_column(&mut self, _sql: &str) -> Result<Vec<Vec<u8>>, QueryError> {
        Ok(Vec::new())
    }
    fn query_rows(&mut self, _sql: &str) -> Result<Vec<QueryRow>, QueryError> {
        Ok(Vec::new())
    }
    fn table_prefix(&self) -> String {
        "wp_".into()
    }
}

impl MetaApiContext for MetaVecCtx {
    fn meta_registry(&mut self) -> &mut MetaRegistry {
        &mut self.registry
    }
    fn object_cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
    }
    fn wp_installing(&self) -> bool {
        self.wp_installing
    }
    fn lookup_object_subtype(&mut self, object_type: &str, object_id: i64) -> String {
        self.subtypes
            .get(&(object_type.to_owned(), object_id))
            .cloned()
            .unwrap_or_default()
    }
    fn meta_select_for_objects(&mut self, meta_type: &str, object_ids: &[i64]) -> Vec<MetaRow> {
        let mut out: Vec<MetaRow> = self
            .tables
            .get(meta_type)
            .map(|rows| {
                rows.iter()
                    .filter(|r| object_ids.contains(&r.object_id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by_key(|r| r.meta_id);
        out
    }
    fn meta_select_by_mid(&mut self, meta_type: &str, meta_id: i64) -> Option<MetaRow> {
        self.tables
            .get(meta_type)
            .and_then(|rows| rows.iter().find(|r| r.meta_id == meta_id).cloned())
    }
    fn meta_update_by_mid(
        &mut self,
        meta_type: &str,
        meta_id: i64,
        meta_key: &[u8],
        meta_value: &[u8],
    ) -> bool {
        let Some(rows) = self.tables.get_mut(meta_type) else {
            return false;
        };
        let Some(row) = rows.iter_mut().find(|r| r.meta_id == meta_id) else {
            return false;
        };
        if row.meta_key == meta_key && row.meta_value == meta_value {
            return false;
        }
        row.meta_key = meta_key.to_vec();
        row.meta_value = meta_value.to_vec();
        true
    }
    fn meta_delete_by_mid(&mut self, meta_type: &str, meta_id: i64) -> bool {
        let Some(rows) = self.tables.get_mut(meta_type) else {
            return false;
        };
        let before = rows.len();
        rows.retain(|r| r.meta_id != meta_id);
        rows.len() < before
    }
    fn meta_select_matching(
        &mut self,
        meta_type: &str,
        object_id: Option<i64>,
        meta_key: &[u8],
        meta_value: Option<&[u8]>,
    ) -> Vec<MetaRow> {
        let mut out: Vec<MetaRow> = self
            .tables
            .get(meta_type)
            .map(|rows| {
                rows.iter()
                    .filter(|r| {
                        r.meta_key == meta_key
                            && object_id.is_none_or(|oid| r.object_id == oid)
                            && meta_value.is_none_or(|mv| r.meta_value == mv)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by_key(|r| r.meta_id);
        out
    }
    fn meta_delete_by_mids(&mut self, meta_type: &str, meta_ids: &[i64]) -> usize {
        let Some(rows) = self.tables.get_mut(meta_type) else {
            return 0;
        };
        let before = rows.len();
        rows.retain(|r| !meta_ids.contains(&r.meta_id));
        before - rows.len()
    }
}

impl LazyloaderContext for MetaVecCtx {
    fn metadata_lazyloader(&mut self) -> &mut MetadataLazyloader {
        &mut self.lazyloader
    }
}

fn seed_rows_from_input(
    ctx: &mut MetaVecCtx,
    meta_type: &str,
    input: &Json,
) -> Result<Vec<i64>, String> {
    let mut mids = Vec::new();
    if let Some(rows) = input.get("seed").and_then(Json::as_array) {
        for r in rows {
            let oid = r["object_id"].as_i64().unwrap_or(0);
            let k = decode_hex(r["key"].as_str().unwrap_or(""))?;
            let v = value_in(&r["value"])?;
            mids.push(ctx.seed_row(meta_type, oid, &k, &v));
        }
    }
    Ok(mids)
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    match function {
        "_get_meta_table" => {
            let ctx = MetaVecCtx::new_with_default_hooks();
            let ty = hex_str(&input["type"])?;
            Ok(match _get_meta_table(&ctx, &ty) {
                Some(t) => transport(&Value::String(t.into_bytes())),
                None => Json::Bool(false),
            })
        }
        "_wp_register_meta_args_allowed_list" => {
            let Value::Array(args) = value_in(&input["args"])? else {
                return Err("args must be array".into());
            };
            let Value::Array(defaults) = value_in(&input["default_args"])? else {
                return Err("default_args must be array".into());
            };
            let out = _wp_register_meta_args_allowed_list(&args, &defaults);
            Ok(transport(&Value::Array(out)))
        }
        "sanitize_meta" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let key = decode_hex(input["meta_key"].as_str().ok_or("meta_key")?)?;
            let val = value_in(&input["meta_value"])?;
            let ot = hex_str(&input["object_type"])?;
            let st = hex_str(&input["object_subtype"])?;
            let key_str = String::from_utf8_lossy(&key);
            if input["add_general"].as_bool().unwrap_or(false) {
                let hook = format!("sanitize_{ot}_meta_{key_str}");
                ctx.hooks.add(
                    &hook,
                    "gen_cb",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            let mut s = match args.first() {
                                Some(Value::String(b)) => b.clone(),
                                _ => Vec::new(),
                            };
                            s.extend_from_slice(b":gen");
                            Value::String(s)
                        }),
                        accepted_args: 3,
                    },
                );
            }
            if input["add_subtype"].as_bool().unwrap_or(false) && !st.is_empty() {
                let hook = format!("sanitize_{ot}_meta_{key_str}_for_{st}");
                ctx.hooks.add(
                    &hook,
                    "sub_cb",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            let mut s = match args.first() {
                                Some(Value::String(b)) => b.clone(),
                                _ => Vec::new(),
                            };
                            s.extend_from_slice(b":sub");
                            Value::String(s)
                        }),
                        accepted_args: 4,
                    },
                );
            }
            let res = sanitize_meta(&mut ctx, &key, val, &ot, &st);
            Ok(transport(&res))
        }
        "register_meta" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let ot = hex_str(&input["object_type"])?;
            let mk = hex_str(&input["meta_key"])?;
            let args = value_in(&input["args"])?;
            let args_callable = input["args_callable"].as_bool().unwrap_or(false);
            let deprecated = value_in(&input["deprecated"])?;
            let dep_callable = input["deprecated_callable"].as_bool().unwrap_or(false);
            if input["filter_args"].as_bool().unwrap_or(false) {
                ctx.hooks.add(
                    "register_meta_args",
                    "test_filter_args",
                    10,
                    Callback {
                        function: Arc::new(|ctx: &mut MetaVecCtx, a| {
                            ctx.events.push(json!("register_meta_args"));
                            let mut out = match a.first() {
                                Some(Value::Array(arr)) => arr.clone(),
                                _ => PhpArray::new(),
                            };
                            out.insert(
                                Key::from_bytes(b"description".to_vec()),
                                Value::String(b"filtered-desc".to_vec()),
                            );
                            Value::Array(out)
                        }),
                        accepted_args: 4,
                    },
                );
            }
            let ok = register_meta(
                &mut ctx,
                &ot,
                &mk,
                args,
                args_callable,
                deprecated,
                dep_callable,
            );
            let subtype = input["check_subtype"]
                .as_str()
                .map(|h| decode_hex(h).map(|b| String::from_utf8_lossy(&b).into_owned()))
                .transpose()?
                .unwrap_or_default();
            let keys = get_registered_meta_keys(&mut ctx, &ot, &subtype);
            let entry = keys
                .get_bytes(mk.as_bytes())
                .cloned()
                .unwrap_or(Value::Null);
            Ok(json!({
                "ok": ok,
                "entry": transport(&entry),
                "events": ctx.events,
            }))
        }
        "unregister_meta_key" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let ot = hex_str(&input["object_type"])?;
            let mk = hex_str(&input["meta_key"])?;
            let st = hex_str(&input["object_subtype"])?;
            if input["register_first"].as_bool().unwrap_or(false) {
                let mut reg_args = PhpArray::new();
                reg_args.insert(
                    Key::from_bytes(b"object_subtype".to_vec()),
                    Value::String(st.as_bytes().to_vec()),
                );
                reg_args.insert(
                    Key::from_bytes(b"sanitize_callback".to_vec()),
                    Value::String(b"sanitize_text_field".to_vec()),
                );
                register_meta(
                    &mut ctx,
                    &ot,
                    &mk,
                    Value::Array(reg_args),
                    false,
                    Value::Null,
                    false,
                );
            }
            let ok = unregister_meta_key(&mut ctx, &ot, &mk, &st);
            let still_exists = registered_meta_key_exists(&mut ctx, &ot, &mk, &st);
            Ok(json!({ "ok": ok, "exists_after": still_exists }))
        }
        "get_registered_meta_keys" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            if let Some(regs) = input["register"].as_array() {
                for r in regs {
                    let ot = hex_str(&r["object_type"])?;
                    let mk = hex_str(&r["meta_key"])?;
                    let args = value_in(&r["args"])?;
                    register_meta(&mut ctx, &ot, &mk, args, false, Value::Null, false);
                }
            }
            let ot = hex_str(&input["object_type"])?;
            let st = hex_str(&input["object_subtype"])?;
            let keys = get_registered_meta_keys(&mut ctx, &ot, &st);
            Ok(transport(&Value::Array(keys)))
        }
        "registered_meta_key_exists" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            if let Some(regs) = input["register"].as_array() {
                for r in regs {
                    let ot = hex_str(&r["object_type"])?;
                    let mk = hex_str(&r["meta_key"])?;
                    let args = value_in(&r["args"])?;
                    register_meta(&mut ctx, &ot, &mk, args, false, Value::Null, false);
                }
            }
            let ot = hex_str(&input["object_type"])?;
            let mk = hex_str(&input["meta_key"])?;
            let st = hex_str(&input["object_subtype"])?;
            Ok(Json::Bool(registered_meta_key_exists(
                &mut ctx, &ot, &mk, &st,
            )))
        }
        "filter_default_metadata" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            ctx.wp_installing = input["installing"].as_bool().unwrap_or(false);
            if let Some(st_map) = input["subtypes"].as_array() {
                for s_entry in st_map {
                    let ot = hex_str(&s_entry["object_type"])?;
                    let oid = s_entry["object_id"].as_i64().unwrap_or(0);
                    let sub = hex_str(&s_entry["subtype"])?;
                    ctx.subtypes.insert((ot, oid), sub);
                }
            }
            if let Some(regs) = input["register"].as_array() {
                for r in regs {
                    let ot = hex_str(&r["object_type"])?;
                    let mk = hex_str(&r["meta_key"])?;
                    let args = value_in(&r["args"])?;
                    register_meta(&mut ctx, &ot, &mk, args, false, Value::Null, false);
                }
            }
            let val = value_in(&input["value"])?;
            let oid = input["object_id"].as_i64().unwrap_or(0);
            let mk = hex_str(&input["meta_key"])?;
            let single = input["single"].as_bool().unwrap_or(false);
            let mt = hex_str(&input["meta_type"])?;
            let res = filter_default_metadata(&mut ctx, val, oid, &mk, single, &mt);
            Ok(transport(&res))
        }
        "get_metadata_default" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let mt = hex_str(&input["meta_type"])?;
            let oid = input["object_id"].as_i64().unwrap_or(0);
            let mk = hex_str(&input["meta_key"])?;
            let single = input["single"].as_bool().unwrap_or(false);
            if let Some(fv) = input.get("filter_value")
                && !fv.is_null()
            {
                let ret = value_in(fv)?;
                let hook = format!("default_{mt}_metadata");
                ctx.hooks.add(
                    &hook,
                    "def_cb",
                    10,
                    Callback {
                        function: Arc::new(move |_, _| ret.clone()),
                        accepted_args: 5,
                    },
                );
            }
            let res = get_metadata_default(&mut ctx, &mt, oid, &mk, single);
            Ok(transport(&res))
        }
        "get_metadata_raw" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let seed_type = hex_str(&input["seed_type"])?;
            seed_rows_from_input(&mut ctx, &seed_type, input)?;
            let mt = value_in(&input["meta_type"])?;
            let oid = value_in(&input["object_id"])?;
            let mk = hex_str(&input["meta_key"])?;
            let single = input["single"].as_bool().unwrap_or(false);
            if let Some(sc) = input.get("short_circuit")
                && !sc.is_null()
            {
                let ret = value_in(sc)?;
                let mt_s = match &mt {
                    Value::String(b) => String::from_utf8_lossy(b).into_owned(),
                    _ => String::new(),
                };
                ctx.hooks.add(
                    &format!("get_{mt_s}_metadata"),
                    "sc_cb",
                    10,
                    Callback {
                        function: Arc::new(move |_, _| ret.clone()),
                        accepted_args: 5,
                    },
                );
            }
            let res = get_metadata_raw(&mut ctx, &mt, &oid, &mk, single);
            Ok(transport(&res))
        }
        "get_metadata" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let seed_type = hex_str(&input["seed_type"])?;
            seed_rows_from_input(&mut ctx, &seed_type, input)?;
            if let Some(regs) = input["register"].as_array() {
                for r in regs {
                    let ot = hex_str(&r["object_type"])?;
                    let mk = hex_str(&r["meta_key"])?;
                    let args = value_in(&r["args"])?;
                    register_meta(&mut ctx, &ot, &mk, args, false, Value::Null, false);
                }
            }
            let mt = value_in(&input["meta_type"])?;
            let oid = value_in(&input["object_id"])?;
            let mk = hex_str(&input["meta_key"])?;
            let single = input["single"].as_bool().unwrap_or(false);
            let res = get_metadata(&mut ctx, &mt, &oid, &mk, single);
            Ok(transport(&res))
        }
        "get_registered_metadata" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let ot = hex_str(&input["object_type"])?;
            let oid = input["object_id"].as_i64().unwrap_or(0);
            let mk = hex_str(&input["meta_key"])?;
            if let Some(sub) = input["subtype"].as_str() {
                let s = decode_hex(sub)?;
                ctx.subtypes
                    .insert((ot.clone(), oid), String::from_utf8_lossy(&s).into_owned());
            }
            seed_rows_from_input(&mut ctx, &ot, input)?;
            if let Some(regs) = input["register"].as_array() {
                for r in regs {
                    let rot = hex_str(&r["object_type"])?;
                    let rmk = hex_str(&r["meta_key"])?;
                    let args = value_in(&r["args"])?;
                    register_meta(&mut ctx, &rot, &rmk, args, false, Value::Null, false);
                }
            }
            let res = get_registered_metadata(&mut ctx, &ot, oid, &mk);
            Ok(transport(&res))
        }
        "metadata_exists" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let seed_type = hex_str(&input["seed_type"])?;
            seed_rows_from_input(&mut ctx, &seed_type, input)?;
            let mt = value_in(&input["meta_type"])?;
            let oid = value_in(&input["object_id"])?;
            let mk = hex_str(&input["meta_key"])?;
            if let Some(sc) = input.get("short_circuit")
                && !sc.is_null()
            {
                let ret = value_in(sc)?;
                let mt_s = match &mt {
                    Value::String(b) => String::from_utf8_lossy(b).into_owned(),
                    _ => String::new(),
                };
                ctx.hooks.add(
                    &format!("get_{mt_s}_metadata"),
                    "sc_cb",
                    10,
                    Callback {
                        function: Arc::new(move |_, _| ret.clone()),
                        accepted_args: 5,
                    },
                );
            }
            Ok(Json::Bool(metadata_exists(&mut ctx, &mt, &oid, &mk)))
        }
        "get_metadata_by_mid" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let seed_type = hex_str(&input["seed_type"])?;
            let mids = seed_rows_from_input(&mut ctx, &seed_type, input)?;
            let mt = value_in(&input["meta_type"])?;
            let mid_val = if input["use_seeded_mid"].as_bool().unwrap_or(false) {
                Value::Int(*mids.first().unwrap_or(&999_999))
            } else {
                value_in(&input["meta_id"])?
            };
            let expected_mid = mids.first().copied().unwrap_or(0);
            let res = get_metadata_by_mid(&mut ctx, &mt, &mid_val);
            match res {
                Value::Object { properties, .. } => {
                    let mt_s = match &mt {
                        Value::String(b) => String::from_utf8_lossy(b).into_owned(),
                        _ => String::new(),
                    };
                    let id_col = if mt_s == "user" {
                        "umeta_id"
                    } else {
                        "meta_id"
                    };
                    let obj_col = format!("{mt_s}_id");
                    let got_id = properties
                        .get_bytes(id_col.as_bytes())
                        .and_then(|v| match v {
                            Value::String(b) => String::from_utf8_lossy(b).parse::<i64>().ok(),
                            Value::Int(n) => Some(*n),
                            _ => None,
                        })
                        .unwrap_or(0);
                    let got_oid = properties
                        .get_bytes(obj_col.as_bytes())
                        .cloned()
                        .unwrap_or(Value::Null);
                    let got_key = properties
                        .get_bytes(b"meta_key")
                        .cloned()
                        .unwrap_or(Value::Null);
                    let got_val = properties
                        .get_bytes(b"meta_value")
                        .cloned()
                        .unwrap_or(Value::Null);
                    Ok(json!({
                        "found": true,
                        "id_matches": got_id == expected_mid,
                        "object_id": transport(&got_oid),
                        "meta_key": transport(&got_key),
                        "meta_value": transport(&got_val),
                    }))
                }
                other => Ok(transport(&other)),
            }
        }
        "update_metadata_by_mid" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let seed_type = hex_str(&input["seed_type"])?;
            let mids = seed_rows_from_input(&mut ctx, &seed_type, input)?;
            let mt = value_in(&input["meta_type"])?;
            let mid_val = if input["use_seeded_mid"].as_bool().unwrap_or(false) {
                Value::Int(*mids.first().unwrap_or(&999_999))
            } else {
                value_in(&input["meta_id"])?
            };
            let new_val = value_in(&input["meta_value"])?;
            let new_key = value_in(&input["meta_key"])?;
            if input["record_postmeta_hooks"].as_bool().unwrap_or(false) {
                for hook in ["update_postmeta", "updated_postmeta"] {
                    let hname = hook.to_string();
                    ctx.hooks.add(
                        hook,
                        "rec",
                        10,
                        Callback {
                            function: Arc::new(move |ctx: &mut MetaVecCtx, args| {
                                let k = args.get(2).map(transport).unwrap_or(Json::Null);
                                let v = args.get(3).map(transport).unwrap_or(Json::Null);
                                ctx.events.push(json!({"hook": hname, "key": k, "val": v}));
                                Value::Null
                            }),
                            accepted_args: 4,
                        },
                    );
                }
            }
            let ok = update_metadata_by_mid(&mut ctx, &mt, &mid_val, new_val, new_key);
            let after = if let Some(&mid) = mids.first() {
                match get_metadata_by_mid(
                    &mut ctx,
                    &Value::String(seed_type.into_bytes()),
                    &Value::Int(mid),
                ) {
                    Value::Object { properties, .. } => json!({
                        "meta_key": transport(properties.get_bytes(b"meta_key").unwrap_or(&Value::Null)),
                        "meta_value": transport(properties.get_bytes(b"meta_value").unwrap_or(&Value::Null)),
                    }),
                    _ => Json::Null,
                }
            } else {
                Json::Null
            };
            Ok(json!({ "ok": ok, "after": after, "events": ctx.events }))
        }
        "delete_metadata_by_mid" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let seed_type = hex_str(&input["seed_type"])?;
            let mids = seed_rows_from_input(&mut ctx, &seed_type, input)?;
            let mt = value_in(&input["meta_type"])?;
            let mid_val = if input["use_seeded_mid"].as_bool().unwrap_or(false) {
                Value::Int(*mids.first().unwrap_or(&999_999))
            } else {
                value_in(&input["meta_id"])?
            };
            if input["record_hooks"].as_bool().unwrap_or(false) {
                for hook in [
                    "delete_postmeta",
                    "deleted_postmeta",
                    "delete_commentmeta",
                    "deleted_commentmeta",
                ] {
                    let hname = hook.to_string();
                    ctx.hooks.add(
                        hook,
                        "rec",
                        10,
                        Callback {
                            function: Arc::new(move |ctx: &mut MetaVecCtx, _| {
                                ctx.events.push(json!(hname));
                                Value::Null
                            }),
                            accepted_args: 1,
                        },
                    );
                }
            }
            let ok = delete_metadata_by_mid(&mut ctx, &mt, &mid_val);
            let remaining = ctx.tables.get(&seed_type).map_or(0, Vec::len);
            Ok(json!({ "ok": ok, "remaining": remaining, "events": ctx.events }))
        }
        "delete_metadata" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let seed_type = hex_str(&input["seed_type"])?;
            seed_rows_from_input(&mut ctx, &seed_type, input)?;
            let mt = value_in(&input["meta_type"])?;
            let oid = value_in(&input["object_id"])?;
            let mk = value_in(&input["meta_key"])?;
            let mv = value_in(&input["meta_value"])?;
            let delete_all = input["delete_all"].as_bool().unwrap_or(false);
            let ok = delete_metadata(&mut ctx, &mt, &oid, &mk, mv, delete_all);
            let remaining = ctx.tables.get(&seed_type).map_or(0, Vec::len);
            Ok(json!({ "ok": ok, "remaining": remaining }))
        }
        "update_meta_cache" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let seed_type = hex_str(&input["seed_type"])?;
            seed_rows_from_input(&mut ctx, &seed_type, input)?;
            let mt = value_in(&input["meta_type"])?;
            let oids = value_in(&input["object_ids"])?;
            if let Some(sc) = input.get("short_circuit")
                && !sc.is_null()
            {
                let ret = value_in(sc)?;
                let mt_s = match &mt {
                    Value::String(b) => String::from_utf8_lossy(b).into_owned(),
                    _ => String::new(),
                };
                ctx.hooks.add(
                    &format!("update_{mt_s}_metadata_cache"),
                    "sc_cb",
                    10,
                    Callback {
                        function: Arc::new(move |_, _| ret.clone()),
                        accepted_args: 2,
                    },
                );
            }
            let res = update_meta_cache(&mut ctx, &mt, &oids);
            Ok(transport(&res))
        }
        "get_meta_sql" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let mq = value_in(&input["meta_query"])?;
            let ty = hex_str(&input["type"])?;
            let pt = hex_str(&input["primary_table"])?;
            let pid = hex_str(&input["primary_id_column"])?;
            let sql = get_meta_sql(&mut ctx, &mq, &ty, &pt, &pid).map_err(|e| e.to_string())?;
            match sql {
                Some(s) => {
                    let mut arr = PhpArray::new();
                    arr.insert(
                        Key::from_bytes(b"join".to_vec()),
                        Value::String(s.join.into_bytes()),
                    );
                    arr.insert(
                        Key::from_bytes(b"where".to_vec()),
                        Value::String(s.where_.into_bytes()),
                    );
                    Ok(transport(&Value::Array(arr)))
                }
                None => Ok(Json::Bool(false)),
            }
        }
        "wp_metadata_lazyloader" => {
            let mut ctx = MetaVecCtx::new_with_default_hooks();
            let op = hex_str(&input["op"])?;
            let ot = hex_str(&input["object_type"])?;
            let ids: Vec<i64> = input["object_ids"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_i64).collect())
                .unwrap_or_default();
            seed_rows_from_input(&mut ctx, &ot, input)?;
            ctx.hooks.add(
                "metadata_lazyloader_queued_objects",
                "rec_q",
                10,
                Callback {
                    function: Arc::new(|ctx: &mut MetaVecCtx, args| {
                        let o = args.get(1).map(transport).unwrap_or(Json::Null);
                        ctx.events.push(json!({"queued": o}));
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );
            // Touch wp_metadata_lazyloader() accessor.
            let _ = wp_metadata_lazyloader(&mut ctx);
            match op.as_str() {
                "queue" => match MetadataLazyloader::queue_objects(&mut ctx, &ot, &ids) {
                    Ok(()) => {
                        let pending = ctx.metadata_lazyloader().pending_ids(&ot).to_vec();
                        Ok(json!({ "ok": true, "pending": pending, "events": ctx.events }))
                    }
                    Err(e) => Ok(json!({ "ok": false, "error": e.code, "events": ctx.events })),
                },
                "reset" => {
                    let _ = MetadataLazyloader::queue_objects(&mut ctx, &ot, &ids);
                    match MetadataLazyloader::reset_queue(&mut ctx, &ot) {
                        Ok(()) => {
                            let pending = ctx.metadata_lazyloader().pending_ids(&ot).to_vec();
                            Ok(json!({ "ok": true, "pending": pending }))
                        }
                        Err(e) => Ok(json!({ "ok": false, "error": e.code })),
                    }
                }
                "trigger" => {
                    let _ = MetadataLazyloader::queue_objects(&mut ctx, &ot, &ids);
                    let trigger_id = input["trigger_id"].as_i64().unwrap_or(0);
                    let val = meta_api::get_metadata(
                        &mut ctx,
                        &Value::String(ot.as_bytes().to_vec()),
                        &Value::Int(trigger_id),
                        "k1",
                        true,
                    );
                    let pending_after = ctx.metadata_lazyloader().pending_ids(&ot).to_vec();
                    let cached_first = ids.first().is_some_and(|&id| {
                        ctx.object_cache()
                            .get(&Value::Int(id), format!("{ot}_meta").as_bytes(), false)
                            .ok()
                            .is_some_and(|l| l.found)
                    });
                    Ok(json!({
                        "val": transport(&val),
                        "pending_after": pending_after,
                        "cached_first": cached_first,
                    }))
                }
                "deprecated_term" => {
                    let _ = MetadataLazyloader::queue_objects(&mut ctx, "term", &ids);
                    let ret = MetadataLazyloader::lazyload_term_meta(&mut ctx, Value::Null);
                    let pending_after = ctx.metadata_lazyloader().pending_ids("term").to_vec();
                    Ok(json!({ "ret": transport(&ret), "pending_after": pending_after }))
                }
                "deprecated_comment" => {
                    let _ = MetadataLazyloader::queue_objects(&mut ctx, "comment", &ids);
                    let ret = MetadataLazyloader::lazyload_comment_meta(&mut ctx, Value::Null);
                    let pending_after = ctx.metadata_lazyloader().pending_ids("comment").to_vec();
                    Ok(json!({ "ret": transport(&ret), "pending_after": pending_after }))
                }
                _ => Err(format!("unknown lazyloader op {op}")),
            }
        }
        other => Err(format!("unknown meta_api vector function {other}")),
    }
}
