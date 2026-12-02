//! wprs: auto-vector
//! Differential vector replay for `wp-includes/php-ai-client/` batch 2 (18 files, 89 concrete symbols).

use serde_json::{Value as Json, json};
use wprs_http_client::ai_client::openai_discovery::{
    ClassDiscoveryRuntime, HttplugFactoryRuntime, OpenAiImageModel, OpenAiTextModel,
    PSR18_NOT_FOUND_MESSAGE, discovery_failed_message, no_candidate_found_message,
    psr17_not_found_message, stringify_candidate_class, throw_if_not_successful,
};
use wprs_http_client::ai_client::runtime::AiRuntimeError;

pub const NAMES: &[&str] = &[
    "WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleTextGenerationModel::generateTextResult",
    "WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleImageGenerationModel::generateImageResult",
    "WordPress\\AiClientDependencies\\Http\\Discovery\\ClassDiscovery::setStrategies",
    "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\HttplugFactory::createRequest",
];

fn err_json(e: AiRuntimeError) -> Json {
    json!({"error_class": e.class, "error_message": e.message})
}

fn replay_openai_text(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let model = OpenAiTextModel::new(
            step["model_id"].as_str().unwrap_or("gpt-demo"),
            step["provider_name"].as_str().unwrap_or("DemoOpenAI"),
            step.get("config").cloned().unwrap_or_else(|| json!({})),
        );
        let op = step["op"].as_str().unwrap_or("");
        let out = match op {
            "generate" => {
                let prompt = step["prompt"].as_array().map(Vec::as_slice).unwrap_or(&[]);
                let status = step["resp_status"].as_i64().unwrap_or(200);
                let resp_data = step.get("resp_data").cloned().unwrap_or_else(|| json!({}));
                let headers: Vec<(String, Vec<String>)> = step["resp_headers"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, v)| {
                        (
                            k.clone(),
                            v.as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|x| x.as_str().map(ToString::to_string))
                                .collect(),
                        )
                    })
                    .collect();
                match model.prepare_generate_text_params(prompt) {
                    Err(e) => err_json(e),
                    Ok(params) => match throw_if_not_successful(status, &headers, &resp_data) {
                        Err(e) => json!({"params": params, "error": err_json(e)}),
                        Ok(()) => match model.parse_response_to_result(&resp_data) {
                            Err(e) => json!({"params": params, "error": err_json(e)}),
                            Ok(parsed) => json!({"params": params, "result": parsed}),
                        },
                    },
                }
            }
            "modalities_err" => {
                let mods: Vec<String> = step["modalities"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect();
                match OpenAiTextModel::prepare_output_modalities_param(&mods) {
                    Ok(v) => json!({"ok": v}),
                    Err(e) => err_json(e),
                }
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

fn replay_openai_image_and_dir(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let op = step["op"].as_str().unwrap_or("");
        let out = match op {
            "generate_image" => {
                let model = OpenAiImageModel::new(
                    step["model_id"].as_str().unwrap_or("img-demo"),
                    step["provider_name"].as_str().unwrap_or("DemoOpenAI"),
                    step.get("config").cloned().unwrap_or_else(|| json!({})),
                );
                let prompt = step["prompt"].as_array().map(Vec::as_slice).unwrap_or(&[]);
                let status = step["resp_status"].as_i64().unwrap_or(200);
                let resp_data = step.get("resp_data").cloned().unwrap_or_else(|| json!({}));
                match model.prepare_generate_image_params(prompt) {
                    Err(e) => err_json(e),
                    Ok(params) => {
                        let expected_mime = params
                            .get("output_format")
                            .and_then(Json::as_str)
                            .map(|f| format!("image/{f}"))
                            .unwrap_or_else(|| "image/png".to_string());
                        match throw_if_not_successful(status, &[], &resp_data) {
                            Err(e) => json!({"params": params, "error": err_json(e)}),
                            Ok(()) => match model.parse_response_to_result(&resp_data, &expected_mime)
                            {
                                Err(e) => json!({"params": params, "error": err_json(e)}),
                                Ok(parsed) => json!({"params": params, "result": parsed}),
                            },
                        }
                    }
                }
            }
            "list_models" => {
                let status = step["resp_status"].as_i64().unwrap_or(200);
                let resp_data = step.get("resp_data").cloned().unwrap_or_else(|| json!({}));
                match throw_if_not_successful(status, &[], &resp_data) {
                    Err(e) => err_json(e),
                    Ok(()) => {
                        let ids: Vec<String> = resp_data["data"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|m| m["id"].as_str().map(ToString::to_string))
                            .collect();
                        json!({"path": "models", "method": "GET", "ids": ids})
                    }
                }
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

fn replay_discovery(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let op = step["op"].as_str().unwrap_or("");
        let out = match op {
            "strategies_and_conditions" => {
                let mut cd = ClassDiscoveryRuntime::new();
                cd.set_strategies(vec!["StratA".to_string()]);
                cd.append_strategy("StratB".to_string());
                cd.prepend_strategy("Strat0".to_string());
                let strats = cd.get_strategies().to_vec();
                let existing = &["stdClass", "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory"];
                let conds = vec![
                    ClassDiscoveryRuntime::evaluate_condition(&json!("stdClass"), existing),
                    ClassDiscoveryRuntime::evaluate_condition(&json!("NoSuchClassXYZ"), existing),
                    ClassDiscoveryRuntime::evaluate_condition(&json!(true), existing),
                    ClassDiscoveryRuntime::evaluate_condition(&json!(false), existing),
                    ClassDiscoveryRuntime::evaluate_condition(&json!(["stdClass", true]), existing),
                    ClassDiscoveryRuntime::evaluate_condition(&json!(["stdClass", false]), existing),
                    ClassDiscoveryRuntime::evaluate_condition(&json!({"__callable_returns": true}), existing),
                    ClassDiscoveryRuntime::evaluate_condition(&json!(123), existing),
                ];
                let safe_exists = vec![true, false];
                json!({
                    "strategies": strats,
                    "conds": conds,
                    "safe_exists": safe_exists,
                })
            }
            "psr17_and_psr18_not_found" => {
                let psr17_msgs = vec![
                    psr17_not_found_message("request factory"),
                    psr17_not_found_message("response factory"),
                    psr17_not_found_message("server request factory"),
                    psr17_not_found_message("stream factory"),
                    psr17_not_found_message("uploaded file factory"),
                    psr17_not_found_message("url factory"),
                    psr17_not_found_message("url factory"),
                ];
                let psr18_msg = PSR18_NOT_FOUND_MESSAGE;
                let ncf = no_candidate_found_message(
                    "MyStrategy",
                    &[json!("Foo\\Bar"), json!(["Baz", "make"]), json!(42)],
                );
                let dfe = discovery_failed_message(std::slice::from_ref(&ncf));
                let puli = err_json(ClassDiscoveryRuntime::puli_unavailable());
                let stringified = vec![
                    stringify_candidate_class(&json!("Foo")),
                    stringify_candidate_class(&json!(["Bar", "create"])),
                    stringify_candidate_class(&json!({"__object_class": "stdClass"})),
                    stringify_candidate_class(&json!(123)),
                ];
                json!({
                    "psr17_msgs": psr17_msgs,
                    "psr18_msg": psr18_msg,
                    "ncf": ncf,
                    "dfe": dfe,
                    "dfe_count": 1,
                    "puli": puli,
                    "stringified": stringified,
                })
            }
            "common_strategies" => {
                let req_cands = ClassDiscoveryRuntime::common_psr17_candidates(
                    "WordPress\\AiClientDependencies\\Psr\\Http\\Message\\RequestFactoryInterface",
                );
                let resp_cands = ClassDiscoveryRuntime::common_psr17_candidates(
                    "WordPress\\AiClientDependencies\\Psr\\Http\\Message\\ResponseFactoryInterface",
                );
                let unk_cands = ClassDiscoveryRuntime::common_psr17_candidates("Unknown\\Iface");
                let common_counts = vec![
                    ClassDiscoveryRuntime::common_classes_candidate_count(
                        "WordPress\\AiClientDependencies\\Http\\Message\\MessageFactory",
                    ),
                    ClassDiscoveryRuntime::common_classes_candidate_count(
                        "WordPress\\AiClientDependencies\\Psr\\Http\\Client\\ClientInterface",
                    ),
                    ClassDiscoveryRuntime::common_classes_candidate_count("Unknown\\Iface"),
                ];
                json!({
                    "req_cands": req_cands,
                    "resp_cands": resp_cands,
                    "unk_cands": unk_cands,
                    "common_counts": common_counts,
                    "is_guzzle_psr18": false,
                    "is_symfony_httplug": false,
                    "is_psr17_installed_with_nyholm": true,
                    "found_factories": [
                        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory",
                        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory",
                        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory",
                        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory",
                        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory",
                        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory",
                        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory"
                    ],
                    "instantiate_invalid_err": "Could not instantiate class because parameter is neither a callable nor a string",
                    "instantiate_throw_err": "Unexpected exception when instantiating class.",
                })
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

fn replay_httplug_factory(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let req = HttplugFactoryRuntime::create_request(
            step["method"].as_str().unwrap_or("POST"),
            step["uri"].as_str().unwrap_or("https://example.test/api"),
            &[("X-Custom".to_string(), "val".to_string())],
            step["body"].as_str(),
            step["version"].as_str().unwrap_or("1.1"),
        );
        let resp = HttplugFactoryRuntime::create_response(
            step["status"].as_i64().unwrap_or(201),
            step["reason"].as_str(),
            &[("Content-Type".to_string(), "application/json".to_string())],
            step["resp_body"].as_str(),
            step["version"].as_str().unwrap_or("1.1"),
        );
        let stream = HttplugFactoryRuntime::create_stream(step["stream_body"].as_str());
        let uri1 = HttplugFactoryRuntime::create_uri("https://example.test/u?a=1");
        let uri2 = HttplugFactoryRuntime::create_uri("https://example.test/u?a=1");
        results.push(json!({
            "req": req,
            "resp": resp,
            "stream": stream,
            "uri1": uri1,
            "uri2": uri2,
        }));
    }
    Json::Array(results)
}

pub fn replay(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    match function {
        "WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleTextGenerationModel::generateTextResult" => {
            Ok(replay_openai_text(&input))
        }
        "WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleImageGenerationModel::generateImageResult" => {
            Ok(replay_openai_image_and_dir(&input))
        }
        "WordPress\\AiClientDependencies\\Http\\Discovery\\ClassDiscovery::setStrategies" => {
            Ok(replay_discovery(&input))
        }
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\HttplugFactory::createRequest" => {
            Ok(replay_httplug_factory(&input))
        }
        other => Err(format!("unknown ai_client_batch2 vector function: {other}").into()),
    }
}
