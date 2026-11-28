//! Differential vector replay for `wp-includes/rest-api/fields/`:
//! `WP_REST_Meta_Fields`, `WP_REST_Comment_Meta_Fields`,
//! `WP_REST_Post_Meta_Fields`, `WP_REST_Term_Meta_Fields`,
//! `WP_REST_User_Meta_Fields` (`harness/php/rest-meta-fields-golden.php`).

use serde_json::{Map, Value as Json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use wprs_auth::capabilities::is_protected_meta;
use wprs_cache::ObjectCache;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{Callback, HookContext, Hooks, apply_filters};
use wprs_model::meta_api::{MetaApiContext, MetaRegistry, MetaRow, add_metadata, register_meta};
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::meta_fields::{
    RestMetaFieldsContext, WpErrorBag, WpRestCommentMetaFields, WpRestCustomMetaFields,
    WpRestMetaFields, WpRestPostMetaFields, WpRestTermMetaFields, WpRestUserMetaFields,
};
use wprs_rest::request::WpRestRequest;

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn json_to_value(v: &Json) -> Value {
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
        Json::Array(items) => {
            let mut arr = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                arr.insert(Key::Int(i as i64), json_to_value(item));
            }
            Value::Array(arr)
        }
        Json::Object(map) => {
            let mut arr = PhpArray::new();
            for (k, val) in map {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), json_to_value(val));
            }
            Value::Array(arr)
        }
    }
}

fn json_to_array(v: &Json) -> PhpArray {
    match json_to_value(v) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

fn wire_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(n) => Json::Number((*n).into()),
        Value::Float(f) => {
            let mut m = Map::new();
            let num = serde_json::Number::from_f64(*f)
                .map(Json::Number)
                .unwrap_or(Json::Null);
            m.insert("float".into(), num);
            Json::Object(m)
        }
        Value::String(bytes) => {
            let mut hex = String::with_capacity(bytes.len() * 2);
            for b in bytes {
                use std::fmt::Write;
                let _ = write!(&mut hex, "{b:02x}");
            }
            let mut m = Map::new();
            m.insert("bytes".into(), Json::String(hex));
            Json::Object(m)
        }
        Value::Array(arr) => {
            let entries: Vec<Json> = arr
                .iter()
                .map(|(k, v)| {
                    let kv = match k {
                        Key::Int(n) => Value::Int(*n),
                        Key::String(b) => Value::String(b.clone()),
                    };
                    Json::Array(vec![wire_json(&kv), wire_json(v)])
                })
                .collect();
            let mut m = Map::new();
            m.insert("array".into(), Json::Array(entries));
            Json::Object(m)
        }
        Value::Object { class, .. } => {
            let mut inner = PhpArray::new();
            inner.insert(key("__instance"), text(class));
            wire_json(&Value::Array(inner))
        }
    }
}

#[derive(Debug)]
struct RmfErr;
impl std::fmt::Display for RmfErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("rmf vector error")
    }
}
impl std::error::Error for RmfErr {}

struct RmfVecCtx {
    hooks: Hooks<Self>,
    registry: MetaRegistry,
    cache: ObjectCache,
    tables: HashMap<String, Vec<MetaRow>>,
    next_mid: i64,
    subtypes: HashMap<(String, i64), String>,
    user_id: i64,
    utf8: Option<bool>,
    protocols: ProtocolState,
    entities: EntityTables,
}

impl RmfVecCtx {
    fn new() -> Self {
        let mut subtypes = HashMap::new();
        subtypes.insert(("post".into(), 1), "post".into());
        subtypes.insert(("comment".into(), 1), "comment".into());
        subtypes.insert(("term".into(), 1), "category".into());
        subtypes.insert(("user".into(), 1), "user".into());
        Self {
            hooks: Hooks::new(Arc::new(wprs_hooks::Registry::default())),
            registry: MetaRegistry::default(),
            cache: ObjectCache::new(false, 1),
            tables: HashMap::new(),
            next_mid: 1,
            subtypes,
            user_id: 0,
            utf8: None,
            protocols: ProtocolState::default(),
            entities: EntityTables::default(),
        }
    }
}

