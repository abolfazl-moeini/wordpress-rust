//! Differential checks for core `wp-includes` classes (Batch 5):
//! - `WP_Http_Curl` (4 methods), `WP_Http_Streams` (3 methods), `WP_HTTP_Fsockopen`
//! - `Requests` (2 methods), `WP_PHPMailer` (2 methods)
//! - `WP_AI_Client_Cache` (11), `WP_AI_Client_Discovery_Strategy` (1),
//!   `WP_AI_Client_Event_Dispatcher` (2), `WP_AI_Client_HTTP_Client` (7),
//!   `WP_AI_Client_Ability_Function_Resolver` (7), `WP_AI_Client_Prompt_Builder` (8).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use wprs_hooks::HookContext;
use wprs_http_client::RequestArgs;
use wprs_http_client::ai_client_wp::{
    AiFunctionCall, AiPsrRequest, AiRequestOptions, CacheTtl, WpAiClientAbilityFunctionResolver,
    WpAiClientCache, WpAiClientDiscoveryStrategy, WpAiClientEventDispatcher, WpAiClientHttpClient,
    WpAiClientPromptBuilder,
};
use wprs_http_client::class_requests::Requests;
use wprs_http_client::class_wp_http_curl::WpHttpCurl;
use wprs_http_client::class_wp_http_streams::{ParsedCertificate, WpHttpFsockopen, WpHttpStreams};
use wprs_mail::class_wp_phpmailer::WpPhpMailer;
use wprs_php::{Key, PhpArray, Value};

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
        "http_transports_requests_mailer" => run_http_transports_requests_mailer(ctx),
        "ai_client_adapters" => run_ai_client_adapters(ctx),
        "ai_client_resolver_and_builder" => run_ai_client_resolver_and_builder(ctx),
        _ => Err(format!("unknown core_classes_batch5 op: {op}")),
    }
}

