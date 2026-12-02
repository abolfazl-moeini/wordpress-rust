//! Development replay for the context-free functions.php helpers in
//! `wprs_php::functions_php`.
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use wprs_media::mime::{self, EXT_TYPES, MIME_TYPES};
use wprs_php::Value;
use wprs_php::functions_php as f;

/// A bare hook registry for the hooked helpers: no callbacks, as in the oracle.
#[derive(Default)]
struct Context {
    hooks: wprs_hooks::Hooks<Self>,
    protocols: wprs_formatting::protocols::ProtocolState,
    kses: wprs_formatting::kses::KsesState<<Self as wprs_formatting::utf8::Utf8Context>::Error>,
    tables: wprs_formatting::entities::EntityTables,
    utf8: Option<bool>,
    calls: Vec<Json>,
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
impl wprs_formatting::kses::KsesContext for Context {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
    }
}

const VIRTUAL_PLUGIN_DIR: &[u8] = b"/virtual/wp-content/plugins";
const VIRTUAL_MU_PLUGIN_DIR: &[u8] = b"/virtual/wp-content/mu-plugins";
const VIRTUAL_PLUGIN_URL: &[u8] = b"http://example.com/wp-content/plugins";
const VIRTUAL_MU_PLUGIN_URL: &[u8] = b"http://example.com/wp-content/mu-plugins";

fn observe_action(ctx: &mut Context, hook: &str, accepted_args: i64) {
    ctx.hooks.add(
        hook,
        "observer",
        10,
        wprs_hooks::Callback {
            accepted_args,
            function: std::sync::Arc::new(|ctx: &mut Context, args| {
                ctx.calls
                    .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                Value::Null
            }),
        },
    );
}

type PluginPaths = Vec<(Vec<u8>, Vec<u8>)>;

fn plugin_paths_in(value: &Json) -> Result<PluginPaths, String> {
    let Some(arr) = value.as_array() else {
        return Ok(Vec::new());
    };
    arr.iter()
        .map(|pair| Ok((hex(&pair[0])?, hex(&pair[1])?)))
        .collect()
}

fn callback_value_in(value: &Json) -> Result<Value, String> {
    if let Json::Object(map) = value {
        if let Some(id) = map.get("object").and_then(Json::as_i64) {
            let mut props = wprs_php::PhpArray::new();
            props.insert(
                wprs_php::Key::from_bytes(b"__spl_object_id".to_vec()),
                Value::Int(id),
            );
            return Ok(Value::Object {
                class: "stdClass".into(),
                properties: props,
            });
        }
        if let Some(id) = map.get("object_method_id").and_then(Json::as_i64) {
            let mut props = wprs_php::PhpArray::new();
            props.insert(
                wprs_php::Key::from_bytes(b"__spl_object_id".to_vec()),
                Value::Int(id),
            );
            let obj = Value::Object {
                class: "stdClass".into(),
                properties: props,
            };
            let mut arr = wprs_php::PhpArray::new();
            arr.insert(wprs_php::Key::Int(0), obj);
            if let Some(m) = map.get("method") {
                arr.insert(wprs_php::Key::Int(1), callback_value_in(m)?);
            }
            return Ok(Value::Array(arr));
        }
    }
    value_in(value)
}

fn make_action_or_filter_cb(
    id: String,
    append: Option<Vec<u8>>,
    nested_hook: Option<String>,
) -> wprs_hooks::Callback<Context> {
    wprs_hooks::Callback {
        accepted_args: 10,
        function: std::sync::Arc::new(move |ctx: &mut Context, args| {
            let current = ctx
                .hooks
                .current_action()
                .map_or(json!(false), |s| json!(s));
            let doing_any = ctx.hooks.doing_action(None);
            let doing_nested = nested_hook
                .as_deref()
                .map(|h| ctx.hooks.doing_action(Some(h)))
                .unwrap_or(false);
            ctx.calls.push(json!({
                "id": id,
                "args": args.iter().map(transport).collect::<Vec<_>>(),
                "current": current,
                "doing_any": doing_any,
                "doing_nested": doing_nested,
            }));
            if let Some(nh) = &nested_hook {
                wprs_hooks::do_action(ctx, nh, &[Value::String(b"nested".to_vec())]);
            }
            let first = args.first().cloned().unwrap_or(Value::Null);
            if let Some(suf) = &append {
                let mut b = match &first {
                    Value::String(s) => s.clone(),
                    other => wprs_php::encode_stored(other).unwrap_or_default(),
                };
                b.extend_from_slice(suf);
                Value::String(b)
            } else {
                first
            }
        }),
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

/// A JSON scalar input: an integer, null, or `{"hex": ...}` for a string.
fn scalar(value: &Json) -> Result<Value, String> {
    Ok(match value {
        Json::Null => Value::Null,
        Json::Number(n) => Value::Int(n.as_i64().ok_or("Expected an integer")?),
        other => Value::String(hex(&other["hex"])?),
    })
}

/// PHP 8 is_numeric() on a string: optional leading and trailing
/// whitespace around a decimal integer or float.
fn is_numeric(text: &[u8]) -> bool {
    let ws = |b: &u8| matches!(*b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c);
    let start = text.iter().position(|b| !ws(b)).unwrap_or(text.len());
    let end = text.iter().rposition(|b| !ws(b)).map_or(start, |i| i + 1);
    let s = std::str::from_utf8(&text[start..end]).unwrap_or("");
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = digits(int) && digits(frac) && !(int.is_empty() && frac.is_empty());
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && digits(e)
    });
    mantissa_ok && exponent_ok
}

