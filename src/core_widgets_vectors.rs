//! Differential vector replay for the core widget constructors
//! (`wprs_core_widget_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use wprs_model::core_widgets::core_widget;
use wprs_model::widgets_api::WidgetRegistry;
use wprs_php::{Key, PhpArray, Value};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    let mut ctx = CommentVecCtx::default();
    let mut registry = WidgetRegistry::default();
    let sidebars = field(input, "sidebars")?;
    if !sidebars.is_null() {
        registry.sidebars_widgets_option = value_in(sidebars)?;
    }
    let class = function.split("::").next().unwrap_or("");
    let (w, hooks) = core_widget(&mut ctx, &mut registry, class, false).ok_or("class")?;
    let mut out = PhpArray::new();
    out.insert(key("id_base"), Value::String(w.id_base.clone()));
    out.insert(key("name"), w.name.clone());
    out.insert(key("option_name"), Value::String(w.option_name.clone()));
    out.insert(
        key("alt_option_name"),
        w.alt_option_name.clone().map_or(Value::Null, Value::String),
    );
    out.insert(key("widget_options"), w.widget_options.clone());
    out.insert(key("control_options"), w.control_options.clone());
    out.insert(key("number"), w.number.clone());
    out.insert(key("id"), w.id.clone());
    out.insert(key("updated"), Value::Bool(w.updated));
    let mut list = PhpArray::new();
    for (i, (hook, method, priority)) in hooks.into_iter().enumerate() {
        let mut row = PhpArray::new();
        row.insert(Key::Int(0), Value::String(hook.as_bytes().to_vec()));
        row.insert(Key::Int(1), Value::String(method.as_bytes().to_vec()));
        row.insert(Key::Int(2), Value::Int(priority));
        list.insert(Key::Int(i as i64), Value::Array(row));
    }
    out.insert(key("hooks"), Value::Array(list));
    Ok(json!({"result": transport(&Value::Array(out)), "calls": []}))
}

/// `WP_Widget_RSS::form()` / `update()` (`wprs_rss_widget_program`).
pub fn replay_rss(input: &Json) -> Result<Json, String> {
    let mut ctx = CommentVecCtx::default();
    let op = field(input, "op")?.as_str().unwrap_or("");
    let result = if op == "form" {
        let out = wprs_model::core_widgets::rss_widget_form(
            &mut ctx,
            &value_in(field(input, "number")?)?,
            &value_in(field(input, "instance")?)?,
        )
        .ok_or("instance")?;
        Value::String(out)
    } else {
        let array = |name: &str| -> Result<PhpArray, String> {
            match value_in(field(input, name)?)? {
                Value::Array(a) => Ok(a),
                _ => Err(name.to_string()),
            }
        };
        Value::Array(
            wprs_model::core_widgets::rss_widget_update(&mut ctx, &array("new")?, &array("old")?)
                .ok_or("feed fetch")?,
        )
    };
    Ok(json!({"result": transport(&result), "calls": []}))
}
