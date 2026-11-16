//! Development replay for byte-preserving HTML escaping and filter observation.
use serde_json::{Value as Json, json};
use std::{convert::Infallible, sync::Arc};
use wprs_formatting::{entities::EntityTables, escaping, utf8::Utf8Context};
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::Value;

struct Context {
    hooks: Hooks<Self>,
    charset: Value,
    utf8: Option<bool>,
    tables: EntityTables,
    calls: Vec<Json>,
}
impl HookContext for Context {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}
impl Utf8Context for Context {
    type Error = Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(self.charset.clone())
    }
}
impl escaping::EscapeContext for Context {
    fn entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn transport(value: &Value) -> Json {
    match value {
        Value::String(bytes) => json!({"bytes":hex(bytes)}),
        other => json!({"value":crate::option_vectors::transport(other)}),
    }
}
fn bytes(value: &Json) -> Result<Vec<u8>, String> {
    let input = value.as_str().ok_or("Missing escaping hex input")?;
    if !input.is_ascii() || input.len() % 2 != 0 {
        return Err("Invalid hex input".into());
    }
    (0..input.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&input[i..i + 2], 16).map_err(|_| "Invalid hex input".into()))
        .collect()
}
pub fn replay(function: &str, program: Json) -> Result<Json, String> {
    let mut ctx = Context {
        hooks: Hooks::default(),
        charset: Value::String(b"UTF-8".to_vec()),
        utf8: None,
        tables: EntityTables::default(),
        calls: Vec::new(),
    };
    if function == "_canonical_charset" {
        return Ok(crate::option_vectors::transport(
            &escaping::canonical_charset(&mut ctx, &Value::from_json(program))
                .map_err(|e| e.to_string())?,
        ));
    }
    if function == "_wp_specialchars" {
        let text = bytes(&program["hex"])?;
        return Ok(json!(hex(&escaping::specialchars(
            &mut ctx,
            &text,
            &Value::from_json(program["quote"].clone()),
            &Value::from_json(program["charset"].clone()),
            program["double"]
                .as_bool()
                .ok_or("Missing double-encoding flag")?
        )
        .map_err(|e| e.to_string())?)));
    }
    let text = if let Some(value) = program.get("value") {
        Value::from_json(value.clone())
    } else {
        Value::String(bytes(&program["hex"])?)
    };
    let hook = match function {
        "esc_html" => "esc_html",
        "esc_attr" => "attribute_escape",
        _ => return Err("Unknown escaping function".into()),
    };
    let replacement = program.get("filter").cloned().map(Value::from_json);
    ctx.hooks.add(
        hook,
        "observer",
        10,
        Callback {
            accepted_args: 2,
            function: Arc::new(move |ctx: &mut Context, args| {
                ctx.calls
                    .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                replacement.clone().unwrap_or_else(|| args[0].clone())
            }),
        },
    );
    let result = if function == "esc_html" {
        escaping::esc_html_value(&mut ctx, text)
    } else {
        escaping::esc_attr_value(&mut ctx, text)
    }
    .map_err(|e| e.to_string())?;
    Ok(json!({"result":transport(&result),"calls":ctx.calls}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_wordpress_html_escaping_and_filters() {
        for (function, source, count, text) in [
            (
                "_canonical_charset",
                "functions.php",
                2048,
                include_str!("../harness/golden/_canonical_charset.json"),
            ),
            (
                "_wp_specialchars",
                "formatting.php",
                4096,
                include_str!("../harness/golden/_wp_specialchars.json"),
            ),
            (
                "esc_html",
                "formatting.php",
                2080,
                include_str!("../harness/golden/esc_html.json"),
            ),
            (
                "esc_attr",
                "formatting.php",
                2080,
                include_str!("../harness/golden/esc_attr.json"),
            ),
        ] {
            let document: Json = serde_json::from_str(text).unwrap();
            assert_eq!(document["reference_version"], "7.1.4");
            assert_eq!(document["function"], function);
            assert_eq!(
                document["reference"],
                format!("wp-includes/{source}::{function}")
            );
            let cases = document["cases"].as_array().unwrap();
            assert_eq!(cases.len(), count);
            for (i, case) in cases.iter().enumerate() {
                assert_eq!(case["id"], format!("golden:{function}:{i:04}"));
                assert_eq!(
                    replay(function, case["input"].clone()).unwrap(),
                    case["expected"],
                    "{}",
                    case["id"]
                );
            }
        }
    }
}
