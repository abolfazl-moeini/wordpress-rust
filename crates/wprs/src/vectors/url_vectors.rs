//! Development-only URL oracle replay. Byte transport preserves malformed UTF-8.
use serde_json::{Value as Json, json};
use wprs_php::{Key, Value};
pub fn bytes(value: &Json) -> Result<Vec<u8>, String> {
    let hex = value.as_str().ok_or("Missing URL hex input")?;
    if !hex.is_ascii() || hex.len() % 2 != 0 {
        return Err("Invalid hex input".into());
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| "Invalid hex input".into()))
        .collect()
}
pub fn transport(value: &Value) -> Json {
    stacker::maybe_grow(64 * 1024, 2 * 1024 * 1024, || transport_inner(value))
}
fn transport_inner(value: &Value) -> Json {
    match value {
        Value::Float(n) if !n.is_finite() => {
            json!({"float":if n.is_nan() {"NAN"} else if n.is_sign_negative() {"-INF"} else {"INF"}})
        }
        Value::String(bytes) => {
            json!({"bytes":bytes.iter().map(|b|format!("{b:02x}")).collect::<String>()})
        }
        Value::Array(array) => {
            let entries = array
                .iter()
                .map(|(key, value)| {
                    let key = match key {
                        Key::Int(value) => json!(value),
                        Key::String(bytes) => transport(&Value::String(bytes.clone())),
                    };
                    Json::Array(vec![key, transport(value)])
                })
                .collect();
            let mut object = serde_json::Map::new();
            object.insert("array".into(), Json::Array(entries));
            Json::Object(object)
        }
        other => crate::option_vectors::transport(other),
    }
}
#[derive(Default)]
pub(crate) struct Context {
    hooks: wprs_hooks::Hooks<Self>,
    protocols: wprs_formatting::protocols::ProtocolState,
    kses: wprs_formatting::kses::KsesState<<Self as wprs_formatting::utf8::Utf8Context>::Error>,
    tables: wprs_formatting::entities::EntityTables,
    utf8: Option<bool>,
    calls: Vec<Json>,
    error: Option<String>,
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
fn replay_escape(function: &str, program: Json) -> Result<Json, String> {
    let mut ctx = Context::default();
    let replacement = program.get("filter").cloned().map(Value::from_json);
    ctx.hooks.add(
        "clean_url",
        "observer",
        10,
        wprs_hooks::Callback {
            accepted_args: 3,
            function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                ctx.calls
                    .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                replacement.clone().unwrap_or_else(|| args[0].clone())
            }),
        },
    );
    let url = Value::String(bytes(&program["hex"])?);
    let protocols = Value::from_json(program["protocols"].clone());
    use wprs_formatting::url;
    let result = match function {
        "esc_url" => url::esc_url(
            &mut ctx,
            url,
            protocols,
            Value::from_json(program["context"].clone()),
        ),
        "sanitize_url" => url::sanitize_url(&mut ctx, url, protocols),
        "esc_url_raw" => url::esc_url_raw(&mut ctx, url, protocols),
        _ => return Err("Unknown escaping function".into()),
    }
    .map_err(|e| e.to_string())?;
    Ok(json!({"result":transport(&result), "calls":ctx.calls}))
}
/// wp_rel_*: wp_internal_hosts is replaced by the fixed list the PHP oracle
/// installs, so the home host (instance-specific there) never decides a case.
fn replay_rel(function: &str, program: &Json) -> Result<Json, String> {
    use wprs_formatting::rel;
    let mut ctx = Context::default();
    ctx.hooks.add(
        "wp_internal_hosts",
        "fixed",
        10,
        wprs_hooks::Callback {
            accepted_args: 1,
            function: std::sync::Arc::new(|_: &mut Context, _| {
                let mut hosts = wprs_php::PhpArray::new();
                for (i, host) in ["Internal.TEST", "sub.internal.test", "internal.test", ""]
                    .into_iter()
                    .enumerate()
                {
                    hosts.insert(Key::Int(i as i64), Value::String(host.as_bytes().to_vec()));
                }
                Value::Array(hosts)
            }),
        },
    );
    let mut home = |_: &mut Context| Ok::<_, String>(b"http://home.test/".to_vec());
    let text = bytes(&program["hex"])?;
    let result = match function {
        "wp_rel_callback" => {
            rel::wp_rel_callback(&mut ctx, &text, &bytes(&program["rel"])?, &mut home)
        }
        "wp_rel_nofollow_callback" => rel::wp_rel_nofollow_callback(&mut ctx, &text, &mut home),
        "wp_rel_nofollow" => rel::wp_rel_nofollow(&mut ctx, &text, &mut home),
        _ => rel::wp_rel_ugc(&mut ctx, &text, &mut home),
    }
    .map_err(|e| e.to_string())?;
    Ok(transport(&Value::String(result)))
}
/// Inverse of `transport` for the deep-mapping inputs.
fn untransport(value: &Json) -> Result<Value, String> {
    if let Some(hex) = value.get("bytes") {
        return Ok(Value::String(bytes(hex)?));
    }
    if let Some(entries) = value.get("array").and_then(Json::as_array) {
        let mut array = wprs_php::PhpArray::new();
        for entry in entries {
            let key = match untransport(&entry[0])? {
                Value::Int(n) => Key::Int(n),
                Value::String(b) => Key::from_bytes(b),
                _ => return Err("Invalid array key".into()),
            };
            array.insert(key, untransport(&entry[1])?);
        }
        return Ok(Value::Array(array));
    }
    Ok(Value::from_json(value.clone()))
}

