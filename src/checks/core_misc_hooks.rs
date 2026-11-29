//! Differential probes for 52 core `wp-includes/` hooks across HTTP transports,
//! theme JSON, block subsystem, speculative loading, error/fatal handlers,
//! HTTPS detection/migration, abilities/connectors, admin bar, script modules,
//! transients, vars, robots, fonts, and JSON schema.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::core_misc_hooks as cmh;
use wprs_http_client::{WpHttpCookie, WpHttpProxy, http_hooks as hh};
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

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "http_transport_and_cache_hooks" => http_transport_and_cache_hooks(ctx),
        "theme_blocks_speculation_hooks" => theme_blocks_speculation_hooks(ctx),
        "core_runtime_misc_hooks" => core_runtime_misc_hooks(ctx),
        other => Err(format!("unknown core_misc_hooks op: {other}")),
    }
}

fn http_transport_and_cache_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let hooks: &[(&str, i64)] = &[
        ("use_curl_transport", 2),
        ("use_streams_transport", 2),
        ("https_local_ssl_verify", 2),
        ("https_ssl_verify", 2),
        ("http_api_curl", 3),
        ("wp_http_cookie_value", 2),
        ("wp_http_accept_encoding", 3),
        ("pre_http_send_through_proxy", 4),
        ("wp_feed_cache_transient_lifetime", 2),
    ];
    for &(hook, nargs) in hooks {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "htc_h",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    match hook {
                        "wp_http_cookie_value" => {
                            let v = a.first().map(s).unwrap_or_default();
                            text(&format!("{v}_filt"))
                        }
                        "pre_http_send_through_proxy" => Value::Bool(false),
                        "wp_feed_cache_transient_lifetime" => Value::Int(1800),
                        _ => a.first().cloned().unwrap_or(Value::Null),
                    }
                },
                nargs,
            ),
        );
    }

    let empty = PhpArray::new();
    let curl_ok = hh::use_curl_transport(ctx, &empty);
    let streams_ok = hh::use_streams_transport(ctx, &empty);
    let ssl_local = hh::filter_https_ssl_verify(ctx, true, true, "https://127.0.0.1:1/");
    let ssl_ext = hh::filter_https_ssl_verify(ctx, false, true, "https://127.0.0.1:1/");
    hh::dispatch_http_api_curl(ctx, Value::Null, &empty, "https://127.0.0.1:1/");

    let cookie = WpHttpCookie {
        name: "sid".to_owned(),
        value: "abc".to_owned(),
        expires: None,
        path: None,
        domain: None,
        port: None,
        host_only: true,
        secure: false,
        http_only: false,
    };
    let cookie_hdr = cookie.get_header_value_filtered(ctx);
    let encodings = hh::wp_http_accept_encoding(ctx, "https://example.com/", &empty);
    let proxy = WpHttpProxy::new(ctx);
    let send_proxy = proxy.send_through_proxy(ctx, "https://example.com/");
    let lifetime = hh::wp_feed_cache_transient_lifetime(ctx, 43200, "test");

    for &(hook, _) in hooks {
        ctx.hooks.remove(hook, "htc_h", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "curl_ok": curl_ok,
        "streams_ok": streams_ok,
        "ssl_local": ssl_local,
        "ssl_ext": ssl_ext,
        "cookie_hdr": cookie_hdr,
        "has_encodings": !encodings.is_empty(),
        "send_proxy": send_proxy,
        "lifetime": lifetime,
        "fired": uniq,
    }))
}

fn theme_blocks_speculation_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let hooks: &[(&str, i64)] = &[
        ("wp_theme_json_data_default", 1),
        ("wp_theme_json_data_blocks", 1),
        ("wp_theme_json_data_theme", 1),
        ("wp_theme_json_data_user", 1),
        ("wp_theme_json_get_style_nodes", 1),
        ("theme_file_path", 2),
        ("register_block_type_args", 2),
        ("get_block_type_variations", 2),
        ("get_block_type_uses_context", 2),
        ("block_bindings_source_value", 5),
        ("block_bindings_supported_attributes", 2),
        ("wp_allowed_block_metadata_collection_roots", 1),
        ("should_load_remote_block_patterns", 1),
        ("block_default_classname", 2),
        ("wp_speculation_rules_configuration", 1),
        ("wp_speculation_rules_href_exclude_paths", 2),
        ("wp_load_speculation_rules", 1),
    ];

    for &(hook, nargs) in hooks {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "tbs_h",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    match hook {
                        "block_bindings_source_value" => text("val_filt"),
                        "should_load_remote_block_patterns" => Value::Bool(false),
                        "block_default_classname" => {
                            let c = a.first().map(s).unwrap_or_default();
                            text(&format!("{c}-custom"))
                        }
                        "wp_speculation_rules_href_exclude_paths" => {
                            let mut arr = match a.first() {
                                Some(Value::Array(arr)) => arr.clone(),
                                _ => PhpArray::new(),
                            };
                            let idx = arr.iter().count() as i64;
                            arr.insert(Key::Int(idx), text("/private/*"));
                            Value::Array(arr)
                        }
                        _ => a.first().cloned().unwrap_or(Value::Null),
                    }
                },
                nargs,
            ),
        );
    }

    let _ = cmh::theme_json_and_global_styles_hooks(
        ctx,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        PhpArray::new(),
        "theme.json",
    );
    let (binding_val, load_remote, cls) = cmh::block_subsystem_hooks(
        ctx,
        "core/paragraph",
        PhpArray::new(),
        "wprs/src",
        "wp-block-paragraph",
    );
    let (_, excludes) = cmh::speculative_loading_hooks(ctx, "prefetch");

    for &(hook, _) in hooks {
        ctx.hooks.remove(hook, "tbs_h", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "binding_val": binding_val,
        "load_remote": load_remote,
        "cls": cls,
        "has_private_excl": excludes.iter().any(|p| p == "/private/*"),
        "fired": uniq,
    }))
}

