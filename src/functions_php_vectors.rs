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
        _ => return Err(format!("Unknown functions.php function {function}")),
    })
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
