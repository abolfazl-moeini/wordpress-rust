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
}
impl wprs_hooks::HookContext for Context {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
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
        _ => return Err(format!("Unknown functions.php function {function}")),
    })
}
