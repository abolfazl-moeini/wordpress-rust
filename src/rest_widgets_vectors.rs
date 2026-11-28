//! Differential vector evaluator for:
//! - `WP_REST_Widgets_Controller` (`wp-includes/rest-api/endpoints/class-wp-rest-widgets-controller.php`)
//! - `WP_REST_Widget_Types_Controller` (`wp-includes/rest-api/endpoints/class-wp-rest-widget-types-controller.php`)

use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use wprs_auth::cookie::hmac_md5_hex;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::{EscapeContext, esc_attr, esc_html, esc_textarea};
use wprs_formatting::kses::{KsesContext, KsesState};
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::text::sanitize_text_field;
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{Callback, HookContext, Hooks, apply_filters};
use wprs_model::widgets_api::{
    WidgetRegistry, wp_get_sidebars_widgets, wp_map_sidebars_widgets, wp_parse_widget_id,
    wp_remove_unregistered_widgets, wp_set_sidebars_widgets,
};
use wprs_php::storage::php_serialize;
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::request::WpRestRequest;
use wprs_rest::response::WpRestResponse;
use wprs_rest::search_controller::RestOutcome;
use wprs_rest::server_registry::RestServerRegistry;
use wprs_rest::sidebars_controller::{pack_response, unpack_response};
use wprs_rest::widget_types_controller::{RestWidgetTypesContext, WpRestWidgetTypesController};
use wprs_rest::widgets_controller::{
    RestWidgetsContext, WpRestWidgetsController, sanitize_widget_form_data,
};

#[derive(Debug)]
struct VecErr;
impl std::fmt::Display for VecErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("vector error")
    }
}
impl std::error::Error for VecErr {}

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
        Value::Object { class, properties } if class == "WP_Error" => {
            wire_json(&wp_error_to_wire_value(&Value::Object {
                class: class.clone(),
                properties: properties.clone(),
            }))
        }
        Value::Object { class, .. } => {
            let mut wrap = PhpArray::new();
            wrap.insert(key("__instance"), text(class));
            wire_json(&Value::Array(wrap))
        }
    }
}

fn esc_html_bytes(ctx: &mut WidgetsTestCtx, bytes: &[u8]) -> Vec<u8> {
    esc_html(ctx, bytes)
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| bytes.to_vec())
}

fn esc_attr_bytes(ctx: &mut WidgetsTestCtx, bytes: &[u8]) -> Vec<u8> {
    esc_attr(ctx, bytes)
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| bytes.to_vec())
}

fn esc_textarea_bytes(ctx: &mut WidgetsTestCtx, bytes: &[u8]) -> Vec<u8> {
    esc_textarea(ctx, bytes)
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| bytes.to_vec())
}

fn sanitize_text_bytes(ctx: &mut WidgetsTestCtx, bytes: &[u8]) -> Vec<u8> {
    sanitize_text_field(ctx, Value::String(bytes.to_vec()))
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| bytes.to_vec())
}

fn base64_encode(data: &[u8]) -> Vec<u8> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(TABLE[(n >> 18) as usize & 63]);
        out.push(TABLE[(n >> 12) as usize & 63]);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63]
        } else {
            b'='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63]
        } else {
            b'='
        });
    }
    out
}

fn wp_unslash_value(v: &Value) -> Value {
    match v {
        Value::Array(arr) => {
            let mut out = PhpArray::new();
            for (k, val) in arr.iter() {
                out.insert(k.clone(), wp_unslash_value(val));
            }
            Value::Array(out)
        }
        Value::String(bytes) => {
            let mut out = Vec::with_capacity(bytes.len());
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    match bytes[i + 1] {
                        b'\\' | b'\'' | b'"' => {
                            out.push(bytes[i + 1]);
                            i += 2;
                            continue;
                        }
                        b'0' => {
                            out.push(0);
                            i += 2;
                            continue;
                        }
                        _ => {}
                    }
                }
                out.push(bytes[i]);
                i += 1;
            }
            Value::String(out)
        }
        other => other.clone(),
    }
}

fn wp_error_to_wire_value(err: &Value) -> Value {
    let Value::Object { class, properties } = err else {
        return err.clone();
    };
    if class != "WP_Error" {
        return err.clone();
    }
    let mut inner = PhpArray::new();
    inner.insert(
        key("code"),
        properties
            .get_bytes(b"code")
            .cloned()
            .unwrap_or(Value::Null),
    );
    inner.insert(
        key("message"),
        properties
            .get_bytes(b"message")
            .cloned()
            .unwrap_or(Value::Null),
    );
    inner.insert(
        key("data"),
        properties
            .get_bytes(b"data")
            .cloned()
            .unwrap_or(Value::Null),
    );
    let mut outer = PhpArray::new();
    outer.insert(key("__wp_error"), Value::Array(inner));
    Value::Array(outer)
}

fn convert_wire_objects(v: Value) -> Value {
    match v {
        Value::Object { class, properties } => {
            if class == "WP_Error" {
                return wp_error_to_wire_value(&Value::Object { class, properties });
            }
            let mut outer = PhpArray::new();
            outer.insert(key("__instance"), text(&class));
            Value::Array(outer)
        }
        Value::Array(arr) => {
            let mut out = PhpArray::new();
            for (k, val) in arr.iter() {
                out.insert(k.clone(), convert_wire_objects(val.clone()));
            }
            Value::Array(out)
        }
        other => other,
    }
}

fn response_to_wire_value(resp: &WpRestResponse) -> Value {
    let mut inner = PhpArray::new();
    inner.insert(key("data"), convert_wire_objects(resp.get_data().clone()));
    inner.insert(key("status"), Value::Int(resp.get_status()));
    inner.insert(key("headers"), resp.get_headers().clone());
    inner.insert(key("links"), Value::Array(resp.get_links().clone()));
    let mut outer = PhpArray::new();
    outer.insert(key("__rest_response"), Value::Array(inner));
    Value::Array(outer)
}

fn outcome_to_wire_value(outcome: RestOutcome) -> Value {
    match outcome {
        RestOutcome::Response(r) => response_to_wire_value(&r),
        RestOutcome::Error(e) => wp_error_to_wire_value(&e),
    }
}

#[derive(Clone, Debug)]
struct TestWidgetFactoryEntry {
    id_base: Vec<u8>,
    class_name: String,
    name: Vec<u8>,
    classname: Vec<u8>,
    description: Vec<u8>,
    show_instance_in_rest: bool,
    number: i64,
    updated: bool,
    instances: BTreeMap<i64, PhpArray>,
}

struct WidgetsTestCtx {
    hooks: Hooks<Self>,
    utf8: Option<bool>,
    entities: EntityTables,
    protocols: ProtocolState,
    kses: KsesState<VecErr>,
    widget_registry: WidgetRegistry,
    factory: BTreeMap<Vec<u8>, TestWidgetFactoryEntry>,
    single_state: Vec<u8>,
    user_id: i64,
    additional_fields: PhpArray,
    in_widget_form_buf: Arc<Mutex<Vec<u8>>>,
}

