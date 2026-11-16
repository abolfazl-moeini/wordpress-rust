//! Independent development replay of supported option sanitizer branches.
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext, Hooks};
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
    let mut ctx = Context {
        hooks: Hooks::default(),
        calls: Vec::new(),
    };
    let name = program["name"].as_str().ok_or("Missing option name")?;
    let replacement = program.get("filter").cloned().map(Value::from_json);
    ctx.hooks.add(
        &format!("sanitize_option_{name}"),
        "observer",
        10,
        Callback {
            accepted_args: 3,
            function: Arc::new(move |ctx: &mut Context, args| {
                ctx.calls.push(json!(
                    args.iter()
                        .map(crate::option_vectors::transport)
                        .collect::<Vec<_>>()
                ));
                replacement.clone().unwrap_or_else(|| args[0].clone())
            }),
        },
    );
    let result = wprs_formatting::sanitize_option(
        &mut ctx,
        name,
        Value::from_json(program["value"].clone()),
    )
    .map_err(|e| e.to_string())?;
    Ok(json!({"result":crate::option_vectors::transport(&result),"calls":ctx.calls}))
}
/// Replay the same hook observation contract used by the native email oracle.
pub fn replay_email(function: &str, program: Json) -> Result<Json, String> {
    let mut ctx = Context {
        hooks: Hooks::default(),
        calls: Vec::new(),
    };
    let replacement = program.get("filter").cloned().map(Value::from_json);
    ctx.hooks.add(
        function,
        "observer",
        10,
        Callback {
            accepted_args: 3,
            function: Arc::new(move |ctx: &mut Context, args| {
                ctx.calls.push(json!(
                    args.iter()
                        .map(crate::option_vectors::transport)
                        .collect::<Vec<_>>()
                ));
                replacement.clone().unwrap_or_else(|| args[0].clone())
            }),
        },
    );
    let email = program["email"]
        .as_str()
        .ok_or("Missing email string")?
        .as_bytes();
    let result = match function {
        "sanitize_email" => wprs_formatting::email::sanitize_email(&mut ctx, email),
        "is_email" => wprs_formatting::email::is_email(&mut ctx, email),
        _ => return Err("Unknown email function".into()),
    };
    Ok(json!({"result": crate::option_vectors::transport(&result), "calls": ctx.calls}))
}

/// Hex transport preserves arbitrary malformed input and repaired bytes exactly.
pub fn replay_utf8(function: &str, program: Json) -> Result<Json, String> {
    use wprs_formatting::utf8;
    if function == "_is_utf8_charset" {
        return Ok(json!(utf8::is_utf8_charset_slug(&Value::from_json(
            program
        ))));
    }
    let hex = program.as_str().ok_or("UTF-8 vector must be hex text")?;
    if !hex.is_ascii() || hex.len() % 2 != 0 {
        return Err("Invalid hex input".into());
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid hex input")?;
    match function {
        "wp_is_valid_utf8" => Ok(json!(utf8::wp_is_valid_utf8(&bytes))),
        "wp_scrub_utf8" => Ok(json!(
            utf8::wp_scrub_utf8(&bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        )),
        _ => Err("Unknown UTF-8 function".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_wordpress_utf8_bytes_and_charset_types() {
        for (function, source, path) in [
            (
                "wp_is_valid_utf8",
                "wp-includes/utf8.php",
                include_str!("../harness/golden/wp_is_valid_utf8.json"),
            ),
            (
                "wp_scrub_utf8",
                "wp-includes/utf8.php",
                include_str!("../harness/golden/wp_scrub_utf8.json"),
            ),
            (
                "_is_utf8_charset",
                "wp-includes/compat.php",
                include_str!("../harness/golden/_is_utf8_charset.json"),
            ),
        ] {
            let document: Json = serde_json::from_str(path).unwrap();
            assert_eq!(document["reference_version"], "7.1.4");
            assert_eq!(document["function"], function);
            assert_eq!(document["reference"], format!("{source}::{function}"));
            let cases = document["cases"].as_array().unwrap();
            assert_eq!(cases.len(), 2048);
            for (i, case) in cases.iter().enumerate() {
                assert_eq!(case["id"], format!("golden:{function}:{i:04}"));
                assert_eq!(
                    replay_utf8(function, case["input"].clone()).unwrap(),
                    case["expected"],
                    "{}",
                    case["id"]
                );
            }
        }
    }

    #[test]
    fn pinned_wordpress_email_functions_and_hook_contexts() {
        for (function, source) in [
            (
                "sanitize_email",
                include_str!("../harness/golden/sanitize_email.json"),
            ),
            ("is_email", include_str!("../harness/golden/is_email.json")),
        ] {
            let document: Json = serde_json::from_str(source).unwrap();
            assert_eq!(document["reference_version"], "7.1.4");
            assert_eq!(document["function"], function);
            assert_eq!(
                document["reference"],
                format!("wp-includes/formatting.php::{function}")
            );
            let cases = document["cases"].as_array().unwrap();
            assert_eq!(cases.len(), 2048);
            for (index, case) in cases.iter().enumerate() {
                assert_eq!(case["id"], format!("golden:{function}:{index:04}"));
                assert_eq!(
                    replay_email(function, case["input"].clone()).unwrap(),
                    case["expected"],
                    "{}",
                    case["id"]
                );
            }
        }
    }

    #[test]
    fn pinned_wordpress_option_sanitizer_programs() {
        let document: Json =
            serde_json::from_str(include_str!("../harness/golden/sanitize-option.json")).unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(
            document["source"],
            "wp-includes/formatting.php::sanitize_option"
        );
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 2080);
        for (i, case) in cases.iter().enumerate() {
            assert_eq!(case["id"], format!("sanitize-option:{i:04}"));
            assert_eq!(
                replay(case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
}
