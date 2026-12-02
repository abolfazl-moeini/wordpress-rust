//! wprs: auto-vector
//! Differential vector replay for `wp-includes/php-ai-client/` batch 1 (98 symbols across 13 files).

use serde_json::{Map, Value as Json, json};
use wprs_http_client::ai_client::runtime::{
    AbstractApiBasedModelMetadataDirectoryRuntime, AbstractApiProviderRuntime,
    AbstractClientDiscoveryStrategyRuntime, AiRuntimeError, DataCachingState,
    GenerateTextAvailabilityRuntime, HttpTransporterRuntime, ListModelsAvailabilityRuntime,
    PromptBuilderRuntime, Psr18ClientKind, RuntimeModelMeta, RuntimeModelSpec, RuntimeProviderMeta,
    SimpleCache, SimpleHttpRequest, SimpleHttpResponse, SimpleRequestOptions,
    WithHttpTransporterState, WithRequestAuthenticationState,
};

pub const NAMES: &[&str] = &[
    "WordPress\\AiClient\\Builders\\PromptBuilder::generateResult",
    "WordPress\\AiClient\\Common\\Traits\\WithDataCachingTrait::cached",
    "WordPress\\AiClient\\Providers\\AbstractProvider::model",
    "WordPress\\AiClient\\Providers\\Http\\HttpTransporter::send",
];

fn err_json(e: AiRuntimeError) -> Json {
    json!({"error_class": e.class, "error_message": e.message})
}

fn opts_from_json(v: &Json) -> Option<SimpleRequestOptions> {
    let obj = v.as_object()?;
    Some(SimpleRequestOptions {
        timeout: obj.get("timeout").and_then(Json::as_f64),
        connect_timeout: obj.get("connect_timeout").and_then(Json::as_f64),
        max_redirects: obj.get("max_redirects").and_then(Json::as_i64),
    })
}

fn opts_to_json(o: Option<&SimpleRequestOptions>) -> Json {
    match o {
        None => Json::Null,
        Some(o) => json!({
            "timeout": o.timeout,
            "connect_timeout": o.connect_timeout,
            "max_redirects": o.max_redirects,
        }),
    }
}

