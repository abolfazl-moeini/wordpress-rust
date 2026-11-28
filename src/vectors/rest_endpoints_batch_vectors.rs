//! Differential vector replay for 5 REST endpoint controllers:
//! - `WP_REST_View_Config_Controller`
//! - `WP_REST_URL_Details_Controller`
//! - `WP_REST_Block_Patterns_Controller`
//! - `WP_REST_Block_Pattern_Categories_Controller`
//! - `WP_REST_Navigation_Fallback_Controller`

use serde_json::{Map, Value as Json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use wprs_blocks::registries::{BlockPatternCategoriesRegistry, BlockPatternsRegistry};
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::kses::{KsesContext, KsesState};
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::block_patterns_controller::{
    RestBlockPatternsContext, WpRestBlockPatternCategoriesController, WpRestBlockPatternsController,
};
use wprs_rest::navigation_fallback_controller::{
    RestNavigationFallbackContext, WpRestNavigationFallbackController,
};
use wprs_rest::request::WpRestRequest;
use wprs_rest::response::WpRestResponse;
use wprs_rest::search_controller::RestOutcome;
use wprs_rest::server_registry::RestServerRegistry;
use wprs_rest::sidebars_controller::{pack_response, unpack_response};
use wprs_rest::url_details_controller::{RestUrlDetailsContext, WpRestUrlDetailsController};
use wprs_rest::view_config_controller::{RestViewConfigContext, WpRestViewConfigController};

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
            wire_json(&Value::Array(assoc(vec![("__instance", text(class))])))
        }
    }
}

fn view_config_data() -> &'static Json {
    static DATA: OnceLock<Json> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../wp-includes/wprs-rest/data/view-config.json"
        ))
        .expect("pinned view config data")
    })
}

fn new_request(method: &str, route: &str) -> WpRestRequest {
    WpRestRequest::new(
        method.as_bytes(),
        text(route),
        Value::Array(PhpArray::new()),
    )
}

#[derive(Clone, Debug)]
struct FakeRemotePage {
    code: i64,
    body: Vec<u8>,
    error: Option<String>,
}

struct BatchCtx {
    hooks: Hooks<Self>,
    utf8: Option<bool>,
    entities: EntityTables,
    protocol: ProtocolState,
    kses: KsesState<VecErr>,
    additional_fields: PhpArray,
    user_id: i64,
    patterns: BlockPatternsRegistry,
    pattern_categories: BlockPatternCategoriesRegistry,
    remote_pages: HashMap<String, FakeRemotePage>,
    transients: HashMap<String, Value>,
    http_log: Vec<Value>,
    fallback_post_id: Option<i64>,
}

impl BatchCtx {
    fn new() -> Self {
        Self {
            hooks: Hooks::default(),
            utf8: Some(true),
            entities: EntityTables::default(),
            protocol: ProtocolState::default(),
            kses: KsesState::default(),
            additional_fields: PhpArray::new(),
            user_id: 0,
            patterns: BlockPatternsRegistry::new(),
            pattern_categories: BlockPatternCategoriesRegistry::new(),
            remote_pages: HashMap::new(),
            transients: HashMap::new(),
            http_log: Vec::new(),
            fallback_post_id: None,
        }
    }

    fn apply_additional_fields(&mut self, spec: &Json, enabled: bool) {
        self.additional_fields = if enabled {
            json_to_array(spec)
        } else {
            PhpArray::new()
        };
    }

    fn eval_extra_field_get(&self, object: &PhpArray, object_type: &Value) -> Value {
        let obj_type_str = String::from_utf8_lossy(&object_type.to_string_bytes()).into_owned();
        let id = object
            .get(&key("id"))
            .or_else(|| object.get(&key("name")))
            .or_else(|| object.get(&key("title")))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_else(|| "none".to_string());
        text(&format!("extra:{obj_type_str}:{id}"))
    }

    fn user_has_cap(&self, cap: &str) -> bool {
        match self.user_id {
            1 => true, // administrator
            3 => matches!(
                cap,
                "read"
                    | "edit_posts"
                    | "edit_others_posts"
                    | "edit_published_posts"
                    | "publish_posts"
                    | "edit_pages"
                    | "edit_others_pages"
                    | "edit_published_pages"
                    | "publish_pages"
                    | "manage_categories"
                    | "manage_post_tags"
                    | "delete_posts"
                    | "delete_published_posts"
                    | "upload_files"
            ), // editor in the unit fixture
            6 => cap == "read", // subscriber
            _ => false,
        }
    }
}

