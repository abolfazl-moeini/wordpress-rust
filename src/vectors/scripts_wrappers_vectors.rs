//! Development-only JSON transport for the WP_Scripts deprecated wrappers and the dependency
//! warning message.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use serde_json::{Value as Json, json};
use wprs_php::{PhpArray, Value};
use wprs_scripts::deps::{DepsKind, WpDeps};

fn setup(input: &Json) -> WpDeps {
    let mut deps = WpDeps::new(DepsKind::Scripts);
    for handle in input["handles"].as_array().cloned().unwrap_or_default() {
        let handle = handle.as_str().unwrap_or_default();
        deps.add(
            handle,
            Value::String(format!("https://example.test/{handle}.js").into_bytes()),
            Value::Array(PhpArray::new()),
            Value::String(b"1.0".to_vec()),
            Value::Null,
        );
    }
    for item in input["inline"].as_array().cloned().unwrap_or_default() {
        deps.add_inline_script(
            item["handle"].as_str().unwrap_or_default(),
            bo_in(&item["data"]),
            item["position"].as_str().unwrap_or_default(),
        );
    }
    for item in input["localize"].as_array().cloned().unwrap_or_default() {
        deps.localize(
            item["handle"].as_str().unwrap_or_default(),
            item["object"].as_str().unwrap_or_default(),
            bo_in(&item["l10n"]),
        );
    }
    deps
}

fn notice(function: &str, replacement: &str, version: &str) -> Json {
    let hex = |s: &str| bo_out(&Value::String(s.as_bytes().to_vec()));
    json!([[hex(function), hex(replacement), hex(version)]])
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = CommentVecCtx::default();
    Ok(match function {
        "WP_Scripts::print_inline_script" => {
            let deps = setup(input);
            let (ret, _echo) = deps
                .print_inline_script(
                    &mut ctx,
                    input["call"]["handle"].as_str().unwrap_or_default(),
                    input["call"]["position"].as_str().unwrap_or_default(),
                    false,
                )
                .map_err(|e| e.to_string())?;
            json!({
                "ret": bo_out(&ret),
                "notices": notice(
                    "WP_Scripts::print_inline_script",
                    "WP_Scripts::get_inline_script_data() or WP_Scripts::get_inline_script_tag()",
                    "6.3.0",
                ),
            })
        }
        "WP_Scripts::print_scripts_l10n" => {
            let mut deps = setup(input);
            let ret = deps
                .print_scripts_l10n(
                    &mut ctx,
                    input["call"]["handle"].as_str().unwrap_or_default(),
                    false,
                )
                .map_err(|e| e.to_string())?;
            json!({
                "ret": ret.as_ref().map_or(Json::Null, bo_out),
                "notices": notice("print_scripts_l10n", "WP_Scripts::print_extra_script()", "3.3.0"),
            })
        }
        "WP_Dependencies::get_dependency_warning_message" => {
            let handle =
                String::from_utf8_lossy(&bo_in(&input["handle"]).to_string_bytes()).into_owned();
            let missing: Vec<String> = match bo_in(&input["missing"]) {
                Value::Array(a) => a
                    .iter()
                    .map(|(_, v)| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .collect(),
                _ => Vec::new(),
            };
            let messages: Vec<Json> = [None, Some(DepsKind::Scripts), Some(DepsKind::Styles)]
                .into_iter()
                .map(|kind| {
                    bo_out(&Value::String(
                        WpDeps::get_dependency_warning_message(kind, &handle, &missing)
                            .into_bytes(),
                    ))
                })
                .collect();
            Json::Array(messages)
        }
        other => return Err(format!("unknown scripts wrappers vector {other}").into()),
    })
}