fn core_runtime_misc_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let hooks: &[(&str, i64)] = &[
        ("wp_error_added", 4),
        ("setted_transient", 3),
        ("setted_site_transient", 3),
        ("use_google_chrome_frame", 1),
        ("wp_is_mobile", 1),
        ("wp_robots", 1),
        ("font_dir", 1),
        ("wp_json_schema_allowed_keywords", 2),
        ("admin_bar_init", 0),
        ("add_admin_bar_menus", 0),
        ("script_module_loader_src", 2),
        ("wp_fatal_error_handler_enabled", 1),
        ("wp_should_handle_php_error", 2),
        ("wp_php_error_message", 2),
        ("wp_php_error_args", 2),
        ("site_url", 4),
        ("pre_wp_get_https_detection_errors", 1),
        ("wp_should_replace_insecure_home_url", 1),
        ("wp_abilities_api_init", 1),
        ("wp_register_ability_args", 2),
        ("wp_get_abilities_item_include", 3),
        ("wp_get_abilities_result", 2),
        ("wp_connectors_init", 1),
    ];

    for &(hook, nargs) in hooks {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "crm_h",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    match hook {
                        "wp_is_mobile" => Value::Bool(true),
                        "wp_robots" => {
                            let mut arr = match a.first() {
                                Some(Value::Array(arr)) => arr.clone(),
                                _ => PhpArray::new(),
                            };
                            arr.insert(Key::from_bytes(b"nofollow".to_vec()), Value::Bool(true));
                            Value::Array(arr)
                        }
                        "wp_json_schema_allowed_keywords" => {
                            let mut arr = match a.first() {
                                Some(Value::Array(arr)) => arr.clone(),
                                _ => PhpArray::new(),
                            };
                            let idx = arr.iter().count() as i64;
                            arr.insert(Key::Int(idx), text("x-wprs"));
                            Value::Array(arr)
                        }
                        "script_module_loader_src" => {
                            let u = a.first().map(s).unwrap_or_default();
                            text(&format!("{u}?m=1"))
                        }
                        "wp_php_error_message" => text("Custom fatal msg"),
                        "wp_php_error_args" => {
                            let mut arr = match a.first() {
                                Some(Value::Array(arr)) => arr.clone(),
                                _ => PhpArray::new(),
                            };
                            arr.insert(Key::from_bytes(b"response".to_vec()), Value::Int(503));
                            Value::Array(arr)
                        }
                        "pre_wp_get_https_detection_errors" => Value::Int(1),
                        "wp_should_replace_insecure_home_url" => Value::Bool(true),
                        _ => a.first().cloned().unwrap_or(Value::Null),
                    }
                },
                nargs,
            ),
        );
    }

    cmh::wp_error_added_action(ctx, "c", "m", Value::Null, Value::Null);
    cmh::setted_transient_actions(ctx, "wprs_tmp_tr", text("1"), 60);
    let (_, is_mob) = cmh::vars_php_hooks(ctx, false, false);
    let robots = cmh::wp_robots_filter(ctx, PhpArray::new());
    let has_nofollow = robots.get_bytes(b"nofollow").is_some_and(Value::to_bool);
    let _ = cmh::font_dir_filter(ctx, PhpArray::new());
    let kw = cmh::wp_json_schema_allowed_keywords(ctx, "rest-api");
    cmh::admin_bar_class_hooks(ctx);
    let sm_src = cmh::script_module_loader_src(ctx, "https://example.com/m.js", "@wprs/mod");
    let (fh_enabled, _, fh_msg, fh_status) = cmh::fatal_error_handler_hooks(ctx, PhpArray::new());
    let (_, had_pre_https, replace_home) =
        cmh::https_detection_migration_hooks(ctx, "http://127.0.0.1");
    let _ = cmh::abilities_and_connectors_hooks(ctx, "wprs/test-ability");

    for &(hook, _) in hooks {
        ctx.hooks.remove(hook, "crm_h", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "is_mob": is_mob,
        "has_nofollow": has_nofollow,
        "has_x_wprs": kw.iter().any(|k| k == "x-wprs"),
        "sm_src_tagged": sm_src.contains("?m=1"),
        "fh_enabled": fh_enabled,
        "fh_msg": fh_msg,
        "fh_status": fh_status,
        "had_pre_https": had_pre_https,
        "replace_home": replace_home,
        "fired": uniq,
    }))
}