impl HookContext for BatchCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl Utf8Context for BatchCtx {
    type Error = VecErr;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for BatchCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl ProtocolContext for BatchCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocol
    }
}

impl UrlContext for BatchCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl KsesContext for BatchCtx {
    fn kses_state(&mut self) -> &mut KsesState<Self::Error> {
        &mut self.kses
    }
}

impl RestViewConfigContext for BatchCtx {
    fn additional_fields(&self) -> &PhpArray {
        &self.additional_fields
    }
    fn is_user_logged_in(&self) -> bool {
        self.user_id > 0
    }
    fn current_user_can(&self, cap: &str) -> bool {
        self.user_has_cap(cap)
    }
    fn post_type_view_config_cap(&self, name: &str) -> Option<(bool, String)> {
        match name {
            "post" | "attachment" => Some((true, "edit_posts".to_string())),
            "page" => Some((true, "edit_pages".to_string())),
            "wp_block" => Some((true, "edit_posts".to_string())),
            "wp_template" | "wp_template_part" | "wp_global_styles" | "wp_navigation"
            | "wp_font_family" | "wp_font_face" | "nav_menu_item" => {
                Some((true, "edit_theme_options".to_string()))
            }
            "revision" | "custom_css" | "customize_changeset" | "oembed_cache" | "user_request" => {
                Some((false, "edit_posts".to_string()))
            }
            _ => None,
        }
    }
    fn taxonomy_view_config_cap(&self, name: &str) -> Option<(bool, String)> {
        match name {
            "category" | "wp_pattern_category" => Some((true, "manage_categories".to_string())),
            "post_tag" => Some((true, "manage_post_tags".to_string())),
            "nav_menu" => Some((true, "edit_theme_options".to_string())),
            "post_format" | "wp_theme" | "wp_template_part_area" => {
                Some((false, "manage_categories".to_string()))
            }
            _ => None,
        }
    }
    fn get_entity_view_config(&mut self, kind: &str, name: &str) -> PhpArray {
        let data = view_config_data();
        if let Some(entities) = data["entities"].as_array() {
            for e in entities {
                if e["kind"].as_str() == Some(kind) && e["name"].as_str() == Some(name) {
                    return json_to_array(&e["response"]);
                }
            }
        }
        json_to_array(&data["generic"])
    }
}

impl RestUrlDetailsContext for BatchCtx {
    fn additional_fields(&self) -> &PhpArray {
        &self.additional_fields
    }
    fn invoke_additional_field_get(
        &mut self,
        _callback: &Value,
        object: &PhpArray,
        _field_name: &[u8],
        _request: &WpRestRequest,
        object_type: &Value,
    ) -> Value {
        self.eval_extra_field_get(object, object_type)
    }
    fn is_user_logged_in(&self) -> bool {
        self.user_id > 0
    }
    fn current_user_can(&self, cap: &str) -> bool {
        self.user_has_cap(cap)
    }
    fn rest_post_type_edit_caps(&self) -> Vec<String> {
        vec![
            "edit_posts".to_string(),
            "edit_pages".to_string(),
            "edit_theme_options".to_string(),
        ]
    }
    fn bloginfo_version(&self) -> String {
        "7.1.4".to_string()
    }
    fn bloginfo_url(&self) -> String {
        "https://example.test".to_string()
    }
    fn safe_remote_get(&mut self, url: &[u8], args: &PhpArray) -> Result<(i64, Vec<u8>), Value> {
        let url_str = String::from_utf8_lossy(url).into_owned();
        let ua = args.get(&key("user-agent")).cloned().unwrap_or(Value::Null);
        let limit = args
            .get(&key("limit_response_size"))
            .cloned()
            .unwrap_or(Value::Null);
        self.http_log.push(Value::Array(assoc(vec![
            ("url", text(&url_str)),
            ("user_agent", ua),
            ("limit_response_size", limit),
        ])));
        let Some(page) = self.remote_pages.get(&url_str) else {
            return Err(Value::Null);
        };
        if page.error.is_some() {
            return Err(Value::Null);
        }
        Ok((page.code, page.body.clone()))
    }
    fn get_site_transient(&self, transient_key: &str) -> Value {
        self.transients
            .get(transient_key)
            .cloned()
            .unwrap_or(Value::Bool(false))
    }
    fn set_site_transient(&mut self, transient_key: &str, value: Value, _expiration: i64) -> bool {
        self.transients.insert(transient_key.to_string(), value);
        true
    }
}

