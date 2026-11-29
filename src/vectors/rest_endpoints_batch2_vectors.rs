//! wprs: auto-vector
//! Differential vector replay for 5 REST endpoint controllers:
//! - `WP_REST_Abilities_V1_Run_Controller`
//! - `WP_REST_Abilities_V1_List_Controller`
//! - `WP_REST_Font_Collections_Controller`
//! - `WP_REST_Icon_Collections_Controller`
//! - `WP_REST_Icons_Controller`

use serde_json::{Map, Value as Json};
use std::collections::HashMap;
use std::sync::Arc;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::kses::{KsesContext, KsesState};
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::abilities_controllers::{
    RestAbilitiesContext, RestAbilitySpec, WpRestAbilitiesV1ListController,
    WpRestAbilitiesV1RunController, default_ability_normalize_input,
    default_ability_validate_input, filter_abilities,
};
use wprs_rest::font_collections_controller::{
    RestFontCollection, RestFontCollectionsContext, WpRestFontCollectionsController,
};
use wprs_rest::icons_controllers::{
    RestIconsContext, WpRestIconCollectionsController, WpRestIconsController,
};
use wprs_rest::request::WpRestRequest;
use wprs_rest::response::WpRestResponse;
use wprs_rest::search_controller::RestOutcome;
use wprs_rest::server_registry::RestServerRegistry;
use wprs_rest::sidebars_controller::{pack_response, unpack_response};

#[derive(Debug)]
struct VecErr;

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn assoc(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut arr = PhpArray::new();
    for (k, v) in entries {
        arr.insert(key(k), v);
    }
    arr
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

fn response_to_wire_value(resp: &WpRestResponse) -> Value {
    let inner = assoc(vec![
        ("data", resp.get_data().clone()),
        ("status", Value::Int(resp.get_status())),
        ("headers", resp.get_headers().clone()),
        ("links", Value::Array(resp.get_links().clone())),
    ]);
    Value::Array(assoc(vec![("__rest_response", Value::Array(inner))]))
}

fn outcome_to_wire_value(out: RestOutcome) -> Value {
    match out {
        RestOutcome::Response(resp) => response_to_wire_value(&resp),
        RestOutcome::Error(err) => err,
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
                    let key_val = match k {
                        Key::Int(n) => Value::Int(*n),
                        Key::String(s) => Value::String(s.clone()),
                    };
                    Json::Array(vec![wire_json(&key_val), wire_json(v)])
                })
                .collect();
            let mut m = Map::new();
            m.insert("array".into(), Json::Array(entries));
            Json::Object(m)
        }
        Value::Object { class, properties } if class == "WP_Error" => {
            let inner = assoc(vec![
                (
                    "code",
                    properties.get(&key("code")).cloned().unwrap_or(Value::Null),
                ),
                (
                    "message",
                    properties
                        .get(&key("message"))
                        .cloned()
                        .unwrap_or(Value::Null),
                ),
                (
                    "data",
                    properties.get(&key("data")).cloned().unwrap_or(Value::Null),
                ),
            ]);
            wire_json(&Value::Array(assoc(vec![(
                "__wp_error",
                Value::Array(inner),
            )])))
        }
        Value::Object { class, .. } => {
            let inner = assoc(vec![("__instance", text(class))]);
            wire_json(&Value::Array(inner))
        }
    }
}

fn wp_error_object(code: &str, message: &str, data: Value) -> Value {
    let props = assoc(vec![
        ("code", text(code)),
        ("message", text(message)),
        ("data", data),
    ]);
    Value::Object {
        class: "WP_Error".into(),
        properties: props,
    }
}

#[derive(Clone)]
struct AbilityBehavior {
    perm_mode: String,
    exec_mode: String,
}

struct Reb2Ctx {
    hooks: Hooks<Self>,
    utf8: Option<bool>,
    entities: EntityTables,
    protocols: ProtocolState,
    kses: KsesState<VecErr>,
    additional_fields: PhpArray,
    user_id: i64,
    abilities: Vec<RestAbilitySpec>,
    ability_behaviors: HashMap<String, AbilityBehavior>,
    font_collections: Vec<RestFontCollection>,
    icon_collections: Vec<PhpArray>,
    icons: Vec<PhpArray>,
}

impl Reb2Ctx {
    fn new() -> Self {
        Self {
            hooks: Hooks::default(),
            utf8: Some(true),
            entities: EntityTables::default(),
            protocols: ProtocolState::default(),
            kses: KsesState::default(),
            additional_fields: PhpArray::new(),
            user_id: 0,
            abilities: Vec::new(),
            ability_behaviors: HashMap::new(),
            font_collections: Vec::new(),
            icon_collections: Vec::new(),
            icons: Vec::new(),
        }
    }

    fn user_has_cap(&self, cap: &str) -> bool {
        match self.user_id {
            1 => true, // administrator
            3 => matches!(
                cap,
                "read"
                    | "edit_posts"
                    | "edit_others_posts"
                    | "publish_posts"
                    | "edit_pages"
                    | "edit_others_pages"
                    | "publish_pages"
                    | "manage_categories"
            ), // editor
            6 => matches!(cap, "read"), // subscriber
            _ => false,
        }
    }

    fn plain_rest_url(path: &str) -> String {
        let trimmed = path.trim_start_matches('/');
        format!("https://example.test/index.php?rest_route=/{trimmed}")
    }
}

