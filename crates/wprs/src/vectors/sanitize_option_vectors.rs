//! Independent development replay of supported option sanitizer branches.
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::Value;
struct Context {
    hooks: Hooks<Self>,
    utf8: Option<bool>,
    protocols: wprs_formatting::protocols::ProtocolState,
    kses: wprs_formatting::kses::KsesState<<Self as wprs_formatting::utf8::Utf8Context>::Error>,
    entities: wprs_formatting::entities::EntityTables,
    escape_calls: Vec<Json>,
    calls: Vec<Json>,
}
impl wprs_formatting::utf8::Utf8Context for Context {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}
impl wprs_formatting::protocols::ProtocolContext for Context {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}
impl wprs_formatting::url::UrlContext for Context {
    fn url_entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}
impl wprs_formatting::escaping::EscapeContext for Context {
    fn entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}
impl HookContext for Context {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}
pub fn replay(program: Json) -> Result<Json, String> {
    let mut ctx = Context {
        hooks: Hooks::default(),
        utf8: None,
        protocols: Default::default(),
        kses: Default::default(),
        entities: wprs_formatting::entities::EntityTables::default(),
        escape_calls: Vec::new(),
        calls: Vec::new(),
    };
    if program["defaults"].as_bool().unwrap_or(false) {
        let mut registry = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut registry);
        ctx.hooks = Hooks::new(Arc::new(registry));
    }
    if program["observe_escape"].as_bool().unwrap_or(false)
        || program["observe_url"].as_bool().unwrap_or(false)
    {
        let replacement = program.get("escape_filter").cloned().map(Value::from_json);
        ctx.hooks.add(
            if program["observe_url"].as_bool().unwrap_or(false) {
                "clean_url"
            } else {
                "esc_html"
            },
            "escape-observer",
            10,
            Callback {
                accepted_args: if program["observe_url"].as_bool().unwrap_or(false) {
                    3
                } else {
                    2
                },
                function: Arc::new(move |ctx: &mut Context, args| {
                    ctx.escape_calls.push(json!(
                        args.iter()
                            .map(crate::option_vectors::transport)
                            .collect::<Vec<_>>()
                    ));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
    }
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
    let mut output = json!({"result":crate::option_vectors::transport(&result),"calls":ctx.calls});
    if program["observe_escape"].as_bool().unwrap_or(false)
        || program["observe_url"].as_bool().unwrap_or(false)
    {
        output["escape_calls"] = json!(ctx.escape_calls);
    }
    Ok(output)
}
/// Replay the same hook observation contract used by the native email oracle.
pub fn replay_email(function: &str, program: Json) -> Result<Json, String> {
    let mut ctx = Context {
        hooks: Hooks::default(),
        utf8: None,
        protocols: Default::default(),
        kses: Default::default(),
        entities: wprs_formatting::entities::EntityTables::default(),
        escape_calls: Vec::new(),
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

/// Request-state replay: PHP uses a fresh process for each of these programs.
pub fn replay_utf8_request(program: Json) -> Result<Json, String> {
    use wprs_formatting::utf8::{self, Utf8Context};
    struct Request {
        cached: Option<bool>,
        charset: Value,
        reads: usize,
    }
    impl Utf8Context for Request {
        type Error = std::convert::Infallible;
        fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
            &mut self.cached
        }
        fn blog_charset(&mut self) -> Result<Value, Self::Error> {
            self.reads += 1;
            Ok(self.charset.clone())
        }
    }
    let mut ctx = Request {
        cached: None,
        charset: Value::from_json(program["charset"].clone()),
        reads: 0,
    };
    let mut output = Vec::new();
    for action in program["actions"]
        .as_array()
        .ok_or("Missing request actions")?
    {
        if let Some(charset) = action.get("charset") {
            ctx.charset = Value::from_json(charset.clone());
            continue;
        }
        let result = if let Some(slug) = action.get("slug") {
            json!(utf8::is_utf8_charset(&mut ctx, Some(&Value::from_json(slug.clone()))).unwrap())
        } else {
            let hex = action["hex"].as_str().ok_or("Missing request hex input")?;
            if !hex.is_ascii() || hex.len() % 2 != 0 {
                return Err("Invalid hex input".into());
            }
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "Invalid hex input")?;
            let checked = utf8::wp_check_invalid_utf8(
                &mut ctx,
                &bytes,
                action["strip"].as_bool().ok_or("Missing strip flag")?,
            )
            .unwrap();
            json!(
                checked
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            )
        };
        output.push(json!({"result":result,"reads":ctx.reads}));
    }
    Ok(json!(output))
}

/// Replay entity normalization without losing malformed bytes in JSON transport.
pub fn replay_entities(function: &str, program: Json) -> Result<Json, String> {
    use wprs_formatting::entities;
    if function == "valid_unicode" {
        return Ok(json!(entities::valid_unicode(&Value::from_json(program))));
    }
    let hex = program["hex"].as_str().ok_or("Missing entity hex input")?;
    if !hex.is_ascii() || hex.len() % 2 != 0 {
        return Err("Invalid hex input".into());
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid hex input")?;
    let context = program["context"]
        .as_str()
        .ok_or("Missing entity context")?;
    let result = entities::normalize_entities(
        &bytes,
        context.as_bytes(),
        &entities::EntityTables::default(),
    );
    Ok(json!(
        result
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    ))
}

impl wprs_formatting::OptionSanitizeContext for Context {}

impl wprs_formatting::kses::KsesContext for Context {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_wordpress_entities_and_xml_codepoints() {
        for (function, text) in [
            (
                "wp_kses_normalize_entities",
                include_str!("../../../../harness/golden/wp_kses_normalize_entities.json"),
            ),
            (
                "valid_unicode",
                include_str!("../../../../harness/golden/valid_unicode.json"),
            ),
        ] {
            let document: Json = serde_json::from_str(text).unwrap();
            assert_eq!(document["reference_version"], "7.1.4");
            assert_eq!(document["function"], function);
            assert_eq!(
                document["reference"],
                format!("wp-includes/kses.php::{function}")
            );
            let cases = document["cases"].as_array().unwrap();
            assert_eq!(cases.len(), 2048);
            for (i, case) in cases.iter().enumerate() {
                assert_eq!(case["id"], format!("golden:{function}:{i:04}"));
                assert_eq!(
                    replay_entities(function, case["input"].clone()).unwrap(),
                    case["expected"],
                    "{}",
                    case["id"]
                );
            }
        }
    }

    #[test]
    fn pinned_wordpress_request_charset_caching() {
        let document: Json = serde_json::from_str(include_str!(
            "../../../../harness/golden/wp_check_invalid_utf8.json"
        ))
        .unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(document["function"], "wp_check_invalid_utf8");
        assert_eq!(
            document["reference"],
            "wp-includes/formatting.php::wp_check_invalid_utf8"
        );
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 16);
        for (i, case) in cases.iter().enumerate() {
            assert_eq!(case["id"], format!("golden:wp_check_invalid_utf8:{i:04}"));
            assert_eq!(
                replay_utf8_request(case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }

    #[test]
    fn pinned_wordpress_utf8_bytes_and_charset_types() {
        for (function, source, path) in [
            (
                "wp_is_valid_utf8",
                "wp-includes/utf8.php",
                include_str!("../../../../harness/golden/wp_is_valid_utf8.json"),
            ),
            (
                "wp_scrub_utf8",
                "wp-includes/utf8.php",
                include_str!("../../../../harness/golden/wp_scrub_utf8.json"),
            ),
            (
                "_is_utf8_charset",
                "wp-includes/compat.php",
                include_str!("../../../../harness/golden/_is_utf8_charset.json"),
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
                include_str!("../../../../harness/golden/sanitize_email.json"),
            ),
            (
                "is_email",
                include_str!("../../../../harness/golden/is_email.json"),
            ),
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
        let document: Json = serde_json::from_str(include_str!(
            "../../../../harness/golden/sanitize-option.json"
        ))
        .unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(
            document["source"],
            "wp-includes/formatting.php::sanitize_option"
        );
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 2976);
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