impl RestBlockPatternsContext for BatchCtx {
    fn additional_fields(&self) -> &PhpArray {
        &self.additional_fields
    }
    fn invoke_additional_field_get(
        &mut self,
        _callback: &Value,
        object: &PhpArray,
        _field_name: &[u8],
        _request: &WpRestRequest,
        object_type: &Value,
    ) -> Value {
        self.eval_extra_field_get(object, object_type)
    }
    fn is_user_logged_in(&self) -> bool {
        self.user_id > 0
    }
    fn current_user_can(&self, cap: &str) -> bool {
        self.user_has_cap(cap)
    }
    fn rest_post_type_edit_caps(&self) -> Vec<String> {
        vec![
            "edit_posts".to_string(),
            "edit_pages".to_string(),
            "edit_theme_options".to_string(),
        ]
    }
    fn block_patterns_registry(&self) -> &BlockPatternsRegistry {
        &self.patterns
    }
    fn block_patterns_registry_mut(&mut self) -> &mut BlockPatternsRegistry {
        &mut self.patterns
    }
    fn block_pattern_categories_registry(&self) -> &BlockPatternCategoriesRegistry {
        &self.pattern_categories
    }
}

impl RestNavigationFallbackContext for BatchCtx {
    fn additional_fields(&self) -> &PhpArray {
        &self.additional_fields
    }
    fn invoke_additional_field_get(
        &mut self,
        _callback: &Value,
        object: &PhpArray,
        _field_name: &[u8],
        _request: &WpRestRequest,
        object_type: &Value,
    ) -> Value {
        self.eval_extra_field_get(object, object_type)
    }
    fn is_user_logged_in(&self) -> bool {
        self.user_id > 0
    }
    fn current_user_can(&self, cap: &str) -> bool {
        self.user_has_cap(cap)
    }
    fn post_type_nav_caps(&self, _post_type: &str) -> (String, String) {
        (
            "edit_theme_options".to_string(),
            "edit_theme_options".to_string(),
        )
    }
    fn get_fallback_navigation_post_id(&mut self) -> Option<i64> {
        self.fallback_post_id
    }
    fn rest_route_for_post(&self, post_id: i64) -> String {
        format!("/wp/v2/navigation/{post_id}")
    }
    fn rest_url(&mut self, path: &str) -> String {
        let trimmed = path.trim_start_matches('/');
        format!("https://example.test/index.php?rest_route=/{trimmed}")
    }
}

fn value_list(items: Vec<Value>) -> Value {
    let mut arr = PhpArray::new();
    for (i, item) in items.into_iter().enumerate() {
        arr.insert(Key::Int(i as i64), item);
    }
    Value::Array(arr)
}

fn eval_view_config(input: &Json) -> Result<Value, String> {
    let mut ctx = BatchCtx::new();
    let extra_spec = input.get("additional_fields").unwrap_or(&Json::Null);
    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .ok_or("missing ops")?;
    let mut out = Vec::new();

    for op_val in ops {
        let op = op_val.as_array().ok_or("op must be array")?;
        let cmd = op.first().and_then(Json::as_str).ok_or("missing cmd")?;
        match cmd {
            "set_user" => {
                ctx.user_id = op[1].as_i64().unwrap_or(0);
            }
            "register_routes" => {
                let mut server = RestServerRegistry::new(&mut ctx);
                let mut ctrl = WpRestViewConfigController::new();
                ctrl.register_routes(&mut ctx, &mut server);
                out.push(Value::Array(server.get_routes(&mut ctx, &text("wp/v2"))));
            }
            "get_item_schema" => {
                ctx.apply_additional_fields(extra_spec, op[1].as_bool().unwrap_or(false));
                let mut ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_item_schema(&ctx)));
            }
            "get_public_item_schema" => {
                ctx.apply_additional_fields(extra_spec, op[1].as_bool().unwrap_or(false));
                let mut ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_public_item_schema(&ctx)));
            }
            "get_view_base_schema" => {
                let ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_view_base_schema()));
            }
            "get_column_style_schema" => {
                let ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_column_style_schema()));
            }
            "get_table_layout_schema" => {
                let ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_table_layout_schema()));
            }
            "get_list_layout_schema" => {
                let ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_list_layout_schema()));
            }
            "get_combined_layout_schema" => {
                let ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_combined_layout_schema()));
            }
            "get_grid_layout_schema" => {
                let ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_grid_layout_schema()));
            }
            "get_form_layout_schema" => {
                let ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_form_layout_schema()));
            }
            "get_form_field_schema" => {
                let ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_form_field_schema()));
            }
            "get_form_schema" => {
                let ctrl = WpRestViewConfigController::new();
                out.push(Value::Array(ctrl.get_form_schema()));
            }
            "get_required_capability" => {
                let ctrl = WpRestViewConfigController::new();
                let kind = json_to_value(&op[1]);
                let name = json_to_value(&op[2]);
                let cap = ctrl.get_required_capability(&ctx, &kind, &name);
                out.push(cap.map(|s| text(&s)).unwrap_or(Value::Null));
            }
            "get_items_permissions_check" => {
                let ctrl = WpRestViewConfigController::new();
                let mut req = new_request("GET", "/wp/v2/view-config");
                req.set_param(&mut ctx, &text("kind"), &json_to_value(&op[1]));
                req.set_param(&mut ctx, &text("name"), &json_to_value(&op[2]));
                out.push(ctrl.get_items_permissions_check(&mut ctx, &mut req));
            }
            "cast_empty_objects" => {
                let ctrl = WpRestViewConfigController::new();
                let val = json_to_value(&op[1]);
                let schema = json_to_value(&op[2]);
                out.push(ctrl.cast_empty_objects(val, &schema));
            }
            "get_items" => {
                ctx.apply_additional_fields(extra_spec, false);
                let mut ctrl = WpRestViewConfigController::new();
                let mut req = new_request("GET", "/wp/v2/view-config");
                req.set_param(&mut ctx, &text("kind"), &json_to_value(&op[1]));
                req.set_param(&mut ctx, &text("name"), &json_to_value(&op[2]));
                out.push(outcome_to_wire_value(ctrl.get_items(&mut ctx, &mut req)));
            }
            other => return Err(format!("unknown view_config op: {other}")),
        }
    }
    Ok(value_list(out))
}