fn hexed(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

/// An ordered PHP array with string keys, in the golden transport.
fn pairs(entries: impl Iterator<Item = (&'static str, Json)>) -> Json {
    let list: Vec<Json> = entries
        .map(|(k, v)| json!([{"bytes": hexed(k)}, v]))
        .collect();
    json!({"array": list})
}

/// A numeric JSON input: an integer, a float, or `{"hex": ...}` for a string.
fn number(value: &Json) -> Result<Value, String> {
    Ok(match value {
        Json::Number(n) if n.is_i64() => Value::Int(n.as_i64().unwrap_or_default()),
        Json::Number(n) => Value::Float(n.as_f64().ok_or("Bad float")?),
        other => scalar(other)?,
    })
}

/// A PHP value from the corpus transport: JSON scalars, `{"hex"}` strings
/// and `{"array": [[key, value], ...]}` with PHP key casting.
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

fn array_in(value: &Json) -> Result<wprs_php::PhpArray, String> {
    match value_in(value)? {
        Value::Array(array) => Ok(array),
        _ => Err("Expected an array".into()),
    }
}

pub fn replay(function: &str, program: Json) -> Result<Json, String> {
    let text = || hex(&program["hex"]);
    Ok(match function {
        "is_serialized" => {
            let strict = program["strict"].as_bool().ok_or("Missing strict")?;
            json!(wprs_php::is_serialized(&text()?, strict))
        }
        "is_serialized_string" => json!(f::is_serialized_string(&text()?)),
        "bool_from_yn" => json!(f::bool_from_yn(&text()?)),
        "wp_is_stream" => json!(f::wp_is_stream(&text()?)),
        "path_is_absolute" => json!(f::path_is_absolute(&text()?)),
        "wp_normalize_path" => bytes(f::wp_normalize_path(&text()?)),
        "path_join" => bytes(f::path_join(&hex(&program["base"])?, &text()?)),
        "validate_file" => {
            let allowed = program["allowed"]
                .as_array()
                .ok_or("Missing allowed")?
                .iter()
                .map(hex)
                .collect::<Result<Vec<_>, _>>()?;
            json!(f::validate_file(&text()?, &allowed))
        }
        "wp_is_uuid" => {
            let version = match scalar(&program["version"])? {
                Value::Int(v) => Some(v),
                Value::String(s) if is_numeric(&s) => Some(Value::String(s).to_int()),
                _ => None,
            };
            json!(f::wp_is_uuid(&text()?, version))
        }
        "get_status_header_desc" => json!(f::get_status_header_desc(&scalar(&program["code"])?)),
        "wp_get_mime_types" => pairs(
            MIME_TYPES
                .iter()
                .map(|(k, v)| (*k, json!({"bytes": hexed(v)}))),
        ),
        "wp_get_ext_types" => pairs(EXT_TYPES.iter().map(|(group, exts)| {
            let list = exts
                .iter()
                .enumerate()
                .map(|(i, e)| json!([i, {"bytes": hexed(e)}]));
            (*group, json!({"array": list.collect::<Vec<_>>()}))
        })),
        "wp_check_filetype" => {
            // Positions in wp_get_mime_types(), in the order given.
            let picks = program["picks"].as_array().ok_or("Missing picks")?;
            let mimes: Vec<(&str, &str)> = if picks.is_empty() {
                // empty( $mimes ): get_allowed_mime_types() for the logged-out oracle user.
                mime::allowed_mime_types(false)
            } else {
                picks
                    .iter()
                    .map(|i| {
                        let i = i.as_u64().ok_or("Bad pick")? as usize;
                        MIME_TYPES.get(i).copied().ok_or("Pick out of range")
                    })
                    .collect::<Result<_, _>>()?
            };
            let (ext, kind) = match mime::check_filetype(&text()?, &mimes) {
                Some((ext, kind)) => (bytes(ext), json!({"bytes": hexed(kind)})),
                None => (json!(false), json!(false)),
            };
            json!({"array": [[{"bytes": hexed("ext")}, ext], [{"bytes": hexed("type")}, kind]]})
        }
        "wp_ext2type" => {
            mime::ext2type(&text()?).map_or(Json::Null, |t| json!({"bytes": hexed(t)}))
        }
        "wp_get_default_extension_for_mime_type" => mime::default_extension_for_mime_type(&text()?)
            .map_or(json!(false), |e| json!({"bytes": hexed(e)})),
        "wp_is_heic_image_mime_type" => json!(f::wp_is_heic_image_mime_type(&text()?)),
        "wp_fuzzy_number_match" => json!(f::wp_fuzzy_number_match(
            &number(&program["expected"])?,
            &number(&program["actual"])?,
            &number(&program["precision"])?,
        )),
        "human_readable_duration" => {
            f::human_readable_duration(&text()?).map_or(json!(false), |d| bytes(d.into_bytes()))
        }
        "wp_parse_list" => transport(&Value::Array(f::wp_parse_list(&value_in(
            &program["value"],
        )?))),
        "wp_parse_id_list" => transport(&Value::Array(f::wp_parse_id_list(&value_in(
            &program["value"],
        )?))),
        "wp_is_numeric_array" => json!(f::wp_is_numeric_array(&value_in(&program["value"])?)),
        "wp_array_slice_assoc" => transport(&Value::Array(f::wp_array_slice_assoc(
            &array_in(&program["array"])?,
            &array_in(&program["keys"])?,
        ))),
        "_wp_array_get" => transport(&f::_wp_array_get(
            &value_in(&program["array"])?,
            &value_in(&program["path"])?,
            &value_in(&program["value"])?,
        )),
        "_wp_array_set" => {
            let mut array = value_in(&program["array"])?;
            f::_wp_array_set(
                &mut array,
                &value_in(&program["path"])?,
                value_in(&program["value"])?,
            );
            transport(&array)
        }
        "wp_checkdate" => json!(f::wp_checkdate(
            &value_in(&program["month"])?,
            &value_in(&program["day"])?,
            &value_in(&program["year"])?,
        )),
        "wp_list_pluck" => transport(&Value::Array(f::wp_list_pluck(
            &value_in(&program["list"])?,
            &value_in(&program["field"])?,
            &value_in(&program["index_key"])?,
        ))),
        "maybe_serialize" => transport(&f::maybe_serialize(&value_in(&program["value"])?)),
        "maybe_unserialize" => transport(&f::maybe_unserialize(&value_in(&program["value"])?)),
        "wp_filter_object_list" => transport(&Value::Array(f::wp_filter_object_list(
            &value_in(&program["list"])?,
            &array_in(&program["args"])?,
            &hex(&program["operator"]["hex"])?,
            &value_in(&program["field"])?,
        ))),
        "wp_list_filter" => transport(&Value::Array(f::wp_list_filter(
            &value_in(&program["list"])?,
            &array_in(&program["args"])?,
            &hex(&program["operator"]["hex"])?,
        ))),
        "_wp_to_kebab_case" => bytes(f::_wp_to_kebab_case(&text()?).ok_or("Invalid UTF-8")?),
        "number_format_i18n" => transport(&wprs_formatting::numbers::number_format_i18n(
            &mut Context::default(),
            &value_in(&program["value"])?,
            &value_in(&program["decimals"])?,
        )),
        "size_format" => transport(&wprs_formatting::numbers::size_format(
            &mut Context::default(),
            &value_in(&program["value"])?,
            &value_in(&program["decimals"])?,
        )),
        "__return_true" => json!(f::__return_true()),
        "__return_false" => json!(f::__return_false()),
        "__return_zero" => json!(f::__return_zero()),
        "__return_empty_array" => transport(&Value::Array(f::__return_empty_array())),
        "__return_null" => transport(&f::__return_null()),
        "__return_empty_string" => bytes(f::__return_empty_string().to_vec()),
        "_cleanup_header_comment" => bytes(f::_cleanup_header_comment(&text()?)),
        "_wp_mysql_week" => {
            let mut opt = value_in(&program["start_of_week"])?;
            // In WordPress, returning `false` from `pre_option_start_of_week`
            // falls through to the stored option (1 on the default fixture).
            if opt == Value::Bool(false) {
                opt = Value::Int(1);
            }
            bytes(f::_wp_mysql_week(&text()?, &opt))
        }
        "get_tag_regex" => bytes(f::get_tag_regex(&text()?)),
        "wp_unique_id" => {
            let mut counter = program["start"].as_i64().ok_or("Missing start")?;
            let prefixes = program["prefixes"].as_array().ok_or("Missing prefixes")?;
            let mut results = Vec::with_capacity(prefixes.len());
            for p in prefixes {
                results.push(bytes(f::wp_unique_id(&hex(p)?, &mut counter)));
            }
            json!(results)
        }
        "wp_unique_prefixed_id" => {
            let mut counters = std::collections::HashMap::new();
            if let Some(prior) = program["prior"].as_array() {
                for pair in prior {
                    let k = hex(&pair[0])?;
                    let v = pair[1].as_i64().ok_or("Bad prior count")?;
                    counters.insert(k, v);
                }
            }
            let prefixes = program["prefixes"].as_array().ok_or("Missing prefixes")?;
            let mut results = Vec::with_capacity(prefixes.len());
            for p in prefixes {
                let val = value_in(p)?;
                results.push(bytes(f::wp_unique_prefixed_id(&val, &mut counters)));
            }
            json!(results)
        }
        "wp_unique_id_from_values" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "doing_it_wrong_run", 3);
            let data = array_in(&program["data"])?;
            let prefix = hex(&program["prefix"])?;
            let (res, is_empty) =
                f::wp_unique_id_from_values(&data, &prefix).ok_or("JSON encode failed")?;
            if is_empty {
                wprs_hooks::doing_it_wrong(
                    &mut ctx,
                    b"wp_unique_id_from_values",
                    b"The $data parameter must not be empty.",
                    b"6.8.0",
                    false,
                );
            }
            json!({"result": bytes(res), "calls": ctx.calls})
        }
        "_deprecated_function" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "deprecated_function_run", 3);
            wprs_hooks::deprecated_function(
                &mut ctx,
                &hex(&program["name"])?,
                &hex(&program["version"])?,
                &hex(&program["replacement"])?,
                false,
            );
            json!({"calls": ctx.calls})
        }
        "_deprecated_constructor" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "deprecated_constructor_run", 3);
            wprs_hooks::deprecated_constructor(
                &mut ctx,
                &hex(&program["class"])?,
                &hex(&program["version"])?,
                &hex(&program["parent"])?,
                false,
            );
            json!({"calls": ctx.calls})
        }
        "_deprecated_class" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "deprecated_class_run", 3);
            wprs_hooks::deprecated_class(
                &mut ctx,
                &hex(&program["class"])?,
                &hex(&program["version"])?,
                &hex(&program["replacement"])?,
                false,
            );
            json!({"calls": ctx.calls})
        }
        "_deprecated_file" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "deprecated_file_included", 4);
            wprs_hooks::deprecated_file(
                &mut ctx,
                &hex(&program["file"])?,
                &hex(&program["version"])?,
                &hex(&program["replacement"])?,
                &hex(&program["message"])?,
                false,
            );
            json!({"calls": ctx.calls})
        }
        "_deprecated_argument" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "deprecated_argument_run", 3);
            wprs_hooks::deprecated_argument(
                &mut ctx,
                &hex(&program["name"])?,
                &hex(&program["version"])?,
                &hex(&program["message"])?,
                false,
            );
            json!({"calls": ctx.calls})
        }
        "_deprecated_hook" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "deprecated_hook_run", 4);
            wprs_hooks::deprecated_hook(
                &mut ctx,
                &hex(&program["hook"])?,
                &hex(&program["version"])?,
                &hex(&program["replacement"])?,
                &hex(&program["message"])?,
                false,
            );
            json!({"calls": ctx.calls})
        }
        "_doing_it_wrong" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "doing_it_wrong_run", 3);
            wprs_hooks::doing_it_wrong(
                &mut ctx,
                &hex(&program["name"])?,
                &hex(&program["message"])?,
                &hex(&program["version"])?,
                false,
            );
            json!({"calls": ctx.calls})
        }
        "wp_has_noncharacters" => json!(wprs_formatting::utf8::wp_has_noncharacters(&text()?)),
        "_wp_has_noncharacters_fallback" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "deprecated_function_run", 3);
            let res =
                wprs_formatting::utf8::wp_has_noncharacters_fallback(&mut ctx, &text()?, false);
            json!({"result": res, "calls": ctx.calls})
        }
        "_wp_scan_utf8" => {
            let input = text()?;
            let mut at = program["at"].as_u64().ok_or("Missing at")? as usize;
            let mut invalid_length = 0usize;
            let max_bytes = program["max_bytes"].as_u64().map(|v| v as usize);
            let max_code_points = program["max_code_points"].as_u64().map(|v| v as usize);
            let mut has_noncharacters = false;
            let count = wprs_formatting::utf8::wp_scan_utf8(
                &input,
                &mut at,
                &mut invalid_length,
                max_bytes,
                max_code_points,
                &mut has_noncharacters,
            );
            json!({
                "count": count,
                "at": at,
                "invalid_length": invalid_length,
                "has_noncharacters": has_noncharacters,
            })
        }
        "_wp_is_valid_utf8_fallback" => {
            json!(wprs_formatting::utf8::wp_is_valid_utf8_fallback(&text()?))
        }
        "_wp_scrub_utf8_fallback" => bytes(wprs_formatting::utf8::wp_scrub_utf8_fallback(&text()?)),
        "_wp_utf8_codepoint_count" => {
            let offset = program["byte_offset"].as_i64().unwrap_or(0);
            let max_len = program["max_byte_length"].as_i64();
            json!(wprs_formatting::utf8::wp_utf8_codepoint_count(
                &text()?,
                offset,
                max_len
            ))
        }
        "_wp_utf8_codepoint_span" => {
            let offset = program["byte_offset"].as_u64().unwrap_or(0) as usize;
            let max_cp = program["max_code_points"].as_u64().unwrap_or(0) as usize;
            let mut found = 0usize;
            let span =
                wprs_formatting::utf8::wp_utf8_codepoint_span(&text()?, offset, max_cp, &mut found);
            json!({"span": span, "found": found})
        }
        "_wp_utf8_encode_fallback" => {
            bytes(wprs_formatting::utf8::wp_utf8_encode_fallback(&text()?))
        }
        "_wp_utf8_decode_fallback" => {
            bytes(wprs_formatting::utf8::wp_utf8_decode_fallback(&text()?))
        }
        "_wp_json_convert_string" => bytes(f::_wp_json_convert_string(&text()?)),
        "_wp_json_sanity_check" => {
            let val = value_in(&program["value"])?;
            let depth = program["depth"].as_i64().unwrap_or(512);
            match f::_wp_json_sanity_check(&val, depth) {
                Ok(cleaned) => json!({"ok": true, "value": transport(&cleaned)}),
                Err(e) => json!({"ok": false, "error": e}),
            }
        }
        "_wp_filter_build_unique_id" => {
            let hook_name = hex(&program["hook_name"])?;
            let priority = program["priority"].as_i64().unwrap_or(10);
            let cb = callback_value_in(&program["callback"])?;
            match wprs_hooks::filter_build_unique_id(&hook_name, &cb, priority) {
                Some(id) => bytes(id),
                None => Json::Null,
            }
        }
        "plugin_basename" => {
            let paths = plugin_paths_in(&program["plugin_paths"])?;
            bytes(wprs_hooks::plugin_basename(
                &text()?,
                VIRTUAL_PLUGIN_DIR,
                VIRTUAL_MU_PLUGIN_DIR,
                &paths,
            ))
        }
        "wp_register_plugin_realpath" => {
            let mut paths = plugin_paths_in(&program["plugin_paths"])?;
            let real = match &program["realpath"] {
                Json::Null => None,
                v => Some(hex(v)?),
            };
            let ok = wprs_hooks::register_plugin_realpath(
                &text()?,
                real.as_deref(),
                VIRTUAL_PLUGIN_DIR,
                VIRTUAL_MU_PLUGIN_DIR,
                &mut paths,
            );
            let encoded_paths: Vec<Json> = paths
                .into_iter()
                .map(|(k, v)| json!([bytes(k), bytes(v)]))
                .collect();
            json!({"ok": ok, "paths": encoded_paths})
        }
        "plugin_dir_path" => bytes(wprs_hooks::plugin_dir_path(&text()?)),
        "plugins_url" | "plugin_dir_url" => {
            let mut ctx = Context::default();
            let filter_rep = match &program["filter"] {
                Json::Null => None,
                v => Some(Value::String(hex(v)?)),
            };
            ctx.hooks.add(
                "plugins_url",
                "observer",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        ctx.calls
                            .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                        filter_rep.clone().unwrap_or_else(|| args[0].clone())
                    }),
                },
            );
            let paths = plugin_paths_in(&program["plugin_paths"])?;
            let res = if function == "plugins_url" {
                wprs_hooks::plugins_url(
                    &mut ctx,
                    &hex(&program["path"])?,
                    &hex(&program["plugin"])?,
                    VIRTUAL_PLUGIN_DIR,
                    VIRTUAL_MU_PLUGIN_DIR,
                    VIRTUAL_PLUGIN_URL,
                    VIRTUAL_MU_PLUGIN_URL,
                    &paths,
                )
            } else {
                wprs_hooks::plugin_dir_url(
                    &mut ctx,
                    &text()?,
                    VIRTUAL_PLUGIN_DIR,
                    VIRTUAL_MU_PLUGIN_DIR,
                    VIRTUAL_PLUGIN_URL,
                    VIRTUAL_MU_PLUGIN_URL,
                    &paths,
                )
            };
            json!({"result": bytes(res), "calls": ctx.calls})
        }
        "register_activation_hook" | "register_deactivation_hook" => {
            let mut ctx = Context::default();
            let paths = plugin_paths_in(&program["plugin_paths"])?;
            let cb = make_action_or_filter_cb("cb".into(), None, None);
            let hook = if function == "register_activation_hook" {
                wprs_hooks::register_activation_hook(
                    &mut ctx,
                    &text()?,
                    "cb",
                    cb,
                    VIRTUAL_PLUGIN_DIR,
                    VIRTUAL_MU_PLUGIN_DIR,
                    &paths,
                )
            } else {
                wprs_hooks::register_deactivation_hook(
                    &mut ctx,
                    &text()?,
                    "cb",
                    cb,
                    VIRTUAL_PLUGIN_DIR,
                    VIRTUAL_MU_PLUGIN_DIR,
                    &paths,
                )
            };
            let has = transport(&ctx.hooks.has_action(&hook, Some("cb"), None));
            wprs_hooks::do_action(&mut ctx, &hook, &[Value::String(b"arg1".to_vec())]);
            json!({"hook": hook, "has": has, "calls": ctx.calls})
        }
        "register_uninstall_hook" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "doing_it_wrong_run", 3);
            let paths = plugin_paths_in(&program["plugin_paths"])?;
            let mut uninstallable = array_in(&program["initial"])?;
            let cb = callback_value_in(&program["callback"])?;
            let updated = wprs_hooks::register_uninstall_hook(
                &mut ctx,
                &text()?,
                &cb,
                &mut uninstallable,
                VIRTUAL_PLUGIN_DIR,
                VIRTUAL_MU_PLUGIN_DIR,
                &paths,
                false,
            );
            json!({
                "updated": updated,
                "uninstallable": transport(&Value::Array(uninstallable)),
                "calls": ctx.calls,
            })
        }
        "add_action"
        | "remove_action"
        | "remove_all_actions"
        | "has_action"
        | "current_action"
        | "doing_action"
        | "apply_filters_ref_array"
        | "do_action_ref_array"
        | "_wp_call_all_hook"
        | "apply_filters_deprecated"
        | "do_action_deprecated" => replay_plugin_hook_fn(function, &program)?,
        "_http_build_query" => {
            let data = value_in(&program["data"])?;
            let prefix = if program["prefix"].is_null() {
                None
            } else {
                Some(hex(&program["prefix"])?)
            };
            let sep = if program["sep"].is_null() {
                None
            } else {
                Some(hex(&program["sep"])?)
            };
            let key = hex(&program["key"])?;
            let urlencode = program["urlencode"].as_bool().unwrap_or(true);
            bytes(wprs_formatting::query_arg::_http_build_query(
                &data,
                prefix.as_deref(),
                sep.as_deref(),
                &key,
                urlencode,
            ))
        }
        "remove_query_arg" => {
            let mut ctx = Context::default();
            let key = value_in(&program["key"])?;
            let query = hex(&program["query"])?;
            let res = wprs_formatting::query_arg::remove_query_arg(&mut ctx, &key, &query)
                .map_err(|e| e.to_string())?;
            bytes(res)
        }
        "wp_removable_query_args" => {
            let mut ctx = Context::default();
            let extra = if program["extra"].is_null() {
                None
            } else {
                Some(hex(&program["extra"])?)
            };
            ctx.hooks.add(
                "removable_query_args",
                "obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        ctx.calls.push(transport(&args[0]));
                        let mut out = args[0].clone();
                        if let (Some(e), Value::Array(arr)) = (&extra, &mut out) {
                            let next = arr
                                .iter()
                                .filter_map(|(k, _)| match k {
                                    wprs_php::Key::Int(i) => Some(*i + 1),
                                    _ => None,
                                })
                                .max()
                                .unwrap_or(0);
                            arr.insert(wprs_php::Key::Int(next), Value::String(e.clone()));
                        }
                        out
                    }),
                },
            );
            let res = wprs_hooks::wp_removable_query_args(&mut ctx);
            json!({"result": transport(&res), "calls": ctx.calls})
        }
        "add_magic_quotes" => {
            let arr = array_in(&program["array"])?;
            transport(&Value::Array(f::add_magic_quotes(&arr)))
        }
        "wp_parse_args" => {
            let mut ctx = Context::default();
            let args = value_in(&program["args"])?;
            let defaults = value_in(&program["defaults"])?;
            transport(&Value::Array(wprs_formatting::query_arg::wp_parse_args(
                &mut ctx, &args, &defaults,
            )))
        }
        "wp_recursive_ksort" => {
            let mut arr = array_in(&program["array"])?;
            f::wp_recursive_ksort(&mut arr);
            transport(&Value::Array(arr))
        }
        "wp_list_sort" => {
            let list = value_in(&program["list"])?;
            let orderby = value_in(&program["orderby"])?;
            let order = hex(&program["order"])?;
            let preserve_keys = program["preserve_keys"].as_bool().unwrap_or(false);
            transport(&Value::Array(f::wp_list_sort(
                &list,
                &orderby,
                &order,
                preserve_keys,
            )))
        }
        "wp_extract_urls" => {
            let urls = wprs_formatting::query_arg::wp_extract_urls(&text()?);
            let mut arr = wprs_php::PhpArray::new();
            for (i, u) in urls.into_iter().enumerate() {
                arr.insert(wprs_php::Key::Int(i as i64), Value::String(u));
            }
            transport(&Value::Array(arr))
        }
        "_wp_json_prepare_data" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "deprecated_function_run", 3);
            let val = value_in(&program["value"])?;
            let res = wprs_hooks::wp_json_prepare_data(&mut ctx, val, false);
            json!({"result": transport(&res), "calls": ctx.calls})
        }
        "wp_check_jsonp_callback" => {
            json!(f::wp_check_jsonp_callback(&value_in(&program["value"])?))
        }
        "wp_json_encode" => {
            let val = value_in(&program["value"])?;
            let flags = program["flags"].as_i64().unwrap_or(0);
            let depth = program["depth"].as_i64().unwrap_or(512);
            match f::wp_json_encode(&val, flags, depth) {
                Some(out) => bytes(out),
                None => json!(false),
            }
        }
        "force_ssl_admin" => {
            let mut forced = false;
            let ops = program["ops"].as_array().ok_or("Missing ops")?;
            let out: Vec<bool> = ops
                .iter()
                .map(|op| {
                    let arg = if op.is_null() {
                        None
                    } else {
                        Some(op.as_bool().unwrap_or(false))
                    };
                    f::force_ssl_admin(&mut forced, arg)
                })
                .collect();
            json!(out)
        }
        "wp_suspend_cache_invalidation" => {
            let mut suspended = false;
            let ops = program["ops"].as_array().ok_or("Missing ops")?;
            let out: Vec<bool> = ops
                .iter()
                .map(|op| {
                    f::wp_suspend_cache_invalidation(&mut suspended, op.as_bool().unwrap_or(true))
                })
                .collect();
            json!(out)
        }
        "_wp_timezone_choice_usort_callback" => {
            let a = array_in(&program["a"])?;
            let b = array_in(&program["b"])?;
            let r = f::_wp_timezone_choice_usort_callback(&a, &b);
            json!(r.signum())
        }
        "wp_find_hierarchy_loop_tortoise_hare" => {
            let parents = array_in(&program["parents"])?;
            let start = value_in(&program["start"])?;
            let override_map = array_in(&program["override"])?;
            let return_loop = program["return_loop"].as_bool().unwrap_or(false);
            let mut cb = |id: &Value, _: &[Value]| -> Value {
                let k = match id {
                    Value::Int(i) => wprs_php::Key::Int(*i),
                    Value::String(s) => wprs_php::Key::from_bytes(s.clone()),
                    _ => wprs_php::Key::Int(id.to_int()),
                };
                parents.get(&k).cloned().unwrap_or(Value::Int(0))
            };
            transport(&f::wp_find_hierarchy_loop_tortoise_hare(
                &mut cb,
                &start,
                &override_map,
                &[],
                return_loop,
            ))
        }
        "wp_find_hierarchy_loop" => {
            let parents = array_in(&program["parents"])?;
            let start = value_in(&program["start"])?;
            let start_parent = value_in(&program["start_parent"])?;
            let mut cb = |id: &Value, _: &[Value]| -> Value {
                let k = match id {
                    Value::Int(i) => wprs_php::Key::Int(*i),
                    Value::String(s) => wprs_php::Key::from_bytes(s.clone()),
                    _ => wprs_php::Key::Int(id.to_int()),
                };
                parents.get(&k).cloned().unwrap_or(Value::Int(0))
            };
            transport(&Value::Array(f::wp_find_hierarchy_loop(
                &mut cb,
                &start,
                Some(&start_parent),
                &[],
            )))
        }
        "_validate_cache_id" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "doing_it_wrong_run", 3);
            let val = value_in(&program["value"])?;
            let ok = wprs_hooks::validate_cache_id(&mut ctx, &val, false);
            json!({"result": ok, "calls": ctx.calls})
        }
        "xmlrpc_getposttitle" => {
            let default_title = hex(&program["default"])?;
            bytes(f::xmlrpc_getposttitle(&text()?, &default_title))
        }
        "xmlrpc_getpostcategory" => {
            let default_cat = value_in(&program["default"])?;
            transport(&f::xmlrpc_getpostcategory(&text()?, &default_cat))
        }
        "xmlrpc_removepostdata" => bytes(f::xmlrpc_removepostdata(&text()?)),
        "wp_get_wp_version" => json!(f::wp_get_wp_version()),
        "is_wp_version_compatible" => {
            let req = value_in(&program["required"])?;
            json!(f::is_wp_version_compatible(&req, f::wp_get_wp_version()))
        }
        "is_php_version_compatible" => {
            let req = value_in(&program["required"])?;
            json!(f::is_php_version_compatible(&req, "8.3.31"))
        }
        "wp_get_default_update_php_url" => json!(f::wp_get_default_update_php_url()),
        "wp_get_default_update_https_url" => json!(f::wp_get_default_update_https_url()),
        "wp_get_update_php_url"
        | "wp_get_update_https_url"
        | "wp_get_direct_php_update_url"
        | "wp_get_direct_update_https_url" => {
            let mut ctx = Context::default();
            let env = if program["env"].is_null() {
                None
            } else {
                Some(hex(&program["env"])?)
            };
            let filter = if program["filter"].is_null() {
                None
            } else {
                Some(hex(&program["filter"])?)
            };
            let hook = match function {
                "wp_get_update_php_url" => "wp_update_php_url",
                "wp_get_update_https_url" => "wp_update_https_url",
                "wp_get_direct_php_update_url" => "wp_direct_php_update_url",
                _ => "wp_direct_update_https_url",
            };
            ctx.hooks.add(
                hook,
                "obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        ctx.calls.push(transport(&args[0]));
                        filter
                            .as_ref()
                            .map_or_else(|| args[0].clone(), |f| Value::String(f.clone()))
                    }),
                },
            );
            let res = match function {
                "wp_get_update_php_url" => {
                    wprs_hooks::wp_get_update_php_url(&mut ctx, env.as_deref())
                }
                "wp_get_update_https_url" => {
                    wprs_hooks::wp_get_update_https_url(&mut ctx, env.as_deref())
                }
                "wp_get_direct_php_update_url" => {
                    wprs_hooks::wp_get_direct_php_update_url(&mut ctx, env.as_deref())
                }
                _ => wprs_hooks::wp_get_direct_update_https_url(&mut ctx, env.as_deref()),
            };
            json!({"result": transport(&res), "calls": ctx.calls})
        }
        "wp_get_update_php_annotation" | "wp_update_php_annotation" => {
            let mut ctx = Context::default();
            let env = if program["env"].is_null() {
                None
            } else {
                Some(hex(&program["env"])?)
            };
            let filter = if program["filter"].is_null() {
                None
            } else {
                Some(hex(&program["filter"])?)
            };
            ctx.hooks.add(
                "wp_update_php_url",
                "obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(move |_: &mut Context, args| {
                        filter
                            .as_ref()
                            .map_or_else(|| args[0].clone(), |f| Value::String(f.clone()))
                    }),
                },
            );
            if function == "wp_get_update_php_annotation" {
                let res = wprs_formatting::query_arg::wp_get_update_php_annotation(
                    &mut ctx,
                    env.as_deref(),
                )
                .map_err(|e| e.to_string())?;
                bytes(res)
            } else {
                let before = hex(&program["before"])?;
                let after = hex(&program["after"])?;
                let display = program["display"].as_bool().unwrap_or(true);
                let (ret, echoed) = wprs_formatting::query_arg::wp_update_php_annotation(
                    &mut ctx,
                    &before,
                    &after,
                    display,
                    env.as_deref(),
                )
                .map_err(|e| e.to_string())?;
                json!({
                    "return": ret.map_or(json!(null), bytes),
                    "echoed": bytes(echoed),
                })
            }
        }
        "wp_direct_php_update_button" => {
            let mut ctx = Context::default();
            let env = if program["env"].is_null() {
                None
            } else {
                Some(hex(&program["env"])?)
            };
            let filter = if program["filter"].is_null() {
                None
            } else {
                Some(hex(&program["filter"])?)
            };
            ctx.hooks.add(
                "wp_direct_php_update_url",
                "obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(move |_: &mut Context, args| {
                        filter
                            .as_ref()
                            .map_or_else(|| args[0].clone(), |f| Value::String(f.clone()))
                    }),
                },
            );
            let res =
                wprs_formatting::query_arg::wp_direct_php_update_button(&mut ctx, env.as_deref())
                    .map_err(|e| e.to_string())?;
            bytes(res)
        }
        "wp_get_admin_notice" | "wp_admin_notice" => {
            let mut ctx = Context::default();
            let filter_type = if program["filter_type"].is_null() {
                None
            } else {
                Some(hex(&program["filter_type"])?)
            };
            let filter_markup = if program["filter_markup"].is_null() {
                None
            } else {
                Some(hex(&program["filter_markup"])?)
            };
            ctx.hooks.add(
                "doing_it_wrong_run",
                "diw",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(|ctx: &mut Context, args| {
                        ctx.calls.push(json!([
                            "diw",
                            args.iter().map(transport).collect::<Vec<_>>()
                        ]));
                        Value::Null
                    }),
                },
            );
            ctx.hooks.add(
                "wp_admin_notice_args",
                "args_obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        ctx.calls
                            .push(json!(["args", transport(&args[0]), transport(&args[1])]));
                        let mut out = args[0].clone();
                        if let (Some(ft), Value::Array(arr)) = (&filter_type, &mut out) {
                            arr.insert(
                                wprs_php::Key::from_bytes(b"type".to_vec()),
                                Value::String(ft.clone()),
                            );
                        }
                        out
                    }),
                },
            );
            ctx.hooks.add(
                "wp_admin_notice_markup",
                "markup_obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        ctx.calls.push(json!(["markup", transport(&args[0])]));
                        filter_markup
                            .as_ref()
                            .map_or_else(|| args[0].clone(), |m| Value::String(m.clone()))
                    }),
                },
            );
            ctx.hooks.add(
                "wp_admin_notice",
                "act_obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|ctx: &mut Context, args| {
                        ctx.calls
                            .push(json!(["action", transport(&args[0]), transport(&args[1])]));
                        Value::Null
                    }),
                },
            );
            let msg = hex(&program["message"])?;
            let args = value_in(&program["args"])?;
            let res = if function == "wp_get_admin_notice" {
                wprs_formatting::query_arg::wp_get_admin_notice(&mut ctx, &msg, &args, false)
                    .map_err(|e| e.to_string())?
            } else {
                wprs_formatting::query_arg::wp_admin_notice(&mut ctx, &msg, &args, false)
                    .map_err(|e| e.to_string())?
            };
            json!({"result": bytes(res), "calls": ctx.calls})
        }
        "wp_fast_hash" => bytes(wprs_auth::fast_hash::wp_fast_hash(&text()?)),
        "wp_verify_fast_hash" => {
            let msg = text()?;
            let hash = if program["match"].as_bool().unwrap_or(false) {
                wprs_auth::fast_hash::wp_fast_hash(&msg)
            } else {
                hex(&program["hash"])?
            };
            json!(wprs_auth::fast_hash::wp_verify_fast_hash(&msg, &hash).unwrap_or(false))
        }
        "wp_timezone_string" => {
            let tz = value_in(&program["timezone_string"])?;
            let off = value_in(&program["gmt_offset"])?;
            bytes(wprs_formatting::time::wp_timezone_string(&tz, &off))
        }
        "get_weekstartend" => {
            let mysql = hex(&program["mysql"])?;
            let sow = value_in(&program["start_of_week"])?;
            let default_sow = program["default_start_of_week"].as_i64().unwrap_or(1);
            let res = wprs_formatting::time::get_weekstartend(&mysql, &sow, default_sow);
            transport(&Value::Array(res))
        }
        "wp_maybe_decline_date" => {
            let date = hex(&program["date"])?;
            let format = hex(&program["format"])?;
            let decline_on = program["decline_on"].as_bool().unwrap_or(false);
            let months: &[(&str, &str)] = &[
                ("January", "JanGen"),
                ("February", "FebGen"),
                ("March", "MarGen"),
                ("April", "AprGen"),
                ("May", "MayGen"),
                ("June", "JunGen"),
                ("July", "JulGen"),
                ("August", "AugGen"),
                ("September", "SepGen"),
                ("October", "OctGen"),
                ("November", "NovGen"),
                ("December", "DecGen"),
            ];
            bytes(wprs_formatting::time::wp_maybe_decline_date(
                &date, &format, decline_on, months,
            ))
        }
        "wp_date" => {
            let mut ctx = Context::default();
            if let Some(prefix) = program.get("filter_prefix").and_then(Json::as_str) {
                let pref = hex(&Json::String(prefix.to_owned()))?;
                ctx.hooks.add(
                    "wp_date",
                    "f",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 4,
                        function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                            ctx.calls
                                .push(json!([transport(&args[0]), transport(&args[1])]));
                            let mut out = pref.clone();
                            if let Value::String(s) = &args[0] {
                                out.extend_from_slice(s);
                            }
                            Value::String(out)
                        }),
                    },
                );
            }
            let fmt = hex(&program["format"])?;
            let ts = value_in(&program["timestamp"])?;
            let tz_opt = program
                .get("timezone")
                .and_then(Json::as_str)
                .and_then(|s| wprs_formatting::time::SiteZone::from_wp_options(s, 0.0));
            let site_tz_str = program["site_tz"].as_str().unwrap_or("");
            let site_off = program["site_offset"].as_f64().unwrap_or(0.0);
            let site_zone = wprs_formatting::time::SiteZone::from_wp_options(site_tz_str, site_off)
                .unwrap_or(wprs_formatting::time::SiteZone::Fixed(0));
            let res =
                wprs_formatting::time::wp_date(&mut ctx, &fmt, &ts, tz_opt, site_zone, || {
                    1_700_000_000
                });
            json!({"result": transport(&res), "calls": ctx.calls})
        }
        "date_i18n" => {
            let mut ctx = Context::default();
            if let Some(prefix) = program.get("filter_prefix").and_then(Json::as_str) {
                let pref = hex(&Json::String(prefix.to_owned()))?;
                ctx.hooks.add(
                    "date_i18n",
                    "f",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 4,
                        function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                            ctx.calls.push(json!([
                                transport(&args[0]),
                                transport(&args[1]),
                                transport(&args[3])
                            ]));
                            let mut out = pref.clone();
                            match &args[0] {
                                Value::String(s) => out.extend_from_slice(s),
                                Value::Int(n) => out.extend_from_slice(n.to_string().as_bytes()),
                                _ => {}
                            }
                            Value::String(out)
                        }),
                    },
                );
            }
            let fmt = hex(&program["format"])?;
            let ts = value_in(&program["timestamp"])?;
            let gmt = program["gmt"].as_bool().unwrap_or(false);
            let site_tz_str = program["site_tz"].as_str().unwrap_or("");
            let site_off = program["site_offset"].as_f64().unwrap_or(0.0);
            let site_zone = wprs_formatting::time::SiteZone::from_wp_options(site_tz_str, site_off)
                .unwrap_or(wprs_formatting::time::SiteZone::Fixed(0));
            let res = wprs_formatting::time::date_i18n(
                &mut ctx,
                &fmt,
                &ts,
                gmt,
                site_zone,
                site_off,
                || 1_700_000_000,
            );
            json!({"result": transport(&res), "calls": ctx.calls})
        }
        "mysql2date" => {
            let mut ctx = Context::default();
            let fmt = hex(&program["format"])?;
            let date = hex(&program["date"])?;
            let translate = program["translate"].as_bool().unwrap_or(true);
            let site_tz_str = program["site_tz"].as_str().unwrap_or("");
            let site_off = program["site_offset"].as_f64().unwrap_or(0.0);
            let site_zone = wprs_formatting::time::SiteZone::from_wp_options(site_tz_str, site_off)
                .unwrap_or(wprs_formatting::time::SiteZone::Fixed(0));
            let res =
                wprs_formatting::time::mysql2date(&mut ctx, &fmt, &date, translate, site_zone);
            transport(&res)
        }
        "current_time" => {
            let kind = hex(&program["type"])?;
            let gmt = program["gmt"].as_bool().unwrap_or(false);
            let site_tz_str = program["site_tz"].as_str().unwrap_or("");
            let site_off = program["site_offset"].as_f64().unwrap_or(0.0);
            let site_zone = wprs_formatting::time::SiteZone::from_wp_options(site_tz_str, site_off)
                .unwrap_or(wprs_formatting::time::SiteZone::Fixed(0));
            let now = 1_700_000_000i64;
            if kind == b"timestamp_diff" {
                let local = wprs_formatting::time::current_time(
                    b"timestamp",
                    false,
                    site_zone,
                    site_off,
                    now,
                );
                let utc = wprs_formatting::time::current_time(
                    b"timestamp",
                    true,
                    site_zone,
                    site_off,
                    now,
                );
                json!(local.to_int() - utc.to_int())
            } else {
                let res = wprs_formatting::time::current_time(&kind, gmt, site_zone, site_off, now);
                transport(&res)
            }
        }
        "is_new_day" => {
            let cur = value_in(&program["currentday"])?;
            let prev = value_in(&program["previousday"])?;
            json!(f::is_new_day(&cur, &prev))
        }
        "wp_get_raw_referer" => {
            let req = if program["request"].is_null() {
                None
            } else {
                Some(value_in(&program["request"])?)
            };
            let hdr = if program["server"].is_null() {
                None
            } else {
                Some(value_in(&program["server"])?)
            };
            let res = wprs_formatting::query_arg::wp_get_raw_referer(req.as_ref(), hdr.as_ref());
            transport(&res)
        }
        "wp_referer_field" => {
            let mut ctx = Context::default();
            let uri = hex(&program["request_uri"])?;
            let display = program["display"].as_bool().unwrap_or(true);
            let (ret, echoed) =
                wprs_formatting::query_arg::wp_referer_field(&mut ctx, &uri, display)
                    .map_err(|e| format!("{e:?}"))?;
            json!({"return": bytes(ret), "echo": bytes(echoed)})
        }
        "wp_nonce_url" => {
            let mut ctx = Context::default();
            let url = hex(&program["url"])?;
            let name = hex(&program["name"])?;
            let res =
                wprs_formatting::query_arg::wp_nonce_url(&mut ctx, &url, b"NONCE_TOKEN", &name)
                    .map_err(|e| format!("{e:?}"))?;
            bytes(res)
        }
        "wp_nonce_field" => {
            let mut ctx = Context::default();
            let name = hex(&program["name"])?;
            let referer = program["referer"].as_bool().unwrap_or(true);
            let display = program["display"].as_bool().unwrap_or(true);
            let uri = hex(&program["request_uri"])?;
            let (ret, echoed) = wprs_formatting::query_arg::wp_nonce_field(
                &mut ctx,
                b"NONCE_TOKEN",
                &name,
                referer,
                display,
                &uri,
            )?;
            json!({"return": bytes(ret), "echo": bytes(echoed)})
        }
        "mbstring_binary_safe_encoding" => {
            let reset = program["reset"].as_bool().unwrap_or(false);
            transport(&f::mbstring_binary_safe_encoding(reset))
        }
        "reset_mbstring_encoding" => transport(&f::reset_mbstring_encoding()),
        "is_lighttpd_before_150" => {
            let sw = hex(&program["server_software"])?;
            json!(f::is_lighttpd_before_150(&sw))
        }
        "apache_mod_loaded" => {
            let mod_name = hex(&program["mod"])?;
            let default_val = program["default"].as_bool().unwrap_or(false);
            let is_apache = program["is_apache"].as_bool().unwrap_or(false);
            json!(f::apache_mod_loaded(&mod_name, default_val, is_apache, &[]))
        }
        "iis7_supports_permalinks" => {
            let mut ctx = Context::default();
            if let Some(ov) = program.get("filter").and_then(Json::as_bool) {
                ctx.hooks.add(
                    "iis7_supports_permalinks",
                    "f",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 1,
                        function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                            ctx.calls.push(transport(&args[0]));
                            Value::Bool(ov)
                        }),
                    },
                );
            }
            let is_iis7 = program["is_iis7"].as_bool().unwrap_or(false);
            let has_rw = program["has_rewrite"].as_bool().unwrap_or(false);
            let res = wprs_hooks::iis7_supports_permalinks(&mut ctx, is_iis7, true, has_rw, b"cli");
            json!({"result": transport(&res), "calls": ctx.calls})
        }
        "_mce_set_direction" => {
            let init = match value_in(&program["mce_init"])? {
                Value::Array(a) => a,
                _ => wprs_php::PhpArray::new(),
            };
            let is_rtl = program["is_rtl"].as_bool().unwrap_or(false);
            transport(&Value::Array(f::_mce_set_direction(&init, is_rtl)))
        }
        "_config_wp_home" => {
            let url = hex(&program["url"])?;
            bytes(f::_config_wp_home(&url, Some(b"http://wp-config.example/")))
        }
        "_config_wp_siteurl" => {
            let url = hex(&program["url"])?;
            bytes(f::_config_wp_siteurl(
                &url,
                Some(b"http://wp-config.example/"),
            ))
        }
        "wp_is_serving_rest_request" => json!(f::wp_is_serving_rest_request(None)),
        "_device_can_upload" => {
            let ua = hex(&program["ua"])?;
            let is_mobile = program["is_mobile"].as_bool().unwrap_or(false);
            json!(f::_device_can_upload(is_mobile, &ua))
        }
        "wp_post_preview_js" => {
            let is_preview = program["is_preview"].as_bool().unwrap_or(false);
            let post_id = program["post_id"].as_i64();
            bytes(f::wp_post_preview_js(is_preview, post_id))
        }
        "wp_generate_uuid4" => {
            let mut state: u64 = 0x1234_5678_9abc_def0;
            let uuid = f::wp_generate_uuid4(|| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                (state >> 32) as u16
            });
            json!({
                "len": uuid.len(),
                "is_v4": f::wp_is_uuid(uuid.as_bytes(), Some(4)),
            })
        }
        "_wp_check_existing_file_names" => {
            let filename = hex(&program["filename"])?;
            let files: Vec<Vec<u8>> = program["files"]
                .as_array()
                .ok_or("files must be array")?
                .iter()
                .map(hex)
                .collect::<Result<_, _>>()?;
            json!(f::_wp_check_existing_file_names(&filename, &files))
        }
        "_wp_check_alternate_file_names" => {
            let tmp = make_temp_dir("alt_files")?;
            if let Some(disk) = program["disk"].as_array() {
                for entry in disk {
                    let name = String::from_utf8(hex(entry)?).map_err(|e| e.to_string())?;
                    let p = tmp.join(name);
                    if let Some(parent) = p.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::write(p, b"x");
                }
            }
            let filenames: Vec<Vec<u8>> = program["filenames"]
                .as_array()
                .ok_or("filenames")?
                .iter()
                .map(hex)
                .collect::<Result<_, _>>()?;
            let files: Vec<Vec<u8>> = program["files"]
                .as_array()
                .ok_or("files")?
                .iter()
                .map(hex)
                .collect::<Result<_, _>>()?;
            let dir = format!("{}/", tmp.display());
            let res = f::_wp_check_alternate_file_names(&filenames, dir.as_bytes(), &files);
            let _ = std::fs::remove_dir_all(&tmp);
            json!(res)
        }
        "wp_mkdir_p" => {
            let tmp = make_temp_dir("mkdir_p")?;
            if let Some(pre) = program["pre_file"].as_str() {
                let _ = std::fs::write(tmp.join(pre), b"x");
            }
            let rel = String::from_utf8(hex(&program["rel"])?).map_err(|e| e.to_string())?;
            let target = format!("{}/{rel}", tmp.display());
            let res = f::wp_mkdir_p(target.as_bytes());
            let is_dir = std::path::Path::new(&target).is_dir();
            let _ = std::fs::remove_dir_all(&tmp);
            json!({"result": res, "is_dir": is_dir})
        }
        "wp_is_writable" | "win_is_writable" => {
            let tmp = make_temp_dir("writable")?;
            let kind = program["kind"].as_str().unwrap_or("dir");
            let target = match kind {
                "dir" => tmp.clone(),
                "dir_slash" => std::path::PathBuf::from(format!("{}/", tmp.display())),
                "file" => {
                    let p = tmp.join("f.txt");
                    let _ = std::fs::write(&p, b"hi");
                    p
                }
                "missing" => tmp.join("does_not_exist.txt"),
                "missing_nested" => tmp.join("no_such_dir").join("f.txt"),
                _ => tmp.clone(),
            };
            let target_s = target.to_string_lossy().into_owned();
            let res = if function == "wp_is_writable" {
                f::wp_is_writable(target_s.as_bytes())
            } else {
                f::win_is_writable(target_s.as_bytes())
            };
            let _ = std::fs::remove_dir_all(&tmp);
            json!(res)
        }
        "wp_filesize" => {
            let tmp = make_temp_dir("filesize")?;
            let mut ctx = Context::default();
            if !program["pre"].is_null() {
                let pre = value_in(&program["pre"])?;
                ctx.hooks.add(
                    "pre_wp_filesize",
                    "f",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 2,
                        function: std::sync::Arc::new(move |ctx: &mut Context, _| {
                            ctx.calls.push(json!("pre"));
                            pre.clone()
                        }),
                    },
                );
            }
            if !program["post"].is_null() {
                let post = value_in(&program["post"])?;
                ctx.hooks.add(
                    "wp_filesize",
                    "f",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 2,
                        function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                            ctx.calls.push(json!(["post", transport(&args[0])]));
                            post.clone()
                        }),
                    },
                );
            }
            let path = if let Some(content) = program.get("content").and_then(Json::as_str) {
                let p = tmp.join("sample.bin");
                let _ = std::fs::write(&p, hex(&Json::String(content.to_owned()))?);
                p
            } else {
                tmp.join("missing.bin")
            };
            let res = wprs_hooks::wp_filesize(&mut ctx, path.to_string_lossy().as_bytes());
            let _ = std::fs::remove_dir_all(&tmp);
            json!({"result": res, "calls": ctx.calls})
        }
        "wp_delete_file" => {
            let tmp = make_temp_dir("del_file")?;
            let mut ctx = Context::default();
            let p = tmp.join("target.txt");
            if program["exists"].as_bool().unwrap_or(false) {
                let _ = std::fs::write(&p, b"bye");
            }
            let block = program["block"].as_bool().unwrap_or(false);
            ctx.hooks.add(
                "wp_delete_file",
                "f",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        ctx.calls.push(json!("wp_delete_file"));
                        if block {
                            Value::String(Vec::new())
                        } else {
                            args[0].clone()
                        }
                    }),
                },
            );
            let res = wprs_hooks::wp_delete_file(&mut ctx, p.to_string_lossy().as_bytes());
            let still_exists = p.exists();
            let _ = std::fs::remove_dir_all(&tmp);
            json!({"result": res, "still_exists": still_exists, "calls": ctx.calls})
        }
        "wp_delete_file_from_directory" => {
            let tmp = make_temp_dir("del_from_dir")?;
            let sub = tmp.join("allowed");
            let other = tmp.join("outside");
            let _ = std::fs::create_dir_all(&sub);
            let _ = std::fs::create_dir_all(&other);
            let target = match program["where"].as_str().unwrap_or("inside") {
                "inside" => {
                    let p = sub.join("a.txt");
                    let _ = std::fs::write(&p, b"x");
                    p
                }
                "outside" => {
                    let p = other.join("b.txt");
                    let _ = std::fs::write(&p, b"x");
                    p
                }
                "traversal" => {
                    let p = other.join("c.txt");
                    let _ = std::fs::write(&p, b"x");
                    sub.join("../outside/c.txt")
                }
                _ => sub.join("missing.txt"),
            };
            let mut ctx = Context::default();
            let res = wprs_hooks::wp_delete_file_from_directory(
                &mut ctx,
                target.to_string_lossy().as_bytes(),
                sub.to_string_lossy().as_bytes(),
            );
            let _ = std::fs::remove_dir_all(&tmp);
            json!(res)
        }
        "get_allowed_mime_types" => {
            let mut ctx = Context::default();
            let unfiltered = program["unfiltered"].as_bool().unwrap_or(false);
            if let Some(extra_ext) = program.get("add_ext").and_then(Json::as_str) {
                let ext = extra_ext.as_bytes().to_vec();
                ctx.hooks.add(
                    "upload_mimes",
                    "f",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 2,
                        function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                            ctx.calls.push(json!("upload_mimes"));
                            if let Value::Array(mut a) = args[0].clone() {
                                a.insert(
                                    wprs_php::Key::from_bytes(ext.clone()),
                                    Value::String(b"application/x-custom".to_vec()),
                                );
                                Value::Array(a)
                            } else {
                                args[0].clone()
                            }
                        }),
                    },
                );
            }
            let res =
                wprs_hooks::get_allowed_mime_types(&mut ctx, MIME_TYPES, unfiltered, Value::Null);
            json!({"result": transport(&res), "calls": ctx.calls})
        }
        "get_file_data" => {
            let tmp = make_temp_dir("file_data")?;
            let p = tmp.join("plugin.php");
            let _ = std::fs::write(&p, hex(&program["content"])?);
            let headers = match value_in(&program["headers"])? {
                Value::Array(a) => a,
                _ => wprs_php::PhpArray::new(),
            };
            let context = hex(&program["context"])?;
            let mut ctx = Context::default();
            if let Some(extra) = program.get("extra").and_then(Json::as_str)
                && !context.is_empty()
            {
                let extra_bytes = hex(&Json::String(extra.to_owned()))?;
                let hook = format!("extra_{}_headers", String::from_utf8_lossy(&context));
                ctx.hooks.add(
                    &hook,
                    "f",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 1,
                        function: std::sync::Arc::new(move |_, _| {
                            let mut a = wprs_php::PhpArray::new();
                            a.insert(wprs_php::Key::Int(0), Value::String(extra_bytes.clone()));
                            Value::Array(a)
                        }),
                    },
                );
            }
            let res = wprs_hooks::get_file_data(
                &mut ctx,
                p.to_string_lossy().as_bytes(),
                &headers,
                &context,
            );
            let _ = std::fs::remove_dir_all(&tmp);
            transport(&Value::Array(res))
        }
        "wp_trigger_error" => {
            let mut ctx = Context::default();
            let allow = program["allow"].as_bool().unwrap_or(true);
            let wp_debug = program["wp_debug"].as_bool().unwrap_or(false);
            observe_action(&mut ctx, "wp_trigger_error_always_run", 3);
            ctx.hooks.add(
                "wp_trigger_error_trigger_error",
                "gate",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        ctx.calls.push(json!([
                            "filter",
                            transport(&args[0]),
                            transport(&args[1]),
                            transport(&args[2]),
                            transport(&args[3]),
                        ]));
                        Value::Bool(allow)
                    }),
                },
            );
            ctx.hooks.add(
                "wp_trigger_error_run",
                "run",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(|ctx: &mut Context, args| {
                        ctx.calls.push(json!([
                            "run",
                            transport(&args[0]),
                            transport(&args[1]),
                            transport(&args[2]),
                        ]));
                        Value::Null
                    }),
                },
            );
            let fn_name = hex(&program["function_name"])?;
            let msg = hex(&program["message"])?;
            let level = program["level"].as_i64().unwrap_or(1024);
            let triggered =
                wprs_hooks::wp_trigger_error(&mut ctx, &fn_name, &msg, level, wp_debug, |_, m| {
                    m.to_vec()
                });
            json!({
                "triggered": triggered.is_some(),
                "calls": ctx.calls,
            })
        }
        "wp_json_file_decode" => {
            let tmp = make_temp_dir("json_file")?;
            let path = if let Some(content) = program.get("content").and_then(Json::as_str) {
                let p = tmp.join("data.json");
                let _ = std::fs::write(&p, hex(&Json::String(content.to_owned()))?);
                p
            } else {
                tmp.join("missing.json")
            };
            let assoc = program["associative"].as_bool().unwrap_or(false);
            let mut ctx = Context::default();
            let res = wprs_hooks::wp_json_file_decode(
                &mut ctx,
                path.to_string_lossy().as_bytes(),
                assoc,
                false,
                |_, m| m.to_vec(),
            );
            let _ = std::fs::remove_dir_all(&tmp);
            let is_object = matches!(res, Value::Object { .. });
            let normalized = match res {
                Value::Object { properties, .. } => Value::Array(properties),
                other => other,
            };
            json!({"is_object": is_object, "value": transport(&normalized)})
        }
        "_get_non_cached_ids" => {
            let mut ctx = Context::default();
            observe_action(&mut ctx, "doing_it_wrong_run", 3);
            let ids: Vec<Value> = program["ids"]
                .as_array()
                .ok_or("ids")?
                .iter()
                .map(value_in)
                .collect::<Result<_, _>>()?;
            let cached_set: std::collections::HashSet<i64> = program["cached"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_i64).collect())
                .unwrap_or_default();
            let group = hex(&program["group"])?;
            let res = wprs_hooks::_get_non_cached_ids(&mut ctx, &ids, &group, false, |req, _| {
                req.iter()
                    .map(|&id| (id, cached_set.contains(&id)))
                    .collect()
            });
            json!({"result": res, "calls": ctx.calls})
        }
        "wp_cache_set_last_changed" => {
            let mut ctx = Context::default();
            let group = hex(&program["group"])?;
            let prev = if let Some(p) = program.get("prev").and_then(Json::as_str) {
                Value::String(hex(&Json::String(p.to_owned()))?)
            } else {
                Value::Bool(false)
            };
            let mut stored: Option<Value> = None;
            ctx.hooks.add(
                "wp_cache_set_last_changed",
                "obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(|ctx: &mut Context, args| {
                        let ok_time = matches!(&args[1], Value::String(b) if b.starts_with(b"0."));
                        ctx.calls
                            .push(json!([transport(&args[0]), ok_time, transport(&args[2]),]));
                        Value::Null
                    }),
                },
            );
            let res = wprs_hooks::wp_cache_set_last_changed(
                &mut ctx,
                &group,
                b"0.12345600 1700000000".to_vec(),
                |_| prev.clone(),
                |_, v| stored = Some(v),
            );
            json!({
                "ok_format": res.starts_with(b"0."),
                "stored_matches": stored == Some(Value::String(res)),
                "calls": ctx.calls,
            })
        }
        "wp_cache_get_last_changed" => {
            let mut ctx = Context::default();
            let group = hex(&program["group"])?;
            let cached = std::cell::RefCell::new(
                if let Some(p) = program.get("existing").and_then(Json::as_str) {
                    Value::String(hex(&Json::String(p.to_owned()))?)
                } else {
                    Value::Bool(false)
                },
            );
            ctx.hooks.add(
                "wp_cache_set_last_changed",
                "obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(|ctx: &mut Context, args| {
                        ctx.calls
                            .push(json!([transport(&args[0]), transport(&args[2])]));
                        Value::Null
                    }),
                },
            );
            let existing_before = cached.borrow().to_bool();
            let res = wprs_hooks::wp_cache_get_last_changed(
                &mut ctx,
                &group,
                || b"0.12345600 1700000000".to_vec(),
                |_| cached.borrow().clone(),
                |_, v| *cached.borrow_mut() = v,
            );
            json!({
                "result": if existing_before { transport(&res) } else { json!(matches!(&res, Value::String(b) if b.starts_with(b"0."))) },
                "calls": ctx.calls,
            })
        }
        "wp_timezone" => {
            let tz_opt = value_in(&program["site_tz"])?;
            let off_opt = value_in(&program["site_offset"])?;
            let ts = program["ts"].as_i64().unwrap_or(1_705_320_000);
            let (name, zone) = wprs_formatting::time::wp_timezone(&tz_opt, &off_opt);
            let utc = chrono::DateTime::from_timestamp(ts, 0).unwrap();
            let offset = zone.and_then(|z| z.offset_at(utc)).unwrap_or(0);
            json!({
                "name": transport(&Value::String(name)),
                "offset": offset,
            })
        }
        "current_datetime" => {
            let tz_opt = value_in(&program["site_tz"])?;
            let off_opt = value_in(&program["site_offset"])?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(1_705_320_000);
            let (name, offset, _) = wprs_formatting::time::current_datetime(&tz_opt, &off_opt, now)
                .ok_or("current_datetime failed")?;
            json!({
                "tz": transport(&Value::String(name)),
                "offset": offset,
            })
        }
        "wp_get_referer" => {
            let mut ctx = Context::default();
            let req = if program["request"].is_null() {
                None
            } else {
                Some(value_in(&program["request"])?)
            };
            let srv = if program["server"].is_null() {
                None
            } else {
                Some(value_in(&program["server"])?)
            };
            let uri = hex(&program["request_uri"])?;
            let home = hex(&program["home_url"])?;
            let res = wprs_formatting::query_arg::wp_get_referer(
                &mut ctx,
                req.as_ref(),
                srv.as_ref(),
                &uri,
                &home,
            );
            transport(&res)
        }
        "wp_get_original_referer" => {
            let mut ctx = Context::default();
            let req = if program["request"].is_null() {
                None
            } else {
                Some(value_in(&program["request"])?)
            };
            let uri = hex(&program["request_uri"])?;
            let home = hex(&program["home_url"])?;
            let res = wprs_formatting::query_arg::wp_get_original_referer(
                &mut ctx,
                req.as_ref(),
                &uri,
                &home,
            );
            transport(&res)
        }
        "wp_original_referer_field" => {
            let mut ctx = Context::default();
            let display = program["display"].as_bool().unwrap_or(true);
            let jump = hex(&program["jump_back_to"])?;
            let orig = if program["orig"].is_null() {
                None
            } else {
                Some(value_in(&program["orig"])?)
            };
            let req = if program["request"].is_null() {
                None
            } else {
                Some(value_in(&program["request"])?)
            };
            let srv = if program["server"].is_null() {
                None
            } else {
                Some(value_in(&program["server"])?)
            };
            let uri = hex(&program["request_uri"])?;
            let home = hex(&program["home_url"])?;
            let (ret, echoed) = wprs_formatting::query_arg::wp_original_referer_field(
                &mut ctx,
                display,
                &jump,
                orig.as_ref(),
                req.as_ref(),
                srv.as_ref(),
                &uri,
                &home,
            )?;
            json!({
                "return": transport(&Value::String(ret)),
                "echo": transport(&Value::String(echoed)),
            })
        }
        "_wp_die_process_input" => {
            let msg = die_message_in(&program["message"])?;
            let title = hex(&program["title"])?;
            let args = value_in(&program["args"])?;
            let is_rtl = program["is_rtl"].as_bool().unwrap_or(false);
            let debug_display = program["wp_debug_display"].as_bool().unwrap_or(true);
            let (out_msg, out_title, out_args) =
                f::_wp_die_process_input(&msg, &title, &args, is_rtl, debug_display, canon_charset);
            json!([
                transport(&out_msg),
                transport(&Value::String(out_title)),
                transport(&Value::Array(out_args)),
            ])
        }
        "_json_wp_die_handler" => {
            let msg = die_message_in(&program["message"])?;
            let title = hex(&program["title"])?;
            let args = value_in(&program["args"])?;
            let is_rtl = program["is_rtl"].as_bool().unwrap_or(false);
            let debug_display = program["wp_debug_display"].as_bool().unwrap_or(true);
            let out =
                f::_json_wp_die_handler(&msg, &title, &args, is_rtl, debug_display, canon_charset);
            transport(&Value::String(out))
        }
        "_jsonp_wp_die_handler" => {
            let msg = die_message_in(&program["message"])?;
            let title = hex(&program["title"])?;
            let args = value_in(&program["args"])?;
            let cb = hex(&program["jsonp"])?;
            let is_rtl = program["is_rtl"].as_bool().unwrap_or(false);
            let debug_display = program["wp_debug_display"].as_bool().unwrap_or(true);
            let out = f::_jsonp_wp_die_handler(
                &msg,
                &title,
                &args,
                &cb,
                is_rtl,
                debug_display,
                canon_charset,
            );
            transport(&Value::String(out))
        }
        "_xml_wp_die_handler" => {
            let msg = die_message_in(&program["message"])?;
            let title = hex(&program["title"])?;
            let args = value_in(&program["args"])?;
            let is_rtl = program["is_rtl"].as_bool().unwrap_or(false);
            let debug_display = program["wp_debug_display"].as_bool().unwrap_or(true);
            let out =
                f::_xml_wp_die_handler(&msg, &title, &args, is_rtl, debug_display, canon_charset);
            transport(&Value::String(out))
        }
        "_xmlrpc_wp_die_handler" => {
            let msg = die_message_in(&program["message"])?;
            let title = hex(&program["title"])?;
            let args = value_in(&program["args"])?;
            let is_rtl = program["is_rtl"].as_bool().unwrap_or(false);
            let debug_display = program["wp_debug_display"].as_bool().unwrap_or(true);
            let has_server = program["has_server"].as_bool().unwrap_or(true);
            let charset = hex(&program["blog_charset"]).unwrap_or_else(|_| b"UTF-8".to_vec());
            let out = f::_xmlrpc_wp_die_handler(
                &msg,
                &title,
                &args,
                is_rtl,
                debug_display,
                has_server,
                &charset,
                canon_charset,
            );
            transport(&Value::String(out))
        }
        "_scalar_wp_die_handler" => {
            let msg = die_message_in(&program["message"])?;
            let title = hex(&program["title"])?;
            let args = value_in(&program["args"])?;
            let is_rtl = program["is_rtl"].as_bool().unwrap_or(false);
            let debug_display = program["wp_debug_display"].as_bool().unwrap_or(true);
            let out = f::_scalar_wp_die_handler(
                &msg,
                &title,
                &args,
                is_rtl,
                debug_display,
                canon_charset,
            );
            transport(&Value::String(out))
        }
        "wp_send_json" => {
            let resp = value_in(&program["response"])?;
            let flags = program["flags"].as_i64().unwrap_or(0);
            transport(&Value::String(f::wp_send_json(&resp, flags)))
        }
        "wp_send_json_success" => {
            let val = if program["has_value"].as_bool().unwrap_or(false) {
                Some(value_in(&program["value"])?)
            } else {
                None
            };
            let flags = program["flags"].as_i64().unwrap_or(0);
            transport(&Value::String(f::wp_send_json_success(val.as_ref(), flags)))
        }
        "wp_send_json_error" => {
            let val = if program["has_value"].as_bool().unwrap_or(false) {
                Some(die_message_in(&program["value"])?)
            } else {
                None
            };
            let flags = program["flags"].as_i64().unwrap_or(0);
            transport(&Value::String(f::wp_send_json_error(val.as_ref(), flags)))
        }
        "get_temp_dir" => {
            let d = f::get_temp_dir(None, b"/tmp");
            let s = std::str::from_utf8(&d).unwrap_or("");
            let p = std::path::Path::new(s);
            json!({
                "ends_with_slash": d.ends_with(b"/"),
                "is_dir": p.is_dir(),
                "is_writable": f::wp_is_writable(&d),
            })
        }
        "_wp_upload_dir" => {
            let time = program["time"]
                .as_str()
                .map(|s| hex(&Json::String(s.to_owned())))
                .transpose()?;
            let upload_path = hex(&program["upload_path"])?;
            let upload_url_path = hex(&program["upload_url_path"])?;
            let ym = program["ym"].as_bool().unwrap_or(true);
            let res = f::_wp_upload_dir(
                time.as_deref(),
                b"http://example.com",
                &upload_path,
                &upload_url_path,
                ym,
                b"/virtual/wp-content",
                b"http://example.com/wp-content",
                b"/virtual/abspath/",
                b"2024-05-15 12:00:00",
            );
            transport(&Value::Array(res))
        }
        "wp_upload_dir" => {
            let mut ctx = Context::default();
            let time = program["time"]
                .as_str()
                .map(|s| hex(&Json::String(s.to_owned())))
                .transpose()?;
            let ym = program["ym"].as_bool().unwrap_or(true);
            let filter_tag = program["filter_tag"].as_bool().unwrap_or(false);
            if filter_tag {
                ctx.hooks.add(
                    "upload_dir",
                    "tag",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 1,
                        function: std::sync::Arc::new(|ctx: &mut Context, args| {
                            ctx.calls.push(json!("upload_dir"));
                            let mut a = match args.first() {
                                Some(Value::Array(arr)) => arr.clone(),
                                _ => wprs_php::PhpArray::new(),
                            };
                            a.insert(
                                wprs_php::Key::from_bytes(b"subdir".to_vec()),
                                Value::String(b"/custom".to_vec()),
                            );
                            Value::Array(a)
                        }),
                    },
                );
            }
            let res = wprs_hooks::wp_upload_dir(
                &mut ctx,
                time.as_deref(),
                false,
                b"http://example.com",
                b"",
                b"",
                ym,
                b"/virtual/wp-content",
                b"http://example.com/wp-content",
                b"/virtual/abspath/",
                b"2024-05-15 12:00:00",
            );
            json!({"result": transport(&Value::Array(res)), "calls": ctx.calls})
        }
        "wp_get_upload_dir" => {
            let mut ctx = Context::default();
            let ym = program["ym"].as_bool().unwrap_or(false);
            let res = wprs_hooks::wp_get_upload_dir(
                &mut ctx,
                b"http://example.com",
                b"",
                b"",
                ym,
                b"/virtual/wp-content",
                b"http://example.com/wp-content",
                b"/virtual/abspath/",
                b"2024-05-15 12:00:00",
            );
            transport(&Value::Array(res))
        }
        "wp_unique_filename" => {
            let tmp = make_temp_dir("uniq_fn")?;
            if let Some(existing) = program["existing"].as_array() {
                for name in existing {
                    let n = hex(name)?;
                    let p = tmp.join(String::from_utf8_lossy(&n).as_ref());
                    let _ = std::fs::write(&p, b"x");
                }
            }
            let mut ctx = Context::default();
            if program["use_pre_filter"].as_bool().unwrap_or(false) {
                let pre_list: Vec<Vec<u8>> = program["pre_files"]
                    .as_array()
                    .map(|a| a.iter().map(hex).collect::<Result<_, _>>())
                    .transpose()?
                    .unwrap_or_default();
                ctx.hooks.add(
                    "pre_wp_unique_filename_file_list",
                    "pre",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 3,
                        function: std::sync::Arc::new(move |ctx: &mut Context, _| {
                            ctx.calls.push(json!("pre_wp_unique_filename_file_list"));
                            let mut arr = wprs_php::PhpArray::new();
                            for (i, f) in pre_list.iter().enumerate() {
                                arr.insert(wprs_php::Key::Int(i as i64), Value::String(f.clone()));
                            }
                            Value::Array(arr)
                        }),
                    },
                );
            }
            if program["use_post_filter"].as_bool().unwrap_or(false) {
                ctx.hooks.add(
                    "wp_unique_filename",
                    "post",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 6,
                        function: std::sync::Arc::new(|ctx: &mut Context, args| {
                            ctx.calls.push(json!([
                                "wp_unique_filename",
                                transport(&args[1]),
                                transport(&args[5]),
                            ]));
                            args[0].clone()
                        }),
                    },
                );
            }
            let tmp_bytes = tmp.to_string_lossy().into_owned().into_bytes();
            let filename = hex(&program["filename"])?;
            let allowed = mime::allowed_mime_types(false);
            let res = wprs_hooks::wp_unique_filename(
                &mut ctx,
                &tmp_bytes,
                &filename,
                &tmp_bytes,
                |c, n| {
                    wprs_formatting::strings::sanitize_file_name(
                        c, n, "en_US", MIME_TYPES, &allowed,
                    )
                    .map(|v| v.to_string_bytes())
                    .unwrap_or_else(|_| n.to_vec())
                },
            );
            let _ = std::fs::remove_dir_all(&tmp);
            json!({"result": transport(&Value::String(res)), "calls": ctx.calls})
        }
        "wp_upload_bits" => {
            let tmp = make_temp_dir("upload_bits")?;
            let tmp_str = tmp.to_string_lossy().into_owned();
            let tmp_bytes = tmp_str.as_bytes().to_vec();
            let mut ctx = Context::default();
            if let Some(err_str) = program["filter_error"].as_str() {
                let err_bytes = hex(&Json::String(err_str.to_owned()))?;
                ctx.hooks.add(
                    "wp_upload_bits",
                    "err",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 1,
                        function: std::sync::Arc::new(move |ctx: &mut Context, _| {
                            ctx.calls.push(json!("wp_upload_bits"));
                            Value::String(err_bytes.clone())
                        }),
                    },
                );
            }
            ctx.hooks.add(
                "wp_handle_upload",
                "obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|ctx: &mut Context, args| {
                        ctx.calls
                            .push(json!(["wp_handle_upload", transport(&args[1])]));
                        args[0].clone()
                    }),
                },
            );
            let mut upload = wprs_php::PhpArray::new();
            upload.insert(
                wprs_php::Key::from_bytes(b"path".to_vec()),
                Value::String(tmp_bytes.clone()),
            );
            upload.insert(
                wprs_php::Key::from_bytes(b"url".to_vec()),
                Value::String(b"http://example.com/uploads".to_vec()),
            );
            upload.insert(
                wprs_php::Key::from_bytes(b"subdir".to_vec()),
                Value::String(Vec::new()),
            );
            upload.insert(
                wprs_php::Key::from_bytes(b"basedir".to_vec()),
                Value::String(tmp_bytes.clone()),
            );
            upload.insert(
                wprs_php::Key::from_bytes(b"baseurl".to_vec()),
                Value::String(b"http://example.com/uploads".to_vec()),
            );
            upload.insert(
                wprs_php::Key::from_bytes(b"error".to_vec()),
                Value::Bool(false),
            );
            let name = hex(&program["name"])?;
            let bits = hex(&program["bits"])?;
            let unfiltered = program["unfiltered"].as_bool().unwrap_or(false);
            let allowed = mime::allowed_mime_types(unfiltered);
            let mut res = wprs_hooks::wp_upload_bits(
                &mut ctx,
                &name,
                b"",
                &bits,
                None,
                unfiltered,
                upload,
                |n| match mime::check_filetype(n, &allowed) {
                    Some((ext, m)) => (Some(ext), Some(m.as_bytes().to_vec())),
                    None => (None, None),
                },
                |c, n| {
                    wprs_formatting::strings::sanitize_file_name(
                        c, n, "en_US", MIME_TYPES, &allowed,
                    )
                    .map(|v| v.to_string_bytes())
                    .unwrap_or_else(|_| n.to_vec())
                },
            );
            let written_ok = if let Some(Value::String(fp)) =
                res.get(&wprs_php::Key::from_bytes(b"file".to_vec()))
            {
                std::fs::read(String::from_utf8_lossy(fp).as_ref())
                    .ok()
                    .is_some_and(|c| c == bits)
            } else {
                false
            };
            for key_name in [b"file".as_slice(), b"path", b"basedir"] {
                let k = wprs_php::Key::from_bytes(key_name.to_vec());
                if let Some(Value::String(fp)) = res.get(&k).cloned() {
                    let virt = String::from_utf8_lossy(&fp)
                        .replace(&tmp_str, "/virtual/tmp")
                        .into_bytes();
                    res.insert(k, Value::String(virt));
                }
            }
            let _ = std::fs::remove_dir_all(&tmp);
            json!({
                "result": transport(&Value::Array(res)),
                "written_ok": written_ok,
                "calls": ctx.calls,
            })
        }
        "recurse_dirsize" => {
            let tmp = make_temp_dir("dirsize")?;
            let sub = tmp.join("sub");
            let _ = std::fs::create_dir_all(&sub);
            let _ = std::fs::write(tmp.join("a.txt"), b"12345");
            let _ = std::fs::write(sub.join("b.txt"), b"1234567890");
            let target = match program["target"].as_str().unwrap_or("root") {
                "missing" => tmp.join("nope"),
                "sub" => sub.clone(),
                _ => tmp.clone(),
            };
            let exclude = match program["exclude"].as_str() {
                Some("sub") => Value::String(sub.to_string_lossy().into_owned().into_bytes()),
                Some("sub_arr") => {
                    let mut a = wprs_php::PhpArray::new();
                    a.insert(
                        wprs_php::Key::Int(0),
                        Value::String(sub.to_string_lossy().into_owned().into_bytes()),
                    );
                    Value::Array(a)
                }
                Some("root") => Value::String(tmp.to_string_lossy().into_owned().into_bytes()),
                _ => Value::Null,
            };
            let mut ctx = Context::default();
            if let Some(ov) = program["pre_override"].as_i64() {
                ctx.hooks.add(
                    "pre_recurse_dirsize",
                    "pre",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 5,
                        function: std::sync::Arc::new(move |ctx: &mut Context, _| {
                            ctx.calls.push(json!("pre_recurse_dirsize"));
                            Value::Int(ov)
                        }),
                    },
                );
            }
            let mut cache = wprs_php::PhpArray::new();
            if let Some(cv) = program["cached"].as_i64() {
                cache.insert(
                    wprs_php::Key::from_bytes(target.to_string_lossy().into_owned().into_bytes()),
                    Value::Int(cv),
                );
            }
            let res = wprs_hooks::recurse_dirsize(
                &mut ctx,
                target.to_string_lossy().as_bytes(),
                &exclude,
                30,
                &mut cache,
            );
            let _ = std::fs::remove_dir_all(&tmp);
            json!({"result": transport(&res), "calls": ctx.calls})
        }
        "wp_guess_url" => {
            let abspath = b"/virtual/abspath/";
            let script_filename = hex(&program["script_filename"])?;
            let request_uri = hex(&program["request_uri"])?;
            let php_self = hex(&program["php_self"])?;
            let http_host = hex(&program["http_host"])?;
            let is_ssl = program["is_ssl"].as_bool().unwrap_or(false);
            let res = f::wp_guess_url(
                Some(b"http://example.com/"),
                abspath,
                &script_filename,
                &request_uri,
                &php_self,
                &http_host,
                is_ssl,
            );
            transport(&Value::String(res))
        }
        "is_main_site" => json!(f::is_main_site(
            program["site_id"].as_i64(),
            program["network_id"].as_i64()
        )),
        "get_main_site_id" => json!(f::get_main_site_id(program["network_id"].as_i64())),
        "is_main_network" => json!(f::is_main_network(program["network_id"].as_i64())),
        "get_main_network_id" => json!(f::get_main_network_id()),
        "is_site_meta_supported" => json!(f::is_site_meta_supported()),
        "wp_auth_check" => {
            let resp = match value_in(&program["response"])? {
                Value::Array(a) => a,
                _ => wprs_php::PhpArray::new(),
            };
            let logged_in = program["logged_in"].as_bool().unwrap_or(false);
            let grace = program["grace"].as_bool().unwrap_or(false);
            transport(&Value::Array(f::wp_auth_check(resp, logged_in, grace)))
        }
        "get_num_queries" => json!(f::get_num_queries(program["n"].as_i64().unwrap_or(0))),
        "wp_get_server_protocol" => {
            let sp = match &program["server_protocol"] {
                Json::Null => None,
                v => Some(hex(v)?),
            };
            json!(f::wp_get_server_protocol(sp.as_deref()))
        }
        "wp_convert_hr_to_bytes" => {
            let val = hex(&program["value"])?;
            json!(f::wp_convert_hr_to_bytes(&val))
        }
        "wp_is_ini_value_changeable" => {
            let setting = hex(&program["setting"])?;
            let ini_all: Option<Vec<(Vec<u8>, i64)>> = match &program["ini_all"] {
                Json::Array(arr) => {
                    let mut entries = Vec::with_capacity(arr.len());
                    for item in arr {
                        let k = hex(&item["k"])?;
                        let a = item["a"].as_i64().unwrap_or(0);
                        entries.push((k, a));
                    }
                    Some(entries)
                }
                _ => None,
            };
            json!(f::wp_is_ini_value_changeable(&setting, ini_all.as_deref()))
        }
        "status_header" => {
            let code = scalar(&program["code"])?;
            let desc = hex(&program["description"])?;
            let sp = match &program["server_protocol"] {
                Json::Null => None,
                v => Some(hex(v)?),
            };
            let protocol = f::wp_get_server_protocol(sp.as_deref());
            let mut ctx = Context::default();
            let suffix = match &program["filter_suffix"] {
                Json::Null => None,
                v => Some(hex(v)?),
            };
            let suffix_for_cb = suffix.clone();
            ctx.hooks.add(
                "status_header",
                "obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                        let sh = args.first().cloned().unwrap_or(Value::Null);
                        let c = args.get(1).cloned().unwrap_or(Value::Null);
                        let d = args.get(2).cloned().unwrap_or(Value::Null);
                        let p = args.get(3).cloned().unwrap_or(Value::Null);
                        ctx.calls.push(json!({
                            "status_header": transport(&sh),
                            "code": transport(&c),
                            "description": transport(&d),
                            "protocol": transport(&p),
                        }));
                        if let Some(suf) = &suffix_for_cb {
                            let mut bytes = sh.to_string_bytes();
                            bytes.extend_from_slice(suf);
                            Value::String(bytes)
                        } else {
                            sh
                        }
                    }),
                },
            );
            let res = wprs_hooks::status_header(&mut ctx, &code, &desc, protocol, false);
            json!({
                "emitted": res.map(|(h, c)| json!({"header": transport(&Value::String(h)), "code": c})),
                "calls": ctx.calls,
            })
        }
        "wp_get_nocache_headers" => {
            let mut ctx = Context::default();
            let add_extra = program["add_extra"].as_bool().unwrap_or(false);
            let override_lm = program["override_lm"].as_bool().unwrap_or(false);
            if add_extra || override_lm {
                ctx.hooks.add(
                    "nocache_headers",
                    "mod",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 1,
                        function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                            ctx.calls.push(json!("nocache_headers"));
                            let mut arr = match args.first() {
                                Some(Value::Array(a)) => a.clone(),
                                _ => wprs_php::PhpArray::new(),
                            };
                            if add_extra {
                                arr.insert(
                                    wprs_php::Key::from_bytes(b"X-Custom".to_vec()),
                                    Value::String(b"1".to_vec()),
                                );
                            }
                            if override_lm {
                                arr.insert(
                                    wprs_php::Key::from_bytes(b"Last-Modified".to_vec()),
                                    Value::String(b"Mon, 01 Jan 2024 00:00:00 GMT".to_vec()),
                                );
                            }
                            Value::Array(arr)
                        }),
                    },
                );
            }
            let res = wprs_hooks::wp_get_nocache_headers(&mut ctx);
            json!({"result": transport(&Value::Array(res)), "calls": ctx.calls})
        }
        "get_dirsize" => {
            let tmp = make_temp_dir("get_dirsize")?;
            let sub = tmp.join("sub");
            let _ = std::fs::create_dir_all(&sub);
            let _ = std::fs::write(tmp.join("a.txt"), b"12345");
            let _ = std::fs::write(sub.join("b.txt"), b"1234567890");
            let target = match program["target"].as_str().unwrap_or("root") {
                "missing" => tmp.join("nope"),
                "sub" => sub.clone(),
                _ => tmp.clone(),
            };
            let mut ctx = Context::default();
            let mut cache = wprs_php::PhpArray::new();
            if let Some(cv) = program["cached"].as_i64() {
                cache.insert(
                    wprs_php::Key::from_bytes(target.to_string_lossy().into_owned().into_bytes()),
                    Value::Int(cv),
                );
            }
            let res = wprs_hooks::get_dirsize(
                &mut ctx,
                target.to_string_lossy().as_bytes(),
                30,
                false,
                true,
                &mut cache,
            );
            let cached_val = cache
                .get(&wprs_php::Key::from_bytes(
                    target.to_string_lossy().into_owned().into_bytes(),
                ))
                .cloned()
                .unwrap_or(Value::Null);
            let _ = std::fs::remove_dir_all(&tmp);
            json!({"result": transport(&res), "cached_after": transport(&cached_val)})
        }
        "clean_dirsize_cache" => {
            let path_val = value_in(&program["path"])?;
            let mut cache = match value_in(&program["cache"])? {
                Value::Array(a) => Some(a),
                _ => None,
            };
            let err = wprs_hooks::clean_dirsize_cache(&path_val, &mut cache);
            let cache_out = match cache {
                Some(a) => Value::Array(a),
                None => Value::Bool(false),
            };
            json!({
                "error": err.map(|e| transport(&Value::String(e))),
                "cache": transport(&cache_out),
            })
        }
        "wp_raise_memory_limit" => {
            let context = hex(&program["context"])?;
            let current = hex(&program["current_limit"])?;
            let wp_max = hex(&program["wp_max_limit"])?;
            let filter_override = match &program["filter_override"] {
                Json::Null => None,
                v => Some(hex(v)?),
            };
            let mut ctx = Context::default();
            if let Some(ov) = filter_override {
                let hook_name = match context.as_slice() {
                    b"admin" => "admin_memory_limit".to_string(),
                    b"image" => "image_memory_limit".to_string(),
                    b"cron" => "cron_memory_limit".to_string(),
                    other => format!("{}_memory_limit", String::from_utf8_lossy(other)),
                };
                let hook_log = hook_name.clone();
                ctx.hooks.add(
                    &hook_name,
                    "ov",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 1,
                        function: std::sync::Arc::new(move |ctx: &mut Context, _| {
                            ctx.calls.push(json!(hook_log));
                            Value::String(ov.clone())
                        }),
                    },
                );
            }
            let res = wprs_hooks::wp_raise_memory_limit(
                &mut ctx, &context, true, &current, &wp_max, true,
            );
            json!({"result": transport(&res), "calls": ctx.calls})
        }
        "wp_debug_backtrace_summary" => {
            let ignore_class = match &program["ignore_class"] {
                Json::Null => None,
                v => Some(hex(v)?),
            };
            let skip_frames = program["skip_frames"].as_i64().unwrap_or(0);
            let pretty = program["pretty"].as_bool().unwrap_or(true);
            let via_hook = program["via_hook"].as_bool().unwrap_or(false);
            let mut trace = vec![
                f::BacktraceFrame {
                    class: None,
                    call_type: Vec::new(),
                    function: b"wp_debug_backtrace_summary".to_vec(),
                    arg0: None,
                },
                f::BacktraceFrame {
                    class: Some(b"WprsBtHelper".to_vec()),
                    call_type: b"->".to_vec(),
                    function: b"leaf".to_vec(),
                    arg0: None,
                },
                f::BacktraceFrame {
                    class: Some(b"WprsBtHelper".to_vec()),
                    call_type: b"::".to_vec(),
                    function: b"mid".to_vec(),
                    arg0: None,
                },
            ];
            if via_hook {
                trace.push(f::BacktraceFrame {
                    class: None,
                    call_type: Vec::new(),
                    function: b"{closure}".to_vec(),
                    arg0: None,
                });
                trace.push(f::BacktraceFrame {
                    class: Some(b"WP_Hook".to_vec()),
                    call_type: b"->".to_vec(),
                    function: b"apply_filters".to_vec(),
                    arg0: None,
                });
                trace.push(f::BacktraceFrame {
                    class: Some(b"WP_Hook".to_vec()),
                    call_type: b"->".to_vec(),
                    function: b"do_action".to_vec(),
                    arg0: None,
                });
                trace.push(f::BacktraceFrame {
                    class: None,
                    call_type: Vec::new(),
                    function: b"do_action".to_vec(),
                    arg0: Some(b"wprs_bt_hook".to_vec()),
                });
            }
            trace.push(f::BacktraceFrame {
                class: None,
                call_type: Vec::new(),
                function: b"wprs_bt_entry".to_vec(),
                arg0: None,
            });
            let res = f::wp_debug_backtrace_summary(
                &trace,
                ignore_class.as_deref(),
                skip_frames,
                pretty,
                b"/wp-content",
                b"/",
            );
            transport(&res)
        }
        "wp_auth_check_load" => {
            let is_admin = program["is_admin"].as_bool().unwrap_or(false);
            let logged_in = program["logged_in"].as_bool().unwrap_or(false);
            let screen_id = hex(&program["screen_id"])?;
            let filter_val = program["filter_val"].as_bool();
            let mut ctx = Context::default();
            if let Some(fv) = filter_val {
                ctx.hooks.add(
                    "wp_auth_check_load",
                    "filt",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 2,
                        function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                            ctx.calls.push(json!({
                                "hook": "wp_auth_check_load",
                                "show": args.first().map(|v| v.to_bool()).unwrap_or(false),
                            }));
                            Value::Bool(fv)
                        }),
                    },
                );
            }
            let enqueued = wprs_hooks::wp_auth_check_load(
                &mut ctx,
                is_admin,
                logged_in,
                false,
                &screen_id,
                &Value::Null,
            );
            let admin_prio = ctx.hooks.has_action(
                "admin_print_footer_scripts",
                Some("wp_auth_check_html"),
                None,
            );
            let wp_prio =
                ctx.hooks
                    .has_action("wp_print_footer_scripts", Some("wp_auth_check_html"), None);
            json!({
                "enqueued": enqueued,
                "admin_action": transport(&admin_prio),
                "wp_action": transport(&wp_prio),
                "calls": ctx.calls,
            })
        }
        "wp_auth_check_html" => {
            let login_url = hex(&program["login_url"])?;
            let http_host = hex(&program["http_host"])?;
            let is_ssl = program["is_ssl"].as_bool().unwrap_or(false);
            let filter_same = program["filter_same"].as_bool();
            let mut current_domain = if is_ssl {
                b"https://".to_vec()
            } else {
                b"http://".to_vec()
            };
            current_domain.extend_from_slice(&http_host);
            let mut ctx = Context::default();
            if let Some(fs) = filter_same {
                ctx.hooks.add(
                    "wp_auth_check_same_domain",
                    "filt",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 1,
                        function: std::sync::Arc::new(move |ctx: &mut Context, args| {
                            ctx.calls.push(json!({
                                "hook": "wp_auth_check_same_domain",
                                "same": args.first().map(|v| v.to_bool()).unwrap_or(false),
                            }));
                            Value::Bool(fs)
                        }),
                    },
                );
            }
            let html = wprs_hooks::wp_auth_check_html(
                &mut ctx,
                &login_url,
                &current_domain,
                b"en_US",
                |url, locale| {
                    let mut c = Context::default();
                    let args = vec![
                        (b"interim-login".to_vec(), Value::String(b"1".to_vec())),
                        (b"wp_lang".to_vec(), Value::String(locale.to_vec())),
                    ];
                    wprs_formatting::query_arg::add_query_arg(&mut c, &args, url)
                        .unwrap_or_else(|_| url.to_vec())
                },
                |url| {
                    let mut c = Context::default();
                    wprs_formatting::url::esc_url(
                        &mut c,
                        Value::String(url.to_vec()),
                        Value::Null,
                        Value::String(b"display".to_vec()),
                    )
                    .map(|v| v.to_string_bytes())
                    .unwrap_or_else(|_| url.to_vec())
                },
            );
            json!({"html": transport(&Value::String(html)), "calls": ctx.calls})
        }
        "wp_maybe_load_widgets" => {
            let filter_val = program["filter_val"].as_bool();
            let mut ctx = Context::default();
            if let Some(fv) = filter_val {
                ctx.hooks.add(
                    "load_default_widgets",
                    "filt",
                    10,
                    wprs_hooks::Callback {
                        accepted_args: 1,
                        function: std::sync::Arc::new(move |ctx: &mut Context, _| {
                            ctx.calls.push(json!("load_default_widgets"));
                            Value::Bool(fv)
                        }),
                    },
                );
            }
            let _ = wprs_hooks::wp_maybe_load_widgets(&mut ctx);
            let prio = ctx
                .hooks
                .has_action("_admin_menu", Some("wp_widgets_add_menu"), None);
            json!({"has_action": transport(&prio), "calls": ctx.calls})
        }
        "wp_widgets_add_menu" => {
            let supports = program["supports_widgets"].as_bool().unwrap_or(false);
            let is_block = program["is_block_theme"].as_bool().unwrap_or(true);
            let mut submenu = match value_in(&program["submenu"])? {
                Value::Array(a) => a,
                _ => wprs_php::PhpArray::new(),
            };
            f::wp_widgets_add_menu(&mut submenu, supports, is_block);
            transport(&Value::Array(submenu))
        }
        "wp_schedule_delete_old_privacy_export_files" => {
            let already = program["already_scheduled"].as_bool().unwrap_or(false);
            let mut cron = wprs_php::PhpArray::new();
            if already {
                f::wp_schedule_delete_old_privacy_export_files(false, 1_700_000_000, &mut cron);
            }
            let added =
                f::wp_schedule_delete_old_privacy_export_files(false, 1_700_000_100, &mut cron);
            json!({"scheduled": true, "added": added})
        }
        "wp_schedule_personal_data_cleanup_requests" => {
            let already = program["already_scheduled"].as_bool().unwrap_or(false);
            let mut cron = wprs_php::PhpArray::new();
            if already {
                f::wp_schedule_personal_data_cleanup_requests(false, 1_700_000_000, &mut cron);
            }
            let added =
                f::wp_schedule_personal_data_cleanup_requests(false, 1_700_000_100, &mut cron);
            json!({"scheduled": true, "added": added})
        }
        _ => return Err(format!("Unknown functions.php function {function}")),
    })
}