fn replay_deep(function: &str, program: &Json) -> Option<Result<Json, String>> {
    use wprs_formatting::deep;
    let apply: fn(Value) -> Value = match function {
        "wp_slash" => deep::wp_slash,
        "wp_unslash" => deep::wp_unslash,
        "stripslashes_deep" => deep::stripslashes_deep,
        "stripslashes_from_strings_only" => deep::stripslashes_from_strings_only,
        "urlencode_deep" => deep::urlencode_deep,
        "rawurlencode_deep" => deep::rawurlencode_deep,
        "urldecode_deep" => deep::urldecode_deep,
        "map_deep" => |v| v,
        _ => return None,
    };
    Some((|| {
        let value = untransport(&program["value"])?;
        if function != "map_deep" {
            return Ok(transport(&apply(value)));
        }
        let callback: fn(Value) -> Value = match program["callback"].as_str() {
            Some("absint") => |v| wprs_php::absint(&v),
            Some("rawurlencode") => deep::rawurlencode_deep,
            Some("urldecode") => deep::urldecode_deep,
            Some("stripslashes_from_strings_only") => deep::stripslashes_from_strings_only,
            Some("wp_slash") => deep::wp_slash,
            _ => return Err("Unknown map_deep callback".into()),
        };
        Ok(transport(&deep::map_deep(value, &mut |v| callback(v))))
    })())
}

