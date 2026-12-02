//! Differential checks for core `wp-includes` classes (Batch 6 — 77 symbols):
//! - `PasswordHash` (10)
//! - `WP_Error` (14)
//! - `WP_Hook` ArrayAccess + Iterator + `build_preinitialized_hooks` (10)
//! - `WP_Object_Cache` magic + utility methods (8)
//! - `WP_Http` remaining helpers (6)
//! - `WP_URL_Pattern_Prefixer` (`__construct`, `escape_pattern_string`) (2)
//! - `WP_Ability` (`__sleep`, `__wakeup`, `invoke_callback`) (3)
//! - `WP_Plugin_Dependencies` (24)

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use wprs_auth::class_phpass::PasswordHash;
use wprs_hooks::HookContext;
use wprs_hooks::class_wp_error::WpErrorObj;
use wprs_hooks::class_wp_hook_compat::{HookEntry, WpHookCompat};
use wprs_hooks::class_wp_object_cache_compat::WpObjectCacheCompat;
use wprs_hooks::class_wp_plugin_dependencies::{PluginHeader, WpPluginDependencies};
use wprs_hooks::class_wp_url_pattern_prefixer::WpUrlPatternPrefixer;
use wprs_http_client::RequestArgs;
use wprs_http_client::class_wp_http_compat::WpHttpCompat;
use wprs_php::Value;
use wprs_rest::class_wp_ability_compat::WpAbilityCompat;

fn hook_cb<F>(f: F, accepted_args: i64) -> wprs_hooks::Callback<Ctx>
where
    F: Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
{
    wprs_hooks::Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().and_then(Json::as_object);
    let op = sc
        .and_then(|o| o.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "phpass_error_hook_cache" => run_phpass_error_hook_cache(ctx),
        "http_prefixer_ability" => run_http_prefixer_ability(ctx),
        "plugin_dependencies" => run_plugin_dependencies(ctx),
        _ => Err(format!("unknown core_classes_batch6 op: {op}")),
    }
}

