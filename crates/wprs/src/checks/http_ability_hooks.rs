//! Differential probes for all 12 `wp-includes/class-wp-http.php` hooks and
//! all 9 `wp-includes/abilities-api/class-wp-ability.php` hooks + methods.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_php::{Key, PhpArray, Value};

fn hook_cb(
    f: impl Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
    accepted_args: i64,
) -> wprs_hooks::Callback<Ctx> {
    wprs_hooks::Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

fn s(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let spec = args.first().unwrap_or(&Json::Null);
    let op = spec.get("op").and_then(Json::as_str).unwrap_or("");
    match op {
        "http_hooks" => http_hooks(ctx, spec),
        "ability_hooks" => ability_hooks(ctx),
        other => Err(format!("unknown http_ability_hooks op: {other}")),
    }
}

fn http_hooks(ctx: &mut Ctx, spec: &Json) -> Result<Json, String> {
    use wprs_http_client as hc;
    let url = spec.get("url").and_then(Json::as_str).unwrap_or("");

    // 1. Default arg filters + http_request_args + pre_http_request (short-circuit)
    let seen_args: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sa = Arc::clone(&seen_args);
    ctx.hooks.add(
        "http_request_timeout",
        "t_to",
        10,
        hook_cb(|_, _| Value::Int(12), 2),
    );
    ctx.hooks.add(
        "http_request_redirection_count",
        "t_rc",
        10,
        hook_cb(|_, _| Value::Int(3), 2),
    );
    ctx.hooks.add(
        "http_request_version",
        "t_ver",
        10,
        hook_cb(|_, _| Value::String(b"1.1".to_vec()), 2),
    );
    ctx.hooks.add(
        "http_headers_useragent",
        "t_ua",
        10,
        hook_cb(|_, _| Value::String(b"WprsProbe/1.0".to_vec()), 2),
    );
    ctx.hooks.add(
        "http_request_reject_unsafe_urls",
        "t_ru",
        10,
        hook_cb(|_, _| Value::Bool(true), 2),
    );
    ctx.hooks.add(
        "http_request_args",
        "t_args",
        10,
        hook_cb(
            move |_, a| {
                if let Some(Value::Array(arr)) = a.first() {
                    let g = |k: &[u8]| {
                        arr.get(&Key::from_bytes(k.to_vec()))
                            .map(s)
                            .unwrap_or_default()
                    };
                    sa.lock().unwrap().push(format!(
                        "{}|{}|{}|{}|{}",
                        g(b"timeout"),
                        g(b"redirection"),
                        g(b"httpversion"),
                        g(b"user-agent"),
                        arr.get(&Key::from_bytes(b"reject_unsafe_urls".to_vec()))
                            .is_some_and(Value::to_bool)
                    ));
                }
                a.first().cloned().unwrap_or(Value::Null)
            },
            2,
        ),
    );
    ctx.hooks.add(
        "pre_http_request",
        "t_pre",
        10,
        hook_cb(
            |_, _| {
                let mut status = PhpArray::new();
                status.insert(Key::from_bytes(b"code".to_vec()), Value::Int(201));
                status.insert(
                    Key::from_bytes(b"message".to_vec()),
                    Value::String(b"Short".to_vec()),
                );
                let mut r = PhpArray::new();
                r.insert(
                    Key::from_bytes(b"headers".to_vec()),
                    Value::Array(PhpArray::new()),
                );
                r.insert(
                    Key::from_bytes(b"body".to_vec()),
                    Value::String(b"pre-body".to_vec()),
                );
                r.insert(Key::from_bytes(b"response".to_vec()), Value::Array(status));
                r.insert(
                    Key::from_bytes(b"cookies".to_vec()),
                    Value::Array(PhpArray::new()),
                );
                Value::Array(r)
            },
            3,
        ),
    );
    let pre_res =
        hc::wp_remote_get(ctx, url, hc::RequestArgs::default()).map_err(|e| e.to_string())?;
    for (h, id) in [
        ("http_request_timeout", "t_to"),
        ("http_request_redirection_count", "t_rc"),
        ("http_request_version", "t_ver"),
        ("http_headers_useragent", "t_ua"),
        ("http_request_reject_unsafe_urls", "t_ru"),
        ("http_request_args", "t_args"),
        ("pre_http_request", "t_pre"),
    ] {
        ctx.hooks.remove(h, id, 10);
    }

    // 2. Real loopback HTTP request -> https_ssl_verify, http_api_debug, http_response
    let ssl_seen: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
    let ssl_c = Arc::clone(&ssl_seen);
    ctx.hooks.add(
        "https_ssl_verify",
        "t_ssl",
        10,
        hook_cb(
            move |_, a| {
                ssl_c
                    .lock()
                    .unwrap()
                    .push(a.first().is_some_and(Value::to_bool));
                Value::Bool(false)
            },
            2,
        ),
    );
    let debug_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let dbg_c = Arc::clone(&debug_seen);
    ctx.hooks.add(
        "http_api_debug",
        "t_dbg",
        10,
        hook_cb(
            move |_, a| {
                dbg_c
                    .lock()
                    .unwrap()
                    .push(s(a.get(1).unwrap_or(&Value::Null)));
                Value::Null
            },
            5,
        ),
    );
    ctx.hooks.add(
        "http_response",
        "t_resp",
        10,
        hook_cb(
            |_, a| {
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                let mut body = arr
                    .get(&Key::from_bytes(b"body".to_vec()))
                    .map(s)
                    .unwrap_or_default();
                body.push_str(":filtered");
                arr.insert(
                    Key::from_bytes(b"body".to_vec()),
                    Value::String(body.into_bytes()),
                );
                Value::Array(arr)
            },
            3,
        ),
    );
    let live_res =
        hc::wp_remote_get(ctx, url, hc::RequestArgs::default()).map_err(|e| e.to_string())?;
    ctx.hooks.remove("https_ssl_verify", "t_ssl", 10);
    ctx.hooks.remove("http_api_debug", "t_dbg", 10);
    ctx.hooks.remove("http_response", "t_resp", 10);

    // 3. block_local_requests (when WP_HTTP_BLOCK_EXTERNAL is true)
    let orig_block = ctx.block_external_http;
    ctx.block_external_http = true;
    let blr_seen: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
    let blr_c = Arc::clone(&blr_seen);
    ctx.hooks.add(
        "block_local_requests",
        "t_blr",
        10,
        hook_cb(
            move |_, a| {
                blr_c
                    .lock()
                    .unwrap()
                    .push(a.first().is_some_and(Value::to_bool));
                Value::Bool(true)
            },
            1,
        ),
    );
    let local_blocked = hc::block_request(ctx, "http://localhost/test");
    ctx.hooks.remove("block_local_requests", "t_blr", 10);
    ctx.block_external_http = orig_block;

    // 4. http_api_transports via _get_first_available_transport
    let tr_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let tr_c = Arc::clone(&tr_seen);
    ctx.hooks.add(
        "http_api_transports",
        "t_tr",
        10,
        hook_cb(
            move |_, a| {
                if let Some(Value::Array(arr)) = a.first() {
                    for (_, v) in arr.iter() {
                        tr_c.lock().unwrap().push(s(v));
                    }
                }
                let mut empty = PhpArray::new();
                empty.insert(Key::Int(0), Value::String(b"streams".to_vec()));
                Value::Array(empty)
            },
            3,
        ),
    );
    let transport = hc::get_first_available_transport(ctx, &PhpArray::new(), Some(url));
    ctx.hooks.remove("http_api_transports", "t_tr", 10);

    Ok(json!({
        "seen_args": *seen_args.lock().unwrap(),
        "pre_code": pre_res.response.code,
        "pre_body": String::from_utf8_lossy(&pre_res.body),
        "live_code": live_res.response.code,
        "live_body": String::from_utf8_lossy(&live_res.body),
        "ssl_seen": *ssl_seen.lock().unwrap(),
        "debug_seen": *debug_seen.lock().unwrap(),
        "local_blocked": [local_blocked, *blr_seen.lock().unwrap()],
        "transports": [transport, *tr_seen.lock().unwrap()],
    }))
}

fn ability_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use wprs_rest::abilities_controllers::{RestAbilitySpec, default_ability_execute};

    let mut in_schema = PhpArray::new();
    in_schema.insert(
        Key::from_bytes(b"type".to_vec()),
        Value::String(b"string".to_vec()),
    );
    in_schema.insert(
        Key::from_bytes(b"default".to_vec()),
        Value::String(b"def-in".to_vec()),
    );
    let mut out_schema = PhpArray::new();
    out_schema.insert(
        Key::from_bytes(b"type".to_vec()),
        Value::String(b"string".to_vec()),
    );
    let mut raw_meta = PhpArray::new();
    raw_meta.insert(Key::from_bytes(b"show_in_rest".to_vec()), Value::Bool(true));
    raw_meta.insert(
        Key::from_bytes(b"custom_tag".to_vec()),
        Value::String(b"v1".to_vec()),
    );

    let ability = RestAbilitySpec::with_default_meta(
        "test/echo".to_string(),
        "Test Echo".to_string(),
        "Echoes input".to_string(),
        "site".to_string(),
        in_schema,
        out_schema,
        raw_meta,
    );

    let getters = json!({
        "name": ability.get_name(),
        "label": ability.get_label(),
        "description": ability.get_description(),
        "category": ability.get_category(),
        "meta_tag": s(&ability.get_meta_item("custom_tag")),
        "show_in_rest": ability.get_meta_item("show_in_rest").to_bool(),
        "has_in_schema": ability.get_input_schema().iter().next().is_some(),
        "has_out_schema": ability.get_output_schema().iter().next().is_some(),
    });

    // Run 1: Full execute() pipeline firing all 9 hooks
    let trace: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let push = |label: &'static str| {
        let t = Arc::clone(&trace);
        move |suffix: String| t.lock().unwrap().push(format!("{label}:{suffix}"))
    };

    let p_inv = push("invoked");
    ctx.hooks.add(
        "wp_ability_invoked",
        "ab_inv",
        10,
        hook_cb(
            move |_, a| {
                p_inv(s(a.first().unwrap_or(&Value::Null)));
                Value::Null
            },
            3,
        ),
    );
    let p_pre = push("pre");
    ctx.hooks.add(
        "wp_pre_execute_ability",
        "ab_pre",
        10,
        hook_cb(
            move |_, a| {
                p_pre(s(a.get(1).unwrap_or(&Value::Null)));
                a.first().cloned().unwrap_or(Value::Null)
            },
            4,
        ),
    );
    let p_norm = push("norm");
    ctx.hooks.add(
        "wp_ability_normalize_input",
        "ab_norm",
        10,
        hook_cb(
            move |_, a| {
                let v = s(a.first().unwrap_or(&Value::Null));
                p_norm(v.clone());
                Value::String(format!("{v}+n").into_bytes())
            },
            3,
        ),
    );
    let p_vin = push("vin");
    ctx.hooks.add(
        "wp_ability_validate_input",
        "ab_vin",
        10,
        hook_cb(
            move |_, a| {
                p_vin(s(a.get(1).unwrap_or(&Value::Null)));
                a.first().cloned().unwrap_or(Value::Bool(true))
            },
            3,
        ),
    );
    let p_perm = push("perm");
    ctx.hooks.add(
        "wp_ability_permission_result",
        "ab_perm",
        10,
        hook_cb(
            move |_, a| {
                p_perm(if a.first().is_some_and(Value::to_bool) {
                    "true".into()
                } else {
                    "false".into()
                });
                Value::Bool(true)
            },
            4,
        ),
    );
    let p_bef = push("before");
    ctx.hooks.add(
        "wp_before_execute_ability",
        "ab_bef",
        10,
        hook_cb(
            move |_, a| {
                p_bef(s(a.get(1).unwrap_or(&Value::Null)));
                Value::Null
            },
            3,
        ),
    );
    let p_res = push("result");
    ctx.hooks.add(
        "wp_ability_execute_result",
        "ab_res",
        10,
        hook_cb(
            move |_, a| {
                let v = s(a.first().unwrap_or(&Value::Null));
                p_res(v.clone());
                Value::String(format!("{v}+f").into_bytes())
            },
            4,
        ),
    );
    let p_vout = push("vout");
    ctx.hooks.add(
        "wp_ability_validate_output",
        "ab_vout",
        10,
        hook_cb(
            move |_, a| {
                p_vout(s(a.get(1).unwrap_or(&Value::Null)));
                a.first().cloned().unwrap_or(Value::Bool(true))
            },
            3,
        ),
    );
    let p_aft = push("after");
    ctx.hooks.add(
        "wp_after_execute_ability",
        "ab_aft",
        10,
        hook_cb(
            move |_, a| {
                p_aft(s(a.get(2).unwrap_or(&Value::Null)));
                Value::Null
            },
            4,
        ),
    );

    let full_res = default_ability_execute(
        ctx,
        &ability,
        Value::Null,
        |_| Value::Bool(true),
        |input| Value::String(format!("exec({})", s(input)).into_bytes()),
    );

    for (h, id) in [
        ("wp_ability_invoked", "ab_inv"),
        ("wp_pre_execute_ability", "ab_pre"),
        ("wp_ability_normalize_input", "ab_norm"),
        ("wp_ability_validate_input", "ab_vin"),
        ("wp_ability_permission_result", "ab_perm"),
        ("wp_before_execute_ability", "ab_bef"),
        ("wp_ability_execute_result", "ab_res"),
        ("wp_ability_validate_output", "ab_vout"),
        ("wp_after_execute_ability", "ab_aft"),
    ] {
        ctx.hooks.remove(h, id, 10);
    }

    // Run 2: wp_pre_execute_ability short-circuit
    ctx.hooks.add(
        "wp_pre_execute_ability",
        "ab_sc",
        10,
        hook_cb(|_, _| Value::String(b"short-circuited".to_vec()), 4),
    );
    let sc_res = default_ability_execute(
        ctx,
        &ability,
        Value::String(b"hi".to_vec()),
        |_| Value::Bool(false),
        |_| Value::String(b"never".to_vec()),
    );
    ctx.hooks.remove("wp_pre_execute_ability", "ab_sc", 10);

    // Run 3: wp_ability_validate_output returning false -> WP_Error(ability_invalid_output)
    ctx.hooks.add(
        "wp_ability_validate_output",
        "ab_bad_out",
        10,
        hook_cb(|_, _| Value::Bool(false), 3),
    );
    let bad_out = default_ability_execute(
        ctx,
        &ability,
        Value::String(b"hi".to_vec()),
        |_| Value::Bool(true),
        |_| Value::String(b"ok".to_vec()),
    );
    ctx.hooks
        .remove("wp_ability_validate_output", "ab_bad_out", 10);
    let bad_out_code = match &bad_out {
        Value::Object { class, properties } if class == "WP_Error" => properties
            .get(&Key::from_bytes(b"code".to_vec()))
            .map(s)
            .unwrap_or_default(),
        _ => String::new(),
    };

    Ok(json!({
        "getters": getters,
        "full_res": s(&full_res),
        "trace": *trace.lock().unwrap(),
        "sc_res": s(&sc_res),
        "bad_out_code": bad_out_code,
    }))
}
