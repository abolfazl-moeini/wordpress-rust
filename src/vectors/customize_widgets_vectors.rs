//! Differential vector replay for the hermetic `WP_Customize_Widgets` methods
//! (`wprs_customize_widgets_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::rest_server_vectors::sconv;
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_model::core_widgets::core_widget;
use wprs_model::customize_widgets::{
    CustomizeWidgets, OptionStore, get_setting_id, get_setting_type, parse_widget_id,
    parse_widget_setting_id, sanitize_sidebar_widgets,
};
use wprs_model::widget_class::WpWidget;
use wprs_model::widgets_api::{
    WidgetArgs, WidgetRegistry, register_sidebar, wp_register_sidebar_widget,
    wp_register_widget_control,
};
use wprs_php::{Key, PhpArray, Value};

const OPTIONS: [&str; 3] = ["wprs_cap_a", "wprs_cap_b", "_transient_wprs_cap"];

#[derive(Default)]
struct Store(HashMap<Vec<u8>, Value>);

impl OptionStore for Store {
    fn get(&self, name: &[u8]) -> Value {
        self.0.get(name).cloned().unwrap_or(Value::Bool(false))
    }
    fn set(&mut self, name: &[u8], value: Value) {
        self.0.insert(name.to_vec(), value);
    }
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn text(s: &[u8]) -> Value {
    Value::String(s.to_vec())
}

fn list(items: Vec<Value>) -> Value {
    let mut out = PhpArray::new();
    for (i, v) in items.into_iter().enumerate() {
        out.insert(Key::Int(i as i64), v);
    }
    Value::Array(out)
}

fn wp_error(code: &str) -> Value {
    let mut props = PhpArray::new();
    props.insert(key("code"), text(code.as_bytes()));
    props.insert(key("message"), text(b""));
    props.insert(key("data"), Value::Null);
    Value::Object {
        class: "WP_Error".into(),
        properties: props,
    }
}

pub fn replay(input: &Json) -> Result<Json, String> {
    let calls: Arc<Mutex<Vec<Json>>> = Arc::default();
    let mut ctx = CommentVecCtx::default();
    let spec = field(input, "filter")?;
    if let Some(hook) = field(input, "filter_hook")?
        .as_str()
        .filter(|_| !spec.is_null())
    {
        let ret = match spec.get("ret") {
            Some(v) => Some(value_in(v)?),
            None => None,
        };
        let sink = Arc::clone(&calls);
        let name = hook.to_string();
        ctx.hooks.add(
            hook,
            "oracle_filter",
            10,
            Callback {
                function: Arc::new(move |_, args| {
                    let seen: Vec<Json> =
                        args.iter().take(2).map(|a| transport(&sconv(a))).collect();
                    sink.lock().expect("calls").push(json!([name, seen]));
                    ret.clone()
                        .unwrap_or_else(|| args.first().cloned().unwrap_or(Value::Null))
                }),
                accepted_args: 2,
            },
        );
    }
    let supports = field(input, "supports")?.as_bool().unwrap_or(false);
    let mut registry = WidgetRegistry::default();
    let mut factory: Vec<(Vec<u8>, Vec<u8>, Value)> = Vec::new();
    let mut cw = CustomizeWidgets::default();
    let mut store = Store::default();
    let mut results = Vec::new();
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let array = |i: usize| match arg(i) {
            Value::Array(x) => x,
            _ => PhpArray::new(),
        };
        let mut printed = Vec::new();
        let res = match name {
            "register_sidebar" => {
                let mut args = PhpArray::new();
                args.insert(key("id"), arg(0));
                args.insert(key("name"), arg(0));
                register_sidebar(&mut ctx, &mut registry, &Value::Array(args));
                Value::Null
            }
            "control" => {
                let mut options = PhpArray::new();
                options.insert(key("width"), arg(1));
                wp_register_widget_control(
                    &mut ctx,
                    &mut registry,
                    &arg(0).to_string_bytes(),
                    WidgetArgs {
                        name: &text(b"N"),
                        callback: &text(b"wprs_wcb_a"),
                        options: &Value::Array(options),
                        params: &[],
                    },
                    &|v: &Value| matches!(v, Value::String(s) if s == b"wprs_wcb_a"),
                );
                Value::Null
            }
            "widget" => {
                wp_register_sidebar_widget(
                    &mut ctx,
                    &mut registry,
                    &arg(0).to_string_bytes(),
                    WidgetArgs {
                        name: &text(b"N"),
                        callback: &text(b"wprs_wcb_a"),
                        options: &Value::Array(PhpArray::new()),
                        params: &[],
                    },
                    &|v: &Value| matches!(v, Value::String(s) if s == b"wprs_wcb_a"),
                );
                Value::Null
            }
            "register_widget" => {
                let class = arg(0).to_string_bytes();
                let class = String::from_utf8_lossy(&class).into_owned();
                let widget = if class == "Wprs_Factory_A" {
                    let empty = Value::Array(PhpArray::new());
                    WpWidget::new(
                        &mut ctx,
                        "Wprs_Factory_A",
                        &text(b"wprs_fa"),
                        &text(b"FA"),
                        &empty,
                        &empty,
                    )
                } else {
                    core_widget(&mut ctx, &mut registry, &class, false)
                        .ok_or("class")?
                        .0
                };
                // $wp_widget_factory->widgets is keyed by class name: re-registering replaces in place.
                match factory.iter_mut().find(|(c, _, _)| *c == class.as_bytes()) {
                    Some(slot) => {
                        *slot = (
                            class.into_bytes(),
                            widget.id_base.clone(),
                            widget.widget_options.clone(),
                        )
                    }
                    None => factory.push((
                        class.into_bytes(),
                        widget.id_base.clone(),
                        widget.widget_options.clone(),
                    )),
                }
                Value::Null
            }
            "set_context_number" => {
                cw.context_sidebar_instance_number = Some(arg(0));
                Value::Null
            }
            "set_rendering" => {
                cw.rendering_widget_id = Some(arg(0));
                cw.rendering_sidebar_id = Some(arg(1));
                Value::Null
            }
            "update_option" => Value::Bool(cw.update_option(
                &mut ctx,
                &mut store,
                &arg(0).to_string_bytes(),
                &arg(1),
            )),
            "get_option" => cw.get_option(&mut ctx, &store, &arg(0).to_string_bytes()),
            "get_setting_id" => Value::String(get_setting_id(&arg(0).to_string_bytes())),
            "parse_widget_id" => Value::Array(parse_widget_id(&arg(0).to_string_bytes())),
            "parse_widget_setting_id" => match parse_widget_setting_id(&arg(0).to_string_bytes()) {
                Some(p) => Value::Array(p),
                None => wp_error("widget_setting_invalid_id"),
            },
            "get_setting_type" => get_setting_type(&arg(0).to_string_bytes()),
            "is_wide_widget" => cw.is_wide_widget(&mut ctx, &registry, &arg(0)),
            "sanitize_sidebar_widgets" => Value::Array(sanitize_sidebar_widgets(&arg(0))),
            "sanitize_sidebar_widgets_js_instance" => Value::Array(
                CustomizeWidgets::sanitize_sidebar_widgets_js_instance(&registry, &array(0)),
            ),
            "tally_rendered_widgets" => {
                cw.tally_rendered_widgets(&array(0));
                Value::Null
            }
            "is_widget_rendered" => Value::Bool(cw.is_widget_rendered(&arg(0))),
            "is_sidebar_rendered" => Value::Bool(cw.is_sidebar_rendered(&arg(0))),
            "tally_sidebars_via_is_active_sidebar_calls"
            | "tally_sidebars_via_dynamic_sidebar_calls" => {
                cw.tally_sidebar(&registry, &arg(0), &arg(1))
            }
            "get_selective_refreshable_widgets" => {
                Value::Array(cw.get_selective_refreshable_widgets(supports, &bases(&factory)))
            }
            "is_widget_selective_refreshable" => {
                Value::Bool(cw.is_widget_selective_refreshable(supports, &bases(&factory), &arg(0)))
            }
            "get_setting_args" => cw.get_setting_args(
                &mut ctx,
                &arg(0).to_string_bytes(),
                &arg(1),
                supports,
                &bases(&factory),
            ),
            "start_dynamic_sidebar" => {
                printed = cw
                    .start_dynamic_sidebar(&mut ctx, &arg(0))
                    .map_err(|e| format!("{e:?}"))?;
                Value::Null
            }
            "end_dynamic_sidebar" => {
                printed = cw
                    .end_dynamic_sidebar(&mut ctx, &arg(0))
                    .map_err(|e| format!("{e:?}"))?;
                Value::Null
            }
            "filter_dynamic_sidebar_params" => Value::Array(
                cw.filter_dynamic_sidebar_params(&mut ctx, &registry, &array(0))
                    .map_err(|e| format!("{e:?}"))?,
            ),
            "filter_wp_kses_allowed_data_attributes" => {
                Value::Array(cw.filter_wp_kses_allowed_data_attributes(&array(0)))
            }
            "filter_sidebars_widgets_for_rendering_widget" => {
                cw.filter_sidebars_widgets_for_rendering_widget(&arg(0))
            }
            "is_option_capture_ignored" => Value::Bool(
                CustomizeWidgets::is_option_capture_ignored(&arg(0).to_string_bytes()),
            ),
            "get_captured_options" => Value::Array(cw.captured_options.clone()),
            "get_captured_option" => cw.get_captured_option(&arg(0), &arg(1)),
            "count_captured_options" => Value::Int(cw.count_captured_options()),
            "start_capturing_option_updates" => {
                cw.start_capturing_option_updates();
                Value::Null
            }
            "stop_capturing_option_updates" => {
                cw.stop_capturing_option_updates();
                Value::Null
            }
            "capture_filter_pre_update_option" => {
                cw.capture_filter_pre_update_option(&arg(0), &arg(1).to_string_bytes(), &arg(2))
            }
            "capture_filter_pre_get_option" => {
                cw.capture_filter_pre_get_option(&mut ctx, &arg(0).to_string_bytes(), &arg(1))
            }
            other => return Err(format!("unknown customize op {other}")),
        };
        results.push(list(vec![sconv(&res), Value::String(printed)]));
    }
    let mut state = PhpArray::new();
    state.insert(
        key("rendered_sidebars"),
        Value::Array(cw.rendered_sidebars.clone()),
    );
    state.insert(
        key("rendered_widgets"),
        Value::Array(cw.rendered_widgets.clone()),
    );
    state.insert(
        key("selective_refreshable_widgets"),
        cw.selective_refreshable_widgets
            .clone()
            .map_or(Value::Null, Value::Array),
    );
    state.insert(
        key("before_widget_tags_seen"),
        Value::Array(cw.before_widget_tags_seen.clone()),
    );
    state.insert(
        key("sidebar_instance_count"),
        Value::Array(cw.sidebar_instance_count.clone()),
    );
    state.insert(
        key("context_sidebar_instance_number"),
        cw.context_sidebar_instance_number
            .clone()
            .unwrap_or(Value::Null),
    );
    state.insert(
        key("current_dynamic_sidebar_id_stack"),
        list(cw.current_dynamic_sidebar_id_stack.clone()),
    );
    state.insert(
        key("_captured_options"),
        Value::Array(cw.captured_options.clone()),
    );
    state.insert(
        key("_is_capturing_option_updates"),
        Value::Bool(cw.capturing),
    );
    let mut options = PhpArray::new();
    for o in OPTIONS {
        options.insert(key(o), cw.get_option(&mut ctx, &store, o.as_bytes()));
    }
    let mut out = PhpArray::new();
    out.insert(key("results"), list(results));
    out.insert(key("state"), Value::Array(state));
    out.insert(key("options"), Value::Array(options));
    Ok(
        json!({"result": transport(&Value::Array(out)), "calls": calls.lock().expect("calls").clone()}),
    )
}

/// `$wp_widget_factory->widgets` as (id_base, widget_options), in registration order.
fn bases(factory: &[(Vec<u8>, Vec<u8>, Value)]) -> Vec<(Vec<u8>, Value)> {
    factory
        .iter()
        .map(|(_, base, options)| (base.clone(), options.clone()))
        .collect()
}