fn run_http_transports_requests_mailer(ctx: &mut Ctx) -> Result<Json, String> {
    // 1. WP_Http_Curl
    let curl_test_default = WpHttpCurl::test(ctx, &PhpArray::new());
    ctx.hooks().add(
        "use_curl_transport",
        "wprs_b5_curl_off",
        20,
        hook_cb(|_ctx, _a| Value::Bool(false), 2),
    );
    let curl_test_filtered = WpHttpCurl::test(ctx, &PhpArray::new());
    ctx.hooks()
        .remove("use_curl_transport", "wprs_b5_curl_off", 20);

    let mut curl = WpHttpCurl::new();
    let h1 = curl.stream_headers("HTTP/1.1 200 OK\r\n");
    let h2 = curl.stream_headers("X-Test: yes\r\n\r\n");
    curl.max_body_length = Some(7);
    let b1 = curl.stream_body(b"Hello ");
    let b2 = curl.stream_body(b"World!");
    let curl_stream = json!([
        h1,
        h2,
        curl.headers,
        b1,
        b2,
        String::from_utf8_lossy(&curl.body),
        curl.bytes_written_total
    ]);

    // Mocked request through pre_http_request so no real network I/O happens
    ctx.hooks().add(
        "pre_http_request",
        "wprs_b5_mock_http",
        10,
        hook_cb(
            |_ctx, _a| {
                let mut hdrs = PhpArray::new();
                hdrs.insert(
                    Key::from_bytes(b"content-type".to_vec()),
                    Value::String(b"text/plain".to_vec()),
                );
                let mut resp_meta = PhpArray::new();
                resp_meta.insert(Key::from_bytes(b"code".to_vec()), Value::Int(200));
                resp_meta.insert(
                    Key::from_bytes(b"message".to_vec()),
                    Value::String(b"OK".to_vec()),
                );
                let mut out = PhpArray::new();
                out.insert(Key::from_bytes(b"headers".to_vec()), Value::Array(hdrs));
                out.insert(
                    Key::from_bytes(b"body".to_vec()),
                    Value::String(b"mock-ok".to_vec()),
                );
                out.insert(
                    Key::from_bytes(b"response".to_vec()),
                    Value::Array(resp_meta),
                );
                out.insert(
                    Key::from_bytes(b"cookies".to_vec()),
                    Value::Array(PhpArray::new()),
                );
                out.insert(Key::from_bytes(b"filename".to_vec()), Value::Null);
                Value::Array(out)
            },
            3,
        ),
    );
    let curl_req_ok = curl
        .request(ctx, "http://example.com/ping", RequestArgs::default())
        .map(|r| {
            (
                r.response.code,
                String::from_utf8_lossy(&r.body).into_owned(),
            )
        })
        .ok();
    let streams = WpHttpStreams::new();
    let streams_req_ok = streams
        .request(ctx, "http://example.com/ping", RequestArgs::default())
        .map(|r| {
            (
                r.response.code,
                String::from_utf8_lossy(&r.body).into_owned(),
            )
        })
        .ok();
    let fsock = WpHttpFsockopen::new();
    let fsock_is_streams = WpHttpFsockopen::test(ctx, &PhpArray::new());
    let _ = fsock;
    ctx.hooks()
        .remove("pre_http_request", "wprs_b5_mock_http", 10);

    // 2. WP_Http_Streams::test & verify_ssl_certificate
    ctx.hooks().add(
        "use_streams_transport",
        "wprs_b5_streams_off",
        20,
        hook_cb(|_ctx, _a| Value::Bool(false), 2),
    );
    let streams_test_filtered = WpHttpStreams::test(ctx, &PhpArray::new());
    ctx.hooks()
        .remove("use_streams_transport", "wprs_b5_streams_off", 20);

    let cert_san = ParsedCertificate {
        subject_alt_name: Some("DNS:*.example.com, DNS:api.test.org, IP Address:192.0.2.1".into()),
        common_name: Some("ignored.example.net".into()),
    };
    let cert_cn = ParsedCertificate {
        subject_alt_name: None,
        common_name: Some("cn.example.org".into()),
    };
    let ssl_checks = vec![
        WpHttpStreams::verify_ssl_certificate(None, "example.com"),
        WpHttpStreams::verify_ssl_certificate(Some(&cert_san), "a.example.com"),
        WpHttpStreams::verify_ssl_certificate(Some(&cert_san), "a.b.example.com"),
        WpHttpStreams::verify_ssl_certificate(Some(&cert_san), "example.com"),
        WpHttpStreams::verify_ssl_certificate(Some(&cert_san), "api.test.org"),
        WpHttpStreams::verify_ssl_certificate(Some(&cert_san), "192.0.2.1"),
        WpHttpStreams::verify_ssl_certificate(Some(&cert_san), "192.0.2.2"),
        WpHttpStreams::verify_ssl_certificate(Some(&cert_cn), "cn.example.org"),
        WpHttpStreams::verify_ssl_certificate(Some(&cert_cn), "other.example.org"),
    ];

    // 3. Requests
    Requests::register_autoloader();
    let req_autoload = vec![
        Requests::autoloader("WpOrg\\Requests\\Response"),
        Requests::autoloader("Not_A_Requests_Class"),
    ];

    // 4. WP_PHPMailer
    let mut mailer = WpPhpMailer::new(true);
    let set_lang_ok = mailer.set_language("en", "");
    let lang_count = mailer.language.len();
    let lang_samples = vec![
        mailer.language.get("authenticate").cloned(),
        mailer.language.get("empty_message").cloned(),
        mailer.language.get("provide_address").cloned(),
        mailer.language.get("deprecated_argument").cloned(),
    ];

    Ok(json!({
        "curl_test": [curl_test_default, curl_test_filtered],
        "curl_stream": curl_stream,
        "curl_req_ok": curl_req_ok,
        "streams_test": [fsock_is_streams, streams_test_filtered],
        "streams_req_ok": streams_req_ok,
        "ssl_checks": ssl_checks,
        "req_autoload": req_autoload,
        "mailer": [mailer.exceptions, set_lang_ok, lang_count, lang_samples],
    }))
}