impl HookContext for RmfVecCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl Utf8Context for RmfVecCtx {
    type Error = RmfErr;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl ProtocolContext for RmfVecCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl EscapeContext for RmfVecCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl UrlContext for RmfVecCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl MetaApiContext for RmfVecCtx {
    fn meta_registry(&mut self) -> &mut MetaRegistry {
        &mut self.registry
    }
    fn object_cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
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
    fn meta_insert(
        &mut self,
        meta_type: &str,
        object_id: i64,
        meta_key: &[u8],
        meta_value: &[u8],
    ) -> Option<i64> {
        let mid = self.next_mid;
        self.next_mid += 1;
        self.tables
            .entry(meta_type.to_owned())
            .or_default()
            .push(MetaRow {
                meta_id: mid,
                object_id,
                meta_key: meta_key.to_vec(),
                meta_value: meta_value.to_vec(),
            });
        Some(mid)
    }
    fn meta_update_matching(
        &mut self,
        meta_type: &str,
        object_id: i64,
        meta_key: &[u8],
        meta_value: &[u8],
        prev_value: Option<&[u8]>,
    ) -> Option<usize> {
        let rows = self.tables.get_mut(meta_type)?;
        let mut changed = 0usize;
        for row in rows.iter_mut() {
            if row.object_id == object_id
                && row.meta_key == meta_key
                && prev_value.is_none_or(|pv| row.meta_value == pv)
                && row.meta_value != meta_value
            {
                row.meta_value = meta_value.to_vec();
                changed += 1;
            }
        }
        Some(changed)
    }
}

impl RestMetaFieldsContext for RmfVecCtx {
    fn current_user_can_meta(&mut self, cap: &str, object_id: i64, meta_key: &str) -> bool {
        if self.user_id == 0 {
            return false;
        }
        // Mirror WordPress map_meta_cap for edit/delete_{$meta_type}_meta with admin user 1:
        // check subtype-specific auth filter, then generic auth filter, else !is_protected_meta.
        let meta_type = cap
            .strip_prefix("edit_")
            .or_else(|| cap.strip_prefix("delete_"))
            .and_then(|s| s.strip_suffix("_meta"))
            .unwrap_or("post");
        let subtype = wprs_model::meta_api::get_object_subtype(self, meta_type, object_id);
        let default_allowed =
            !is_protected_meta(self, meta_key.as_bytes(), meta_type).unwrap_or(false);
        let mut allowed = default_allowed;
        if !subtype.is_empty() {
            let specific = format!("auth_{meta_type}_meta_{meta_key}_for_{subtype}");
            if self.hooks().has(&specific, None, None).to_bool() {
                allowed = apply_filters(
                    self,
                    &specific,
                    Value::Bool(allowed),
                    &[
                        text(meta_key),
                        Value::Int(object_id),
                        Value::Int(self.user_id),
                        text(cap),
                        Value::Array(PhpArray::new()),
                    ],
                )
                .to_bool();
                return allowed;
            }
        }
        let general = format!("auth_{meta_type}_meta_{meta_key}");
        if self.hooks().has(&general, None, None).to_bool() {
            allowed = apply_filters(
                self,
                &general,
                Value::Bool(allowed),
                &[
                    text(meta_key),
                    Value::Int(object_id),
                    Value::Int(self.user_id),
                    text(cap),
                    Value::Array(PhpArray::new()),
                ],
            )
            .to_bool();
        }
        allowed
    }

    fn is_user_logged_in(&self) -> bool {
        self.user_id != 0
    }