fn eval_url_details(input: &Json) -> Result<Value, String> {
    let mut ctx = BatchCtx::new();
    let extra_spec = input.get("additional_fields").unwrap_or(&Json::Null);
    if let Some(pages) = input.get("remote_pages").and_then(Json::as_object) {
        for (url, def) in pages {
            ctx.remote_pages.insert(
                url.clone(),
                FakeRemotePage {
                    code: def.get("code").and_then(Json::as_i64).unwrap_or(200),
                    body: def
                        .get("body")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .as_bytes()
                        .to_vec(),
                    error: def
                        .get("error")
                        .and_then(Json::as_str)
                        .map(ToString::to_string),
                },
            );
        }
    }

    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .ok_or("missing ops")?;
    let mut out = Vec::new();

    for op_val in ops {
        let op = op_val.as_array().ok_or("op must be array")?;
        let cmd = op.first().and_then(Json::as_str).ok_or("missing cmd")?;
        let mut ctrl = WpRestUrlDetailsController::new();
        match cmd {
            "set_user" => {
                ctx.user_id = op[1].as_i64().unwrap_or(0);
            }
            "register_routes" => {
                let mut server = RestServerRegistry::new(&mut ctx);
                ctrl.register_routes(&mut ctx, &mut server);
                out.push(Value::Array(
                    server.get_routes(&mut ctx, &text("wp-block-editor/v1")),
                ));
            }
            "get_item_schema" => {
                ctx.apply_additional_fields(extra_spec, op[1].as_bool().unwrap_or(false));
                out.push(Value::Array(ctrl.get_item_schema(&ctx)));
            }
            "get_public_item_schema" => {
                ctx.apply_additional_fields(extra_spec, op[1].as_bool().unwrap_or(false));
                out.push(Value::Array(ctrl.get_public_item_schema(&ctx)));
            }
            "permissions_check" => {
                out.push(ctrl.permissions_check(&ctx));
            }
            "build_cache_key_for_url" => {
                let u = op[1].as_str().unwrap_or("").as_bytes();
                out.push(text(&ctrl.build_cache_key_for_url(u)));
            }
            "get_cache" => {
                let k = op[1].as_str().unwrap_or("");
                out.push(ctrl.get_cache(&ctx, k));
            }
            "set_cache" => {
                let k = op[1].as_str().unwrap_or("");
                let data = json_to_value(&op[2]);
                let with_hook = op[3].as_bool().unwrap_or(false);
                let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                if with_hook {
                    let log = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_url_details_cache_expiration",
                        "wprs_ud_ttl",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_, args| {
                                let ttl = args.first().cloned().unwrap_or(Value::Null);
                                log.lock()
                                    .unwrap()
                                    .push(value_list(vec![text("cache_exp"), ttl]));
                                Value::Int(120)
                            }),
                        },
                    );
                }
                let ok = ctrl.set_cache(&mut ctx, k, data);
                if with_hook {
                    ctx.hooks()
                        .remove("rest_url_details_cache_expiration", "wprs_ud_ttl", 10);
                }
                let entries = hook_log.lock().unwrap().clone();
                out.push(Value::Array(assoc(vec![
                    ("ok", Value::Bool(ok)),
                    ("hook_log", value_list(entries)),
                ])));
            }
            "get_document_head" => {
                let html = op[1].as_str().unwrap_or("").as_bytes();
                out.push(Value::String(ctrl.get_document_head(html)));
            }
            "get_meta_with_content_elements" => {
                let html = op[1].as_str().unwrap_or("").as_bytes();
                out.push(Value::Array(ctrl.get_meta_with_content_elements(html)));
            }
            "get_metadata_from_meta_element" => {
                let html = op[1].as_str().unwrap_or("").as_bytes();
                let attr = op[2].as_str().unwrap_or("");
                let attr_val = op[3].as_str().unwrap_or("");
                let metas = ctrl.get_meta_with_content_elements(html);
                out.push(Value::String(
                    ctrl.get_metadata_from_meta_element(&metas, attr, attr_val),
                ));
            }
            "prepare_metadata_for_output" => {
                let s = op[1].as_str().unwrap_or("").as_bytes();
                out.push(Value::String(ctrl.prepare_metadata_for_output(s)));
            }
            "get_title" => {
                let html = op[1].as_str().unwrap_or("").as_bytes();
                out.push(Value::String(ctrl.get_title(html)));
            }
            "get_icon" => {
                let html = op[1].as_str().unwrap_or("").as_bytes();
                let u = op[2].as_str().unwrap_or("").as_bytes();
                out.push(Value::String(ctrl.get_icon(html, u)));
            }
            "get_description" => {
                let html = op[1].as_str().unwrap_or("").as_bytes();
                let metas = ctrl.get_meta_with_content_elements(html);
                out.push(Value::String(ctrl.get_description(&metas)));
            }
            "get_image" => {
                let html = op[1].as_str().unwrap_or("").as_bytes();
                let u = op[2].as_str().unwrap_or("").as_bytes();
                let metas = ctrl.get_meta_with_content_elements(html);
                out.push(Value::String(ctrl.get_image(&metas, u)));
            }
            "get_remote_url" => {
                ctx.http_log.clear();
                let u = op[1].as_str().unwrap_or("").as_bytes();
                let with_hook = op[2].as_bool().unwrap_or(false);
                let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                if with_hook {
                    let log = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_url_details_http_request_args",
                        "wprs_ud_args",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_, args| {
                                let mut req_args = match args.first().cloned() {
                                    Some(Value::Array(a)) => a,
                                    _ => PhpArray::new(),
                                };
                                let url_val = args.get(1).cloned().unwrap_or(Value::Null);
                                let limit = req_args
                                    .get(&key("limit_response_size"))
                                    .cloned()
                                    .unwrap_or(Value::Null);
                                let ua = req_args
                                    .get(&key("user-agent"))
                                    .cloned()
                                    .unwrap_or(Value::Null);
                                log.lock().unwrap().push(value_list(vec![
                                    text("http_args"),
                                    url_val,
                                    limit,
                                    ua,
                                ]));
                                req_args.insert(key("limit_response_size"), Value::Int(8192));
                                Value::Array(req_args)
                            }),
                        },
                    );
                }
                let res = ctrl.get_remote_url(&mut ctx, u);
                if with_hook {
                    ctx.hooks()
                        .remove("rest_url_details_http_request_args", "wprs_ud_args", 10);
                }
                let entries = hook_log.lock().unwrap().clone();
                out.push(Value::Array(assoc(vec![
                    ("result", res),
                    ("http_log", value_list(ctx.http_log.clone())),
                    ("hook_log", value_list(entries)),
                ])));
            }
            "parse_url_details" => {
                ctx.http_log.clear();
                let u = op[1].as_str().unwrap_or("");
                let with_hooks = op[2].as_bool().unwrap_or(false);
                let with_extra = op[3].as_bool().unwrap_or(false);
                ctx.apply_additional_fields(extra_spec, with_extra);
                let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                if with_hooks {
                    let log1 = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_url_details_http_request_args",
                        "wprs_ud_parse_args",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_, args| {
                                let url_val = args.get(1).cloned().unwrap_or(Value::Null);
                                log1.lock()
                                    .unwrap()
                                    .push(value_list(vec![text("http_args"), url_val]));
                                args.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );

                    let log2 = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_url_details_cache_expiration",
                        "wprs_ud_parse_ttl",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_, args| {
                                let ttl = args.first().cloned().unwrap_or(Value::Null);
                                log2.lock()
                                    .unwrap()
                                    .push(value_list(vec![text("cache_exp"), ttl.clone()]));
                                ttl
                            }),
                        },
                    );

                    let log3 = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_prepare_url_details",
                        "wprs_ud_parse_prep",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(move |_, args| {
                                let resp_val = args.first().cloned().unwrap_or(Value::Null);
                                let url_val = args.get(1).cloned().unwrap_or(Value::Null);
                                let body_len = args
                                    .get(3)
                                    .map(|v| v.to_string_bytes().len() as i64)
                                    .unwrap_or(0);
                                log3.lock().unwrap().push(value_list(vec![
                                    text("prepare"),
                                    url_val,
                                    Value::Int(body_len),
                                ]));
                                let mut resp = unpack_response(
                                    resp_val,
                                    WpRestResponse::new(
                                        Value::Array(PhpArray::new()),
                                        &Value::Int(200),
                                        Value::Array(PhpArray::new()),
                                    ),
                                );
                                if let Value::Array(mut data) = resp.get_data().clone() {
                                    data.insert(key("filtered"), Value::Bool(true));
                                    resp.set_data(Value::Array(data));
                                }
                                pack_response(&resp)
                            }),
                        },
                    );
                }

                let mut req = new_request("GET", "/wp-block-editor/v1/url-details");
                req.set_param(&mut ctx, &text("url"), &text(u));
                let res = ctrl.parse_url_details(&mut ctx, &mut req);
                if with_hooks {
                    ctx.hooks().remove(
                        "rest_url_details_http_request_args",
                        "wprs_ud_parse_args",
                        10,
                    );
                    ctx.hooks().remove(
                        "rest_url_details_cache_expiration",
                        "wprs_ud_parse_ttl",
                        10,
                    );
                    ctx.hooks()
                        .remove("rest_prepare_url_details", "wprs_ud_parse_prep", 10);
                }
                let entries = hook_log.lock().unwrap().clone();
                out.push(Value::Array(assoc(vec![
                    ("response", outcome_to_wire_value(res)),
                    ("http_log", value_list(ctx.http_log.clone())),
                    ("hook_log", value_list(entries)),
                ])));
            }
            other => return Err(format!("unknown url_details op: {other}")),
        }
    }
    Ok(value_list(out))
}

