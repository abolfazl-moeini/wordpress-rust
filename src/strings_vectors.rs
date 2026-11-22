//! Development replay for the formatting.php string helpers in
//! `wprs_formatting::strings`, with filter observation for the hooked ones.
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_formatting::strings;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::Value;

#[derive(Default)]
struct Context {
    hooks: Hooks<Self>,
    calls: Vec<Json>,
}
impl HookContext for Context {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

fn hex(value: &Json) -> Result<Vec<u8>, String> {
    let input = value.as_str().ok_or("Missing hex input")?;
    if !input.is_ascii() || input.len() % 2 != 0 {
        return Err("Invalid hex input".into());
    }
    (0..input.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&input[i..i + 2], 16).map_err(|_| "Invalid hex input".into()))
        .collect()
}

fn bytes(value: Vec<u8>) -> Json {
    transport(&Value::String(value))
}

fn optional(value: Option<Vec<u8>>) -> Json {
    value.map_or(Json::Null, bytes)
}

pub fn replay(function: &str, program: Json) -> Result<Json, String> {
    let text = || hex(&program["hex"]);
    Ok(match function {
        "trailingslashit" => bytes(strings::trailingslashit(&text()?)),
        "untrailingslashit" => bytes(strings::untrailingslashit(&text()?)),
        "backslashit" => bytes(strings::backslashit(&text()?)),
        "zeroise" => {
            let number = match &program["number"] {
                Json::Number(n) => n
                    .as_i64()
                    .ok_or("zeroise needs an integer")?
                    .to_string()
                    .into_bytes(),
                other => hex(other)?,
            };
            let threshold = program["threshold"].as_i64().ok_or("Missing threshold")?;
            bytes(strings::zeroise(&number, threshold))
        }
        "sanitize_hex_color" => optional(strings::sanitize_hex_color(&text()?)),
        "sanitize_hex_color_no_hash" => optional(strings::sanitize_hex_color_no_hash(&text()?)),
        "maybe_hash_hex_color" => bytes(strings::maybe_hash_hex_color(&text()?)),
        "seems_utf8" => json!(strings::seems_utf8(&text()?)),
        "wp_basename" => bytes(strings::wp_basename(&text()?, &hex(&program["suffix"])?)),
        "url_shorten" => {
            let length = match &program["length"] {
                Json::Null => 35,
                value => value
                    .as_i64()
                    .ok_or("url_shorten needs an integer length")?,
            };
            bytes(strings::url_shorten(&text()?, length))
        }
        "convert_invalid_entities" => {
            bytes(wprs_formatting::comment::convert_invalid_entities(&text()?))
        }
        "remove_accents" => bytes(wprs_formatting::accents::remove_accents(
            &text()?,
            program["locale"].as_str().ok_or("Missing locale")?,
        )),
        "utf8_uri_encode" => bytes(wprs_formatting::accents::utf8_uri_encode(
            &text()?,
            program["length"].as_i64().ok_or("Missing length")?,
            program["ascii"].as_bool().ok_or("Missing ascii flag")?,
        )),
        "_split_str_by_whitespace" => {
            let goal = program["goal"].as_i64().ok_or("Missing goal")?;
            let mut list = wprs_php::PhpArray::new();
            for (i, chunk) in strings::split_str_by_whitespace(&text()?, goal)
                .into_iter()
                .enumerate()
            {
                list.insert(wprs_php::Key::Int(i as i64), Value::String(chunk));
            }
            transport(&Value::Array(list))
        }
        "normalize_whitespace" => bytes(strings::normalize_whitespace(&text()?)),
        "wp_make_link_relative" => bytes(strings::wp_make_link_relative(&text()?)),
        "sanitize_sql_orderby" => match strings::sanitize_sql_orderby(&text()?) {
            Some(value) => bytes(value),
            None => json!(false),
        },
        "wp_html_excerpt" => {
            let count = program["count"].as_i64().ok_or("Missing count")?;
            let more = match &program["more"] {
                Json::Null => Vec::new(),
                value => hex(value)?,
            };
            bytes(
                strings::wp_html_excerpt::<std::convert::Infallible>(&text()?, count, &more)
                    .map_err(|e| e.to_string())?,
            )
        }
        "tag_escape" | "sanitize_mime_type" | "sanitize_locale_name" | "sanitize_key" => {
            let mut ctx = Context::default();
            let replacement = match &program["filter"] {
                Json::Null => None,
                value => Some(Value::String(hex(value)?)),
            };
            ctx.hooks.add(
                function,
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
            let input = text()?;
            let result = match function {
                "tag_escape" => strings::tag_escape(&mut ctx, &input),
                "sanitize_mime_type" => strings::sanitize_mime_type(&mut ctx, &input),
                "sanitize_key" => strings::sanitize_key(&mut ctx, &input),
                _ => strings::sanitize_locale_name(&mut ctx, &input),
            };
            json!({"result": transport(&result), "calls": ctx.calls})
        }
        _ => return Err(format!("Unknown string function {function}")),
    })
}
