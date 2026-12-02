//! Development replay for the pure shortcodes.php helpers in
//! `wprs_feeds::content::shortcodes`.
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use wprs_feeds::content::shortcodes;
use wprs_php::{Key, PhpArray, Value};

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

fn list(value: &Json) -> Result<Vec<Vec<u8>>, String> {
    value
        .as_array()
        .ok_or("Missing tag list")?
        .iter()
        .map(hex)
        .collect()
}

/// The golden's wprs_shortcode_echo() callback and the real KSES.
#[derive(Default)]
struct Echo {
    kses: crate::url_vectors::Context,
}
impl shortcodes::ShortcodeHost for Echo {
    fn tag(
        &mut self,
        subject: &[u8],
        g: &wprs_php::pcre::Groups,
    ) -> Result<Vec<u8>, wprs_feeds::FeedError> {
        let group = |i: usize| g.get(i).copied().flatten().map(|(a, b)| &subject[a..b]);
        let atts = shortcodes::shortcode_parse_atts(group(3).unwrap_or_default())?;
        let output = match atts.get(&Key::from_bytes(b"r".to_vec())) {
            Some(Value::String(r)) => r.clone(),
            _ => [
                &b"{"[..],
                group(2).unwrap_or_default(),
                b"|",
                if g.iter().rposition(Option::is_some) >= Some(5) {
                    group(5).unwrap_or_default()
                } else {
                    &b"~"[..]
                },
                b"}",
            ]
            .concat(),
        };
        // do_shortcode_tag(): $m[1] . callback output . $m[6].
        Ok([
            group(1).unwrap_or_default(),
            &output,
            group(6).unwrap_or_default(),
        ]
        .concat())
    }
    fn one_attr(&mut self, attr: &[u8], element: &[u8]) -> Result<Vec<u8>, wprs_feeds::FeedError> {
        wprs_formatting::kses::one_attr(&mut self.kses, attr, element)
            .map_err(|e| wprs_feeds::FeedError::Unsupported(e.to_string()))
    }
}

/// Hooks only: records `doing_it_wrong_run` and `shortcode_atts_{$tag}`
/// calls, as the golden's observers do.
#[derive(Default)]
struct Observed {
    hooks: wprs_hooks::Hooks<Self>,
    calls: Vec<Json>,
}
impl wprs_hooks::HookContext for Observed {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
        &mut self.hooks
    }
}
fn observe(ctx: &mut Observed, hook: &str, accepted_args: i64) {
    ctx.hooks.add(
        hook,
        "observer",
        10,
        wprs_hooks::Callback {
            accepted_args,
            function: std::sync::Arc::new(|ctx: &mut Observed, args| {
                ctx.calls
                    .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                args.first().cloned().unwrap_or(Value::Null)
            }),
        },
    );
}
/// A scalar or `{"hex": ...}` string from the corpus.
fn scalar(value: &Json) -> Result<Value, String> {
    Ok(match value.get("hex") {
        Some(h) => Value::String(hex(h)?),
        None => Value::from_json(value.clone()),
    })
}
/// `[[key-hex, value], ...]` built with `$a[hex2bin(key)] = value`.
fn pairs(value: &Json) -> Result<PhpArray, String> {
    let mut out = PhpArray::new();
    for pair in value.as_array().ok_or("Missing pairs")? {
        out.insert(Key::from_bytes(hex(&pair[0])?), scalar(&pair[1])?);
    }
    Ok(out)
}
/// add_shortcode / remove_shortcode / remove_all_shortcodes /
/// shortcode_exists over one op sequence, from an empty registry.
fn registry(program: &Json) -> Result<Json, String> {
    let mut ctx = Observed::default();
    observe(&mut ctx, "doing_it_wrong_run", 3);
    let mut registry = shortcodes::ShortcodeRegistry::default();
    let mut log = Vec::new();
    for op in program["ops"].as_array().ok_or("Missing ops")? {
        let tag = || hex(&op["tag"]);
        log.push(match op["op"].as_str() {
            Some("add") => {
                shortcodes::add_shortcode(
                    &mut ctx,
                    &mut registry,
                    &tag()?,
                    Value::String(b"__return_empty_string".to_vec()),
                );
                Json::Null
            }
            Some("remove") => {
                registry.remove(&tag()?);
                Json::Null
            }
            Some("remove_all") => {
                registry.remove_all();
                Json::Null
            }
            Some("exists") => json!(registry.exists(&tag()?)),
            _ => return Err("Unknown registry op".into()),
        });
    }
    let mut keys = PhpArray::new();
    for (i, (k, _)) in registry.tags.iter().enumerate() {
        let key = match k {
            Key::Int(n) => Value::Int(*n),
            Key::String(s) => Value::String(s.clone()),
        };
        keys.insert(Key::Int(i as i64), key);
    }
    Ok(json!({"log": log, "tags": transport(&Value::Array(keys)), "calls": ctx.calls}))
}

