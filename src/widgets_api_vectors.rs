//! Differential vector replay for `wp-includes/widgets.php` registry helpers
//! (golden files from `harness/php/comment-golden.php`).

use crate::comment_api_vectors::{
    Calls, CommentVecCtx, field, hex_bytes, install_action, install_filter, observed, value_in,
};
use serde_json::Value as Json;
use std::sync::Arc;
use wprs_model::widgets_api::{
    WidgetRegistry, get_widget_id_base, is_registered_sidebar, register_sidebar, register_sidebars,
    unregister_sidebar, wp_get_widget_defaults, wp_parse_widget_id, wp_widget_description,
};
use wprs_php::{Key, PhpArray, Value};

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    let _ = function;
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
            "wp_widget_description" => {
                wp_widget_description(&mut ctx, &registry, &arg(0)).unwrap_or(Value::Null)
            }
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
        Value::Array(registry.sidebars),
    );
    let _ = hex_bytes;
    Ok(observed(&Value::Array(out), &calls))
}