impl HookContext for Reb2Ctx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl Utf8Context for Reb2Ctx {
    type Error = VecErr;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for Reb2Ctx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl ProtocolContext for Reb2Ctx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for Reb2Ctx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl KsesContext for Reb2Ctx {
    fn kses_state(&mut self) -> &mut KsesState<Self::Error> {
        &mut self.kses
    }
}

fn invoke_extra_field(callback: &Value, object: &PhpArray, object_type: &Value) -> Value {
    let cb_name = String::from_utf8_lossy(&callback.to_string_bytes()).into_owned();
    if cb_name == "wprs_reb2_extra_get" {
        let id = object
            .get(&key("slug"))
            .or_else(|| object.get(&key("name")))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_else(|| "none".to_string());
        let ot = String::from_utf8_lossy(&object_type.to_string_bytes()).into_owned();
        return text(&format!("extra:{ot}:{id}"));
    }
    Value::Null
}

impl RestAbilitiesContext for Reb2Ctx {
    fn additional_fields(&self) -> &PhpArray {
        &self.additional_fields
    }
    fn invoke_additional_field_get(
        &mut self,
        callback: &Value,
        object: &PhpArray,
        _field_name: &[u8],
        _request: &WpRestRequest,
        object_type: &Value,
    ) -> Value {
        invoke_extra_field(callback, object, object_type)
    }
    fn is_user_logged_in(&self) -> bool {
        self.user_id > 0
    }
    fn current_user_can(&self, cap: &str) -> bool {
        self.user_has_cap(cap)
    }
    fn rest_url(&mut self, path: &str) -> String {
        Self::plain_rest_url(path)
    }
    fn has_ability(&self, name: &str) -> bool {
        self.abilities.iter().any(|a| a.name == name)
    }
    fn get_ability(&self, name: &str) -> Option<RestAbilitySpec> {
        self.abilities.iter().find(|a| a.name == name).cloned()
    }
    fn get_abilities(&mut self, args: &PhpArray) -> Vec<RestAbilitySpec> {
        filter_abilities(&self.abilities, args)
    }
    fn ability_check_permissions(&mut self, ability: &RestAbilitySpec, _input: &Value) -> Value {
        let mode = self
            .ability_behaviors
            .get(&ability.name)
            .map(|b| b.perm_mode.as_str())
            .unwrap_or("allow");
        match mode {
            "deny_bool" => Value::Bool(false),
            "deny_error" => wp_error_object(
                "custom_perm_denied",
                "Custom permission denied.",
                Value::String(Vec::new()),
            ),
            _ => Value::Bool(true),
        }
    }
    fn ability_execute(&mut self, ability: &RestAbilitySpec, input: Value) -> Value {
        // Mirror WP_Ability::execute(): normalize -> validate -> check_permissions -> do_execute -> validate_output
        let input = default_ability_normalize_input(self, ability, input);
        if matches!(&input, Value::Object { class, .. } if class == "WP_Error") {
            return input;
        }
        let valid = default_ability_validate_input(self, ability, &input);
        if matches!(&valid, Value::Object { class, .. } if class == "WP_Error") {
            return valid;
        }
        let perm = self.ability_check_permissions(ability, &input);
        if perm != Value::Bool(true) {
            return wp_error_object(
                "ability_invalid_permissions",
                &format!(
                    "Ability \"{}\" does not have necessary permission.",
                    ability.name
                ),
                Value::String(Vec::new()),
            );
        }
        let mode = self
            .ability_behaviors
            .get(&ability.name)
            .map(|b| b.exec_mode.as_str())
            .unwrap_or("fixed_ok");
        match mode {
            "error" => wp_error_object(
                "custom_exec_failed",
                "Execution failed.",
                Value::Array(assoc(vec![("status", Value::Int(500))])),
            ),
            "echo" => {
                let passed = if ability.input_schema.iter().next().is_some() {
                    input
                } else {
                    Value::Null
                };
                Value::Array(assoc(vec![
                    ("ability", text(&ability.name)),
                    ("received", passed),
                ]))
            }
            _ => Value::Array(assoc(vec![("ok", Value::Bool(true))])),
        }
    }
}

impl RestFontCollectionsContext for Reb2Ctx {
    fn additional_fields(&self) -> &PhpArray {
        &self.additional_fields
    }
    fn invoke_additional_field_get(
        &mut self,
        callback: &Value,
        object: &PhpArray,
        _field_name: &[u8],
        _request: &WpRestRequest,
        object_type: &Value,
    ) -> Value {
        invoke_extra_field(callback, object, object_type)
    }
    fn is_user_logged_in(&self) -> bool {
        self.user_id > 0
    }
    fn current_user_can(&self, cap: &str) -> bool {
        self.user_has_cap(cap)
    }
    fn rest_url(&mut self, path: &str) -> String {
        Self::plain_rest_url(path)
    }
    fn get_font_collections(&self) -> Vec<RestFontCollection> {
        self.font_collections.clone()
    }
    fn get_font_collection(&self, slug: &str) -> Option<RestFontCollection> {
        self.font_collections
            .iter()
            .find(|c| c.slug == slug)
            .cloned()
    }
}

impl RestIconsContext for Reb2Ctx {
    fn additional_fields(&self) -> &PhpArray {
        &self.additional_fields
    }
    fn invoke_additional_field_get(
        &mut self,
        callback: &Value,
        object: &PhpArray,
        _field_name: &[u8],
        _request: &WpRestRequest,
        object_type: &Value,
    ) -> Value {
        invoke_extra_field(callback, object, object_type)
    }
    fn is_user_logged_in(&self) -> bool {
        self.user_id > 0
    }
    fn current_user_can(&self, cap: &str) -> bool {
        self.user_has_cap(cap)
    }
    fn rest_post_type_edit_caps(&self) -> Vec<String> {
        vec![
            "edit_posts".into(),
            "edit_pages".into(),
            "edit_theme_options".into(),
        ]
    }
    fn get_all_icon_collections(&self) -> Vec<PhpArray> {
        self.icon_collections.clone()
    }
    fn get_icon_collection_registered(&self, slug: &str) -> Option<PhpArray> {
        self.icon_collections
            .iter()
            .find(|c| {
                c.get(&key("slug"))
                    .map(|v| v.to_string_bytes() == slug.as_bytes())
                    .unwrap_or(false)
            })
            .cloned()
    }
    fn get_registered_icons(&self, search: &str) -> Vec<PhpArray> {
        let non_empty = !search.is_empty() && search != "0";
        let needle = search.to_ascii_lowercase();
        self.icons
            .iter()
            .filter(|ic| {
                if !non_empty {
                    return true;
                }
                let name = ic
                    .get(&key("name"))
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).to_ascii_lowercase())
                    .unwrap_or_default();
                let label = ic
                    .get(&key("label"))
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).to_ascii_lowercase())
                    .unwrap_or_default();
                name.contains(&needle) || label.contains(&needle)
            })
            .cloned()
            .collect()
    }
    fn get_registered_icon(&self, name: &str) -> Option<PhpArray> {
        self.icons
            .iter()
            .find(|ic| {
                ic.get(&key("name"))
                    .map(|v| v.to_string_bytes() == name.as_bytes())
                    .unwrap_or(false)
            })
            .cloned()
    }
}

