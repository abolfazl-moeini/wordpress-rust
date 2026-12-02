//! Differential vector replay for the hermetic `WP_Comment_Query` methods
//! (`wprs_comment_query_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::rest_server_vectors::sconv;
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_model::comment_query::{call, parse_order, parse_query, query_var_defaults};
use wprs_php::{Key, PhpArray, Value};

pub fn replay(input: &Json) -> Result<Json, String> {
    let calls: Arc<Mutex<Vec<Json>>> = Arc::default();
    let mut ctx = CommentVecCtx::default();
    let sink = Arc::clone(&calls);
    ctx.hooks.add(
        "parse_comment_query",
        "oracle_action",
        10,
        Callback {
            function: Arc::new(move |_, args| {
                let first = args.first().cloned().unwrap_or(Value::Null);
                sink.lock()
                    .expect("calls")
                    .push(json!(["parse_comment_query", [transport(&sconv(&first))]]));
                Value::Null
            }),
            accepted_args: 1,
        },
    );
    let mut vars = Value::Null;
    let mut first = PhpArray::new();
    first.insert(
        Key::from_bytes(b"defaults".to_vec()),
        Value::Array(query_var_defaults()),
    );
    first.insert(Key::from_bytes(b"vars".to_vec()), Value::Null);
    let mut results = vec![Value::Array(first)];
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let arg = value_in(op.get(1).unwrap_or(&Json::Null))?;
        results.push(match name {
            "parse_query" => {
                vars = Value::Array(parse_query(&mut ctx, &arg, &vars));
                vars.clone()
            }
            "parse_order" => Value::String(parse_order(&arg).as_bytes().to_vec()),
            "__call" => call(&arg.to_string_bytes()).ok_or("get_search_sql")?,
            other => return Err(format!("unknown query op {other}")),
        });
    }
    let mut list = PhpArray::new();
    for (i, v) in results.into_iter().enumerate() {
        list.insert(Key::Int(i as i64), v);
    }
    Ok(
        json!({"result": transport(&Value::Array(list)), "calls": calls.lock().expect("calls").clone()}),
    )
}
