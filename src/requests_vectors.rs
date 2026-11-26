//! Differential vector replay for the `WpOrg\Requests` classes (golden files
//! from `harness/php/requests-golden.php`).
use serde_json::{Value as Json, json};
use wprs_http_client::requests::{
    Thrown, dictionary::Dictionary, input_validator as iv, ipv6, ssl,
};
use wprs_php::{Key, PhpArray, Value};

fn object(kind: &str) -> Value {
    let class = match kind {
        "stringable" => "Stringable",
        "arrayaccess" => "ArrayAccess",
        "traversable" => "Traversable",
        "curlhandle" => "CurlHandle",
        _ => "stdClass",
    };
    let mut properties = PhpArray::new();
    if kind == "stringable" {
        properties.insert(
            Key::from_bytes(b"__string".to_vec()),
            Value::String(b"stringable".to_vec()),
        );
    }
    Value::Object {
        class: class.to_owned(),
        properties,
    }
}

/// A tagged JSON value ({hex}, {array}, {obj}) as a PHP value.
pub(crate) fn value_in(v: &Json) -> Result<Value, String> {
    if let Some(kind) = v.get("obj").and_then(Json::as_str) {
        return Ok(object(kind));
    }
    crate::comment_api_vectors::value_in(v)
}

/// A PHP value in the tagged form the oracle writes.
pub(crate) fn value_out(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => json!({"hex": crate::comment_api_vectors::hex_out(s)}),
        Value::Array(a) => Json::Object(
            [(
                "array".to_owned(),
                Json::Array(
                    a.iter()
                        .map(|(k, v)| {
                            let key = match k {
                                Key::Int(i) => json!(i),
                                Key::String(s) => {
                                    json!({"hex": crate::comment_api_vectors::hex_out(s)})
                                }
                            };
                            json!([key, value_out(v)])
                        })
                        .collect(),
                ),
            )]
            .into_iter()
            .collect(),
        ),
        Value::Object { class, .. } => json!({"object": class}),
    }
}

fn thrown(e: &Thrown) -> Json {
    json!({"thrown": [e.class, e.message]})
}

fn text(bytes: Vec<u8>) -> Value {
    Value::String(bytes)
}

fn reply(result: Result<Value, Thrown>) -> Json {
    match result {
        Ok(v) => json!({"ok": value_out(&v)}),
        Err(e) => thrown(&e),
    }
}

/// One dictionary or headers program: constructor, then each op.
fn program(input: &Json) -> Result<Json, String> {
    let headers = input
        .get("headers")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let data = value_in(input.get("data").ok_or("data")?)?;
    let mut dictionary = match Dictionary::new(headers, &data) {
        Ok(d) => d,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let result: Result<Value, Thrown> = match name {
            "set" => dictionary
                .offset_set(&arg(0), &arg(1))
                .map(|()| Value::Null),
            "get" => dictionary.offset_get(&arg(0)),
            "exists" => Ok(Value::Bool(dictionary.offset_exists(&arg(0)))),
            "unset" => {
                dictionary.offset_unset(&arg(0));
                Ok(Value::Null)
            }
            "getall" => Ok(dictionary.get_all()),
            "iter" => dictionary.iterate().map(|pairs| {
                let mut out = PhpArray::new();
                for (k, v) in pairs {
                    out.insert(k, v);
                }
                Value::Array(out)
            }),
            "values" => dictionary.get_values(&arg(0)),
            "flatten" => dictionary.flatten(&arg(0)),
            other => return Err(format!("unknown op {other}")),
        };
        results.push(reply(result));
    }
    Ok(json!({"results": results, "all": value_out(&dictionary.get_all())}))
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    if input.get("ops").is_some() {
        return program(input);
    }
    let args: Vec<Value> = input
        .get("args")
        .and_then(Json::as_array)
        .ok_or("args")?
        .iter()
        .map(value_in)
        .collect::<Result<_, _>>()?;
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let short = function.rsplit('\\').next().unwrap_or(function);
    Ok(match short {
        "Ipv6::uncompress" => reply(ipv6::uncompress(&arg(0)).map(text)),
        "Ipv6::compress" => reply(ipv6::compress(&arg(0)).map(text)),
        "Ipv6::check_ipv6" => reply(ipv6::check_ipv6(&arg(0)).map(Value::Bool)),
        "InputValidator::is_string_or_stringable" => {
            reply(Ok(Value::Bool(iv::is_string_or_stringable(&arg(0)))))
        }
        "InputValidator::is_numeric_array_key" => {
            reply(Ok(Value::Bool(iv::is_numeric_array_key(&arg(0)))))
        }
        "InputValidator::is_stringable_object" => {
            reply(Ok(Value::Bool(iv::is_stringable_object(&arg(0)))))
        }
        "InputValidator::has_array_access" => reply(Ok(Value::Bool(iv::has_array_access(&arg(0))))),
        "InputValidator::is_iterable" => reply(Ok(Value::Bool(iv::is_iterable(&arg(0))))),
        "InputValidator::is_curl_handle" => reply(Ok(Value::Bool(iv::is_curl_handle(&arg(0))))),
        "Ssl::verify_reference_name" => reply(ssl::verify_reference_name(&arg(0)).map(Value::Bool)),
        "Ssl::match_domain" => reply(ssl::match_domain(&arg(0), &arg(1)).map(Value::Bool)),
        "Ssl::verify_certificate" => {
            reply(ssl::verify_certificate(&arg(0), &arg(1)).map(Value::Bool))
        }
        "Port::get" => reply(ssl::port_get(&arg(0)).map(Value::Int)),
        other => return Err(format!("unknown requests vector {other}")),
    })
}