fn load_abilities(ctx: &mut Reb2Ctx, input: &Json) {
    if let Some(items) = input.get("abilities").and_then(|v| v.as_array()) {
        for item in items {
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let label = item
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let description = item
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let category = item
                .get("category")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let input_schema = item
                .get("input_schema")
                .map(json_to_array)
                .unwrap_or_default();
            let output_schema = item
                .get("output_schema")
                .map(json_to_array)
                .unwrap_or_default();
            let raw_meta = item.get("meta").map(json_to_array).unwrap_or_default();

            let perm_mode = item
                .get("perm_mode")
                .and_then(|v| v.as_str())
                .unwrap_or("allow")
                .to_string();
            let exec_mode = item
                .get("exec_mode")
                .and_then(|v| v.as_str())
                .unwrap_or("fixed_ok")
                .to_string();

            ctx.ability_behaviors.insert(
                name.clone(),
                AbilityBehavior {
                    perm_mode,
                    exec_mode,
                },
            );
            ctx.abilities.push(RestAbilitySpec::with_default_meta(
                name,
                label,
                description,
                category,
                input_schema,
                output_schema,
                raw_meta,
            ));
        }
    }
}

fn load_font_collections(input: &Json) -> Vec<RestFontCollection> {
    let mut out = Vec::new();
    if let Some(items) = input.get("collections").and_then(|v| v.as_array()) {
        for item in items {
            let slug = item
                .get("slug")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if let Some(err_obj) = item.get("error") {
                let code = err_obj
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("err");
                let msg = err_obj
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                out.push(RestFontCollection {
                    slug,
                    data: Err(wp_error_object(code, msg, Value::String(Vec::new()))),
                });
            } else {
                let data = assoc(vec![
                    (
                        "name",
                        text(item.get("name").and_then(|v| v.as_str()).unwrap_or("")),
                    ),
                    (
                        "description",
                        text(
                            item.get("description")
                                .and_then(|v| v.as_str())
                                .unwrap_or(""),
                        ),
                    ),
                    (
                        "font_families",
                        item.get("font_families")
                            .map(json_to_value)
                            .unwrap_or_else(|| Value::Array(PhpArray::new())),
                    ),
                    (
                        "categories",
                        item.get("categories")
                            .map(json_to_value)
                            .unwrap_or_else(|| Value::Array(PhpArray::new())),
                    ),
                ]);
                out.push(RestFontCollection {
                    slug,
                    data: Ok(data),
                });
            }
        }
    }
    out
}