fn run_phpass_error_hook_cache(ctx: &mut Ctx) -> Result<Json, String> {
    // 1. PasswordHash (all 9 methods)
    let mut ph = PasswordHash::password_hash(8, true);
    let clamped = PasswordHash::new(2, true).iteration_count_log2;
    let rand_len = ph.get_random_bytes(16).len();
    let enc = ph.encode64(b"abcdef", 6);
    let salt_priv = ph.gensalt_private(b"123456");
    let salt_bf = ph.gensalt_blowfish(b"0123456789abcdef");
    let crypted = ph.crypt_private(b"secret123", &salt_priv);
    let bad_crypt = ph.crypt_private(b"secret123", "*0bad");
    let hashed = ph.hash_password(b"my-pass-42");
    let check_ok = ph.check_password(b"my-pass-42", &hashed);
    let check_bad = ph.check_password(b"wrong-pass", &hashed);
    let long_pw = vec![b'a'; 4097];
    let long_hash = ph.hash_password(&long_pw);
    let long_check = ph.check_password(&long_pw, &hashed);

    // 2. WP_Error (all 14 methods)
    let added_events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let ae = added_events.clone();
    ctx.hooks().add(
        "wp_error_added",
        "wprs_b6_err",
        20,
        hook_cb(
            move |_ctx, a| {
                let code = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                ae.lock().unwrap().push(code);
                Value::Null
            },
            4,
        ),
    );
    let empty_err = WpErrorObj::new(ctx, "", "", Value::String(Vec::new()));
    let mut err = WpErrorObj::new(ctx, "e1", "First msg", Value::Int(100));
    err.add(ctx, "e1", "Second msg", Value::Int(200));
    err.add(ctx, "e2", "Other msg", Value::String(Vec::new()));
    err.add_data(Value::Int(300), "");
    let err_codes = err.get_error_codes();
    let err_first_code = err.get_error_code();
    let err_all_msgs = err.get_error_messages("");
    let err_e1_msgs = err.get_error_messages("e1");
    let err_first_msg = err.get_error_message("");
    let err_e2_msg = err.get_error_message("e2");
    let err_data_latest = err.get_error_data("e1").map(|v| v.to_int());
    let err_all_data: Vec<i64> = err
        .get_all_error_data("e1")
        .into_iter()
        .map(|v| v.to_int())
        .collect();

    let mut dst = WpErrorObj::new(ctx, "", "", Value::String(Vec::new()));
    err.export_to(ctx, &mut dst);
    let mut merged = WpErrorObj::new(ctx, "e0", "Zero", Value::String(Vec::new()));
    merged.merge_from(ctx, &dst);
    merged.remove("e1");
    let merged_codes = merged.get_error_codes();
    let merged_has = merged.has_errors();
    ctx.hooks().remove("wp_error_added", "wprs_b6_err", 20);

    // 3. WP_Hook (10 remaining methods)
    let mut pre = BTreeMap::new();
    let mut prios = BTreeMap::new();
    prios.insert(
        10,
        vec![HookEntry {
            function: "strlen".into(),
            accepted_args: 1,
        }],
    );
    prios.insert(
        20,
        vec![HookEntry {
            function: "trim".into(),
            accepted_args: 1,
        }],
    );
    pre.insert("sample_hook".to_string(), prios);
    let mut hooks_map = WpHookCompat::build_preinitialized_hooks(pre);
    let hook = hooks_map.get_mut("sample_hook").unwrap();
    let aa_ex10 = hook.offset_exists(10);
    let aa_ex99 = hook.offset_exists(99);
    let aa_get10 = hook.offset_get(10).map(|s| s.len());
    hook.offset_set(
        Some(30),
        vec![HookEntry {
            function: "strtolower".into(),
            accepted_args: 1,
        }],
    );
    hook.offset_unset(20);
    hook.rewind();
    let mut iter_keys = Vec::new();
    let mut iter_lens = Vec::new();
    while hook.valid() {
        if let Some(k) = hook.key() {
            iter_keys.push(k);
        }
        if let Some(c) = hook.current() {
            iter_lens.push(c.len());
        }
        hook.next_item();
    }

    // 4. WP_Object_Cache (8 remaining methods)
    let dep_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let diw_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let d1 = dep_calls.clone();
    let d2 = diw_calls.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b6_dep",
        20,
        hook_cb(
            move |_ctx, a| {
                d1.lock().unwrap().push(
                    a.first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default(),
                );
                Value::Null
            },
            3,
        ),
    );
    ctx.hooks().add(
        "doing_it_wrong_run",
        "wprs_b6_diw",
        20,
        hook_cb(
            move |_ctx, a| {
                d2.lock().unwrap().push(
                    a.first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default(),
                );
                Value::Null
            },
            3,
        ),
    );

    let mut oc = WpObjectCacheCompat::new();
    oc.magic_set("blog_prefix", Value::String(b"2:".to_vec()));
    let mg_bp =
        String::from_utf8_lossy(&oc.magic_get("blog_prefix").to_string_bytes()).into_owned();
    let mi_bp = oc.magic_isset("blog_prefix");
    oc.magic_set("custom_prop", Value::Int(7));
    let mi_cp_before = oc.magic_isset("custom_prop");
    oc.magic_unset("custom_prop");
    let mi_cp_after = oc.magic_isset("custom_prop");

    let vk_int = oc.is_valid_key(ctx, &Value::Int(5), "set");
    let vk_str = oc.is_valid_key(ctx, &Value::String(b"ok".to_vec()), "set");
    let vk_empty = oc.is_valid_key(ctx, &Value::String(b"   ".to_vec()), "set");
    let vk_bool = oc.is_valid_key(ctx, &Value::Bool(false), "set");

    oc.add_global_groups(&["global_g"]);
    oc.set("k1", Value::String(b"hello".to_vec()), "local_g");
    oc.set("k2", Value::String(b"world".to_vec()), "global_g");
    let ex_before = [oc._exists("k1", "local_g"), oc._exists("k2", "global_g")];
    oc.cache_hits = 3;
    oc.cache_misses = 1;
    let stats_html = oc.stats();
    oc.reset(ctx);
    let ex_after = [oc._exists("k1", "local_g"), oc._exists("k2", "global_g")];

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b6_dep", 20);
    ctx.hooks().remove("doing_it_wrong_run", "wprs_b6_diw", 20);

    Ok(json!({
        "phpass": [clamped, rand_len, enc, salt_priv, salt_bf, crypted, bad_crypt, hashed.len(), check_ok, check_bad, long_hash, long_check],
        "wp_error": {
            "empty_has": empty_err.has_errors(),
            "codes": err_codes,
            "first_code": err_first_code,
            "all_msgs": err_all_msgs,
            "e1_msgs": err_e1_msgs,
            "first_msg": err_first_msg,
            "e2_msg": err_e2_msg,
            "latest_data": err_data_latest,
            "all_data": err_all_data,
            "merged_codes": merged_codes,
            "merged_has": merged_has,
            "added_count": added_events.lock().unwrap().len(),
        },
        "wp_hook": [aa_ex10, aa_ex99, aa_get10, iter_keys, iter_lens],
        "oc": {
            "magic": [mg_bp, mi_bp, mi_cp_before, mi_cp_after],
            "valid_keys": [vk_int, vk_str, vk_empty, vk_bool],
            "exists": [ex_before, ex_after],
            "stats": stats_html,
            "dep": *dep_calls.lock().unwrap(),
            "diw": *diw_calls.lock().unwrap(),
        }
    }))
}