fn eval_block_patterns(input: &Json) -> Result<Value, String> {
    let mut ctx = BatchCtx::new();
    let extra_spec = input.get("additional_fields").unwrap_or(&Json::Null);
    if let Some(patterns) = input.get("patterns").and_then(Json::as_array) {
        let mut notices = Vec::new();
        for p in patterns {
            let pair = p.as_array().ok_or("pattern entry must be array")?;
            let name = json_to_value(&pair[0]);
            let props = json_to_array(&pair[1]);
            let mut reg = std::mem::take(&mut ctx.patterns);
            reg.register(&mut ctx, &name, &props, &mut notices);
            ctx.patterns = reg;
        }
    }

    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .ok_or("missing ops")?;
    let mut out = Vec::new();

    for op_val in ops {
        let op = op_val.as_array().ok_or("op must be array")?;
        let cmd = op.first().and_then(Json::as_str).ok_or("missing cmd")?;
        let mut ctrl = WpRestBlockPatternsController::new();
        match cmd {
            "set_user" => {
                ctx.user_id = op[1].as_i64().unwrap_or(0);
            }
            "register_routes" => {
                let mut server = RestServerRegistry::new(&mut ctx);
                ctrl.register_routes(&mut ctx, &mut server);
                out.push(Value::Array(server.get_routes(&mut ctx, &text("wp/v2"))));
            }
            "get_item_schema" => {
                ctx.apply_additional_fields(extra_spec, op[1].as_bool().unwrap_or(false));
                out.push(Value::Array(ctrl.get_item_schema(&ctx)));
            }
            "get_public_item_schema" => {
                ctx.apply_additional_fields(extra_spec, op[1].as_bool().unwrap_or(false));
                out.push(Value::Array(ctrl.get_public_item_schema(&ctx)));
            }
            "get_items_permissions_check" => {
                let req = new_request("GET", "/wp/v2/block-patterns/patterns");
                out.push(ctrl.get_items_permissions_check(&ctx, &req));
            }
            "migrate_pattern_categories" => {
                let pat = json_to_array(&op[1]);
                out.push(Value::Array(ctrl.migrate_pattern_categories(pat)));
            }
            "prepare_item_for_response" => {
                let slug = op[1].as_str().unwrap_or("");
                let mut params = op[2].as_object().cloned().unwrap_or_default();
                let add_extra = params
                    .remove("add_extra")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                ctx.apply_additional_fields(extra_spec, add_extra);
                let mut reg = std::mem::take(&mut ctx.patterns);
                let item = match reg.get_registered(&mut ctx, &text(slug)) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                ctx.patterns = reg;
                let mut req = new_request("GET", "/wp/v2/block-patterns/patterns");
                for (k, v) in params {
                    req.set_param(&mut ctx, &text(&k), &json_to_value(&v));
                }
                out.push(outcome_to_wire_value(
                    ctrl.prepare_item_for_response(&mut ctx, item, &mut req),
                ));
            }
            "get_items" => {
                ctx.apply_additional_fields(extra_spec, false);
                let mut req = new_request("GET", "/wp/v2/block-patterns/patterns");
                if let Some(params) = op[1].as_object() {
                    for (k, v) in params {
                        req.set_param(&mut ctx, &text(k), &json_to_value(v));
                    }
                }
                out.push(outcome_to_wire_value(ctrl.get_items(&mut ctx, &mut req)));
            }
            other => return Err(format!("unknown block_patterns op: {other}")),
        }
    }
    Ok(value_list(out))
}