fn run_abilities_run(input: &Json) -> Value {
    let mut ctx = Reb2Ctx::new();
    load_abilities(&mut ctx, input);
    let ctrl = WpRestAbilitiesV1RunController::new();
    let mut results = PhpArray::new();
    let ops = input
        .get("ops")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    for (idx, op) in ops.iter().enumerate() {
        let arr = op.as_array().cloned().unwrap_or_default();
        let kind = arr.first().and_then(|v| v.as_str()).unwrap_or("");
        let out_val = match kind {
            "set_user" => {
                let uid = arr.get(1).and_then(|v| v.as_i64()).unwrap_or(0);
                ctx.user_id = uid;
                Value::Array(assoc(vec![("set_user", Value::Int(uid))]))
            }
            "register_routes" => {
                let mut server = RestServerRegistry::new(&mut ctx);
                ctrl.register_routes(&mut ctx, &mut server);
                Value::Array(server.get_routes(&mut ctx, &text("")))
            }
            "get_run_args" => Value::Array(ctrl.get_run_args()),
            "get_run_schema" => Value::Array(ctrl.get_run_schema()),
            "validate_request_method" => {
                let method = arr.get(1).and_then(|v| v.as_str()).unwrap_or("GET");
                let anns = arr.get(2).map(json_to_array).unwrap_or_default();
                ctrl.validate_request_method(method, &anns)
            }
            "ensure_error_status" => {
                let mode = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                let status = arr.get(2).and_then(|v| v.as_i64()).unwrap_or(400);
                let err = match mode {
                    "no_data" => {
                        wp_error_object("test_err", "Test error", Value::String(Vec::new()))
                    }
                    "array_without_status" => wp_error_object(
                        "test_err",
                        "Test error",
                        Value::Array(assoc(vec![("detail", text("x"))])),
                    ),
                    _ => wp_error_object(
                        "test_err",
                        "Test error",
                        Value::Array(assoc(vec![("status", Value::Int(422))])),
                    ),
                };
                ctrl.ensure_error_status(err, status)
            }
            "input_contains_error" => {
                let mode = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                let val = match mode {
                    "scalar" => text("hello"),
                    "flat_array" => {
                        let mut a = PhpArray::new();
                        a.insert(Key::Int(0), Value::Int(1));
                        a.insert(Key::Int(1), text("two"));
                        let mut inner = PhpArray::new();
                        inner.insert(Key::Int(0), text("three"));
                        a.insert(Key::Int(2), Value::Array(inner));
                        Value::Array(a)
                    }
                    "direct_error" => wp_error_object("e", "Direct", Value::String(Vec::new())),
                    _ => {
                        let inner = assoc(vec![(
                            "inner",
                            wp_error_object("e", "Nested", Value::String(Vec::new())),
                        )]);
                        Value::Array(assoc(vec![("outer", Value::Array(inner))]))
                    }
                };
                Value::Bool(ctrl.input_contains_error(&val))
            }
            "get_input_from_request" => {
                let method = arr.get(1).and_then(|v| v.as_str()).unwrap_or("GET");
                let mut req = WpRestRequest::new(
                    method.as_bytes(),
                    text("/wp-abilities/v1/abilities/demo/read-echo/run"),
                    Value::Array(PhpArray::new()),
                );
                if let Some(qp) = arr.get(2)
                    && qp.is_object()
                {
                    req.set_query_params(json_to_value(qp));
                }
                if let Some(body) = arr.get(3)
                    && body.is_object()
                {
                    req.set_header(b"Content-Type", &text("application/json"));
                    req.set_body(text(&body.to_string()));
                }
                ctrl.get_input_from_request(&mut req)
            }
            "sanitize_input_for_ability" => {
                let name = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                let raw_in = arr.get(2).map(json_to_value).unwrap_or(Value::Null);
                let mut req = WpRestRequest::new(
                    b"GET",
                    text(&format!("/wp-abilities/v1/abilities/{name}/run")),
                    Value::Array(PhpArray::new()),
                );
                req.set_url_params(Value::Array(assoc(vec![("name", text(name))])));
                ctrl.sanitize_input_for_ability(&mut ctx, raw_in, &mut req)
            }
            "coerce_input_to_schema" => {
                let name = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                let raw_in = arr.get(2).map(json_to_value).unwrap_or(Value::Null);
                let ab = ctx.get_ability(name).expect("ability exists");
                ctrl.coerce_input_to_schema(&mut ctx, raw_in, &ab)
            }
            "check_ability_permissions" => {
                let method = arr.get(1).and_then(|v| v.as_str()).unwrap_or("GET");
                let name = arr.get(2).and_then(|v| v.as_str()).unwrap_or("");
                let mut req = WpRestRequest::new(
                    method.as_bytes(),
                    text(&format!("/wp-abilities/v1/abilities/{name}/run")),
                    Value::Array(PhpArray::new()),
                );
                req.set_url_params(Value::Array(assoc(vec![("name", text(name))])));
                if let Some(qp) = arr.get(3)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                if let Some(body) = arr.get(4)
                    && body.is_object()
                {
                    req.set_header(b"Content-Type", &text("application/json"));
                    req.set_body(text(&body.to_string()));
                }
                ctrl.check_ability_permissions(&mut ctx, &mut req)
            }
            "check_ability_permissions_norm_err" => {
                let method = arr.get(1).and_then(|v| v.as_str()).unwrap_or("GET");
                let name = arr.get(2).and_then(|v| v.as_str()).unwrap_or("");
                let mode = arr.get(3).and_then(|v| v.as_str()).unwrap_or("");
                let tag_name = if mode == "with_status_422" {
                    "wprs_norm_err_422"
                } else {
                    "wprs_norm_err_plain"
                };
                let with_422 = mode == "with_status_422";
                ctx.hooks().add(
                    "wp_ability_normalize_input",
                    tag_name,
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(move |_ctx, _args| {
                            if with_422 {
                                wp_error_object(
                                    "norm_failed",
                                    "Bad normalized input.",
                                    Value::Array(assoc(vec![("status", Value::Int(422))])),
                                )
                            } else {
                                wp_error_object(
                                    "norm_failed",
                                    "Bad normalized input.",
                                    Value::String(Vec::new()),
                                )
                            }
                        }),
                    },
                );
                let mut req = WpRestRequest::new(
                    method.as_bytes(),
                    text(&format!("/wp-abilities/v1/abilities/{name}/run")),
                    Value::Array(PhpArray::new()),
                );
                req.set_url_params(Value::Array(assoc(vec![("name", text(name))])));
                let res = ctrl.check_ability_permissions(&mut ctx, &mut req);
                ctx.hooks()
                    .remove("wp_ability_normalize_input", tag_name, 10);
                res
            }
            "execute_ability" => {
                let method = arr.get(1).and_then(|v| v.as_str()).unwrap_or("GET");
                let name = arr.get(2).and_then(|v| v.as_str()).unwrap_or("");
                let mut req = WpRestRequest::new(
                    method.as_bytes(),
                    text(&format!("/wp-abilities/v1/abilities/{name}/run")),
                    Value::Array(PhpArray::new()),
                );
                req.set_url_params(Value::Array(assoc(vec![("name", text(name))])));
                if let Some(qp) = arr.get(3)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                if let Some(body) = arr.get(4)
                    && body.is_object()
                {
                    req.set_header(b"Content-Type", &text("application/json"));
                    req.set_body(text(&body.to_string()));
                }
                outcome_to_wire_value(ctrl.execute_ability(&mut ctx, &mut req))
            }
            _ => Value::Null,
        };
        results.insert(Key::Int(idx as i64), out_val);
    }
    Value::Array(results)
}