fn run_ai_client_adapters(ctx: &mut Ctx) -> Result<Json, String> {
    // 1. WP_AI_Client_Cache (all 11 methods)
    let mut cache = WpAiClientCache::new();
    let default_group = cache.get_cache_group(ctx);
    ctx.hooks().add(
        "wp_ai_client_cache_group",
        "wprs_b5_cg",
        20,
        hook_cb(|_ctx, _a| Value::String(b"custom_ai_grp".to_vec()), 1),
    );
    let filtered_group = cache.get_cache_group(ctx);
    ctx.hooks()
        .remove("wp_ai_client_cache_group", "wprs_b5_cg", 20);

    let set1 = cache.set(
        ctx,
        "k1",
        Value::String(b"v1".to_vec()),
        CacheTtl::Seconds(60),
    );
    let set_false = cache.set(ctx, "k_false", Value::Bool(false), CacheTtl::None);
    let has_k1 = cache.has(ctx, "k1");
    let has_miss = cache.has(ctx, "missing");
    let get_k1 =
        String::from_utf8_lossy(&cache.get(ctx, "k1", Value::Null).to_string_bytes()).into_owned();
    let get_miss = String::from_utf8_lossy(
        &cache
            .get(ctx, "missing", Value::String(b"def".to_vec()))
            .to_string_bytes(),
    )
    .into_owned();
    let get_false = cache.get(ctx, "k_false", Value::String(b"def".to_vec())) == Value::Bool(false);

    let set_m = cache.set_multiple(
        ctx,
        vec![("m1".into(), Value::Int(10)), ("m2".into(), Value::Int(20))],
        CacheTtl::Seconds(30),
    );
    let got_m = cache.get_multiple(
        ctx,
        vec!["m1".into(), "m2".into(), "k_false".into(), "m_miss".into()],
        Value::String(b"none".to_vec()),
    );
    let got_m_json = json!({
        "m1": got_m.get("m1").map(Value::to_int),
        "m2": got_m.get("m2").map(Value::to_int),
        "k_false": got_m.get("k_false").map(|v| *v == Value::Bool(false)),
        "m_miss": got_m.get("m_miss").map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
    });

    let del_k1 = cache.delete(ctx, "k1");
    let del_m = cache.delete_multiple(ctx, vec!["m1".into(), "m2".into()]);
    let cleared = cache.clear(ctx);
    let has_after_clear = cache.has(ctx, "k_false");
    let ttl_vals = vec![
        WpAiClientCache::ttl_to_seconds(CacheTtl::None),
        WpAiClientCache::ttl_to_seconds(CacheTtl::Seconds(-5)),
        WpAiClientCache::ttl_to_seconds(CacheTtl::Seconds(120)),
        WpAiClientCache::ttl_to_seconds(CacheTtl::IntervalSeconds(3600)),
    ];

    // 2. WP_AI_Client_Event_Dispatcher (2 methods)
    let dispatched: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let d_clone = dispatched.clone();
    ctx.hooks().add(
        "wp_ai_client_before_generate_result",
        "wprs_b5_ev",
        20,
        hook_cb(
            move |_ctx, _a| {
                d_clone
                    .lock()
                    .unwrap()
                    .push("wp_ai_client_before_generate_result".into());
                Value::Null
            },
            1,
        ),
    );
    let dispatcher = WpAiClientEventDispatcher::new();
    let (ev_hook, _) = dispatcher.dispatch(
        ctx,
        "WordPress\\AiClient\\Events\\BeforeGenerateResultEvent",
        Value::String(b"ev".to_vec()),
    );
    let portion_no_suffix =
        WpAiClientEventDispatcher::get_hook_name_portion_for_event("CustomSignal");
    ctx.hooks()
        .remove("wp_ai_client_before_generate_result", "wprs_b5_ev", 20);

    // 3. WP_AI_Client_Discovery_Strategy + WP_AI_Client_HTTP_Client (1 + 7 methods)
    let client = WpAiClientDiscoveryStrategy::create_client();
    let mut req_headers = BTreeMap::new();
    req_headers.insert(
        "X-Custom".to_string(),
        vec!["a".to_string(), "b".to_string()],
    );
    let psr_req = AiPsrRequest {
        method: "POST".into(),
        uri: "http://example.com/ai".into(),
        headers: req_headers,
        body: "{\"hi\":1}".into(),
        protocol_version: "1.1".into(),
    };
    let wp_args = WpAiClientHttpClient::prepare_wp_args(
        &psr_req,
        Some(&AiRequestOptions {
            timeout: Some(15.0),
            max_redirects: Some(2),
        }),
    );

    ctx.hooks().add(
        "pre_http_request",
        "wprs_b5_ai_http",
        10,
        hook_cb(
            |_ctx, _a| {
                let mut hdrs = PhpArray::new();
                hdrs.insert(
                    Key::from_bytes(b"content-type".to_vec()),
                    Value::String(b"application/json".to_vec()),
                );
                let mut resp_meta = PhpArray::new();
                resp_meta.insert(Key::from_bytes(b"code".to_vec()), Value::Int(201));
                resp_meta.insert(
                    Key::from_bytes(b"message".to_vec()),
                    Value::String(b"Created".to_vec()),
                );
                let mut out = PhpArray::new();
                out.insert(Key::from_bytes(b"headers".to_vec()), Value::Array(hdrs));
                out.insert(
                    Key::from_bytes(b"body".to_vec()),
                    Value::String(b"{\"ok\":true}".to_vec()),
                );
                out.insert(
                    Key::from_bytes(b"response".to_vec()),
                    Value::Array(resp_meta),
                );
                out.insert(
                    Key::from_bytes(b"cookies".to_vec()),
                    Value::Array(PhpArray::new()),
                );
                out.insert(Key::from_bytes(b"filename".to_vec()), Value::Null);
                Value::Array(out)
            },
            3,
        ),
    );
    let r1 = client.send_request(ctx, &psr_req)?;
    let r2 = client.send_request_with_options(
        ctx,
        &psr_req,
        &AiRequestOptions {
            timeout: Some(12.0),
            max_redirects: Some(3),
        },
    )?;
    ctx.hooks()
        .remove("pre_http_request", "wprs_b5_ai_http", 10);

    Ok(json!({
        "cache_groups": [default_group, filtered_group],
        "cache_ops": [set1, set_false, has_k1, has_miss, get_k1, get_miss, get_false, set_m, del_k1, del_m, cleared, has_after_clear],
        "cache_multi": got_m_json,
        "cache_ttls": ttl_vals,
        "event": [ev_hook, *dispatched.lock().unwrap(), portion_no_suffix],
        "http_args": [
            wp_args.method,
            wp_args.headers.iter().find(|(k, _)| k == "X-Custom").map(|(_, v)| v.as_str()),
            wp_args.body.as_deref().map(|b| String::from_utf8_lossy(b).into_owned()),
            wp_args.httpversion,
            wp_args.timeout,
            wp_args.redirection,
        ],
        "http_resp": [
            [r1.status_code, r1.reason_phrase, r1.body, r1.headers.get("content-type")],
            [r2.status_code, r2.reason_phrase, r2.body],
        ],
    }))
}