    fn call_meta_prepare_callback(
        &mut self,
        callback: &Value,
        value: Value,
        _request: &WpRestRequest,
        _args: &PhpArray,
    ) -> Value {
        if matches!(callback, Value::String(b) if b == b"wprs_rmf_upper_prepare") {
            let s = match value {
                Value::Null | Value::Bool(false) => String::new(),
                Value::Bool(true) => "1".into(),
                Value::Int(n) => n.to_string(),
                Value::Float(f) => f.to_string(),
                Value::String(b) => String::from_utf8_lossy(&b).into_owned(),
                _ => String::new(),
            };
            return Value::String(format!("UPPER:{}", s.to_ascii_uppercase()).into_bytes());
        }
        value
    }
}

enum AnyMetaFields {
    Comment(WpRestCommentMetaFields),
    Post(WpRestPostMetaFields),
    Term(WpRestTermMetaFields),
    User(WpRestUserMetaFields),
    Custom(WpRestCustomMetaFields),
}

impl WpRestMetaFields for AnyMetaFields {
    fn php_class_name(&self) -> &str {
        match self {
            Self::Comment(x) => x.php_class_name(),
            Self::Post(x) => x.php_class_name(),
            Self::Term(x) => x.php_class_name(),
            Self::User(x) => x.php_class_name(),
            Self::Custom(x) => x.php_class_name(),
        }
    }
    fn get_meta_type(&self) -> &str {
        match self {
            Self::Comment(x) => x.get_meta_type(),
            Self::Post(x) => x.get_meta_type(),
            Self::Term(x) => x.get_meta_type(),
            Self::User(x) => x.get_meta_type(),
            Self::Custom(x) => x.get_meta_type(),
        }
    }
    fn get_meta_subtype(&self) -> &str {
        match self {
            Self::Comment(x) => x.get_meta_subtype(),
            Self::Post(x) => x.get_meta_subtype(),
            Self::Term(x) => x.get_meta_subtype(),
            Self::User(x) => x.get_meta_subtype(),
            Self::Custom(x) => x.get_meta_subtype(),
        }
    }
    fn get_rest_field_type(&self) -> &str {
        match self {
            Self::Comment(x) => x.get_rest_field_type(),
            Self::Post(x) => x.get_rest_field_type(),
            Self::Term(x) => x.get_rest_field_type(),
            Self::User(x) => x.get_rest_field_type(),
            Self::Custom(x) => x.get_rest_field_type(),
        }
    }
}

fn make_fields(kind: &str, arg1: Option<&str>, arg2: Option<&str>) -> AnyMetaFields {
    match kind {
        "comment" => AnyMetaFields::Comment(WpRestCommentMetaFields::new()),
        "post" => AnyMetaFields::Post(WpRestPostMetaFields::new(arg1.unwrap_or(""))),
        "term" => AnyMetaFields::Term(WpRestTermMetaFields::new(arg1.unwrap_or(""))),
        "user" => AnyMetaFields::User(WpRestUserMetaFields::new()),
        _ => AnyMetaFields::Custom(WpRestCustomMetaFields {
            class_name: "Wprs_Custom_REST_Meta_Fields".into(),
            meta_type: arg1.unwrap_or("").into(),
            rest_field_type: arg2.unwrap_or("").into(),
        }),
    }
}

fn result_to_value(res: Result<bool, Box<WpErrorBag>>) -> Value {
    match res {
        Ok(b) => Value::Bool(b),
        Err(err) => err.to_wire_value(),
    }
}

pub fn evaluate(_function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = RmfVecCtx::new();
    let dep_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    let dep_log_hook = dep_log.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_rmf_dep_log",
        10,
        Callback {
            function: Arc::new(move |_ctx: &mut RmfVecCtx, args| {
                let mut entry = PhpArray::new();
                entry.insert(Key::Int(0), args.first().cloned().unwrap_or(Value::Null));
                entry.insert(Key::Int(1), args.get(1).cloned().unwrap_or(Value::Null));
                entry.insert(Key::Int(2), args.get(2).cloned().unwrap_or(Value::Null));
                dep_log_hook.lock().unwrap().push(Value::Array(entry));
                Value::Null
            }),
            accepted_args: 3,
        },
    );

    if let Some(regs) = input.get("registrations").and_then(Json::as_array) {
        for reg in regs {
            let object_type = reg[0].as_str().unwrap_or("");
            let meta_key = reg[1].as_str().unwrap_or("");
            let args = json_to_value(&reg[2]);
            register_meta(
                &mut ctx,
                object_type,
                meta_key,
                args,
                false,
                Value::Null,
                false,
            );
        }
    }

