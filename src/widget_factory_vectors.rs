//! Differential vector replay for `WP_Widget_Factory` (golden files from
//! `harness/php/comment-golden.php`, `wprs_widget_factory_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::rest_server_vectors::sconv;
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::cell::RefCell;
use std::rc::Rc;
use wprs_model::widget_class::WpWidget;
use wprs_model::widget_factory::{WidgetFactory, WidgetHandle};
use wprs_model::widgets_api::{WidgetArgs, WidgetRegistry, wp_register_sidebar_widget};
use wprs_php::{Key, PhpArray, Value};

const CLASSES: [&str; 2] = ["Wprs_Test_Widget", "Wprs_Default_Widget"];
const OPTIONS: [&str; 6] = [
    "widget_wprs_fa",
    "widget_wprs_fb",
    "widget_wprs_a",
    "widget_wprs_b",
    "widget_wprs_x",
    "widget_wprs_test_widget",
];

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

/// `new Wprs_Factory_A()` / `new Wprs_Factory_B()`.
fn make_class(ctx: &mut CommentVecCtx, class: &[u8]) -> Result<WidgetHandle, String> {
    let widget = match class {
        b"Wprs_Factory_A" => WpWidget::new(
            ctx,
            "Wprs_Factory_A",
            &text(b"wprs_fa"),
            &text(b"FA"),
            &Value::Array(PhpArray::new()),
            &Value::Array(PhpArray::new()),
        ),
        b"Wprs_Factory_B" => {
            let mut options = PhpArray::new();
            options.insert(key("classname"), text(b"fb"));
            WpWidget::new(
                ctx,
                "Wprs_Factory_B",
                &text(b"wprs_fb"),
                &text(b"FB"),
                &Value::Array(options),
                &Value::Array(PhpArray::new()),
            )
        }
        other => return Err(format!("unknown class {}", String::from_utf8_lossy(other))),
    };
    Ok(Rc::new(RefCell::new(widget)))
}

fn mark(handle: &WidgetHandle, objects: &[WidgetHandle]) -> Value {
    let mut out = PhpArray::new();
    let id = match objects.iter().position(|o| Rc::ptr_eq(o, handle)) {
        Some(i) => Value::Int(i as i64),
        None => Value::String(handle.borrow().id_base.clone()),
    };
    out.insert(key("__widget"), id);
    Value::Array(out)
}

pub fn replay(input: &Json) -> Result<Json, String> {
    let mut ctx = CommentVecCtx::default();
    let mut registry = WidgetRegistry::default();
    let mut factory: Option<WidgetFactory> = None;
    let mut objects: Vec<WidgetHandle> = Vec::new();
    let mut results = Vec::new();
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let index = |i: usize| match arg(i) {
            Value::Int(n) => Ok(n as usize),
            _ => Err("index".to_string()),
        };
        let mut result = Value::Null;
        if name == "factory_new" {
            factory = Some(WidgetFactory::new());
        } else if name == "new" {
            let class = index(0)?;
            let widget = WpWidget::new(
                &mut ctx,
                CLASSES[class],
                &arg(1),
                &arg(2),
                &Value::Array(PhpArray::new()),
                &Value::Array(PhpArray::new()),
            );
            objects.push(Rc::new(RefCell::new(widget)));
        } else if name == "set_option" {
            registry
                .options
                .insert(Key::from_bytes(arg(0).to_string_bytes()), arg(1));
        } else if name == "preregister" {
            let is_callable = |v: &Value| matches!(v, Value::String(s) if s == b"wprs_wcb_a");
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
                &is_callable,
            );
        } else {
            let factory = factory.as_mut().ok_or("no factory")?;
            result = match name {
                "register_obj" => {
                    let i = index(0)?;
                    factory.register_object(objects.get(i).ok_or("object")?, i as u64);
                    Value::Null
                }
                "register_class" => {
                    let class = arg(0).to_string_bytes();
                    let instance = make_class(&mut ctx, &class)?;
                    factory.register_class(&class, instance);
                    Value::Null
                }
                "unregister_obj" => {
                    factory.unregister_object(index(0)? as u64);
                    Value::Null
                }
                "unregister_class" => {
                    factory.unregister_class(&arg(0).to_string_bytes());
                    Value::Null
                }
                "factory_php4" => {
                    // WP_Widget_Factory::WP_Widget_Factory(): _deprecated_constructor(),
                    // then __construct() (which only re-adds the widgets_init action).
                    let seen: std::sync::Arc<std::sync::Mutex<Vec<Value>>> = Default::default();
                    let sink = std::sync::Arc::clone(&seen);
                    ctx.hooks.add(
                        "deprecated_constructor_run",
                        "oracle_php4",
                        10,
                        wprs_hooks::Callback {
                            function: std::sync::Arc::new(move |_, args| {
                                let mut row = PhpArray::new();
                                for (i, v) in args.iter().take(3).enumerate() {
                                    row.insert(Key::Int(i as i64), v.clone());
                                }
                                sink.lock().expect("seen").push(Value::Array(row));
                                Value::Null
                            }),
                            accepted_args: 3,
                        },
                    );
                    wprs_hooks::deprecated_constructor(
                        &mut ctx,
                        b"WP_Widget_Factory",
                        b"4.3.0",
                        b"",
                        false,
                    );
                    let mut out = PhpArray::new();
                    for (i, v) in seen.lock().expect("seen").iter().enumerate() {
                        out.insert(Key::Int(i as i64), v.clone());
                    }
                    Value::Array(out)
                }
                "register_widgets" => {
                    factory.register_widgets(&mut ctx, &mut registry);
                    Value::Null
                }
                "do_init" => {
                    if factory.actions.iter().any(|(hook, _, method)| {
                        *hook == "widgets_init" && *method == "_register_widgets"
                    }) {
                        registry.widgets_init_done = true;
                        factory.register_widgets(&mut ctx, &mut registry);
                    }
                    Value::Null
                }
                "has_init" => factory
                    .actions
                    .iter()
                    .find(|(hook, _, method)| {
                        *hook == "widgets_init" && *method == "_register_widgets"
                    })
                    .map_or(Value::Bool(false), |(_, priority, _)| Value::Int(*priority)),
                "get_widget_key" => Value::String(factory.get_widget_key(&arg(0))),
                "get_widget_object" => factory
                    .get_widget_object(&arg(0))
                    .map_or(Value::Null, |h| mark(&h, &objects)),
                "dump" => {
                    let keys = factory
                        .widgets
                        .iter()
                        .map(|(k, _)| match k {
                            Key::Int(n) => Value::Int(*n),
                            Key::String(s) => Value::String(s.clone()),
                        })
                        .collect();
                    let bases = factory
                        .widgets
                        .iter()
                        .map(|(_, w)| Value::String(w.borrow().id_base.clone()))
                        .collect();
                    let mut out = PhpArray::new();
                    out.insert(key("keys"), list(keys));
                    out.insert(key("bases"), list(bases));
                    Value::Array(out)
                }
                other => return Err(format!("unknown factory op {other}")),
            };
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
    state.insert(key("cache"), registry.sidebars_widgets_cache.clone());
    Ok(json!({"result": transport(&Value::Array(state)), "calls": []}))
}
