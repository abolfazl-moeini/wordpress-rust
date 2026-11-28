//! Differential vector replay for widgets.php `register_widget`, `unregister_widget`,
//! `the_widget` and `dynamic_sidebar` (`wprs_widget_runtime_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::rest_server_vectors::sconv;
use crate::url_vectors::transport;
use crate::widget_class_vectors::TestBehavior;
use serde_json::{Value as Json, json};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_model::widget_class::{WidgetBehavior, WpWidget};
use wprs_model::widget_factory::{WidgetFactory, WidgetHandle};
use wprs_model::widget_runtime::{
    dynamic_sidebar, register_widget_class, the_widget, unregister_widget_class,
};
use wprs_model::widgets_api::{
    WidgetArgs, WidgetRegistry, register_sidebar, wp_register_sidebar_widget,
};
use wprs_php::{Key, PhpArray, Value};

const OPTIONS: [&str; 2] = ["widget_wprs_da", "widget_wprs_db"];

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

fn make_class(ctx: &mut CommentVecCtx, class: &[u8]) -> Option<WidgetHandle> {
    let empty = Value::Array(PhpArray::new());
    let widget = match class {
        b"Wprs_Dyn_A" => WpWidget::new(
            ctx,
            "Wprs_Dyn_A",
            &text(b"wprs_da"),
            &text(b"Dyn A"),
            &empty,
            &empty,
        ),
        b"Wprs_Dyn_B" => {
            let mut options = PhpArray::new();
            options.insert(key("classname"), text(b"dyn-b"));
            WpWidget::new(
                ctx,
                "Wprs_Dyn_B",
                &text(b"wprs_db"),
                &text(b"Dyn B"),
                &Value::Array(options),
                &empty,
            )
        }
        _ => return None,
    };
    Some(Rc::new(RefCell::new(widget)))
}

fn behavior(_: &WpWidget) -> &'static dyn WidgetBehavior {
    &TestBehavior
}

fn field_text(value: Option<&Value>, name: &str) -> Vec<u8> {
    match value {
        Some(Value::Array(a)) => a
            .get_bytes(name.as_bytes())
            .filter(|v| !matches!(v, Value::Null))
            .map_or_else(Vec::new, Value::to_string_bytes),
        _ => Vec::new(),
    }
}

/// The oracle's `wprs_dyn_cb( ...$p )`.
fn dyn_cb(params: &[Value]) -> Vec<u8> {
    let first = params.first();
    let number = match params.get(1) {
        Some(Value::Array(a)) => a
            .get_bytes(b"number")
            .filter(|v| !matches!(v, Value::Null))
            .map_or_else(|| b"-".to_vec(), Value::to_string_bytes),
        _ => b"-".to_vec(),
    };
    [
        b"<cb ".as_slice(),
        &field_text(first, "before_widget"),
        b"|",
        &field_text(first, "widget_id"),
        b"|",
        &field_text(first, "widget_name"),
        b"|",
        params.len().to_string().as_bytes(),
        b"|",
        &number,
        b"|",
        &field_text(first, "after_widget"),
        b">",
    ]
    .concat()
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
            "dynamic_sidebar_params" | "dynamic_sidebar" => 1,
            "the_widget" | "widget_display_callback" | "doing_it_wrong_run" => 3,
            _ => 2,
        };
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
                    sink.lock().expect("calls").push(json!([name, seen]));
                    ret.clone()
                        .unwrap_or_else(|| args.first().cloned().unwrap_or(Value::Null))
                }),
                accepted_args: accepted as i64,
            },
        );
    }
    let mut registry = WidgetRegistry::default();
    let mut factory = WidgetFactory::new();
    let mut results = Vec::new();
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let result = match name {
            "register_sidebar" => {
                register_sidebar(&mut ctx, &mut registry, &arg(0));
                Value::Null
            }
            "set_option" => {
                registry
                    .options
                    .insert(Key::from_bytes(arg(0).to_string_bytes()), arg(1));
                Value::Null
            }
            "set_sidebars" => {
                registry.sidebars_widgets_option = arg(0);
                Value::Null
            }
            "register_widget" => {
                let class = arg(0).to_string_bytes();
                let made = make_class(&mut ctx, &class).ok_or("class")?;
                register_widget_class(&mut factory, &class, made);
                Value::Null
            }
            "unregister_widget" => {
                unregister_widget_class(&mut factory, &arg(0).to_string_bytes());
                Value::Null
            }
            "init" => {
                factory.register_widgets(&mut ctx, &mut registry);
                Value::Null
            }
            "preregister" => {
                let is_callable = |v: &Value| matches!(v, Value::String(s) if s == b"wprs_dyn_cb" || s == b"wprs_wcb_a");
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
                    &is_callable,
                );
                Value::Null
            }
            "keys" => list(
                factory
                    .widgets
                    .iter()
                    .map(|(k, _)| match k {
                        Key::Int(n) => Value::Int(*n),
                        Key::String(s) => Value::String(s.clone()),
                    })
                    .collect(),
            ),
            "dynamic_sidebar" => {
                let factory_ref = &factory;
                let mut invoke = |ctx: &mut CommentVecCtx,
                                  registry: &mut WidgetRegistry,
                                  callback: &Value,
                                  params: &[Value]|
                 -> Option<Vec<u8>> {
                    match callback {
                        Value::String(s) if s == b"wprs_dyn_cb" => Some(dyn_cb(params)),
                        Value::String(s) if s == b"wprs_wcb_a" => Some(Vec::new()),
                        Value::Array(cb) => {
                            let class = match cb.get(&Key::Int(0)) {
                                Some(Value::Object { class, .. }) => class.clone(),
                                _ => return None,
                            };
                            let handle = factory_ref
                                .widgets
                                .iter()
                                .find(|(_, w)| w.borrow().class == class)
                                .map(|(_, w)| Rc::clone(w))?;
                            let args = params.first().cloned().unwrap_or(Value::Null);
                            let widget_args = params.get(1).cloned().unwrap_or(Value::Int(1));
                            let out = handle.borrow_mut().display_callback(
                                ctx,
                                registry,
                                &TestBehavior,
                                &args,
                                &widget_args,
                            );
                            Some(out)
                        }
                        _ => None,
                    }
                };
                let (ret, out) = dynamic_sidebar(&mut ctx, &mut registry, &arg(0), &mut invoke)
                    .map_err(|e| format!("{e:?}"))?;
                list(vec![Value::String(out), ret])
            }
            "the_widget" => Value::String(
                the_widget(&mut ctx, &factory, &arg(0), &arg(1), &arg(2), &behavior)
                    .map_err(|e| format!("{e:?}"))?,
            ),
            other => return Err(format!("unknown runtime op {other}")),
        };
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
    state.insert(key("options"), Value::Array(options));
    state.insert(key("cache"), registry.sidebars_widgets_cache.clone());
    Ok(json!({
        "result": transport(&Value::Array(state)),
        "calls": [],
        "hooks": calls.lock().expect("calls").clone(),
    }))
}
