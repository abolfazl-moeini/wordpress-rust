//! Development-only JSON transport for `interactivity_api.rs`.

use crate::block_objects_vectors::hex_encode;
use crate::comment_api_vectors::CommentVecCtx;
use crate::interactivity_api::{InteractivityApi, wp_interactivity_data_wp_context};
use serde_json::{Value as Json, json};
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn hex_decode(h: &str) -> Vec<u8> {
    (0..h.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(h.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Transport decode with the `{"closure": ...}` form of a derived state closure.
fn ia_in(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap_or(0.0)), Value::Int),
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Array(_) => Value::Null,
        Json::Object(map) => {
            if let Some(h) = map.get("hex").and_then(Json::as_str) {
                return Value::String(hex_decode(h));
            }
            if let Some(spec) = map.get("closure") {
                let mut props = PhpArray::new();
                for (k, val) in spec.as_object().cloned().unwrap_or_default() {
                    props.insert(key(&k), ia_in(&val));
                }
                return Value::Object {
                    class: "Closure".into(),
                    properties: props,
                };
            }
            let mut arr = PhpArray::new();
            for pair in map
                .get("array")
                .and_then(Json::as_array)
                .cloned()
                .unwrap_or_default()
            {
                let k = match ia_in(&pair[0]) {
                    Value::Int(i) => Key::Int(i),
                    other => Key::from_bytes(other.to_string_bytes()),
                };
                arr.insert(k, ia_in(&pair[1]));
            }
            Value::Array(arr)
        }
    }
}

fn ia_out(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => json!({ "hex": hex_encode(s) }),
        Value::Array(a) => {
            let pairs: Vec<Json> = a
                .iter()
                .map(|(k, val)| {
                    let kj = match k {
                        Key::Int(i) => json!(i),
                        Key::String(s) => json!({ "hex": hex_encode(s) }),
                    };
                    json!([kj, ia_out(val)])
                })
                .collect();
            json!({ "array": pairs })
        }
        Value::Object { class, .. } if class == "Closure" => json!({ "closure": true }),
        Value::Object { .. } => Json::Null,
    }
}

fn opt_bytes(v: &Json) -> Option<Vec<u8>> {
    match ia_in(v) {
        Value::Null => None,
        other => Some(other.to_string_bytes()),
    }
}

fn arr(v: &Json) -> PhpArray {
    match ia_in(v) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if !matches!(
        function,
        "WP_Interactivity_API::process_directives" | "WP_Interactivity_API::state"
    ) {
        return Err(format!("unknown interactivity vector {function}").into());
    }
    let mut ctx = CommentVecCtx::default();
    let mut api = InteractivityApi::new();
    let mut results = Vec::new();
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        results.push(match op["op"].as_str().unwrap_or_default() {
            "state" => {
                let st = match ia_in(&op["state"]) {
                    Value::Array(a) => Some(a),
                    _ => None,
                };
                ia_out(&Value::Array(
                    api.state(opt_bytes(&op["ns"]).as_deref(), st.as_ref()),
                ))
            }
            "config" => ia_out(&Value::Array(api.config(
                &opt_bytes(&op["ns"]).unwrap_or_default(),
                &arr(&op["config"]),
            ))),
            "process" => ia_out(&Value::String(
                api.process_directives(&mut ctx, &ia_in(&op["html"]).to_string_bytes()),
            )),
            "router_data" => ia_out(&Value::Array(
                api.filter_script_module_interactivity_router_data(&arr(&op["data"])),
            )),
            "module_data" => ia_out(&Value::Array(
                api.filter_script_module_interactivity_data(&arr(&op["data"])),
            )),
            "get_context" => ia_out(&Value::Array(
                api.get_context(opt_bytes(&op["ns"]).as_deref()),
            )),
            "get_element" => ia_out(&api.get_element().unwrap_or(Value::Null)),
            "client_nav" => {
                api.add_client_navigation_support_to_script_module(
                    &opt_bytes(&op["id"]).unwrap_or_default(),
                );
                Json::Null
            }
            "attrs" => ia_out(
                &api.add_load_on_client_navigation_attribute_to_script_modules(&ia_in(
                    &op["attributes"],
                )),
            ),
            "data_wp_context" => ia_out(&Value::String(wp_interactivity_data_wp_context(
                &arr(&op["context"]),
                &opt_bytes(&op["ns"]).unwrap_or_default(),
            ))),
            "router_markup" => ia_out(&Value::String(
                InteractivityApi::print_router_markup().as_bytes().to_vec(),
            )),
            "router_styles" => ia_out(&Value::String(
                InteractivityApi::get_router_animation_styles()
                    .as_bytes()
                    .to_vec(),
            )),
            "dump" => json!({
                "state": ia_out(&Value::Array(api.state_data.clone())),
                "config": ia_out(&Value::Array(api.config_data.clone())),
                "derived": ia_out(&Value::Array(api.derived_state_closures.clone())),
            }),
            "add_hooks" => Json::Array(
                InteractivityApi::hooks()
                    .iter()
                    .map(|(hook, method)| {
                        json!([
                            json!({ "hex": hex_encode(hook.as_bytes()) }),
                            json!({ "hex": hex_encode(method.as_bytes()) }),
                            10
                        ])
                    })
                    .collect(),
            ),
            "private" => {
                let args: Vec<Value> = op["args"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(ia_in)
                    .collect();
                let arg_bytes =
                    |i: usize| args.get(i).map_or_else(Vec::new, Value::to_string_bytes);
                match op["name"].as_str().unwrap_or_default() {
                    "parse_directive_name" => {
                        match InteractivityApi::parse_directive_name(&arg_bytes(0)) {
                            None => Json::Null,
                            Some(p) => {
                                let opt = |o: Option<Vec<u8>>| o.map_or(Value::Null, Value::String);
                                let mut a = PhpArray::new();
                                a.insert(key("prefix"), Value::String(p.prefix));
                                a.insert(key("suffix"), opt(p.suffix));
                                a.insert(key("unique_id"), opt(p.unique_id));
                                ia_out(&Value::Array(a))
                            }
                        }
                    }
                    "extract_directive_value" => {
                        let default = match args.get(1) {
                            Some(Value::Null) | None => None,
                            Some(v) => Some(v.to_string_bytes()),
                        };
                        let (ns, value) = InteractivityApi::extract_directive_value(
                            args.first().unwrap_or(&Value::Null),
                            default.as_deref(),
                        );
                        let mut a = PhpArray::new();
                        a.insert(Key::Int(0), ns);
                        a.insert(Key::Int(1), value);
                        ia_out(&Value::Array(a))
                    }
                    "kebab_to_camel_case" => ia_out(&Value::String(
                        InteractivityApi::kebab_to_camel_case(&arg_bytes(0)),
                    )),
                    "merge_style_property" => {
                        ia_out(&Value::String(InteractivityApi::merge_style_property(
                            &arg_bytes(0),
                            &arg_bytes(1),
                            args.get(2).unwrap_or(&Value::Null),
                        )))
                    }
                    "is_bindable_object_attribute" => json!(
                        InteractivityApi::is_bindable_object_attribute(&arg_bytes(0))
                    ),
                    _ => Json::Null,
                }
            }
            _ => Json::Null,
        });
    }
    let notices: Vec<Json> = api
        .notices
        .iter()
        .map(|n| {
            json!([
                json!({ "hex": hex_encode(n.function.as_bytes()) }),
                json!({ "hex": hex_encode(n.message.as_bytes()) }),
                json!({ "hex": hex_encode(n.version.as_bytes()) })
            ])
        })
        .collect();
    Ok(json!({ "results": results, "notices": notices }))
}