fn run_http_prefixer_ability(ctx: &mut Ctx) -> Result<Json, String> {
    let dep_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let d1 = dep_calls.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b6_hdep",
        20,
        hook_cb(
            move |_ctx, a| {
                d1.lock().unwrap().push(
                    a.first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default(),
                );
                Value::Null
            },
            3,
        ),
    );

    // 1. WP_Http remaining 6 methods
    let (raw_h, raw_b) = WpHttpCompat::process_response(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nX-Dup: a\r\nX-Dup: b\r\nSet-Cookie: sid=xyz; path=/\r\n\r\nHello Body",
    );
    let ph = WpHttpCompat::process_headers(&raw_h, "http://example.com/");
    let chunked = WpHttpCompat::chunk_transfer_decode("5\r\nHello\r\n6\r\n World\r\n0\r\n\r\n");
    let not_chunked = WpHttpCompat::chunk_transfer_decode("plain text");
    let mut m302 = "POST".to_string();
    WpHttpCompat::browser_redirect_compatibility(302, &mut m302);
    let mut m307 = "POST".to_string();
    WpHttpCompat::browser_redirect_compatibility(307, &mut m307);
    let parsed_url = WpHttpCompat::parse_url(ctx, "https://example.com:8443/a/b?x=1#top");
    let parsed_host = parsed_url
        .as_ref()
        .and_then(|a| a.get_bytes(b"host"))
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
    let parsed_port = parsed_url
        .as_ref()
        .and_then(|a| a.get_bytes(b"port"))
        .map(Value::to_int);

    // _dispatch_request with both transports disabled -> WP_Error('http_failure')
    ctx.hooks().add(
        "use_curl_transport",
        "wprs_b6_nc",
        20,
        hook_cb(|_ctx, _a| Value::Bool(false), 2),
    );
    ctx.hooks().add(
        "use_streams_transport",
        "wprs_b6_ns",
        20,
        hook_cb(|_ctx, _a| Value::Bool(false), 2),
    );
    let dispatch_err =
        WpHttpCompat::dispatch_request(ctx, "http://example.com/", RequestArgs::default())
            .err()
            .map(|e| e.code);
    ctx.hooks().remove("use_curl_transport", "wprs_b6_nc", 20);
    ctx.hooks()
        .remove("use_streams_transport", "wprs_b6_ns", 20);

    // 2. WP_URL_Pattern_Prefixer
    let escaped = WpUrlPatternPrefixer::escape_pattern_string("/blog+1/*?a:b{c}(d)\\");
    let mut ctxs = BTreeMap::new();
    ctxs.insert("home".into(), "/sub:1".into());
    ctxs.insert("site".into(), "/wp".into());
    let prefixer = WpUrlPatternPrefixer::new(ctxs);
    let p_home = prefixer.prefix_path_pattern(ctx, "/posts/*", "home");
    let p_site = prefixer.prefix_path_pattern(ctx, "/wp/admin/*", "site");

    // 3. WP_Ability (__sleep, __wakeup, invoke_callback)
    let ab_no_schema = WpAbilityCompat::new("demo/no-schema", false);
    let ab_with_schema = WpAbilityCompat::new("demo/with-schema", true);
    let sleep_err = ab_no_schema.sleep().err();
    let wakeup_err = ab_no_schema.wakeup().err();
    let cb_no_input = ab_no_schema
        .invoke_callback(|arg| Ok(json!(arg.is_none())), json!({"x": 1}))
        .ok();
    let cb_with_input = ab_with_schema
        .invoke_callback(|arg| Ok(arg.unwrap_or(Json::Null)), json!({"x": 42}))
        .ok();
    let cb_exc = ab_with_schema
        .invoke_callback(|_| Err("boom <bad>".into()), json!(null))
        .err()
        .map(|e| json!([e.code, e.message]));

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b6_hdep", 20);

    Ok(json!({
        "http": {
            "body": raw_b,
            "code": ph.code,
            "message": ph.message,
            "ct": ph.headers.get("content-type"),
            "dup": ph.headers.get("x-dup"),
            "cookies": ph.cookies.len(),
            "chunked": [chunked, not_chunked],
            "redir": [m302, m307],
            "parsed": [parsed_host, parsed_port],
            "dispatch_err": dispatch_err,
            "dep": *dep_calls.lock().unwrap(),
        },
        "prefixer": [escaped, p_home, p_site],
        "ability": [sleep_err, wakeup_err, cb_no_input, cb_with_input, cb_exc],
    }))
}