fn bytes(value: Vec<u8>) -> Json {
    transport(&Value::String(value))
}

pub fn replay(function: &str, program: Json) -> Result<Json, String> {
    let text = || hex(&program["hex"]);
    let registered = || list(&program["registered"]);
    let err = |e: wprs_feeds::FeedError| e.to_string();
    Ok(match function {
        "get_shortcode_regex" => bytes(shortcodes::get_shortcode_regex_source(&list(
            &program["tagnames"],
        )?)),
        "get_shortcode_atts_regex" => bytes(shortcodes::SHORTCODE_ATTS_REGEX.to_vec()),
        "shortcode_parse_atts" => transport(&Value::Array(
            shortcodes::shortcode_parse_atts(&text()?).map_err(err)?,
        )),
        "unescape_invalid_shortcodes" => bytes(shortcodes::unescape_invalid_shortcodes(&text()?)),
        "get_shortcode_tags_in_content" => {
            let mut out = PhpArray::new();
            let tags =
                shortcodes::get_shortcode_tags_in_content(&text()?, &registered()?).map_err(err)?;
            for (i, tag) in tags.into_iter().enumerate() {
                out.insert(Key::Int(i as i64), Value::String(tag));
            }
            transport(&Value::Array(out))
        }
        "has_shortcode" => json!(
            shortcodes::has_shortcode(&text()?, &hex(&program["tag"])?, &registered()?)
                .map_err(err)?
        ),
        "strip_shortcodes" => {
            let input = text()?;
            let registered = registered()?;
            // strip_shortcodes()'s early returns before the tag filter.
            if !input.contains(&b'[') {
                bytes(input)
            } else {
                bytes(shortcodes::strip_shortcodes_tagged(&input, &registered).map_err(err)?)
            }
        }
        "do_shortcodes_in_html_tags" => bytes(
            shortcodes::do_shortcodes_in_html_tags(
                &mut Echo::default(),
                &text()?,
                program["ignore_html"] == json!(true),
                &registered()?,
            )
            .map_err(err)?,
        ),
        "do_shortcode" | "apply_shortcodes" => {
            let input = text()?;
            let tags = shortcodes::tags_present(&input, registered()?).map_err(err)?;
            // do_shortcode()'s early returns before the HTML pass.
            if !input.contains(&b'[') || tags.is_empty() {
                bytes(input)
            } else {
                let ignore_html = program["ignore_html"] == json!(true);
                let out = if function == "apply_shortcodes" {
                    shortcodes::apply_shortcodes_tagged(
                        &mut Echo::default(),
                        &input,
                        ignore_html,
                        &tags,
                    )
                } else {
                    shortcodes::do_shortcode_tagged(
                        &mut Echo::default(),
                        &input,
                        ignore_html,
                        &tags,
                    )
                }
                .map_err(err)?;
                bytes(out)
            }
        }
        "_filter_do_shortcode_context" => transport(&shortcodes::filter_do_shortcode_context()),
        "do_shortcode_tag" => {
            let mut ctx = Observed::default();
            let pre_rep = match &program["pre"] {
                Json::Null => None,
                v => Some(Value::String(hex(v)?)),
            };
            let post_rep = match &program["post"] {
                Json::Null => None,
                v => Some(Value::String(hex(v)?)),
            };
            ctx.hooks.add(
                "doing_it_wrong_run",
                "observer",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(|ctx: &mut Observed, args| {
                        ctx.calls.push(json!([
                            "doing_it_wrong_run",
                            args.iter().map(transport).collect::<Vec<_>>()
                        ]));
                        Value::Null
                    }),
                },
            );
            ctx.hooks.add(
                "pre_do_shortcode_tag",
                "observer",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(move |ctx: &mut Observed, args| {
                        ctx.calls.push(json!([
                            "pre_do_shortcode_tag",
                            args.iter().map(transport).collect::<Vec<_>>()
                        ]));
                        pre_rep.clone().unwrap_or_else(|| args[0].clone())
                    }),
                },
            );
            ctx.hooks.add(
                "do_shortcode_tag",
                "observer",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(move |ctx: &mut Observed, args| {
                        ctx.calls.push(json!([
                            "do_shortcode_tag",
                            args.iter().map(transport).collect::<Vec<_>>()
                        ]));
                        post_rep.clone().unwrap_or_else(|| args[0].clone())
                    }),
                },
            );
            let mut reg = shortcodes::ShortcodeRegistry::default();
            let tag = hex(&program["tag"])?;
            match program["mode"].as_str() {
                Some("echo") => {
                    let _ = reg.add(&tag, Value::String(b"wprs_shortcode_echo".to_vec()));
                }
                Some("empty") => {
                    let _ = reg.add(&tag, Value::String(b"__return_empty_string".to_vec()));
                }
                Some("invalid") => {
                    let _ = reg.add(
                        &tag,
                        Value::String(b"wprs_nonexistent_callback_fn".to_vec()),
                    );
                }
                _ => {}
            }
            let m: Vec<Option<Vec<u8>>> = list(&program["m"])?.into_iter().map(Some).collect();
            let out =
                shortcodes::do_shortcode_tag_matches(&mut ctx, &reg, &m, |cb, atts, content, t| {
                    match cb {
                        Value::String(name) if name == b"__return_empty_string" => {
                            Some(Ok(Vec::new()))
                        }
                        Value::String(name) if name == b"wprs_shortcode_echo" => {
                            let res = match atts.get(&Key::from_bytes(b"r".to_vec())) {
                                Some(Value::String(r)) => r.clone(),
                                _ => [&b"{"[..], t, b"|", content.unwrap_or(b"~"), b"}"].concat(),
                            };
                            Some(Ok(res))
                        }
                        _ => None,
                    }
                })
                .map_err(err)?;
            json!({"result": bytes(out), "calls": ctx.calls})
        }
        "add_shortcode" | "remove_shortcode" | "remove_all_shortcodes" | "shortcode_exists" => {
            registry(&program)?
        }
        "shortcode_atts" => {
            let shortcode = String::from_utf8(hex(&program["shortcode"])?)
                .map_err(|_| "Non-UTF-8 shortcode name")?;
            let mut ctx = Observed::default();
            observe(&mut ctx, &format!("shortcode_atts_{shortcode}"), 4);
            // `(array) $atts`: null becomes [], a scalar [0 => scalar].
            let atts = match &program["atts"] {
                Json::Array(_) => pairs(&program["atts"])?,
                Json::Null => PhpArray::new(),
                other => {
                    let mut a = PhpArray::new();
                    a.insert(Key::Int(0), scalar(other)?);
                    a
                }
            };
            let out =
                shortcodes::shortcode_atts(&mut ctx, pairs(&program["pairs"])?, &atts, &shortcode)
                    .map_err(err)?;
            json!({"result": transport(&Value::Array(out)), "calls": ctx.calls})
        }
        _ => return Err(format!("Unknown shortcode function {function}")),
    })
}
