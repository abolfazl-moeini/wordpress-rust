//! Differential vector replay for `WP_REST_Controller`, remaining `WP_REST_Server`
//! methods, and remaining `wp-includes/rest-api.php` debug-header functions
//! (`harness/php/rest-core-golden.php`).

use crate::comment_api_vectors::CommentVecCtx;
use crate::url_vectors::transport;
use serde_json::Value as Json;
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::controller::WpRestController;
use wprs_rest::request::WpRestRequest;
use wprs_rest::response::WpRestResponse;
use wprs_rest::rest_misc::{
    rest_handle_deprecated_argument, rest_handle_deprecated_function, rest_handle_doing_it_wrong,
};
use wprs_rest::server_registry::RestServerRegistry;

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

fn wire_value(value: &Value) -> Value {
    match value {
        Value::Object { class, properties } if class == "WP_Error" => {
            let mut inner = PhpArray::new();
            for name in ["code", "message", "data"] {
                let v = properties
                    .get_bytes(name.as_bytes())
                    .cloned()
                    .unwrap_or(Value::Null);
                inner.insert(key(name), wire_value(&v));
            }
            let mut out = PhpArray::new();
            out.insert(key("__wp_error"), Value::Array(inner));
            Value::Array(out)
        }
        Value::Array(a) => {
            let mut out = PhpArray::new();
            for (k, v) in a.iter() {
                out.insert(k.clone(), wire_value(v));
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

fn wire_response(resp: &WpRestResponse) -> Value {
    let mut inner = PhpArray::new();
    inner.insert(key("data"), wire_value(resp.get_data()));
    inner.insert(key("status"), Value::Int(resp.get_status()));
    inner.insert(key("headers"), wire_value(resp.get_headers()));
    let mut out = PhpArray::new();
    out.insert(key("__rest_response"), Value::Array(inner));
    Value::Array(out)
}

fn list_value(items: Vec<Value>) -> Value {
    let mut arr = PhpArray::new();
    for (i, v) in items.into_iter().enumerate() {
        arr.insert(Key::Int(i as i64), v);
    }
    Value::Array(arr)
}

fn make_request(ctx: &mut CommentVecCtx, method: &[u8], params: &Json) -> WpRestRequest {
    let mut req = WpRestRequest::new(method, text("/test"), Value::Array(PhpArray::new()));
    if let Some(obj) = params.as_object() {
        for (k, v) in obj {
            req.set_param(ctx, &text(k), &json_to_value(v));
        }
    }
    req
}

pub fn evaluate(
    function: &str,
    input: Json,
) -> std::result::Result<Json, Box<dyn std::error::Error>> {
    replay(function, &input).map_err(Into::into)
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .ok_or_else(|| "missing ops".to_string())?;

    match function {
        "WP_REST_Controller::register_routes" => {
            let mut ctx = CommentVecCtx::default();
            let diw: Arc<Mutex<Vec<Value>>> = Arc::default();
            let sink = Arc::clone(&diw);
            ctx.hooks.add(
                "doing_it_wrong_run",
                "record_diw",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, args| {
                        let entry = list_value(vec![
                            args.first().cloned().unwrap_or(Value::Null),
                            args.get(1).cloned().unwrap_or(Value::Null),
                            args.get(2).cloned().unwrap_or(Value::Null),
                        ]);
                        sink.lock().expect("diw").push(entry);
                        Value::Null
                    }),
                },
            );
            let ctrl = WpRestController::new();
            let req = WpRestRequest::new(b"GET", text("/test"), Value::Array(PhpArray::new()));
            let mut out = Vec::new();
            for op in ops {
                let name = op
                    .get(0)
                    .and_then(Json::as_str)
                    .ok_or_else(|| "op name".to_string())?;
                match name {
                    "register_routes" => {
                        ctrl.register_routes(&mut ctx);
                        let mut map = PhpArray::new();
                        let recorded = diw.lock().expect("diw").clone();
                        map.insert(key("doing_it_wrong"), list_value(recorded));
                        out.push(Value::Array(map));
                    }
                    "get_items_permissions_check" => {
                        out.push(wire_value(&ctrl.get_items_permissions_check(&req)));
                    }
                    "get_items" => out.push(wire_value(&ctrl.get_items(&req))),
                    "get_item_permissions_check" => {
                        out.push(wire_value(&ctrl.get_item_permissions_check(&req)));
                    }
                    "get_item" => out.push(wire_value(&ctrl.get_item(&req))),
                    "create_item_permissions_check" => {
                        out.push(wire_value(&ctrl.create_item_permissions_check(&req)));
                    }
                    "create_item" => out.push(wire_value(&ctrl.create_item(&req))),
                    "update_item_permissions_check" => {
                        out.push(wire_value(&ctrl.update_item_permissions_check(&req)));
                    }
                    "update_item" => out.push(wire_value(&ctrl.update_item(&req))),
                    "delete_item_permissions_check" => {
                        out.push(wire_value(&ctrl.delete_item_permissions_check(&req)));
                    }
                    "delete_item" => out.push(wire_value(&ctrl.delete_item(&req))),
                    "prepare_item_for_database" => {
                        out.push(wire_value(&ctrl.prepare_item_for_database(&req)));
                    }
                    "prepare_item_for_response" => {
                        let mut item = PhpArray::new();
                        item.insert(key("id"), Value::Int(1));
                        out.push(wire_value(
                            &ctrl.prepare_item_for_response(&Value::Array(item), &req),
                        ));
                    }
                    other => return Err(format!("unknown op {other}")),
                }
            }
            Ok(transport(&list_value(out)))
        }
        "WP_REST_Controller::get_item_schema"
        | "WP_REST_Controller::add_additional_fields_schema" => {
            let mut ctx = CommentVecCtx::default();
            let mut ctrl = WpRestController::new();
            ctrl.base_schema = input
                .get("base_schema")
                .map(json_to_array)
                .unwrap_or_default();
            let additional_fields = input
                .get("additional_fields")
                .map(json_to_array)
                .unwrap_or_default();
            let mut out = Vec::new();
            for op in ops {
                let name = op
                    .get(0)
                    .and_then(Json::as_str)
                    .ok_or_else(|| "op name".to_string())?;
                match name {
                    "get_item_schema" => {
                        out.push(Value::Array(ctrl.get_item_schema(&additional_fields)));
                    }
                    "get_public_item_schema" => {
                        out.push(Value::Array(
                            ctrl.get_public_item_schema(&additional_fields),
                        ));
                    }
                    "get_object_type" => {
                        out.push(ctrl.get_object_type(&additional_fields));
                    }
                    "get_context_param" => {
                        let args = op.get(1).map(json_to_array).unwrap_or_default();
                        out.push(Value::Array(
                            ctrl.get_context_param(&args, &additional_fields),
                        ));
                    }
                    "get_collection_params" => {
                        out.push(Value::Array(ctrl.get_collection_params(&additional_fields)));
                    }
                    "get_endpoint_args_for_item_schema" => {
                        let method = op.get(1).and_then(Json::as_str).unwrap_or("POST");
                        out.push(Value::Array(ctrl.get_endpoint_args_for_item_schema(
                            method.as_bytes(),
                            &additional_fields,
                        )));
                    }
                    "sanitize_slug" => {
                        let slug = op.get(1).and_then(Json::as_str).unwrap_or("");
                        out.push(Value::String(ctrl.sanitize_slug(&mut ctx, slug.as_bytes())));
                    }
                    "get_fields_for_response" => {
                        let mut req =
                            make_request(&mut ctx, b"GET", op.get(1).unwrap_or(&Json::Null));
                        out.push(Value::Array(ctrl.get_fields_for_response(
                            &mut ctx,
                            &mut req,
                            &additional_fields,
                        )));
                    }
                    "get_additional_fields" => {
                        let ot = op.get(1).map(json_to_value);
                        out.push(Value::Array(
                            ctrl.get_additional_fields(ot.as_ref(), &additional_fields),
                        ));
                    }
                    "add_additional_fields_schema" => {
                        let schema = op.get(1).map(json_to_array).unwrap_or_default();
                        out.push(Value::Array(
                            ctrl.add_additional_fields_schema(schema, &additional_fields),
                        ));
                    }
                    "add_additional_fields_to_object" => {
                        let data = op.get(1).map(json_to_array).unwrap_or_default();
                        let mut req =
                            make_request(&mut ctx, b"GET", op.get(2).unwrap_or(&Json::Null));
                        let mut calls = Vec::new();
                        let res = ctrl.add_additional_fields_to_object(
                            &mut ctx,
                            data,
                            &mut req,
                            &additional_fields,
                            |_cb, obj, field_name, _req, obj_type| {
                                let id = obj.get_bytes(b"id").cloned().unwrap_or(Value::Null);
                                calls.push(list_value(vec![
                                    text("get"),
                                    Value::String(field_name.to_vec()),
                                    obj_type.clone(),
                                    id.clone(),
                                ]));
                                let id_str = match id {
                                    Value::Null => b"none".to_vec(),
                                    other => other.to_string_bytes(),
                                };
                                Value::String(
                                    [b"val:".as_slice(), field_name, b":", &id_str].concat(),
                                )
                            },
                        );
                        let mut entry = PhpArray::new();
                        entry.insert(key("data"), Value::Array(res));
                        entry.insert(key("calls"), list_value(calls));
                        out.push(Value::Array(entry));
                    }
                    "update_additional_fields_for_object" => {
                        let obj = op.get(1).map(json_to_value).unwrap_or(Value::Null);
                        let mut req =
                            make_request(&mut ctx, b"POST", op.get(2).unwrap_or(&Json::Null));
                        let mut calls = Vec::new();
                        let res = ctrl.update_additional_fields_for_object(
                            &mut ctx,
                            &obj,
                            &mut req,
                            &additional_fields,
                            |cb, val, _obj, field_name, _req, obj_type| {
                                if cb.to_string_bytes() == b"wprs_rc_update_err" {
                                    calls.push(list_value(vec![
                                        text("update_err"),
                                        Value::String(field_name.to_vec()),
                                        obj_type.clone(),
                                        val.clone(),
                                    ]));
                                    let mut data = PhpArray::new();
                                    data.insert(key("status"), Value::Int(400));
                                    let mut props = PhpArray::new();
                                    props.insert(key("code"), text("update_failed"));
                                    props.insert(
                                        key("message"),
                                        Value::String(
                                            [b"Could not update ".as_slice(), field_name].concat(),
                                        ),
                                    );
                                    props.insert(key("data"), Value::Array(data));
                                    Value::Object {
                                        class: "WP_Error".into(),
                                        properties: props,
                                    }
                                } else {
                                    calls.push(list_value(vec![
                                        text("update_ok"),
                                        Value::String(field_name.to_vec()),
                                        obj_type.clone(),
                                        val.clone(),
                                    ]));
                                    Value::Bool(true)
                                }
                            },
                        );
                        let mut entry = PhpArray::new();
                        entry.insert(key("result"), wire_value(&res));
                        entry.insert(key("calls"), list_value(calls));
                        out.push(Value::Array(entry));
                    }
                    other => return Err(format!("unknown op {other}")),
                }
            }
            Ok(transport(&list_value(out)))
        }
        "WP_REST_Server::send_header" => {
            let mut ctx = CommentVecCtx::default();
            let mut server = RestServerRegistry::new(&mut ctx);
            let mut out = Vec::new();
            for op in ops {
                let name = op
                    .get(0)
                    .and_then(Json::as_str)
                    .ok_or_else(|| "op name".to_string())?;
                match name {
                    "send_header" => {
                        let k = op.get(1).and_then(Json::as_str).unwrap_or("");
                        let v = op.get(2).and_then(Json::as_str).unwrap_or("");
                        server.send_header(k.as_bytes(), v.as_bytes());
                    }
                    "send_headers" => {
                        let headers = op.get(1).map(json_to_array).unwrap_or_default();
                        server.send_headers(&headers);
                    }
                    "remove_header" => {
                        let k = op.get(1).and_then(Json::as_str).unwrap_or("");
                        server.remove_header(k.as_bytes());
                    }
                    "set_status" => {
                        let code = op.get(1).map(json_to_value).unwrap_or(Value::Null);
                        server.set_status(&mut ctx, &code, "HTTP/1.1", false);
                    }
                    other => return Err(format!("unknown op {other}")),
                }
                let hdrs: Vec<Value> = server
                    .emitted_headers_list()
                    .into_iter()
                    .map(Value::String)
                    .collect();
                let mut entry = PhpArray::new();
                entry.insert(key("headers"), list_value(hdrs));
                entry.insert(key("status"), Value::Int(server.status_code.unwrap_or(200)));
                out.push(Value::Array(entry));
            }
            Ok(transport(&list_value(out)))
        }
        "WP_REST_Server::envelope_response" => {
            let mut ctx = CommentVecCtx::default();
            let mut server = RestServerRegistry::new(&mut ctx);
            let mut out = Vec::new();
            for op in ops {
                let name = op
                    .get(0)
                    .and_then(Json::as_str)
                    .ok_or_else(|| "op name".to_string())?;
                match name {
                    "envelope_response" => {
                        let data = op.get(1).map(json_to_value).unwrap_or(Value::Null);
                        let status = op.get(2).map(json_to_value).unwrap_or(Value::Int(200));
                        let headers = op
                            .get(3)
                            .map(json_to_value)
                            .unwrap_or(Value::Array(PhpArray::new()));
                        let mut resp = WpRestResponse::new(data, &status, headers);
                        if let Some(links) = op.get(4).and_then(Json::as_array) {
                            for link in links {
                                let rel = link.get(0).map(json_to_value).unwrap_or(Value::Null);
                                let href = link.get(1).map(json_to_value).unwrap_or(Value::Null);
                                let attrs = link
                                    .get(2)
                                    .map(json_to_value)
                                    .unwrap_or(Value::Array(PhpArray::new()));
                                resp.add_link(&rel, &href, &attrs);
                            }
                        }
                        let embed = op.get(5).map(json_to_value).unwrap_or(Value::Bool(false));
                        let extra = op.get(6).filter(|v| !v.is_null()).map(json_to_array);
                        if let Some(extra_arr) = extra.clone() {
                            ctx.hooks.add(
                                "rest_envelope_response",
                                "extra_env",
                                10,
                                Callback {
                                    accepted_args: 1,
                                    function: Arc::new(move |_, args| {
                                        let mut base = match args.first() {
                                            Some(Value::Array(a)) => a.clone(),
                                            _ => PhpArray::new(),
                                        };
                                        for (k, v) in extra_arr.iter() {
                                            base.insert(k.clone(), v.clone());
                                        }
                                        Value::Array(base)
                                    }),
                                },
                            );
                        }
                        let env = server.envelope_response(&mut ctx, &resp, &embed);
                        if extra.is_some() {
                            ctx.hooks.remove("rest_envelope_response", "extra_env", 10);
                        }
                        out.push(wire_response(&env));
                    }
                    "json_error" => {
                        let code = op.get(1).map(json_to_value).unwrap_or(Value::Null);
                        let message = op.get(2).map(json_to_value).unwrap_or(Value::Null);
                        let status = op.get(3).filter(|v| !v.is_null()).map(json_to_value);
                        server.status_code = None;
                        let encoded = server.json_error(
                            &mut ctx,
                            &code,
                            &message,
                            status.as_ref(),
                            "HTTP/1.1",
                            false,
                        );
                        let mut entry = PhpArray::new();
                        entry.insert(key("json"), encoded);
                        entry.insert(
                            key("status"),
                            server.status_code.map_or(Value::Null, Value::Int),
                        );
                        out.push(Value::Array(entry));
                    }
                    "get_json_last_error" => {
                        let kind = op.get(1).and_then(Json::as_str).unwrap_or("none");
                        let code = match kind {
                            "none" => 0,
                            "depth" => 1,
                            "state" => 2,
                            "ctrl" => 3,
                            "syntax" => 4,
                            "utf8" => 5,
                            "recursion" => 6,
                            "inf" => 7,
                            _ => 99,
                        };
                        out.push(RestServerRegistry::get_json_last_error(code));
                    }
                    "get_raw_data" => {
                        let mut preset = op
                            .get(1)
                            .and_then(Json::as_str)
                            .map(|s| s.as_bytes().to_vec());
                        // In PHP CLI php://input is empty when HTTP_RAW_POST_DATA is unset.
                        let bytes = RestServerRegistry::get_raw_data(&mut preset, b"");
                        out.push(Value::String(bytes));
                    }
                    other => return Err(format!("unknown op {other}")),
                }
            }
            Ok(transport(&list_value(out)))
        }
        "rest_handle_deprecated_function" => {
            let wp_debug = input
                .get("wp_debug")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let headers_sent = input
                .get("headers_sent")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let mut out = Vec::new();
            for op in ops {
                let name = op
                    .get(0)
                    .and_then(Json::as_str)
                    .ok_or_else(|| "op name".to_string())?;
                let hdr = match name {
                    "deprecated_function" => rest_handle_deprecated_function(
                        wp_debug,
                        headers_sent,
                        op.get(1).and_then(Json::as_str).unwrap_or("").as_bytes(),
                        op.get(2).and_then(Json::as_str).unwrap_or("").as_bytes(),
                        op.get(3).and_then(Json::as_str).unwrap_or("").as_bytes(),
                    ),
                    "deprecated_argument" => rest_handle_deprecated_argument(
                        wp_debug,
                        headers_sent,
                        op.get(1).and_then(Json::as_str).unwrap_or("").as_bytes(),
                        op.get(2).and_then(Json::as_str).unwrap_or("").as_bytes(),
                        op.get(3).and_then(Json::as_str).unwrap_or("").as_bytes(),
                    ),
                    "doing_it_wrong" => rest_handle_doing_it_wrong(
                        wp_debug,
                        headers_sent,
                        op.get(1).and_then(Json::as_str).unwrap_or("").as_bytes(),
                        op.get(2).and_then(Json::as_str).unwrap_or("").as_bytes(),
                        op.get(3).and_then(Json::as_str).map(str::as_bytes),
                    ),
                    other => return Err(format!("unknown op {other}")),
                };
                let list = match hdr {
                    Some(line) => list_value(vec![Value::String(line)]),
                    None => list_value(vec![]),
                };
                out.push(list);
            }
            Ok(transport(&list_value(out)))
        }
        other => Err(format!("unknown rest_core vector: {other}")),
    }
}