fn run_ai_client_resolver_and_builder(ctx: &mut Ctx) -> Result<Json, String> {
    // 1. WP_AI_Client_Ability_Function_Resolver (7 methods)
    let fn_name =
        WpAiClientAbilityFunctionResolver::ability_name_to_function_name("tec/create_event");
    let ab_name = WpAiClientAbilityFunctionResolver::function_name_to_ability_name(&fn_name);
    let resolver = WpAiClientAbilityFunctionResolver::new(vec!["demo/allowed".into()]);

    let c_non = AiFunctionCall {
        id: Some("c1".into()),
        name: Some("plain_fn".into()),
        args: None,
    };
    let c_denied = AiFunctionCall {
        id: Some("c2".into()),
        name: Some("wpab__demo__blocked".into()),
        args: None,
    };
    let c_missing = AiFunctionCall {
        id: Some("c3".into()),
        name: Some("wpab__demo__allowed".into()),
        args: None,
    };

    let is_checks = vec![
        resolver.is_ability_call(&c_non),
        resolver.is_ability_call(&c_denied),
        resolver.is_ability_call(&c_missing),
    ];
    let has_calls_no = resolver.has_ability_calls(std::slice::from_ref(&c_non));
    let has_calls_yes = resolver.has_ability_calls(&[c_non.clone(), c_denied.clone()]);

    let r_non = resolver.execute_ability(&c_non, |_, _| None);
    let r_denied = resolver.execute_ability(&c_denied, |_, _| None);
    let r_missing = resolver.execute_ability(&c_missing, |_, _| None);
    let batch = resolver.execute_abilities(&[c_non, c_denied, c_missing], |_, _| None);

    // 2. WP_AI_Client_Prompt_Builder (8 methods)
    let diw: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let diw_c = diw.clone();
    ctx.hooks().add(
        "doing_it_wrong_run",
        "wprs_b5_diw",
        20,
        hook_cb(
            move |_ctx, a| {
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                diw_c.lock().unwrap().push(s);
                Value::Null
            },
            3,
        ),
    );
    ctx.hooks().add(
        "wp_ai_client_default_request_timeout",
        "wprs_b5_to",
        20,
        hook_cb(|_ctx, _a| Value::Float(45.0), 1),
    );
    let mut builder = WpAiClientPromptBuilder::new(ctx, Some("Hello"));
    let timeout_val = builder.default_timeout;
    ctx.hooks()
        .remove("wp_ai_client_default_request_timeout", "wprs_b5_to", 20);

    // using_abilities with nonexistent ability triggers WP_Abilities_Registry::get_registered
    // and WP_AI_Client_Prompt_Builder::using_abilities doing_it_wrong notices.
    let reg = wprs_rest::class_wp_abilities_registry::WpAbilitiesRegistry::new();
    let exists_not_found = reg
        .get_registered_notifying(ctx, "wprs/no-such-ability")
        .is_some();
    builder.using_abilities(ctx, &["wprs/no-such-ability"], |_| exists_not_found);

    // Prevent prompt via filter
    ctx.hooks().add(
        "wp_ai_client_prevent_prompt",
        "wprs_b5_prev",
        20,
        hook_cb(|_ctx, _a| Value::Bool(true), 2),
    );
    let sup_prevented = builder
        .call(ctx, "is_supported_for_text_generation", &[], true)
        .ok()
        .map(|v| v.to_bool());
    let gen_prevented = builder
        .call(ctx, "generate_text", &[], true)
        .err()
        .map(|e| json!([e.code, e.status]));
    ctx.hooks()
        .remove("wp_ai_client_prevent_prompt", "wprs_b5_prev", 20);

    // Unknown method on fresh builder -> BadMethodCallException -> prompt_builder_error on generate_text
    let mut b2 = WpAiClientPromptBuilder::new(ctx, None);
    let _ = b2.call(ctx, "nonexistent_method", &[], true);
    let bad_err = b2
        .call(ctx, "generate_text", &[], true)
        .err()
        .map(|e| json!([e.code, e.status]));

    let helpers = json!({
        "camel": [
            WpAiClientPromptBuilder::snake_to_camel_case("with_text"),
            WpAiClientPromptBuilder::snake_to_camel_case("is_supported_for_text_generation"),
        ],
        "is_gen": [
            WpAiClientPromptBuilder::is_generating_method("generate_text"),
            WpAiClientPromptBuilder::is_generating_method("with_text"),
        ],
        "is_sup": [
            WpAiClientPromptBuilder::is_support_check_method("is_supported_for_text_generation"),
            WpAiClientPromptBuilder::is_support_check_method("generate_text"),
        ],
        "callable_ok": WpAiClientPromptBuilder::get_builder_callable("with_text").is_ok(),
        "callable_bad": WpAiClientPromptBuilder::get_builder_callable("nope_fn").is_err(),
        "ex_map": [
            WpAiClientPromptBuilder::exception_to_wp_error("NetworkException", "net", 0, "NetworkException").code,
            WpAiClientPromptBuilder::exception_to_wp_error("ClientException", "cli", 429, "ClientException").status,
            WpAiClientPromptBuilder::exception_to_wp_error("ServerException", "srv", 502, "ServerException").status,
            WpAiClientPromptBuilder::exception_to_wp_error("TokenLimitReachedException", "tok", 0, "TokenLimitReachedException").code,
            WpAiClientPromptBuilder::exception_to_wp_error("InvalidArgumentException", "arg", 0, "InvalidArgumentException").code,
        ],
    });

    ctx.hooks().remove("doing_it_wrong_run", "wprs_b5_diw", 20);

    Ok(json!({
        "names": [fn_name, ab_name],
        "is_checks": is_checks,
        "has_calls": [has_calls_no, has_calls_yes],
        "exec_res": [r_non.response, r_denied.response, r_missing.response],
        "batch_len": batch.len(),
        "timeout": timeout_val,
        "sup_prevented": sup_prevented,
        "gen_prevented": gen_prevented,
        "bad_err": bad_err,
        "helpers": helpers,
        "diw": *diw.lock().unwrap(),
    }))
}
