//! Differential vector replay for `WP_Widget` (golden files from
//! `harness/php/comment-golden.php`, `wprs_widget_class_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::rest_server_vectors::sconv;
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_model::widget_class::{DefaultBehavior, WidgetBehavior, WpWidget};
use wprs_model::widgets_api::WidgetRegistry;
use wprs_php::{Key, PhpArray, Value};

const CLASSES: [&str; 4] = [
    "Wprs_Test_Widget",
    "Wprs_Default_Widget",
    "WP_Widget_Wprs_One",
    "Wprs_Widget_Two",
];
const OPTIONS: [&str; 7] = [
    "widget_wprs_a",
    "widget_wprs_b",
    "widget_wprs_test_widget",
    "widget_wprs_default_widget",
    "widget_wprs_one",
    "widget_wprs_two",
    "widget_wprs_alt",
];

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn bytes(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn title_of(instance: &Value) -> Vec<u8> {
    match instance {
        Value::Array(a) => a
            .get_bytes(b"title")
            .filter(|v| !matches!(v, Value::Null))
            .map_or_else(Vec::new, Value::to_string_bytes),
        _ => b"?".to_vec(),
    }
}

/// The `Wprs_Test_Widget` of the oracle.
pub(crate) struct TestBehavior;

impl WidgetBehavior for TestBehavior {
    fn widget(&self, widget: &WpWidget, args: &Value, instance: &Value) -> Vec<u8> {
        let before = match args {
            Value::Array(a) => a
                .get_bytes(b"before_widget")
                .filter(|v| !matches!(v, Value::Null))
                .map_or_else(Vec::new, Value::to_string_bytes),
            _ => Vec::new(),
        };
        [
            b"<w id=".as_slice(),
            &widget.id.to_string_bytes(),
            b" n=",
            &widget.number.to_string_bytes(),
            b" b=",
            &before,
            b" t=",
            &title_of(instance),
            b"/>",
        ]
        .concat()
    }

    fn update(&self, widget: &WpWidget, new_instance: &Value, old_instance: &Value) -> Value {
        if let Value::Array(new) = new_instance
            && new
                .get_bytes(b"reject")
                .is_some_and(|v| !matches!(v, Value::Null))
        {
            return Value::Bool(false);
        }
        let title = match new_instance {
            Value::Array(a) => a
                .get_bytes(b"title")
                .filter(|v| !matches!(v, Value::Null))
                .map_or_else(Vec::new, Value::to_string_bytes),
            _ => Vec::new(),
        };
        let old = match old_instance {
            Value::Array(a) => a.iter().count() as i64,
            _ => -1,
        };
        let mut out = PhpArray::new();
        out.insert(key("title"), Value::String(title));
        out.insert(key("n"), widget.number.clone());
        out.insert(key("old"), Value::Int(old));
        Value::Array(out)
    }

    fn form(&self, widget: &WpWidget, instance: &Value) -> (Vec<u8>, Value) {
        let out = [
            b"<f id=".as_slice(),
            &widget.id.to_string_bytes(),
            b" n=",
            &widget.number.to_string_bytes(),
            b" t=",
            &title_of(instance),
            b"/>",
        ]
        .concat();
        (out, bytes("form"))
    }
}

fn behavior(class: usize) -> &'static dyn WidgetBehavior {
    if class == 0 || class == 2 {
        &TestBehavior
    } else {
        &DefaultBehavior
    }
}

fn list(items: Vec<Value>) -> Value {
    let mut out = PhpArray::new();
    for (i, v) in items.into_iter().enumerate() {
        out.insert(Key::Int(i as i64), v);
    }
    Value::Array(out)
}