fn run_plugin_dependencies(ctx: &mut Ctx) -> Result<Json, String> {
    let mut plugins = BTreeMap::new();
    plugins.insert(
        "base/base.php".to_string(),
        PluginHeader {
            name: "Base Plugin".into(),
            requires_plugins: String::new(),
        },
    );
    plugins.insert(
        "addon/addon.php".to_string(),
        PluginHeader {
            name: "Addon Plugin".into(),
            requires_plugins: "base, missing-dep, INVALID_SLUG!".into(),
        },
    );
    plugins.insert(
        "cycle-a/cycle-a.php".to_string(),
        PluginHeader {
            name: "Cycle A".into(),
            requires_plugins: "cycle-b".into(),
        },
    );
    plugins.insert(
        "cycle-b/cycle-b.php".to_string(),
        PluginHeader {
            name: "Cycle B".into(),
            requires_plugins: "cycle-a".into(),
        },
    );
    let mut active = BTreeSet::new();
    active.insert("base/base.php".to_string());
    active.insert("addon/addon.php".to_string());

    let mut pd = WpPluginDependencies::new(plugins, active);
    pd.initialize(ctx);

    let slugs_conv = [
        WpPluginDependencies::convert_to_slug("hello.php"),
        WpPluginDependencies::convert_to_slug("my-plugin/main.php"),
        WpPluginDependencies::convert_to_slug("single.php"),
    ];
    let sanitized = WpPluginDependencies::sanitize_dependency_slugs(
        ctx,
        " beta-2 , alpha , BAD_ONE , alpha , 123 ",
    );
    let has_checks = [
        pd.has_dependents("base/base.php"),
        pd.has_dependents("addon/addon.php"),
        pd.has_dependencies("addon/addon.php"),
        pd.has_dependencies("base/base.php"),
        pd.has_active_dependents("base/base.php"),
        pd.has_unmet_dependencies("addon/addon.php"),
        pd.has_unmet_dependencies("base/base.php"),
        pd.has_circular_dependency("cycle-a/cycle-a.php"),
        pd.has_circular_dependency("base/base.php"),
    ];
    let dependents_base = pd.get_dependents("base");
    let deps_addon = pd.get_dependencies("addon/addon.php");
    let dep_fp_addon = pd.get_dependent_filepath("addon");
    let dep_fp_base = pd.get_dependency_filepath("base");
    let dep_fp_missing = pd.get_dependency_filepath("missing-dep");
    let dependent_names = pd.get_dependent_names("base/base.php");
    let dependency_names = pd.get_dependency_names("addon/addon.php", false, "index.php");
    let api_non_admin = pd.get_dependency_data("base", false, "index.php").is_some();
    let dirnames_len = pd.get_plugin_dirnames().len();
    let circular_pairs = pd.get_circular_dependencies();
    let notice_unmet = pd.display_admin_notice_for_unmet_dependencies(
        "plugins",
        "http://127.0.0.1:8081/wp-admin/plugins.php",
    );
    let notice_circ = pd.display_admin_notice_for_circular_dependencies();
    let ajax_empty = pd.check_plugin_dependencies_during_ajax(ctx, "");
    let ajax_not_inst = pd.check_plugin_dependencies_during_ajax(ctx, "unknown-p");
    let ajax_no_deps = pd.check_plugin_dependencies_during_ajax(ctx, "base");
    let ajax_inactive = pd.check_plugin_dependencies_during_ajax(ctx, "addon");

    Ok(json!({
        "slugs_conv": slugs_conv,
        "sanitized": sanitized,
        "has_checks": has_checks,
        "dependents_base": dependents_base,
        "deps_addon": deps_addon,
        "fps": [dep_fp_addon, dep_fp_base, dep_fp_missing],
        "names": [dependent_names, dependency_names],
        "api_non_admin": api_non_admin,
        "dirnames_len": dirnames_len,
        "circular_len": circular_pairs.len(),
        "notices": [notice_unmet, notice_circ],
        "ajax": [
            [ajax_empty.success, ajax_empty.error_code],
            [ajax_not_inst.success, ajax_not_inst.error_code],
            [ajax_no_deps.success, ajax_no_deps.message],
            [ajax_inactive.success, ajax_inactive.error_code],
        ],
    }))
}
