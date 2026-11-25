//! Differential vector replay for the `WP_REST_Server` route registry (golden files
//! from `harness/php/comment-golden.php`, `wprs_server_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::server_registry::{RestServerRegistry, get_json_encode_options};

/// `wprs_sconv()`: a `WP_Error` becomes `__wp_error`, any other object `['__object' => class]`.
fn sconv(value: &Value) -> Value {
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

pub fn replay(input: &Json) -> Result<Json, String> {
    let calls: Arc<Mutex<Vec<Json>>> = Arc::default();
    let mut ctx = CommentVecCtx::default();
    let spec = field(input, "filter")?;
    if let Some(hook) = field(input, "filter_hook")?
        .as_str()
        .filter(|_| !spec.is_null())
    {
        let accepted = if hook == "rest_json_encode_options" {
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
