//! Differential vectors for `get_post_type_labels`, `get_post_type_capabilities`
//! and `_post_type_meta_capabilities`.

use super::{hex_bytes, php_array_in, value_in};
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::post_types::{
    _post_type_meta_capabilities, get_post_type_capabilities, get_post_type_labels,
};
use wprs_php::{Key, PhpArray, Value};

type LabelFilter = Arc<dyn Fn(&Value) -> Value + Send + Sync>;

#[derive(Default)]
struct TypesCtx {
    hooks: Hooks<Self>,
}

impl HookContext for TypesCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

fn set(props: &mut PhpArray, key: &str, value: &str) {
    props.insert(
        Key::from_bytes(key.as_bytes().to_vec()),
        Value::String(value.as_bytes().to_vec()),
    );
}

fn object_props(value: &Value) -> Option<PhpArray> {
    match value {
        Value::Object { properties, .. } | Value::Array(properties) => Some(properties.clone()),
        _ => None,
    }
}

pub(super) fn replay(function: &str, input: &Json) -> Result<Json, String> {
    match function {
        "get_post_type_labels" => {
            let mut ctx = TypesCtx::default();
            let name = hex_bytes(input.get("name").ok_or("missing name")?)?;
            let label = match input.get("label").and_then(Json::as_str) {
                Some(hex) => Some(Value::String(super::decode_hex(hex)?)),
                None => None,
            };
            let hierarchical = input
                .get("hierarchical")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let labels = php_array_in(input.get("labels").ok_or("missing labels")?)?;
            let hook = format!("post_type_labels_{}", String::from_utf8_lossy(&name));
            let filter: Option<LabelFilter> = match input.get("mode").and_then(Json::as_str) {
                Some("extend") => Some(Arc::new(|v| {
                    let mut props = object_props(v).unwrap_or_default();
                    set(&mut props, "name", "Filtered");
                    set(&mut props, "extra", "x");
                    Value::Object {
                        class: "stdClass".to_owned(),
                        properties: props,
                    }
                })),
                Some("drop") => Some(Arc::new(|_| {
                    let mut props = PhpArray::new();
                    set(&mut props, "name", "Only");
                    Value::Object {
                        class: "stdClass".to_owned(),
                        properties: props,
                    }
                })),
                Some("array") => Some(Arc::new(|_| {
                    let mut props = PhpArray::new();
                    set(&mut props, "archives", "Arr");
                    set(&mut props, "zzz", "z");
                    Value::Array(props)
                })),
                _ => None,
            };
            if let Some(filter) = filter {
                ctx.hooks.add(
                    &hook,
                    "mode",
                    10,
                    Callback {
                        function: Arc::new(move |_, args| {
                            filter(args.first().unwrap_or(&Value::Null))
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let out = get_post_type_labels(&mut ctx, &name, label.as_ref(), hierarchical, &labels);
            Ok(transport(&Value::Array(out)))
        }
        "get_post_type_capabilities" => {
            let mut capability_type =
                value_in(input.get("capability_type").ok_or("missing type")?)?;
            let map_meta_cap = input
                .get("map_meta_cap")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let capabilities = php_array_in(input.get("capabilities").ok_or("missing caps")?)?;
            let mut meta_caps = php_array_in(input.get("prior").ok_or("missing prior")?)?;
            let caps = get_post_type_capabilities(
                &mut meta_caps,
                &mut capability_type,
                map_meta_cap,
                &capabilities,
            );
            Ok(json!({
                "caps": transport(&Value::Array(caps)),
                "capability_type": transport(&capability_type),
                "meta_caps": transport(&Value::Array(meta_caps)),
            }))
        }
        "_post_type_meta_capabilities" => {
            let capabilities = php_array_in(input.get("capabilities").ok_or("missing caps")?)?;
            let mut meta_caps = php_array_in(input.get("prior").ok_or("missing prior")?)?;
            _post_type_meta_capabilities(&mut meta_caps, &capabilities);
            Ok(transport(&Value::Array(meta_caps)))
        }
        other => Err(format!("unknown post type vector {other}")),
    }
}