impl WidgetsTestCtx {
    fn new() -> Self {
        Self {
            hooks: Hooks::new(Arc::new(wprs_hooks::Registry::default())),
            utf8: None,
            entities: EntityTables::default(),
            protocols: ProtocolState::default(),
            kses: KsesState::default(),
            widget_registry: WidgetRegistry::default(),
            factory: BTreeMap::new(),
            single_state: b"initial-single".to_vec(),
            user_id: 0,
            additional_fields: PhpArray::new(),
            in_widget_form_buf: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn setup_env(&mut self, input: &Json, function: &str) {
        self.single_state = b"initial-single".to_vec();
        self.widget_registry = WidgetRegistry::default();
        self.factory.clear();

        if let Some(sidebars) = input.get("sidebars").and_then(|v| v.as_array()) {
            for sb in sidebars {
                let arr = json_to_array(sb);
                if let Some(id) = arr.get_bytes(b"id") {
                    self.widget_registry
                        .sidebars
                        .insert(Key::from_bytes(id.to_string_bytes()), Value::Array(arr));
                }
            }
        }

        // Build Wprs_Note_Widget & Wprs_Legacy_Widget factory entries.
        let mut note_instances = BTreeMap::new();
        if let Some(obj) = input.get("note_instances").and_then(|v| v.as_object()) {
            for (num_s, inst_v) in obj {
                if let Ok(n) = num_s.parse::<i64>() {
                    note_instances.insert(n, json_to_array(inst_v));
                }
            }
        } else {
            let mut inst = PhpArray::new();
            inst.insert(key("title"), text("Hello Note"));
            inst.insert(key("body"), text("Alpha"));
            note_instances.insert(2, inst);
        }

        let mut legacy_instances = BTreeMap::new();
        if let Some(obj) = input.get("legacy_instances").and_then(|v| v.as_object()) {
            for (num_s, inst_v) in obj {
                if let Ok(n) = num_s.parse::<i64>() {
                    legacy_instances.insert(n, json_to_array(inst_v));
                }
            }
        } else {
            let mut inst = PhpArray::new();
            inst.insert(key("label"), text("Legacy Alpha"));
            legacy_instances.insert(2, inst);
        }

        let note_entry = TestWidgetFactoryEntry {
            id_base: b"wprs_note".to_vec(),
            class_name: "Wprs_Note_Widget".into(),
            name: b"Note &amp; &#8220;Memo&#8221;".to_vec(),
            classname: b"widget_wprs_note".to_vec(),
            description: b"Simple &amp; &quot;quoted&quot; note widget.".to_vec(),
            show_instance_in_rest: true,
            number: -1,
            updated: false,
            instances: note_instances,
        };
        let legacy_entry = TestWidgetFactoryEntry {
            id_base: b"wprs_legacy".to_vec(),
            class_name: "Wprs_Legacy_Widget".into(),
            name: b"Legacy Box".to_vec(),
            classname: b"widget_wprs_legacy".to_vec(),
            description: b"No raw instance.".to_vec(),
            show_instance_in_rest: false,
            number: -1,
            updated: false,
            instances: legacy_instances,
        };

        for entry in [note_entry, legacy_entry] {
            let id_base = entry.id_base.clone();
            let nums: Vec<i64> = entry.instances.keys().copied().collect();
            self.factory.insert(id_base.clone(), entry);
            for n in nums {
                self.register_factory_widget_instance(&id_base, n);
            }
            // Also register template (-1) if no instances existed (matches WP_Widget::_register).
            if self.factory[&id_base].instances.is_empty() {
                self.register_factory_widget_instance(&id_base, -1);
            }
        }

        // Register wprs_single (non-WP_Widget with control + update).
        let mut single_cls = PhpArray::new();
        single_cls.insert(Key::Int(0), text("cls_a"));
        single_cls.insert(Key::Int(1), text("cls_b"));
        let mut single_w = PhpArray::new();
        single_w.insert(key("id"), text("wprs_single"));
        single_w.insert(key("name"), text("Single &apos;Widget&apos;"));
        single_w.insert(key("callback"), text("wprs_single_cb"));
        single_w.insert(key("params"), Value::Array(PhpArray::new()));
        single_w.insert(key("classname"), Value::Array(single_cls));
        single_w.insert(key("description"), text("Single widget &amp; desc."));
        self.widget_registry
            .widgets
            .insert(key("wprs_single"), Value::Array(single_w));
        let mut single_ctrl = PhpArray::new();
        single_ctrl.insert(key("id"), text("wprs_single"));
        single_ctrl.insert(key("callback"), text("wprs_single_ctrl"));
        self.widget_registry
            .controls
            .insert(key("wprs_single"), Value::Array(single_ctrl));
        let mut single_upd = PhpArray::new();
        single_upd.insert(key("callback"), text("wprs_single_upd"));
        self.widget_registry
            .updates
            .insert(key("wprs_single"), Value::Array(single_upd));

        // Register wprs_readonly (non-WP_Widget without update callback).
        let mut ro_w = PhpArray::new();
        ro_w.insert(key("id"), text("wprs_readonly"));
        ro_w.insert(key("name"), text("Readonly Widget"));
        ro_w.insert(key("callback"), text("wprs_ro_cb"));
        ro_w.insert(key("params"), Value::Array(PhpArray::new()));
        ro_w.insert(key("classname"), text("ro_cls"));
        ro_w.insert(key("description"), text("Cannot be updated."));
        self.widget_registry
            .widgets
            .insert(key("wprs_readonly"), Value::Array(ro_w));

        if function == "WP_REST_Widget_Types_Controller::encode_form_data" {
            let mut obj_cls = PhpArray::new();
            obj_cls.insert(Key::Int(0), text("prefix"));
            obj_cls.insert(
                Key::Int(1),
                Value::Object {
                    class: "Wprs_Class_Marker".into(),
                    properties: PhpArray::new(),
                },
            );
            let mut obj_w = PhpArray::new();
            obj_w.insert(key("id"), text("wprs_objcls"));
            obj_w.insert(key("name"), text("Obj &lt;Cls&gt;"));
            obj_w.insert(key("description"), text("Has object classname."));
            obj_w.insert(key("callback"), text("wprs_objcls_cb"));
            obj_w.insert(key("params"), Value::Array(PhpArray::new()));
            obj_w.insert(key("classname"), Value::Array(obj_cls));
            self.widget_registry
                .widgets
                .insert(key("wprs_objcls"), Value::Array(obj_w));
        }

        if let Some(sw) = input.get("sidebars_widgets") {
            let sw_val = json_to_value(sw);
            self.widget_registry.sidebars_widgets_option = sw_val.clone();
            self.widget_registry.sidebars_widgets_cache = sw_val;
        }
    }

    fn register_factory_widget_instance(&mut self, id_base: &[u8], number: i64) {
        let Some(entry) = self.factory.get(id_base).cloned() else {
            return;
        };
        let wid = if number == -1 {
            [id_base, b"-__i__"].concat()
        } else {
            [id_base, b"-", number.to_string().as_bytes()].concat()
        };
        let mut w = PhpArray::new();
        w.insert(key("id"), Value::String(wid.clone()));
        w.insert(key("name"), Value::String(entry.name.clone()));
        w.insert(key("callback"), text("display_callback"));
        w.insert(key("params"), Value::Array(PhpArray::new()));
        w.insert(key("classname"), Value::String(entry.classname.clone()));
        w.insert(key("description"), Value::String(entry.description.clone()));
        self.widget_registry
            .widgets
            .insert(Key::from_bytes(wid.clone()), Value::Array(w));

        let mut c = PhpArray::new();
        c.insert(key("id"), Value::String(wid.clone()));
        c.insert(key("callback"), text("form_callback"));
        self.widget_registry
            .controls
            .insert(Key::from_bytes(wid), Value::Array(c));

        let mut u = PhpArray::new();
        u.insert(key("callback"), text("update_callback"));
        self.widget_registry
            .updates
            .insert(Key::from_bytes(id_base.to_vec()), Value::Array(u));
    }

    fn render_factory_widget(
        &mut self,
        id_base: &[u8],
        before_widget: &[u8],
        after_widget: &[u8],
        before_title: &[u8],
        after_title: &[u8],
        instance: &PhpArray,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        if id_base == b"wprs_note" {
            let title = instance
                .get_bytes(b"title")
                .filter(|v| !matches!(v, Value::Null))
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            let body = instance
                .get_bytes(b"body")
                .filter(|v| !matches!(v, Value::Null))
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            out.extend_from_slice(before_widget);
            if !title.is_empty() {
                out.extend_from_slice(before_title);
                out.extend_from_slice(&esc_html_bytes(self, &title));
                out.extend_from_slice(after_title);
            }
            out.extend_from_slice(b"<div class=\"note-body\">");
            out.extend_from_slice(&esc_html_bytes(self, &body));
            out.extend_from_slice(b"</div>");
            out.extend_from_slice(after_widget);
        } else if id_base == b"wprs_legacy" {
            let label = instance
                .get_bytes(b"label")
                .filter(|v| !matches!(v, Value::Null))
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            out.extend_from_slice(before_widget);
            out.extend_from_slice(b"<span class=\"legacy\">");
            out.extend_from_slice(&esc_html_bytes(self, &label));
            out.extend_from_slice(b"</span>");
            out.extend_from_slice(after_widget);
        }
        out
    }

    fn form_factory_widget(
        &mut self,
        id_base: &[u8],
        number: i64,
        instance: &PhpArray,
    ) -> (Vec<u8>, Value) {
        let num_str = number.to_string();
        if id_base == b"wprs_note" {
            let title = instance
                .get_bytes(b"title")
                .filter(|v| !matches!(v, Value::Null))
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            let body = instance
                .get_bytes(b"body")
                .filter(|v| !matches!(v, Value::Null))
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            let fid_title = format!("widget-wprs_note-{num_str}-title");
            let fname_title = format!("widget-wprs_note[{num_str}][title]");
            let fname_body = format!("widget-wprs_note[{num_str}][body]");
            let mut out = Vec::new();
            out.extend_from_slice(b"<p><input id=\"");
            out.extend_from_slice(&esc_attr_bytes(self, fid_title.as_bytes()));
            out.extend_from_slice(b"\" name=\"");
            out.extend_from_slice(&esc_attr_bytes(self, fname_title.as_bytes()));
            out.extend_from_slice(b"\" value=\"");
            out.extend_from_slice(&esc_attr_bytes(self, &title));
            out.extend_from_slice(b"\"><textarea name=\"");
            out.extend_from_slice(&esc_attr_bytes(self, fname_body.as_bytes()));
            out.extend_from_slice(b"\">");
            out.extend_from_slice(&esc_textarea_bytes(self, &body));
            out.extend_from_slice(b"</textarea></p>");
            (out, text("form_ok"))
        } else if id_base == b"wprs_legacy" {
            let label = instance
                .get_bytes(b"label")
                .filter(|v| !matches!(v, Value::Null))
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            let fid_label = format!("widget-wprs_legacy-{num_str}-label");
            let fname_label = format!("widget-wprs_legacy[{num_str}][label]");
            let mut out = Vec::new();
            out.extend_from_slice(b"<p><input id=\"");
            out.extend_from_slice(&esc_attr_bytes(self, fid_label.as_bytes()));
            out.extend_from_slice(b"\" name=\"");
            out.extend_from_slice(&esc_attr_bytes(self, fname_label.as_bytes()));
            out.extend_from_slice(b"\" value=\"");
            out.extend_from_slice(&esc_attr_bytes(self, &label));
            out.extend_from_slice(b"\"></p>");
            (out, text("legacy_ok"))
        } else {
            (Vec::new(), Value::Null)
        }
    }

    fn update_factory_widget(
        &mut self,
        id_base: &[u8],
        new_instance: &Value,
        old_instance: &Value,
    ) -> Value {
        let mut inst = match old_instance {
            Value::Array(a) => a.clone(),
            _ => PhpArray::new(),
        };
        let new_arr = match new_instance {
            Value::Array(a) => a.clone(),
            _ => PhpArray::new(),
        };
        if id_base == b"wprs_note" {
            let t = new_arr
                .get_bytes(b"title")
                .filter(|v| !matches!(v, Value::Null))
                .map(|v| sanitize_text_bytes(self, &v.to_string_bytes()))
                .unwrap_or_default();
            let b = new_arr
                .get_bytes(b"body")
                .filter(|v| !matches!(v, Value::Null))
                .map(|v| sanitize_text_bytes(self, &v.to_string_bytes()))
                .unwrap_or_default();
            inst.insert(key("title"), Value::String(t));
            inst.insert(key("body"), Value::String(b));
        } else if id_base == b"wprs_legacy" {
            let l = new_arr
                .get_bytes(b"label")
                .filter(|v| !matches!(v, Value::Null))
                .map(|v| sanitize_text_bytes(self, &v.to_string_bytes()))
                .unwrap_or_default();
            inst.insert(key("label"), Value::String(l));
        }
        Value::Array(inst)
    }
}

impl HookContext for WidgetsTestCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl Utf8Context for WidgetsTestCtx {
    type Error = VecErr;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for WidgetsTestCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl ProtocolContext for WidgetsTestCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for WidgetsTestCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl KsesContext for WidgetsTestCtx {
    fn kses_state(&mut self) -> &mut KsesState<VecErr> {
        &mut self.kses
    }
}

fn sprintf_before_widget(template: &[u8], widget_id: &[u8], classname: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    let mut arg_idx = 0usize;
    while i < template.len() {
        if template[i] == b'%' {
            if template.get(i + 1) == Some(&b'%') {
                out.push(b'%');
                i += 2;
                continue;
            }
            if template.get(i + 1) == Some(&b'1')
                && template.get(i + 2) == Some(&b'$')
                && template.get(i + 3) == Some(&b's')
            {
                out.extend_from_slice(widget_id);
                i += 4;
                continue;
            }
            if template.get(i + 1) == Some(&b'2')
                && template.get(i + 2) == Some(&b'$')
                && template.get(i + 3) == Some(&b's')
            {
                out.extend_from_slice(classname);
                i += 4;
                continue;
            }
            if template.get(i + 1) == Some(&b's') {
                if arg_idx == 0 {
                    out.extend_from_slice(widget_id);
                } else {
                    out.extend_from_slice(classname);
                }
                arg_idx += 1;
                i += 2;
                continue;
            }
        }
        out.push(template[i]);
        i += 1;
    }
    out
}

impl RestWidgetsContext for WidgetsTestCtx {
    fn widget_registry(&self) -> &WidgetRegistry {
        &self.widget_registry
    }

    fn widget_registry_mut(&mut self) -> &mut WidgetRegistry {
        &mut self.widget_registry
    }

    fn run_retrieve_widgets(&mut self) {
        let allowed: Vec<Value> = self
            .widget_registry
            .widgets
            .iter()
            .map(|(k, _)| match k {
                Key::Int(n) => Value::Int(*n),
                Key::String(s) => Value::String(s.clone()),
            })
            .collect();
        let sw = match &self.widget_registry.sidebars_widgets_option {
            Value::Array(a) => a.clone(),
            _ => PhpArray::new(),
        };
        let cleaned = wp_remove_unregistered_widgets(&self.widget_registry, &sw, &allowed);
        let mapped_v =
            wp_map_sidebars_widgets(&self.widget_registry, &Value::Array(cleaned), &Value::Null);
        let mut mapped = match mapped_v {
            Value::Array(a) => a,
            _ => PhpArray::new(),
        };

        let mut shown: Vec<Vec<u8>> = Vec::new();
        let keys: Vec<Key> = mapped.iter().map(|(k, _)| k.clone()).collect();
        for k in keys {
            match mapped.get(&k) {
                Some(Value::Array(w)) => {
                    for (_, wid) in w.iter() {
                        shown.push(wid.to_string_bytes());
                    }
                }
                _ => {
                    mapped.insert(k, Value::Array(PhpArray::new()));
                }
            }
        }

        let mut lost: Vec<Value> = Vec::new();
        for wid_val in &allowed {
            let wid_bytes = wid_val.to_string_bytes();
            if shown.iter().any(|s| s == &wid_bytes) {
                continue;
            }
            let parsed = wp_parse_widget_id(&wid_bytes);
            if let Some(num) = parsed.get_bytes(b"number").map(Value::to_int)
                && num < 2
            {
                continue;
            }
            lost.push(wid_val.clone());
        }

        let existing_inactive = match mapped.get_bytes(b"wp_inactive_widgets") {
            Some(Value::Array(a)) => a.clone(),
            _ => PhpArray::new(),
        };
        let mut merged_inactive = PhpArray::new();
        let mut idx = 0i64;
        for w in lost {
            merged_inactive.insert(Key::Int(idx), w);
            idx += 1;
        }
        for (_, w) in existing_inactive.iter() {
            merged_inactive.insert(Key::Int(idx), w.clone());
            idx += 1;
        }
        mapped.insert(key("wp_inactive_widgets"), Value::Array(merged_inactive));

        wp_set_sidebars_widgets(&mut self.widget_registry, &Value::Array(mapped));
    }

    fn current_user_can(&self, capability: &[u8]) -> bool {
        self.user_id == 1 && capability == b"edit_theme_options"
    }

    fn is_user_logged_in(&self) -> bool {
        self.user_id != 0
    }

    fn rest_url_for_widgets(&mut self, path: &[u8]) -> Vec<u8> {
        let trimmed = path.strip_prefix(b"/").unwrap_or(path);
        [
            b"https://example.test/index.php?rest_route=/".as_slice(),
            trimmed,
        ]
        .concat()
    }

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
        if callback.to_string_bytes() == b"wprs_rw_extra_get" {
            let ot = object_type.to_string_bytes();
            let id = object
                .get_bytes(b"id")
                .map(Value::to_string_bytes)
                .unwrap_or_else(|| b"none".to_vec());
            return Value::String([b"extra:".as_slice(), &ot, b":", &id].concat());
        }
        Value::Null
    }

    fn has_widget_object(&self, id_base: &[u8]) -> bool {
        self.factory.contains_key(id_base)
    }

    fn widget_object_show_instance_in_rest(&self, id_base: &[u8]) -> bool {
        self.factory
            .get(id_base)
            .is_some_and(|e| e.show_instance_in_rest)
    }

    fn widget_object_get_settings(&self, id_base: &[u8]) -> PhpArray {
        let mut out = PhpArray::new();
        if let Some(entry) = self.factory.get(id_base) {
            for (&num, inst) in &entry.instances {
                out.insert(Key::Int(num), Value::Array(inst.clone()));
            }
        }
        out
    }

    fn widget_object_register_one(&mut self, id_base: &[u8], number: i64) {
        if let Some(entry) = self.factory.get_mut(id_base) {
            entry.number = number;
            entry.updated = false;
        }
        self.register_factory_widget_instance(id_base, number);
    }

    fn widget_object_reset_updated(&mut self, id_base: &[u8]) {
        if let Some(entry) = self.factory.get_mut(id_base) {
            entry.updated = false;
        }
    }

    fn invoke_widget_update_callback(&mut self, id_base: &[u8], post_data: &PhpArray) {
        if id_base == b"wprs_single" {
            if let Some(v) = post_data.get_bytes(b"delete_widget")
                && !matches!(v, Value::Null | Value::Bool(false))
                && v.to_string_bytes() != b""
                && v.to_string_bytes() != b"0"
            {
                self.single_state = b"deleted-single".to_vec();
            } else if let Some(v) = post_data.get_bytes(b"single_text") {
                let unslashed = wp_unslash_value(v);
                self.single_state = sanitize_text_bytes(self, &unslashed.to_string_bytes());
            }
            return;
        }

        if !self.factory.contains_key(id_base) {
            return;
        }

        if let Some(del_v) = post_data.get_bytes(b"delete_widget")
            && !matches!(del_v, Value::Null | Value::Bool(false))
            && del_v.to_string_bytes() != b""
            && del_v.to_string_bytes() != b"0"
        {
            if let Some(the_id) = post_data.get_bytes(b"the-widget-id") {
                let parsed = wp_parse_widget_id(&the_id.to_string_bytes());
                if let Some(num) = parsed.get_bytes(b"number").map(Value::to_int)
                    && let Some(entry) = self.factory.get_mut(id_base)
                {
                    entry.instances.remove(&num);
                    entry.updated = true;
                }
            }
            return;
        }

        let field_key = [b"widget-".as_slice(), id_base].concat();
        if let Some(Value::Array(posted)) = post_data.get_bytes(&field_key)
            && let Some((num_k, new_raw)) = posted.iter().next()
        {
            let number = match num_k {
                Key::Int(n) => *n,
                Key::String(s) => Value::String(s.clone()).to_int(),
            };
            let new_unslashed = wp_unslash_value(new_raw);
            let old_inst = self
                .factory
                .get(id_base)
                .and_then(|e| e.instances.get(&number).cloned())
                .map(Value::Array)
                .unwrap_or_else(|| Value::Array(PhpArray::new()));
            let updated = self.update_factory_widget(id_base, &new_unslashed, &old_inst);
            let widget_obj = self.widget_object_value(id_base);
            let filtered = apply_filters(
                self,
                "widget_update_callback",
                updated,
                &[new_unslashed, old_inst, widget_obj],
            );
            if !matches!(filtered, Value::Bool(false))
                && let Some(entry) = self.factory.get_mut(id_base)
            {
                let inst_arr = match filtered {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                entry.instances.insert(number, inst_arr);
                entry.updated = true;
            }
        }
    }

    fn render_widget(&mut self, widget_id: &[u8], sidebar_id: &[u8]) -> Vec<u8> {
        let Some(Value::Array(widget)) = self
            .widget_registry
            .widgets
            .get(&Key::from_bytes(widget_id.to_vec()))
            .cloned()
        else {
            return Vec::new();
        };

        let sidebar = if let Some(Value::Array(sb)) = self
            .widget_registry
            .sidebars
            .get(&Key::from_bytes(sidebar_id.to_vec()))
            .cloned()
        {
            sb
        } else if sidebar_id == b"wp_inactive_widgets" {
            PhpArray::new()
        } else {
            return Vec::new();
        };

        // Compute classname string matching wp_render_widget().
        let mut classname = Vec::new();
        if let Some(cn_v) = widget.get_bytes(b"classname") {
            match cn_v {
                Value::String(s) => {
                    classname.push(b'_');
                    classname.extend_from_slice(s);
                }
                Value::Array(arr) => {
                    for (_, item) in arr.iter() {
                        match item {
                            Value::String(s) => {
                                classname.push(b'_');
                                classname.extend_from_slice(s);
                            }
                            Value::Object { class, .. } => {
                                classname.push(b'_');
                                classname.extend_from_slice(class.as_bytes());
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        let cn_start = classname
            .iter()
            .position(|&b| b != b'_')
            .unwrap_or(classname.len());
        let cn = &classname[cn_start..];

        let bw_tpl = sidebar
            .get_bytes(b"before_widget")
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        let bw = sprintf_before_widget(&bw_tpl, widget_id, cn);
        let aw = sidebar
            .get_bytes(b"after_widget")
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        let bt = sidebar
            .get_bytes(b"before_title")
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        let at = sidebar
            .get_bytes(b"after_title")
            .map(Value::to_string_bytes)
            .unwrap_or_default();

        if widget_id == b"wprs_single" {
            let mut out = Vec::new();
            out.extend_from_slice(&bw);
            out.extend_from_slice(b"<div class=\"single\">");
            let st = self.single_state.clone();
            out.extend_from_slice(&esc_html_bytes(self, &st));
            out.extend_from_slice(b"</div>");
            out.extend_from_slice(&aw);
            return out;
        }
        if widget_id == b"wprs_readonly" {
            return b"<span>ro</span>".to_vec();
        }

        let parsed = wp_parse_widget_id(widget_id);
        let id_base = parsed
            .get_bytes(b"id_base")
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        let number = parsed.get_bytes(b"number").map(Value::to_int).unwrap_or(-1);
        let Some(inst) = self
            .factory
            .get(&id_base)
            .and_then(|e| e.instances.get(&number).cloned())
        else {
            return Vec::new();
        };
        self.render_factory_widget(&id_base, &bw, &aw, &bt, &at, &inst)
    }

    fn render_widget_control(&mut self, widget_id: &[u8]) -> Option<Vec<u8>> {
        self.widget_registry
            .controls
            .get(&Key::from_bytes(widget_id.to_vec()))
            .filter(|v| !matches!(v, Value::Null))?;

        if widget_id == b"wprs_single" {
            let st = self.single_state.clone();
            let mut out = b"<input name=\"single_text\" value=\"".to_vec();
            out.extend_from_slice(&esc_attr_bytes(self, &st));
            out.extend_from_slice(b"\">");
            return Some(out);
        }

        let parsed = wp_parse_widget_id(widget_id);
        let id_base = parsed
            .get_bytes(b"id_base")
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        let number = parsed.get_bytes(b"number").map(Value::to_int).unwrap_or(-1);
        let inst = self
            .factory
            .get(&id_base)
            .and_then(|e| e.instances.get(&number).cloned())
            .unwrap_or_default();
        let (html, _) = self.form_factory_widget(&id_base, number, &inst);
        Some(html)
    }

    fn wp_hash_auth(&mut self, data: &[u8]) -> Vec<u8> {
        hmac_md5_hex(data, b"wprs-deterministic-salt-auth").into_bytes()
    }
}

impl RestWidgetTypesContext for WidgetsTestCtx {
    fn widget_registry(&self) -> &WidgetRegistry {
        &self.widget_registry
    }

    fn current_user_can(&self, capability: &[u8]) -> bool {
        self.user_id == 1 && capability == b"edit_theme_options"
    }

    fn is_user_logged_in(&self) -> bool {
        self.user_id != 0
    }

    fn rest_url_for_widget_types(&mut self, path: &[u8]) -> Vec<u8> {
        let trimmed = path.strip_prefix(b"/").unwrap_or(path);
        [
            b"https://example.test/index.php?rest_route=/".as_slice(),
            trimmed,
        ]
        .concat()
    }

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
        if callback.to_string_bytes() == b"wprs_rw_extra_get" {
            let ot = object_type.to_string_bytes();
            let id = object
                .get_bytes(b"id")
                .map(Value::to_string_bytes)
                .unwrap_or_else(|| b"none".to_vec());
            return Value::String([b"extra:".as_slice(), &ot, b":", &id].concat());
        }
        Value::Null
    }

    fn has_widget_object(&self, id_base: &[u8]) -> bool {
        self.factory.contains_key(id_base)
    }

    fn widget_object_show_instance_in_rest(&self, id_base: &[u8]) -> bool {
        self.factory
            .get(id_base)
            .is_some_and(|e| e.show_instance_in_rest)
    }

    fn widget_object_key(&self, id_base: &[u8]) -> Option<Vec<u8>> {
        self.factory
            .get(id_base)
            .map(|e| e.class_name.as_bytes().to_vec())
    }

    fn widget_object_set_number(&mut self, id_base: &[u8], number: i64) {
        if let Some(entry) = self.factory.get_mut(id_base) {
            entry.number = number;
        }
    }

    fn widget_object_value(&self, id_base: &[u8]) -> Value {
        let Some(entry) = self.factory.get(id_base) else {
            return Value::Null;
        };
        let mut props = PhpArray::new();
        props.insert(key("id_base"), Value::String(entry.id_base.clone()));
        Value::Object {
            class: entry.class_name.clone(),
            properties: props,
        }
    }

    fn widget_object_update(
        &mut self,
        id_base: &[u8],
        new_instance: &Value,
        old_instance: &Value,
    ) -> Value {
        self.update_factory_widget(id_base, new_instance, old_instance)
    }

    fn widget_object_form(&mut self, id_base: &[u8], instance: &Value) -> (Vec<u8>, Value) {
        let number = self.factory.get(id_base).map_or(-1, |e| e.number);
        let inst = match instance {
            Value::Array(a) => a.clone(),
            _ => PhpArray::new(),
        };
        self.form_factory_widget(id_base, number, &inst)
    }

    fn take_in_widget_form_output(&mut self) -> Vec<u8> {
        let mut guard = self.in_widget_form_buf.lock().unwrap();
        std::mem::take(&mut *guard)
    }

    fn render_the_widget(&mut self, widget_key: &[u8], instance: &Value) -> Vec<u8> {
        let Some((id_base, classname)) = self
            .factory
            .values()
            .find(|e| e.class_name.as_bytes() == widget_key)
            .map(|e| (e.id_base.clone(), e.classname.clone()))
        else {
            return Vec::new();
        };
        let bw = [b"<div class=\"widget ".as_slice(), &classname, b"\">"].concat();
        let aw = b"</div>";
        let bt = b"<h2 class=\"widgettitle\">";
        let at = b"</h2>";
        let inst = match instance {
            Value::Array(a) => a.clone(),
            _ => PhpArray::new(),
        };
        self.render_factory_widget(&id_base, &bw, aw, bt, at, &inst)
    }

    fn wp_hash_auth(&mut self, data: &[u8]) -> Vec<u8> {
        hmac_md5_hex(data, b"wprs-deterministic-salt-auth").into_bytes()
    }
}

fn summarize_widget_type(w: &PhpArray) -> Value {
    let mut s = PhpArray::new();
    s.insert(
        key("id"),
        w.get_bytes(b"id").cloned().unwrap_or(Value::Null),
    );
    s.insert(
        key("name"),
        w.get_bytes(b"name").cloned().unwrap_or(Value::Null),
    );
    s.insert(
        key("description"),
        w.get_bytes(b"description").cloned().unwrap_or(Value::Null),
    );
    s.insert(
        key("is_multi"),
        w.get_bytes(b"is_multi").cloned().unwrap_or(Value::Null),
    );
    s.insert(
        key("classname"),
        w.get_bytes(b"classname").cloned().unwrap_or(Value::Null),
    );
    s.insert(
        key("has_callback"),
        Value::Bool(w.get_bytes(b"callback").is_some()),
    );
    Value::Array(s)
}

pub fn evaluate(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = WidgetsTestCtx::new();
    ctx.setup_env(&input, function);

    let add_fields = input
        .get("additional_fields")
        .map(json_to_array)
        .unwrap_or_default();
    let ops = input
        .get("ops")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = PhpArray::new();

    if function == "WP_REST_Widgets_Controller::create_item" {
        for (idx, op) in ops.iter().enumerate() {
            let m = op[0].as_str().unwrap_or("");
            let val = match m {
                "controller_meta" => {
                    let ctrl = WpRestWidgetsController::new();
                    let mut res = PhpArray::new();
                    res.insert(key("class"), text("WP_REST_Widgets_Controller"));
                    res.insert(
                        key("widgets_retrieved"),
                        Value::Bool(ctrl.widgets_retrieved()),
                    );
                    res.insert(key("allow_batch"), Value::Array(ctrl.allow_batch.clone()));
                    Value::Array(res)
                }
                "register_routes" => {
                    ctx.additional_fields = PhpArray::new();
                    let mut srv = RestServerRegistry::new(&mut ctx);
                    let mut ctrl = WpRestWidgetsController::new();
                    ctrl.register_routes(&mut ctx, &mut srv);
                    convert_wire_objects(Value::Array(srv.get_routes(&mut ctx, &text("wp/v2"))))
                }
                "get_item_schema" => {
                    ctx.additional_fields = if op[1].as_bool().unwrap_or(false) {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = WpRestWidgetsController::new();
                    convert_wire_objects(Value::Array(ctrl.get_item_schema(&ctx)))
                }
                "get_public_item_schema" => {
                    ctx.additional_fields = if op[1].as_bool().unwrap_or(false) {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = WpRestWidgetsController::new();
                    let _ = ctrl.get_item_schema(&ctx);
                    convert_wire_objects(Value::Array(
                        ctrl.base.get_public_item_schema(&ctx.additional_fields),
                    ))
                }
                "get_collection_params" => {
                    ctx.additional_fields = PhpArray::new();
                    let ctrl = WpRestWidgetsController::new();
                    Value::Array(ctrl.get_collection_params(&ctx.additional_fields))
                }
                "sanitize_form_data" => {
                    let raw = op[1].as_str().unwrap_or("").as_bytes();
                    Value::Array(sanitize_widget_form_data(&mut ctx, raw))
                }
                "retrieve_widgets_once" => {
                    ctx.setup_env(&input, function);
                    let mut ctrl = WpRestWidgetsController::new();
                    let before = ctrl.widgets_retrieved();
                    ctrl.retrieve_widgets(&mut ctx);
                    let after1 = ctrl.widgets_retrieved();
                    ctrl.retrieve_widgets(&mut ctx);
                    let after2 = ctrl.widgets_retrieved();
                    let mut res = PhpArray::new();
                    res.insert(Key::Int(0), Value::Bool(before));
                    res.insert(Key::Int(1), Value::Bool(after1));
                    res.insert(Key::Int(2), Value::Bool(after2));
                    Value::Array(res)
                }
                "check_read_sidebar_permission" => {
                    ctx.setup_env(&input, function);
                    let ctrl = WpRestWidgetsController::new();
                    Value::Bool(ctrl.check_read_sidebar_permission(&ctx, &json_to_value(&op[1])))
                }
                "set_user" => {
                    ctx.user_id = op[1].as_i64().unwrap_or(0);
                    let mut res = PhpArray::new();
                    res.insert(key("user_id"), Value::Int(ctx.user_id));
                    res.insert(key("logged_in"), Value::Bool(ctx.user_id != 0));
                    Value::Array(res)
                }
                "permissions_check" => {
                    let ctrl = WpRestWidgetsController::new();
                    let req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/widgets"),
                        Value::Array(PhpArray::new()),
                    );
                    wp_error_to_wire_value(&ctrl.permissions_check(&ctx, &req))
                }
                "create_item_permissions_check" => {
                    let ctrl = WpRestWidgetsController::new();
                    let req = WpRestRequest::new(
                        b"POST",
                        text("/wp/v2/widgets"),
                        Value::Array(PhpArray::new()),
                    );
                    wp_error_to_wire_value(&ctrl.create_item_permissions_check(&ctx, &req))
                }
                "update_item_permissions_check" => {
                    let ctrl = WpRestWidgetsController::new();
                    let req = WpRestRequest::new(
                        b"PUT",
                        text("/wp/v2/widgets/wprs_note-2"),
                        Value::Array(PhpArray::new()),
                    );
                    wp_error_to_wire_value(&ctrl.update_item_permissions_check(&ctx, &req))
                }
                "delete_item_permissions_check" => {
                    let ctrl = WpRestWidgetsController::new();
                    let req = WpRestRequest::new(
                        b"DELETE",
                        text("/wp/v2/widgets/wprs_note-2"),
                        Value::Array(PhpArray::new()),
                    );
                    wp_error_to_wire_value(&ctrl.delete_item_permissions_check(&ctx, &req))
                }
                "get_item_permissions_check" => {
                    ctx.setup_env(&input, function);
                    let mut ctrl = WpRestWidgetsController::new();
                    let id_str = op[1].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text(&format!("/wp/v2/widgets/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    wp_error_to_wire_value(&ctrl.get_item_permissions_check(&mut ctx, &mut req))
                }
                "get_items_permissions_check" => {
                    ctx.setup_env(&input, function);
                    if !op[1].as_bool().unwrap_or(false)
                        && let Some(Value::Array(sb)) = ctx
                            .widget_registry
                            .sidebars
                            .get(&key("sidebar-pub"))
                            .cloned()
                    {
                        let mut sb = sb;
                        sb.insert(key("show_in_rest"), Value::Bool(false));
                        ctx.widget_registry
                            .sidebars
                            .insert(key("sidebar-pub"), Value::Array(sb));
                    }
                    let mut ctrl = WpRestWidgetsController::new();
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/widgets"),
                        Value::Array(PhpArray::new()),
                    );
                    if !op[2].is_null() {
                        req.set_param(&mut ctx, &text("sidebar"), &json_to_value(&op[2]));
                    }
                    wp_error_to_wire_value(&ctrl.get_items_permissions_check(&mut ctx, &mut req))
                }
                "get_items" => {
                    ctx.setup_env(&input, function);
                    ctx.additional_fields = PhpArray::new();
                    let mut ctrl = WpRestWidgetsController::new();
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let mut req = WpRestRequest::new(
                        method,
                        text("/wp/v2/widgets"),
                        Value::Array(PhpArray::new()),
                    );
                    if let Some(map) = op[2].as_object() {
                        for (k, v) in map {
                            req.set_param(&mut ctx, &text(k), &json_to_value(v));
                        }
                    }
                    let resp = ctrl.get_items(&mut ctx, &mut req);
                    response_to_wire_value(&resp)
                }
                "get_item" => {
                    ctx.setup_env(&input, function);
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let id_str = op[2].as_str().unwrap_or("");
                    let mut add_extra = false;
                    let mut req = WpRestRequest::new(
                        method,
                        text(&format!("/wp/v2/widgets/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    if let Some(map) = op[3].as_object() {
                        for (k, v) in map {
                            if k == "add_extra" {
                                add_extra = v.as_bool().unwrap_or(false);
                            } else {
                                req.set_param(&mut ctx, &text(k), &json_to_value(v));
                            }
                        }
                    }
                    ctx.additional_fields = if add_extra {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = WpRestWidgetsController::new();
                    outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req))
                }
                "prepare_links" => {
                    let ctrl = WpRestWidgetsController::new();
                    let prep = json_to_array(&op[1]);
                    Value::Array(ctrl.prepare_links(&mut ctx, &prep))
                }
                "prepare_item_with_filter" => {
                    ctx.setup_env(&input, function);
                    ctx.additional_fields = PhpArray::new();
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let lc = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_prepare_widget",
                        "wprs_rpw",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_, args| {
                                let resp_val = args.first().cloned().unwrap_or(Value::Null);
                                let wid = match args.get(1) {
                                    Some(Value::Array(w)) => {
                                        w.get_bytes(b"id").cloned().unwrap_or(Value::Null)
                                    }
                                    _ => Value::Null,
                                };
                                lc.lock().unwrap().push(wid);
                                let fallback = WpRestResponse::new(
                                    Value::Null,
                                    &Value::Int(200),
                                    Value::Array(PhpArray::new()),
                                );
                                let mut resp = unpack_response(resp_val, fallback);
                                resp.header(&text("X-Wprs-Widget"), &text("filtered"), true);
                                pack_response(&resp)
                            }),
                        },
                    );
                    let mut ctrl = WpRestWidgetsController::new();
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let wid_str = op[2].as_str().unwrap_or("");
                    let sb_str = op[3].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        method,
                        text(&format!("/wp/v2/widgets/{wid_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    let mut item = PhpArray::new();
                    item.insert(key("widget_id"), text(wid_str));
                    item.insert(key("sidebar_id"), text(sb_str));
                    let resp = ctrl.prepare_item_for_response(&mut ctx, &item, &mut req);
                    ctx.hooks().remove("rest_prepare_widget", "wprs_rpw", 10);
                    let mut hl = PhpArray::new();
                    for (i, it) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), it.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("response"), outcome_to_wire_value(resp));
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                "create_item" | "create_item_signed" => {
                    ctx.setup_env(&input, function);
                    ctx.additional_fields = PhpArray::new();
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let lc = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_after_save_widget",
                        "wprs_asw",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(move |_, args| {
                                let mut entry = PhpArray::new();
                                entry.insert(
                                    key("id"),
                                    args.first().cloned().unwrap_or(Value::Null),
                                );
                                entry.insert(
                                    key("sidebar_id"),
                                    args.get(1).cloned().unwrap_or(Value::Null),
                                );
                                entry.insert(
                                    key("creating"),
                                    args.get(3).cloned().unwrap_or(Value::Null),
                                );
                                lc.lock().unwrap().push(Value::Array(entry));
                                Value::Null
                            }),
                        },
                    );
                    let mut ctrl = WpRestWidgetsController::new();
                    let mut req = WpRestRequest::new(
                        b"POST",
                        text("/wp/v2/widgets"),
                        Value::Array(PhpArray::new()),
                    );
                    if m == "create_item_signed" {
                        req.set_param(&mut ctx, &text("sidebar"), &json_to_value(&op[1]));
                        req.set_param(&mut ctx, &text("id_base"), &json_to_value(&op[2]));
                        let inst_val = json_to_value(&op[3]);
                        let ser = php_serialize(&inst_val).unwrap_or_default();
                        let hash = hmac_md5_hex(&ser, b"wprs-deterministic-salt-auth");
                        let mut inst_param = PhpArray::new();
                        inst_param.insert(key("encoded"), Value::String(base64_encode(&ser)));
                        inst_param.insert(key("hash"), text(&hash));
                        req.set_param(&mut ctx, &text("instance"), &Value::Array(inst_param));
                    } else if let Some(map) = op[1].as_object() {
                        for (k, v) in map {
                            req.set_param(&mut ctx, &text(k), &json_to_value(v));
                        }
                    }
                    let resp = ctrl.create_item(&mut ctx, &mut req);
                    ctx.hooks().remove("rest_after_save_widget", "wprs_asw", 10);
                    let mut reg = ctx.widget_registry.clone();
                    let saved = wp_get_sidebars_widgets(&mut ctx, &mut reg);
                    ctx.widget_registry = reg;
                    let mut hl = PhpArray::new();
                    for (i, it) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), it.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("response"), outcome_to_wire_value(resp));
                    res.insert(key("saved_sidebars_widgets"), saved);
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                "update_item" | "update_item_orphan_single" => {
                    ctx.setup_env(&input, function);
                    if m == "update_item_orphan_single" {
                        let mut reg = ctx.widget_registry.clone();
                        if let Value::Array(mut sw) = wp_get_sidebars_widgets(&mut ctx, &mut reg) {
                            sw.insert(key("sidebar-pub"), Value::Array(PhpArray::new()));
                            wp_set_sidebars_widgets(&mut reg, &Value::Array(sw));
                        }
                        ctx.widget_registry = reg;
                    }
                    ctx.additional_fields = PhpArray::new();
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let lc = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_after_save_widget",
                        "wprs_asw",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(move |_, args| {
                                let mut entry = PhpArray::new();
                                entry.insert(
                                    key("id"),
                                    args.first().cloned().unwrap_or(Value::Null),
                                );
                                entry.insert(
                                    key("sidebar_id"),
                                    args.get(1).cloned().unwrap_or(Value::Null),
                                );
                                entry.insert(
                                    key("creating"),
                                    args.get(3).cloned().unwrap_or(Value::Null),
                                );
                                lc.lock().unwrap().push(Value::Array(entry));
                                Value::Null
                            }),
                        },
                    );
                    let mut ctrl = WpRestWidgetsController::new();
                    let id_str = op[1].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        b"PUT",
                        text(&format!("/wp/v2/widgets/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    if let Some(map) = op[2].as_object() {
                        for (k, v) in map {
                            req.set_param(&mut ctx, &text(k), &json_to_value(v));
                        }
                    }
                    let resp = ctrl.update_item(&mut ctx, &mut req);
                    ctx.hooks().remove("rest_after_save_widget", "wprs_asw", 10);
                    let mut reg = ctx.widget_registry.clone();
                    let saved = wp_get_sidebars_widgets(&mut ctx, &mut reg);
                    ctx.widget_registry = reg;
                    let mut hl = PhpArray::new();
                    for (i, it) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), it.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("response"), outcome_to_wire_value(resp));
                    res.insert(key("saved_sidebars_widgets"), saved);
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                "delete_item" => {
                    ctx.setup_env(&input, function);
                    ctx.additional_fields = PhpArray::new();
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let lc1 = Arc::clone(&hook_log);
                    let lc2 = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "delete_widget",
                        "wprs_dw",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_, args| {
                                let mut entry = PhpArray::new();
                                entry.insert(key("hook"), text("delete_widget"));
                                entry.insert(
                                    key("widget_id"),
                                    args.first().cloned().unwrap_or(Value::Null),
                                );
                                entry.insert(
                                    key("sidebar_id"),
                                    args.get(1).cloned().unwrap_or(Value::Null),
                                );
                                entry.insert(
                                    key("id_base"),
                                    args.get(2).cloned().unwrap_or(Value::Null),
                                );
                                lc1.lock().unwrap().push(Value::Array(entry));
                                Value::Null
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "rest_delete_widget",
                        "wprs_rdw",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(move |_, args| {
                                let status = match args.get(2) {
                                    Some(Value::Object { class, properties })
                                        if class == "WP_REST_Response" =>
                                    {
                                        properties
                                            .get_bytes(b"status")
                                            .cloned()
                                            .unwrap_or(Value::Null)
                                    }
                                    _ => Value::Null,
                                };
                                let mut entry = PhpArray::new();
                                entry.insert(key("hook"), text("rest_delete_widget"));
                                entry.insert(
                                    key("widget_id"),
                                    args.first().cloned().unwrap_or(Value::Null),
                                );
                                entry.insert(
                                    key("sidebar_id"),
                                    args.get(1).cloned().unwrap_or(Value::Null),
                                );
                                entry.insert(key("status"), status);
                                lc2.lock().unwrap().push(Value::Array(entry));
                                Value::Null
                            }),
                        },
                    );
                    let mut ctrl = WpRestWidgetsController::new();
                    let id_str = op[1].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        b"DELETE",
                        text(&format!("/wp/v2/widgets/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    if op[2].as_bool().unwrap_or(false) {
                        req.set_param(&mut ctx, &text("force"), &Value::Bool(true));
                    }
                    let resp = ctrl.delete_item(&mut ctx, &mut req);
                    ctx.hooks().remove("delete_widget", "wprs_dw", 10);
                    ctx.hooks().remove("rest_delete_widget", "wprs_rdw", 10);
                    let mut reg = ctx.widget_registry.clone();
                    let saved = wp_get_sidebars_widgets(&mut ctx, &mut reg);
                    ctx.widget_registry = reg;
                    let mut hl = PhpArray::new();
                    for (i, it) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), it.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("response"), outcome_to_wire_value(resp));
                    res.insert(key("saved_sidebars_widgets"), saved);
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                other => return Err(format!("unknown widgets op {other}").into()),
            };
            out.insert(Key::Int(idx as i64), val);
        }
    } else if function == "WP_REST_Widget_Types_Controller::encode_form_data" {
        for (idx, op) in ops.iter().enumerate() {
            let m = op[0].as_str().unwrap_or("");
            let val = match m {
                "controller_meta" => {
                    let _ctrl = WpRestWidgetTypesController::new();
                    let mut res = PhpArray::new();
                    res.insert(key("class"), text("WP_REST_Widget_Types_Controller"));
                    Value::Array(res)
                }
                "register_routes" => {
                    ctx.additional_fields = PhpArray::new();
                    let mut srv = RestServerRegistry::new(&mut ctx);
                    let mut ctrl = WpRestWidgetTypesController::new();
                    ctrl.register_routes(&mut ctx, &mut srv);
                    convert_wire_objects(Value::Array(srv.get_routes(&mut ctx, &text("wp/v2"))))
                }
                "get_item_schema" => {
                    ctx.additional_fields = if op[1].as_bool().unwrap_or(false) {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = WpRestWidgetTypesController::new();
                    Value::Array(ctrl.get_item_schema(&ctx))
                }
                "get_public_item_schema" => {
                    ctx.additional_fields = if op[1].as_bool().unwrap_or(false) {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = WpRestWidgetTypesController::new();
                    let _ = ctrl.get_item_schema(&ctx);
                    Value::Array(ctrl.base.get_public_item_schema(&ctx.additional_fields))
                }
                "get_collection_params" => {
                    ctx.additional_fields = PhpArray::new();
                    let ctrl = WpRestWidgetTypesController::new();
                    Value::Array(ctrl.get_collection_params(&ctx.additional_fields))
                }
                "set_user" => {
                    ctx.user_id = op[1].as_i64().unwrap_or(0);
                    let mut res = PhpArray::new();
                    res.insert(key("user_id"), Value::Int(ctx.user_id));
                    res.insert(key("logged_in"), Value::Bool(ctx.user_id != 0));
                    Value::Array(res)
                }
                "check_read_permission" => {
                    let ctrl = WpRestWidgetTypesController::new();
                    wp_error_to_wire_value(&ctrl.check_read_permission(&ctx))
                }
                "get_items_permissions_check" => {
                    let ctrl = WpRestWidgetTypesController::new();
                    let req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/widget-types"),
                        Value::Array(PhpArray::new()),
                    );
                    wp_error_to_wire_value(&ctrl.get_items_permissions_check(&ctx, &req))
                }
                "get_item_permissions_check" => {
                    ctx.setup_env(&input, function);
                    let ctrl = WpRestWidgetTypesController::new();
                    let id_str = op[1].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text(&format!("/wp/v2/widget-types/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    wp_error_to_wire_value(&ctrl.get_item_permissions_check(&mut ctx, &mut req))
                }
                "get_widgets" => {
                    ctx.setup_env(&input, function);
                    let ctrl = WpRestWidgetTypesController::new();
                    let raw = ctrl.get_widgets(&ctx);
                    let mut summary = PhpArray::new();
                    for (k, v) in raw.iter() {
                        if let Value::Array(w) = v {
                            summary.insert(k.clone(), summarize_widget_type(w));
                        }
                    }
                    Value::Array(summary)
                }
                "get_widget" => {
                    ctx.setup_env(&input, function);
                    let ctrl = WpRestWidgetTypesController::new();
                    let w = ctrl.get_widget(&ctx, &json_to_value(&op[1]));
                    match w {
                        Value::Array(arr) => summarize_widget_type(&arr),
                        other => wp_error_to_wire_value(&other),
                    }
                }
                "get_items" => {
                    ctx.setup_env(&input, function);
                    ctx.additional_fields = PhpArray::new();
                    let mut ctrl = WpRestWidgetTypesController::new();
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let mut req = WpRestRequest::new(
                        method,
                        text("/wp/v2/widget-types"),
                        Value::Array(PhpArray::new()),
                    );
                    if let Some(map) = op[2].as_object() {
                        for (k, v) in map {
                            req.set_param(&mut ctx, &text(k), &json_to_value(v));
                        }
                    }
                    let resp = ctrl.get_items(&mut ctx, &mut req);
                    response_to_wire_value(&resp)
                }
                "get_item" => {
                    ctx.setup_env(&input, function);
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let id_str = op[2].as_str().unwrap_or("");
                    let mut add_extra = false;
                    let mut req = WpRestRequest::new(
                        method,
                        text(&format!("/wp/v2/widget-types/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    if let Some(map) = op[3].as_object() {
                        for (k, v) in map {
                            if k == "add_extra" {
                                add_extra = v.as_bool().unwrap_or(false);
                            } else {
                                req.set_param(&mut ctx, &text(k), &json_to_value(v));
                            }
                        }
                    }
                    ctx.additional_fields = if add_extra {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = WpRestWidgetTypesController::new();
                    outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req))
                }
                "prepare_links" => {
                    let ctrl = WpRestWidgetTypesController::new();
                    let wt = json_to_array(&op[1]);
                    Value::Array(ctrl.prepare_links(&mut ctx, &wt))
                }
                "prepare_item_defaults" => {
                    ctx.additional_fields = PhpArray::new();
                    let mut ctrl = WpRestWidgetTypesController::new();
                    let wt = json_to_array(&op[1]);
                    let id_str = op[1].get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text(&format!("/wp/v2/widget-types/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    let resp = ctrl.prepare_item_for_response(&mut ctx, &wt, &mut req);
                    response_to_wire_value(&resp)
                }
                "prepare_item_with_filter" => {
                    ctx.setup_env(&input, function);
                    ctx.additional_fields = PhpArray::new();
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let lc = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_prepare_widget_type",
                        "wprs_rpwt",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_, args| {
                                let resp_val = args.first().cloned().unwrap_or(Value::Null);
                                let wid = match args.get(1) {
                                    Some(Value::Array(w)) => {
                                        w.get_bytes(b"id").cloned().unwrap_or(Value::Null)
                                    }
                                    _ => Value::Null,
                                };
                                lc.lock().unwrap().push(wid);
                                let fallback = WpRestResponse::new(
                                    Value::Null,
                                    &Value::Int(200),
                                    Value::Array(PhpArray::new()),
                                );
                                let mut resp = unpack_response(resp_val, fallback);
                                resp.header(&text("X-Wprs-Widget-Type"), &text("filtered"), true);
                                pack_response(&resp)
                            }),
                        },
                    );
                    let mut ctrl = WpRestWidgetTypesController::new();
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let id_str = op[2].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        method,
                        text(&format!("/wp/v2/widget-types/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    let wt = match ctrl.get_widget(&ctx, &text(id_str)) {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    let resp = ctrl.prepare_item_for_response(&mut ctx, &wt, &mut req);
                    ctx.hooks()
                        .remove("rest_prepare_widget_type", "wprs_rpwt", 10);
                    let mut hl = PhpArray::new();
                    for (i, it) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), it.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("response"), response_to_wire_value(&resp));
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                "get_widget_preview" => {
                    ctx.setup_env(&input, function);
                    let ctrl = WpRestWidgetTypesController::new();
                    let id_base = op[1].as_str().unwrap_or("").as_bytes();
                    let widget_key = ctx.widget_object_key(id_base).unwrap_or_default();
                    let inst = json_to_value(&op[2]);
                    Value::String(ctrl.get_widget_preview(&mut ctx, &widget_key, &inst))
                }
                "get_widget_form" => {
                    ctx.setup_env(&input, function);
                    let ctrl = WpRestWidgetTypesController::new();
                    let id_base = op[1].as_str().unwrap_or("").as_bytes();
                    let number = op[2].as_i64().unwrap_or(-1);
                    ctx.widget_object_set_number(id_base, number);
                    let inst = json_to_value(&op[3]);
                    let mode = op[4].as_str().unwrap_or("none");
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));

                    if mode == "hooks" {
                        let lc1 = Arc::clone(&hook_log);
                        ctx.hooks().add(
                            "widget_form_callback",
                            "wprs_wfc",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_, args| {
                                    let mut inst_arr = match args.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    let id_b = match args.get(1) {
                                        Some(Value::Object { properties, .. }) => properties
                                            .get_bytes(b"id_base")
                                            .cloned()
                                            .unwrap_or(Value::Null),
                                        _ => Value::Null,
                                    };
                                    let mut entry = PhpArray::new();
                                    entry.insert(key("hook"), text("widget_form_callback"));
                                    entry.insert(key("id_base"), id_b);
                                    lc1.lock().unwrap().push(Value::Array(entry));

                                    let cur = inst_arr
                                        .get_bytes(b"title")
                                        .map(Value::to_string_bytes)
                                        .unwrap_or_default();
                                    inst_arr.insert(
                                        key("title"),
                                        Value::String([cur.as_slice(), b" [filtered]"].concat()),
                                    );
                                    Value::Array(inst_arr)
                                }),
                            },
                        );
                        let lc2 = Arc::clone(&hook_log);
                        let buf = Arc::clone(&ctx.in_widget_form_buf);
                        ctx.hooks().add(
                            "in_widget_form",
                            "wprs_iwf",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_, args| {
                                    let id_b = match args.first() {
                                        Some(Value::Object { properties, .. }) => properties
                                            .get_bytes(b"id_base")
                                            .cloned()
                                            .unwrap_or(Value::Null),
                                        _ => Value::Null,
                                    };
                                    let ret = args.get(1).cloned().unwrap_or(Value::Null);
                                    let title = match args.get(2) {
                                        Some(Value::Array(a)) => {
                                            a.get_bytes(b"title").cloned().unwrap_or(Value::Null)
                                        }
                                        _ => Value::Null,
                                    };
                                    let mut entry = PhpArray::new();
                                    entry.insert(key("hook"), text("in_widget_form"));
                                    entry.insert(key("id_base"), id_b);
                                    entry.insert(key("return"), ret);
                                    entry.insert(key("title"), title);
                                    lc2.lock().unwrap().push(Value::Array(entry));
                                    buf.lock().unwrap().extend_from_slice(
                                        b"<div class=\"extra-form-note\">Hooked</div>",
                                    );
                                    Value::Null
                                }),
                            },
                        );
                    } else if mode == "false" {
                        let lc1 = Arc::clone(&hook_log);
                        ctx.hooks().add(
                            "widget_form_callback",
                            "wprs_wfc",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_, args| {
                                    let id_b = match args.get(1) {
                                        Some(Value::Object { properties, .. }) => properties
                                            .get_bytes(b"id_base")
                                            .cloned()
                                            .unwrap_or(Value::Null),
                                        _ => Value::Null,
                                    };
                                    let mut entry = PhpArray::new();
                                    entry.insert(key("hook"), text("widget_form_callback_false"));
                                    entry.insert(key("id_base"), id_b);
                                    lc1.lock().unwrap().push(Value::Array(entry));
                                    Value::Bool(false)
                                }),
                            },
                        );
                        let lc2 = Arc::clone(&hook_log);
                        let buf = Arc::clone(&ctx.in_widget_form_buf);
                        ctx.hooks().add(
                            "in_widget_form",
                            "wprs_iwf",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_, _| {
                                    let mut entry = PhpArray::new();
                                    entry
                                        .insert(key("hook"), text("in_widget_form_should_not_run"));
                                    lc2.lock().unwrap().push(Value::Array(entry));
                                    buf.lock().unwrap().extend_from_slice(b"SHOULD NOT APPEAR");
                                    Value::Null
                                }),
                            },
                        );
                    }

                    let html = ctrl.get_widget_form(&mut ctx, id_base, &inst);
                    if mode == "hooks" || mode == "false" {
                        ctx.hooks().remove("widget_form_callback", "wprs_wfc", 10);
                        ctx.hooks().remove("in_widget_form", "wprs_iwf", 10);
                    }
                    let mut hl = PhpArray::new();
                    for (i, it) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), it.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("html"), Value::String(html));
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                "encode_form_data" | "encode_form_data_signed" => {
                    ctx.setup_env(&input, function);
                    ctx.additional_fields = PhpArray::new();
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let with_hooks = if m == "encode_form_data" {
                        op[3].as_bool().unwrap_or(false)
                    } else {
                        op[5].as_bool().unwrap_or(false)
                    };
                    if with_hooks {
                        let lc = Arc::clone(&hook_log);
                        ctx.hooks().add(
                            "widget_update_callback",
                            "wprs_wuc",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(move |_, args| {
                                    let mut inst = match args.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    let new_title = match args.get(1) {
                                        Some(Value::Array(a)) => {
                                            a.get_bytes(b"title").cloned().unwrap_or(Value::Null)
                                        }
                                        _ => Value::Null,
                                    };
                                    let old_title = match args.get(2) {
                                        Some(Value::Array(a)) => {
                                            a.get_bytes(b"title").cloned().unwrap_or(Value::Null)
                                        }
                                        _ => Value::Null,
                                    };
                                    let id_b = match args.get(3) {
                                        Some(Value::Object { properties, .. }) => properties
                                            .get_bytes(b"id_base")
                                            .cloned()
                                            .unwrap_or(Value::Null),
                                        _ => Value::Null,
                                    };
                                    let mut entry = PhpArray::new();
                                    entry.insert(key("hook"), text("widget_update_callback"));
                                    entry.insert(key("id_base"), id_b);
                                    entry.insert(key("old_title"), old_title);
                                    entry.insert(key("new_title"), new_title);
                                    lc.lock().unwrap().push(Value::Array(entry));

                                    let cur = inst
                                        .get_bytes(b"title")
                                        .map(Value::to_string_bytes)
                                        .unwrap_or_default();
                                    inst.insert(
                                        key("title"),
                                        Value::String([cur.as_slice(), b" [upd]"].concat()),
                                    );
                                    Value::Array(inst)
                                }),
                            },
                        );
                        let buf = Arc::clone(&ctx.in_widget_form_buf);
                        ctx.hooks().add(
                            "in_widget_form",
                            "wprs_iwf_enc",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_, _| {
                                    buf.lock()
                                        .unwrap()
                                        .extend_from_slice(b"<span class=\"in-form\">OK</span>");
                                    Value::Null
                                }),
                            },
                        );
                    }

                    let mut ctrl = WpRestWidgetTypesController::new();
                    let id_str = op[1].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        b"POST",
                        text(&format!("/wp/v2/widget-types/{id_str}/encode")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    if m == "encode_form_data" {
                        if let Some(map) = op[2].as_object() {
                            for (k, v) in map {
                                req.set_param(&mut ctx, &text(k), &json_to_value(v));
                            }
                        }
                    } else {
                        req.set_param(&mut ctx, &text("number"), &json_to_value(&op[2]));
                        let inst_val = json_to_value(&op[3]);
                        let ser = php_serialize(&inst_val).unwrap_or_default();
                        let hash = hmac_md5_hex(&ser, b"wprs-deterministic-salt-auth");
                        let mut inst_param = PhpArray::new();
                        inst_param.insert(key("encoded"), Value::String(base64_encode(&ser)));
                        inst_param.insert(key("hash"), text(&hash));
                        req.set_param(&mut ctx, &text("instance"), &Value::Array(inst_param));
                        if !op[4].is_null() {
                            req.set_param(&mut ctx, &text("form_data"), &json_to_value(&op[4]));
                        }
                    }
                    let resp = ctrl.encode_form_data(&mut ctx, &mut req);
                    if with_hooks {
                        ctx.hooks().remove("widget_update_callback", "wprs_wuc", 10);
                        ctx.hooks().remove("in_widget_form", "wprs_iwf_enc", 10);
                    }
                    let mut hl = PhpArray::new();
                    for (i, it) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), it.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("response"), outcome_to_wire_value(resp));
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                other => return Err(format!("unknown widget_types op {other}").into()),
            };
            out.insert(Key::Int(idx as i64), val);
        }
    } else {
        return Err(format!("unknown function {function}").into());
    }

    Ok(wire_json(&Value::Array(out)))
}