fn replay_prompt_builder(input: &Json) -> Json {
    let mut providers = Vec::new();
    for p in input["providers"].as_array().into_iter().flatten() {
        let pid = p["id"].as_str().unwrap_or("").to_string();
        let mut models = Vec::new();
        for m in p["models"].as_array().into_iter().flatten() {
            models.push(RuntimeModelSpec {
                provider_id: pid.clone(),
                model_id: m["id"].as_str().unwrap_or("").to_string(),
                capabilities: m["capabilities"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect(),
                interfaces: m["interfaces"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect(),
            });
        }
        providers.push((pid, models));
    }

    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let mut pb = PromptBuilderRuntime::new(providers.clone());
        if let Some(prompt) = step.get("prompt").and_then(Json::as_str) {
            pb.messages.push(("user".to_string(), vec![prompt.to_string()]));
        }
        if let Some(pf) = step.get("provider").and_then(Json::as_str) {
            pb.provider_filter = Some(pf.to_string());
        }
        if let Some(prefs) = step.get("prefs").and_then(Json::as_array) {
            for pr in prefs {
                if let Some(arr) = pr.as_array() {
                    pb.preference_keys.push(format!(
                        "providerModel::{}::{}",
                        arr[0].as_str().unwrap_or(""),
                        arr[1].as_str().unwrap_or("")
                    ));
                } else if let Some(s) = pr.as_str() {
                    pb.preference_keys.push(format!("model::{s}"));
                }
            }
        }
        if let Some(m) = step.get("explicit_model").and_then(Json::as_object) {
            pb.explicit_model = Some(RuntimeModelSpec {
                provider_id: m
                    .get("provider_id")
                    .and_then(Json::as_str)
                    .unwrap_or("explicit")
                    .to_string(),
                model_id: m
                    .get("id")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string(),
                capabilities: m
                    .get("capabilities")
                    .and_then(Json::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect(),
                interfaces: m
                    .get("interfaces")
                    .and_then(Json::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect(),
            });
        }
        if let Some(opts) = step.get("request_options") {
            pb.request_options = opts_from_json(opts);
        }

        let op = step["op"].as_str().unwrap_or("");
        let out = match op {
            "support_matrix" => json!({
                "inferred": pb.is_supported(None).unwrap_or(false),
                "text": pb.is_supported_for_text_generation(),
                "image": pb.is_supported_for_image_generation(),
                "tts": pb.is_supported_for_text_to_speech_conversion(),
                "video": pb.is_supported_for_video_generation(),
                "speech": pb.is_supported_for_speech_generation(),
                "music": pb.is_supported_for_music_generation(),
                "embedding": pb.is_supported_for_embedding_generation(),
            }),
            "generate_text" => match pb.generate_text() {
                Ok(t) => json!({"ok": t, "events": pb.dispatched_events, "bound_opts": pb.bound_request_options.iter().map(|(id, o)| json!([id, opts_to_json(Some(o))])).collect::<Vec<_>>()}),
                Err(e) => err_json(e),
            },
            "generate_texts" => match pb.generate_texts(step.get("count").and_then(Json::as_i64)) {
                Ok(t) => json!({"ok": t, "events": pb.dispatched_events}),
                Err(e) => err_json(e),
            },
            "generate_image" => match pb.generate_image() {
                Ok(f) => json!({"ok": f, "events": pb.dispatched_events}),
                Err(e) => err_json(e),
            },
            "generate_images" => match pb.generate_images(step.get("count").and_then(Json::as_i64)) {
                Ok(f) => json!({"ok": f, "events": pb.dispatched_events}),
                Err(e) => err_json(e),
            },
            "convert_tts" => match pb.convert_text_to_speech() {
                Ok(f) => json!({"ok": f, "events": pb.dispatched_events}),
                Err(e) => err_json(e),
            },
            "convert_tts_many" => {
                match pb.convert_text_to_speeches(step.get("count").and_then(Json::as_i64)) {
                    Ok(f) => json!({"ok": f, "events": pb.dispatched_events}),
                    Err(e) => err_json(e),
                }
            }
            "generate_speech" => match pb.generate_speech() {
                Ok(f) => json!({"ok": f, "events": pb.dispatched_events}),
                Err(e) => err_json(e),
            },
            "generate_speeches" => {
                match pb.generate_speeches(step.get("count").and_then(Json::as_i64)) {
                    Ok(f) => json!({"ok": f, "events": pb.dispatched_events}),
                    Err(e) => err_json(e),
                }
            }
            "generate_video" => match pb.generate_video() {
                Ok(f) => json!({"ok": f, "events": pb.dispatched_events}),
                Err(e) => err_json(e),
            },
            "generate_videos" => match pb.generate_videos(step.get("count").and_then(Json::as_i64)) {
                Ok(f) => json!({"ok": f, "events": pb.dispatched_events}),
                Err(e) => err_json(e),
            },
            "generate_result_inferred" => match pb.generate_result(None) {
                Ok((mid, outs)) => json!({"model": mid, "outs": outs, "events": pb.dispatched_events}),
                Err(e) => err_json(e),
            },
            "generate_result_cap" => {
                let cap = step["capability"].as_str();
                match pb.generate_result(cap) {
                    Ok((mid, outs)) => json!({"model": mid, "outs": outs, "events": pb.dispatched_events}),
                    Err(e) => err_json(e),
                }
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

fn replay_caching(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let use_psr = step["use_psr_cache"].as_bool().unwrap_or(false);
        let mut psr = SimpleCache::default();
        let mut cache_obj = DataCachingState::new(
            step["base_key"].as_str().unwrap_or("base"),
            vec!["alpha".to_string(), "beta".to_string()],
        );
        let mut compute_calls = 0usize;

        fn psr_ref(use_p: bool, p: &mut SimpleCache) -> Option<&mut SimpleCache> {
            if use_p { Some(p) } else { None }
        }
        let has_before = cache_obj.has_cache("alpha", if use_psr { Some(&psr) } else { None });
        let def_val = cache_obj.get_cache("alpha", json!("fallback"), if use_psr { Some(&psr) } else { None });
        let c1 = cache_obj.cached(
            "alpha",
            || {
                compute_calls += 1;
                json!({"v": 1})
            },
            Some(60),
            psr_ref(use_psr, &mut psr),
        );
        let c2 = cache_obj.cached(
            "alpha",
            || {
                compute_calls += 1;
                json!({"v": 999})
            },
            Some(60),
            psr_ref(use_psr, &mut psr),
        );
        let has_after = cache_obj.has_cache("alpha", if use_psr { Some(&psr) } else { None });
        let set_beta = cache_obj.set_cache("beta", json!("two"), Some(120), psr_ref(use_psr, &mut psr));
        let got_beta = cache_obj.get_cache("beta", Json::Null, if use_psr { Some(&psr) } else { None });
        let full_key_alpha = cache_obj.build_cache_key("alpha");
        let psr_keys_before: Vec<String> = psr.store.keys().cloned().collect();

        cache_obj.invalidate_caches(psr_ref(use_psr, &mut psr));
        let has_alpha_after_inv =
            cache_obj.has_cache("alpha", if use_psr { Some(&psr) } else { None });
        let has_beta_after_inv =
            cache_obj.has_cache("beta", if use_psr { Some(&psr) } else { None });

        results.push(json!({
            "has_before": has_before,
            "def_val": def_val,
            "c1": c1,
            "c2": c2,
            "compute_calls": compute_calls,
            "has_after": has_after,
            "set_beta": set_beta,
            "got_beta": got_beta,
            "full_key_alpha": full_key_alpha,
            "psr_keys_before": psr_keys_before,
            "has_alpha_after_inv": has_alpha_after_inv,
            "has_beta_after_inv": has_beta_after_inv,
        }));
    }
    Json::Array(results)
}

fn replay_provider(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let dir_class = step["dir_class"].as_str().unwrap_or("WprsTestModelDir");
        let models = vec![
            RuntimeModelMeta {
                id: "m-text".to_string(),
                name: "Text Model".to_string(),
                capabilities: vec!["text_generation".to_string()],
            },
            RuntimeModelMeta {
                id: "m-img".to_string(),
                name: "Image Model".to_string(),
                capabilities: vec!["image_generation".to_string()],
            },
        ];
        let dir = AbstractApiBasedModelMetadataDirectoryRuntime::new(dir_class, models);
        let meta = RuntimeProviderMeta {
            id: "demo-api".to_string(),
            name: "Demo API".to_string(),
            base_url: "https://api.example.test/v1".to_string(),
        };
        let mut prov = AbstractApiProviderRuntime::new(meta, dir);

        let url_empty = prov.url("");
        let url_slash = prov.url("/chat/completions");
        let url_plain = prov.url("models");

        // Singleton caching in AbstractProvider
        let m1 = prov.metadata();
        let _m2 = prov.metadata();
        let a1 = prov.availability_cached();
        let a2 = prov.availability_cached();

        // Model metadata directory methods + caching
        let base_cache_key = prov.model_metadata_directory().get_base_cache_key().to_string();
        let cached_keys = prov.model_metadata_directory().get_cached_keys().to_vec();
        let listed1: Vec<String> = prov
            .model_metadata_directory()
            .list_model_metadata(None)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        let has_hit = prov
            .model_metadata_directory()
            .has_model_metadata("m-text", None)
            .unwrap();
        let has_miss = prov
            .model_metadata_directory()
            .has_model_metadata("nope", None)
            .unwrap();
        let got_ok = prov
            .model_metadata_directory()
            .get_model_metadata("m-img", None)
            .unwrap()
            .name;
        let got_err = prov
            .model_metadata_directory()
            .get_model_metadata("missing", None)
            .unwrap_err();
        let list_calls_cached = prov.model_metadata_directory().list_calls;

        // AbstractProvider::model() + AbstractApiBasedModel methods
        let mut model = prov.model("m-text", Some(42), None).unwrap();
        let model_id = model.metadata().id.clone();
        let model_prov_id = model.provider_metadata().id.clone();
        let cfg_max_tokens = model.get_config_max_tokens();
        let req_opts_before = opts_to_json(model.get_request_options());
        model.set_request_options(SimpleRequestOptions {
            timeout: Some(12.5),
            connect_timeout: Some(3.0),
            max_redirects: Some(2),
        });
        let req_opts_after = opts_to_json(model.get_request_options());

        // Availability classes
        let mut gen_avail_ok = GenerateTextAvailabilityRuntime::new(model.clone()).unwrap();
        let avail_gen_true = gen_avail_ok.is_configured();

        let mut fail_model = model.clone();
        fail_model.fail_on_generate = true;
        let mut gen_avail_fail = GenerateTextAvailabilityRuntime::new(fail_model).unwrap();
        let avail_gen_false = gen_avail_fail.is_configured();

        let img_model = prov.model("m-img", None, None).unwrap();
        let avail_gen_bad_iface = GenerateTextAvailabilityRuntime::new(img_model)
            .err()
            .map(err_json);

        let mut dir_ok = AbstractApiBasedModelMetadataDirectoryRuntime::new(dir_class, vec![]);
        let avail_list_true = ListModelsAvailabilityRuntime::new(&mut dir_ok).is_configured(None);
        let mut dir_fail = AbstractApiBasedModelMetadataDirectoryRuntime::new(dir_class, vec![]);
        dir_fail.fail_on_list = true;
        let avail_list_false =
            ListModelsAvailabilityRuntime::new(&mut dir_fail).is_configured(None);

        results.push(json!({
            "url_empty": url_empty,
            "url_slash": url_slash,
            "url_plain": url_plain,
            "provider_id": m1.id,
            "meta_creates": prov.metadata_create_count,
            "avail_creates": [a1, a2],
            "base_cache_key": base_cache_key,
            "cached_keys": cached_keys,
            "listed1": listed1,
            "has_hit": has_hit,
            "has_miss": has_miss,
            "got_ok": got_ok,
            "got_err": err_json(got_err),
            "list_calls_cached": list_calls_cached,
            "model_id": model_id,
            "model_prov_id": model_prov_id,
            "cfg_max_tokens": cfg_max_tokens,
            "req_opts_before": req_opts_before,
            "req_opts_after": req_opts_after,
            "avail_gen_true": avail_gen_true,
            "avail_gen_false": avail_gen_false,
            "avail_gen_bad_iface": avail_gen_bad_iface,
            "avail_list_true": avail_list_true,
            "avail_list_false": avail_list_false,
        }));
    }
    Json::Array(results)
}

fn replay_http_transporter(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let op = step["op"].as_str().unwrap_or("");
        let out = match op {
            "send" => {
                let resp = SimpleHttpResponse {
                    status: step["resp_status"].as_i64().unwrap_or(200),
                    headers: vec![("X-Test".to_string(), vec!["ok".to_string()])],
                    body: step["resp_body"].as_str().map(ToString::to_string),
                };
                let client = match step["client_kind"].as_str().unwrap_or("standard") {
                    "with_options" => Psr18ClientKind::WithOptions { response: resp },
                    "guzzle" => Psr18ClientKind::GuzzleShaped { response: resp },
                    "network_err" => Psr18ClientKind::NetworkError {
                        message: "DNS failed".to_string(),
                    },
                    "client_err" => Psr18ClientKind::ClientError {
                        message: "bad stream".to_string(),
                    },
                    _ => Psr18ClientKind::Standard { response: resp },
                };
                let transporter = HttpTransporterRuntime::new(client);
                let req = SimpleHttpRequest {
                    method: step["method"].as_str().unwrap_or("POST").to_string(),
                    uri: step["uri"]
                        .as_str()
                        .unwrap_or("https://api.example.test/v1/chat")
                        .to_string(),
                    headers: vec![("Content-Type".to_string(), vec!["application/json".to_string()])],
                    body: step["body"].as_str().map(ToString::to_string),
                    options: step.get("req_options").and_then(opts_from_json),
                };
                let param_opts = step.get("param_options").and_then(opts_from_json);
                match transporter.send(&req, param_opts.as_ref()) {
                    Ok(trace) => {
                        let mut hdrs = Map::new();
                        for (k, v) in trace.response.headers {
                            hdrs.insert(k, json!(v));
                        }
                        json!({
                            "dispatch": trace.dispatch_mode,
                            "is_guzzle": transporter.is_guzzle_client(),
                            "psr7_method": trace.psr7_method,
                            "psr7_uri": trace.psr7_uri,
                            "psr7_body": trace.psr7_body,
                            "merged_options": opts_to_json(trace.merged_options.as_ref()),
                            "guzzle_options": trace.guzzle_options.map(Json::Object).unwrap_or(Json::Null),
                            "status": trace.response.status,
                            "headers": Json::Object(hdrs),
                            "body": trace.response.body,
                        })
                    }
                    Err(e) => err_json(e),
                }
            }
            "traits_and_discovery" => {
                let mut ht = WithHttpTransporterState::default();
                let ht_unset = ht.get_http_transporter().unwrap_err();
                ht.set_http_transporter("transporter-1");
                let ht_set = ht.get_http_transporter().unwrap().to_string();

                let mut auth = WithRequestAuthenticationState::default();
                let auth_unset = auth.get_request_authentication().unwrap_err();
                auth.set_request_authentication("api-key-1");
                let auth_set = auth.get_request_authentication().unwrap().to_string();

                let mut strategies = vec!["ExistingStrategy".to_string()];
                AbstractClientDiscoveryStrategyRuntime::init(&mut strategies, "CustomStrategy");
                let cand_client = AbstractClientDiscoveryStrategyRuntime::get_candidates(
                    AbstractClientDiscoveryStrategyRuntime::CLIENT_INTERFACE,
                );
                let cand_req_factory = AbstractClientDiscoveryStrategyRuntime::get_candidates(
                    "WordPress\\AiClientDependencies\\Psr\\Http\\Message\\RequestFactoryInterface",
                );
                let cand_unknown =
                    AbstractClientDiscoveryStrategyRuntime::get_candidates("Unknown\\Interface");

                let _factory_transporter = HttpTransporterRuntime::create_transporter(
                    Psr18ClientKind::Standard {
                        response: SimpleHttpResponse {
                            status: 200,
                            headers: vec![],
                            body: None,
                        },
                    },
                );

                json!({
                    "ht_unset": err_json(ht_unset),
                    "ht_set": ht_set,
                    "auth_unset": err_json(auth_unset),
                    "auth_set": auth_set,
                    "prepended_first": strategies[0],
                    "cand_client": cand_client,
                    "cand_req_factory": cand_req_factory,
                    "cand_unknown": cand_unknown,
                    "factory_created": true,
                })
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

pub fn replay(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    match function {
        "WordPress\\AiClient\\Builders\\PromptBuilder::generateResult" => {
            Ok(replay_prompt_builder(&input))
        }
        "WordPress\\AiClient\\Common\\Traits\\WithDataCachingTrait::cached" => {
            Ok(replay_caching(&input))
        }
        "WordPress\\AiClient\\Providers\\AbstractProvider::model" => Ok(replay_provider(&input)),
        "WordPress\\AiClient\\Providers\\Http\\HttpTransporter::send" => {
            Ok(replay_http_transporter(&input))
        }
        other => Err(format!("unknown ai_client_runtime vector function: {other}").into()),
    }
}
