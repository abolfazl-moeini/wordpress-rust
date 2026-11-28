//! Development-only JSON transport for `nav_menu_registry.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::nav_menu_registry::{
    NavMenuRegistry, get_nav_menu_locations, is_valid_nav_menu_item, wp_menus_changed,
};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_blocks::registries::DoingItWrong;
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};

fn to_key(v: &Value) -> Key {
    match v {
        Value::Int(i) => Key::Int(*i),
        other => Key::from_bytes(other.to_string_bytes()),
    }
}

fn arr(v: &Json) -> PhpArray {
    match bo_in(v) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != "wp_map_nav_menu_locations" {
        return Err(format!("unknown nav menu vector {function}").into());
    }
    let mut ctx = CommentVecCtx::default();
    let mut notices: Vec<DoingItWrong> = Vec::new();
    let mut registry = NavMenuRegistry {
        registered: match bo_in(&input["registered"]) {
            Value::Array(a) => Some(a),
            _ => None,
        },
        menus_support: input["support"].as_bool().unwrap_or(false),
    };
    let mut results = Vec::new();
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let ret = match op["op"].as_str().unwrap_or_default() {
            "register" => {
                registry.register_nav_menus(&arr(&op["locations"]), &mut notices);
                Json::Null
            }
            "register_one" => {
                registry.register_nav_menu(
                    &to_key(&bo_in(&op["key"])),
                    &bo_in(&op["desc"]),
                    &mut notices,
                );
                Json::Null
            }
            "unregister" => json!(registry.unregister_nav_menu(&to_key(&bo_in(&op["key"])))),
            "has" => {
                if op["hook"].as_bool().unwrap_or(false) {
                    ctx.hooks().add(
                        "has_nav_menu",
                        "hook",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_, args| {
                                if args.get(1).map(Value::to_string_bytes) == Some(b"x".to_vec()) {
                                    Value::Bool(true)
                                } else {
                                    args.first().cloned().unwrap_or(Value::Null)
                                }
                            }),
                        },
                    );
                }
                let r = registry.has_nav_menu(
                    &mut ctx,
                    &to_key(&bo_in(&op["key"])),
                    &bo_in(&op["mod"]),
                );
                ctx.hooks().remove("has_nav_menu", "hook", 10);
                bo_out(&r)
            }
            "locations" => bo_out(&Value::Array(get_nav_menu_locations(&bo_in(&op["mod"])))),
            "map" => bo_out(&Value::Array(
                registry.wp_map_nav_menu_locations(&arr(&op["new"]), &arr(&op["old"])),
            )),
            "valid" => json!(is_valid_nav_menu_item(&bo_in(&op["item"]))),
            "changed" => bo_out(&Value::Array(wp_menus_changed(
                &registry,
                &bo_in(&op["mod"]),
                &bo_in(&op["switch"]),
            ))),
            _ => Json::Null,
        };
        results.push(json!({
            "ret": ret,
            "registered": registry.registered.as_ref().map_or(Json::Null, |a| bo_out(&Value::Array(a.clone()))),
            "support": registry.menus_support,
        }));
    }
    let hexj =
        |s: &str| json!({ "hex": s.bytes().map(|b| format!("{b:02x}")).collect::<String>() });
    Ok(json!({
        "results": results,
        "notices": notices.iter().map(|n| json!([hexj(&n.function), hexj(&n.message), hexj(&n.version)])).collect::<Vec<_>>(),
    }))
}