fn run_abilities_list(input: &Json) -> Value {
    let mut ctx = Reb2Ctx::new();
    load_abilities(&mut ctx, input);
    let additional_cfg = input
        .get("additional_fields")
        .map(json_to_array)
        .unwrap_or_default();
    let mut ctrl = WpRestAbilitiesV1ListController::new();
    let mut results = PhpArray::new();
    let ops = input
        .get("ops")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    for (idx, op) in ops.iter().enumerate() {
        let arr = op.as_array().cloned().unwrap_or_default();
        let kind = arr.first().and_then(|v| v.as_str()).unwrap_or("");
        let out_val = match kind {
            "set_user" => {
                let uid = arr.get(1).and_then(|v| v.as_i64()).unwrap_or(0);
                ctx.user_id = uid;
                Value::Array(assoc(vec![("set_user", Value::Int(uid))]))
            }
            "register_routes" => {
                ctx.additional_fields = PhpArray::new();
                let mut server = RestServerRegistry::new(&mut ctx);
                ctrl.register_routes(&mut ctx, &mut server);
                Value::Array(server.get_routes(&mut ctx, &text("")))
            }
            "get_item_schema" => {
                let with_add = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                Value::Array(ctrl.get_item_schema(&ctx))
            }
            "get_public_item_schema" => {
                let with_add = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                Value::Array(ctrl.get_public_item_schema(&ctx))
            }
            "get_collection_params" => {
                ctx.additional_fields = PhpArray::new();
                let with_hook = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                if with_hook {
                    ctx.hooks().add(
                        "rest_abilities_collection_params",
                        "wprs_ab_col_params",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, args| {
                                let mut params = match args.first() {
                                    Some(Value::Array(a)) => a.clone(),
                                    _ => PhpArray::new(),
                                };
                                params.insert(
                                    key("custom_filter"),
                                    Value::Array(assoc(vec![
                                        ("type", text("string")),
                                        ("description", text("Added by hook.")),
                                    ])),
                                );
                                Value::Array(params)
                            }),
                        },
                    );
                    let res = ctrl.get_collection_params(&mut ctx);
                    ctx.hooks().remove(
                        "rest_abilities_collection_params",
                        "wprs_ab_col_params",
                        10,
                    );
                    Value::Array(res)
                } else {
                    Value::Array(ctrl.get_collection_params(&mut ctx))
                }
            }
            "get_items_permissions_check" => {
                let req = WpRestRequest::new(
                    b"GET",
                    text("/wp-abilities/v1/abilities"),
                    Value::Array(PhpArray::new()),
                );
                Value::Bool(ctrl.get_items_permissions_check(&ctx, &req))
            }
            "get_item_permissions_check" => {
                let req = WpRestRequest::new(
                    b"GET",
                    text("/wp-abilities/v1/abilities/alpha/first"),
                    Value::Array(PhpArray::new()),
                );
                Value::Bool(ctrl.get_item_permissions_check(&ctx, &req))
            }
            "get_items" => {
                let method = arr.get(1).and_then(|v| v.as_str()).unwrap_or("GET");
                let with_add = arr.get(3).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req = WpRestRequest::new(
                    method.as_bytes(),
                    text("/wp-abilities/v1/abilities"),
                    Value::Array(PhpArray::new()),
                );
                if let Some(qp) = arr.get(2) {
                    req.set_query_params(json_to_value(qp));
                }
                response_to_wire_value(&ctrl.get_items(&mut ctx, &mut req))
            }
            "get_item" => {
                let name = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                let with_add = arr.get(3).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req = WpRestRequest::new(
                    b"GET",
                    text(&format!("/wp-abilities/v1/abilities/{name}")),
                    Value::Array(PhpArray::new()),
                );
                req.set_url_params(Value::Array(assoc(vec![("name", text(name))])));
                if let Some(qp) = arr.get(2)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req))
            }
            "prepare_item_for_response" => {
                let name = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                let with_add = arr.get(3).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req = WpRestRequest::new(
                    b"GET",
                    text(&format!("/wp-abilities/v1/abilities/{name}")),
                    Value::Array(PhpArray::new()),
                );
                if let Some(qp) = arr.get(2) {
                    req.set_query_params(json_to_value(qp));
                }
                let ab = ctx.get_ability(name).expect("ability exists");
                response_to_wire_value(&ctrl.prepare_item_for_response(&mut ctx, &ab, &mut req))
            }
            _ => Value::Null,
        };
        results.insert(Key::Int(idx as i64), out_val);
    }
    Value::Array(results)
}

