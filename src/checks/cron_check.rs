//! `theme-api:cron` op: replays a cron.php program for comparison with the
//! PHP functions. Test tooling only.
use crate::Ctx;
use crate::cron_api as cron;
use serde_json::{Value as Json, json};
use wprs_php::{Key, PhpArray, Value};

fn value(json: &Json) -> Value {
    Value::from_json(json.clone())
}

fn plain(v: &Value) -> Json {
    match v {
        Value::Object { class, properties } if class == "WP_Error" => {
            let _ = properties;
            json!(["error", "x", "y"])
        }
        Value::Object { properties, .. } => {
            json!([
                "object",
                crate::theme_api_check::json_of_value(&Value::Array(properties.clone()))
            ])
        }
        other => crate::theme_api_check::json_of_value(other),
    }
}

fn result(r: Result<cron::CronResult, String>) -> Result<Json, String> {
    Ok(match r? {
        Ok(v) => plain(&v),
        Err(e) => json!(["error", e.code, e.message]),
    })
}

pub(crate) fn run(ctx: &mut Ctx, op: &Json) -> Json {
    use std::sync::Arc;
    use wprs_hooks::{Callback, HookContext};
    let saved = wprs_options::get(ctx, "cron", None).unwrap_or(Value::Bool(false));
    let mut filters: Vec<String> = Vec::new();
    let mut rows = Vec::new();
    let mut failure = None;
    for step in op["steps"].as_array().map_or(&[][..], Vec::as_slice) {
        let a = |i: usize| step.get(i).cloned().unwrap_or(Json::Null);
        let b = |i: usize| a(i).as_bool().unwrap_or(false);
        let row: Result<Json, String> = (|| match a(0).as_str().unwrap_or("") {
            "set_cron" => {
                wprs_options::update(ctx, "cron", value(&a(1)), &Value::Bool(true))
                    .map_err(|e| e.to_string())?;
                Ok(Json::Null)
            }
            "single" => result(cron::wp_schedule_single_event(
                ctx,
                value(&a(1)),
                value(&a(2)),
                value(&a(3)),
                b(4),
            )),
            "event" => result(cron::wp_schedule_event(
                ctx,
                value(&a(1)),
                value(&a(2)),
                value(&a(3)),
                value(&a(4)),
                b(5),
            )),
            "reschedule" => result(cron::wp_reschedule_event(
                ctx,
                value(&a(1)),
                value(&a(2)),
                value(&a(3)),
                value(&a(4)),
                b(5),
            )),
            "unschedule" => result(cron::wp_unschedule_event(
                ctx,
                value(&a(1)),
                value(&a(2)),
                value(&a(3)),
                b(4),
            )),
            "clear" => result(cron::wp_clear_scheduled_hook(
                ctx,
                value(&a(1)),
                value(&a(2)),
                b(3),
            )),
            "unschedule_hook" => result(cron::wp_unschedule_hook(ctx, value(&a(1)), b(2))),
            "get_event" => Ok(
                match cron::wp_get_scheduled_event(ctx, value(&a(1)), value(&a(2)), value(&a(3)))? {
                    Some(event) => plain(&event),
                    None => json!(false),
                },
            ),
            "next" => Ok(plain(&cron::wp_next_scheduled(
                ctx,
                value(&a(1)),
                value(&a(2)),
            )?)),
            "get_schedule" => Ok(plain(&cron::wp_get_schedule(
                ctx,
                value(&a(1)),
                value(&a(2)),
            )?)),
            "ready" => Ok(plain(&cron::wp_get_ready_cron_jobs(ctx)?)),
            "schedules" => Ok(plain(&Value::Array(cron::wp_get_schedules(ctx)))),
            "get_array" => Ok(plain(&Value::Array(cron::get_cron_array(ctx)?))),
            "dump" => Ok(plain(
                &wprs_options::get(ctx, "cron", None).map_err(|e| e.to_string())?,
            )),
            "filter" => {
                let name = a(1).as_str().unwrap_or("").to_string();
                ctx.hooks().remove(&name, "cron-test", 10);
                if !a(2).is_null() {
                    let filtered = if a(2).as_str() == Some("wp_error") {
                        Value::Object {
                            class: "WP_Error".into(),
                            properties: PhpArray::new(),
                        }
                    } else {
                        value(&a(2))
                    };
                    let function: crate::theme_api_check::FilterFn =
                        Arc::new(move |_, _| filtered.clone());
                    ctx.hooks().add(
                        &name,
                        "cron-test",
                        10,
                        Callback {
                            accepted_args: 1,
                            function,
                        },
                    );
                }
                filters.push(name);
                Ok(Json::Null)
            }
            other => Err(format!("unknown cron step {other}")),
        })();
        match row {
            Ok(v) => rows.push(v),
            Err(e) => {
                failure = Some(e);
                break;
            }
        }
    }
    for name in &filters {
        ctx.hooks().remove(name, "cron-test", 10);
    }
    let _ = wprs_options::update(ctx, "cron", saved, &Value::Bool(true));
    let _ = Key::Int(0);
    match failure {
        Some(e) => json!({"error": e}),
        None => Json::Array(rows),
    }
}
