//! wprs: auto-vector
//! Differential replay for the mutable entity view configuration filter.

use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::class_wp_view_config_data::WpViewConfigData;
use wprs_hooks::core_apis_compat::wp_get_entity_view_config_hook_name;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::{Key, Value};

pub const NAMES: &[&str] = &["WP_View_Config_Data::apply_filters"];

#[derive(Default)]
struct Context {
    hooks: Hooks<Self>,
    trace: Vec<Json>,
}

impl HookContext for Context {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl Context {
    fn record(&mut self, label: &str, data: &Value, entity: &Value) {
        let Value::Object { class, .. } = data else {
            panic!("the filter receives a WP_View_Config_Data object");
        };
        let Value::Array(entity) = entity else {
            panic!("the filter receives entity metadata");
        };
        let field = |name: &[u8]| {
            entity
                .get(&Key::from_bytes(name.to_vec()))
                .expect("entity field")
                .to_string_bytes()
        };
        self.trace.push(json!([
            label,
            self.hooks.current(),
            class,
            String::from_utf8(field(b"kind")).expect("UTF-8 kind"),
            String::from_utf8(field(b"name")).expect("UTF-8 name"),
        ]));
    }
}

pub fn replay(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != NAMES[0] {
        return Err(format!("unknown view config vector: {function}").into());
    }
    let kind = input["kind"].as_str().ok_or("missing entity kind")?;
    let name = input["name"].as_str().ok_or("missing entity name")?;
    let hook = wp_get_entity_view_config_hook_name(kind, name);
    let mut ctx = Context::default();
    if let Some(patch) = input["all_patch"].as_object().cloned() {
        ctx.hooks.add(
            "all",
            "all",
            10,
            Callback {
                accepted_args: 3,
                function: Arc::new(move |ctx, args| {
                    ctx.record("all", &args[1], &args[2]);
                    WpViewConfigData::from_filter_arg(ctx, &args[1])
                        .expect("live configuration")
                        .set(&patch, 1);
                    Value::Null
                }),
            },
        );
    }
    for (index, filter) in input["filters"]
        .as_array()
        .ok_or("missing filters")?
        .iter()
        .enumerate()
    {
        let label = index.to_string();
        let priority = filter["priority"].as_i64().ok_or("missing priority")?;
        let patch = filter["patch"].as_object().ok_or("missing patch")?.clone();
        let return_false = filter["return_false"].as_bool().unwrap_or(false);
        ctx.hooks.add(
            &hook,
            &label.clone(),
            priority,
            Callback {
                accepted_args: 2,
                function: Arc::new(move |ctx, args| {
                    ctx.record(&label, &args[0], &args[1]);
                    WpViewConfigData::from_filter_arg(ctx, &args[0])
                        .expect("live configuration")
                        .merge(&patch, 1);
                    if return_false {
                        Value::Bool(false)
                    } else {
                        args[0].clone()
                    }
                }),
            },
        );
    }
    let mut config = WpViewConfigData::new(input["config"].as_object().ok_or("missing config")?.clone());
    let result = config.apply_filters(&mut ctx, kind, name);
    Ok(json!({
        "result": serde_json::to_string(&result)?,
        "trace": ctx.trace,
        "calls": ctx.hooks.did_filter(&hook),
    }))
}