fn run_font_collections(input: &Json) -> Value {
    let mut ctx = Reb2Ctx::new();
    let cols = load_font_collections(input);
    ctx.font_collections = cols.clone();
    let additional_cfg = input
        .get("additional_fields")
        .map(json_to_array)
        .unwrap_or_default();
    let mut ctrl = WpRestFontCollectionsController::new();
    let mut results = PhpArray::new();
    let ops = input
        .get("ops")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    for (idx, op) in ops.iter().enumerate() {
        let arr = op.as_array().cloned().unwrap_or_default();
        let kind = arr.first().and_then(|v| v.as_str()).unwrap_or("");
        let out_val = match kind {
            "set_user" => {
                let uid = arr.get(1).and_then(|v| v.as_i64()).unwrap_or(0);
                ctx.user_id = uid;
                Value::Array(assoc(vec![("set_user", Value::Int(uid))]))
            }
            "register_routes" => {
                ctx.additional_fields = PhpArray::new();
                let mut server = RestServerRegistry::new(&mut ctx);
                ctrl.register_routes(&mut ctx, &mut server);
                Value::Array(server.get_routes(&mut ctx, &text("")))
            }
            "get_item_schema" => {
                let with_add = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                Value::Array(ctrl.get_item_schema(&ctx))
            }
            "get_public_item_schema" => {
                let with_add = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                Value::Array(ctrl.get_public_item_schema(&ctx))
            }
            "get_collection_params" => {
                ctx.additional_fields = PhpArray::new();
                let with_hook = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                if with_hook {
                    ctx.hooks().add(
                        "rest_font_collections_collection_params",
                        "wprs_fc_col_params",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, args| {
                                let mut params = match args.first() {
                                    Some(Value::Array(a)) => a.clone(),
                                    _ => PhpArray::new(),
                                };
                                params.insert(
                                    key("custom_fc"),
                                    Value::Array(assoc(vec![
                                        ("type", text("boolean")),
                                        ("default", Value::Bool(false)),
                                    ])),
                                );
                                Value::Array(params)
                            }),
                        },
                    );
                    let res = ctrl.get_collection_params(&mut ctx);
                    ctx.hooks().remove(
                        "rest_font_collections_collection_params",
                        "wprs_fc_col_params",
                        10,
                    );
                    Value::Array(res)
                } else {
                    Value::Array(ctrl.get_collection_params(&mut ctx))
                }
            }
            "get_items_permissions_check" => {
                let req = WpRestRequest::new(
                    b"GET",
                    text("/wp/v2/font-collections"),
                    Value::Array(PhpArray::new()),
                );
                ctrl.get_items_permissions_check(&ctx, &req)
            }
            "prepare_links" => {
                let slug = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                let fc = ctx.get_font_collection(slug).expect("collection exists");
                Value::Array(ctrl.prepare_links(&mut ctx, &fc))
            }
            "get_items" => {
                let method = arr.get(1).and_then(|v| v.as_str()).unwrap_or("GET");
                let with_add = arr.get(3).and_then(|v| v.as_bool()).unwrap_or(false);
                let with_hook = arr.get(4).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req = WpRestRequest::new(
                    method.as_bytes(),
                    text("/wp/v2/font-collections"),
                    Value::Array(PhpArray::new()),
                );
                if let Some(qp) = arr.get(2) {
                    req.set_query_params(json_to_value(qp));
                }
                if with_hook {
                    ctx.hooks().add(
                        "rest_prepare_font_collection",
                        "wprs_fc_prepare",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, args| {
                                let resp_val = args.first().cloned().unwrap_or(Value::Null);
                                let slug = match args.get(1) {
                                    Some(Value::Object { properties, .. }) => {
                                        properties.get(&key("slug")).cloned().unwrap_or(text(""))
                                    }
                                    _ => text(""),
                                };
                                let fallback = WpRestResponse::new(
                                    Value::Array(PhpArray::new()),
                                    &Value::Int(200),
                                    Value::Array(PhpArray::new()),
                                );
                                let mut resp = unpack_response(resp_val, fallback);
                                resp.header(&text("X-Wprs-Font-Hook"), &slug, true);
                                pack_response(&resp)
                            }),
                        },
                    );
                    let res = outcome_to_wire_value(ctrl.get_items(&mut ctx, &mut req));
                    ctx.hooks()
                        .remove("rest_prepare_font_collection", "wprs_fc_prepare", 10);
                    res
                } else {
                    outcome_to_wire_value(ctrl.get_items(&mut ctx, &mut req))
                }
            }
            "get_item" => {
                let method = arr.get(1).and_then(|v| v.as_str()).unwrap_or("GET");
                let slug = arr.get(2).and_then(|v| v.as_str()).unwrap_or("");
                let with_add = arr.get(4).and_then(|v| v.as_bool()).unwrap_or(false);
                let with_hook = arr.get(5).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req = WpRestRequest::new(
                    method.as_bytes(),
                    text(&format!("/wp/v2/font-collections/{slug}")),
                    Value::Array(PhpArray::new()),
                );
                req.set_url_params(Value::Array(assoc(vec![("slug", text(slug))])));
                if let Some(qp) = arr.get(3)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                if with_hook {
                    ctx.hooks().add(
                        "rest_prepare_font_collection",
                        "wprs_fc_prepare",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, args| {
                                let resp_val = args.first().cloned().unwrap_or(Value::Null);
                                let slug_val = match args.get(1) {
                                    Some(Value::Object { properties, .. }) => {
                                        properties.get(&key("slug")).cloned().unwrap_or(text(""))
                                    }
                                    _ => text(""),
                                };
                                let fallback = WpRestResponse::new(
                                    Value::Array(PhpArray::new()),
                                    &Value::Int(200),
                                    Value::Array(PhpArray::new()),
                                );
                                let mut resp = unpack_response(resp_val, fallback);
                                resp.header(&text("X-Wprs-Font-Hook"), &slug_val, true);
                                pack_response(&resp)
                            }),
                        },
                    );
                    let res = outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req));
                    ctx.hooks()
                        .remove("rest_prepare_font_collection", "wprs_fc_prepare", 10);
                    res
                } else {
                    outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req))
                }
            }
            "get_items_empty" => {
                ctx.additional_fields = PhpArray::new();
                ctx.font_collections.clear();
                let method = arr.get(1).and_then(|v| v.as_str()).unwrap_or("GET");
                let mut req = WpRestRequest::new(
                    method.as_bytes(),
                    text("/wp/v2/font-collections"),
                    Value::Array(PhpArray::new()),
                );
                if let Some(qp) = arr.get(2) {
                    req.set_query_params(json_to_value(qp));
                }
                let res = outcome_to_wire_value(ctrl.get_items(&mut ctx, &mut req));
                ctx.font_collections = cols.clone();
                res
            }
            _ => Value::Null,
        };
        results.insert(Key::Int(idx as i64), out_val);
    }
    Value::Array(results)
}