    if let Some(rows) = input.get("initial_meta").and_then(Json::as_array) {
        for row in rows {
            let meta_type = row[0].as_str().unwrap_or("");
            let object_id = row[1].as_i64().unwrap_or(0);
            let meta_key = row[2].as_str().unwrap_or("");
            let val = json_to_value(&row[3]);
            add_metadata(
                &mut ctx,
                &text(meta_type),
                &Value::Int(object_id),
                &text(meta_key),
                val,
                false,
            );
        }
    }

    let req = WpRestRequest::new(b"GET", text("/wp/v2/test"), Value::Array(PhpArray::new()));
    let mut results = PhpArray::new();
    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();

    for (idx, op) in ops.iter().enumerate() {
        let m = op[0].as_str().unwrap_or("");
        let out_val = match m {
            "subclass_info" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), op[3].as_str());
                let mut info = PhpArray::new();
                info.insert(key("class"), text(obj.php_class_name()));
                info.insert(key("meta_type"), text(obj.get_meta_type()));
                info.insert(key("meta_subtype"), text(obj.get_meta_subtype()));
                info.insert(key("rest_field_type"), text(obj.get_rest_field_type()));
                Value::Array(info)
            }
            "get_empty_value_for_type" => {
                WpRestCommentMetaFields::get_empty_value_for_type(&json_to_value(&op[1]))
            }
            "check_meta_is_array" => {
                let obj = WpRestCommentMetaFields::new();
                obj.check_meta_is_array(&json_to_value(&op[1]), &req, "meta")
            }
            "default_additional_properties_to_false" => {
                dep_log.lock().unwrap().clear();
                let obj = WpRestCommentMetaFields::new();
                let res =
                    obj.default_additional_properties_to_false(&mut ctx, &json_to_array(&op[1]));
                let mut log_arr = PhpArray::new();
                for (i, item) in dep_log.lock().unwrap().iter().enumerate() {
                    log_arr.insert(Key::Int(i as i64), item.clone());
                }
                let mut wrap = PhpArray::new();
                wrap.insert(key("schema"), Value::Array(res));
                wrap.insert(key("deprecated"), Value::Array(log_arr));
                Value::Array(wrap)
            }
            "get_registered_fields" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                Value::Array(obj.get_registered_fields(&mut ctx))
            }
            "get_field_schema" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                Value::Array(obj.get_field_schema(&mut ctx))
            }
            "register_field" => {
                dep_log.lock().unwrap().clear();
                let mut additional = PhpArray::new();
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                obj.register_field(&mut ctx, &mut additional);
                let mut log_arr = PhpArray::new();
                for (i, item) in dep_log.lock().unwrap().iter().enumerate() {
                    log_arr.insert(Key::Int(i as i64), item.clone());
                }
                let mut wrap = PhpArray::new();
                wrap.insert(key("fields"), Value::Array(additional));
                wrap.insert(key("deprecated"), Value::Array(log_arr));
                Value::Array(wrap)
            }
            "prepare_value" => {
                let val = json_to_value(&op[1]);
                let args = json_to_array(&op[2]);
                WpRestCommentMetaFields::prepare_value(&mut ctx, val, &req, &args)
            }
            "prepare_value_for_response" => {
                let obj = WpRestPostMetaFields::new("post");
                let val = json_to_value(&op[1]);
                let mut args = json_to_array(&op[2]);
                if matches!(args.get_bytes(b"prepare_callback"), Some(Value::String(b)) if b == b"__default__")
                {
                    let mut cb = PhpArray::new();
                    cb.insert(Key::Int(0), obj.instance_marker());
                    cb.insert(Key::Int(1), text("prepare_value"));
                    args.insert(key("prepare_callback"), Value::Array(cb));
                }
                obj.prepare_value_for_response(&mut ctx, val, &req, &args)
            }
            "get_value" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                let object_id = op[3].as_i64().unwrap_or(0);
                Value::Array(obj.get_value(&mut ctx, object_id, &req))
            }
            "set_user" => {
                ctx.user_id = op[1].as_i64().unwrap_or(0);
                let mut info = PhpArray::new();
                info.insert(key("user_id"), Value::Int(ctx.user_id));
                info.insert(key("logged_in"), Value::Bool(ctx.is_user_logged_in()));
                Value::Array(info)
            }
            "is_same" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                let meta_key = op[3].as_str().unwrap_or("");
                let subtype = op[4].as_str().unwrap_or("");
                let stored = json_to_value(&op[5]);
                let user = json_to_value(&op[6]);
                Value::Bool(obj.is_meta_value_same_as_stored_value(
                    &mut ctx, meta_key, subtype, &stored, &user,
                ))
            }
            "update_meta_value" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                let res = obj.update_meta_value(
                    &mut ctx,
                    op[3].as_i64().unwrap_or(0),
                    op[4].as_str().unwrap_or(""),
                    op[5].as_str().unwrap_or(""),
                    json_to_value(&op[6]),
                );
                result_to_value(res)
            }
            "update_multi_meta_value" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                let res = obj.update_multi_meta_value(
                    &mut ctx,
                    op[3].as_i64().unwrap_or(0),
                    op[4].as_str().unwrap_or(""),
                    op[5].as_str().unwrap_or(""),
                    &json_to_array(&op[6]),
                );
                result_to_value(res)
            }
            "delete_meta_value" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                let res = obj.delete_meta_value(
                    &mut ctx,
                    op[3].as_i64().unwrap_or(0),
                    op[4].as_str().unwrap_or(""),
                    op[5].as_str().unwrap_or(""),
                );
                result_to_value(res)
            }
            "update_value" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                let object_id = op[3].as_i64().unwrap_or(0);
                let meta = json_to_array(&op[4]);
                match obj.update_value(&mut ctx, &meta, object_id) {
                    None => Value::Null,
                    Some(err) => err.to_wire_value(),
                }
            }
            "update_meta_value_db_fail" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                let hook = format!("update_{}_metadata", obj.get_meta_type());
                ctx.hooks().add(
                    &hook,
                    "wprs_rmf_fail",
                    999,
                    Callback {
                        function: Arc::new(|_c: &mut RmfVecCtx, _| Value::Bool(false)),
                        accepted_args: 5,
                    },
                );
                let res = obj.update_meta_value(
                    &mut ctx,
                    op[3].as_i64().unwrap_or(0),
                    op[4].as_str().unwrap_or(""),
                    op[5].as_str().unwrap_or(""),
                    json_to_value(&op[6]),
                );
                ctx.hooks().remove(&hook, "wprs_rmf_fail", 999);
                result_to_value(res)
            }
            "delete_meta_value_db_fail" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                let hook = format!("delete_{}_metadata", obj.get_meta_type());
                ctx.hooks().add(
                    &hook,
                    "wprs_rmf_fail",
                    999,
                    Callback {
                        function: Arc::new(|_c: &mut RmfVecCtx, _| Value::Bool(false)),
                        accepted_args: 5,
                    },
                );
                let res = obj.delete_meta_value(
                    &mut ctx,
                    op[3].as_i64().unwrap_or(0),
                    op[4].as_str().unwrap_or(""),
                    op[5].as_str().unwrap_or(""),
                );
                ctx.hooks().remove(&hook, "wprs_rmf_fail", 999);
                result_to_value(res)
            }
            "update_multi_add_db_fail" => {
                let obj = make_fields(op[1].as_str().unwrap_or(""), op[2].as_str(), None);
                let hook = format!("add_{}_metadata", obj.get_meta_type());
                ctx.hooks().add(
                    &hook,
                    "wprs_rmf_fail",
                    999,
                    Callback {
                        function: Arc::new(|_c: &mut RmfVecCtx, _| Value::Bool(false)),
                        accepted_args: 5,
                    },
                );
                let res = obj.update_multi_meta_value(
                    &mut ctx,
                    op[3].as_i64().unwrap_or(0),
                    op[4].as_str().unwrap_or(""),
                    op[5].as_str().unwrap_or(""),
                    &json_to_array(&op[6]),
                );
                ctx.hooks().remove(&hook, "wprs_rmf_fail", 999);
                result_to_value(res)
            }
            _ => Value::Null,
        };
        results.insert(Key::Int(idx as i64), out_val);
    }

    Ok(wire_json(&Value::Array(results)))
}