fn canon_charset(cs: &[u8]) -> Vec<u8> {
    let mut ctx = Context::default();
    wprs_formatting::escaping::canonical_charset(&mut ctx, &Value::String(cs.to_vec()))
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| cs.to_vec())
}

fn die_message_in(value: &Json) -> Result<Value, String> {
    if let Json::Object(map) = value
        && let Some(items) = map.get("wp_error").and_then(Json::as_array)
    {
        let mut errors = wprs_php::PhpArray::new();
        let mut error_data = wprs_php::PhpArray::new();
        for item in items {
            let code_val = value_in(&item["code"])?;
            let code_key = match &code_val {
                Value::Int(i) => wprs_php::Key::Int(*i),
                _ => wprs_php::Key::from_bytes(code_val.to_string_bytes()),
            };
            let msg = value_in(&item["message"])?;
            let mut list = match errors.get(&code_key) {
                Some(Value::Array(a)) => a.clone(),
                _ => wprs_php::PhpArray::new(),
            };
            let next_idx = list.iter().count() as i64;
            list.insert(wprs_php::Key::Int(next_idx), msg);
            errors.insert(code_key.clone(), Value::Array(list));
            if let Some(d) = item.get("data")
                && !d.is_null()
            {
                error_data.insert(code_key, value_in(d)?);
            }
        }
        let mut props = wprs_php::PhpArray::new();
        props.insert(
            wprs_php::Key::from_bytes(b"errors".to_vec()),
            Value::Array(errors),
        );
        props.insert(
            wprs_php::Key::from_bytes(b"error_data".to_vec()),
            Value::Array(error_data),
        );
        return Ok(Value::Object {
            class: "WP_Error".into(),
            properties: props,
        });
    }
    value_in(value)
}

