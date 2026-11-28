//! Development-only JSON transport for the pure helpers of script-loader.php.
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::Value;
use wprs_scripts::loader_functions as f;

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

struct HookCtx {
    hooks: Hooks<Self>,
}

impl HookContext for HookCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

/// A context with constant-returning filters for the cases that set them.
fn ctx_for(input: &Json) -> HookCtx {
    let mut ctx = HookCtx {
        hooks: Hooks::default(),
    };
    for (hook, key) in [
        ("should_load_separate_core_block_assets", "sep"),
        ("should_load_block_assets_on_demand", "demand"),
    ] {
        let Some(value) = input.get(key) else {
            continue;
        };
        if value.as_str() == Some("unset") {
            continue;
        }
        let value = Value::from_json(value.clone());
        ctx.hooks.add(
            hook,
            "test-filter",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(move |_: &mut HookCtx, _| value.clone()),
            },
        );
    }
    ctx
}

pub fn replay(function: &str, input: Json) -> Result<Json, String> {
    let bytes = |key: &str| crate::url_vectors::bytes(&input[key]);
    let opt_hex = |value: Option<Vec<u8>>| value.map_or(Json::Null, |v| json!(hex(v)));
    Ok(match function {
        "wp_js_dataset_name" => opt_hex(f::wp_js_dataset_name(&bytes("hex")?)),
        "wp_html_custom_data_attribute_name" => {
            opt_hex(f::wp_html_custom_data_attribute_name(&bytes("hex")?))
        }
        "wp_prototype_before_jquery" => {
            let handles: Vec<Vec<u8>> = input["handles"]
                .as_array()
                .ok_or("handles")?
                .iter()
                .map(|h| h.as_str().unwrap_or("").as_bytes().to_vec())
                .collect();
            json!(
                f::wp_prototype_before_jquery(&handles)
                    .iter()
                    .map(|h| String::from_utf8_lossy(h).into_owned())
                    .collect::<Vec<_>>()
            )
        }
        "_wp_normalize_relative_css_links" => json!(hex(f::wp_normalize_relative_css_links(
            &bytes("css")?,
            &bytes("url")?
        ))),
        "wp_scripts_get_suffix" => json!(f::wp_scripts_get_suffix(
            false,
            input["type"].as_str().unwrap_or("")
        )),
        "wp_should_load_separate_core_block_assets" => {
            crate::url_vectors::transport(&f::wp_should_load_separate_core_block_assets(
                &mut ctx_for(&input),
                f::RequestKind::default(),
            ))
        }
        "wp_should_load_block_assets_on_demand" => {
            crate::url_vectors::transport(&f::wp_should_load_block_assets_on_demand(
                &mut ctx_for(&input),
                f::RequestKind::default(),
            ))
        }
        other => return Err(format!("Unknown scripts vector {other}")),
    })
}
