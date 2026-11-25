//! Development replay for the wp-includes/deprecated.php wrappers in
//! `wprs_formatting::deprecated`.
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use wprs_formatting::deprecated as d;
use wprs_php::Value;

#[derive(Default)]
struct Context {
    hooks: wprs_hooks::Hooks<Self>,
    protocols: wprs_formatting::protocols::ProtocolState,
    tables: wprs_formatting::entities::EntityTables,
    utf8: Option<bool>,
    calls: Vec<Json>,
    cache: wprs_cache::ObjectCache,
    rows: Vec<(Vec<u8>, Vec<u8>)>,
}
impl wprs_hooks::HookContext for Context {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
        &mut self.hooks
    }
}
impl wprs_formatting::protocols::ProtocolContext for Context {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}
impl wprs_formatting::url::UrlContext for Context {
    fn url_entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.tables
    }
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
impl wprs_formatting::escaping::EscapeContext for Context {
    fn entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.tables
    }
}

impl wprs_options::OptionsContext for Context {
    fn cache(&mut self) -> &mut wprs_cache::ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> wprs_options::Flags {
        wprs_options::Flags::default()
    }
    fn option_rows(
        &mut self,
        _autoload: Option<&[Vec<u8>]>,
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        Ok(Vec::new())
    }
    fn option_rows_named(
        &mut self,
        names: &[Vec<u8>],
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        Ok(self
            .rows
            .iter()
            .filter(|(n, _)| names.contains(n))
            .cloned()
            .collect())
    }
    fn option_value(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, wprs_options::OptionError> {
        Ok(self
            .rows
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone()))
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

fn value_in(value: &Json) -> Result<Value, String> {
    Ok(match value {
        Json::Object(map) if map.contains_key("array") => {
            let mut array = wprs_php::PhpArray::new();
            for entry in map["array"].as_array().ok_or("Bad array")? {
                let key = match value_in(&entry[0])? {
                    Value::Int(n) => wprs_php::Key::Int(n),
                    Value::String(s) => wprs_php::Key::from_bytes(s),
                    _ => return Err("Bad array key".into()),
                };
                array.insert(key, value_in(&entry[1])?);
            }
            Value::Array(array)
        }
        Json::Object(_) => Value::String(hex(&value["hex"])?),
        other => Value::from_json(other.clone()),
    })
}

pub fn replay(function: &str, program: Json) -> Result<Json, String> {
    let mut ctx = Context::default();
    ctx.hooks.add(
        "deprecated_function_run",
        "observer",
        10,
        wprs_hooks::Callback {
            accepted_args: 3,
            function: std::sync::Arc::new(|ctx: &mut Context, args| {
                ctx.calls
                    .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                Value::Null
            }),
        },
    );
    for name in ["home", "blog_public"] {
        if let Some(v) = program[name].as_str() {
            ctx.rows
                .push((name.as_bytes().to_vec(), v.as_bytes().to_vec()));
        }
    }
    let opt = |e: wprs_options::OptionError| e.to_string();
    let text = || hex(&program["hex"]);
    let result = match function {
        "addslashes_gpc" => d::addslashes_gpc(&mut ctx, value_in(&program["value"])?, false),
        "format_to_post" => d::format_to_post(&mut ctx, value_in(&program["value"])?, false),
        "wp_slash_strings_only" => d::wp_slash_strings_only(value_in(&program["value"])?),
        "addslashes_strings_only" => d::addslashes_strings_only(value_in(&program["value"])?),
        "attribute_escape" => d::attribute_escape(&mut ctx, &text()?, false)?,
        "js_escape" => d::js_escape(&mut ctx, &text()?, false)?,
        "like_escape" => Value::String(d::like_escape(&mut ctx, &text()?, false)),
        "wp_kses_js_entities" => Value::String(d::wp_kses_js_entities(&mut ctx, &text()?, false)),
        "clean_url" => d::clean_url(
            &mut ctx,
            Value::String(text()?),
            Value::from_json(program["protocols"].clone()),
            Value::from_json(program["context"].clone()),
            false,
        )?,
        "wp_specialchars" => {
            let args = &program["args"];
            let (quote, charset);
            let extra = if args.is_null() {
                None
            } else {
                quote = Value::from_json(args["quote"].clone());
                charset = Value::from_json(args["charset"].clone());
                Some(d::SpecialcharsArgs {
                    quote_style: &quote,
                    charset: &charset,
                    double_encode: args["double"].as_bool().ok_or("Missing double")?,
                })
            };
            d::wp_specialchars(&mut ctx, &text()?, extra, false)?
        }
        "clean_pre" => {
            let out = if program.get("text").is_some() {
                d::clean_pre(&mut ctx, d::CleanPre::Text(&hex(&program["text"])?), false)
            } else {
                let (m1, m2) = (hex(&program["m1"])?, hex(&program["m2"])?);
                d::clean_pre(&mut ctx, d::CleanPre::Matches(&m1, &m2), false)
            };
            Value::String(out)
        }
        "funky_javascript_fix" => Value::String(d::funky_javascript_fix(
            &mut ctx,
            &text()?,
            program["ie"].as_bool().ok_or("Missing ie")?,
            false,
        )),
        "funky_javascript_callback" => Value::String(d::funky_javascript_callback(&text()?)),
        "wp_timezone_supported" => Value::Bool(d::wp_timezone_supported(&mut ctx, false)),
        "gzip_compression" => Value::Bool(d::gzip_compression(&mut ctx, false)),
        "global_terms_enabled" => Value::Bool(d::global_terms_enabled(&mut ctx, false)),
        "is_comments_popup" => Value::Bool(d::is_comments_popup(&mut ctx, false)),
        "is_plugin_page" => Value::Bool(d::is_plugin_page(
            &mut ctx,
            program["set"].as_bool().ok_or("Missing set")?,
            false,
        )),
        "debug_fopen" => Value::Bool(d::debug_fopen(&mut ctx, false)),
        "debug_fclose" => {
            d::debug_fclose(&mut ctx, false);
            Value::Null
        }
        "debug_fwrite" => d::debug_fwrite(
            &mut ctx,
            &text()?,
            program["debug"].as_bool().ok_or("Missing debug")?,
            false,
        )
        .map_or(Value::Null, Value::String),
        "default_topic_count_text" => d::default_topic_count_text(value_in(&program["value"])?),
        "get_settings" => wprs_options::deprecated::get_settings(
            &mut ctx,
            program["name"].as_str().ok_or("Missing name")?,
            false,
        )
        .map_err(opt)?,
        "noindex" => {
            Value::String(wprs_options::deprecated::noindex(&mut ctx, false).map_err(opt)?)
        }
        "wp_no_robots" => {
            Value::String(wprs_options::deprecated::wp_no_robots(&mut ctx, false).map_err(opt)?)
        }
        "make_url_footnote" => Value::String(
            wprs_options::deprecated::make_url_footnote(&mut ctx, &text()?, false).map_err(opt)?,
        ),
        "wp_convert_bytes_to_hr" => Value::String(d::wp_convert_bytes_to_hr(
            &mut ctx,
            &value_in(&program["n"])?,
            false,
        )),
        "wp_htmledit_pre" => d::wp_htmledit_pre(&mut ctx, &text()?, false)?,
        "wp_richedit_pre" => d::wp_richedit_pre(&mut ctx, &text()?, false)?,
        "popuplinks" => Value::String(d::popuplinks(&mut ctx, &text()?, false)),
        "wp_skip_border_serialization" => Value::Bool(d::wp_skip_border_serialization(
            &mut ctx,
            &value_in(&program["supports"])?,
            false,
        )),
        "wp_skip_spacing_serialization" => Value::Bool(d::wp_skip_spacing_serialization(
            &mut ctx,
            &value_in(&program["supports"])?,
            false,
        )),
        "wp_skip_dimensions_serialization" => Value::Bool(d::wp_skip_dimensions_serialization(
            &mut ctx,
            &value_in(&program["supports"])?,
            false,
        )),
        "wp_tinycolor_bound01" => Value::Float(d::wp_tinycolor_bound01(
            &mut ctx,
            &value_in(&program["n"])?,
            program["max"].as_i64().ok_or("Missing max")?,
            false,
        )),
        "_wp_tinycolor_bound_alpha" => {
            d::wp_tinycolor_bound_alpha(&mut ctx, &value_in(&program["n"])?, false)
        }
        "wp_tinycolor_rgb_to_rgb" => d::wp_tinycolor_rgb_to_rgb(
            &mut ctx,
            &value_in(&program["r"])?,
            &value_in(&program["g"])?,
            &value_in(&program["b"])?,
            false,
        ),
        "wp_tinycolor_hsl_to_rgb" => d::wp_tinycolor_hsl_to_rgb(
            &mut ctx,
            &value_in(&program["h"])?,
            &value_in(&program["s"])?,
            &value_in(&program["l"])?,
            false,
        ),
        "wp_tinycolor_hue_to_rgb" => {
            let f = |key: &str| {
                program[key]
                    .as_f64()
                    .ok_or_else(|| format!("Missing {key}"))
            };
            Value::Float(d::wp_tinycolor_hue_to_rgb(
                &mut ctx,
                f("p")?,
                f("q")?,
                f("t")?,
                false,
            ))
        }
        "wp_tinycolor_string_to_rgb" => {
            d::wp_tinycolor_string_to_rgb(&mut ctx, &text()?, false).unwrap_or(Value::Null)
        }
        other => return Err(format!("Unknown deprecated.php function {other}")),
    };
    Ok(json!({"result": transport(&result), "calls": ctx.calls}))
}
