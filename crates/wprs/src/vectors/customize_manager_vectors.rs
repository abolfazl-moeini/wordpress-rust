//! Differential vector replay for the hermetic `WP_Customize_Manager` helpers
//! (`wprs_customize_manager_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::rest_server_vectors::sconv;
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_model::customize_manager as cm;
use wprs_php::{Key, PhpArray, Value};

fn wp_error(code: &str, message: &str) -> Value {
    let mut props = PhpArray::new();
    props.insert(
        Key::from_bytes(b"code".to_vec()),
        Value::String(code.as_bytes().to_vec()),
    );
    props.insert(
        Key::from_bytes(b"message".to_vec()),
        Value::String(message.as_bytes().to_vec()),
    );
    props.insert(Key::from_bytes(b"data".to_vec()), Value::Null);
    Value::Object {
        class: "WP_Error".into(),
        properties: props,
    }
}

pub fn replay(input: &Json) -> Result<Json, String> {
    let calls: Arc<Mutex<Vec<Json>>> = Arc::default();
    let mut ctx = CommentVecCtx::default();
    let sink = Arc::clone(&calls);
    ctx.hooks.add(
        "deprecated_function_run",
        "oracle_action",
        10,
        Callback {
            function: Arc::new(move |_, args| {
                let seen: Vec<Json> = args.iter().take(3).map(transport).collect();
                sink.lock()
                    .expect("calls")
                    .push(json!(["deprecated_function_run", seen]));
                Value::Null
            }),
            accepted_args: 3,
        },
    );
    let mut results = PhpArray::new();
    for (i, op) in field(input, "ops")?
        .as_array()
        .ok_or("ops")?
        .iter()
        .enumerate()
    {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let res = match name {
            "header_textcolor" => {
                let default = if matches!(arg(1), Value::Null) {
                    Value::Bool(false)
                } else {
                    arg(1)
                };
                cm::sanitize_header_textcolor(&arg(0), &default)
            }
            "background" => {
                match cm::sanitize_background_setting(&mut ctx, &arg(0), &arg(1).to_string_bytes())
                {
                    Ok(v) => v,
                    Err((code, message)) => wp_error(code, message),
                }
            }
            "external_valid" => {
                let mut errors = PhpArray::new();
                if let Some((code, message)) = cm::validate_external_header_video(&mut ctx, &arg(0))
                {
                    let mut list = PhpArray::new();
                    list.insert(Key::Int(0), Value::String(message.as_bytes().to_vec()));
                    errors.insert(
                        Key::from_bytes(code.as_bytes().to_vec()),
                        Value::Array(list),
                    );
                }
                Value::Array(errors)
            }
            "external_sanitize" => {
                cm::sanitize_external_header_video(&mut ctx, &arg(0).to_string_bytes())
            }
            "cmp" => Value::Int(cm::cmp_priority(
                &mut ctx,
                (arg(0).to_int(), arg(1).to_int()),
                (arg(2).to_int(), arg(3).to_int()),
            )),
            "stub" => {
                cm::deprecated_preview_stub(
                    &mut ctx,
                    &String::from_utf8_lossy(&arg(0).to_string_bytes()),
                );
                Value::Null
            }
            "remove_sig" => cm::remove_preview_signature(&mut ctx, &arg(0)),
            "redirect_status" => cm::wp_redirect_status(&mut ctx, &arg(0), arg(1).to_bool(), false),
            "autofocus" => Value::Array(cm::set_autofocus(&arg(0))),
            "settings_previewed" => Value::Bool(true),
            "doing_ajax" => {
                let ajax = arg(1);
                ctx.hooks.add(
                    "wp_doing_ajax",
                    "oracle_filter",
                    10,
                    Callback {
                        function: Arc::new(move |_, _| ajax.clone()),
                        accepted_args: 1,
                    },
                );
                let request = arg(2);
                let req = (!matches!(request, Value::Null)).then_some(&request);
                let res = cm::doing_ajax(&mut ctx, &arg(0), req);
                ctx.hooks.remove_all("wp_doing_ajax", None);
                Value::Bool(res)
            }
            other => return Err(format!("unknown manager op {other}")),
        };
        results.insert(Key::Int(i as i64), sconv(&res));
    }
    Ok(
        json!({"result": transport(&Value::Array(results)), "calls": calls.lock().expect("calls").clone()}),
    )
}