fn run_icon_collections(input: &Json) -> Value {
    let mut ctx = Reb2Ctx::new();
    if let Some(items) = input.get("icon_collections").and_then(|v| v.as_array()) {
        for item in items {
            ctx.icon_collections.push(json_to_array(item));
        }
    }
    let additional_cfg = input
        .get("additional_fields")
        .map(json_to_array)
        .unwrap_or_default();
    let mut ctrl = WpRestIconCollectionsController::new();
    let mut results = PhpArray::new();
    let ops = input
        .get("ops")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    for (idx, op) in ops.iter().enumerate() {
        let arr = op.as_array().cloned().unwrap_or_default();
        let kind = arr.first().and_then(|v| v.as_str()).unwrap_or("");
        let out_val = match kind {
            "set_user" => {
                let uid = arr.get(1).and_then(|v| v.as_i64()).unwrap_or(0);
                ctx.user_id = uid;
                Value::Array(assoc(vec![("set_user", Value::Int(uid))]))
            }
            "register_routes" => {
                ctx.additional_fields = PhpArray::new();
                let mut server = RestServerRegistry::new(&mut ctx);
                ctrl.register_routes(&mut ctx, &mut server);
                Value::Array(server.get_routes(&mut ctx, &text("")))
            }
            "get_item_schema" => {
                let with_add = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                Value::Array(ctrl.get_item_schema(&ctx))
            }
            "get_public_item_schema" => {
                let with_add = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                Value::Array(ctrl.get_public_item_schema(&ctx))
            }
            "get_collection_params" => {
                ctx.additional_fields = PhpArray::new();
                Value::Array(ctrl.get_collection_params(&ctx))
            }
            "get_items_permissions_check" => {
                let req = WpRestRequest::new(
                    b"GET",
                    text("/wp/v2/icon-collections"),
                    Value::Array(PhpArray::new()),
                );
                ctrl.get_items_permissions_check(&ctx, &req)
            }
            "get_item_permissions_check" => {
                let req = WpRestRequest::new(
                    b"GET",
                    text("/wp/v2/icon-collections/core"),
                    Value::Array(PhpArray::new()),
                );
                ctrl.get_item_permissions_check(&ctx, &req)
            }
            "get_icon_collection" => {
                let slug = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                match ctrl.get_icon_collection(&ctx, slug) {
                    Ok(c) => Value::Array(c),
                    Err(e) => e,
                }
            }
            "get_items" => {
                let with_add = arr.get(2).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req = WpRestRequest::new(
                    b"GET",
                    text("/wp/v2/icon-collections"),
                    Value::Array(PhpArray::new()),
                );
                if let Some(qp) = arr.get(1)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                response_to_wire_value(&ctrl.get_items(&mut ctx, &mut req))
            }
            "get_item" => {
                let slug = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                let with_add = arr.get(3).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req = WpRestRequest::new(
                    b"GET",
                    text(&format!("/wp/v2/icon-collections/{slug}")),
                    Value::Array(PhpArray::new()),
                );
                req.set_url_params(Value::Array(assoc(vec![("slug", text(slug))])));
                if let Some(qp) = arr.get(2)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req))
            }
            "prepare_item_for_response" => {
                let item = arr.get(1).map(json_to_array).unwrap_or_default();
                let with_add = arr.get(3).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req = WpRestRequest::new(
                    b"GET",
                    text("/wp/v2/icon-collections"),
                    Value::Array(PhpArray::new()),
                );
                if let Some(qp) = arr.get(2)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                response_to_wire_value(&ctrl.prepare_item_for_response(&mut ctx, &item, &mut req))
            }
            _ => Value::Null,
        };
        results.insert(Key::Int(idx as i64), out_val);
    }
    Value::Array(results)
}