fn replay_protocols(program: Json) -> Result<Json, String> {
    let mut ctx = Context::default();
    let mut replacement: Option<Value> = None;
    let mut out = Vec::new();
    for action in program.as_array().ok_or("Missing protocol actions")? {
        if let Some(value) = action.get("filter") {
            replacement = Some(Value::from_json(value.clone()));
        } else if action.get("reset").is_some() {
            replacement = None;
        } else if action.get("loaded").is_some() {
            wprs_hooks::do_action(&mut ctx, "wp_loaded", &[]);
        } else {
            let replacement = replacement.clone();
            ctx.hooks.add(
                "kses_allowed_protocols",
                "observer",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        ctx.calls.push(transport(&args[0]));
                        replacement.clone().unwrap_or_else(|| args[0].clone())
                    }),
                },
            );
            let result = wprs_formatting::protocols::allowed_protocols(&mut ctx)
                .map_err(|e| e.to_string())?;
            out.push(json!({"result": transport(&Value::Array(result)), "calls":ctx.calls}));
        }
    }
    Ok(json!(out))
}
pub fn replay(function: &str, program: Json) -> Result<Json, String> {
    if function == "wp_allowed_protocols" {
        return replay_protocols(program);
    }
    if matches!(function, "esc_url" | "sanitize_url" | "esc_url_raw") {
        return replay_escape(function, program);
    }
    if function == "wp_kses_data" {
        let mut ctx = Context::default();
        if program["defaults"].as_bool().unwrap_or(false) {
            let mut registry = wprs_hooks::Registry::default();
            wprs_formatting::kses::register_defaults(&mut registry);
            ctx.hooks = wprs_hooks::Hooks::new(std::sync::Arc::new(registry));
        }
        wprs_hooks::do_action(&mut ctx, "wp_loaded", &[]);
        for (hook, field) in [
            ("kses_allowed_protocols", "protocols"),
            ("pre_kses", "pre"),
            ("wp_kses_allowed_html", "tags"),
            ("wp_kses_uri_attributes", "uris"),
        ] {
            let replacement = program.get(field).cloned().map(Value::from_json);
            ctx.hooks.add(
                hook,
                "observer",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        ctx.calls.push(json!([
                            hook,
                            args.iter().map(transport).collect::<Vec<_>>()
                        ]));
                        replacement.clone().unwrap_or_else(|| args[0].clone())
                    }),
                },
            );
        }
        let text = bytes(&program["hex"])?;
        let result = if let Some(name) = program["context"].as_str() {
            ctx.hooks.add(
                name,
                "pipeline",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|ctx: &mut Context, args| {
                        let Value::String(text) = &args[0] else {
                            unreachable!()
                        };
                        match wprs_formatting::kses::data(ctx, text) {
                            Ok(bytes) => Value::String(bytes),
                            Err(error) => {
                                ctx.error = Some(error.to_string());
                                Value::Null
                            }
                        }
                    }),
                },
            );
            let result = wprs_hooks::apply_filters(&mut ctx, name, Value::String(text), &[]);
            if let Some(error) = ctx.error {
                return Err(error);
            }
            result
        } else {
            Value::String(wprs_formatting::kses::data(&mut ctx, &text).map_err(|e| e.to_string())?)
        };
        return Ok(json!({"result":transport(&result), "calls":ctx.calls}));
    }
    if function == "wp_kses_hair" {
        let mut ctx = Context::default();
        let replacement = program.get("uris").cloned().map(Value::from_json);
        ctx.hooks.add(
            "wp_kses_uri_attributes",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 1,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls.push(transport(&args[0]));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let Value::Array(allowed) = Value::from_json(program["allowed"].clone()) else {
            return Err("Expected protocols".into());
        };
        let result = wprs_formatting::kses::hair(&mut ctx, &bytes(&program["hex"])?, &allowed)
            .map_err(|e| e.to_string())?;
        return Ok(json!({"result":transport(&Value::Array(result)),"calls":ctx.calls}));
    }
    if let "wp_kses_hair_parse" | "wp_kses_attr_parse" = function {
        let input = bytes(&program["hex"])?;
        let parsed = if function == "wp_kses_hair_parse" {
            wprs_formatting::kses::hair_parse(&input)
        } else {
            wprs_formatting::kses::attr_parse(&input)
        }
        .map_err(|e| e.to_string())?;
        return Ok(match parsed {
            Some(parts) => {
                let mut list = wprs_php::PhpArray::new();
                for (i, part) in parts.into_iter().enumerate() {
                    list.insert(wprs_php::Key::Int(i as i64), Value::String(part));
                }
                transport(&Value::Array(list))
            }
            None => json!(false),
        });
    }
    if function == "htmlentities2" {
        let result = wprs_formatting::html401::htmlentities2(&bytes(&program["hex"])?);
        return Ok(transport(&Value::String(result)));
    }
    if function == "get_url_in_content" {
        let mut ctx = Context::default();
        let result =
            wprs_formatting::html_api::get_url_in_content(&mut ctx, &bytes(&program["hex"])?)
                .map_err(|e| e.to_string())?;
        return Ok(transport(&result));
    }
    if let "wp_rel_callback" | "wp_rel_nofollow_callback" | "wp_rel_nofollow" | "wp_rel_ugc" =
        function
    {
        return replay_rel(function, &program);
    }
    if let Some(result) = replay_deep(function, &program) {
        return result;
    }
    if function == "WP_Http::make_absolute_url" {
        let result = wprs_formatting::links::make_absolute_url(
            &bytes(&program["rel"])?,
            &bytes(&program["base"])?,
        );
        return Ok(transport(&Value::String(result)));
    }
    if function == "_links_add_base" {
        let mut ctx = Context::default();
        let result = wprs_formatting::links::links_add_base(
            &mut ctx,
            &bytes(&program["attr"])?,
            &bytes(&program["quote"])?,
            &bytes(&program["url"])?,
            &bytes(&program["base"])?,
        )
        .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(result)));
    }
    if function == "links_add_base_url" {
        let mut ctx = Context::default();
        let attrs = match &program["attrs"] {
            Json::Null => vec![b"src".to_vec(), b"href".to_vec()],
            Json::Array(list) => list
                .iter()
                .map(|a| a.as_str().map(|s| s.as_bytes().to_vec()))
                .collect::<Option<Vec<_>>>()
                .ok_or("links_add_base_url attrs must be strings")?,
            _ => return Err("links_add_base_url attrs must be a list".into()),
        };
        let result = wprs_formatting::links::links_add_base_url(
            &mut ctx,
            &bytes(&program["hex"])?,
            &bytes(&program["base"])?,
            &attrs,
        )
        .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(result)));
    }
    if function == "wp_parse_str" {
        let mut ctx = Context::default();
        let replacement = match &program["filter"] {
            Json::Null => None,
            value => Some(untransport(value)?),
        };
        ctx.hooks.add(
            "wp_parse_str",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 1,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls.push(transport(&args[0]));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let result = wprs_formatting::query_arg::wp_parse_str(&mut ctx, &bytes(&program["hex"])?);
        return Ok(json!({"result": transport(&result), "calls": ctx.calls}));
    }
    if function == "sanitize_title_for_query" {
        let mut ctx = Context::default();
        let replacement = match &program["filter"] {
            Json::Null => None,
            Json::Bool(false) => Some(Value::Bool(false)),
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "sanitize_title",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 3,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let result =
            wprs_formatting::slug::sanitize_title_for_query::<_, std::convert::Infallible>(
                &mut ctx,
                &bytes(&program["hex"])?,
            )
            .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&Value::String(result)), "calls": ctx.calls}));
    }
    if function == "balanceTags" {
        let force = program["force"]
            .as_bool()
            .ok_or("Missing balanceTags force")?;
        let option = Value::from_json(program["option"].clone());
        let result = wprs_formatting::balance::balance_tags::<std::convert::Infallible>(
            &bytes(&program["hex"])?,
            force,
            || Ok(option),
        )
        .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(result)));
    }
    if function == "human_time_diff" {
        let mut ctx = Context::default();
        let replacement = match &program["filter"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "human_time_diff",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 4,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let from = program["from"].as_i64().ok_or("Missing from")?;
        let to = program["to"].as_i64().ok_or("Missing to")?;
        let result = wprs_formatting::time::human_time_diff(&mut ctx, from, to, || to);
        return Ok(json!({"result": transport(&result), "calls": ctx.calls}));
    }
    if let "wp_targeted_link_rel_callback" | "wp_targeted_link_rel" = function {
        let mut ctx = Context::default();
        let replacement = match &program["filter"] {
            Json::Null => None,
            Json::Bool(false) => Some(Value::Bool(false)),
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "wp_targeted_link_rel",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let input = bytes(&program["hex"])?;
        let result = if function == "wp_targeted_link_rel_callback" {
            wprs_formatting::rel::wp_targeted_link_rel_callback(&mut ctx, &input)
        } else {
            wprs_formatting::rel::wp_targeted_link_rel(&mut ctx, &input)
        }
        .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&Value::String(result)), "calls": ctx.calls}));
    }
    if function == "sanitize_trackback_urls" {
        let mut ctx = Context::default();
        let replacement = match &program["filter"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "sanitize_trackback_urls",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let result =
            wprs_formatting::links::sanitize_trackback_urls(&mut ctx, &bytes(&program["hex"])?)
                .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&result), "calls": ctx.calls}));
    }
    if function == "iso8601_timezone_to_offset" {
        let result = wprs_formatting::time::iso8601_timezone_to_offset(&bytes(&program["hex"])?);
        return Ok(transport(&result));
    }
    if function == "iso8601_to_datetime" {
        let tz_string = program["tz_string"].as_str().ok_or("Missing tz_string")?;
        let gmt_offset = program["gmt_offset"].as_f64().ok_or("Missing gmt_offset")?;
        let wp_tz = wprs_formatting::time::SiteZone::from_wp_options(tz_string, gmt_offset)
            .ok_or("Invalid site timezone")?;
        let result = wprs_formatting::time::iso8601_to_datetime(
            &bytes(&program["date"])?,
            &bytes(&program["timezone"])?,
            wp_tz,
        );
        return Ok(transport(&result));
    }
    if function == "format_to_edit" {
        let mut ctx = Context::default();
        let replacement = match &program["filter"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "format_to_edit",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 1,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let rich_text = program["rich_text"]
            .as_bool()
            .ok_or("Missing format_to_edit rich_text")?;
        let result = wprs_formatting::escaping::format_to_edit(
            &mut ctx,
            &bytes(&program["hex"])?,
            rich_text,
        )
        .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&result), "calls": ctx.calls}));
    }
    if function == "format_for_editor" {
        let mut ctx = Context::default();
        let replacement = match &program["filter"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "format_for_editor",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let default_editor = program["default_editor"].as_str().map(str::as_bytes);
        let result = wprs_formatting::escaping::format_for_editor(
            &mut ctx,
            &bytes(&program["hex"])?,
            default_editor,
        )
        .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&result), "calls": ctx.calls}));
    }
    if function == "wp_pre_kses_less_than_callback" {
        let mut ctx = Context::default();
        let result =
            wprs_formatting::text::pre_kses_less_than_callback(&mut ctx, &bytes(&program["hex"])?)
                .map_err(|e| e.to_string())?;
        return Ok(transport(&result));
    }
    if function == "_wp_iso_convert" {
        let result = wprs_formatting::strings::wp_iso_convert(&bytes(&program["hex"])?);
        return Ok(transport(&Value::String(result)));
    }
    if function == "wp_iso_descrambler" {
        let result = wprs_formatting::strings::wp_iso_descrambler(&bytes(&program["hex"])?)
            .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(result)));
    }
    if function == "_wp_emoji_list" {
        let kind = program["type"]
            .as_str()
            .ok_or("Missing _wp_emoji_list type")?;
        let mut entries = wprs_php::PhpArray::new();
        for (i, s) in wprs_formatting::emoji::wp_emoji_list(kind.as_bytes())
            .iter()
            .enumerate()
        {
            entries.insert(
                wprs_php::Key::Int(i as i64),
                Value::String(s.as_bytes().to_vec()),
            );
        }
        return Ok(transport(&Value::Array(entries)));
    }
    if function == "wp_encode_emoji" {
        let result = wprs_formatting::emoji::wp_encode_emoji(&bytes(&program["hex"])?);
        return Ok(transport(&Value::String(result)));
    }
    if function == "wp_staticize_emoji" {
        let mut ctx = Context::default();
        let url_rep = match &program["emoji_url"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        let ext_rep = match &program["emoji_ext"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "emoji_url",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 1,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls.push(json!(["emoji_url", transport(&args[0])]));
                    url_rep.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        ctx.hooks.add(
            "emoji_ext",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 1,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls.push(json!(["emoji_ext", transport(&args[0])]));
                    ext_rep.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let result = wprs_formatting::emoji::wp_staticize_emoji(&mut ctx, &bytes(&program["hex"])?)
            .map_err(|e| format!("{e:?}"))?;
        return Ok(json!({"result": transport(&Value::String(result)), "calls": ctx.calls}));
    }
    if function == "wp_staticize_emoji_for_email" {
        let mut ctx = Context::default();
        let replacement = match &program["filter"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "wp_mail_content_type",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 1,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let mut mail = wprs_php::PhpArray::new();
        mail.insert(
            wprs_php::Key::String(b"to".to_vec()),
            Value::String(b"test@example.com".to_vec()),
        );
        if program["has_message"].as_bool().unwrap_or(false) {
            mail.insert(
                wprs_php::Key::String(b"message".to_vec()),
                Value::String(bytes(&program["message"])?),
            );
        }
        if program["has_headers"].as_bool().unwrap_or(false) {
            let hdr_val = if program["headers_is_array"].as_bool().unwrap_or(false) {
                let mut arr = wprs_php::PhpArray::new();
                for (i, v) in program["headers"]
                    .as_array()
                    .ok_or("Expected headers array")?
                    .iter()
                    .enumerate()
                {
                    arr.insert(
                        wprs_php::Key::Int(i as i64),
                        Value::String(
                            v.as_str()
                                .ok_or("Header must be string")?
                                .as_bytes()
                                .to_vec(),
                        ),
                    );
                }
                Value::Array(arr)
            } else {
                Value::String(bytes(&program["headers"])?)
            };
            mail.insert(wprs_php::Key::String(b"headers".to_vec()), hdr_val);
        }
        let result =
            wprs_formatting::emoji::wp_staticize_emoji_for_email(&mut ctx, Value::Array(mail))
                .map_err(|e| format!("{e:?}"))?;
        return Ok(json!({"result": transport(&result), "calls": ctx.calls}));
    }
    if function == "get_gmt_from_date" || function == "get_date_from_gmt" {
        let tz_string = program["tz_string"].as_str().ok_or("Missing tz_string")?;
        let gmt_offset = program["gmt_offset"].as_f64().ok_or("Missing gmt_offset")?;
        let format = program["format"].as_str().ok_or("Missing format")?;
        let wp_tz = wprs_formatting::time::SiteZone::from_wp_options(tz_string, gmt_offset)
            .ok_or("Invalid site timezone")?;
        let date = bytes(&program["date"])?;
        let result = if function == "get_gmt_from_date" {
            wprs_formatting::time::get_gmt_from_date(&date, format, wp_tz)
        } else {
            wprs_formatting::time::get_date_from_gmt(&date, format, wp_tz)
        }
        .ok_or("Date formatting failed")?;
        return Ok(transport(&Value::String(result)));
    }
    if function == "wp_sprintf" {
        let mut ctx = Context::default();
        // Register WordPress's default wp_sprintf_l filter at priority 10.
        ctx.hooks.add(
            "wp_sprintf",
            "wp_sprintf_l",
            10,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(|ctx: &mut Context, args| {
                    let pat = match &args[0] {
                        Value::String(s) => s.clone(),
                        other => wprs_php::encode_stored(other).unwrap_or_default(),
                    };
                    let arg = args.get(1).cloned().unwrap_or(Value::Null);
                    Value::String(wprs_formatting::strings::wp_sprintf_l(ctx, &pat, &arg))
                }),
            },
        );
        let replacement = match &program["filter"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "wp_sprintf",
            "observer",
            20,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let args: Vec<Value> = program["args"]
            .as_array()
            .ok_or("Missing args")?
            .iter()
            .cloned()
            .map(Value::from_json)
            .collect();
        let result =
            wprs_formatting::strings::wp_sprintf(&mut ctx, &bytes(&program["pattern"])?, &args)
                .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&Value::String(result)), "calls": ctx.calls}));
    }
    if function == "wp_sprintf_l" {
        let mut ctx = Context::default();
        let delims = match &program["delimiters"] {
            Json::Null => None,
            value => Some(Value::from_json(value.clone())),
        };
        ctx.hooks.add(
            "wp_sprintf_l",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 1,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls.push(transport(&args[0]));
                    delims.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let arg = Value::from_json(program["args"].clone());
        let result =
            wprs_formatting::strings::wp_sprintf_l(&mut ctx, &bytes(&program["pattern"])?, &arg);
        return Ok(json!({"result": transport(&Value::String(result)), "calls": ctx.calls}));
    }
    if function == "sanitize_file_name" {
        let mut ctx = Context::default();
        let chars_rep = match &program["chars_filter"] {
            Json::Null => None,
            value => Some(Value::from_json(value.clone())),
        };
        let name_rep = match &program["name_filter"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            "sanitize_file_name_chars",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls.push(json!([
                        "sanitize_file_name_chars",
                        transport(&args[0]),
                        transport(&args[1])
                    ]));
                    chars_rep.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        ctx.hooks.add(
            "sanitize_file_name",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls.push(json!([
                        "sanitize_file_name",
                        transport(&args[0]),
                        transport(&args[1])
                    ]));
                    name_rep.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let allowed = wprs_media::mime::allowed_mime_types(false);
        let result = wprs_formatting::strings::sanitize_file_name(
            &mut ctx,
            &bytes(&program["hex"])?,
            "en_US",
            wprs_media::mime::MIME_TYPES,
            &allowed,
        )
        .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&result), "calls": ctx.calls}));
    }
    if function == "esc_sql" {
        let value = untransport(&program["value"])?;
        let result = wprs_formatting::escaping::esc_sql(&value);
        return Ok(transport(&result));
    }
    if function == "wp_init_targeted_link_rel_filters" {
        wprs_formatting::rel::wp_init_targeted_link_rel_filters();
        return Ok(transport(&Value::Null));
    }
    if function == "wp_remove_targeted_link_rel_filters" {
        wprs_formatting::rel::wp_remove_targeted_link_rel_filters();
        return Ok(transport(&Value::Null));
    }
    if function == "wp_pre_kses_block_attributes" {
        let mut ctx = Context::default();
        let mut registry = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut registry);
        ctx.hooks = wprs_hooks::Hooks::new(std::sync::Arc::new(registry));
        let context = Value::from_json(program["context"].clone());
        let Value::Array(allowed) = Value::from_json(program["protocols"].clone()) else {
            return Err("Expected protocols array".into());
        };
        let out = wprs_formatting::kses::filter_block_content(
            &mut ctx,
            &bytes(&program["hex"])?,
            &context,
            &allowed,
        )
        .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(out)));
    }
    if function == "wp_kses_version" {
        return Ok(transport(&Value::String(
            wprs_formatting::kses::version().to_vec(),
        )));
    }
    if function == "wp_kses_stripslashes" {
        return Ok(transport(&Value::String(
            wprs_formatting::kses::kses_stripslashes(&bytes(&program["hex"])?),
        )));
    }
    if function == "wp_kses_html_error" {
        let out = wprs_formatting::kses::html_error(&bytes(&program["hex"])?)
            .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(out)));
    }
    if function == "wp_kses_array_lc" {
        let val = untransport(&program["value"])?;
        return Ok(transport(&Value::Array(wprs_formatting::kses::array_lc(
            &val,
        ))));
    }
    if function == "_wp_add_global_attributes" {
        let val = untransport(&program["value"])?;
        return Ok(transport(&wprs_formatting::kses::add_global_attributes(
            &val,
        )));
    }
    if function == "_wp_kses_decode_entities_chr" {
        return Ok(transport(&Value::String(
            wprs_formatting::protocols::decode_entities_chr(&bytes(&program["hex"])?),
        )));
    }
    if function == "_wp_kses_decode_entities_chr_hexdec" {
        return Ok(transport(&Value::String(
            wprs_formatting::protocols::decode_entities_chr_hexdec(&bytes(&program["hex"])?),
        )));
    }
    if function == "wp_kses_named_entities" {
        let ctx = Context::default();
        return Ok(transport(&Value::String(
            wprs_formatting::entities::named_entities(&bytes(&program["hex"])?, &ctx.tables),
        )));
    }
    if function == "wp_kses_xml_named_entities" {
        let ctx = Context::default();
        return Ok(transport(&Value::String(
            wprs_formatting::entities::xml_named_entities(&bytes(&program["hex"])?, &ctx.tables),
        )));
    }
    if function == "wp_kses_normalize_entities2" {
        return Ok(transport(&Value::String(
            wprs_formatting::entities::normalize_entities2(&bytes(&program["hex"])?),
        )));
    }
    if function == "wp_kses_normalize_entities3" {
        return Ok(transport(&Value::String(
            wprs_formatting::entities::normalize_entities3(&bytes(&program["hex"])?),
        )));
    }
    if function == "_wp_kses_allow_note_mention_span" {
        let allowed = untransport(&program["allowed"])?;
        let context = Value::from_json(program["context"].clone());
        return Ok(transport(&Value::Array(
            wprs_formatting::kses::allow_note_mention_span(&allowed, &context),
        )));
    }
    if function == "_wp_kses_sanitize_note_mention_classes" {
        let content = if program["non_string"].as_bool().unwrap_or(false) {
            Value::Null
        } else {
            Value::String(bytes(&program["hex"])?)
        };
        let active = program["active"].as_bool().unwrap_or(false);
        return Ok(transport(&Value::String(
            wprs_formatting::kses::sanitize_note_mention_classes(&content, active),
        )));
    }
    if function == "_wp_kses_restricts_attribute_values" {
        let attrs = untransport(&program["attrs"])?;
        return Ok(json!(
            wprs_formatting::kses::restricts_attribute_values_value(&attrs)
        ));
    }
    if function == "_wp_kses_directive_binds_value_restricted_attribute" {
        let attrs = untransport(&program["attrs"])?;
        let directive = bytes(&program["directive"])?;
        return Ok(json!(
            wprs_formatting::kses::directive_binds_value_restricted_attribute_value(
                &directive, &attrs
            )
        ));
    }
    if function == "_wp_kses_allow_pdf_objects" {
        let url = bytes(&program["url"])?;
        let upload_url = bytes(&program["upload_url"])?;
        return Ok(json!(
            wprs_formatting::kses::allow_pdf_objects_with_upload_url(&url, &upload_url)
        ));
    }
    if function == "wp_kses_check_attr_val" {
        let val = bytes(&program["value"])?;
        let vless = bytes(&program["vless"])?;
        let name = Key::from_bytes(bytes(&program["checkname"])?);
        let rule = Value::from_json(program["checkvalue"].clone());
        let ok = wprs_formatting::kses::check_attr_val_with_upload(
            &val,
            &vless,
            &name,
            &rule,
            Some(b"http://127.0.0.1:8081/wp-content/uploads"),
        )
        .map_err(|e| e.to_string())?;
        return Ok(json!(ok));
    }
    if function == "safecss_filter_attr" {
        let mut ctx = Context::default();
        let style_rep = match &program["style_filter"] {
            Json::Null => None,
            v => Some(Value::from_json(v.clone())),
        };
        let allow_rep = match &program["allow_filter"] {
            Json::Null => None,
            v => Some(Value::from_json(v.clone())),
        };
        ctx.hooks.add(
            "safe_style_css",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 1,
                function: std::sync::Arc::new(move |_: &mut Context, args| {
                    style_rep.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        ctx.hooks.add(
            "safecss_filter_attr_allow_css",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!([args[0].to_bool(), transport(&args[1])]));
                    allow_rep.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let out = wprs_formatting::css::safecss_filter_attr(&mut ctx, &bytes(&program["hex"])?)
            .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&Value::String(out)), "calls": ctx.calls}));
    }
    if function == "wp_kses_allowed_html" {
        let mut ctx = Context::default();
        let mut registry = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut registry);
        ctx.hooks = wprs_hooks::Hooks::new(std::sync::Arc::new(registry));
        let mode = program["filter_mode"].as_str().map(str::to_owned);
        ctx.hooks.add(
            "wp_kses_allowed_html",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    let has_form = match &args[0] {
                        Value::Array(tags) => tags
                            .get(&Key::String(b"form".to_vec()))
                            .is_some_and(|v| !matches!(v, Value::Null)),
                        _ => false,
                    };
                    ctx.calls.push(json!([transport(&args[1]), has_form]));
                    let mut tags = match &args[0] {
                        Value::Array(t) => t.clone(),
                        other => return other.clone(),
                    };
                    match mode.as_deref() {
                        Some("add_input") => {
                            let mut inp = wprs_php::PhpArray::new();
                            inp.insert(Key::String(b"type".to_vec()), Value::Bool(true));
                            tags.insert(Key::String(b"input".to_vec()), Value::Array(inp));
                        }
                        Some("add_custom") => {
                            let mut w = wprs_php::PhpArray::new();
                            w.insert(Key::String(b"id".to_vec()), Value::Bool(true));
                            tags.insert(Key::String(b"x-widget".to_vec()), Value::Array(w));
                        }
                        _ => {}
                    }
                    Value::Array(tags)
                }),
            },
        );
        let context = Value::from_json(program["context"].clone());
        let out =
            wprs_formatting::kses::allowed_html(&mut ctx, &context).map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&Value::Array(out)), "calls": ctx.calls}));
    }
    if function == "wp_kses_hook" {
        let mut ctx = Context::default();
        let mut registry = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut registry);
        ctx.hooks = wprs_hooks::Hooks::new(std::sync::Arc::new(registry));
        let replacement = match &program["filter"] {
            Json::Null => None,
            v => Some(Value::String(bytes(v)?)),
        };
        ctx.hooks.add(
            "pre_kses",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 3,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let context = Value::from_json(program["context"].clone());
        let Value::Array(prots) = Value::from_json(program["protocols"].clone()) else {
            return Err("Expected protocols".into());
        };
        let out = wprs_formatting::kses::hook(&mut ctx, &bytes(&program["hex"])?, &context, &prots)
            .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&Value::String(out)), "calls": ctx.calls}));
    }
    if function == "wp_kses_attr_check" {
        let mut ctx = Context::default();
        ctx.kses.upload_url = Some(b"http://127.0.0.1:8081/wp-content/uploads".to_vec());
        let allowed =
            wprs_formatting::kses::allowed_html_post(&mut ctx).map_err(|e| e.to_string())?;
        let (ok, name, val, whole) = wprs_formatting::kses::kses_attr_check(
            &mut ctx,
            &bytes(&program["name"])?,
            &bytes(&program["value"])?,
            &bytes(&program["whole"])?,
            &bytes(&program["vless"])?,
            &bytes(&program["element"])?,
            &allowed,
        )
        .map_err(|e| e.to_string())?;
        return Ok(json!({
            "ok": ok,
            "name": transport(&Value::String(name)),
            "value": transport(&Value::String(val)),
            "whole": transport(&Value::String(whole)),
        }));
    }
    if function == "wp_kses_attr" {
        let mut ctx = Context::default();
        let mut registry = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut registry);
        ctx.hooks = wprs_hooks::Hooks::new(std::sync::Arc::new(registry));
        ctx.kses.upload_url = Some(b"http://127.0.0.1:8081/wp-content/uploads".to_vec());
        let prots =
            wprs_formatting::protocols::allowed_protocols(&mut ctx).map_err(|e| e.to_string())?;
        let context = Value::from_json(program["context"].clone());
        let out = wprs_formatting::kses::kses_attr(
            &mut ctx,
            &bytes(&program["element"])?,
            &bytes(&program["attr"])?,
            &context,
            &prots,
        )
        .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(out)));
    }
    if let "wp_kses_split2" | "_wp_kses_split_callback" | "wp_kses_split" = function {
        let mut ctx = Context::default();
        let mut registry = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut registry);
        ctx.hooks = wprs_hooks::Hooks::new(std::sync::Arc::new(registry));
        ctx.kses.upload_url = Some(b"http://127.0.0.1:8081/wp-content/uploads".to_vec());
        let prots =
            wprs_formatting::protocols::allowed_protocols(&mut ctx).map_err(|e| e.to_string())?;
        let context = Value::from_json(program["context"].clone());
        let input = bytes(&program["hex"])?;
        let out = match function {
            "wp_kses_split2" => wprs_formatting::kses::split2(&mut ctx, &input, &context, &prots),
            "_wp_kses_split_callback" => {
                wprs_formatting::kses::split_callback(&mut ctx, &input, &context, &prots)
            }
            _ => wprs_formatting::kses::split(&mut ctx, &input, &context, &prots),
        }
        .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(out)));
    }
    if let "wp_kses"
    | "wp_kses_post"
    | "wp_filter_kses"
    | "wp_filter_post_kses"
    | "wp_filter_nohtml_kses" = function
    {
        let mut ctx = Context::default();
        let mut registry = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut registry);
        ctx.hooks = wprs_hooks::Hooks::new(std::sync::Arc::new(registry));
        ctx.kses.upload_url = Some(b"http://127.0.0.1:8081/wp-content/uploads".to_vec());
        let input = bytes(&program["hex"])?;
        let context = Value::from_json(program["context"].clone());
        let out = match function {
            "wp_kses" => wprs_formatting::kses::kses(&mut ctx, &input, &context, None),
            "wp_kses_post" => wprs_formatting::kses::kses_post(&mut ctx, &input),
            "wp_filter_kses" => {
                let ctx_bytes = match &context {
                    Value::String(s) => s.clone(),
                    _ => Vec::new(),
                };
                wprs_formatting::comment::wp_filter_kses(&mut ctx, &input, &ctx_bytes)
            }
            "wp_filter_post_kses" => wprs_formatting::kses::filter_post_kses(&mut ctx, &input),
            _ => wprs_formatting::kses::filter_nohtml_kses(&mut ctx, &input),
        }
        .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(out)));
    }
    if function == "wp_kses_post_deep" {
        let mut ctx = Context::default();
        let mut registry = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut registry);
        ctx.hooks = wprs_hooks::Hooks::new(std::sync::Arc::new(registry));
        ctx.kses.upload_url = Some(b"http://127.0.0.1:8081/wp-content/uploads".to_vec());
        let val = untransport(&program["value"])?;
        let out =
            wprs_formatting::kses::kses_post_deep(&mut ctx, val).map_err(|e| e.to_string())?;
        return Ok(transport(&out));
    }
    if let "kses_init_filters" | "kses_remove_filters" | "kses_init" = function {
        let mut ctx = Context::default();
        let unfiltered = program["unfiltered_html"].as_bool().unwrap_or(false);
        wprs_formatting::kses::kses_init_filters(&mut ctx, unfiltered);
        match function {
            "kses_init_filters" => wprs_formatting::kses::kses_init_filters(&mut ctx, unfiltered),
            "kses_remove_filters" => wprs_formatting::kses::kses_remove_filters(&mut ctx),
            _ => wprs_formatting::kses::kses_init(&mut ctx, unfiltered),
        }
        let has = |ctx: &mut Context, hook: &str, cb: &str| {
            transport(&ctx.hooks.has(hook, Some(cb), None))
        };
        return Ok(json!({
            "title_save_pre": has(&mut ctx, "title_save_pre", "wp_filter_kses"),
            "pre_comment_kses": has(&mut ctx, "pre_comment_content", "wp_filter_kses"),
            "pre_comment_post_kses": has(&mut ctx, "pre_comment_content", "wp_filter_post_kses"),
            "content_global_styles": has(&mut ctx, "content_save_pre", "wp_filter_global_styles_post"),
            "content_filtered_global_styles": has(&mut ctx, "content_filtered_save_pre", "wp_filter_global_styles_post"),
            "content_post_kses": has(&mut ctx, "content_save_pre", "wp_filter_post_kses"),
            "excerpt_post_kses": has(&mut ctx, "excerpt_save_pre", "wp_filter_post_kses"),
            "content_filtered_post_kses": has(&mut ctx, "content_filtered_save_pre", "wp_filter_post_kses"),
        }));
    }
    if function == "antispambot" {
        let email = bytes(&program["hex"])?;
        let hex_encoding = program["hex_encoding"].as_i64().unwrap_or(0);
        let seed = program["seed"].as_u64().ok_or("Missing seed")? as u32;
        let out = wprs_formatting::strings::antispambot(&email, hex_encoding, seed);
        return Ok(transport(&Value::String(out)));
    }
    if function == "wp_specialchars_decode" {
        let style = match program.get("quote_style") {
            Some(style) => {
                wprs_formatting::decode::Quotes::from_style(&Value::from_json(style.clone()))
            }
            None => wprs_formatting::decode::Quotes::None,
        };
        let result =
            wprs_formatting::decode::wp_specialchars_decode(&bytes(&program["hex"])?, style);
        return Ok(transport(&Value::String(result)));
    }
    if let "esc_textarea" | "esc_xml" | "esc_js" = function {
        let hook = if function == "esc_js" {
            "js_escape"
        } else {
            function
        };
        let mut ctx = Context::default();
        let replacement = match &program["filter"] {
            Json::Null => None,
            value => Some(Value::String(bytes(value)?)),
        };
        ctx.hooks.add(
            hook,
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 2,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls
                        .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let text = bytes(&program["hex"])?;
        let result = if function == "esc_xml" {
            wprs_formatting::escaping::esc_xml(&mut ctx, &text)
        } else if function == "esc_js" {
            wprs_formatting::escaping::esc_js(&mut ctx, &text)
        } else {
            wprs_formatting::escaping::esc_textarea(&mut ctx, &text)
        }
        .map_err(|e| e.to_string())?;
        return Ok(json!({"result": transport(&result), "calls": ctx.calls}));
    }
    if function == "links_add_target" {
        let mut ctx = Context::default();
        let target = match &program["target"] {
            Json::Null => b"_blank".to_vec(),
            value => bytes(value)?,
        };
        let tags = match &program["tags"] {
            Json::Null => vec![b"a".to_vec()],
            Json::Array(list) => list
                .iter()
                .map(|tag| tag.as_str().map(|t| t.as_bytes().to_vec()))
                .collect::<Option<Vec<_>>>()
                .ok_or("links_add_target tags must be strings")?,
            _ => return Err("links_add_target tags must be a list".into()),
        };
        let result = wprs_formatting::strings::links_add_target(
            &mut ctx,
            &bytes(&program["hex"])?,
            &target,
            &tags,
        )
        .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(result)));
    }
    if function == "wp_kses_one_attr" {
        let mut ctx = Context::default();
        let result = wprs_formatting::kses::one_attr(
            &mut ctx,
            &bytes(&program["hex"])?,
            &bytes(&program["element"])?,
        )
        .map_err(|e| e.to_string())?;
        return Ok(transport(&Value::String(result)));
    }
    if function == "wp_kses_uri_attributes" {
        let mut ctx = Context::default();
        let replacement = program.get("uris").cloned().map(Value::from_json);
        ctx.hooks.add(
            "wp_kses_uri_attributes",
            "observer",
            10,
            wprs_hooks::Callback {
                accepted_args: 1,
                function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls.push(transport(&args[0]));
                    replacement.clone().unwrap_or_else(|| args[0].clone())
                }),
            },
        );
        let result = wprs_formatting::kses::uri_attributes(&mut ctx);
        return Ok(json!({"result":transport(&result),"calls":ctx.calls}));
    }
    let content = bytes(&program["hex"])?;
    let allowed = match Value::from_json(program["allowed"].clone()) {
        Value::Array(array) => array,
        _ => wprs_php::PhpArray::new(),
    };
    use wprs_formatting::protocols as p;
    let result = match function {
        "_deep_replace" => p::deep_replace(
            &program["search"]
                .as_array()
                .ok_or("Missing search")?
                .iter()
                .map(bytes)
                .collect::<Result<Vec<_>, _>>()?,
            &content,
        ),
        "wp_kses_no_null" => p::no_null(
            &content,
            program["remove"].as_bool().ok_or("Missing remove")?,
        ),
        "wp_kses_decode_entities" => p::decode_entities(&content).map_err(|e| e.to_string())?,
        "wp_kses_bad_protocol" => p::bad_protocol(&content, &allowed).map_err(|e| e.to_string())?,
        "wp_kses_bad_protocol_once" => p::bad_protocol_once(
            &content,
            &allowed,
            program["count"].as_i64().ok_or("Missing count")?,
        )
        .map_err(|e| e.to_string())?,
        "wp_kses_bad_protocol_once2" => {
            p::bad_protocol_once2(&content, &allowed).map_err(|e| e.to_string())?
        }
        "wp_parse_url" => {
            return Ok(transport(&wprs_formatting::url_parse::wp_parse_url(
                &content,
                program["component"]
                    .as_i64()
                    .ok_or("Missing URL component")?,
            )));
        }
        _ => return Err("Unknown URL vector function".into()),
    };
    Ok(transport(&Value::String(result)))
}