fn eval_block_pattern_categories(input: &Json) -> Result<Value, String> {
    let mut ctx = BatchCtx::new();
    let extra_spec = input.get("additional_fields").unwrap_or(&Json::Null);
    if let Some(cats) = input.get("categories").and_then(Json::as_array) {
        let mut notices = Vec::new();
        for c in cats {
            let pair = c.as_array().ok_or("category entry must be array")?;
            let name = json_to_value(&pair[0]);
            let props = json_to_array(&pair[1]);
            let mut reg = std::mem::take(&mut ctx.pattern_categories);
            reg.register(&mut ctx, &name, &props, &mut notices);
            ctx.pattern_categories = reg;
        }
    }

    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .ok_or("missing ops")?;
    let mut out = Vec::new();

    for op_val in ops {
        let op = op_val.as_array().ok_or("op must be array")?;
        let cmd = op.first().and_then(Json::as_str).ok_or("missing cmd")?;
        let mut ctrl = WpRestBlockPatternCategoriesController::new();
        match cmd {
            "set_user" => {
                ctx.user_id = op[1].as_i64().unwrap_or(0);
            }
            "register_routes" => {
                let mut server = RestServerRegistry::new(&mut ctx);
                ctrl.register_routes(&mut ctx, &mut server);
                out.push(Value::Array(server.get_routes(&mut ctx, &text("wp/v2"))));
            }
            "get_item_schema" => {
                ctx.apply_additional_fields(extra_spec, op[1].as_bool().unwrap_or(false));
                out.push(Value::Array(ctrl.get_item_schema(&ctx)));
            }
            "get_public_item_schema" => {
                ctx.apply_additional_fields(extra_spec, op[1].as_bool().unwrap_or(false));
                out.push(Value::Array(ctrl.get_public_item_schema(&ctx)));
            }
            "get_items_permissions_check" => {
                let req = new_request("GET", "/wp/v2/block-patterns/categories");
                out.push(ctrl.get_items_permissions_check(&ctx, &req));
            }
            "get_items" => {
                ctx.apply_additional_fields(extra_spec, false);
                let method = op[1].as_str().unwrap_or("GET");
                let mut req = new_request(method, "/wp/v2/block-patterns/categories");
                if let Some(params) = op[2].as_object() {
                    for (k, v) in params {
                        req.set_param(&mut ctx, &text(k), &json_to_value(v));
                    }
                }
                out.push(outcome_to_wire_value(ctrl.get_items(&mut ctx, &mut req)));
            }
            "prepare_item_for_response" => {
                let item = json_to_array(&op[1]);
                let mut params = op[2].as_object().cloned().unwrap_or_default();
                let add_extra = params
                    .remove("add_extra")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                ctx.apply_additional_fields(extra_spec, add_extra);
                let mut req = new_request("GET", "/wp/v2/block-patterns/categories");
                for (k, v) in params {
                    req.set_param(&mut ctx, &text(&k), &json_to_value(&v));
                }
                out.push(outcome_to_wire_value(
                    ctrl.prepare_item_for_response(&mut ctx, &item, &mut req),
                ));
            }
            other => return Err(format!("unknown block_pattern_categories op: {other}")),
        }
    }
    Ok(value_list(out))
}

