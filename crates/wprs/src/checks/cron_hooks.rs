//! Differential check adapter for all 13 remaining `wp-includes/cron.php` hooks
//! (`theme:tags-cron-hooks`).

use crate::Ctx;
use crate::cron_api as cron;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn s_val(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc.get("op").and_then(Json::as_str).unwrap_or("");
    let saved_cron = wprs_options::get(ctx, "cron", None).unwrap_or(Value::Bool(false));
    let out = match op {
        "cron_schedule_and_query_hooks" => {
            // Reset cron to a clean version-2 array.
            let mut empty = PhpArray::new();
            empty.insert(key("version"), Value::Int(2));
            wprs_options::update(ctx, "cron", Value::Array(empty), &Value::Bool(true))
                .map_err(|e| e.to_string())?;

            // 1. cron_schedules: add custom interval.
            ctx.hooks.add(
                "cron_schedules",
                "wprs_ch_cs",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let mut entry = PhpArray::new();
                        entry.insert(key("interval"), Value::Int(123));
                        entry.insert(key("display"), text("Every 123s"));
                        arr.insert(key("wprs_custom"), Value::Array(entry));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let schedules = cron::wp_get_schedules(ctx);
            let has_custom = schedules.get(&key("wprs_custom")).is_some();

            // 2. pre_schedule_event short-circuit.
            ctx.hooks.add(
                "pre_schedule_event",
                "wprs_ch_pse",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(false)),
                    accepted_args: 3,
                },
            );
            let pre_sched_res = cron::wp_schedule_single_event(
                ctx,
                Value::Int(3000000000),
                text("wprs_blocked_hook"),
                Value::Array(PhpArray::new()),
                false,
            )?
            .is_ok_and(|v| v == Value::Bool(false));
            ctx.hooks.remove("pre_schedule_event", "wprs_ch_pse", 20);

            // 3. schedule_event hook observes and lets event through.
            let seen_sched: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let ss = Arc::clone(&seen_sched);
            ctx.hooks.add(
                "schedule_event",
                "wprs_ch_se",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        if let Some(Value::Object { properties, .. }) = a.first()
                            && let Some(h) = properties.get(&key("hook"))
                        {
                            ss.lock().unwrap().push(s_val(h));
                        }
                        a.first().cloned().unwrap_or(Value::Bool(false))
                    }),
                    accepted_args: 1,
                },
            );
            let sched_ok = cron::wp_schedule_event(
                ctx,
                Value::Int(3000000100),
                text("wprs_custom"),
                text("wprs_test_hook"),
                Value::Array(PhpArray::new()),
                false,
            )?
            .is_ok_and(|v| v == Value::Bool(true));
            ctx.hooks.remove("schedule_event", "wprs_ch_se", 20);

            // 4. wp_next_scheduled & 5. get_schedule hooks.
            ctx.hooks.add(
                "wp_next_scheduled",
                "wprs_ch_wns",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let ts = a.first().map_or(0, Value::to_int);
                        Value::Int(ts + 5)
                    }),
                    accepted_args: 4,
                },
            );
            ctx.hooks.add(
                "get_schedule",
                "wprs_ch_gs",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}_filtered"))
                    }),
                    accepted_args: 3,
                },
            );
            let next_val = cron::wp_next_scheduled(
                ctx,
                text("wprs_test_hook"),
                Value::Array(PhpArray::new()),
            )?
            .to_int();
            let sched_name = s_val(&cron::wp_get_schedule(
                ctx,
                text("wprs_test_hook"),
                Value::Array(PhpArray::new()),
            )?);
            ctx.hooks.remove("wp_next_scheduled", "wprs_ch_wns", 20);
            ctx.hooks.remove("get_schedule", "wprs_ch_gs", 20);

            // 6. pre_get_scheduled_event, 7. pre_get_ready_cron_jobs,
            // 8. pre_reschedule_event, 9. pre_unschedule_event,
            // 10. pre_clear_scheduled_hook, 11. pre_unschedule_hook.
            ctx.hooks.add(
                "pre_get_scheduled_event",
                "wprs_ch_pgse",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(false)),
                    accepted_args: 4,
                },
            );
            let pgse_res = cron::wp_get_scheduled_event(
                ctx,
                text("wprs_test_hook"),
                Value::Array(PhpArray::new()),
                Value::Null,
            )?
            .is_none_or(|v| v == Value::Bool(false));
            ctx.hooks
                .remove("pre_get_scheduled_event", "wprs_ch_pgse", 20);

            ctx.hooks.add(
                "pre_get_ready_cron_jobs",
                "wprs_ch_pgrcj",
                20,
                Callback {
                    function: Arc::new(|_, _| {
                        let mut a = PhpArray::new();
                        a.insert(Key::Int(12345), text("stub"));
                        Value::Array(a)
                    }),
                    accepted_args: 1,
                },
            );
            let pgrcj_val = match cron::wp_get_ready_cron_jobs(ctx)? {
                Value::Array(a) => a.get(&Key::Int(12345)).map(s_val).unwrap_or_default(),
                _ => String::new(),
            };
            ctx.hooks
                .remove("pre_get_ready_cron_jobs", "wprs_ch_pgrcj", 20);

            ctx.hooks.add(
                "pre_reschedule_event",
                "wprs_ch_pre",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(true)),
                    accepted_args: 3,
                },
            );
            let pre_res = cron::wp_reschedule_event(
                ctx,
                Value::Int(3000000100),
                text("wprs_custom"),
                text("wprs_test_hook"),
                Value::Array(PhpArray::new()),
                false,
            )?
            .is_ok_and(|v| v == Value::Bool(true));
            ctx.hooks.remove("pre_reschedule_event", "wprs_ch_pre", 20);

            ctx.hooks.add(
                "pre_unschedule_event",
                "wprs_ch_pue",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(false)),
                    accepted_args: 5,
                },
            );
            let pue_res = cron::wp_unschedule_event(
                ctx,
                Value::Int(3000000100),
                text("wprs_test_hook"),
                Value::Array(PhpArray::new()),
                false,
            )?
            .is_ok_and(|v| v == Value::Bool(false));
            ctx.hooks.remove("pre_unschedule_event", "wprs_ch_pue", 20);

            ctx.hooks.add(
                "pre_clear_scheduled_hook",
                "wprs_ch_pcsh",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Int(7)),
                    accepted_args: 4,
                },
            );
            let pcsh_res = cron::wp_clear_scheduled_hook(
                ctx,
                text("wprs_test_hook"),
                Value::Array(PhpArray::new()),
                false,
            )?
            .map_or(-1, |v| v.to_int());
            ctx.hooks
                .remove("pre_clear_scheduled_hook", "wprs_ch_pcsh", 20);

            ctx.hooks.add(
                "pre_unschedule_hook",
                "wprs_ch_puh",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Int(9)),
                    accepted_args: 3,
                },
            );
            let puh_res = cron::wp_unschedule_hook(ctx, text("wprs_test_hook"), false)?
                .map_or(-1, |v| v.to_int());
            ctx.hooks.remove("pre_unschedule_hook", "wprs_ch_puh", 20);
            ctx.hooks.remove("cron_schedules", "wprs_ch_cs", 20);

            Ok(json!({
                "has_custom": has_custom,
                "pre_sched_res": pre_sched_res,
                "seen_sched": seen_sched.lock().unwrap().clone(),
                "sched_ok": sched_ok,
                "next_val": next_val,
                "sched_name": sched_name,
                "pgse_res": pgse_res,
                "pgrcj_val": pgrcj_val,
                "pre_res": pre_res,
                "pue_res": pue_res,
                "pcsh_res": pcsh_res,
                "puh_res": puh_res,
            }))
        }
        "cron_spawn_request_hooks" => {
            // Seed a due event in the past so spawn_cron(1700000000.5) triggers.
            let mut empty = PhpArray::new();
            empty.insert(key("version"), Value::Int(2));
            wprs_options::update(ctx, "cron", Value::Array(empty), &Value::Bool(true))
                .map_err(|e| e.to_string())?;
            let _ = cron::wp_schedule_single_event(
                ctx,
                Value::Int(1000000000),
                text("wprs_due_hook"),
                Value::Array(PhpArray::new()),
                false,
            )?;
            let _ = wprs_options::transients::delete(ctx, "doing_cron");

            let ssl_seen: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
            let ss = Arc::clone(&ssl_seen);
            ctx.hooks.add(
                "https_local_ssl_verify",
                "wprs_ch_ssl",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *ss.lock().unwrap() = a.get(1).map(s_val).unwrap_or_default();
                        Value::Bool(true)
                    }),
                    accepted_args: 2,
                },
            );

            let req_seen: Arc<Mutex<Json>> = Arc::new(Mutex::new(Json::Null));
            let rs = Arc::clone(&req_seen);
            ctx.hooks.add(
                "cron_request",
                "wprs_ch_cr",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        if let Some(Value::Array(arr)) = a.first() {
                            let url = arr.get(&key("url")).map(s_val).unwrap_or_default();
                            let k = arr.get(&key("key")).map(s_val).unwrap_or_default();
                            let ssl = arr
                                .get(&key("args"))
                                .and_then(|v| match v {
                                    Value::Array(args_arr) => {
                                        args_arr.get(&key("sslverify")).map(Value::to_bool)
                                    }
                                    _ => None,
                                })
                                .unwrap_or(false);
                            let blocking = arr
                                .get(&key("args"))
                                .and_then(|v| match v {
                                    Value::Array(args_arr) => {
                                        args_arr.get(&key("blocking")).map(Value::to_bool)
                                    }
                                    _ => None,
                                })
                                .unwrap_or(true);
                            let k2 = a.get(1).map(s_val).unwrap_or_default();
                            *rs.lock().unwrap() = json!({
                                "url": url,
                                "key": k,
                                "key2": k2,
                                "sslverify": ssl,
                                "blocking": blocking,
                            });
                        }
                        a.first().cloned().unwrap_or(Value::Array(PhpArray::new()))
                    }),
                    accepted_args: 2,
                },
            );

            ctx.hooks.add(
                "pre_http_request",
                "wprs_ch_http",
                20,
                Callback {
                    function: Arc::new(|_, _| {
                        let mut resp = PhpArray::new();
                        resp.insert(key("body"), text(""));
                        Value::Array(resp)
                    }),
                    accepted_args: 3,
                },
            );

            let spawned = cron::spawn_cron(ctx, 1_700_000_000.5)?;

            ctx.hooks
                .remove("https_local_ssl_verify", "wprs_ch_ssl", 20);
            ctx.hooks.remove("cron_request", "wprs_ch_cr", 20);
            ctx.hooks.remove("pre_http_request", "wprs_ch_http", 20);
            let _ = wprs_options::transients::delete(ctx, "doing_cron");

            Ok(json!({
                "spawned": spawned,
                "ssl_url": ssl_seen.lock().unwrap().clone(),
                "req": req_seen.lock().unwrap().clone(),
            }))
        }
        other => Err(format!("unknown cron_hooks op: {other}")),
    };
    let _ = wprs_options::update(ctx, "cron", saved_cron, &Value::Bool(true));
    out
}
