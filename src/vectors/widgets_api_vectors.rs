//! Differential vector replay for `wp-includes/widgets.php` registry helpers
//! (golden files from `harness/php/comment-golden.php`).

use crate::comment_api_vectors::{
    Calls, CommentVecCtx, field, hex_bytes, install_action, install_filter, observed, value_in,
};
use serde_json::Value as Json;
use std::sync::Arc;
use wprs_model::widgets_api::{
    WidgetArgs, WidgetRegistry, get_widget_id_base, is_active_sidebar, is_active_widget,
    is_dynamic_sidebar, is_registered_sidebar, register_sidebar, register_sidebars,
    register_widget_form_callback, register_widget_update_callback, unregister_sidebar,
    wp_assign_widget_to_sidebar, wp_convert_widget_settings, wp_get_sidebar,
    wp_get_sidebars_widgets, wp_get_widget_defaults, wp_map_sidebars_widgets, wp_parse_widget_id,
    wp_register_sidebar_widget, wp_register_widget_control, wp_remove_unregistered_widgets,
    wp_set_sidebars_widgets, wp_unregister_sidebar_widget, wp_unregister_widget_control,
    wp_use_widgets_block_editor, wp_widget_description,
};
use wprs_php::{Key, PhpArray, Value};

fn misc_registry(input: &Json) -> Result<WidgetRegistry, String> {
    let mut registry = WidgetRegistry::default();
    for (field_name, widgets) in [("sidebars", false), ("widgets", true)] {
        let Some(list) = input.get(field_name).and_then(Json::as_array) else {
            continue;
        };
        for item in list {
            let id = value_in(item)?;
            let k = Key::from_bytes(id.to_string_bytes());
            let mut entry = PhpArray::new();
            entry.insert(Key::from_bytes(b"id".to_vec()), id.clone());
            if !widgets {
                entry.insert(Key::from_bytes(b"name".to_vec()), id);
                registry.sidebars.insert(k, Value::Array(entry));
            } else {
                registry.widgets.insert(k, Value::Array(entry));
            }
        }
    }
    Ok(registry)
}

fn misc(function: &str, input: &Json) -> Result<Json, String> {
    let calls: Calls = Arc::default();
    let mut ctx = CommentVecCtx::default();
    let registry = misc_registry(input)?;
    let result = match function {
        "_wp_remove_unregistered_widgets" => {
            let Value::Array(lists) = value_in(field(input, "lists")?)? else {
                return Err("lists".into());
            };
            let allowed: Vec<Value> = field(input, "allowed")?
                .as_array()
                .ok_or("allowed")?
                .iter()
                .map(value_in)
                .collect::<Result<_, _>>()?;
            Value::Array(wp_remove_unregistered_widgets(&registry, &lists, &allowed))
        }
        "wp_get_sidebar" => {
            wp_get_sidebar(&registry, &value_in(field(input, "id")?)?).unwrap_or(Value::Null)
        }
        "wp_map_sidebars_widgets" => {
            let mod_value = match field(input, "mod")? {
                Json::Null => Value::Null,
                other => value_in(other)?,
            };
            wp_map_sidebars_widgets(&registry, &value_in(field(input, "existing")?)?, &mod_value)
        }
        _ => {
            install_filter(
                &mut ctx,
                "use_widgets_block_editor",
                field(input, "filter")?,
                1,
                &calls,
            )?;
            let support = match field(input, "support")?.as_str() {
                Some("absent") => Value::Bool(false),
                Some("array") => {
                    let mut a = PhpArray::new();
                    a.insert(Key::from_bytes(b"x".to_vec()), Value::Int(1));
                    Value::Array(a)
                }
                _ => Value::Bool(field(input, "support")?.as_bool().unwrap_or(false)),
            };
            wp_use_widgets_block_editor(&mut ctx, support)
        }
    };
    Ok(observed(&result, &calls))
}

