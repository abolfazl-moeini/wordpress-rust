//! Development-only interpreter for shared hook scenarios. The Rust product
//! never reads PHP; the independently generated oracle contains JSON programs.

use serde_json::{Value as Json, json};
use std::{collections::HashMap, sync::Arc};
use wprs_hooks::{Callback, HookContext, Hooks, apply_filters, do_action};
use wprs_php::{Key, PhpArray, Value, encode_stored};

struct Context {
    hooks: Hooks<Self>,
    definitions: HashMap<String, Json>,
    invocations: HashMap<String, u64>,
    calls: Vec<Json>,
    error: Option<String>,
}
impl HookContext for Context {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

fn transport(value: &Value) -> Json {
    let mut list = PhpArray::new();
    list.insert(Key::Int(0), value.clone());
    let json: Json = serde_json::from_slice(
        &encode_stored(&Value::Array(list)).expect("hook corpus uses finite UTF-8 JSON values"),
    )
    .unwrap();
    json[0].clone()
}
fn text<'a>(value: &'a Json, key: &str) -> Result<&'a str, String> {
    value[key]
        .as_str()
        .ok_or_else(|| format!("Missing hook operation field: {key}"))
}
fn execute(ctx: &mut Context, operation: &Json) -> Result<Json, String> {
    let hook = operation["hook"].as_str().unwrap_or("subject");
    let priority = operation["priority"].as_i64().unwrap_or(10);
    Ok(match text(operation, "op")? {
        "add" => {
            let id = text(operation, "callback")?.to_owned();
            let definition = ctx
                .definitions
                .get(&id)
                .cloned()
                .ok_or("Unknown callback ID")?;
            let accepted_args = operation["accepted_args"].as_i64().unwrap_or(1);
            let callback = Callback {
                accepted_args,
                function: Arc::new(move |ctx: &mut Context, args| {
                    let current = ctx.hooks.current().map(str::to_owned);
                    let current_name = current.as_deref().unwrap_or("");
                    let priority = ctx.hooks.current_priority(current_name);
                    ctx.calls.push(json!({"callback":id, "args":args.iter().map(transport).collect::<Vec<_>>(),
                    "current":current.as_ref().map_or(json!(false), |name| json!(name)), "doing":ctx.hooks.doing(None),
                    "actions":ctx.hooks.did_action(current_name), "filters":ctx.hooks.did_filter(current_name),
                    "priority":priority.map_or(json!(false), |priority| json!(priority))}));
                    let count = ctx.invocations.entry(id.clone()).or_default();
                    *count += 1;
                    let run = definition["once"] != true || *count == 1;
                    if run && let Some(operations) = definition["ops"].as_array() {
                        for operation in operations {
                            if let Err(error) = execute(ctx, operation) {
                                ctx.error = Some(error);
                                break;
                            }
                        }
                    }
                    if let Some(value) = definition.get("return") {
                        return Value::from_json(value.clone());
                    }
                    let value = args.first().cloned().unwrap_or(Value::Null);
                    if let Some(append) = definition["append"].as_str() {
                        let mut bytes = match value {
                            Value::Array(_) => b"Array".to_vec(),
                            _ => encode_stored(&value).expect("finite scalar hook test value"),
                        };
                        bytes.extend_from_slice(append.as_bytes());
                        Value::String(bytes)
                    } else {
                        value
                    }
                }),
            };
            json!(
                ctx.hooks
                    .add(hook, text(operation, "callback")?, priority, callback)
            )
        }
        "remove" => json!(
            ctx.hooks
                .remove(hook, text(operation, "callback")?, priority)
        ),
        "remove_all" => json!(ctx.hooks.remove_all(hook, operation["priority"].as_i64())),
        "has" => transport(&ctx.hooks.has(
            hook,
            operation["callback"].as_str(),
            operation["priority"].as_i64(),
        )),
        "filter" => {
            let value = Value::from_json(
                operation
                    .get("value")
                    .cloned()
                    .ok_or("Missing filter value")?,
            );
            let args = arguments(operation);
            transport(&apply_filters(ctx, hook, value, &args))
        }
        "action" => {
            do_action(ctx, hook, &arguments(operation));
            Json::Null
        }
        "current" => ctx.hooks.current().map_or(json!(false), |name| json!(name)),
        "doing" => json!(ctx.hooks.doing(operation["hook"].as_str())),
        "did_action" => json!(ctx.hooks.did_action(hook)),
        "did_filter" => json!(ctx.hooks.did_filter(hook)),
        _ => return Err("Unknown hook test operation".into()),
    })
}
fn arguments(operation: &Json) -> Vec<Value> {
    operation["args"]
        .as_array()
        .map(|args| args.iter().cloned().map(Value::from_json).collect())
        .unwrap_or_default()
}

pub fn replay(program: Json) -> Result<Json, String> {
    let definitions = program["callbacks"]
        .as_array()
        .ok_or("Missing hook definitions")?
        .iter()
        .map(|definition| Ok((text(definition, "id")?.to_owned(), definition.clone())))
        .collect::<Result<_, String>>()?;
    let mut ctx = Context {
        hooks: Hooks::default(),
        definitions,
        invocations: HashMap::new(),
        calls: Vec::new(),
        error: None,
    };
    let mut results = Vec::new();
    for operation in program["ops"].as_array().ok_or("Missing hook operations")? {
        results.push(execute(&mut ctx, operation)?);
        if let Some(error) = ctx.error.take() {
            return Err(error);
        }
    }
    let mut counts = serde_json::Map::new();
    for hook in ["subject", "inner", "all", "missing"] {
        counts.insert(
            hook.into(),
            json!({"actions":ctx.hooks.did_action(hook), "filters":ctx.hooks.did_filter(hook)}),
        );
    }
    Ok(
        json!({"results":results, "calls":ctx.calls, "counts":counts,
        "current":ctx.hooks.current().map_or(json!(false), |name| json!(name)), "doing":ctx.hooks.doing(None)}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_wordpress_hook_programs() {
        let document: Json =
            serde_json::from_str(include_str!("../../../../harness/golden/hooks.json")).unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 212);
        for (index, case) in cases.iter().enumerate() {
            assert_eq!(case["id"], format!("hooks:{index:04}"));
            assert_eq!(
                replay(case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
}