fn run_icons(input: &Json) -> Value {
    let mut ctx = Reb2Ctx::new();
    if let Some(items) = input.get("icon_collections").and_then(|v| v.as_array()) {
        for item in items {
            ctx.icon_collections.push(json_to_array(item));
        }
    }
    if let Some(items) = input.get("icons").and_then(|v| v.as_array()) {
        for item in items {
            ctx.icons.push(json_to_array(item));
        }
    }
    let additional_cfg = input
        .get("additional_fields")
        .map(json_to_array)
        .unwrap_or_default();
    let mut ctrl = WpRestIconsController::new();
    let mut results = PhpArray::new();
    let ops = input
        .get("ops")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    for (idx, op) in ops.iter().enumerate() {
        let arr = op.as_array().cloned().unwrap_or_default();
        let kind = arr.first().and_then(|v| v.as_str()).unwrap_or("");
        let out_val = match kind {
            "set_user" => {
                let uid = arr.get(1).and_then(|v| v.as_i64()).unwrap_or(0);
                ctx.user_id = uid;
                Value::Array(assoc(vec![("set_user", Value::Int(uid))]))
            }
            "register_routes" => {
                ctx.additional_fields = PhpArray::new();
                let mut server = RestServerRegistry::new(&mut ctx);
                ctrl.register_routes(&mut ctx, &mut server);
                Value::Array(server.get_routes(&mut ctx, &text("")))
            }
            "get_item_schema" => {
                let with_add = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                Value::Array(ctrl.get_item_schema(&ctx))
            }
            "get_public_item_schema" => {
                let with_add = arr.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                Value::Array(ctrl.get_public_item_schema(&ctx))
            }
            "get_collection_params" => {
                ctx.additional_fields = PhpArray::new();
                Value::Array(ctrl.get_collection_params(&ctx))
            }
            "get_items_permissions_check" => {
                let req =
                    WpRestRequest::new(b"GET", text("/wp/v2/icons"), Value::Array(PhpArray::new()));
                ctrl.get_items_permissions_check(&ctx, &req)
            }
            "get_item_permissions_check" => {
                let req = WpRestRequest::new(
                    b"GET",
                    text("/wp/v2/icons/core/arrow-left"),
                    Value::Array(PhpArray::new()),
                );
                ctrl.get_item_permissions_check(&ctx, &req)
            }
            "get_icon" => {
                let name = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                match ctrl.get_icon(&ctx, name) {
                    Ok(i) => Value::Array(i),
                    Err(e) => e,
                }
            }
            "get_items" => {
                let with_add = arr.get(2).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req =
                    WpRestRequest::new(b"GET", text("/wp/v2/icons"), Value::Array(PhpArray::new()));
                if let Some(qp) = arr.get(1)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                outcome_to_wire_value(ctrl.get_items(&mut ctx, &mut req))
            }
            "get_item" => {
                let name = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                let with_add = arr.get(3).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req = WpRestRequest::new(
                    b"GET",
                    text(&format!("/wp/v2/icons/{name}")),
                    Value::Array(PhpArray::new()),
                );
                req.set_url_params(Value::Array(assoc(vec![("name", text(name))])));
                if let Some(qp) = arr.get(2)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req))
            }
            "prepare_item_for_response" => {
                let item = arr.get(1).map(json_to_array).unwrap_or_default();
                let with_add = arr.get(3).and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.additional_fields = if with_add {
                    additional_cfg.clone()
                } else {
                    PhpArray::new()
                };
                let mut req =
                    WpRestRequest::new(b"GET", text("/wp/v2/icons"), Value::Array(PhpArray::new()));
                if let Some(qp) = arr.get(2)
                    && qp.is_object()
                    && !qp.as_object().unwrap().is_empty()
                {
                    req.set_query_params(json_to_value(qp));
                }
                response_to_wire_value(&ctrl.prepare_item_for_response(&mut ctx, &item, &mut req))
            }
            _ => Value::Null,
        };
        results.insert(Key::Int(idx as i64), out_val);
    }
    Value::Array(results)
}

/// Functions this adapter replays (self-registered by build.rs).
pub const NAMES: &[&str] = &[
    "WP_REST_Abilities_V1_Run_Controller::execute_ability",
    "WP_REST_Abilities_V1_List_Controller::get_items",
    "WP_REST_Font_Collections_Controller::get_items",
    "WP_REST_Icon_Collections_Controller::get_items",
    "WP_REST_Icons_Controller::get_icon",
];

pub fn replay(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    evaluate(function, input)
}

pub fn evaluate(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let value = match function {
        "WP_REST_Abilities_V1_Run_Controller::execute_ability" => run_abilities_run(&input),
        "WP_REST_Abilities_V1_List_Controller::get_items" => run_abilities_list(&input),
        "WP_REST_Font_Collections_Controller::get_items" => run_font_collections(&input),
        "WP_REST_Icon_Collections_Controller::get_items" => run_icon_collections(&input),
        "WP_REST_Icons_Controller::get_icon" => run_icons(&input),
        _ => return Err(format!("{:?}: unsupported function {function}", VecErr).into()),
    };
    Ok(wire_json(&value))
}
