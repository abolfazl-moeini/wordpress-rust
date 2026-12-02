//! Independent write-time option autoload policy replay.
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext, Hooks, Registry};
use wprs_php::Value;
struct Context {
    hooks: Hooks<Self>,
    calls: Vec<Json>,
}
impl HookContext for Context {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}
pub fn replay(program: Json) -> Result<Json, String> {
    let mut registry = Registry::default();
    wprs_options::register_autoload_filter(&mut registry);
    let mut ctx = Context {
        hooks: Hooks::new(Arc::new(registry)),
        calls: Vec::new(),
    };
    ctx.hooks.add(
        "all",
        "observer",
        10,
        Callback {
            accepted_args: i64::MAX,
            function: Arc::new(|ctx: &mut Context, args| {
                if let Some(Value::String(hook)) = args.first() {
                    let hook = std::str::from_utf8(hook).unwrap();
                    if matches!(
                        hook,
                        "wp_default_autoload_value" | "wp_max_autoloaded_option_size"
                    ) {
                        ctx.calls.push(
                            json!({"hook":hook, "value":crate::option_vectors::transport(&args[1]),
                    "option":crate::option_vectors::transport(&args[2])}),
                        );
                    }
                }
                Value::Null
            }),
        },
    );
    for (i, definition) in program["hooks"]
        .as_array()
        .ok_or("Missing autoload hooks")?
        .iter()
        .enumerate()
    {
        let value = Value::from_json(definition["return"].clone());
        ctx.hooks.add(
            definition["hook"]
                .as_str()
                .ok_or("Missing autoload hook name")?,
            &format!("definition:{i}"),
            definition["priority"].as_i64().unwrap_or(10),
            Callback {
                accepted_args: 1,
                function: Arc::new(move |_, _| value.clone()),
            },
        );
    }
    let mode = Value::from_json(program["autoload"].clone());
    let stored = program["stored"]
        .as_str()
        .ok_or("Missing stored bytes")?
        .as_bytes();
    let result = wprs_options::determine_autoload(
        &mut ctx,
        "subject",
        Value::from_json(program["value"].clone()),
        stored,
        &mode,
    );
    let direct = wprs_options::filter_autoload_size(&mut ctx, mode, "subject", stored);
    Ok(
        json!({"result":result,"direct":crate::option_vectors::transport(&direct),"calls":ctx.calls}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_wordpress_autoload_policy_programs() {
        let document: Json =
            serde_json::from_str(include_str!("../../../../harness/golden/autoload.json")).unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(document["source"], "wp-includes/option.php");
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 192);
        for (i, case) in cases.iter().enumerate() {
            assert_eq!(case["id"], format!("autoload:{i:04}"));
            assert_eq!(
                replay(case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
}