fn rss(function: &str, input: &Json) -> Result<Json, String> {
    let mut ctx = CommentVecCtx::default();
    if function == "wp_widget_rss_process" {
        let Value::Array(rss) = value_in(field(input, "rss")?)? else {
            return Err("rss".into());
        };
        return Ok(crate::url_vectors::transport(&Value::Array(
            wprs_model::widgets_api::wp_widget_rss_process(&mut ctx, &rss),
        )));
    }
    let Value::Array(args) = value_in(field(input, "args")?)? else {
        return Err("args".into());
    };
    let inputs = match field(input, "inputs")? {
        Json::Null => Value::Null,
        v => value_in(v)?,
    };
    let out = wprs_model::widgets_api::wp_widget_rss_form(&mut ctx, &args, &inputs);
    Ok(crate::url_vectors::transport(&Value::String(out)))
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    if function.starts_with("wp_widget_rss_") {
        return rss(function, input);
    }
    if matches!(
        function,
        "_wp_remove_unregistered_widgets"
            | "wp_get_sidebar"
            | "wp_map_sidebars_widgets"
            | "wp_use_widgets_block_editor"
    ) {
        return misc(function, input);
    }
    let calls: Calls = Arc::default();
    let mut ctx = CommentVecCtx::default();
    install_filter(
        &mut ctx,
        "register_sidebar_defaults",
        field(input, "defaults_filter")?,
        1,
        &calls,
    )?;
    install_action(&mut ctx, "register_sidebar", 1, &calls);
    let mut registry = WidgetRegistry::default();
    let callable =
        |callback: &Value| matches!(callback, Value::String(s) if s.starts_with(b"wprs_wcb_"));
    let ext = input.get("ext").and_then(Json::as_bool).unwrap_or(false);
    let mut results = PhpArray::new();
    for (n, op) in field(input, "ops")?
        .as_array()
        .ok_or("ops")?
        .iter()
        .enumerate()
    {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let result = match name {
            "register_sidebar" => register_sidebar(&mut ctx, &mut registry, &arg(0)),
            "register_sidebars" => {
                register_sidebars(&mut ctx, &mut registry, arg(0).to_int(), &arg(1))?;
                Value::Null
            }
            "unregister_sidebar" => {
                unregister_sidebar(&mut registry, &arg(0));
                Value::Null
            }
            "is_registered_sidebar" => Value::Bool(is_registered_sidebar(&registry, &arg(0))),
            "wp_get_widget_defaults" => Value::Array(wp_get_widget_defaults(&registry)),
            "_get_widget_id_base" => Value::String(get_widget_id_base(&arg(0).to_string_bytes())),
            "wp_parse_widget_id" => Value::Array(wp_parse_widget_id(&arg(0).to_string_bytes())),
            "wp_sidebar_description" => {
                wprs_model::widgets_api::wp_sidebar_description(&mut ctx, &registry, &arg(0))
                    .unwrap_or(Value::Null)
            }
            "wp_widget_description" => {
                wp_widget_description(&mut ctx, &registry, &arg(0)).unwrap_or(Value::Null)
            }
            "set_option" => {
                registry.sidebars_widgets_option = arg(0);
                Value::Bool(false)
            }
            "set_widgets_init" => {
                registry.widgets_init_done = true;
                Value::Bool(false)
            }
            "wp_register_sidebar_widget" => {
                wp_register_sidebar_widget(
                    &mut ctx,
                    &mut registry,
                    &arg(0).to_string_bytes(),
                    WidgetArgs {
                        name: &arg(1),
                        callback: &arg(2),
                        options: &arg(3),
                        params: a.get(4..).unwrap_or(&[]),
                    },
                    &callable,
                );
                Value::Null
            }
            "wp_unregister_sidebar_widget" => {
                wp_unregister_sidebar_widget(
                    &mut ctx,
                    &mut registry,
                    &arg(0).to_string_bytes(),
                    &callable,
                );
                Value::Null
            }
            "wp_register_widget_control" => {
                wp_register_widget_control(
                    &mut ctx,
                    &mut registry,
                    &arg(0).to_string_bytes(),
                    WidgetArgs {
                        name: &arg(1),
                        callback: &arg(2),
                        options: &arg(3),
                        params: a.get(4..).unwrap_or(&[]),
                    },
                    &callable,
                );
                Value::Null
            }
            "wp_unregister_widget_control" => {
                wp_unregister_widget_control(
                    &mut ctx,
                    &mut registry,
                    &arg(0).to_string_bytes(),
                    &callable,
                );
                Value::Null
            }
            "_register_widget_update_callback" => {
                let Value::Array(options) = arg(2) else {
                    return Err("options".into());
                };
                register_widget_update_callback(
                    &mut registry,
                    &arg(0).to_string_bytes(),
                    &arg(1),
                    &options,
                    a.get(3..).unwrap_or(&[]),
                );
                Value::Null
            }
            "_register_widget_form_callback" => {
                register_widget_form_callback(
                    &mut ctx,
                    &mut registry,
                    &arg(0).to_string_bytes(),
                    &arg(1),
                    &arg(2),
                    &arg(3),
                    a.get(4..).unwrap_or(&[]),
                );
                Value::Null
            }
            "wp_get_sidebars_widgets" => wp_get_sidebars_widgets(&mut ctx, &mut registry),
            "wp_set_sidebars_widgets" => {
                wp_set_sidebars_widgets(&mut registry, &arg(0));
                Value::Null
            }
            "wp_assign_widget_to_sidebar" => {
                wp_assign_widget_to_sidebar(&mut ctx, &mut registry, &arg(0), &arg(1));
                Value::Null
            }
            "wp_convert_widget_settings" => {
                wp_convert_widget_settings(&mut registry, &arg(0).to_string_bytes(), &arg(2))
            }
            "is_dynamic_sidebar" => Value::Bool(is_dynamic_sidebar(&registry)),
            "is_active_sidebar" => is_active_sidebar(&mut ctx, &mut registry, &arg(0)),
            "is_active_widget" => is_active_widget(
                &mut ctx,
                &mut registry,
                &arg(0),
                &arg(1),
                &arg(2),
                arg(3).to_bool(),
            )
            .unwrap_or(Value::Bool(false)),
            "set_widget" => {
                let mut widget = PhpArray::new();
                widget.insert(Key::from_bytes(b"description".to_vec()), arg(1));
                registry.widgets.insert(
                    Key::from_bytes(arg(0).to_string_bytes()),
                    Value::Array(widget),
                );
                Value::Bool(false)
            }
            other => return Err(format!("unknown widgets op {other}")),
        };
        results.insert(Key::Int(n as i64), result);
    }
    let mut out = PhpArray::new();
    out.insert(Key::from_bytes(b"results".to_vec()), Value::Array(results));
    out.insert(
        Key::from_bytes(b"sidebars".to_vec()),
        Value::Array(registry.sidebars.clone()),
    );
    if ext {
        out.insert(
            Key::from_bytes(b"widgets".to_vec()),
            Value::Array(registry.widgets.clone()),
        );
        out.insert(
            Key::from_bytes(b"controls".to_vec()),
            Value::Array(registry.controls.clone()),
        );
        out.insert(
            Key::from_bytes(b"updates".to_vec()),
            Value::Array(registry.updates.clone()),
        );
        out.insert(
            Key::from_bytes(b"option".to_vec()),
            registry.sidebars_widgets_option.clone(),
        );
    }
    if ext && input.get("ext2").and_then(Json::as_bool).unwrap_or(false) {
        out.insert(
            Key::from_bytes(b"cache".to_vec()),
            registry.sidebars_widgets_cache.clone(),
        );
    }
    let _ = hex_bytes;
    Ok(observed(&Value::Array(out), &calls))
}