impl wprs_formatting::kses::KsesContext for Context {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_wordpress_protocol_state() {
        let doc: Json = serde_json::from_str(include_str!(
            "../../../../harness/golden/wp_allowed_protocols.json"
        ))
        .unwrap();
        let cases = doc["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 18);
        for case in cases {
            assert_eq!(
                replay("wp_allowed_protocols", case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
    #[test]
    fn pinned_wordpress_url_escaping() {
        for (function, corpus) in [
            (
                "esc_url",
                include_str!("../../../../harness/golden/esc_url.json"),
            ),
            (
                "sanitize_url",
                include_str!("../../../../harness/golden/sanitize_url.json"),
            ),
            (
                "esc_url_raw",
                include_str!("../../../../harness/golden/esc_url_raw.json"),
            ),
        ] {
            let document: Json = serde_json::from_str(corpus).unwrap();
            assert_eq!(document["reference_version"], "7.1.4");
            assert_eq!(document["function"], function);
            let cases = document["cases"].as_array().unwrap();
            assert_eq!(cases.len(), 1024);
            for case in cases {
                assert_eq!(
                    replay(function, case["input"].clone()).unwrap(),
                    case["expected"],
                    "{}",
                    case["id"]
                );
            }
        }
    }
    #[test]
    fn pinned_wordpress_protocol_helpers() {
        for (function, corpus) in [
            (
                "_deep_replace",
                include_str!("../../../../harness/golden/_deep_replace.json"),
            ),
            (
                "wp_kses_no_null",
                include_str!("../../../../harness/golden/wp_kses_no_null.json"),
            ),
            (
                "wp_kses_decode_entities",
                include_str!("../../../../harness/golden/wp_kses_decode_entities.json"),
            ),
            (
                "wp_kses_bad_protocol",
                include_str!("../../../../harness/golden/wp_kses_bad_protocol.json"),
            ),
            (
                "wp_kses_bad_protocol_once",
                include_str!("../../../../harness/golden/wp_kses_bad_protocol_once.json"),
            ),
            (
                "wp_kses_bad_protocol_once2",
                include_str!("../../../../harness/golden/wp_kses_bad_protocol_once2.json"),
            ),
        ] {
            let document: Json = serde_json::from_str(corpus).unwrap();
            assert_eq!(document["reference_version"], "7.1.4");
            assert_eq!(document["function"], function);
            let cases = document["cases"].as_array().unwrap();
            assert_eq!(cases.len(), 512);
            for case in cases {
                assert_eq!(
                    replay(function, case["input"].clone()).unwrap(),
                    case["expected"],
                    "{}",
                    case["id"]
                );
            }
        }
    }
    #[test]
    fn pinned_wordpress_url_parser() {
        let document: Json =
            serde_json::from_str(include_str!("../../../../harness/golden/wp_parse_url.json"))
                .unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(document["function"], "wp_parse_url");
        assert_eq!(document["reference"], "wp-includes/http.php::wp_parse_url");
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 4096);
        for (i, case) in cases.iter().enumerate() {
            assert_eq!(case["id"], format!("golden:wp_parse_url:{i:04}"));
            assert_eq!(
                replay("wp_parse_url", case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
}