fn make_temp_dir(tag: &str) -> Result<std::path::PathBuf, String> {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wprs_fn_rs_{tag}_{}_{n}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn replay_plugin_hook_fn(function: &str, program: &Json) -> Result<Json, String> {
    let mut ctx = Context::default();
    let hook = program["hook"].as_str().unwrap_or("test_hook").to_owned();
    let prio_a = program["prio_a"].as_i64().unwrap_or(10);
    let prio_b = program["prio_b"].as_i64().unwrap_or(20);
    let acc_a = program["acc_a"].as_i64().unwrap_or(1);
    let acc_b = program["acc_b"].as_i64().unwrap_or(2);
    let args: Vec<Value> = program["args"]
        .as_array()
        .map(|arr| arr.iter().map(value_in).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut cb_a = make_action_or_filter_cb(
        "a".into(),
        Some(b":a".to_vec()),
        if matches!(function, "current_action" | "doing_action") {
            Some("nested_hook".into())
        } else {
            None
        },
    );
    cb_a.accepted_args = acc_a;
    let mut cb_b = make_action_or_filter_cb("b".into(), Some(b":b".to_vec()), None);
    cb_b.accepted_args = acc_b;

    if program["add_a"].as_bool().unwrap_or(true) {
        ctx.hooks.add_action(&hook, "a", prio_a, cb_a);
    }
    if program["add_b"].as_bool().unwrap_or(false) {
        ctx.hooks.add_action(&hook, "b", prio_b, cb_b);
    }
    if program["add_nested"].as_bool().unwrap_or(false) {
        let cb_n = make_action_or_filter_cb("n".into(), None, None);
        ctx.hooks.add_action("nested_hook", "n", 10, cb_n);
    }
    if program["add_all"].as_bool().unwrap_or(false) {
        let mut cb_all = make_action_or_filter_cb("all".into(), None, None);
        cb_all.accepted_args = 10;
        ctx.hooks.add_action("all", "all", 10, cb_all);
    }

    Ok(match function {
        "add_action" => {
            wprs_hooks::do_action(&mut ctx, &hook, &args);
            json!({
                "has_a": transport(&ctx.hooks.has_action(&hook, Some("a"), None)),
                "has_b": transport(&ctx.hooks.has_action(&hook, Some("b"), None)),
                "calls": ctx.calls,
            })
        }
        "remove_action" => {
            let rem_prio = program["rem_prio"].as_i64().unwrap_or(prio_a);
            let removed = ctx.hooks.remove_action(&hook, "a", rem_prio);
            wprs_hooks::do_action(&mut ctx, &hook, &args);
            json!({
                "removed": removed,
                "has_a": transport(&ctx.hooks.has_action(&hook, Some("a"), None)),
                "calls": ctx.calls,
            })
        }
        "remove_all_actions" => {
            let rem_prio = program["rem_prio"].as_i64();
            let res = ctx.hooks.remove_all_actions(&hook, rem_prio);
            wprs_hooks::do_action(&mut ctx, &hook, &args);
            json!({
                "result": res,
                "has_any": transport(&ctx.hooks.has_action(&hook, None, None)),
                "calls": ctx.calls,
            })
        }
        "has_action" => {
            let check_cb = program["check_cb"].as_str();
            let check_prio = program["check_prio"].as_i64();
            let res = ctx.hooks.has_action(&hook, check_cb, check_prio);
            json!({"result": transport(&res)})
        }
        "current_action" | "doing_action" => {
            let before_current = ctx
                .hooks
                .current_action()
                .map_or(json!(false), |s| json!(s));
            let before_doing = ctx.hooks.doing_action(None);
            wprs_hooks::do_action(&mut ctx, &hook, &args);
            let after_current = ctx
                .hooks
                .current_action()
                .map_or(json!(false), |s| json!(s));
            let after_doing = ctx.hooks.doing_action(None);
            json!({
                "before_current": before_current,
                "before_doing": before_doing,
                "after_current": after_current,
                "after_doing": after_doing,
                "calls": ctx.calls,
            })
        }
        "apply_filters_ref_array" => {
            let res = wprs_hooks::apply_filters_ref_array(&mut ctx, &hook, &args);
            json!({
                "result": transport(&res),
                "did_filter": ctx.hooks.did_filter(&hook),
                "calls": ctx.calls,
            })
        }
        "do_action_ref_array" => {
            wprs_hooks::do_action_ref_array(&mut ctx, &hook, &args);
            json!({
                "did_action": ctx.hooks.did_action(&hook),
                "calls": ctx.calls,
            })
        }
        "_wp_call_all_hook" => {
            wprs_hooks::call_all_hook(&mut ctx, args);
            json!({"calls": ctx.calls})
        }
        "apply_filters_deprecated" => {
            let mut dep_calls = Vec::new();
            let dep_calls_ref = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let dc = std::sync::Arc::clone(&dep_calls_ref);
            ctx.hooks.add_action(
                "deprecated_hook_run",
                "dep_obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(move |_: &mut Context, args| {
                        dc.lock()
                            .unwrap()
                            .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                        Value::Null
                    }),
                },
            );
            let res = wprs_hooks::apply_filters_deprecated(
                &mut ctx,
                &hook,
                &args,
                &hex(&program["version"])?,
                &hex(&program["replacement"])?,
                &hex(&program["message"])?,
                false,
            );
            dep_calls.extend(dep_calls_ref.lock().unwrap().drain(..));
            json!({
                "result": transport(&res),
                "deprecated_calls": dep_calls,
                "calls": ctx.calls,
            })
        }
        "do_action_deprecated" => {
            let dep_calls_ref = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let dc = std::sync::Arc::clone(&dep_calls_ref);
            ctx.hooks.add_action(
                "deprecated_hook_run",
                "dep_obs",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(move |_: &mut Context, args| {
                        dc.lock()
                            .unwrap()
                            .push(json!(args.iter().map(transport).collect::<Vec<_>>()));
                        Value::Null
                    }),
                },
            );
            wprs_hooks::do_action_deprecated(
                &mut ctx,
                &hook,
                &args,
                &hex(&program["version"])?,
                &hex(&program["replacement"])?,
                &hex(&program["message"])?,
                false,
            );
            let dep_calls: Vec<Json> = dep_calls_ref.lock().unwrap().drain(..).collect();
            json!({
                "deprecated_calls": dep_calls,
                "calls": ctx.calls,
            })
        }
        _ => unreachable!(),
    })
}