fn eval_nav_fallback(input: &Json) -> Result<Value, String> {
    let mut ctx = BatchCtx::new();
    let extra_spec = input.get("additional_fields").unwrap_or(&Json::Null);
    let nav_post_id = input
        .get("nav_post_id")
        .and_then(Json::as_i64)
        .unwrap_or(92401);
    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .ok_or("missing ops")?;
    let mut out = Vec::new();

    for op_val in ops {
        let op = op_val.as_array().ok_or("op must be array")?;
        let cmd = op.first().and_then(Json::as_str).ok_or("missing cmd")?;
        let mut ctrl = WpRestNavigationFallbackController::new();
        match cmd {
            "set_user" => {
                ctx.user_id = op[1].as_i64().unwrap_or(0);
            }
            "register_routes" => {
                let mut server = RestServerRegistry::new(&mut ctx);
                ctrl.register_routes(&mut ctx, &mut server);
                out.push(Value::Array(
                    server.get_routes(&mut ctx, &text("wp-block-editor/v1")),
                ));
            }
            "get_item_schema" => {
                ctx.apply_additional_fields(extra_spec, op[1].as_bool().unwrap_or(false));
                out.push(Value::Array(ctrl.get_item_schema(&ctx)));
            }
            "get_item_permissions_check" => {
                let mut req = new_request("GET", "/wp-block-editor/v1/navigation-fallback");
                if let Some(params) = op[1].as_object() {
                    for (k, v) in params {
                        req.set_param(&mut ctx, &text(k), &json_to_value(v));
                    }
                }
                out.push(ctrl.get_item_permissions_check(&mut ctx, &mut req));
            }
            "prepare_links" => {
                let post_id = op[1].as_i64().unwrap_or(nav_post_id);
                out.push(Value::Array(ctrl.prepare_links(&mut ctx, post_id)));
            }
            "prepare_item_for_response" => {
                let post_id = op[1].as_i64().unwrap_or(nav_post_id);
                let mut params = op[2].as_object().cloned().unwrap_or_default();
                let add_extra = params
                    .remove("add_extra")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                ctx.apply_additional_fields(extra_spec, add_extra);
                let mut req = new_request("GET", "/wp-block-editor/v1/navigation-fallback");
                for (k, v) in params {
                    req.set_param(&mut ctx, &text(&k), &json_to_value(&v));
                }
                out.push(outcome_to_wire_value(
                    ctrl.prepare_item_for_response(&mut ctx, post_id, &mut req),
                ));
            }
            "get_item_missing" => {
                ctx.apply_additional_fields(extra_spec, false);
                ctx.fallback_post_id = None;
                let mut req = new_request("GET", "/wp-block-editor/v1/navigation-fallback");
                if let Some(params) = op[1].as_object() {
                    for (k, v) in params {
                        req.set_param(&mut ctx, &text(k), &json_to_value(v));
                    }
                }
                out.push(outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req)));
            }
            "get_item_existing" => {
                ctx.apply_additional_fields(extra_spec, false);
                ctx.fallback_post_id = Some(nav_post_id);
                let mut req = new_request("GET", "/wp-block-editor/v1/navigation-fallback");
                if let Some(params) = op[1].as_object() {
                    for (k, v) in params {
                        req.set_param(&mut ctx, &text(k), &json_to_value(v));
                    }
                }
                out.push(outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req)));
            }
            other => return Err(format!("unknown nav_fallback op: {other}")),
        }
    }
    Ok(value_list(out))
}

pub fn evaluate(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let val = match function {
        "WP_REST_View_Config_Controller::get_items" => eval_view_config(&input),
        "WP_REST_URL_Details_Controller::parse_url_details" => eval_url_details(&input),
        "WP_REST_Block_Patterns_Controller::get_items" => eval_block_patterns(&input),
        "WP_REST_Block_Pattern_Categories_Controller::get_item_schema" => {
            eval_block_pattern_categories(&input)
        }
        "WP_REST_Navigation_Fallback_Controller::get_item" => eval_nav_fallback(&input),
        other => {
            return Err(format!("unsupported function in rest_endpoints_batch: {other}").into());
        }
    }
    .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
    Ok(wire_json(&val))
}
