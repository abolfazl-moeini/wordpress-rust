//! Differential vector replay for the `WP_REST_Server` route registry (golden files
//! from `harness/php/comment-golden.php`, `wprs_server_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::server_registry::{
    RestServerRegistry, RouteDescribers, get_headers, get_json_encode_options,
};

/// `wprs_sconv()`: a `WP_Error` becomes `__wp_error`, any other object `['__object' => class]`.
pub(crate) fn sconv(value: &Value) -> Value {
    match value {
        Value::Object { class, properties } if class == "WP_Error" => {
            let get = |name: &str| {
                sconv(
                    properties
                        .get_bytes(name.as_bytes())
                        .unwrap_or(&Value::Null),
                )
            };
            let mut inner = PhpArray::new();
            for name in ["code", "message", "data"] {
                inner.insert(Key::from_bytes(name.as_bytes().to_vec()), get(name));
            }
            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"__wp_error".to_vec()), Value::Array(inner));
            Value::Array(out)
        }
        Value::Object { class, .. } => {
            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"__object".to_vec()),
                Value::String(class.as_bytes().to_vec()),
            );
            Value::Array(out)
        }
        Value::Array(array) => {
            let mut out = PhpArray::new();
            for (k, v) in array.iter() {
                out.insert(k.clone(), sconv(v));
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

fn list_value(items: Vec<Value>) -> Value {
    let mut out = PhpArray::new();
    for (i, v) in items.into_iter().enumerate() {
        out.insert(Key::Int(i as i64), v);
    }
    Value::Array(out)
}

fn schema_callback(callback: &Value) -> Value {
    match callback {
        Value::String(name) if name == b"wprs_server_schema" => {
            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"title".to_vec()),
                Value::String(b"S".to_vec()),
            );
            out.insert(
                Key::from_bytes(b"type".to_vec()),
                Value::String(b"object".to_vec()),
            );
            Value::Array(out)
        }
        _ => Value::Null,
    }
}

/// The oracle swaps `rest_url` for `'rest:' . $path`; `rest_url` itself is proven by the HTTP corpus.
fn stub_rest_url(path: &[u8]) -> Vec<u8> {
    let trimmed: &[u8] = match path.iter().position(|b| *b != b'/') {
        Some(first) => &path[first..],
        None => &[],
    };
    let mut url = b"rest:/".to_vec();
    url.extend_from_slice(trimmed);
    url
}

pub fn replay(input: &Json) -> Result<Json, String> {
    let calls: Arc<Mutex<Vec<Json>>> = Arc::default();
    let mut ctx = CommentVecCtx::default();
    let spec = field(input, "filter")?;
    if let Some(hook) = field(input, "filter_hook")?
        .as_str()
        .filter(|_| !spec.is_null())
    {
        let accepted = if matches!(hook, "rest_json_encode_options" | "rest_route_data") {
            2
        } else {
            1
        };
        let ret = match spec.get("ret") {
            Some(v) => Some(value_in(v)?),
            None => None,
        };
        let sink = Arc::clone(&calls);
        ctx.hooks.add(
            hook,
            "oracle_filter",
            10,
            Callback {
                function: Arc::new(move |_, args| {
                    let seen = args
                        .iter()
                        .take(accepted)
                        .map(|a| transport(&sconv(a)))
                        .collect();
                    sink.lock().expect("calls").push(Json::Array(seen));
                    ret.clone()
                        .unwrap_or_else(|| args.first().cloned().unwrap_or(Value::Null))
                }),
                accepted_args: accepted as i64,
            },
        );
    }
    let mut server = RestServerRegistry::new(&mut ctx);
    let mut results = Vec::new();
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        results.push(match name {
            "register_route" => {
                server.register_route(
                    &arg(0),
                    &arg(1),
                    &arg(2),
                    matches!(arg(3), Value::Bool(true)),
                );
                Value::Null
            }
            "get_routes" => Value::Array(server.get_routes(&mut ctx, &arg(0))),
            "get_namespaces" => Value::Array(server.get_namespaces()),
            "get_headers" => match arg(0) {
                Value::Array(server) => Value::Array(get_headers(&server)),
                _ => Value::Array(PhpArray::new()),
            },
            "get_data_for_route" => {
                let routes = server.get_routes(&mut ctx, &Value::String(Vec::new()));
                let callbacks = routes
                    .get(&Key::from_bytes(arg(0).to_string_bytes()))
                    .cloned()
                    .unwrap_or_else(|| Value::Array(PhpArray::new()));
                let mut describers = RouteDescribers {
                    schema: &mut schema_callback,
                    rest_url: &mut stub_rest_url,
                };
                server.get_data_for_route(&arg(0), &callbacks, &arg(1), &mut describers)
            }
            "get_data_for_routes" => {
                let routes = server.get_routes(&mut ctx, &arg(0));
                let mut describers = RouteDescribers {
                    schema: &mut schema_callback,
                    rest_url: &mut stub_rest_url,
                };
                server.get_data_for_routes(&mut ctx, &routes, &arg(1), &mut describers)
            }
            "get_route_options" => server.get_route_options(&arg(0)),
            "is_dispatching" => Value::Bool(server.is_dispatching()),
            "set_dispatching" => {
                server.dispatching = match arg(0) {
                    Value::Int(n) => n,
                    _ => 0,
                };
                Value::Null
            }
            "get_json_encode_options" => {
                get_json_encode_options(&mut ctx, matches!(arg(0), Value::Bool(true)))
            }
            other => return Err(format!("unknown server op {other}")),
        });
    }
    Ok(json!({
        "result": transport(&sconv(&list_value(results))),
        "calls": calls.lock().expect("calls").clone(),
    }))
}
