//! Differential vector replay for `register_rest_route`, `rest_handle_options_request`,
//! `wp_is_rest_endpoint` and `WP_REST_Server::check_authentication`
//! (`wprs_rest_route_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::rest_server_vectors::sconv;
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::request::WpRestRequest;
use wprs_rest::server_registry::{
    OptionsOutcome, RestServerRegistry, RouteDescribers, check_authentication, register_rest_route,
    rest_handle_options_request, wp_is_rest_endpoint,
};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn list(items: Vec<Value>) -> Value {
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
            out.insert(key("title"), Value::String(b"S".to_vec()));
            out.insert(key("type"), Value::String(b"object".to_vec()));
            Value::Array(out)
        }
        _ => Value::Null,
    }
}

fn stub_rest_url(path: &[u8]) -> Vec<u8> {
    let trimmed: &[u8] = match path.iter().position(|b| *b != b'/') {
        Some(first) => &path[first..],
        None => &[],
    };
    [b"rest:/".as_slice(), trimmed].concat()
}

pub fn replay(input: &Json) -> Result<Json, String> {
    let calls: Arc<Mutex<Vec<Json>>> = Arc::default();
    let mut ctx = CommentVecCtx::default();
    {
        let sink = Arc::clone(&calls);
        ctx.hooks.add(
            "doing_it_wrong_run",
            "oracle_action",
            10,
            Callback {
                function: Arc::new(move |_, args| {
                    let seen: Vec<Json> = args.iter().take(3).map(transport).collect();
                    sink.lock()
                        .expect("calls")
                        .push(json!(["doing_it_wrong_run", seen]));
                    Value::Null
                }),
                accepted_args: 3,
            },
        );
    }
    let spec = field(input, "filter")?;
    if let Some(hook) = field(input, "filter_hook")?
        .as_str()
        .filter(|_| !spec.is_null())
    {
        let ret = match spec.get("ret") {
            Some(v) => Some(value_in(v)?),
            None => None,
        };
        let sink = Arc::clone(&calls);
        let name = hook.to_string();
        ctx.hooks.add(
            hook,
            "oracle_filter",
            10,
            Callback {
                function: Arc::new(move |_, args| {
                    let first = args.first().cloned().unwrap_or(Value::Null);
                    sink.lock()
                        .expect("calls")
                        .push(json!([name, [transport(&sconv(&first))]]));
                    ret.clone().unwrap_or(first)
                }),
                accepted_args: 1,
            },
        );
    }
    let init = field(input, "init")?.as_bool().unwrap_or(false);
    let mut server = RestServerRegistry::new(&mut ctx);
    let mut results = Vec::new();
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let result = match name {
            "register_rest_route" => Value::Bool(register_rest_route(
                &mut ctx,
                &mut server,
                &arg(0),
                &arg(1),
                &arg(2),
                matches!(arg(3), Value::Bool(true)),
                init,
            )),
            "get_routes" => Value::Array(server.get_routes(&mut ctx, &Value::String(Vec::new()))),
            "check_authentication" => check_authentication(&mut ctx),
            "is_rest_endpoint" => {
                server.dispatching = arg(0).to_int();
                Value::Bool(wp_is_rest_endpoint(
                    &mut ctx,
                    false,
                    Some(server.is_dispatching()),
                ))
            }
            "options" => {
                let mut request = WpRestRequest::new(
                    &arg(1).to_string_bytes(),
                    arg(2),
                    Value::Array(PhpArray::new()),
                );
                let mut describers = RouteDescribers {
                    schema: &mut schema_callback,
                    rest_url: &mut stub_rest_url,
                };
                let outcome = rest_handle_options_request(
                    &mut ctx,
                    &arg(0),
                    &mut server,
                    &mut request,
                    &mut describers,
                )
                .map_err(|e| format!("{e:?}"))?;
                let mut out = PhpArray::new();
                match outcome {
                    OptionsOutcome::Unchanged => {
                        out.insert(key("same"), arg(0));
                    }
                    OptionsOutcome::Response {
                        data,
                        matched_route,
                    } => {
                        out.insert(key("data"), data);
                        out.insert(key("matched"), matched_route);
                        out.insert(key("status"), Value::Int(200));
                        out.insert(key("url_params"), request.get_url_params().clone());
                        out.insert(key("attributes"), request.get_attributes().clone());
                    }
                }
                Value::Array(out)
            }
            other => return Err(format!("unknown route op {other}")),
        };
        results.push(sconv(&result));
    }
    Ok(json!({
        "result": transport(&list(results)),
        "calls": calls.lock().expect("calls").clone(),
    }))
}