pub fn replay(input: &Json) -> Result<Json, String> {
    let calls: Arc<Mutex<Vec<Json>>> = Arc::default();
    let mut ctx = CommentVecCtx::default();
    let spec = field(input, "filter")?;
    if let Some(hook) = field(input, "filter_hook")?
        .as_str()
        .filter(|_| !spec.is_null())
    {
        let accepted = match hook {
            "widget_display_callback" | "in_widget_form" => 3,
            "widget_update_callback" => 4,
            _ => 2,
        };
        let is_action = hook == "in_widget_form";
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
                    let seen: Vec<Json> = args
                        .iter()
                        .take(accepted)
                        .map(|a| transport(&sconv(a)))
                        .collect();
                    sink.lock().expect("calls").push(if is_action {
                        json!([name, seen])
                    } else {
                        Json::Array(seen)
                    });
                    ret.clone()
                        .unwrap_or_else(|| args.first().cloned().unwrap_or(Value::Null))
                }),
                accepted_args: accepted as i64,
            },
        );
    }
    let mut registry = WidgetRegistry::default();
    let mut widgets: Vec<(WpWidget, usize)> = Vec::new();
    let mut results = Vec::new();
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let mut a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let mut result = Value::Null;
        match name {
            "new" => {
                let class = match a[0] {
                    Value::Int(i) => i as usize,
                    _ => return Err("class".into()),
                };
                let widget = WpWidget::new(&mut ctx, CLASSES[class], &a[1], &a[2], &a[3], &a[4]);
                widgets.push((widget, class));
            }
            "set_option" => {
                registry
                    .options
                    .insert(Key::from_bytes(a[0].to_string_bytes()), a[1].clone());
            }
            "set_sidebars" => registry.sidebars_widgets_option = a[0].clone(),
            _ => {
                let index = match a.remove(0) {
                    Value::Int(i) => i as usize,
                    _ => return Err("widget index".into()),
                };
                let (widget, class) = widgets.get_mut(index).ok_or("widget index")?;
                let class = *class;
                let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
                result = match name {
                    "set_alt" => {
                        widget.alt_option_name = Some(arg(0).to_string_bytes());
                        Value::Null
                    }
                    "php4" => {
                        // WP_Widget::WP_Widget(): _deprecated_constructor(), then __construct().
                        let seen: Arc<Mutex<Vec<Value>>> = Arc::default();
                        let sink = Arc::clone(&seen);
                        ctx.hooks.add(
                            "deprecated_constructor_run",
                            "oracle_php4",
                            10,
                            Callback {
                                function: Arc::new(move |_, args| {
                                    sink.lock()
                                        .expect("seen")
                                        .push(list(args.iter().take(3).cloned().collect()));
                                    Value::Null
                                }),
                                accepted_args: 3,
                            },
                        );
                        wprs_hooks::deprecated_constructor(
                            &mut ctx,
                            b"WP_Widget",
                            b"4.3.0",
                            CLASSES[class].as_bytes(),
                            false,
                        );
                        *widget = WpWidget::new(
                            &mut ctx,
                            CLASSES[class],
                            &arg(0),
                            &arg(1),
                            &arg(2),
                            &arg(3),
                        );
                        let seen = seen.lock().expect("seen").clone();
                        list(seen)
                    }
                    "dump_props" => {
                        let mut out = PhpArray::new();
                        out.insert(key("id_base"), Value::String(widget.id_base.clone()));
                        out.insert(key("name"), widget.name.clone());
                        out.insert(
                            key("option_name"),
                            Value::String(widget.option_name.clone()),
                        );
                        out.insert(key("widget_options"), widget.widget_options.clone());
                        out.insert(key("control_options"), widget.control_options.clone());
                        out.insert(key("number"), widget.number.clone());
                        out.insert(key("id"), widget.id.clone());
                        out.insert(key("updated"), Value::Bool(widget.updated));
                        Value::Array(out)
                    }
                    "get_field_name" => {
                        Value::String(widget.get_field_name(&arg(0).to_string_bytes()))
                    }
                    "get_field_id" => Value::String(widget.get_field_id(&arg(0).to_string_bytes())),
                    "_set" => {
                        widget.set(&arg(0));
                        Value::Null
                    }
                    "_get_display_callback" => widget.get_display_callback(),
                    "_get_update_callback" => widget.get_update_callback(),
                    "_get_form_callback" => widget.get_form_callback(),
                    "is_preview" => Value::Bool(widget.is_preview()),
                    "get_settings" => widget.get_settings(&mut registry),
                    "save_settings" => {
                        widget.save_settings(&mut registry, &arg(0));
                        Value::Null
                    }
                    "_register" => {
                        widget.register(&mut ctx, &mut registry);
                        Value::Null
                    }
                    "_register_one" => {
                        let number = match arg(0) {
                            Value::String(s) if s == b"default" => Value::Int(-1),
                            other => other,
                        };
                        widget.register_one(&mut ctx, &mut registry, &number);
                        Value::Null
                    }
                    "update" => behavior(class).update(widget, &arg(0), &arg(1)),
                    "form" => {
                        let (out, ret) = behavior(class).form(widget, &arg(0));
                        list(vec![Value::String(out), ret])
                    }
                    "display_callback" => Value::String(widget.display_callback(
                        &mut ctx,
                        &mut registry,
                        behavior(class),
                        &arg(0),
                        &arg(1),
                    )),
                    "form_callback" => {
                        let (out, ret) =
                            widget.form_callback(&mut ctx, &mut registry, behavior(class), &arg(0));
                        list(vec![Value::String(out), ret])
                    }
                    "update_callback" => {
                        let Value::Array(post) = arg(0) else {
                            return Err("post".into());
                        };
                        widget.update_callback(&mut ctx, &mut registry, behavior(class), &post);
                        Value::Null
                    }
                    other => return Err(format!("unknown widget op {other}")),
                };
            }
        }
        results.push(sconv(&result));
    }
    let mut options = PhpArray::new();
    for name in OPTIONS {
        options.insert(
            key(name),
            registry
                .options
                .get(&key(name))
                .cloned()
                .unwrap_or(Value::Bool(false)),
        );
    }
    let mut state = PhpArray::new();
    state.insert(key("results"), list(results));
    state.insert(
        key("widgets"),
        sconv(&Value::Array(registry.widgets.clone())),
    );
    state.insert(
        key("controls"),
        sconv(&Value::Array(registry.controls.clone())),
    );
    state.insert(
        key("updates"),
        sconv(&Value::Array(registry.updates.clone())),
    );
    state.insert(key("options"), Value::Array(options));
    state.insert(
        key("sidebars_option"),
        registry.sidebars_widgets_option.clone(),
    );
    state.insert(key("cache"), registry.sidebars_widgets_cache.clone());
    Ok(json!({
        "result": transport(&Value::Array(state)),
        "calls": [],
        "hooks": calls.lock().expect("calls").clone(),
    }))
}
