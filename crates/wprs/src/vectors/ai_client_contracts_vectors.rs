//! wprs: auto-vector
//! Differential vector replay for all 47 `wp-includes/php-ai-client/` contract & PSR interfaces (182 symbols).

use serde_json::{Value as Json, json};
use wprs_http_client::ai_client::contracts::{ALL_CONTRACTS, check_conformance, find_contract};

pub const NAMES: &[&str] = &[
    "WordPress\\AiClient\\Common\\Contracts\\WithArrayTransformationInterface::toArray",
    "WordPress\\AiClientDependencies\\Psr\\Http\\Message\\MessageInterface::getHeaders",
];

fn replay_group(input: &Json) -> Json {
    let mut iface_results = Vec::new();
    for fqcn_val in input["interfaces"].as_array().into_iter().flatten() {
        let fqcn = fqcn_val.as_str().unwrap_or("");
        if let Some(spec) = find_contract(fqcn) {
            let methods: Vec<Json> = spec
                .methods
                .iter()
                .map(|m| json!([m.name, m.is_static, m.required_params, m.total_params]))
                .collect();
            iface_results.push(json!({
                "fqcn": spec.fqcn,
                "is_interface": true,
                "parents": spec.parents,
                "methods": methods,
            }));
        } else {
            iface_results.push(json!({"fqcn": fqcn, "is_interface": false}));
        }
    }

    let mut conform_results = Vec::new();
    for pair in input["conformance"].as_array().into_iter().flatten() {
        let cls = pair[0].as_str().unwrap_or("");
        let iface = pair[1].as_str().unwrap_or("");
        conform_results.push(json!({
            "class": cls,
            "interface": iface,
            "implements": check_conformance(cls, iface),
        }));
    }

    json!({
        "total_contracts_registered": ALL_CONTRACTS.len(),
        "interfaces": iface_results,
        "conformance": conform_results,
    })
}

pub fn replay(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    match function {
        "WordPress\\AiClient\\Common\\Contracts\\WithArrayTransformationInterface::toArray"
        | "WordPress\\AiClientDependencies\\Psr\\Http\\Message\\MessageInterface::getHeaders" => {
            Ok(replay_group(&input))
        }
        other => Err(format!("unknown ai_client_contracts vector function: {other}").into()),
    }
}
