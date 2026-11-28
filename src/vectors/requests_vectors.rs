//! Differential vector replay for the `WpOrg\Requests` classes (golden files
//! from `harness/php/requests-golden.php`).
use serde_json::{Value as Json, json};
use wprs_http_client::requests::{
    Thrown,
    cookie::{self, Attrs, Cookie, Jar},
    dictionary::{Dictionary, FilteredIterator},
    hooks::{Basic, Hooks, Proxy},
    idna, input_validator as iv, ipv6,
    iri::Iri,
    response,
    session::{self, Session},
    ssl,
};
use wprs_http_client::simplepie::iri::Iri as SpIri;
use wprs_php::{Key, PhpArray, Value};

fn object(kind: &str) -> Value {
    let class = match kind {
        "stringable" => "Wprs_Rq_Stringable",
        "arrayaccess" => "Wprs_Rq_ArrayAccess",
        "traversable" => "Wprs_Rq_Traversable",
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
    if let Some(text) = v.get("psr_uri") {
        let uri =
            wprs_http_client::psr7_uri::Uri::new(Some(&value_in(text)?)).map_err(|e| e.message)?;
        return Ok(wprs_http_client::psr7_message::UriObject::create(uri).to_value());
    }
    if let Some(text) = v.get("psr_stream") {
        let content = value_in(text)?.to_string_bytes();
        return Ok(wprs_http_client::psr7_message::Stream::create(&content).to_value());
    }
    if let Some(time) = v.get("ixr_date") {
        return wprs_http_client::ixr_classes::new_date(&value_in(time)?).map_err(|e| e.message);
    }
    if let Some(data) = v.get("ixr_base64") {
        return Ok(wprs_http_client::ixr_classes::new_base64(&value_in(data)?));
    }
    if let Some(pair) = v.get("sp_val").and_then(Json::as_array) {
        let cls_name = pair.first().and_then(Json::as_str).ok_or("sp_val class")?;
        let raw_args = pair.get(1).and_then(Json::as_array).ok_or("sp_val args")?;
        let args: Vec<Value> = raw_args.iter().map(value_in).collect::<Result<_, _>>()?;
        let cls = wprs_http_client::simplepie::value_classes::class(cls_name)
            .ok_or_else(|| format!("unknown sp_val class {cls_name}"))?;
        let obj = wprs_http_client::simplepie::value_classes::Object::new(cls, &args)
            .map_err(|e| e.message)?;
        return Ok(Value::Object {
            class: cls_name.to_owned(),
            properties: obj.properties(),
        });
    }
    if let Some(pair) = v.get("ai_enum").and_then(Json::as_array) {
        let cls_name = pair.first().and_then(Json::as_str).ok_or("ai_enum class")?;
        let val = value_in(pair.get(1).ok_or("ai_enum val")?)?;
        let def = wprs_http_client::ai_client::enums::enum_def(cls_name)
            .ok_or_else(|| format!("unknown ai_enum class {cls_name}"))?;
        let inst = wprs_http_client::ai_client::enums::EnumInstance::from(def, &val)
            .map_err(|e| e.message)?;
        return Ok(inst.to_value());
    }
    if let Some(raw) = v.get("ai_mime") {
        let val = value_in(raw)?;
        let mime = wprs_http_client::ai_client::files::MimeType::new(&val, false)
            .map_err(|e| e.message)?;
        return Ok(mime.to_value());
    }
    if let Some(items) = v.get("stdclass").and_then(Json::as_array) {
        let mut properties = PhpArray::new();
        for pair in items {
            let pair = pair.as_array().ok_or("stdclass pair")?;
            let name = value_in(&pair[0])?.to_string_bytes();
            properties.insert(Key::from_bytes(name), value_in(&pair[1])?);
        }
        return Ok(Value::Object {
            class: "stdClass".to_owned(),
            properties,
        });
    }
    if let Some(c) = v.get("cookie") {
        let field = |n: &str| value_in(c.get(n).ok_or("cookie field")?);
        let attributes = field("attrs")?;
        let attrs = match &attributes {
            Value::Array(a) => Attrs::Array(a.clone()),
            _ => Attrs::Array(PhpArray::new()),
        };
        let reference = field("ref")?;
        let cookie = Cookie::new(
            &field("name")?,
            &field("value")?,
            attrs,
            &attributes,
            &Value::Array(PhpArray::new()),
            &reference,
        )
        .map_err(|e| e.message)?;
        return Ok(cookie::cookie_value(&cookie));
    }
    if v.get("hooks").is_some() {
        return Ok(Value::Object {
            class: "WpOrg\\Requests\\Hooks".to_owned(),
            properties: PhpArray::new(),
        });
    }
    if let Some(data) = v.get("dict") {
        let mut properties = PhpArray::new();
        properties.insert(Key::from_bytes(b"data".to_vec()), value_in(data)?);
        return Ok(Value::Object {
            class: "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary".to_owned(),
            properties,
        });
    }
    if let Some(code) = v.get("response") {
        let mut properties = PhpArray::new();
        properties.insert(Key::from_bytes(b"status_code".to_vec()), value_in(code)?);
        return Ok(Value::Object {
            class: "WpOrg\\Requests\\Response".to_owned(),
            properties,
        });
    }
    if let Some(tag) = v.get("cb") {
        let mut properties = PhpArray::new();
        properties.insert(Key::from_bytes(b"tag".to_vec()), value_in(tag)?);
        return Ok(Value::Object {
            class: "Wprs_Rq_Cb".to_owned(),
            properties,
        });
    }
    if let Some(entries) = v.get("array").and_then(Json::as_array) {
        let mut array = PhpArray::new();
        for pair in entries {
            let pair = pair.as_array().ok_or("array entry must be pair")?;
            let k = match value_in(&pair[0])? {
                Value::Int(i) => Key::Int(i),
                Value::String(b) => Key::from_bytes(b),
                _ => return Err("invalid array key".into()),
            };
            array.insert(k, value_in(&pair[1])?);
        }
        return Ok(Value::Array(array));
    }
    crate::comment_api_vectors::value_in(v)
}

/// A PHP value in the tagged form the oracle writes.
pub(crate) fn value_out(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) if !f.is_finite() => {
            json!({"float": if f.is_nan() { "NAN" } else if *f < 0.0 { "-INF" } else { "INF" }})
        }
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
        Value::Object { class, .. } if class == "WpOrg\\Requests\\Cookie" => {
            match cookie::cookie_from_value(v) {
                Some(c) => json!({"cookie": value_out(&c.dump())}),
                None => json!({"object": class}),
            }
        }
        Value::Object { class, properties } if class == "Wprs_Rq_Cb" => {
            json!({"cb": value_out(&properties.get(&Key::from_bytes(b"tag".to_vec())).cloned().unwrap_or(Value::Null))})
        }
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

const IRI_CLASS: &str = "WpOrg\\Requests\\Iri";

/// An Iri program argument: `{"iri": "..."}` is an Iri object (carried as its properties).
fn iri_arg(v: &Json) -> Result<Value, String> {
    if let Some(text) = v.get("iri").and_then(Json::as_str) {
        let iri = Iri::new(&Value::String(text.as_bytes().to_vec())).map_err(|e| e.message)?;
        let Value::Array(properties) = iri.properties() else {
            return Err("properties".into());
        };
        return Ok(Value::Object {
            class: IRI_CLASS.to_owned(),
            properties,
        });
    }
    value_in(v)
}

fn opt_text(value: Option<Vec<u8>>) -> Value {
    value.map_or(Value::Bool(false), Value::String)
}

fn setter_reply(ret: Value, iri: &Iri) -> Value {
    let mut out = PhpArray::new();
    out.insert(Key::from_bytes(b"ret".to_vec()), ret);
    out.insert(Key::from_bytes(b"props".to_vec()), iri.properties());
    Value::Array(out)
}

/// One Iri program: constructor, then each op, then the final properties.
fn iri_program(input: &Json) -> Result<Json, String> {
    let ctor = value_in(input.get("ctor").ok_or("ctor")?)?;
    let mut iri = match Iri::new(&ctor) {
        Ok(iri) => iri,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(iri_arg).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let bytes = |i: usize| match arg(i) {
            Value::Null => None,
            other => Some(wprs_http_client::requests::string_of(&other)),
        };
        let result: Result<Value, Thrown> = match name {
            "get" => Ok(iri.magic_get(&arg(0).to_string_bytes())),
            "set" => iri
                .magic_set(&arg(0).to_string_bytes(), &arg(1))
                .map(|()| iri.properties()),
            "isset" => Ok(Value::Bool(iri.magic_isset(&arg(0).to_string_bytes()))),
            "unset" => iri
                .magic_unset(&arg(0).to_string_bytes())
                .map(|()| iri.properties()),
            "tostring" => Ok(Value::String(iri.to_string_value())),
            "valid" => Ok(Value::Bool(iri.is_valid())),
            "wakeup" => Err(Thrown {
                class: "Error",
                message: "Class \"WpOrg\\Requests\\UnexpectedValueException\" not found".to_owned(),
            }),
            "pct" => Ok(Value::String(
                wprs_http_client::requests::iri::remove_iunreserved_percent_encoded(
                    &arg(0).to_string_bytes(),
                ),
            )),
            "absolutize" => Iri::absolutize(&arg(0), &arg(1)).map(|r| match r {
                None => Value::Bool(false),
                Some(target) => {
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"props".to_vec()), target.properties());
                    out.insert(Key::from_bytes(b"iri".to_vec()), opt_text(target.get_iri()));
                    Value::Array(out)
                }
            }),
            "call" => {
                let method = op.get(1).and_then(Json::as_str).unwrap_or("");
                let a = &a[1..];
                let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
                let bytes = |i: usize| match arg(i) {
                    Value::Null => None,
                    other => Some(wprs_http_client::requests::string_of(&other)),
                };
                match method {
                    "get_authority" => Ok(iri.get_authority().map_or(Value::Null, Value::String)),
                    "get_iauthority" => Ok(iri.get_iauthority().map_or(Value::Null, Value::String)),
                    "get_iri" => Ok(opt_text(iri.get_iri())),
                    "get_uri" => Ok(opt_text(iri.get_uri())),
                    "scheme_normalization" => {
                        iri.scheme_normalization();
                        Ok(setter_reply(Value::Null, &iri))
                    }
                    "parse_iri" => {
                        Iri::parse_iri_array(&arg(0).to_string_bytes()).map(Value::Array)
                    }
                    "remove_dot_segments" => Ok(Value::String(
                        wprs_http_client::requests::iri::remove_dot_segments(
                            &arg(0).to_string_bytes(),
                        ),
                    )),
                    "replace_invalid_with_pct_encoding" => Ok(Value::String(
                        wprs_http_client::requests::iri::replace_invalid_with_pct_encoding(
                            &arg(0).to_string_bytes(),
                            &arg(1).to_string_bytes(),
                            arg(2).to_bool(),
                        ),
                    )),
                    "to_uri" => Ok(match &arg(0) {
                        Value::String(s) => opt_text(Iri::to_uri(Some(s))),
                        _ => Value::Bool(false),
                    }),
                    "set_iri" => iri
                        .set_iri(bytes(0).as_deref())
                        .map(|r| setter_reply(Value::Bool(r), &iri)),
                    "set_scheme" => {
                        let r = iri.set_scheme(bytes(0).as_deref());
                        Ok(setter_reply(Value::Bool(r), &iri))
                    }
                    "set_authority" => iri
                        .set_authority(bytes(0).as_deref())
                        .map(|r| setter_reply(Value::Bool(r), &iri)),
                    "set_userinfo" => {
                        let r = iri.set_userinfo(bytes(0).as_deref());
                        Ok(setter_reply(Value::Bool(r), &iri))
                    }
                    "set_host" => iri
                        .set_host(bytes(0).as_deref())
                        .map(|r| setter_reply(Value::Bool(r), &iri)),
                    "set_port" => {
                        let r = iri.set_port(bytes(0).as_deref());
                        Ok(setter_reply(Value::Bool(r), &iri))
                    }
                    "set_path" => {
                        let r = iri.set_path(bytes(0).as_deref());
                        Ok(setter_reply(Value::Bool(r), &iri))
                    }
                    "set_query" => {
                        let r = iri.set_query(bytes(0).as_deref());
                        Ok(setter_reply(Value::Bool(r), &iri))
                    }
                    "set_fragment" => {
                        let r = iri.set_fragment(bytes(0).as_deref());
                        Ok(setter_reply(Value::Bool(r), &iri))
                    }
                    other => return Err(format!("unknown call {other}")),
                }
            }
            other => return Err(format!("unknown op {other}")),
        };
        let _ = &bytes;
        results.push(reply(result));
    }
    Ok(json!({"results": results, "all": value_out(&iri.properties())}))
}

/// A callback as the PHP log names it: its tag, or `fn` for the function.
fn callback_tag(callback: &Value) -> Value {
    match callback {
        Value::Object { properties, .. } => properties
            .get(&Key::from_bytes(b"tag".to_vec()))
            .cloned()
            .unwrap_or(Value::Null),
        _ => Value::String(b"fn".to_vec()),
    }
}

fn list(items: Vec<Value>) -> Value {
    let mut out = PhpArray::new();
    for (i, v) in items.into_iter().enumerate() {
        out.insert(Key::Int(i as i64), v);
    }
    Value::Array(out)
}

/// One Hooks / Basic / Proxy program.
fn object_program(input: &Json) -> Result<Json, String> {
    let kind = input.get("kind").and_then(Json::as_str).ok_or("kind")?;
    let ctor = value_in(input.get("ctor").ok_or("ctor")?)?;
    let mut hooks = Hooks::default();
    let mut basic = None;
    let mut proxy = None;
    match kind {
        "basic" => match Basic::new(&ctor) {
            Ok(b) => basic = Some(b),
            Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
        },
        "proxy" => match Proxy::new(&ctor) {
            Ok(p) => proxy = Some(p),
            Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
        },
        _ => {}
    }
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let result: Result<Value, Thrown> = match name {
            "register" => hooks
                .register(&arg(0), &arg(1), &arg(2))
                .map(|()| Value::Null),
            "dispatch" => hooks.dispatch(&arg(0), &arg(1)).map(|(ret, called)| {
                let mut out = PhpArray::new();
                out.insert(Key::from_bytes(b"ret".to_vec()), Value::Bool(ret));
                let log = called
                    .into_iter()
                    .map(|(cb, params)| list(vec![callback_tag(&cb), list(params)]))
                    .collect();
                out.insert(Key::from_bytes(b"log".to_vec()), list(log));
                Value::Array(out)
            }),
            "wakeup" => Err(Hooks::wakeup()),
            "attach" => match (&basic, &proxy) {
                (Some(b), _) => b.register(&mut hooks).map(|()| Value::Null),
                (_, Some(p)) => p.register(&mut hooks).map(|()| Value::Null),
                _ => Ok(Value::Null),
            },
            "header" => Ok(match (&basic, &proxy) {
                (Some(b), _) => b.fsockopen_header(&arg(0)),
                (_, Some(p)) => p.fsockopen_header(&arg(0)),
                _ => Value::Null,
            }),
            "socket" => Ok(proxy
                .as_ref()
                .map_or(Value::Null, Proxy::fsockopen_remote_socket)),
            "hostpath" => Ok(arg(1)),
            "auth" => Ok(match (&basic, &proxy) {
                (Some(b), _) => b.get_auth_string(),
                (_, Some(p)) => p.get_auth_string(),
                _ => Value::Null,
            }),
            other => return Err(format!("unknown op {other}")),
        };
        results.push(reply(result));
    }
    let props = match (&basic, &proxy) {
        (Some(b), _) => b.properties(),
        (_, Some(p)) => p.properties(),
        _ => Value::Null,
    };
    Ok(json!({"results": results, "hooks": value_out(&hooks.dump()), "obj": value_out(&props)}))
}

/// One exception, `create()` or Response program.
fn misc_program(input: &Json) -> Result<Json, String> {
    let decode = |key: &str| -> Result<Vec<Value>, String> {
        input
            .get(key)
            .and_then(Json::as_array)
            .ok_or("args")?
            .iter()
            .map(value_in)
            .collect()
    };
    if let Some(exc) = input.get("exc") {
        let kind = exc.get("kind").and_then(Json::as_str).ok_or("kind")?;
        let args: Vec<Value> = exc
            .get("args")
            .and_then(Json::as_array)
            .ok_or("args")?
            .iter()
            .map(value_in)
            .collect::<Result<_, _>>()?;
        let arg = |i: usize, default: Value| args.get(i).cloned().unwrap_or(default);
        let raised = match kind {
            "exception" => response::exception(
                &arg(0, Value::Null),
                &arg(1, Value::Null),
                &arg(2, Value::Null),
                &arg(3, Value::Int(0)),
            ),
            "curl" => response::transport_curl(
                &arg(0, Value::Null),
                &arg(1, Value::Null),
                &arg(2, Value::Null),
                &arg(3, Value::Int(0)),
            ),
            other => {
                response::http(other, &arg(0, Value::Null), &arg(1, Value::Null)).ok_or("class")?
            }
        };
        return Ok(json!({"ok": value_out(&raised.dump())}));
    }
    if let Some(code) = input.get("get_class") {
        return Ok(
            json!({"ok": value_out(&Value::String(response::http_get_class(&value_in(code)?)))}),
        );
    }
    if let Some(kind) = input.get("create").and_then(Json::as_str) {
        let a: Vec<Value> = input
            .get("args")
            .and_then(Json::as_array)
            .ok_or("args")?
            .iter()
            .map(value_in)
            .collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let mut out = PhpArray::new();
        let mut put = |k: &str, v: Value| out.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
        if kind == "ia" {
            let e = wprs_http_client::requests::invalid_argument(
                "Wprs_Rq_Caller",
                "ia",
                arg(0).to_int() as usize,
                &String::from_utf8_lossy(&arg(1).to_string_bytes()),
                &String::from_utf8_lossy(&arg(2).to_string_bytes()),
                &arg(3),
            );
            put("class", Value::String(e.class.as_bytes().to_vec()));
            put("message", Value::String(e.message.into_bytes()));
            put("type", Value::Null);
        } else {
            put(
                "class",
                Value::String(b"WpOrg\\Requests\\Exception\\ArgumentCount".to_vec()),
            );
            put(
                "message",
                Value::String(
                    format!(
                        "Wprs_Rq_Caller::ac() expects {}, {} given",
                        String::from_utf8_lossy(&arg(0).to_string_bytes()),
                        arg(1).to_int()
                    )
                    .into_bytes(),
                ),
            );
            put("type", arg(2));
        }
        return Ok(json!({"ok": value_out(&Value::Array(out))}));
    }
    let _ = decode;
    let mut status_code = Value::Bool(false);
    let mut success = Value::Bool(false);
    let mut body = Value::String(Vec::new());
    if let Some(Json::Object(props)) = input.get("response") {
        for (k, v) in props {
            let v = value_in(v)?;
            match k.as_str() {
                "status_code" => status_code = v,
                "success" => success = v,
                "body" => body = v,
                _ => {}
            }
        }
    }
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let result: Result<Value, Thrown> = match name {
            "is_redirect" => Ok(Value::Bool(response::is_redirect(&status_code))),
            "throw" => {
                let allow = a.first().cloned().unwrap_or(Value::Bool(true));
                match response::throw_for_status(&status_code, &success, &allow) {
                    Some(raised) => Err(Thrown {
                        class: Box::leak(raised.class.clone().into_boxed_str()),
                        message: String::from_utf8_lossy(&raised.message).into_owned(),
                    }),
                    None => Ok(Value::Null),
                }
            }
            "decode" => {
                response::decode_body(&body.to_string_bytes(), a.get(1).map_or(512, Value::to_int))
            }
            "construct" => {
                let mut out = PhpArray::new();
                let mut put =
                    |k: &str, v: Value| out.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
                put(
                    "headers",
                    Value::String(b"WpOrg\\Requests\\Response\\Headers".to_vec()),
                );
                put(
                    "cookies",
                    Value::String(b"WpOrg\\Requests\\Cookie\\Jar".to_vec()),
                );
                put("body", Value::String(Vec::new()));
                put("status", Value::Bool(false));
                put("redirects", Value::Int(0));
                Ok(Value::Array(out))
            }
            other => return Err(format!("unknown op {other}")),
        };
        results.push(reply(result));
    }
    Ok(json!({"results": results}))
}

/// A cookie's attributes argument: an array, or a dictionary object.
fn attributes_of(value: &Value) -> Result<Attrs, Thrown> {
    match value {
        Value::Object { class, properties }
            if class == "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary" =>
        {
            let data = properties
                .get(&Key::from_bytes(b"data".to_vec()))
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            Ok(Attrs::Dict(Dictionary::new(false, &data)?))
        }
        Value::Array(a) => Ok(Attrs::Array(a.clone())),
        _ => Ok(Attrs::Array(PhpArray::new())),
    }
}

/// One Cookie program: construct, parse or parse_from_headers, then each op.
fn cookie_program(input: &Json) -> Result<Json, String> {
    let ctor_error = |e: Thrown| json!({"ctor": [e.class, e.message]});
    if let Some(pfh) = input.get("pfh") {
        let mut headers =
            Dictionary::new(true, &Value::Array(PhpArray::new())).map_err(|e| e.message)?;
        for pair in pfh
            .get("headers")
            .and_then(Json::as_array)
            .ok_or("headers")?
        {
            let pair = pair.as_array().ok_or("pair")?;
            if let Err(e) = headers.offset_set(&value_in(&pair[0])?, &value_in(&pair[1])?) {
                return Ok(ctor_error(e));
            }
        }
        let origin = iri_arg(pfh.get("origin").ok_or("origin")?)?;
        let time = value_in(pfh.get("time").ok_or("time")?)?;
        return Ok(match cookie::parse_from_headers(&headers, &origin, &time) {
            Ok(cookies) => {
                let mut out = PhpArray::new();
                for (name, cookie) in cookies {
                    out.insert(Key::from_bytes(name), cookie.dump());
                }
                json!({"ok": value_out(&Value::Array(out))})
            }
            Err(e) => ctor_error(e),
        });
    }
    let cookie = if let Some(parse) = input.get("parse") {
        let a: Vec<Value> = parse
            .as_array()
            .ok_or("parse")?
            .iter()
            .map(value_in)
            .collect::<Result<_, _>>()?;
        Cookie::parse(&a[0], &a[1], &a[2])
    } else {
        let a: Vec<Value> = input
            .get("args")
            .and_then(Json::as_array)
            .ok_or("args")?
            .iter()
            .map(value_in)
            .collect::<Result<_, _>>()?;
        attributes_of(&a[2]).and_then(|attrs| Cookie::new(&a[0], &a[1], attrs, &a[2], &a[3], &a[4]))
    };
    let mut cookie = match cookie {
        Ok(c) => c,
        Err(e) => return Ok(ctor_error(e)),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(iri_arg).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let result: Result<Value, Thrown> = match name {
            "str" => Ok(Value::String(cookie.to_string_value())),
            "expired" => Ok(Value::Bool(cookie.is_expired())),
            "domain" => Ok(Value::Bool(cookie.domain_matches(&arg(0)))),
            "path" => Ok(Value::Bool(cookie.path_matches(&arg(0)))),
            "uri" => match arg(0) {
                Value::Object { properties, .. } => Ok(Value::Bool(
                    cookie.uri_matches(&Iri::from_properties(&properties)),
                )),
                _ => Ok(Value::Bool(false)),
            },
            "normalize" => Ok(Value::Bool(cookie.normalize())),
            "normalize_attribute" => {
                Ok(cookie.normalize_attribute(&arg(0).to_string_bytes(), &arg(1)))
            }
            "header" => Ok(Value::String(cookie.format_for_header())),
            "set_cookie" => Ok(Value::String(cookie.format_for_set_cookie())),
            other => return Err(format!("unknown op {other}")),
        };
        results.push(reply(result));
    }
    Ok(json!({"cookie": value_out(&cookie.dump()), "results": results}))
}

/// One Jar program: constructor, then each op, then the cookies and hooks.
fn jar_program(input: &Json) -> Result<Json, String> {
    let held = value_in(input.get("jar").ok_or("jar")?)?;
    let mut jar = match Jar::new(&held) {
        Ok(j) => j,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut hooks = Hooks::default();
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(iri_arg).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let result: Result<Value, Thrown> = match name {
            "set" => jar.offset_set(&arg(0), &arg(1)).map(|()| Value::Null),
            "get" => Ok(jar.offset_get(&arg(0))),
            "exists" => Ok(Value::Bool(jar.offset_exists(&arg(0)))),
            "unset" => {
                jar.offset_unset(&arg(0));
                Ok(Value::Null)
            }
            "iter" => Ok(jar.dump()),
            "normalize" => {
                Jar::normalize_cookie(&arg(0), &arg(1)).map(|c| cookie::cookie_value(&c))
            }
            "register" => Jar::register(&mut hooks).map(|()| Value::Null),
            "before_request" => jar.before_request(&arg(0), &arg(1)),
            "redirect" => {
                let mut headers =
                    Dictionary::new(true, &Value::Array(PhpArray::new())).map_err(|e| e.message)?;
                let mut failed = None;
                if let Value::Array(pairs) = arg(1) {
                    for (_, pair) in pairs.iter() {
                        if let Value::Array(pair) = pair {
                            let n = pair.get(&Key::Int(0)).cloned().unwrap_or(Value::Null);
                            let v = pair.get(&Key::Int(1)).cloned().unwrap_or(Value::Null);
                            if let Err(e) = headers.offset_set(&n, &v) {
                                failed = Some(e);
                            }
                        }
                    }
                }
                match failed {
                    Some(e) => Err(e),
                    None => jar
                        .before_redirect_check(&arg(0), &headers)
                        .map(|()| Value::Null),
                }
            }
            other => return Err(format!("unknown op {other}")),
        };
        results.push(reply(result));
    }
    Ok(
        json!({"results": results, "jar": value_out(&jar.dump()), "hooks": value_out(&hooks.dump())}),
    )
}

/// One Session program: constructor, then each op, then the properties.
fn session_program(input: &Json) -> Result<Json, String> {
    let a: Vec<Value> = input
        .get("session")
        .and_then(Json::as_array)
        .ok_or("session")?
        .iter()
        .map(value_in)
        .collect::<Result<_, _>>()?;
    let mut session = match Session::new(&a[0], &a[1], &a[2], &a[3]) {
        Ok(s) => s,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let result: Result<Value, Thrown> = match name {
            "get" => Ok(session.get(&arg(0))),
            "set" => {
                session.set(&arg(0), &arg(1));
                Ok(Value::Null)
            }
            "isset" => Ok(Value::Bool(session.is_set(&arg(0)))),
            "unset" => {
                session.unset(&arg(0));
                Ok(Value::Null)
            }
            "wakeup" => Err(Session::wakeup()),
            "merge" => session.merge_request(&arg(0), arg(1).to_bool()),
            other => return Err(format!("unknown op {other}")),
        };
        results.push(reply(result));
    }
    let mut props = PhpArray::new();
    for (k, v) in [
        ("url", session.url.clone()),
        ("headers", session.headers.clone()),
        ("data", session.data.clone()),
        ("options", Value::Array(session.options.clone())),
    ] {
        props.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
    }
    Ok(json!({"results": results, "session": value_out(&Value::Array(props))}))
}

/// One FilteredIterator program.
fn filtered_program(input: &Json) -> Result<Json, String> {
    let a: Vec<Value> = input
        .get("filtered")
        .and_then(Json::as_array)
        .ok_or("filtered")?
        .iter()
        .map(value_in)
        .collect::<Result<_, _>>()?;
    let mut it = match FilteredIterator::new(&a[0], &a[1]) {
        Ok(i) => i,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let name = op[0].as_str().ok_or("op name")?;
        let result: Result<Value, Thrown> = match name {
            "collect" => Ok(Value::Array(it.collect())),
            "wakeup" => {
                it.wakeup();
                Ok(Value::Null)
            }
            _ => Ok(Value::Null),
        };
        results.push(reply(result));
    }
    Ok(json!({"results": results, "after": value_out(&Value::Array(it.collect()))}))
}

/// `SimplePie\Misc` helpers.
fn misc(name: &str, args: &[Value]) -> Result<Json, String> {
    use wprs_http_client::simplepie::misc as m;
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let string = |function: &str, param: &str| m::string_param(function, 1, param, &arg(0));
    let list = |items: Vec<Vec<u8>>| {
        let mut out = PhpArray::new();
        for (i, item) in items.into_iter().enumerate() {
            out.insert(Key::Int(i as i64), Value::String(item));
        }
        Value::Array(out)
    };
    let attribs = |function: &str| match arg(0) {
        Value::Array(a) => Ok(a),
        other => Err(Thrown {
            class: "TypeError",
            message: format!(
                "SimplePie\\Misc::{function}(): Argument #1 ($attribs) must be of type array, {} given",
                wprs_http_client::requests::zend_type(&other)
            ),
        }),
    };
    let result: Result<Value, Thrown> = match name {
        "Misc::codepoint_to_utf8" => m::int_param("codepoint_to_utf8", 1, "codepoint", &arg(0))
            .map(|cp| m::codepoint_to_utf8(cp).map_or(Value::Bool(false), Value::String)),
        "Misc::is_remote_uri" => {
            string("is_remote_uri", "uri").map(|s| Value::Bool(m::is_remote_uri(&s)))
        }
        "Misc::space_separated_tokens" => {
            string("space_separated_tokens", "string").map(|s| list(m::space_separated_tokens(&s)))
        }
        "Misc::strip_comments" => {
            string("strip_comments", "data").map(|s| Value::String(m::strip_comments(&s)))
        }
        "Misc::time_hms" => {
            m::int_param("time_hms", 1, "seconds", &arg(0)).map(|s| Value::String(m::time_hms(s)))
        }
        "Misc::uncomment_rfc822" => {
            string("uncomment_rfc822", "string").map(|s| Value::String(m::uncomment_rfc822(&s)))
        }
        "Misc::atom_03_construct_type" => {
            attribs("atom_03_construct_type").map(|a| Value::Int(m::atom_03_construct_type(&a)))
        }
        "Misc::atom_10_construct_type" => {
            attribs("atom_10_construct_type").map(|a| Value::Int(m::atom_10_construct_type(&a)))
        }
        "Misc::parse_mime" => {
            string("parse_mime", "mime").map(|s| Value::String(m::parse_mime(&s)))
        }
        "Misc::percent_encoding_normalization" => match arg(0) {
            Value::Array(a) => Ok(Value::String(m::percent_encoding_normalization(
                &a.get(&Key::Int(0))
                    .map(Value::to_string_bytes)
                    .unwrap_or_default(),
            ))),
            other => Err(Thrown {
                class: "TypeError",
                message: format!(
                    "SimplePie\\Misc::percent_encoding_normalization(): Argument #1 ($match) must be of type array, {} given",
                    wprs_http_client::requests::zend_type(&other)
                ),
            }),
        },
        "Misc::absolutize_url" => m::absolutize_url(&arg(0), &arg(1)),
        "Misc::parse_url" => m::parse_url(&arg(0)),
        "Misc::compress_parse_url" => m::compress_parse_url(args),
        "Misc::normalize_url" => m::normalize_url(&arg(0)),
        "Misc::fix_protocol" => m::fix_protocol(&arg(0), args.get(1)),
        "Misc::array_merge_recursive" => m::array_merge_recursive(&arg(0), &arg(1)),
        "Misc::element_implode" => m::element_implode(&arg(0)),
        "Misc::atom_10_content_construct_type" => {
            m::atom_10_content_construct_type(&arg(0)).map(Value::Int)
        }
        "Misc::is_isegment_nz_nc" => m::is_isegment_nz_nc(&arg(0)).map(Value::Bool),
        "Misc::url_remove_credentials" => m::url_remove_credentials(&arg(0)).map(Value::String),
        "Misc::encoding" => m::encoding(&arg(0)).map(Value::String),
        "Misc::parse_str" => string("parse_str", "str").map(|s| Value::Array(m::parse_str(&s))),
        "Misc::windows_1252_to_utf8" => string("windows_1252_to_utf8", "string")
            .map(|s| Value::String(m::windows_1252_to_utf8(&s))),
        other => return Err(format!("unknown misc vector {other}")),
    };
    Ok(reply(result))
}

/// `PHPMailer` string helpers; instance methods read their properties from `input["inst"]`.
fn phpmailer(name: &str, input: &Json, args: &[Value]) -> Result<Json, String> {
    use wprs_mail::phpmailer_lib as p;
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let convert = |e: p::Thrown| Thrown {
        class: e.class,
        message: e.message,
    };
    let bytes = |r: Result<Vec<u8>, p::Thrown>| r.map(Value::String).map_err(convert);
    let flag = |r: Result<bool, p::Thrown>| r.map(Value::Bool).map_err(convert);
    let inst = |property: &str, default: &str| -> Result<Value, String> {
        match input.get("inst").and_then(|i| i.get(property)) {
            Some(v) => value_in(v),
            None => Ok(Value::String(default.as_bytes().to_vec())),
        }
    };
    let result: Result<Value, Thrown> = match name.trim_start_matches("PHPMailer::") {
        "normalizeBreaks" => bytes(p::normalize_breaks(&arg(0), &arg(1))),
        "stripTrailingWSP" => bytes(p::strip_trailing_wsp(&arg(0))),
        "stripTrailingBreaks" => bytes(p::strip_trailing_breaks(&arg(0))),
        "getLE" => Ok(Value::String(p::get_le())),
        "hasLineLongerThanMax" => flag(p::has_line_longer_than_max(&arg(0))),
        "quotedString" => p::quoted_string(&arg(0)).map_err(convert),
        "isPermittedPath" => flag(p::is_permitted_path(&arg(0))),
        "isShellSafe" => flag(p::is_shell_safe(&arg(0))),
        "mb_pathinfo" => p::mb_pathinfo(&arg(0), &arg(1)).map_err(convert),
        "_mime_types" => bytes(p::mime_types(&arg(0))),
        "filenameToType" => bytes(p::filename_to_type(&arg(0))),
        "secureHeader" => bytes(p::secure_header(&arg(0))),
        "has8bitChars" => flag(p::has_8bit_chars(&arg(0))),
        "headerLine" => Ok(Value::String(p::header_line(&arg(0), &arg(1)))),
        "textLine" => Ok(Value::String(p::text_line(&arg(0)))),
        "encodeQP" => bytes(p::encode_qp(&arg(0))),
        "encodeQ" => bytes(p::encode_q(&arg(0), &arg(1))),
        "encodeString" => p::encode_string(
            &arg(0),
            &args
                .get(1)
                .cloned()
                .unwrap_or(Value::String(b"base64".to_vec())),
        )
        .map_err(convert),
        "hasMultiBytes" => {
            let charset = match input.get("inst").and_then(|i| i.get("CharSet")) {
                Some(v) => value_in(v)?,
                None => Value::String(b"utf-8".to_vec()),
            };
            flag(p::has_multi_bytes(&arg(0), &charset))
        }
        "utf8CharBoundary" => p::utf8_char_boundary(&arg(0), &arg(1)).map_err(convert),
        "wrapText" => {
            let charset = inst("CharSet", "utf-8")?;
            bytes(p::wrap_text(&arg(0), &arg(1), &arg(2), &charset))
        }
        "base64EncodeWrapMB" => {
            let charset = inst("CharSet", "utf-8")?;
            bytes(p::base64_encode_wrap_mb(&arg(0), &arg(1), &charset))
        }
        "encodeHeader" | "addrFormat" | "addrAppend" => {
            let charset = inst("CharSet", "utf-8")?;
            let mailer = inst("Mailer", "mail")?;
            let smtputf8 = match input.get("inst").and_then(|i| i.get("UseSMTPUTF8")) {
                Some(v) => value_in(v)?,
                None => Value::Bool(false),
            };
            let props = p::HeaderProps {
                charset: &charset,
                mailer: &mailer,
                use_smtputf8: &smtputf8,
            };
            match name.trim_start_matches("PHPMailer::") {
                "encodeHeader" => bytes(p::encode_header(
                    &arg(0),
                    &args
                        .get(1)
                        .cloned()
                        .unwrap_or(Value::String(b"text".to_vec())),
                    &props,
                )),
                "addrFormat" => bytes(p::addr_format(&arg(0), &props)),
                _ => bytes(p::addr_append(&arg(0), &arg(1), &props)),
            }
        }
        "DKIM_QP" => bytes(p::dkim_qp(&arg(0))),
        "DKIM_HeaderC" => bytes(p::dkim_header_c(&arg(0))),
        "DKIM_BodyC" => bytes(p::dkim_body_c(&arg(0))),
        other => return Err(format!("unknown PHPMailer vector {other}")),
    };
    Ok(reply(result))
}

/// A call whose arguments include by-reference parameters: the result and the
/// arguments as they are afterwards.
fn byref_program(function: &str, spec: &Json) -> Result<Json, String> {
    use wprs_media::{getid3_lib, getid3_modules as m};
    let mut args: Vec<Value> = spec
        .get("args")
        .and_then(Json::as_array)
        .ok_or("args")?
        .iter()
        .map(value_in)
        .collect::<Result<_, _>>()?;
    let arg = |args: &[Value], i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let conv = |e: getid3_lib::Thrown| Thrown {
        class: e.class,
        message: e.message,
    };
    let result: Result<Value, Thrown> = match function {
        "getid3_lib::ksort_recursive" => m::ksort_recursive(&arg(&args, 0))
            .map(|sorted| {
                args[0] = sorted;
                Value::Bool(true)
            })
            .map_err(conv),
        "getid3_lib::safe_inc" => {
            let inc = args.get(1).cloned().unwrap_or(Value::Int(1));
            m::safe_inc(&arg(&args, 0), &inc)
                .map(|updated| {
                    args[0] = updated;
                    Value::Bool(true)
                })
                .map_err(conv)
        }
        "getid3_riff::parseComments" => m::riff_parse_comments(&arg(&args, 0), &arg(&args, 1))
            .map(|target| {
                if args.len() < 2 {
                    args.resize(2, Value::Null);
                }
                args[1] = target;
                Value::Bool(true)
            })
            .map_err(conv),
        other => return Err(format!("unknown by-reference vector {other}")),
    };
    let mut after = wprs_php::PhpArray::new();
    for (i, v) in args.into_iter().enumerate() {
        after.insert(wprs_php::Key::Int(i as i64), v);
    }
    Ok(json!({"result": reply(result), "args": value_out(&Value::Array(after))}))
}

/// An FLV helper object: each op is a method call, then the object state.
fn flv_program(spec: &Json) -> Result<Json, String> {
    use wprs_media::getid3_flv::{AmfReader, AmfStream, AvcReader};
    enum Obj {
        Stream(AmfStream),
        Reader(AmfReader),
        Avc(AvcReader),
    }
    let bytes = value_in(spec.get("bytes").ok_or("bytes")?)?.to_string_bytes();
    let mut obj = match spec.get("kind").and_then(Json::as_str).ok_or("kind")? {
        "stream" => Obj::Stream(AmfStream::new(bytes)),
        "reader" => Obj::Reader(AmfReader::new(AmfStream::new(bytes))),
        _ => Obj::Avc(AvcReader::new(bytes)),
    };
    let conv = |e: wprs_media::getid3_lib::Thrown| Thrown {
        class: e.class,
        message: e.message,
    };
    let mut results = Vec::new();
    for op in spec.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let name = op.get("m").and_then(Json::as_str).ok_or("m")?;
        let args: Vec<Value> = match op.get("a").and_then(Json::as_array) {
            Some(list) => list.iter().map(value_in).collect::<Result<_, _>>()?,
            None => Vec::new(),
        };
        let int = |i: usize| args.get(i).map_or(0, Value::to_int);
        let text = |b: Vec<u8>| Ok(Value::String(b));
        let result: Result<Value, Thrown> = match &mut obj {
            Obj::Stream(st) => match name {
                "readByte" => Ok(Value::Int(st.read_byte())),
                "readInt" => Ok(Value::Int(st.read_int())),
                "readLong" => Ok(Value::Int(st.read_long())),
                "readDouble" => st.read_double().map_err(conv),
                "readUTF" => text(st.read_utf()),
                "readLongUTF" => text(st.read_long_utf()),
                "read" => text(st.read(int(0))),
                "peekByte" => Ok(Value::Int(st.peek_byte())),
                "peekInt" => Ok(Value::Int(st.peek_int())),
                "peekLong" => Ok(Value::Int(st.peek_long())),
                "peekDouble" => st.peek_double().map_err(conv),
                "peekUTF" => text(st.peek_utf()),
                "peekLongUTF" => text(st.peek_long_utf()),
                other => return Err(format!("unknown AMFStream method {other}")),
            },
            Obj::Reader(r) => match name {
                "readData" => r.read_data().map_err(conv),
                "readDouble" => r.read_double().map_err(conv),
                "readBoolean" => Ok(r.read_boolean()),
                "readString" => Ok(r.read_string()),
                "readObject" => r.read_object().map_err(conv),
                "readMixedArray" => r.read_mixed_array().map_err(conv),
                "readArray" => r.read_array().map_err(conv),
                "readDate" => r.read_date().map_err(conv),
                "readLongString" => Ok(r.read_long_string()),
                "readXML" => Ok(r.read_xml()),
                "readTypedObject" => r.read_typed_object().map_err(conv),
                other => return Err(format!("unknown AMFReader method {other}")),
            },
            Obj::Avc(a) => match name {
                "readData" => {
                    a.read_data();
                    Ok(Value::Null)
                }
                "skipBits" => {
                    a.skip_bits(int(0));
                    Ok(Value::Null)
                }
                "getBit" => Ok(Value::Int(a.get_bit())),
                "getBits" => Ok(Value::Int(a.get_bits(int(0)))),
                "expGolombUe" => Ok(Value::Int(a.exp_golomb_ue())),
                "expGolombSe" => Ok(Value::Int(a.exp_golomb_se())),
                "getWidth" => Ok(a.width.clone()),
                "getHeight" => Ok(a.height.clone()),
                other => return Err(format!("unknown AVC method {other}")),
            },
        };
        results.push(reply(result));
    }
    let state = match &obj {
        Obj::Stream(st) => st.properties(),
        Obj::Reader(r) => {
            let mut out = wprs_php::PhpArray::new();
            out.insert(
                wprs_php::Key::String(b"stream".to_vec()),
                Value::Array(r.stream.properties()),
            );
            out
        }
        Obj::Avc(a) => a.properties(),
    };
    Ok(json!({"results": results, "state": value_out(&Value::Array(state))}))
}

/// A global PclZip helper function.
fn pclzip_fn(function: &str, input: &Json) -> Result<Json, String> {
    use wprs_media::pclzip as p;
    let args: Vec<Value> = input
        .get("args")
        .and_then(Json::as_array)
        .ok_or("args")?
        .iter()
        .map(value_in)
        .collect::<Result<_, _>>()?;
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let conv = |e: wprs_media::getid3_lib::Thrown| Thrown {
        class: e.class,
        message: e.message,
    };
    let result: Result<Value, Thrown> = match function {
        "PclZipUtilPathReduction" => p::path_reduction(&arg(0)).map_err(conv),
        "PclZipUtilPathInclusion" => p::path_inclusion(&arg(0), &arg(1)).map_err(conv),
        "PclZipUtilTranslateWinPath" => Ok(p::translate_win_path(&arg(0))),
        "PclZipUtilOptionText" => p::option_text(&arg(0)).map_err(conv),
        other => return Err(format!("unknown PclZip function {other}")),
    };
    Ok(reply(result))
}

/// A PclZip object: every op is a method call; each reports its result and its
/// arguments afterwards (the by-reference ones change).
fn pclzip_program(spec: &Json) -> Result<Json, String> {
    use wprs_media::pclzip::PclZip;
    let ctor: Vec<Value> = match spec.get("ctor").and_then(Json::as_array) {
        Some(list) => list.iter().map(value_in).collect::<Result<_, _>>()?,
        None => vec![Value::String(Vec::new())],
    };
    let mut zip = PclZip::new(&ctor.first().cloned().unwrap_or(Value::Null));
    if let Some(limit) = spec.get("memory_limit") {
        zip.memory_limit = value_in(limit)?.to_string_bytes();
    }
    let conv = |e: wprs_media::getid3_lib::Thrown| Thrown {
        class: e.class,
        message: e.message,
    };
    let mut results = Vec::new();
    for op in spec.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let name = op.get("m").and_then(Json::as_str).ok_or("m")?;
        let mut args: Vec<Value> = match op.get("a").and_then(Json::as_array) {
            Some(list) => list.iter().map(value_in).collect::<Result<_, _>>()?,
            None => Vec::new(),
        };
        let arg = |args: &[Value], i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        let result: Result<Value, Thrown> = match name {
            "errorCode" => Ok(zip.error_code()),
            "errorName" => Ok(zip.error_name(&arg(&args, 0))),
            "errorInfo" => Ok(zip.error_info(&arg(&args, 0))),
            "privErrorLog" => {
                let code = args.first().cloned().unwrap_or(Value::Int(0));
                let string = args.get(1).cloned().unwrap_or(Value::String(Vec::new()));
                zip.error_log(&code, &string);
                Ok(Value::Null)
            }
            "privErrorReset" => {
                zip.error_reset();
                Ok(Value::Null)
            }
            "PclZip" | "__construct" => {
                zip.construct(&arg(&args, 0));
                Ok(Value::Null)
            }
            "privConvertHeader2FileInfo" => zip
                .convert_header2file_info(&arg(&args, 0), &arg(&args, 1))
                .map(|info| {
                    if args.len() < 2 {
                        args.resize(2, Value::Null);
                    }
                    args[1] = info;
                    Value::Int(1)
                })
                .map_err(conv),
            "privOptionDefaultThreshold" => {
                if args.is_empty() {
                    args.push(Value::Null);
                }
                args[0] = zip.option_default_threshold(&args[0]);
                Ok(Value::Int(1))
            }
            "privCalculateStoredFilename" => zip
                .calculate_stored_filename(&arg(&args, 0), &arg(&args, 1))
                .map(|descr| {
                    args[0] = descr;
                    Value::Int(1)
                })
                .map_err(conv),
            other => return Err(format!("unknown PclZip method {other}")),
        };
        let mut after = wprs_php::PhpArray::new();
        for (i, v) in args.iter().enumerate() {
            after.insert(wprs_php::Key::Int(i as i64), v.clone());
        }
        results.push(json!({"result": reply(result), "args": value_out(&Value::Array(after))}));
    }
    let mut state = zip.properties();
    state.insert(
        wprs_php::Key::String(b"::memory_limit".to_vec()),
        Value::String(zip.memory_limit.clone()),
    );
    Ok(json!({"results": results, "state": value_out(&Value::Array(state))}))
}

/// The pure static helpers of the getID3 modules.
fn getid3_module(name: &str, args: &[Value]) -> Result<Json, String> {
    use wprs_media::getid3_modules as m;
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let or = |i: usize, default: Value| args.get(i).cloned().unwrap_or(default);
    let conv = |e: wprs_media::getid3_lib::Thrown| Thrown {
        class: e.class,
        message: e.message,
    };
    let result: Result<Value, Thrown> = match name {
        "getid3_ac3::sampleRateCodeLookup" => m::ac3_sample_rate_code_lookup(&arg(0)),
        "getid3_ac3::sampleRateCodeLookup2" => m::ac3_sample_rate_code_lookup2(&arg(0)),
        "getid3_ac3::serviceTypeLookup" => m::ac3_service_type_lookup(&arg(0), &arg(1)),
        "getid3_ac3::audioCodingModeLookup" => m::ac3_audio_coding_mode_lookup(&arg(0)),
        "getid3_ac3::centerMixLevelLookup" => m::ac3_center_mix_level_lookup(&arg(0)),
        "getid3_ac3::surroundMixLevelLookup" => m::ac3_surround_mix_level_lookup(&arg(0)),
        "getid3_ac3::dolbySurroundModeLookup" => m::ac3_dolby_surround_mode_lookup(&arg(0)),
        "getid3_ac3::channelsEnabledLookup" => m::ac3_channels_enabled_lookup(&arg(0), &arg(1)),
        "getid3_ac3::heavyCompression" => m::ac3_heavy_compression(&arg(0)),
        "getid3_ac3::roomTypeLookup" => m::ac3_room_type_lookup(&arg(0)),
        "getid3_ac3::frameSizeLookup" => m::ac3_frame_size_lookup(&arg(0), &arg(1)),
        "getid3_ac3::bitrateLookup" => m::ac3_bitrate_lookup(&arg(0)),
        "getid3_ac3::blocksPerSyncFrame" => m::ac3_blocks_per_sync_frame(&arg(0)),
        "getid3_dts::bitrateLookup" => m::dts_bitrate_lookup(&arg(0)),
        "getid3_dts::sampleRateLookup" => m::dts_sample_rate_lookup(&arg(0)),
        "getid3_dts::bitPerSampleLookup" => m::dts_bit_per_sample_lookup(&arg(0)),
        "getid3_dts::numChannelsLookup" => Ok(m::dts_num_channels_lookup(&arg(0))),
        "getid3_dts::channelArrangementLookup" => m::dts_channel_arrangement_lookup(&arg(0)),
        "getid3_dts::dialogNormalization" => m::dts_dialog_normalization(&arg(0), &arg(1)),
        "getid3_flac::metaBlockTypeLookup" => m::flac_meta_block_type_lookup(&arg(0)),
        "getid3_flac::applicationIDLookup" => m::flac_application_id_lookup(&arg(0)),
        "getid3_flac::pictureTypeLookup" => m::flac_picture_type_lookup(&arg(0)),
        "getid3_ogg::SpeexBandModeLookup" => m::ogg_speex_band_mode_lookup(&arg(0)),
        "getid3_ogg::OggPageSegmentLength" => {
            m::ogg_page_segment_length(&arg(0), &or(1, Value::Int(1)))
        }
        "getid3_ogg::get_quality_from_nominal_bitrate" => {
            m::ogg_get_quality_from_nominal_bitrate(&arg(0))
        }
        "getid3_ogg::TheoraColorSpace" => m::ogg_theora_color_space(&arg(0)),
        "getid3_ogg::TheoraPixelFormat" => m::ogg_theora_pixel_format(&arg(0)),
        "getid3_flv::audioFormatLookup" => m::flv_audio_format_lookup(&arg(0)),
        "getid3_flv::audioRateLookup" => m::flv_audio_rate_lookup(&arg(0)),
        "getid3_flv::audioBitDepthLookup" => m::flv_audio_bit_depth_lookup(&arg(0)),
        "getid3_flv::videoCodecLookup" => m::flv_video_codec_lookup(&arg(0)),
        "getid3_id3v2::LanguageLookup" => {
            m::id3v2_language_lookup(&arg(0), &or(1, Value::Bool(false)))
        }
        "getid3_id3v2::ETCOEventLookup" => m::id3v2_etco_event_lookup(&arg(0)),
        "getid3_id3v2::SYTLContentTypeLookup" => m::id3v2_sytl_content_type_lookup(&arg(0)),
        "getid3_id3v2::APICPictureTypeLookup" => {
            m::id3v2_apic_picture_type_lookup(&arg(0), &or(1, Value::Bool(false)))
        }
        "getid3_id3v2::COMRReceivedAsLookup" => m::id3v2_comr_received_as_lookup(&arg(0)),
        "getid3_id3v2::RVA2ChannelTypeLookup" => m::id3v2_rva2_channel_type_lookup(&arg(0)),
        "getid3_id3v2::FrameNameLongLookup" => m::id3v2_frame_name_long_lookup(&arg(0)),
        "getid3_id3v2::FrameNameShortLookup" => m::id3v2_frame_name_short_lookup(&arg(0)),
        "getid3_id3v2::TextEncodingTerminatorLookup" => {
            m::id3v2_text_encoding_terminator_lookup(&arg(0))
        }
        "getid3_id3v2::TextEncodingNameLookup" => m::id3v2_text_encoding_name_lookup(&arg(0)),
        "getid3_id3v2::RemoveStringTerminator" => {
            m::id3v2_remove_string_terminator(&arg(0), &arg(1))
        }
        "getid3_id3v2::MakeUTF16emptyStringEmpty" => {
            Ok(m::id3v2_make_utf16_empty_string_empty(&arg(0)))
        }
        "getid3_id3v2::IsValidID3v2FrameName" => m::id3v2_is_valid_frame_name(&arg(0), &arg(1)),
        "getid3_id3v2::IsANumber" => m::id3v2_is_a_number(
            &arg(0),
            &or(1, Value::Bool(false)),
            &or(2, Value::Bool(false)),
        ),
        "getid3_id3v2::IsValidDateStampString" => m::id3v2_is_valid_date_stamp_string(&arg(0)),
        "getid3_id3v2::ID3v2HeaderLength" => Ok(m::id3v2_header_length(&arg(0))),
        "getid3_id3v2::ID3v22iTunesBrokenFrameName" => m::id3v2_itunes_broken_frame_name(&arg(0)),
        "getid3_mp3::MPEGaudioVersionArray" => Ok(m::mp3_version_array()),
        "getid3_mp3::MPEGaudioLayerArray" => Ok(m::mp3_layer_array()),
        "getid3_mp3::MPEGaudioBitrateArray" => Ok(m::mp3_bitrate_array()),
        "getid3_mp3::MPEGaudioFrequencyArray" => Ok(m::mp3_frequency_array()),
        "getid3_mp3::MPEGaudioChannelModeArray" => Ok(m::mp3_channel_mode_array()),
        "getid3_mp3::MPEGaudioModeExtensionArray" => Ok(m::mp3_mode_extension_array()),
        "getid3_mp3::MPEGaudioEmphasisArray" => Ok(m::mp3_emphasis_array()),
        "getid3_mp3::MPEGaudioHeaderBytesValid" => {
            m::mp3_header_bytes_valid(&arg(0), &or(1, Value::Bool(false)))
        }
        "getid3_mp3::MPEGaudioHeaderValid" => m::mp3_header_valid(
            &arg(0),
            &or(1, Value::Bool(false)),
            &or(2, Value::Bool(false)),
        ),
        "getid3_mp3::MPEGaudioHeaderDecode" => m::mp3_header_decode(&arg(0)),
        "getid3_mp3::MPEGaudioFrameLength" => {
            m::mp3_frame_length(&arg(0), &arg(1), &arg(2), &arg(3), &arg(4))
        }
        "getid3_mp3::ClosestStandardMP3Bitrate" => m::mp3_closest_standard_bitrate(&arg(0)),
        "getid3_mp3::XingVBRidOffset" => m::mp3_xing_vbr_id_offset(&arg(0), &arg(1)),
        "getid3_mp3::LAMEvbrMethodLookup" => m::mp3_lame_vbr_method_lookup(&arg(0)),
        "getid3_mp3::LAMEmiscStereoModeLookup" => m::mp3_lame_misc_stereo_mode_lookup(&arg(0)),
        "getid3_mp3::LAMEmiscSourceSampleFrequencyLookup" => {
            m::mp3_lame_misc_source_sample_frequency_lookup(&arg(0))
        }
        "getid3_mp3::LAMEsurroundInfoLookup" => m::mp3_lame_surround_info_lookup(&arg(0)),
        "getid3_mp3::LAMEpresetUsedLookup" => m::mp3_lame_preset_used_lookup(&arg(0)),
        "getid3_matroska::TargetTypeValue" => m::mkv_target_type_value(&arg(0)),
        "getid3_matroska::BlockLacingType" => m::mkv_block_lacing_type(&arg(0)),
        "getid3_matroska::CodecIDtoCommonName" => m::mkv_codec_id_to_common_name(&arg(0)),
        "getid3_matroska::displayUnit" => m::mkv_display_unit(&arg(0)),
        "getid3_riff::waveSNDMtagLookup" => m::riff_wave_sndm_tag_lookup(&arg(0)),
        "getid3_riff::wFormatTagLookup" => m::riff_wformat_tag_lookup(&arg(0)),
        "getid3_riff::fourccLookup" => m::riff_fourcc_lookup(&arg(0)),
        "getid3_asf::codecListObjectTypeLookup" => m::asf_codec_list_object_type_lookup(&arg(0)),
        "getid3_asf::KnownGUIDs" => Ok(m::asf_known_guids()),
        "getid3_asf::GUIDname" => Ok(m::asf_guid_name(&arg(0))),
        "getid3_asf::ASFIndexObjectIndexTypeLookup" => {
            m::asf_index_object_index_type_lookup(&arg(0))
        }
        "getid3_asf::GUIDtoBytestring" => m::asf_guid_to_bytestring(&arg(0)),
        "getid3_asf::BytestringToGUID" => m::asf_bytestring_to_guid(&arg(0)),
        "getid3_asf::FILETIMEtoUNIXtime" => {
            m::asf_filetime_to_unix_time(&arg(0), &or(1, Value::Bool(true)))
        }
        "getid3_asf::WMpictureTypeLookup" => m::asf_wm_picture_type_lookup(&arg(0)),
        "getid3_asf::metadataLibraryObjectDataTypeLookup" => {
            m::asf_metadata_library_object_data_type_lookup(&arg(0))
        }
        "getid3_asf::TrimTerm" => m::asf_trim_term(&arg(0)),
        "getid3_riff::parseWAVEFORMATex" => m::riff_parse_waveformatex(&arg(0)),
        "getid3_riff::ParseBITMAPINFOHEADER" => {
            m::riff_parse_bitmapinfoheader(&arg(0), &or(1, Value::Bool(true)))
        }
        "getid3_riff::ParseDIVXTAG" => m::riff_parse_divxtag(&arg(0), &or(1, Value::Bool(false))),
        "getID3::GetFileFormatArray" => Ok(m::getid3_get_file_format_array()),
        "getID3::GetFileFormat" => {
            m::getid3_get_file_format(&arg(0), &or(1, Value::String(Vec::new())))
        }
        "getid3_id3v2::LookupExtendedHeaderRestrictionsTagSizeLimits" => {
            m::id3v2_lookup_ext_header_tag_size_limits(&arg(0))
        }
        "getid3_id3v2::LookupExtendedHeaderRestrictionsTextEncodings" => {
            m::id3v2_lookup_ext_header_text_encodings(&arg(0))
        }
        "getid3_id3v2::LookupExtendedHeaderRestrictionsTextFieldSize" => {
            m::id3v2_lookup_ext_header_text_field_size(&arg(0))
        }
        "getid3_id3v2::LookupExtendedHeaderRestrictionsImageEncoding" => {
            m::id3v2_lookup_ext_header_image_encoding(&arg(0))
        }
        "getid3_id3v2::LookupExtendedHeaderRestrictionsImageSizeSize" => {
            m::id3v2_lookup_ext_header_image_size_size(&arg(0))
        }
        "getid3_id3v2::LookupCurrencyUnits" => m::id3v2_lookup_currency_units(&arg(0)),
        "getid3_id3v2::LookupCurrencyCountry" => m::id3v2_lookup_currency_country(&arg(0)),
        "getid3_flac::parseSTREAMINFOdata" => m::flac_parse_streaminfo_data(&arg(0)),
        "getid3_quicktime::QuicktimeLanguageLookup" => m::quicktime_language_lookup(&arg(0)),
        "getid3_quicktime::QuicktimeVideoCodecLookup" => m::quicktime_video_codec_lookup(&arg(0)),
        "getid3_quicktime::QuicktimeAudioCodecLookup" => m::quicktime_audio_codec_lookup(&arg(0)),
        "getid3_quicktime::QuicktimeDCOMLookup" => m::quicktime_dcom_lookup(&arg(0)),
        "getid3_quicktime::QuicktimeColorNameLookup" => m::quicktime_color_name_lookup(&arg(0)),
        "getid3_quicktime::QuicktimeSTIKLookup" => m::quicktime_stik_lookup(&arg(0)),
        "getid3_quicktime::QuicktimeIODSaudioProfileName" => {
            m::quicktime_iods_audio_profile_name(&arg(0))
        }
        "getid3_quicktime::QuicktimeIODSvideoProfileName" => {
            m::quicktime_iods_video_profile_name(&arg(0))
        }
        "getid3_quicktime::QuicktimeContentRatingLookup" => {
            m::quicktime_content_rating_lookup(&arg(0))
        }
        "getid3_quicktime::QuicktimeStoreAccountTypeLookup" => {
            m::quicktime_store_account_type_lookup(&arg(0))
        }
        "getid3_quicktime::QuicktimeStoreFrontCodeLookup" => {
            m::quicktime_store_front_code_lookup(&arg(0))
        }
        "getid3_id3v1::cutfield" => m::id3v1_cutfield(&arg(0)).map(Value::String),
        "getid3_id3v1::ArrayOfGenres" => Ok(m::id3v1_array_of_genres(&or(0, Value::Bool(false)))),
        "getid3_id3v1::LookupGenreName" => {
            m::id3v1_lookup_genre_name(&arg(0), &or(1, Value::Bool(true)))
        }
        "getid3_id3v1::LookupGenreID" => {
            m::id3v1_lookup_genre_id(&arg(0), &or(1, Value::Bool(false)))
        }
        "getid3_id3v1::StandardiseID3v1GenreName" => m::id3v1_standardise_genre_name(&arg(0)),
        "getid3_id3v1::GenerateID3v1Tag" => m::id3v1_generate_tag(
            &arg(0),
            &arg(1),
            &arg(2),
            &arg(3),
            &arg(4),
            &arg(5),
            &or(6, Value::String(Vec::new())),
        )
        .map(Value::String),
        other => return Err(format!("unknown getID3 module vector {other}")),
    }
    .map_err(conv);
    Ok(reply(result))
}

/// `getid3_lib` helpers.
fn getid3(name: &str, args: &[Value]) -> Result<Json, String> {
    use wprs_media::getid3_lib as g;
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let or = |i: usize, default: Value| args.get(i).cloned().unwrap_or(default);
    let no = Value::Bool(false);
    let value = |r: Result<Value, g::Thrown>| {
        r.map_err(|e| Thrown {
            class: e.class,
            message: e.message,
        })
    };
    let bytes = |r: Result<Vec<u8>, g::Thrown>| value(r.map(Value::String));
    let result = match name.trim_start_matches("getid3_lib::") {
        "BigEndian2Int" => value(g::big_endian2int(
            &arg(0),
            &or(1, no.clone()),
            &or(2, no.clone()),
        )),
        "LittleEndian2Int" => value(g::little_endian2int(&arg(0), &or(1, no.clone()))),
        "BigEndian2String" => bytes(g::big_endian2string(
            &arg(0),
            &or(1, Value::Int(1)),
            &or(2, no.clone()),
            &or(3, no.clone()),
        )),
        "LittleEndian2String" => bytes(g::little_endian2string(
            &arg(0),
            &or(1, Value::Int(1)),
            &or(2, no.clone()),
        )),
        "CastAsInt" => Ok(g::cast_as_int(&arg(0))),
        "trunc" => Ok(g::trunc(&arg(0))),
        "intValueSupported" => Ok(Value::Bool(g::int_value_supported(&arg(0)))),
        "iconv_fallback_int_utf8" => Ok(Value::String(g::iconv_fallback_int_utf8(&arg(0)))),
        "iconv_fallback_iso88591_utf8" => {
            bytes(g::iconv_fallback_iso88591_utf8(&arg(0), &or(1, no)))
        }
        "iconv_fallback_iso88591_utf16be" => {
            bytes(g::iconv_fallback_iso88591_utf16be(&arg(0), &or(1, no)))
        }
        "iconv_fallback_iso88591_utf16le" => {
            bytes(g::iconv_fallback_iso88591_utf16le(&arg(0), &or(1, no)))
        }
        "iconv_fallback_iso88591_utf16" => bytes(g::iconv_fallback_iso88591_utf16(&arg(0))),
        "iconv_fallback_utf8_iso88591" => bytes(g::iconv_fallback_utf8_iso88591(&arg(0))),
        "iconv_fallback_utf8_utf16be" => bytes(g::iconv_fallback_utf8_utf16be(&arg(0), &or(1, no))),
        "iconv_fallback_utf8_utf16le" => bytes(g::iconv_fallback_utf8_utf16le(&arg(0), &or(1, no))),
        "iconv_fallback_utf8_utf16" => bytes(g::iconv_fallback_utf8_utf16(&arg(0))),
        "iconv_fallback_utf16be_utf8" => bytes(g::iconv_fallback_utf16be_utf8(&arg(0))),
        "iconv_fallback_utf16le_utf8" => bytes(g::iconv_fallback_utf16le_utf8(&arg(0))),
        "iconv_fallback_utf16be_iso88591" => bytes(g::iconv_fallback_utf16be_iso88591(&arg(0))),
        "iconv_fallback_utf16le_iso88591" => bytes(g::iconv_fallback_utf16le_iso88591(&arg(0))),
        "iconv_fallback_utf16_iso88591" => value(g::iconv_fallback_utf16_iso88591(&arg(0))),
        "iconv_fallback_utf16_utf8" => value(g::iconv_fallback_utf16_utf8(&arg(0))),
        "Bin2Dec" => value(g::bin2dec(&arg(0), &or(1, no.clone()))),
        "Dec2Bin" => Ok(Value::String(g::dec2bin(&arg(0)))),
        "Bin2String" => bytes(g::bin2string(&arg(0))),
        "BigEndian2Bin" => bytes(g::big_endian2bin(&arg(0))),
        "LittleEndian2Bin" => bytes(g::little_endian2bin(&arg(0))),
        "SafeDiv" => value(g::safe_div(&arg(0), &arg(1), &or(2, Value::Int(0)))),
        "DecimalizeFraction" => value(g::decimalize_fraction(&arg(0))),
        "DecimalBinary2Float" => value(g::decimal_binary2float(&arg(0))),
        "FixedPoint8_8" => value(g::fixed_point8_8(&arg(0))),
        "FixedPoint16_16" => value(g::fixed_point16_16(&arg(0))),
        "FixedPoint2_30" => value(g::fixed_point2_30(&arg(0))),
        "DateMac2Unix" => value(g::date_mac2unix(&arg(0))),
        "PlaytimeString" => bytes(g::playtime_string(&arg(0))),
        "RGADnameLookup" => bytes(g::rgad_name_lookup(&arg(0))),
        "RGADoriginatorLookup" => bytes(g::rgad_originator_lookup(&arg(0))),
        "RGADadjustmentLookup" => Ok(g::rgad_adjustment_lookup(&arg(0), &arg(1))),
        "RGADgainString" => bytes(g::rgad_gain_string(&arg(0), &arg(1), &arg(2))),
        "RGADamplitude2dB" => value(g::rgad_amplitude2db(&arg(0))),
        "trimNullByte" => bytes(g::trim_null_byte(&arg(0))),
        "ImageExtFromMime" => Ok(g::image_ext_from_mime(&arg(0))),
        "BigEndian2Float" => value(g::big_endian2float(&arg(0))),
        "LittleEndian2Float" => value(g::little_endian2float(&arg(0))),
        "array_max" => Ok(g::array_max(&arg(0), &or(1, no.clone()))),
        "array_min" => Ok(g::array_min(&arg(0), &or(1, no.clone()))),
        "array_merge_clobber" => Ok(g::array_merge_clobber(&arg(0), &arg(1))),
        "array_merge_noclobber" => Ok(g::array_merge_noclobber(&arg(0), &arg(1))),
        "flipped_array_merge_noclobber" => Ok(g::flipped_array_merge_noclobber(&arg(0), &arg(1))),
        "CreateDeepArray" => value(g::create_deep_array(&arg(0), &arg(1), &arg(2))),
        "fileextension" => bytes(g::fileextension(&arg(0), &or(1, Value::Int(1)))),
        "mb_basename" => bytes(g::mb_basename(&arg(0), &or(1, Value::String(Vec::new())))),
        "PrintHexBytes" => bytes(g::print_hex_bytes(
            &arg(0),
            &or(1, Value::Bool(true)),
            &or(2, Value::Bool(true)),
            &or(3, Value::String(b"UTF-8".to_vec())),
        )),
        "MultiByteCharString2HTML" => bytes(g::multi_byte_char_string2html(
            &arg(0),
            &or(1, Value::String(b"ISO-8859-1".to_vec())),
        )),
        "recursiveMultiByteCharString2HTML" => value(g::recursive_multi_byte_char_string2html(
            &arg(0),
            &or(1, Value::String(b"ISO-8859-1".to_vec())),
        )),
        "Float2BinaryDecimal" => Ok(Value::String(g::float2binary_decimal(&arg(0)))),
        "NormalizeBinaryPoint" => value(g::normalize_binary_point(
            &arg(0).to_string_bytes(),
            or(1, Value::Int(52)).to_int(),
        )),
        "Float2String" => value(g::float2string(&arg(0), &arg(1))),
        other => return Err(format!("unknown getid3_lib vector {other}")),
    };
    Ok(reply(result))
}

/// An argument of a SimplePie IRI program: `{"iri": "..."}` is an IRI object.
fn sp_iri_arg(v: &Json) -> Result<Value, String> {
    if let Some(text) = v.get("iri").and_then(Json::as_str) {
        let iri = SpIri::new(&Value::String(text.as_bytes().to_vec())).map_err(|e| e.message)?;
        let Value::Array(properties) = iri.properties() else {
            return Err("properties".into());
        };
        return Ok(Value::Object {
            class: "SimplePie\\IRI".to_owned(),
            properties,
        });
    }
    value_in(v)
}

/// One SimplePie IRI program: constructor, then each op, then the properties.
fn sp_iri_program(input: &Json) -> Result<Json, String> {
    let ctor = value_in(input.get("ctor").ok_or("ctor")?)?;
    let mut iri = match SpIri::new(&ctor) {
        Ok(iri) => iri,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let reply_props = |ret: Value, iri: &SpIri| {
        let mut out = PhpArray::new();
        out.insert(Key::from_bytes(b"ret".to_vec()), ret);
        out.insert(Key::from_bytes(b"props".to_vec()), iri.properties());
        Value::Array(out)
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(sp_iri_arg).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let result: Result<Value, Thrown> = match name {
            "get" => Ok(iri.magic_get(&arg(0).to_string_bytes())),
            "set" => iri
                .magic_set(&arg(0).to_string_bytes(), &arg(1))
                .map(|()| iri.properties()),
            "isset" => Ok(Value::Bool(iri.magic_isset(&arg(0).to_string_bytes()))),
            "unset" => iri
                .magic_unset(&arg(0).to_string_bytes())
                .map(|()| iri.properties()),
            "tostring" => Ok(Value::String(iri.to_string_value())),
            "valid" => Ok(Value::Bool(iri.is_valid())),
            "pct" => {
                let mut m = PhpArray::new();
                m.insert(Key::Int(0), arg(0));
                Ok(Value::String(
                    wprs_http_client::requests::iri::remove_iunreserved_percent_encoded(
                        &arg(0).to_string_bytes(),
                    ),
                ))
            }
            "absolutize" => SpIri::absolutize(&arg(0), &arg(1)).map(|r| match r {
                None => Value::Bool(false),
                Some(target) => {
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"props".to_vec()), target.properties());
                    out.insert(
                        Key::from_bytes(b"iri".to_vec()),
                        target.get_iri().map_or(Value::Bool(false), Value::String),
                    );
                    Value::Array(out)
                }
            }),
            "call" => {
                let method = op.get(1).and_then(Json::as_str).unwrap_or("");
                let a = &a[1..];
                let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
                let text = |param: &str, v: Value| {
                    wprs_http_client::simplepie::misc::string_param(method, 1, param, &v).map_err(
                        |mut e| {
                            e.message =
                                e.message
                                    .replacen("SimplePie\\Misc::", "SimplePie\\IRI::", 1);
                            e
                        },
                    )
                };
                let nullable = |param: &str| match arg(0) {
                    Value::Null => Ok(None),
                    v => text(param, v).map(Some),
                };
                match method {
                    "get_authority" => Ok(iri.get_authority().map_or(Value::Null, Value::String)),
                    "get_iauthority" => Ok(iri.get_iauthority().map_or(Value::Null, Value::String)),
                    "get_iri" => Ok(iri.get_iri().map_or(Value::Bool(false), Value::String)),
                    "get_uri" => Ok(Value::String(iri.get_uri())),
                    "scheme_normalization" => {
                        iri.scheme_normalization();
                        Ok(reply_props(Value::Null, &iri))
                    }
                    "parse_iri" => text("iri", arg(0)).map(|s| {
                        SpIri::parse_iri_array(&s).map_or(Value::Bool(false), Value::Array)
                    }),
                    "remove_dot_segments" => text("input", arg(0)).map(|s| {
                        Value::String(wprs_http_client::requests::iri::remove_dot_segments(&s))
                    }),
                    "replace_invalid_with_pct_encoding" => {
                        match (text("string", arg(0)), text("extra_chars", arg(1))) {
                            (Ok(s), Ok(e)) => Ok(Value::String(
                                wprs_http_client::requests::iri::replace_invalid_with_pct_encoding(
                                    &s,
                                    &e,
                                    arg(2).to_bool(),
                                ),
                            )),
                            (Err(e), _) | (_, Err(e)) => Err(e),
                        }
                    }
                    "to_uri" => text("string", arg(0)).map(|s| Value::String(SpIri::to_uri(&s))),
                    "set_iri" => nullable("iri").map(|v| {
                        let r = iri.set_iri(v.as_deref(), false);
                        reply_props(Value::Bool(r), &iri)
                    }),
                    "set_scheme" => nullable("scheme").map(|v| {
                        let r = iri.set_scheme(v.as_deref());
                        reply_props(Value::Bool(r), &iri)
                    }),
                    "set_authority" => nullable("authority").and_then(|v| {
                        iri.set_authority(v.as_deref(), false)
                            .map(|r| reply_props(Value::Bool(r), &iri))
                    }),
                    "set_userinfo" => nullable("iuserinfo").map(|v| {
                        let r = iri.set_userinfo(v.as_deref());
                        reply_props(Value::Bool(r), &iri)
                    }),
                    "set_host" => nullable("ihost").and_then(|v| {
                        iri.set_host(v.as_deref())
                            .map(|r| reply_props(Value::Bool(r), &iri))
                    }),
                    "set_port" => {
                        let v = match arg(0) {
                            Value::Null => None,
                            other => Some(wprs_http_client::requests::string_of(&other)),
                        };
                        let r = iri.set_port(v.as_deref());
                        Ok(reply_props(Value::Bool(r), &iri))
                    }
                    "set_path" => nullable("ipath").map(|v| {
                        let r = iri.set_path(v.as_deref());
                        reply_props(Value::Bool(r), &iri)
                    }),
                    "set_query" => nullable("iquery").map(|v| {
                        let r = iri.set_query(v.as_deref());
                        reply_props(Value::Bool(r), &iri)
                    }),
                    "set_fragment" => nullable("ifragment").map(|v| {
                        let r = iri.set_fragment(v.as_deref());
                        reply_props(Value::Bool(r), &iri)
                    }),
                    other => return Err(format!("unknown call {other}")),
                }
            }
            other => return Err(format!("unknown op {other}")),
        };
        results.push(reply(result));
    }
    Ok(json!({"results": results, "all": value_out(&iri.properties())}))
}

/// A weakly typed `string` parameter of a user function (null is a TypeError there).
fn user_string(
    function: &str,
    position: usize,
    name: &str,
    value: &Value,
) -> Result<Vec<u8>, Thrown> {
    match value {
        Value::Null | Value::Array(_) | Value::Object { .. } => Err(Thrown {
            class: "TypeError",
            message: format!(
                "{function}(): Argument #{position} (${name}) must be of type string, {} given",
                wprs_http_client::requests::zend_type(value)
            ),
        }),
        other => Ok(other.to_string_bytes()),
    }
}

/// A weakly typed `bool` parameter of a user function.
fn user_bool(function: &str, position: usize, name: &str, value: &Value) -> Result<bool, Thrown> {
    match value {
        Value::Null | Value::Array(_) | Value::Object { .. } => Err(Thrown {
            class: "TypeError",
            message: format!(
                "{function}(): Argument #{position} (${name}) must be of type bool, {} given",
                wprs_http_client::requests::zend_type(value)
            ),
        }),
        other => Ok(other.to_bool()),
    }
}

/// An `int` parameter of a user function (weak mode), for the values the corpora use.
fn user_int(function: &str, position: usize, name: &str, value: &Value) -> Result<i64, Thrown> {
    match value {
        Value::Int(i) => Ok(*i),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Float(f) if f.is_finite() && f.abs() < 9.0e18 => Ok(f.trunc() as i64),
        Value::String(_) => match value.numeric_value() {
            Some(Value::Int(i)) => Ok(i),
            Some(Value::Float(f)) if f.is_finite() && f.abs() < 9.0e18 => Ok(f.trunc() as i64),
            _ => Err(user_int_error(function, position, name, value)),
        },
        _ => Err(user_int_error(function, position, name, value)),
    }
}

fn user_int_error(function: &str, position: usize, name: &str, value: &Value) -> Thrown {
    Thrown {
        class: "TypeError",
        message: format!(
            "{function}(): Argument #{position} (${name}) must be of type int, {} given",
            wprs_http_client::requests::zend_type(value)
        ),
    }
}

fn spobj_text(value: &Json, field: &str) -> Result<Vec<u8>, String> {
    Ok(value_in(value.get(field).ok_or(field.to_owned())?)?.to_string_bytes())
}

/// An IXR object graph as the golden's `wprs_ixr_dump()` writes it.
fn ixr_dump(v: &Value) -> Json {
    let array_json = |a: &PhpArray| {
        let entries: Vec<Json> = a
            .iter()
            .map(|(k, v)| {
                let key = match k {
                    Key::Int(i) => json!(i),
                    Key::String(s) => json!({"hex": crate::comment_api_vectors::hex_out(s)}),
                };
                json!([key, ixr_dump(v)])
            })
            .collect();
        json!({ "array": entries })
    };
    match v {
        Value::Object { class, properties }
            if [
                "IXR_Value",
                "IXR_Date",
                "IXR_Base64",
                "IXR_Error",
                "IXR_Request",
            ]
            .contains(&class.as_str()) =>
        {
            json!({"ixr": class, "props": array_json(properties)})
        }
        Value::Object { class, properties } => {
            json!({"object": class, "vars": array_json(properties)})
        }
        Value::Array(a) => array_json(a),
        other => value_out(other),
    }
}

/// One program over a SimplePie parser object: constructor, property presets, then each op.
fn spobj_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::simplepie::{gzdecode, http_parser, sniffer, xml_declaration};
    let kind = input.get("spobj").and_then(Json::as_str).ok_or("spobj")?;
    let ops: Vec<Vec<Value>> = input
        .get("ops")
        .and_then(Json::as_array)
        .ok_or("ops")?
        .iter()
        .map(|op| {
            op.as_array()
                .ok_or_else(|| "op".to_owned())?
                .iter()
                .map(value_in)
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<_, _>>()?;
    let ctor: Vec<Value> = match input.get("ctor").and_then(Json::as_array) {
        Some(items) => items.iter().map(value_in).collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    let preset = |name: &str| input.get("preset").and_then(|p| p.get(name));
    let method_of = |op: &[Value]| String::from_utf8_lossy(&op[0].to_string_bytes()).into_owned();
    let arg_of = |op: &[Value], i: usize| op.get(i + 1).cloned().unwrap_or(Value::Null);
    let thrown_ctor = |e: Thrown| json!({"ctor": [e.class, e.message]});
    match kind {
        "xmldecl" => {
            let class = "SimplePie\\XML\\Declaration\\Parser";
            let data = match user_string(
                &format!("{class}::__construct"),
                1,
                "data",
                ctor.first().unwrap_or(&Value::Null),
            ) {
                Ok(d) => d,
                Err(e) => return Ok(thrown_ctor(e)),
            };
            let mut p = xml_declaration::Parser::new(&data);
            if let Some(v) = preset("position") {
                p.position = value_in(v)?.to_int().max(0) as usize;
            }
            if let Some(v) = preset("state") {
                let value = value_in(v)?;
                let name = match &value {
                    Value::Bool(false) => None,
                    other => Some(other.to_string_bytes()),
                };
                p.state = xml_declaration::State::from_name(name.as_deref())
                    .ok_or("unknown preset state")?;
            }
            let mut results = Vec::new();
            for op in &ops {
                let result: Result<Value, Thrown> = match method_of(op).as_str() {
                    "parse" => Ok(Value::Bool(p.parse())),
                    "has_data" => Ok(Value::Bool(p.has_data())),
                    "skip_whitespace" => Ok(Value::Int(p.skip_whitespace() as i64)),
                    "get_value" => Ok(p.get_value().map_or(Value::Bool(false), Value::String)),
                    "before_version_name" => Ok({
                        p.before_version_name();
                        Value::Null
                    }),
                    "version_name" => Ok({
                        p.version_name();
                        Value::Null
                    }),
                    "version_equals" => Ok({
                        p.version_equals();
                        Value::Null
                    }),
                    "version_value" => Ok({
                        p.version_value();
                        Value::Null
                    }),
                    "encoding_name" => Ok({
                        p.encoding_name();
                        Value::Null
                    }),
                    "encoding_equals" => Ok({
                        p.encoding_equals();
                        Value::Null
                    }),
                    "encoding_value" => Ok({
                        p.encoding_value();
                        Value::Null
                    }),
                    "standalone_name" => Ok({
                        p.standalone_name();
                        Value::Null
                    }),
                    "standalone_equals" => Ok({
                        p.standalone_equals();
                        Value::Null
                    }),
                    "standalone_value" => Ok({
                        p.standalone_value();
                        Value::Null
                    }),
                    other => return Err(format!("unknown xmldecl op {other}")),
                };
                results.push(reply(result));
            }
            Ok(json!({"results": results, "props": value_out(&p.properties())}))
        }
        "httpparser" => {
            let class = "SimplePie\\HTTP\\Parser";
            let data = user_string(
                &format!("{class}::__construct"),
                1,
                "data",
                ctor.first().unwrap_or(&Value::Null),
            );
            let psr7 = match ctor.get(1) {
                Some(v) => user_bool(&format!("{class}::__construct"), 2, "psr7Compatible", v),
                None => Ok(false),
            };
            let (data, psr7) = match (data, psr7) {
                (Ok(d), Ok(p)) => (d, p),
                (Err(e), _) | (_, Err(e)) => return Ok(thrown_ctor(e)),
            };
            let mut p = http_parser::Parser::new(&data, psr7);
            if let Some(v) = preset("position") {
                p.position = value_in(v)?.to_int().max(0) as usize;
            }
            if let Some(v) = preset("state") {
                let value = value_in(v)?;
                let name = match &value {
                    Value::Bool(false) => None,
                    other => Some(other.to_string_bytes()),
                };
                p.state =
                    http_parser::State::from_name(name.as_deref()).ok_or("unknown preset state")?;
            }
            if let Some(v) = preset("name") {
                p.name = value_in(v)?.to_string_bytes();
            }
            if let Some(v) = preset("value") {
                p.value = value_in(v)?.to_string_bytes();
            }
            if let Some(v) = preset("body") {
                p.body = value_in(v)?.to_string_bytes();
            }
            let mut results = Vec::new();
            for op in &ops {
                let result: Result<Value, Thrown> = match method_of(op).as_str() {
                    "parse" => p.parse().map(Value::Bool),
                    "has_data" => Ok(Value::Bool(p.has_data())),
                    "is_linear_whitespace" => Ok(Value::Bool(p.is_linear_whitespace())),
                    "http_version" => {
                        p.http_version();
                        Ok(Value::Null)
                    }
                    "status" => {
                        p.status();
                        Ok(Value::Null)
                    }
                    "reason" => {
                        p.reason();
                        Ok(Value::Null)
                    }
                    "new_line" => {
                        p.new_line();
                        Ok(Value::Null)
                    }
                    "name" => {
                        p.name();
                        Ok(Value::Null)
                    }
                    "linear_whitespace" => {
                        p.linear_whitespace();
                        Ok(Value::Null)
                    }
                    "value" => {
                        p.value();
                        Ok(Value::Null)
                    }
                    "value_char" => {
                        p.value_char();
                        Ok(Value::Null)
                    }
                    "quote" => {
                        p.quote();
                        Ok(Value::Null)
                    }
                    "quote_char" => {
                        p.quote_char();
                        Ok(Value::Null)
                    }
                    "quote_escaped" => {
                        p.quote_escaped();
                        Ok(Value::Null)
                    }
                    "body" => {
                        p.body();
                        Ok(Value::Null)
                    }
                    "chunked" => p.chunked().map(|()| Value::Null),
                    "add_header" | "replace_header" => {
                        let function = format!("{class}::{}", method_of(op));
                        let name = user_string(&function, 1, "name", &arg_of(op, 0));
                        let value = user_string(&function, 2, "value", &arg_of(op, 1));
                        match (name, value) {
                            (Ok(n), Ok(v)) => {
                                if method_of(op) == "add_header" {
                                    p.add_header_for_test(&n, &v);
                                } else {
                                    p.replace_header_for_test(&n, &v);
                                }
                                Ok(Value::Null)
                            }
                            (Err(e), _) | (_, Err(e)) => Err(e),
                        }
                    }
                    other => return Err(format!("unknown httpparser op {other}")),
                };
                results.push(reply(result));
            }
            Ok(json!({"results": results, "props": value_out(&p.properties())}))
        }
        "ixr" if input.get("class").and_then(Json::as_str) == Some("IXR_Message") => {
            use wprs_http_client::ixr_classes as ixr;
            let mut message = ixr::Message::new(&ctor.first().cloned().unwrap_or(Value::Null));
            let mut results = Vec::new();
            for op in &ops {
                let arg = |i: usize| arg_of(op, i);
                let result: Result<Value, Thrown> = match method_of(op).as_str() {
                    "parse" => message.parse().map(Value::Bool),
                    "IXR_Message" => {
                        message.message = arg(0);
                        Ok(Value::Null)
                    }
                    "tag_open" => {
                        message.tag_open(&arg(1).to_string_bytes());
                        Ok(Value::Null)
                    }
                    "cdata" => {
                        message.cdata(&arg(1).to_string_bytes());
                        Ok(Value::Null)
                    }
                    "tag_close" => message
                        .tag_close(&arg(1).to_string_bytes())
                        .map(|()| Value::Null),
                    other => return Err(format!("unknown IXR_Message op {other}")),
                };
                results.push(reply(result));
            }
            let dump = Value::Object {
                class: "IXR_Message".to_owned(),
                properties: match message.properties() {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                },
            };
            Ok(json!({"results": results, "props": ixr_dump(&dump)}))
        }
        "ixr" => {
            use wprs_http_client::ixr_classes as ixr;
            let class = input.get("class").and_then(Json::as_str).ok_or("class")?;
            let build = |ctor: &[Value]| -> Result<Value, Thrown> {
                let arg = |i: usize| ctor.get(i).cloned().unwrap_or(Value::Null);
                match class {
                    "IXR_Value" => ixr::new_value(&arg(0), ctor.get(1)),
                    "IXR_Base64" => Ok(ixr::new_base64(&arg(0))),
                    "IXR_Error" => ixr::new_error(&arg(0), &arg(1)),
                    "IXR_Date" => ixr::new_date(&arg(0)),
                    "IXR_Request" => ixr::new_request(&arg(0), &arg(1)),
                    other => Err(Thrown {
                        class: "Error",
                        message: format!("Class \"{other}\" not found"),
                    }),
                }
            };
            let mut object = match build(&ctor) {
                Ok(o) => o,
                Err(e) => return Ok(thrown_ctor(e)),
            };
            let mut results = Vec::new();
            for op in &ops {
                let method = method_of(op);
                let arg = |i: usize| arg_of(op, i);
                let result: Result<Value, Thrown> = match (class, method.as_str()) {
                    (_, m) if m == class => match build(&op[1..]) {
                        Ok(rebuilt) => {
                            object = rebuilt;
                            Ok(Value::Null)
                        }
                        Err(e) => Err(e),
                    },
                    ("IXR_Value", "calculateType") => Ok(ixr::value_calculate_type(&mut object)),
                    ("IXR_Value", "getXml") => ixr::value_get_xml(&object),
                    ("IXR_Value", "isStruct") => Ok(Value::Bool(ixr::is_struct(&arg(0)))),
                    ("IXR_Base64", "getXml") => ixr::base64_get_xml(&object),
                    ("IXR_Error", "getXml") => ixr::error_get_xml(&object),
                    ("IXR_Date", "parseTimestamp") => {
                        ixr::date_parse_timestamp(&mut object, &arg(0)).map(|()| Value::Null)
                    }
                    ("IXR_Date", "parseIso") => {
                        ixr::date_parse_iso(&mut object, &arg(0)).map(|()| Value::Null)
                    }
                    ("IXR_Date", "getIso") => Ok(Value::String(ixr::date_get_iso(&object))),
                    ("IXR_Date", "getXml") => Ok(ixr::date_get_xml(&object)),
                    ("IXR_Date", "getTimestamp") => ixr::date_get_timestamp(&object),
                    ("IXR_Request", "getLength") => Ok(ixr::request_get_length(&object)),
                    ("IXR_Request", "getXml") => Ok(match &object {
                        Value::Object { properties, .. } => properties
                            .get(&Key::from_bytes(b"xml".to_vec()))
                            .cloned()
                            .unwrap_or(Value::Null),
                        _ => Value::Null,
                    }),
                    (_, other) => return Err(format!("unknown ixr op {other}")),
                };
                results.push(reply(result));
            }
            Ok(json!({"results": results, "props": ixr_dump(&object)}))
        }
        "valueobj" => {
            use wprs_http_client::simplepie::value_classes;
            let class_name = input.get("class").and_then(Json::as_str).ok_or("class")?;
            let class = value_classes::class(class_name).ok_or("unknown value class")?;
            let object = match value_classes::Object::new(class, &ctor) {
                Ok(o) => o,
                Err(e) => return Ok(thrown_ctor(e)),
            };
            let mut results = Vec::new();
            for op in &ops {
                results.push(reply(object.call(&method_of(op), &op[1..])));
            }
            Ok(json!({"results": results, "props": value_out(&Value::Array(object.properties()))}))
        }
        "gzdecode" => {
            let class = "SimplePie\\Gzdecode";
            let data = match user_string(
                &format!("{class}::__construct"),
                1,
                "data",
                ctor.first().unwrap_or(&Value::Null),
            ) {
                Ok(d) => d,
                Err(e) => return Ok(thrown_ctor(e)),
            };
            let mut g = gzdecode::Gzdecode::new(&data);
            let mut results = Vec::new();
            for op in &ops {
                let result: Result<Value, Thrown> = match method_of(op).as_str() {
                    "parse" => g.parse().map(Value::Bool),
                    "set_undefined" => Err(Thrown {
                        class: "SimplePie\\Exception",
                        message: gzdecode::Gzdecode::set_undefined(
                            &arg_of(op, 0).to_string_bytes(),
                        ),
                    }),
                    other => return Err(format!("unknown gzdecode op {other}")),
                };
                results.push(reply(result));
            }
            Ok(json!({"results": results, "props": value_out(&g.properties())}))
        }
        "sniffer" => {
            struct Stub {
                headers: Vec<(Vec<u8>, Vec<u8>)>,
                body: Vec<u8>,
            }
            impl sniffer::Response for Stub {
                fn has_header(&self, name: &str) -> bool {
                    self.headers.iter().any(|(n, _)| n == name.as_bytes())
                }
                fn get_header_line(&self, name: &str) -> Vec<u8> {
                    self.headers
                        .iter()
                        .find(|(n, _)| n == name.as_bytes())
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default()
                }
                fn get_body_content(&self) -> Vec<u8> {
                    self.body.clone()
                }
            }
            if input.get("bad").is_some() {
                return Ok(json!({"ctor": [
                    "InvalidArgumentException",
                    "SimplePie\\Content\\Type\\Sniffer::__construct(): Argument #1 ($file) must be of type SimplePie\\File"
                ]}));
            }
            let mut headers = Vec::new();
            for pair in input
                .get("headers")
                .and_then(Json::as_array)
                .ok_or("headers")?
            {
                let pair = pair.as_array().ok_or("pair")?;
                headers.push((
                    value_in(&pair[0])?.to_string_bytes(),
                    value_in(&pair[1])?.to_string_bytes(),
                ));
            }
            let stub = Stub {
                headers,
                body: spobj_text(input, "body")?,
            };
            let s = sniffer::Sniffer { file: &stub };
            let mut results = Vec::new();
            for op in &ops {
                let found = match method_of(op).as_str() {
                    "get_type" => s.get_type(),
                    "text_or_binary" => s.text_or_binary(),
                    "unknown" => s.unknown(),
                    "image" => s.image(),
                    "feed_or_html" => s.feed_or_html(),
                    other => return Err(format!("unknown sniffer op {other}")),
                };
                results.push(reply(Ok(found.map_or(Value::Bool(false), Value::String))));
            }
            Ok(json!({"results": results, "props": null}))
        }
        other => Err(format!("unknown spobj {other}")),
    }
}

/// One program over a Nyholm PSR-7 Request or Response.
fn psr7_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::psr7_message::{Kind, Message, Stream, UriObject};
    let class = input.get("class").and_then(Json::as_str).ok_or("class")?;
    let ctor: Vec<Value> = match input.get("ctor").and_then(Json::as_array) {
        Some(items) => items.iter().map(value_in).collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    let built = match class {
        "Request" => Message::new_request(&ctor),
        _ => Message::new_response(&ctor),
    };
    let mut message = match built {
        Ok(m) => m,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("method")?.to_owned();
        let mut args: Vec<Value> = Vec::new();
        for raw in &op[1..] {
            args.push(match raw.get("psr_current").and_then(Json::as_str) {
                Some("uri") => message
                    .uri
                    .as_ref()
                    .map(UriObject::to_value)
                    .unwrap_or(Value::Null),
                Some(_) => message.get_body().to_value(),
                None => value_in(raw)?,
            });
        }
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        enum Outcome {
            Plain(Result<Value, Thrown>),
            Changed(Result<Option<Message>, Thrown>),
            Replaced(Result<Message, Thrown>),
            Stream(Stream),
            Uri(Vec<u8>),
        }
        let outcome = match method.as_str() {
            "getProtocolVersion" => {
                Outcome::Plain(Ok(Value::String(message.get_protocol_version())))
            }
            "withProtocolVersion" => Outcome::Changed(message.with_protocol_version(&arg(0))),
            "getHeaders" => Outcome::Plain(Ok(message.get_headers())),
            "hasHeader" => Outcome::Plain(message.has_header(&arg(0)).map(Value::Bool)),
            "getHeader" => Outcome::Plain(message.get_header(&arg(0))),
            "getHeaderLine" => Outcome::Plain(message.get_header_line(&arg(0)).map(Value::String)),
            "withHeader" => Outcome::Replaced(message.with_header(&arg(0), &arg(1))),
            "withAddedHeader" => Outcome::Replaced(message.with_added_header(&arg(0), &arg(1))),
            "withoutHeader" => Outcome::Changed(message.without_header(&arg(0))),
            "getBody" => Outcome::Stream(message.get_body()),
            "withBody" => Outcome::Changed(message.with_body(&arg(0))),
            "setHeaders" => Outcome::Plain(message.set_headers(&arg(0)).map(|()| Value::Null)),
            "validateAndTrimHeader" => Outcome::Plain(
                Message::validate_and_trim_header(&arg(0), &arg(1)).map(|values| {
                    let mut out = PhpArray::new();
                    for (i, v) in values.into_iter().enumerate() {
                        out.insert(Key::Int(i as i64), Value::String(v));
                    }
                    Value::Array(out)
                }),
            ),
            "getRequestTarget" if message.kind == Kind::Request => {
                Outcome::Plain(Ok(Value::String(message.get_request_target())))
            }
            "withRequestTarget" if message.kind == Kind::Request => {
                Outcome::Replaced(message.with_request_target(&arg(0)))
            }
            "getMethod" if message.kind == Kind::Request => {
                Outcome::Plain(Ok(Value::String(message.method.clone())))
            }
            "withMethod" if message.kind == Kind::Request => {
                Outcome::Replaced(message.with_method(&arg(0)))
            }
            "getUri" if message.kind == Kind::Request => Outcome::Uri(
                message
                    .uri
                    .as_ref()
                    .map(|u| u.uri.to_string_value())
                    .unwrap_or_default(),
            ),
            "withUri" if message.kind == Kind::Request => Outcome::Changed(
                message.with_uri(&arg(0), &args.get(1).cloned().unwrap_or(Value::Bool(false))),
            ),
            "updateHostFromUri" if message.kind == Kind::Request => {
                message.update_host_from_uri();
                Outcome::Plain(Ok(Value::Null))
            }
            "getStatusCode" if message.kind == Kind::Response => {
                Outcome::Plain(Ok(message.get_status_code()))
            }
            "getReasonPhrase" if message.kind == Kind::Response => {
                Outcome::Plain(message.get_reason_phrase())
            }
            "withStatus" if message.kind == Kind::Response => {
                Outcome::Replaced(message.with_status(
                    &arg(0),
                    &args.get(1).cloned().unwrap_or(Value::String(Vec::new())),
                ))
            }
            other => return Err(format!("unknown psr7 op {other}")),
        };
        let record = |same: bool, message: &Message| json!({"msg": {"same": same, "dump": value_out(&message.dump())}});
        results.push(match outcome {
            Outcome::Plain(result) => reply(result),
            Outcome::Changed(Ok(changed)) => {
                let same = changed.is_none();
                if let Some(new) = changed {
                    message = new;
                }
                record(same, &message)
            }
            Outcome::Changed(Err(e)) => thrown(&e),
            Outcome::Replaced(Ok(new)) => {
                message = new;
                record(false, &message)
            }
            Outcome::Replaced(Err(e)) => thrown(&e),
            Outcome::Stream(stream) => json!({"stream": value_out(&Value::String(stream.content))}),
            Outcome::Uri(text) => json!({"uri": value_out(&Value::String(text))}),
        });
    }
    Ok(json!({"results": results, "props": value_out(&message.dump())}))
}

/// One program over a Nyholm PSR-7 Uri.
fn uri_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::psr7_uri::{self, Uri};
    let ctor: Vec<Value> = match input.get("ctor").and_then(Json::as_array) {
        Some(items) => items.iter().map(value_in).collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    let mut uri = match Uri::new(ctor.first()) {
        Ok(u) => u,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op: Vec<Value> = op
            .as_array()
            .ok_or("op")?
            .iter()
            .map(value_in)
            .collect::<Result<_, _>>()?;
        let method = String::from_utf8_lossy(&op[0].to_string_bytes()).into_owned();
        let args = &op[1..];
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        let text = |bytes: Vec<u8>| Ok(Value::String(bytes));
        enum Outcome {
            Plain(Result<Value, Thrown>),
            Changed(Result<Option<Uri>, Thrown>),
        }
        let outcome = match method.as_str() {
            "__toString" => Outcome::Plain(text(uri.to_string_value())),
            "getScheme" => Outcome::Plain(text(uri.scheme.clone())),
            "getAuthority" => Outcome::Plain(text(uri.get_authority())),
            "getUserInfo" => Outcome::Plain(text(uri.user_info.clone())),
            "getHost" => Outcome::Plain(text(uri.host.clone())),
            "getPort" => Outcome::Plain(Ok(uri.port.map_or(Value::Null, Value::Int))),
            "getPath" => Outcome::Plain(text(uri.get_path())),
            "getQuery" => Outcome::Plain(text(uri.query.clone())),
            "getFragment" => Outcome::Plain(text(uri.fragment.clone())),
            "withScheme" => Outcome::Changed(uri.with_scheme(&arg(0))),
            "withUserInfo" => Outcome::Changed(uri.with_user_info(&arg(0), &arg(1))),
            "withHost" => Outcome::Changed(uri.with_host(&arg(0))),
            "withPort" => Outcome::Changed(uri.with_port(&arg(0))),
            "withPath" => Outcome::Changed(uri.with_path(&arg(0))),
            "withQuery" => Outcome::Changed(uri.with_query(&arg(0))),
            "withFragment" => Outcome::Changed(uri.with_fragment(&arg(0))),
            "createUriString" => {
                Outcome::Plain(psr7_uri::create_uri_string_call(args).map(Value::String))
            }
            "isNonStandardPort" => {
                Outcome::Plain(psr7_uri::is_non_standard_port_call(args).map(Value::Bool))
            }
            "filterPort" => Outcome::Plain(
                uri.filter_port(&arg(0))
                    .map(|p| p.map_or(Value::Null, Value::Int)),
            ),
            "filterPath" => Outcome::Plain(uri.filter_path(&arg(0)).map(Value::String)),
            "filterQueryAndFragment" => {
                Outcome::Plain(uri.filter_query_and_fragment(&arg(0)).map(Value::String))
            }
            "rawurlencodeMatchZero" => {
                Outcome::Plain(psr7_uri::rawurlencode_match_zero(&arg(0)).map(Value::String))
            }
            other => return Err(format!("unknown uri op {other}")),
        };
        results.push(match outcome {
            Outcome::Plain(result) => reply(result),
            Outcome::Changed(Ok(changed)) => {
                let same = changed.is_none();
                if let Some(new) = changed {
                    uri = new;
                }
                json!({"uri": {"same": same, "props": value_out(&uri.properties())}})
            }
            Outcome::Changed(Err(e)) => thrown(&e),
        });
    }
    Ok(json!({"results": results, "props": value_out(&uri.properties())}))
}

/// Temporary directory guard for PSR-7 file-backed stream / UploadedFile / Psr17Factory tests.
struct Psr7TmpDir(std::path::PathBuf);

impl Psr7TmpDir {
    fn new(files: Option<&serde_json::Map<String, Json>>) -> Result<Self, String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("wprs_psr7_rs_{}_{}", std::process::id(), id));
        std::fs::create_dir_all(&dir).map_err(|e| format!("mkdir tmp: {e}"))?;
        if let Some(map) = files {
            for (rel, content) in map {
                let bytes = value_in(content)?.to_string_bytes();
                let dest = dir.join(rel);
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("mkdir tmp parent: {e}"))?;
                }
                std::fs::write(&dest, &bytes).map_err(|e| format!("write tmp: {e}"))?;
            }
        }
        Ok(Self(dir))
    }

    fn path(&self, rel: &str) -> std::path::PathBuf {
        self.0.join(rel)
    }
}

impl Drop for Psr7TmpDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn psr7_extra_arg(raw: &Json, tmp: Option<&Psr7TmpDir>) -> Result<Value, String> {
    if let Some(map) = raw.as_object() {
        if let Some(rel) = map.get("tmp_path").and_then(Json::as_str) {
            let p = tmp.ok_or("tmp_path without tmp dir")?.path(rel);
            return Ok(Value::String(p.to_string_lossy().as_bytes().to_vec()));
        }
        if let Some(u) = map.get("psr_uri") {
            let v = value_in(u)?;
            let uri = wprs_http_client::psr7_uri::Uri::new(Some(&v))
                .map_err(|e| format!("psr_uri arg: {}", e.message))?;
            return Ok(wprs_http_client::psr7_message::UriObject::create(uri).to_value());
        }
        if map.contains_key("psr_res") {
            return Ok(Value::Null);
        }
        if let Some(s) = map.get("psr_stream") {
            let v = value_in(s)?;
            return Ok(
                wprs_http_client::psr7_message::Stream::create(&v.to_string_bytes()).to_value(),
            );
        }
    }
    value_in(raw)
}

fn psr7_resource_arg(
    raw: &Json,
    tmp: Option<&Psr7TmpDir>,
) -> Result<Option<wprs_http_client::psr7_extra::StreamBacking>, String> {
    use wprs_http_client::psr7_extra::{PsrStream, StreamBacking};
    let Some(spec) = raw
        .as_object()
        .and_then(|m| m.get("psr_res"))
        .and_then(Json::as_object)
    else {
        return Ok(None);
    };
    let kind = spec
        .get("kind")
        .and_then(Json::as_str)
        .ok_or("psr_res kind")?;
    match kind {
        "mem" => {
            let data = value_in(spec.get("data").ok_or("mem data")?)?.to_string_bytes();
            Ok(Some(StreamBacking::Memory {
                data,
                pos: 0,
                eof: false,
            }))
        }
        "file" => {
            let rel = spec.get("file").and_then(Json::as_str).ok_or("file")?;
            let mode = spec.get("mode").and_then(Json::as_str).ok_or("mode")?;
            let p = tmp.ok_or("file res without tmp")?.path(rel);
            let s = PsrStream::from_file(&p, mode).map_err(|e| format!("open file res: {e}"))?;
            Ok(s.backing)
        }
        other => Err(format!("unknown psr_res kind {other}")),
    }
}

/// One program over a Nyholm PSR-7 ServerRequest.
fn psr7_server_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::psr7_extra::ServerRequest;
    let ctor: Vec<Value> = match input.get("ctor").and_then(Json::as_array) {
        Some(items) => items
            .iter()
            .map(|a| psr7_extra_arg(a, None))
            .collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    let mut sr = match ServerRequest::new(&ctor) {
        Ok(s) => s,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let args: Vec<Value> = op[1..]
            .iter()
            .map(|a| psr7_extra_arg(a, None))
            .collect::<Result<_, _>>()?;
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        enum Outcome {
            Plain(Result<Value, Thrown>),
            Changed(Result<Option<ServerRequest>, Thrown>),
            Replaced(Result<ServerRequest, Thrown>),
        }
        let outcome = match method {
            "getServerParams" => Outcome::Plain(Ok(sr.get_server_params())),
            "getUploadedFiles" => Outcome::Plain(Ok(sr.get_uploaded_files())),
            "withUploadedFiles" => Outcome::Replaced(sr.with_uploaded_files(&arg(0))),
            "getCookieParams" => Outcome::Plain(Ok(sr.get_cookie_params())),
            "withCookieParams" => Outcome::Replaced(sr.with_cookie_params(&arg(0))),
            "getQueryParams" => Outcome::Plain(Ok(sr.get_query_params())),
            "withQueryParams" => Outcome::Replaced(sr.with_query_params(&arg(0))),
            "getParsedBody" => Outcome::Plain(Ok(sr.get_parsed_body())),
            "withParsedBody" => Outcome::Replaced(sr.with_parsed_body(&arg(0))),
            "getAttributes" => Outcome::Plain(Ok(sr.get_attributes())),
            "getAttribute" => Outcome::Plain(sr.get_attribute(&arg(0), &arg(1))),
            "withAttribute" => Outcome::Replaced(sr.with_attribute(&arg(0), &arg(1))),
            "withoutAttribute" => Outcome::Changed(sr.without_attribute(&arg(0))),
            other => return Err(format!("unknown psr7_server op {other}")),
        };
        let record = |same: bool, s: &ServerRequest| json!({"msg": {"same": same, "dump": value_out(&s.dump())}});
        results.push(match outcome {
            Outcome::Plain(r) => reply(r),
            Outcome::Changed(Ok(changed)) => {
                let same = changed.is_none();
                if let Some(new) = changed {
                    sr = new;
                }
                record(same, &sr)
            }
            Outcome::Changed(Err(e)) => thrown(&e),
            Outcome::Replaced(Ok(new)) => {
                sr = new;
                record(false, &sr)
            }
            Outcome::Replaced(Err(e)) => thrown(&e),
        });
    }
    Ok(json!({"results": results, "props": value_out(&sr.dump())}))
}

/// One program over a Nyholm PSR-7 Stream (+ StreamTrait + openZvalStream).
fn psr7_stream_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::psr7_extra::{PsrStream, StreamBacking};
    let tmp = match input.get("files").and_then(Json::as_object) {
        Some(f) => Some(Psr7TmpDir::new(Some(f))?),
        None => None,
    };
    let mode = input.get("mode").and_then(Json::as_str).unwrap_or("create");
    let raw_ctor = input
        .get("ctor")
        .and_then(Json::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let created: Result<PsrStream, Thrown> = match mode {
        "new" => match raw_ctor.first() {
            Some(first) => match psr7_resource_arg(first, tmp.as_ref())? {
                Some(backing) => Ok(PsrStream::from_backing(backing)),
                None => Err(PsrStream::construct_non_resource()),
            },
            None => Err(PsrStream::construct_non_resource()),
        },
        "zval" => {
            let body = value_in(raw_ctor.first().ok_or("zval ctor")?)?.to_string_bytes();
            Ok(PsrStream::open_zval_stream(body))
        }
        "file" => {
            let rel = input.get("file").and_then(Json::as_str).ok_or("file")?;
            let fmode = input.get("fmode").and_then(Json::as_str).ok_or("fmode")?;
            let p = tmp.as_ref().ok_or("file mode without tmp")?.path(rel);
            Ok(PsrStream::from_file(&p, fmode).map_err(|e| format!("open file: {e}"))?)
        }
        _ => match raw_ctor.first() {
            None => Ok(PsrStream::create_from_string(b"")),
            Some(first) => {
                if let Some(backing) = psr7_resource_arg(first, tmp.as_ref())? {
                    Ok(PsrStream::from_backing(backing))
                } else if let Some(s) = first.as_object().and_then(|m| m.get("psr_stream")) {
                    let bytes = value_in(s)?.to_string_bytes();
                    Ok(PsrStream::create_from_string(&bytes))
                } else {
                    match value_in(first)? {
                        Value::String(s) => Ok(PsrStream::create_from_string(&s)),
                        _ => Err(PsrStream::create_invalid_arg()),
                    }
                }
            }
        },
    };
    let mut stream = match created {
        Ok(s) => s,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let raw_args = &op[1..];
        let mut args = Vec::with_capacity(raw_args.len());
        let mut is_current = false;
        for a in raw_args {
            if a.as_object().and_then(|m| m.get("psr_current")).is_some() {
                is_current = true;
                args.push(Value::Null);
            } else {
                args.push(psr7_extra_arg(a, tmp.as_ref())?);
            }
        }
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        match method {
            "create_check" => {
                if is_current {
                    results.push(json!({"same": true, "dump": value_out(&stream.dump())}));
                } else if let Some(first) = raw_args.first() {
                    let res = if let Some(b) = psr7_resource_arg(first, tmp.as_ref())? {
                        Ok(PsrStream::from_backing(b))
                    } else if let Some(s) = first.as_object().and_then(|m| m.get("psr_stream")) {
                        Ok(PsrStream::create_from_string(
                            &value_in(s)?.to_string_bytes(),
                        ))
                    } else {
                        match value_in(first)? {
                            Value::String(s) => Ok(PsrStream::create_from_string(&s)),
                            _ => Err(PsrStream::create_invalid_arg()),
                        }
                    };
                    match res {
                        Ok(r) => results.push(json!({"same": false, "dump": value_out(&r.dump())})),
                        Err(e) => results.push(thrown(&e)),
                    }
                } else {
                    let r = PsrStream::create_from_string(b"");
                    results.push(json!({"same": false, "dump": value_out(&r.dump())}));
                }
            }
            "ftruncate" => {
                let n = arg(0).to_int();
                let ok = match stream.backing.as_mut() {
                    Some(StreamBacking::Zval { inner, .. }) => inner.stream_truncate(n),
                    _ => false,
                };
                results.push(reply(Ok(Value::Bool(ok))));
            }
            "set_blocking" => {
                let ok = match stream.backing.as_mut() {
                    Some(StreamBacking::Zval { inner, .. }) => inner.stream_set_option(),
                    Some(_) => true,
                    None => false,
                };
                results.push(reply(Ok(Value::Bool(ok))));
            }
            "fstat_size" => {
                let sz = match stream.backing.as_ref() {
                    Some(StreamBacking::Zval { inner, .. }) => inner
                        .stream_stat()
                        .get(&Key::from_bytes(b"size".to_vec()))
                        .cloned()
                        .unwrap_or(Value::Null),
                    Some(StreamBacking::Memory { data, .. }) => Value::Int(data.len() as i64),
                    Some(StreamBacking::File { file, .. }) => file
                        .metadata()
                        .ok()
                        .map_or(Value::Null, |m| Value::Int(m.len() as i64)),
                    None => Value::Null,
                };
                results.push(reply(Ok(sz)));
            }
            "__toString" => results.push(reply(stream.to_string_value().map(Value::String))),
            "__destruct" => {
                stream.destruct();
                results.push(reply(Ok(Value::Null)));
            }
            "close" => {
                stream.close();
                results.push(reply(Ok(Value::Null)));
            }
            "detach" => match stream.detach() {
                Some(_) => results.push(json!({"res": true})),
                None => results.push(reply(Ok(Value::Null))),
            },
            "getUri" => results.push(reply(Ok(stream.get_uri()))),
            "getSize" => results.push(reply(Ok(stream.get_size().map_or(Value::Null, Value::Int)))),
            "tell" => results.push(reply(stream.tell().map(Value::Int))),
            "eof" => results.push(reply(Ok(Value::Bool(stream.eof())))),
            "isSeekable" => results.push(reply(Ok(Value::Bool(stream.is_seekable())))),
            "seek" => {
                let whence = args.get(1).cloned().unwrap_or(Value::Int(0));
                results.push(reply(stream.seek(&arg(0), &whence).map(|()| Value::Null)));
            }
            "rewind" => results.push(reply(stream.rewind().map(|()| Value::Null))),
            "isWritable" => results.push(reply(Ok(Value::Bool(stream.is_writable())))),
            "write" => results.push(reply(stream.write(&arg(0)).map(Value::Int))),
            "isReadable" => results.push(reply(Ok(Value::Bool(stream.is_readable())))),
            "read" => results.push(reply(stream.read(&arg(0)).map(Value::String))),
            "getContents" => results.push(reply(stream.get_contents().map(Value::String))),
            "getMetadata" => results.push(reply(stream.get_metadata(&arg(0)))),
            other => return Err(format!("unknown psr7_stream op {other}")),
        }
    }
    Ok(json!({"results": results, "props": value_out(&stream.dump())}))
}

/// One program over a Nyholm PSR-7 UploadedFile.
fn psr7_upload_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::psr7_extra::{PsrStream, UploadSource, UploadedFile};
    let tmp = Psr7TmpDir::new(input.get("files").and_then(Json::as_object))?;
    let raw_ctor = input
        .get("ctor")
        .and_then(Json::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let first = raw_ctor.first().ok_or("upload ctor[0]")?;
    let source = if let Some(b) = psr7_resource_arg(first, Some(&tmp))? {
        UploadSource::Stream(PsrStream::from_backing(b))
    } else if let Some(s) = first.as_object().and_then(|m| m.get("psr_stream")) {
        UploadSource::Stream(PsrStream::create_from_string(
            &value_in(s)?.to_string_bytes(),
        ))
    } else if let Some(rel) = first
        .as_object()
        .and_then(|m| m.get("tmp_path"))
        .and_then(Json::as_str)
    {
        UploadSource::FilePath(tmp.path(rel))
    } else {
        UploadSource::Value(value_in(first)?)
    };
    let rest: Vec<Value> = raw_ctor[1..]
        .iter()
        .map(|a| psr7_extra_arg(a, Some(&tmp)))
        .collect::<Result<_, _>>()?;
    let rarg = |i: usize| rest.get(i).cloned().unwrap_or(Value::Null);
    let mut upload = match UploadedFile::new(source, &rarg(0), &rarg(1), &rarg(2), &rarg(3)) {
        Ok(u) => u,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let args: Vec<Value> = op[1..]
            .iter()
            .map(|a| psr7_extra_arg(a, Some(&tmp)))
            .collect::<Result<_, _>>()?;
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        match method {
            "validateActive" => results.push(reply(upload.validate_active().map(|()| Value::Null))),
            "getStream" => match upload.get_stream() {
                Ok(mut s) => match s.to_string_value() {
                    Ok(bytes) => results.push(json!({"stream": value_out(&Value::String(bytes))})),
                    Err(e) => results.push(thrown(&e)),
                },
                Err(e) => results.push(thrown(&e)),
            },
            "moveTo" => results.push(reply(upload.move_to(&arg(0)).map(|()| Value::Null))),
            "getSize" => results.push(reply(Ok(Value::Int(upload.get_size())))),
            "getError" => results.push(reply(Ok(Value::Int(upload.get_error())))),
            "getClientFilename" => results.push(reply(Ok(upload.get_client_filename()))),
            "getClientMediaType" => results.push(reply(Ok(upload.get_client_media_type()))),
            other => return Err(format!("unknown psr7_upload op {other}")),
        }
    }
    let mut watch = serde_json::Map::new();
    if let Some(list) = input.get("watch").and_then(Json::as_array) {
        for item in list {
            let rel = item.as_str().ok_or("watch rel")?;
            let p = tmp.path(rel);
            let val = if p.exists() {
                let bytes = std::fs::read(&p).map_err(|e| format!("read watch: {e}"))?;
                value_out(&Value::String(bytes))
            } else {
                Json::Null
            };
            watch.insert(rel.to_owned(), val);
        }
    }
    Ok(json!({"results": results, "props": value_out(&upload.dump()), "watch": watch}))
}

/// One program over Nyholm PSR-7 Factory\Psr17Factory.
fn psr7_factory_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::psr7_extra::{Psr17Factory, PsrStream};
    let tmp = Psr7TmpDir::new(input.get("files").and_then(Json::as_object))?;
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let raw_args = &op[1..];
        let args: Vec<Value> = raw_args
            .iter()
            .map(|a| psr7_extra_arg(a, Some(&tmp)))
            .collect::<Result<_, _>>()?;
        let put = |name: &str, arr: &mut PhpArray, v: Value| {
            arr.insert(Key::from_bytes(name.as_bytes().to_vec()), v);
        };
        match method {
            "createRequest" => match Psr17Factory::create_request(&args) {
                Ok(r) => {
                    let mut out = PhpArray::new();
                    put("method", &mut out, Value::String(r.method.clone()));
                    put(
                        "uri",
                        &mut out,
                        Value::String(
                            r.uri
                                .as_ref()
                                .map(|u| u.uri.to_string_value())
                                .unwrap_or_default(),
                        ),
                    );
                    put("headers", &mut out, r.get_headers());
                    results.push(json!({"request": value_out(&Value::Array(out))}));
                }
                Err(e) => results.push(thrown(&e)),
            },
            "createResponse" => match Psr17Factory::create_response(&args) {
                Ok(r) => {
                    let mut out = PhpArray::new();
                    put("statusCode", &mut out, r.get_status_code());
                    put(
                        "reasonPhrase",
                        &mut out,
                        r.get_reason_phrase().unwrap_or(Value::String(Vec::new())),
                    );
                    put(
                        "protocol",
                        &mut out,
                        Value::String(r.get_protocol_version()),
                    );
                    results.push(json!({"response": value_out(&Value::Array(out))}));
                }
                Err(e) => results.push(thrown(&e)),
            },
            "createServerRequest" => match Psr17Factory::create_server_request(&args) {
                Ok(r) => {
                    let mut out = PhpArray::new();
                    put("method", &mut out, Value::String(r.message.method.clone()));
                    put(
                        "uri",
                        &mut out,
                        Value::String(
                            r.message
                                .uri
                                .as_ref()
                                .map(|u| u.uri.to_string_value())
                                .unwrap_or_default(),
                        ),
                    );
                    put("headers", &mut out, r.message.get_headers());
                    put("serverParams", &mut out, r.get_server_params());
                    put("queryParams", &mut out, r.get_query_params());
                    results.push(json!({"server": value_out(&Value::Array(out))}));
                }
                Err(e) => results.push(thrown(&e)),
            },
            "createStream" => match Psr17Factory::create_stream(&args) {
                Ok(mut s) => {
                    let mut out = PhpArray::new();
                    put("readable", &mut out, Value::Bool(s.is_readable()));
                    put("writable", &mut out, Value::Bool(s.is_writable()));
                    put("seekable", &mut out, Value::Bool(s.is_seekable()));
                    put(
                        "size",
                        &mut out,
                        s.get_size().map_or(Value::Null, Value::Int),
                    );
                    let content = if s.is_readable() {
                        Value::String(s.to_string_value().unwrap_or_default())
                    } else {
                        Value::Null
                    };
                    put("content", &mut out, content);
                    results.push(json!({"stream": value_out(&Value::Array(out))}));
                }
                Err(e) => results.push(thrown(&e)),
            },
            "createStreamFromFile" => match Psr17Factory::create_stream_from_file(&args) {
                Ok(mut s) => {
                    let mut out = PhpArray::new();
                    put("readable", &mut out, Value::Bool(s.is_readable()));
                    put("writable", &mut out, Value::Bool(s.is_writable()));
                    put("seekable", &mut out, Value::Bool(s.is_seekable()));
                    put(
                        "size",
                        &mut out,
                        s.get_size().map_or(Value::Null, Value::Int),
                    );
                    let content = if s.is_readable() {
                        Value::String(s.to_string_value().unwrap_or_default())
                    } else {
                        Value::Null
                    };
                    put("content", &mut out, content);
                    results.push(json!({"stream": value_out(&Value::Array(out))}));
                }
                Err(e) => results.push(thrown(&e)),
            },
            "createStreamFromResource" => {
                let backing = match raw_args.first() {
                    Some(first) => psr7_resource_arg(first, Some(&tmp))?,
                    None => None,
                };
                let fallback = args.first().cloned().unwrap_or(Value::Null);
                match Psr17Factory::create_stream_from_resource(backing, &fallback) {
                    Ok(mut s) => {
                        let mut out = PhpArray::new();
                        put("readable", &mut out, Value::Bool(s.is_readable()));
                        put("writable", &mut out, Value::Bool(s.is_writable()));
                        put("seekable", &mut out, Value::Bool(s.is_seekable()));
                        put(
                            "size",
                            &mut out,
                            s.get_size().map_or(Value::Null, Value::Int),
                        );
                        let content = if s.is_readable() {
                            Value::String(s.to_string_value().unwrap_or_default())
                        } else {
                            Value::Null
                        };
                        put("content", &mut out, content);
                        results.push(json!({"stream": value_out(&Value::Array(out))}));
                    }
                    Err(e) => results.push(thrown(&e)),
                }
            }
            "createUploadedFile" => {
                let first_raw = raw_args.first();
                let stream_arg = match first_raw
                    .and_then(|f| f.as_object())
                    .and_then(|m| m.get("psr_stream"))
                {
                    Some(s) => Ok(PsrStream::create_from_string(
                        &value_in(s)?.to_string_bytes(),
                    )),
                    None => Err(args.first().unwrap_or(&Value::Null)),
                };
                match Psr17Factory::create_uploaded_file(stream_arg, &args[1.min(args.len())..]) {
                    Ok(mut u) => {
                        let mut out = PhpArray::new();
                        put("size", &mut out, Value::Int(u.get_size()));
                        put("error", &mut out, Value::Int(u.get_error()));
                        put("clientFilename", &mut out, u.get_client_filename());
                        put("clientMediaType", &mut out, u.get_client_media_type());
                        let content = if u.get_error() == 0 {
                            u.get_stream()
                                .ok()
                                .and_then(|mut s| s.to_string_value().ok())
                                .map_or(Value::Null, Value::String)
                        } else {
                            Value::Null
                        };
                        put("content", &mut out, content);
                        results.push(json!({"upload": value_out(&Value::Array(out))}));
                    }
                    Err(e) => results.push(thrown(&e)),
                }
            }
            "createUri" => match Psr17Factory::create_uri(&args) {
                Ok(u) => {
                    results.push(json!({"uri": value_out(&Value::String(u.to_string_value()))}))
                }
                Err(e) => results.push(thrown(&e)),
            },
            other => return Err(format!("unknown psr7_factory op {other}")),
        }
    }
    Ok(json!({"results": results}))
}

/// One program over a `SimplePie\Enclosure`.
fn sp_enclosure_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::simplepie::enclosure::Enclosure;
    let ctor: Vec<Value> = match input.get("ctor").and_then(Json::as_array) {
        Some(items) => items.iter().map(value_in).collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    let enc = match Enclosure::new(&ctor) {
        Ok(e) => e,
        Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
    };
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let args: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        results.push(reply(enc.call(method, &args)));
    }
    Ok(json!({"results": results, "props": value_out(&Value::Array(enc.properties()))}))
}

/// One program over php-ai-client `AbstractEnum` and its 14 concrete subclasses.
fn ai_enum_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::ai_client::enums::{
        ABSTRACT_ENUM, EnumInstance, camel_case_to_constant, enum_def,
    };
    let cls_name = input
        .get("class")
        .and_then(Json::as_str)
        .ok_or("ai_enum class")?;
    let def = enum_def(cls_name).ok_or_else(|| format!("unknown ai_enum {cls_name}"))?;
    let dump_enum = |e: &EnumInstance| json!({"enum": value_out(&e.dump())});
    let mut inst: Option<EnumInstance> = None;
    if let Some(init) = input.get("init").and_then(Json::as_array) {
        let mode = init[0].as_str().ok_or("init mode")?;
        let created = match mode {
            "from" => EnumInstance::from(def, &value_in(&init[1])?),
            "callStatic" => {
                let m = value_in(&init[1])?;
                EnumInstance::call_static(def, &m, &Value::Array(PhpArray::new()))
            }
            "construct" => {
                let v = value_in(&init[1])?.to_string_bytes();
                let n = value_in(&init[2])?.to_string_bytes();
                Ok(EnumInstance::construct(def.class, v, n))
            }
            other => return Err(format!("unknown ai_enum init {other}")),
        };
        match created {
            Ok(e) => inst = Some(e),
            Err(e) => return Ok(json!({"init": [e.class, e.message]})),
        }
    }
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let args: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        match method {
            "from" => match EnumInstance::from(def, &arg(0)) {
                Ok(e) => results.push(dump_enum(&e)),
                Err(e) => results.push(thrown(&e)),
            },
            "tryFrom" => match EnumInstance::try_from(def, &arg(0)) {
                Ok(Some(e)) => results.push(dump_enum(&e)),
                Ok(None) => results.push(json!({"ok": Json::Null})),
                Err(e) => results.push(thrown(&e)),
            },
            "cases" => {
                let list: Vec<Json> = EnumInstance::cases(def).iter().map(dump_enum).collect();
                results.push(json!({"enums": list}));
            }
            "getValues" => results.push(reply(Ok(Value::Array(EnumInstance::get_values(def))))),
            "isValidValue" => {
                results.push(reply(
                    EnumInstance::is_valid_value(def, &arg(0)).map(Value::Bool),
                ));
            }
            "__callStatic" => {
                let call_args = args
                    .get(1)
                    .cloned()
                    .unwrap_or_else(|| Value::Array(PhpArray::new()));
                match EnumInstance::call_static(def, &arg(0), &call_args) {
                    Ok(e) => results.push(dump_enum(&e)),
                    Err(e) => results.push(thrown(&e)),
                }
            }
            "getInstance" => {
                let v = match &arg(0) {
                    Value::Null | Value::Array(_) | Value::Object { .. } => {
                        results.push(thrown(&Thrown {
                            class: "TypeError",
                            message: format!(
                                "{ABSTRACT_ENUM}::getInstance(): Argument #1 ($value) must be of type string, {} given",
                                wprs_http_client::requests::zend_type(&arg(0))
                            ),
                        }));
                        continue;
                    }
                    other => other.to_string_bytes(),
                };
                let n = match &arg(1) {
                    Value::Null | Value::Array(_) | Value::Object { .. } => {
                        results.push(thrown(&Thrown {
                            class: "TypeError",
                            message: format!(
                                "{ABSTRACT_ENUM}::getInstance(): Argument #2 ($name) must be of type string, {} given",
                                wprs_http_client::requests::zend_type(&arg(1))
                            ),
                        }));
                        continue;
                    }
                    other => other.to_string_bytes(),
                };
                results.push(dump_enum(&EnumInstance::get_instance(def.class, &v, &n)));
            }
            "getConstants" => results.push(reply(Ok(Value::Array(
                EnumInstance::determine_class_enumerations(def),
            )))),
            "determineClassEnumerations" => {
                let target_cls = match args.first() {
                    None => def.class.to_owned(),
                    Some(v) => String::from_utf8_lossy(&v.to_string_bytes()).into_owned(),
                };
                let target_def = enum_def(&target_cls).unwrap_or(def);
                results.push(reply(Ok(Value::Array(
                    EnumInstance::determine_class_enumerations(target_def),
                ))));
            }
            "camelCaseToConstant" => match &arg(0) {
                Value::Null | Value::Array(_) | Value::Object { .. } => {
                    results.push(thrown(&Thrown {
                        class: "TypeError",
                        message: format!(
                            "{ABSTRACT_ENUM}::camelCaseToConstant(): Argument #1 ($camelCase) must be of type string, {} given",
                            wprs_http_client::requests::zend_type(&arg(0))
                        ),
                    }));
                }
                other => results.push(reply(Ok(Value::String(camel_case_to_constant(
                    &other.to_string_bytes(),
                ))))),
            },
            "__get" => {
                let e = inst.as_ref().ok_or("no enum instance")?;
                results.push(reply(e.get_prop(&arg(0))));
            }
            "__set" => {
                let e = inst.as_ref().ok_or("no enum instance")?;
                results.push(reply(e.set_prop(&arg(0)).map(|()| Value::Null)));
            }
            "__call" => {
                let e = inst.as_ref().ok_or("no enum instance")?;
                let call_args = args
                    .get(1)
                    .cloned()
                    .unwrap_or_else(|| Value::Array(PhpArray::new()));
                results.push(reply(e.call_magic(&arg(0), &call_args).map(Value::Bool)));
            }
            "equals" => {
                let e = inst.as_ref().ok_or("no enum instance")?;
                results.push(reply(Ok(Value::Bool(e.equals(&arg(0))))));
            }
            "is" => {
                let e = inst.as_ref().ok_or("no enum instance")?;
                results.push(reply(e.is(&arg(0)).map(Value::Bool)));
            }
            "__toString" | "jsonSerialize" => {
                let e = inst.as_ref().ok_or("no enum instance")?;
                results.push(reply(Ok(Value::String(e.to_string_bytes()))));
            }
            "isIdempotent" => {
                let e = inst.as_ref().ok_or("no enum instance")?;
                results.push(reply(Ok(Value::Bool(e.is_idempotent()))));
            }
            "hasBody" => {
                let e = inst.as_ref().ok_or("no enum instance")?;
                results.push(reply(Ok(Value::Bool(e.has_body()))));
            }
            "getImplementationClass" => {
                let e = inst.as_ref().ok_or("no enum instance")?;
                results.push(reply(Ok(Value::String(
                    e.get_implementation_class().to_vec(),
                ))));
            }
            other => return Err(format!("unknown ai_enum op {other}")),
        }
    }
    Ok(json!({"results": results}))
}

/// One program over php-ai-client Tools DTOs + `AbstractDataTransferObject`.
fn ai_dto_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::ai_client::dto::{
        convert_empty_arrays_to_objects, validate_from_array_data,
    };
    use wprs_http_client::ai_client::tools::{
        FunctionCall, FunctionDeclaration, FunctionResponse, WebSearch,
    };
    enum Dto {
        Decl(FunctionDeclaration),
        Call(FunctionCall),
        Resp(FunctionResponse),
        Search(WebSearch),
    }
    let cls = input
        .get("class")
        .and_then(Json::as_str)
        .ok_or("ai_dto class")?;
    let mut obj: Option<Dto> = None;
    if let Some(ctor_json) = input.get("ctor").and_then(Json::as_array) {
        let ctor: Vec<Value> = ctor_json.iter().map(value_in).collect::<Result<_, _>>()?;
        let built = match cls {
            FunctionDeclaration::CLASS => FunctionDeclaration::new(&ctor, false).map(Dto::Decl),
            FunctionCall::CLASS => FunctionCall::new(&ctor, false).map(Dto::Call),
            FunctionResponse::CLASS => FunctionResponse::new(&ctor, false).map(Dto::Resp),
            WebSearch::CLASS => WebSearch::new(&ctor).map(Dto::Search),
            other => return Err(format!("unknown ai_dto class {other}")),
        };
        match built {
            Ok(d) => obj = Some(d),
            Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
        }
    }
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let args: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        let res: Result<Value, Thrown> = match method {
            "getJsonSchema" => Ok(Value::Array(match cls {
                FunctionDeclaration::CLASS => FunctionDeclaration::get_json_schema(),
                FunctionCall::CLASS => FunctionCall::get_json_schema(),
                FunctionResponse::CLASS => FunctionResponse::get_json_schema(),
                WebSearch::CLASS => WebSearch::get_json_schema(),
                _ => unreachable!(),
            })),
            "fromArray" => match cls {
                FunctionDeclaration::CLASS => {
                    FunctionDeclaration::from_array(&arg(0)).map(|d| Value::Array(d.to_array()))
                }
                FunctionCall::CLASS => {
                    FunctionCall::from_array(&arg(0)).map(|d| Value::Array(d.to_array()))
                }
                FunctionResponse::CLASS => {
                    FunctionResponse::from_array(&arg(0)).map(|d| Value::Array(d.to_array()))
                }
                WebSearch::CLASS => {
                    WebSearch::from_array(&arg(0)).map(|d| Value::Array(d.to_array()))
                }
                _ => unreachable!(),
            },
            "isArrayShape" => match cls {
                FunctionDeclaration::CLASS => {
                    FunctionDeclaration::is_array_shape(&arg(0)).map(Value::Bool)
                }
                FunctionCall::CLASS => FunctionCall::is_array_shape(&arg(0)).map(Value::Bool),
                FunctionResponse::CLASS => {
                    FunctionResponse::is_array_shape(&arg(0)).map(Value::Bool)
                }
                WebSearch::CLASS => WebSearch::is_array_shape(&arg(0)).map(Value::Bool),
                _ => unreachable!(),
            },
            "validateFromArrayData" => {
                let data = match arg(0) {
                    Value::Array(a) => a,
                    other => {
                        results.push(thrown(&Thrown {
                            class: "TypeError",
                            message: format!(
                                "WordPress\\AiClient\\Common\\AbstractDataTransferObject::validateFromArrayData(): Argument #1 ($data) must be of type array, {} given",
                                wprs_http_client::requests::zend_type(&other)
                            ),
                        }));
                        continue;
                    }
                };
                let keys_arr = match arg(1) {
                    Value::Array(a) => a,
                    other => {
                        results.push(thrown(&Thrown {
                            class: "TypeError",
                            message: format!(
                                "WordPress\\AiClient\\Common\\AbstractDataTransferObject::validateFromArrayData(): Argument #2 ($requiredKeys) must be of type array, {} given",
                                wprs_http_client::requests::zend_type(&other)
                            ),
                        }));
                        continue;
                    }
                };
                let owned: Vec<String> = keys_arr
                    .iter()
                    .map(|(_, v)| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .collect();
                let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
                validate_from_array_data(cls, &data, &refs).map(|()| Value::Bool(true))
            }
            "convertEmptyArraysToObjects" => match arg(1) {
                Value::Array(schema) => Ok(convert_empty_arrays_to_objects(arg(0), &schema)),
                other => Err(Thrown {
                    class: "TypeError",
                    message: format!(
                        "WordPress\\AiClient\\Common\\AbstractDataTransferObject::convertEmptyArraysToObjects(): Argument #2 ($schema) must be of type array, {} given",
                        wprs_http_client::requests::zend_type(&other)
                    ),
                }),
            },
            "toArray" => Ok(Value::Array(match obj.as_ref().ok_or("no dto")? {
                Dto::Decl(d) => d.to_array(),
                Dto::Call(c) => c.to_array(),
                Dto::Resp(r) => r.to_array(),
                Dto::Search(s) => s.to_array(),
            })),
            "jsonSerialize" => Ok(match obj.as_ref().ok_or("no dto")? {
                Dto::Decl(d) => d.json_serialize(),
                Dto::Call(c) => c.json_serialize(),
                Dto::Resp(r) => r.json_serialize(),
                Dto::Search(s) => s.json_serialize(),
            }),
            "getName" => Ok(match obj.as_ref().ok_or("no dto")? {
                Dto::Decl(d) => d.get_name(),
                Dto::Call(c) => c.get_name(),
                Dto::Resp(r) => r.get_name(),
                Dto::Search(_) => return Err("WebSearch has no getName".into()),
            }),
            "getDescription" => match obj.as_ref().ok_or("no dto")? {
                Dto::Decl(d) => Ok(d.get_description()),
                _ => return Err("not FunctionDeclaration".into()),
            },
            "getParameters" => match obj.as_ref().ok_or("no dto")? {
                Dto::Decl(d) => Ok(d.get_parameters()),
                _ => return Err("not FunctionDeclaration".into()),
            },
            "getId" => match obj.as_ref().ok_or("no dto")? {
                Dto::Call(c) => Ok(c.get_id()),
                Dto::Resp(r) => Ok(r.get_id()),
                _ => return Err("no getId".into()),
            },
            "getArgs" => match obj.as_ref().ok_or("no dto")? {
                Dto::Call(c) => Ok(c.get_args()),
                _ => return Err("not FunctionCall".into()),
            },
            "getResponse" => match obj.as_ref().ok_or("no dto")? {
                Dto::Resp(r) => Ok(r.get_response()),
                _ => return Err("not FunctionResponse".into()),
            },
            "getAllowedDomains" => match obj.as_ref().ok_or("no dto")? {
                Dto::Search(s) => Ok(s.get_allowed_domains()),
                _ => return Err("not WebSearch".into()),
            },
            "getDisallowedDomains" => match obj.as_ref().ok_or("no dto")? {
                Dto::Search(s) => Ok(s.get_disallowed_domains()),
                _ => return Err("not WebSearch".into()),
            },
            other => return Err(format!("unknown ai_dto op {other}")),
        };
        results.push(reply(res));
    }
    Ok(json!({"results": results}))
}

/// One program over `TokenLimitReachedException`.
fn ai_tok_exc_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::ai_client::TokenLimitReachedException;
    let ctor: Vec<Value> = match input.get("ctor").and_then(Json::as_array) {
        Some(items) => items.iter().map(value_in).collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    match TokenLimitReachedException::new(&ctor) {
        Ok(e) => Ok(json!({
            "msg": value_out(&e.get_message()),
            "maxTokens": value_out(&e.get_max_tokens()),
        })),
        Err(e) => Ok(json!({"ctor": [e.class, e.message]})),
    }
}

/// One PHPMailer program: a fresh object, each op (a method call, a property
/// write or an ini write), then the object state.
fn mailer_program(spec: &Json) -> Result<Json, String> {
    use wprs_mail::mailer_obj::MailerObject;
    let exceptions = match spec.get("exceptions") {
        Some(v) => value_in(v)?,
        None => Value::Null,
    };
    let mut mailer = MailerObject::new(&exceptions);
    let mut results = Vec::new();
    let mut any_norm = false;
    for op in spec.get("ops").and_then(Json::as_array).ok_or("ops")? {
        if let Some(prop) = op.get("prop").and_then(Json::as_str) {
            mailer.assign(prop, value_in(op.get("value").ok_or("value")?)?);
            results.push(json!({"ok": null}));
            continue;
        }
        let name = op.get("m").and_then(Json::as_str).ok_or("m")?;
        let args: Vec<Value> = match op.get("a").and_then(Json::as_array) {
            Some(list) => list.iter().map(value_in).collect::<Result<_, _>>()?,
            None => Vec::new(),
        };
        let mut result = mailer.call(name, &args).map_err(|e| Thrown {
            class: e.class,
            message: e.message,
        });
        if op.get("norm").and_then(Json::as_bool).unwrap_or(false) {
            // A random value (unique id, current date): its shape, with the unique id masked.
            any_norm = true;
            let shape = |pattern: &[u8], v: &Value| {
                wprs_php::pcre::preg_match(pattern, &v.to_string_bytes())
                    .map(|m| m.is_some())
                    .unwrap_or(false)
            };
            result = result.map(|v| match name {
                "generateId" => Value::Bool(shape(br"/^[A-Za-z0-9]{30,43}\z/", &v)),
                "rfcDate" => Value::Bool(shape(
                    br"/^[A-Z][a-z]{2}, \d{1,2} [A-Z][a-z]{2} \d{4} \d\d:\d\d:\d\d [+-]\d{4}\z/",
                    &v,
                )),
                _ => mask_uid(&v, &mailer.get("uniqueid").to_string_bytes()),
            });
        }
        results.push(reply(result));
    }
    let state = if any_norm {
        let uid = mailer.get("uniqueid").to_string_bytes();
        let ok = wprs_php::pcre::preg_match(br"/^[A-Za-z0-9]{30,43}\z/", &uid)
            .map(|m| m.is_some())
            .unwrap_or(false);
        mailer_state_norm(&mailer, &uid, ok)
    } else {
        mailer_state(&mailer)
    };
    Ok(json!({"results": results, "state": state}))
}

/// `$v` with the unique id replaced by `UNIQ` in every string.
fn mask_uid(v: &Value, uid: &[u8]) -> Value {
    if uid.is_empty() {
        return v.clone();
    }
    match v {
        Value::String(text) => {
            let mut out = Vec::with_capacity(text.len());
            let mut i = 0;
            while i < text.len() {
                if text[i..].starts_with(uid) {
                    out.extend_from_slice(b"UNIQ");
                    i += uid.len();
                } else {
                    out.push(text[i]);
                    i += 1;
                }
            }
            Value::String(out)
        }
        Value::Array(items) => {
            let mut out = wprs_php::PhpArray::new();
            for (k, item) in items.iter() {
                out.insert(k.clone(), mask_uid(item, uid));
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

fn mailer_state_norm(mailer: &wprs_mail::mailer_obj::MailerObject, uid: &[u8], ok: bool) -> Json {
    let mut state = match mask_uid(&Value::Array(mailer.properties()), uid) {
        Value::Array(a) => a,
        _ => wprs_php::PhpArray::new(),
    };
    let put = |state: &mut wprs_php::PhpArray, name: &str, value: Value| {
        state.insert(wprs_php::Key::String(name.as_bytes().to_vec()), value);
    };
    put(&mut state, "::uid_ok", Value::Bool(ok));
    put(&mut state, "::validator", mailer.validator.clone());
    put(
        &mut state,
        "::language_count",
        Value::Int(mailer.language_count()),
    );
    put(
        &mut state,
        "::invalid_address",
        mailer
            .language_entry(b"invalid_address")
            .map_or(Value::Null, Value::String),
    );
    value_out(&Value::Array(state))
}

/// The object's properties plus the static validator/language summary.
fn mailer_state(mailer: &wprs_mail::mailer_obj::MailerObject) -> Json {
    let mut state = mailer.properties();
    let text = |bytes: &[u8]| Value::String(bytes.to_vec());
    let put = |state: &mut wprs_php::PhpArray, name: &str, value: Value| {
        state.insert(wprs_php::Key::String(name.as_bytes().to_vec()), value);
    };
    put(&mut state, "::validator", mailer.validator.clone());
    put(
        &mut state,
        "::language_count",
        Value::Int(mailer.language_count()),
    );
    put(
        &mut state,
        "::invalid_address",
        mailer
            .language_entry(b"invalid_address")
            .map_or(Value::Null, |v| text(&v)),
    );
    value_out(&Value::Array(state))
}

/// A `DSNConfigurator` call on a fresh PHPMailer; `{"mailer_obj": 1}` arguments
/// are that mailer.
fn dsn_program(spec: &Json) -> Result<Json, String> {
    use wprs_mail::{dsn, mailer_obj::MailerObject};
    let exceptions = match spec.get("exceptions") {
        Some(v) => value_in(v)?,
        None => Value::Null,
    };
    let mut mailer = MailerObject::new(&exceptions);
    let name = spec.get("m").and_then(Json::as_str).ok_or("m")?;
    let raw = spec.get("args").and_then(Json::as_array).ok_or("args")?;
    let mut args: Vec<Option<Value>> = Vec::new();
    for a in raw {
        args.push(if a.get("mailer_obj").is_some() {
            None
        } else {
            Some(value_in(a)?)
        });
    }
    let arg = |i: usize| args.get(i).cloned().flatten().unwrap_or(Value::Null);
    let object = || Value::Object {
        class: "PHPMailer\\PHPMailer\\PHPMailer".to_owned(),
        properties: wprs_php::PhpArray::new(),
    };
    let config = |v: Value| match v {
        Value::Array(a) => a,
        _ => wprs_php::PhpArray::new(),
    };
    let mut replaced: Option<MailerObject> = None;
    let conv = |e: wprs_mail::phpmailer_lib::Thrown| Thrown {
        class: e.class,
        message: e.message,
    };
    let result: Result<Value, Thrown> = match name {
        "parseUrl" => dsn::parse_url(&arg(0)).map_err(conv),
        "parseDSN" => dsn::parse_dsn(&arg(0)).map(Value::Array).map_err(conv),
        "applyConfig" => dsn::apply_config(&mut mailer, &config(arg(1)))
            .map(|()| Value::Null)
            .map_err(conv),
        "configureSMTP" => {
            dsn::configure_smtp(&mut mailer, &config(arg(1)));
            Ok(Value::Null)
        }
        "configureOptions" => dsn::configure_options(&mut mailer, &arg(1))
            .map(|()| Value::Null)
            .map_err(conv),
        "configure" => dsn::configure(&mut mailer, &arg(1))
            .map(|()| object())
            .map_err(conv),
        "mailer" => dsn::mailer(&arg(0), &arg(1))
            .map(|m| {
                replaced = Some(m);
                object()
            })
            .map_err(conv),
        other => return Err(format!("unknown DSNConfigurator method {other}")),
    };
    let state = mailer_state(replaced.as_ref().unwrap_or(&mailer));
    Ok(json!({"result": reply(result), "state": state}))
}

/// A POP3 object: each op (a method call or a property write), then its properties.
fn pop3_program(spec: &Json) -> Result<Json, String> {
    let mut pop3 = wprs_mail::pop3::Pop3::new();
    let mut results = Vec::new();
    for op in spec.as_array().ok_or("pop3 ops")? {
        if let Some(prop) = op.get("prop").and_then(Json::as_str) {
            pop3.assign(prop, value_in(op.get("value").ok_or("value")?)?);
            results.push(json!({"ok": null}));
            continue;
        }
        let name = op.get("m").and_then(Json::as_str).ok_or("m")?;
        let args: Vec<Value> = match op.get("a").and_then(Json::as_array) {
            Some(list) => list.iter().map(value_in).collect::<Result<_, _>>()?,
            None => Vec::new(),
        };
        results.push(reply(pop3.call(name, &args).map_err(|e| Thrown {
            class: e.class,
            message: e.message,
        })));
    }
    Ok(json!({"results": results, "state": value_out(&Value::Array(pop3.properties()))}))
}

/// `Exception::errorMessage()` for one message.
fn mailexc_program(input: &Json) -> Result<Json, String> {
    let message = value_in(input.get("mailexc").ok_or("mailexc")?)?;
    Ok(reply(Ok(Value::String(wprs_mail::dsn::error_message(
        &message.to_string_bytes(),
    )))))
}

/// One program over `WordPress\AiClient\Files\ValueObjects\MimeType`.
fn ai_mime_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::ai_client::files::MimeType;
    let mut inst: Option<MimeType> = None;
    if let Some(init) = input.get("init").and_then(Json::as_array) {
        let mode = init[0].as_str().ok_or("ai_mime init mode")?;
        let arg0 = value_in(init.get(1).ok_or("ai_mime init arg")?)?;
        let created = match mode {
            "construct" => MimeType::new(&arg0, false),
            "fromExtension" => MimeType::from_extension(&arg0, false),
            other => return Err(format!("unknown ai_mime init {other}")),
        };
        match created {
            Ok(m) => inst = Some(m),
            Err(e) => return Ok(json!({"init": [e.class, e.message]})),
        }
    }
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let args: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        match method {
            "isValid" => results.push(reply(MimeType::is_valid(&arg(0)).map(Value::Bool))),
            "fromExtension" => match MimeType::from_extension(&arg(0), false) {
                Ok(m) => {
                    results.push(json!({"mime": value_out(&Value::String(m.to_string_bytes()))}))
                }
                Err(e) => results.push(thrown(&e)),
            },
            "toExtension" => {
                let m = inst.as_ref().ok_or("no mime instance")?;
                results.push(reply(m.to_extension().map(Value::String)));
            }
            "isType" => {
                let m = inst.as_ref().ok_or("no mime instance")?;
                results.push(reply(m.is_type(&arg(0)).map(Value::Bool)));
            }
            "isImage" => {
                let m = inst.as_ref().ok_or("no mime instance")?;
                results.push(reply(Ok(Value::Bool(m.is_image()))));
            }
            "isAudio" => {
                let m = inst.as_ref().ok_or("no mime instance")?;
                results.push(reply(Ok(Value::Bool(m.is_audio()))));
            }
            "isVideo" => {
                let m = inst.as_ref().ok_or("no mime instance")?;
                results.push(reply(Ok(Value::Bool(m.is_video()))));
            }
            "isText" => {
                let m = inst.as_ref().ok_or("no mime instance")?;
                results.push(reply(Ok(Value::Bool(m.is_text()))));
            }
            "isDocument" => {
                let m = inst.as_ref().ok_or("no mime instance")?;
                results.push(reply(Ok(Value::Bool(m.is_document()))));
            }
            "equals" => {
                let m = inst.as_ref().ok_or("no mime instance")?;
                results.push(reply(m.equals(&arg(0)).map(Value::Bool)));
            }
            "__toString" => {
                let m = inst.as_ref().ok_or("no mime instance")?;
                results.push(reply(Ok(Value::String(m.to_string_bytes()))));
            }
            other => return Err(format!("unknown ai_mime op {other}")),
        }
    }
    Ok(json!({"results": results}))
}

/// One program over `WordPress\AiClient\Files\DTO\File`.
fn ai_file_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::ai_client::files::File;
    let tmp = match input.get("files").and_then(Json::as_object) {
        Some(f) => Some(Psr7TmpDir::new(Some(f))?),
        None => None,
    };
    let decode = |raw: &Json| -> Result<Value, String> {
        if let Some(rel) = raw
            .as_object()
            .and_then(|m| m.get("tmp_path"))
            .and_then(Json::as_str)
        {
            let p = tmp.as_ref().ok_or("tmp_path without tmp")?.path(rel);
            return Ok(Value::String(p.to_string_lossy().as_bytes().to_vec()));
        }
        value_in(raw)
    };
    let mut inst: Option<File> = None;
    if let Some(ctor_json) = input.get("ctor").and_then(Json::as_array) {
        let ctor: Vec<Value> = ctor_json.iter().map(decode).collect::<Result<_, _>>()?;
        match File::new(&ctor, false) {
            Ok(f) => inst = Some(f),
            Err(e) => return Ok(json!({"ctor": [e.class, e.message]})),
        }
    }
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let args: Vec<Value> = op[1..].iter().map(decode).collect::<Result<_, _>>()?;
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        match method {
            "getJsonSchema" => results.push(reply(Ok(Value::Array(File::get_json_schema())))),
            "fromArray" => results.push(reply(
                File::from_array(&arg(0)).and_then(|f| f.to_array().map(Value::Array)),
            )),
            "isArrayShape" => results.push(reply(File::is_array_shape(&arg(0)).map(Value::Bool))),
            "isUrl" => results.push(reply(File::is_url_method(&arg(0)).map(Value::Bool))),
            "convertFileToBase64" => {
                results.push(reply(File::convert_file_to_base64_method(&arg(0))));
            }
            "determineMimeType" => match File::determine_mime_type_method(&args) {
                Ok(m) => {
                    results.push(json!({"mime": value_out(&Value::String(m.to_string_bytes()))}))
                }
                Err(e) => results.push(thrown(&e)),
            },
            "detectAndProcessFile" => {
                let f = inst.as_mut().ok_or("no file instance")?;
                match f.detect_and_process_file_method(&args) {
                    Ok(()) => results.push(reply(Ok(Value::Null))),
                    Err(e) => results.push(thrown(&e)),
                }
            }
            "__clone" => {
                let f = inst.as_ref().ok_or("no file instance")?;
                let c = f.clone();
                match c.to_array() {
                    Ok(arr) => results.push(json!({
                        "clone": {
                            "same_mime": false,
                            "arr": value_out(&Value::Array(arr)),
                        }
                    })),
                    Err(e) => results.push(thrown(&e)),
                }
            }
            "getFileType" => {
                let f = inst.as_ref().ok_or("no file instance")?;
                results.push(json!({"enum": value_out(&f.get_file_type().dump())}));
            }
            "getMimeTypeObject" => {
                let f = inst.as_ref().ok_or("no file instance")?;
                results.push(json!({"mime": value_out(&Value::String(f.get_mime_type_object().to_string_bytes()))}));
            }
            "isInline" => results.push(reply(Ok(Value::Bool(
                inst.as_ref().ok_or("no file")?.is_inline(),
            )))),
            "isRemote" => results.push(reply(Ok(Value::Bool(
                inst.as_ref().ok_or("no file")?.is_remote(),
            )))),
            "getUrl" => results.push(reply(Ok(inst.as_ref().ok_or("no file")?.get_url()))),
            "getBase64Data" => {
                results.push(reply(Ok(inst.as_ref().ok_or("no file")?.get_base64_data())));
            }
            "getDataUri" => results.push(reply(Ok(inst.as_ref().ok_or("no file")?.get_data_uri()))),
            "getMimeType" => {
                results.push(reply(Ok(inst.as_ref().ok_or("no file")?.get_mime_type())))
            }
            "isVideo" => results.push(reply(Ok(Value::Bool(
                inst.as_ref().ok_or("no file")?.is_video(),
            )))),
            "isImage" => results.push(reply(Ok(Value::Bool(
                inst.as_ref().ok_or("no file")?.is_image(),
            )))),
            "isAudio" => results.push(reply(Ok(Value::Bool(
                inst.as_ref().ok_or("no file")?.is_audio(),
            )))),
            "isText" => results.push(reply(Ok(Value::Bool(
                inst.as_ref().ok_or("no file")?.is_text(),
            )))),
            "isDocument" => results.push(reply(Ok(Value::Bool(
                inst.as_ref().ok_or("no file")?.is_document(),
            )))),
            "isMimeType" => {
                let f = inst.as_ref().ok_or("no file")?;
                results.push(reply(f.is_mime_type(&arg(0)).map(Value::Bool)));
            }
            "toArray" => {
                let f = inst.as_ref().ok_or("no file")?;
                results.push(reply(f.to_array().map(Value::Array)));
            }
            "jsonSerialize" => {
                let f = inst.as_ref().ok_or("no file")?;
                results.push(reply(f.json_serialize()));
            }
            other => return Err(format!("unknown ai_file op {other}")),
        }
    }
    Ok(json!({"results": results}))
}

/// One program over `WordPress\AiClient\Providers\Models\DTO\ModelConfig`.
fn ai_model_config_program(input: &Json) -> Result<Json, String> {
    use wprs_http_client::ai_client::model_config::ModelConfig;
    use wprs_http_client::ai_client::tools::{FunctionDeclaration, WebSearch};
    let mut cfg = ModelConfig::default();
    let dump_enum = |e: &wprs_http_client::ai_client::enums::EnumInstance| json!({"enum": value_out(&e.dump())});
    let mut results = Vec::new();
    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let method = op[0].as_str().ok_or("op name")?;
        let raw_args = &op[1..];
        let decode_plain = || -> Result<Vec<Value>, String> {
            raw_args.iter().map(value_in).collect::<Result<_, _>>()
        };
        match method {
            "setFunctionDeclarations" => {
                let Some(first) = raw_args.first() else {
                    results.push(thrown(&Thrown {
                        class: "TypeError",
                        message: format!(
                            "{}::setFunctionDeclarations(): Argument #1 ($functionDeclarations) must be of type array, null given",
                            ModelConfig::CLASS
                        ),
                    }));
                    continue;
                };
                let Some(entries) = first.get("array").and_then(Json::as_array) else {
                    let v = value_in(first)?;
                    results.push(thrown(&Thrown {
                        class: "TypeError",
                        message: format!(
                            "{}::setFunctionDeclarations(): Argument #1 ($functionDeclarations) must be of type array, {} given",
                            ModelConfig::CLASS,
                            wprs_http_client::requests::zend_type(&v)
                        ),
                    }));
                    continue;
                };
                let mut is_list = true;
                let mut decls = Vec::with_capacity(entries.len());
                for (i, pair) in entries.iter().enumerate() {
                    let pair = pair.as_array().ok_or("fn_decl entry")?;
                    let k = value_in(&pair[0])?;
                    if !matches!(k, Value::Int(n) if n == i as i64) {
                        is_list = false;
                    }
                    if let Some(fd_args) = pair[1].get("ai_fn_decl").and_then(Json::as_array) {
                        let a: Vec<Value> =
                            fd_args.iter().map(value_in).collect::<Result<_, _>>()?;
                        let fd = FunctionDeclaration::new(&a, false).map_err(|e| e.message)?;
                        decls.push(fd);
                    }
                }
                results.push(reply(
                    cfg.set_function_declarations_raw(is_list, decls)
                        .map(|()| Value::Null),
                ));
            }
            "setWebSearch" => {
                let first = raw_args.first();
                if let Some(ws_args) = first
                    .and_then(|v| v.get("ai_web_search"))
                    .and_then(Json::as_array)
                {
                    let a: Vec<Value> = ws_args.iter().map(value_in).collect::<Result<_, _>>()?;
                    let ws = WebSearch::new(&a).map_err(|e| e.message)?;
                    cfg.set_web_search(ws);
                    results.push(reply(Ok(Value::Null)));
                } else {
                    let v = match first {
                        Some(r) => value_in(r)?,
                        None => Value::Null,
                    };
                    results.push(thrown(&Thrown {
                        class: "TypeError",
                        message: format!(
                            "{}::setWebSearch(): Argument #1 ($webSearch) must be of type {}, {} given",
                            ModelConfig::CLASS,
                            WebSearch::CLASS,
                            wprs_http_client::requests::zend_type(&v)
                        ),
                    }));
                }
            }
            "getOutputModalities" => match cfg.get_output_modalities() {
                Some(list) => {
                    let enums: Vec<Json> = list.iter().map(dump_enum).collect();
                    results.push(json!({"enums": enums}));
                }
                None => results.push(json!({"ok": Json::Null})),
            },
            "getFunctionDeclarations" => match cfg.get_function_declarations() {
                Some(list) => {
                    let fns: Vec<Json> = list
                        .iter()
                        .map(|f| value_out(&Value::Array(f.to_array())))
                        .collect();
                    results.push(json!({"fns": fns}));
                }
                None => results.push(json!({"ok": Json::Null})),
            },
            "getWebSearch" => match cfg.get_web_search() {
                Some(ws) => results.push(json!({"ws": value_out(&Value::Array(ws.to_array()))})),
                None => results.push(json!({"ok": Json::Null})),
            },
            "getOutputFileType" => match cfg.get_output_file_type() {
                Some(e) => results.push(dump_enum(e)),
                None => results.push(json!({"ok": Json::Null})),
            },
            "getOutputMediaOrientation" => match cfg.get_output_media_orientation() {
                Some(e) => results.push(dump_enum(e)),
                None => results.push(json!({"ok": Json::Null})),
            },
            "__clone" => {
                let c = cfg.clone();
                let same_ws = cfg.get_web_search().map(|_| false);
                let same_fd0 = cfg
                    .get_function_declarations()
                    .filter(|l| !l.is_empty())
                    .map(|_| false);
                results.push(json!({
                    "clone": {
                        "same_ws": same_ws,
                        "same_fd0": same_fd0,
                        "arr": value_out(&Value::Array(c.to_array())),
                    }
                }));
            }
            _ => {
                let args = decode_plain()?;
                let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
                let res: Result<Value, Thrown> = match method {
                    "getJsonSchema" => Ok(Value::Array(ModelConfig::get_json_schema())),
                    "fromArray" => {
                        ModelConfig::from_array(&arg(0)).map(|m| Value::Array(m.to_array()))
                    }
                    "isArrayShape" => ModelConfig::is_array_shape(&arg(0)).map(Value::Bool),
                    "toArray" => Ok(Value::Array(cfg.to_array())),
                    "jsonSerialize" => Ok(cfg.json_serialize()),
                    "validateMediaOrientationAspectRatioCompatibility" => {
                        match (
                            cfg.get_output_media_orientation(),
                            cfg.output_media_aspect_ratio.as_deref(),
                        ) {
                            (Some(o), Some(ar)) => {
                                ModelConfig::validate_media_orientation_aspect_ratio_compatibility(
                                    o, ar,
                                )
                                .map(|()| Value::Null)
                            }
                            _ => Ok(Value::Null),
                        }
                    }
                    "setOutputModalities" => {
                        cfg.set_output_modalities(&arg(0)).map(|()| Value::Null)
                    }
                    "setSystemInstruction" => cfg
                        .set_system_instruction(&arg(0), false)
                        .map(|()| Value::Null),
                    "getSystemInstruction" => Ok(cfg.get_system_instruction()),
                    "setCandidateCount" => cfg
                        .set_candidate_count(&arg(0), false)
                        .map(|()| Value::Null),
                    "getCandidateCount" => Ok(cfg.get_candidate_count()),
                    "setMaxTokens" => cfg.set_max_tokens(&arg(0), false).map(|()| Value::Null),
                    "getMaxTokens" => Ok(cfg.get_max_tokens()),
                    "setTemperature" => cfg.set_temperature(&arg(0), false).map(|()| Value::Null),
                    "getTemperature" => Ok(cfg.get_temperature()),
                    "setTopP" => cfg.set_top_p(&arg(0), false).map(|()| Value::Null),
                    "getTopP" => Ok(cfg.get_top_p()),
                    "setTopK" => cfg.set_top_k(&arg(0), false).map(|()| Value::Null),
                    "getTopK" => Ok(cfg.get_top_k()),
                    "setStopSequences" => cfg.set_stop_sequences(&arg(0)).map(|()| Value::Null),
                    "getStopSequences" => Ok(cfg.get_stop_sequences()),
                    "setPresencePenalty" => cfg
                        .set_presence_penalty(&arg(0), false)
                        .map(|()| Value::Null),
                    "getPresencePenalty" => Ok(cfg.get_presence_penalty()),
                    "setFrequencyPenalty" => cfg
                        .set_frequency_penalty(&arg(0), false)
                        .map(|()| Value::Null),
                    "getFrequencyPenalty" => Ok(cfg.get_frequency_penalty()),
                    "setLogprobs" => cfg.set_logprobs(&arg(0), false).map(|()| Value::Null),
                    "getLogprobs" => Ok(cfg.get_logprobs()),
                    "setTopLogprobs" => cfg.set_top_logprobs(&arg(0), false).map(|()| Value::Null),
                    "getTopLogprobs" => Ok(cfg.get_top_logprobs()),
                    "setOutputFileType" => cfg.set_output_file_type(&arg(0)).map(|()| Value::Null),
                    "setOutputMimeType" => cfg
                        .set_output_mime_type(&arg(0), false)
                        .map(|()| Value::Null),
                    "getOutputMimeType" => Ok(cfg.get_output_mime_type()),
                    "setOutputSchema" => cfg.set_output_schema(&arg(0)).map(|()| Value::Null),
                    "getOutputSchema" => Ok(cfg.get_output_schema()),
                    "setOutputMediaOrientation" => cfg
                        .set_output_media_orientation(&arg(0))
                        .map(|()| Value::Null),
                    "setOutputMediaAspectRatio" => cfg
                        .set_output_media_aspect_ratio(&arg(0), false)
                        .map(|()| Value::Null),
                    "getOutputMediaAspectRatio" => Ok(cfg.get_output_media_aspect_ratio()),
                    "setOutputSpeechVoice" => cfg
                        .set_output_speech_voice(&arg(0), false)
                        .map(|()| Value::Null),
                    "getOutputSpeechVoice" => Ok(cfg.get_output_speech_voice()),
                    "setCustomOption" => cfg
                        .set_custom_option(&arg(0), &arg(1))
                        .map(|()| Value::Null),
                    "setCustomOptions" => cfg.set_custom_options(&arg(0)).map(|()| Value::Null),
                    "getCustomOptions" => Ok(cfg.get_custom_options()),
                    other => return Err(format!("unknown ai_model_config op {other}")),
                };
                results.push(reply(res));
            }
        }
    }
    Ok(json!({"results": results}))
}

/// Summary of an object value for the ai_http programs: class plus properties (keys sorted).
fn ai_http_summary(v: &Value) -> Value {
    match v {
        Value::Object { class, properties } => {
            if class == wprs_http_client::simplepie::http_response::PSR_DOUBLE_CLASS {
                return Value::Array(properties.clone());
            }
            if class == wprs_http_client::ai_client::prompt_builder::REGISTRY_CLASS
                || class == wprs_http_client::simplepie::parser::PARSER_CLASS
            {
                let mut out = PhpArray::new();
                out.insert(
                    Key::from_bytes(b"class".to_vec()),
                    Value::String(class.as_bytes().to_vec()),
                );
                out.insert(
                    Key::from_bytes(b"props".to_vec()),
                    Value::Array(PhpArray::new()),
                );
                return Value::Array(out);
            }
            let mut items: Vec<(Key, Value)> = properties
                .iter()
                .map(|(k, v)| (k.clone(), ai_http_summary(v)))
                .collect();
            items.sort_by_key(|a| key_bytes(&a.0));
            let mut props = PhpArray::new();
            for (k, v) in items {
                props.insert(k, v);
            }
            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"class".to_vec()),
                Value::String(class.as_bytes().to_vec()),
            );
            out.insert(Key::from_bytes(b"props".to_vec()), Value::Array(props));
            Value::Array(out)
        }
        Value::Array(a) => {
            let mut out = PhpArray::new();
            for (k, v) in a.iter() {
                out.insert(k.clone(), ai_http_summary(v));
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

fn key_bytes(k: &Key) -> Vec<u8> {
    match k {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::String(s) => s.clone(),
    }
}

thread_local! {
    /// The scratch directory of the program being replayed (`files` input), if any.
    static AI_HTTP_TMP: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Replaces the scratch directory path with `{TMP}` in every string of a value.
fn ai_http_scrub(v: &Value) -> Value {
    let Some(tmp) = AI_HTTP_TMP.with(|t| t.borrow().clone()) else {
        return v.clone();
    };
    let needle = tmp.to_string_lossy().into_owned().into_bytes();
    fn walk(v: &Value, needle: &[u8]) -> Value {
        match v {
            Value::String(s) => {
                let mut out = Vec::new();
                let mut i = 0;
                while i < s.len() {
                    if s[i..].starts_with(needle) {
                        out.extend_from_slice(b"{TMP}");
                        i += needle.len();
                    } else {
                        out.push(s[i]);
                        i += 1;
                    }
                }
                Value::String(out)
            }
            Value::Array(a) => {
                let mut out = PhpArray::new();
                for (k, x) in a.iter() {
                    out.insert(k.clone(), walk(x, needle));
                }
                Value::Array(out)
            }
            other => other.clone(),
        }
    }
    walk(v, &needle)
}

/// One ai_http argument: object references, PSR-7 requests and throwables resolve here,
/// arrays decode element by element, everything else is a plain tagged value.
fn ai_http_decode(
    raw: &Json,
    objs: &std::collections::HashMap<String, Value>,
    psr: &mut Vec<wprs_http_client::psr7_message::Message>,
) -> Result<Value, String> {
    use wprs_http_client::psr7_message::Message;
    if let Some(name) = raw.get("ref").and_then(Json::as_str) {
        return Ok(objs.get(name).cloned().unwrap_or(Value::Null));
    }
    if let Some(rel) = raw.get("tmp_path").and_then(Json::as_str) {
        let dir = AI_HTTP_TMP
            .with(|t| t.borrow().clone())
            .ok_or("tmp_path without files")?;
        return Ok(Value::String(
            dir.join(rel).to_string_lossy().as_bytes().to_vec(),
        ));
    }
    if let Some(items) = raw.get("array").and_then(Json::as_array) {
        let mut out = PhpArray::new();
        for pair in items {
            let pair = pair.as_array().ok_or("array pair")?;
            let k = value_in(pair.first().ok_or("array key")?)?;
            let key = match k {
                Value::Int(i) => Key::Int(i),
                other => Key::from_bytes(other.to_string_bytes()),
            };
            out.insert(
                key,
                ai_http_decode(pair.get(1).ok_or("array value")?, objs, psr)?,
            );
        }
        return Ok(Value::Array(out));
    }
    if let Some(parts) = raw.get("psr_request").and_then(Json::as_array) {
        let args: Vec<Value> = parts.iter().map(value_in).collect::<Result<_, _>>()?;
        let m = Message::new_request(&args).map_err(|e| e.message)?;
        psr.push(m);
        let mut props = PhpArray::new();
        props.insert(
            Key::from_bytes(b"idx".to_vec()),
            Value::Int(psr.len() as i64 - 1),
        );
        return Ok(Value::Object {
            class: "psr_request".to_owned(),
            properties: props,
        });
    }
    if let Some(parts) = raw.get("psr_response").and_then(Json::as_array) {
        use wprs_http_client::simplepie::http_response::{PSR_DOUBLE_CLASS, response_shape};
        let args: Vec<Value> = parts.iter().map(value_in).collect::<Result<_, _>>()?;
        let m = Message::new_response(&args).map_err(|e| e.message)?;
        let Value::Array(shape) = response_shape(&m) else {
            return Err("response shape".into());
        };
        return Ok(Value::Object {
            class: PSR_DOUBLE_CLASS.to_owned(),
            properties: shape,
        });
    }
    if raw.get("psr_response_plain").is_some() {
        return Ok(Value::Object {
            class: "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Response".to_owned(),
            properties: PhpArray::new(),
        });
    }
    if let Some(pair) = raw.get("throwable").and_then(Json::as_array) {
        let cls = pair
            .first()
            .and_then(Json::as_str)
            .ok_or("throwable class")?;
        let msg = value_in(pair.get(1).ok_or("throwable message")?)?;
        let mut props = PhpArray::new();
        props.insert(Key::from_bytes(b"message".to_vec()), msg);
        return Ok(Value::Object {
            class: cls.to_owned(),
            properties: props,
        });
    }
    value_in(raw)
}

/// One program over the php-ai-client `Providers\Http` classes.
fn ai_http_program(input: &Json) -> Result<Json, String> {
    use std::collections::HashMap;
    use wprs_http_client::ai_client::http as h;
    use wprs_http_client::psr7_message::Message;

    let mut objs: HashMap<String, Value> = HashMap::new();
    let mut psr: Vec<Message> = Vec::new();
    let mut results = Vec::new();
    let tmp = match input.get("files").and_then(Json::as_object) {
        Some(f) => Some(Psr7TmpDir::new(Some(f))?),
        None => None,
    };
    AI_HTTP_TMP.with(|t| *t.borrow_mut() = tmp.as_ref().map(|d| d.0.clone()));

    for op in input.get("ops").and_then(Json::as_array).ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let kind = op[0].as_str().ok_or("op kind")?;
        let text = |i: usize| -> Result<&str, String> { op[i].as_str().ok_or("op name".into()) };

        // Decode arguments (ops[from..]) into PHP values.
        let decode = |from: usize,
                      objs: &HashMap<String, Value>,
                      psr: &mut Vec<Message>|
         -> Result<Vec<Value>, String> {
            op[from..]
                .iter()
                .map(|raw| ai_http_decode(raw, objs, psr))
                .collect()
        };

        let outcome: Result<Option<(Option<String>, Value)>, Thrown> = match kind {
            "new" => {
                let name = text(1)?.to_owned();
                let args = decode(3, &objs, &mut psr)?;
                let built = ai_http_new(text(2)?, &args);
                built.map(|v| {
                    objs.insert(name, v.clone());
                    Some((None, v))
                })
            }
            "clone" => match objs.get(text(2)?).cloned() {
                None => Err(Thrown {
                    class: "Error",
                    message: "__clone method called on non-object".to_owned(),
                }),
                Some(v) => match crate::ai_obj_vectors::clone_object(&v) {
                    Some(Err(e)) => Err(e),
                    Some(Ok(cloned)) => {
                        objs.insert(text(1)?.to_owned(), cloned.clone());
                        Ok(Some((None, cloned)))
                    }
                    None => {
                        objs.insert(text(1)?.to_owned(), v.clone());
                        Ok(Some((None, v)))
                    }
                },
            },
            "call" | "callto" => {
                let (dest, o) = if kind == "callto" {
                    (Some(text(1)?.to_owned()), 2)
                } else {
                    (None, 1)
                };
                let name = text(o)?.to_owned();
                let method = text(o + 1)?.to_owned();
                let args = decode(o + 2, &objs, &mut psr)?;
                match objs.get_mut(&name) {
                    None => Err(Thrown {
                        class: "Error",
                        message: format!("Call to a member function {method}() on null"),
                    }),
                    Some(obj) => ai_http_call(obj, &method, &args).map(|v| Some((dest, v))),
                }
            }
            "static" | "staticto" => {
                let (dest, o) = if kind == "staticto" {
                    (Some(text(1)?.to_owned()), 2)
                } else {
                    (None, 1)
                };
                let class = text(o)?.to_owned();
                let method = text(o + 1)?.to_owned();
                let args = decode(o + 2, &objs, &mut psr)?;
                ai_http_static(&class, &method, &args, &psr).map(|v| Some((dest, v)))
            }
            other => return Err(format!("unknown ai_http op {other}")),
        };
        match outcome {
            Ok(Some((dest, v))) => {
                if let (Some(d), Value::Object { .. }) = (dest, &v) {
                    objs.insert(d, v.clone());
                }
                results.push(json!({"ok": value_out(&ai_http_scrub(&ai_http_summary(&v)))}));
            }
            Ok(None) => results.push(json!({"ok": null})),
            Err(e) => {
                let scrubbed = ai_http_scrub(&Value::String(e.message.clone().into_bytes()));
                results.push(thrown(&Thrown {
                    class: e.class,
                    message: String::from_utf8_lossy(&scrubbed.to_string_bytes()).into_owned(),
                }));
            }
        }
        let _ = &h::CLIENT_EXCEPTION;
    }
    AI_HTTP_TMP.with(|t| *t.borrow_mut() = None);
    Ok(json!({"results": results}))
}

fn ai_http_new(class: &str, args: &[Value]) -> Result<Value, Thrown> {
    use wprs_http_client::ai_client::http as h;
    if let Some(r) = crate::ai_obj_vectors::new_object(class, args) {
        return r;
    }
    match class {
        "HeadersCollection" => h::HeadersCollection::new(args).map(|v| v.to_value()),
        "RequestOptions" => Ok(h::RequestOptions::default().to_value()),
        "Request" => h::Request::new(args, false).map(|v| v.to_value()),
        "Response" => h::Response::new(args, false).map(|v| v.to_value()),
        "ApiKeyRequestAuthentication" => {
            h::ApiKeyRequestAuthentication::new(args, false).map(|v| v.to_value())
        }
        other => Err(Thrown {
            class: "Error",
            message: format!("unknown class {other}"),
        }),
    }
}

fn bytes_or_null(v: Option<Vec<u8>>) -> Value {
    v.map_or(Value::Null, Value::String)
}

/// A call on a stored object: the value form is updated in place by mutators.
fn ai_http_call(obj: &mut Value, method: &str, args: &[Value]) -> Result<Value, Thrown> {
    use wprs_http_client::ai_client::http as h;
    let class = match obj {
        Value::Object { class, .. } => class.clone(),
        _ => String::new(),
    };
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let no_method = || Thrown {
        class: "Error",
        message: format!("Call to undefined method {class}::{method}()"),
    };
    if let Some(r) = crate::ai_obj_vectors::call_object(obj, &class, method, args) {
        return r;
    }
    match class.as_str() {
        h::HeadersCollection::CLASS => {
            let mut c = h::HeadersCollection::from_value(obj).ok_or_else(no_method)?;
            let r = match method {
                "get" => c.get(args),
                "getAll" => Ok(c.get_all()),
                "getAsString" => c.get_as_string(args),
                "has" => c.has(args).map(Value::Bool),
                "set" => c.set_value(&arg(0), &arg(1), false).map(|()| Value::Null),
                "withHeader" => c.with_header(&arg(0), &arg(1), false).map(|n| n.to_value()),
                _ => Err(no_method()),
            };
            *obj = c.to_value();
            r
        }
        h::RequestOptions::CLASS => {
            let mut o = h::RequestOptions::from_value(obj).ok_or_else(no_method)?;
            let r = match method {
                "setTimeout" => o.set_timeout(&arg(0), false).map(|()| Value::Null),
                "setConnectTimeout" => o.set_connect_timeout(&arg(0), false).map(|()| Value::Null),
                "setMaxRedirects" => o.set_max_redirects(&arg(0), false).map(|()| Value::Null),
                "getTimeout" => Ok(o.get_timeout()),
                "getConnectTimeout" => Ok(o.get_connect_timeout()),
                "allowsRedirects" => Ok(o.allows_redirects()),
                "getMaxRedirects" => Ok(o.get_max_redirects()),
                "toArray" => Ok(Value::Array(o.to_array())),
                "validateTimeout" => o.validate_timeout_method(args).map(|()| Value::Null),
                _ => Err(no_method()),
            };
            *obj = o.to_value();
            r
        }
        h::Request::CLASS => {
            let r = h::Request::from_value(obj).ok_or_else(no_method)?;
            match method {
                "getMethod" => Ok(r.get_method()),
                "getUri" => Ok(Value::String(r.get_uri())),
                "getHeaders" => Ok(r.get_headers()),
                "getHeader" => r.get_header(args),
                "getHeaderAsString" => r.get_header_as_string(args),
                "hasHeader" => r.has_header(args).map(Value::Bool),
                "getBody" => r.get_body().map(bytes_or_null),
                "getContentType" => r.get_content_type().map(bytes_or_null),
                "withHeader" => r.with_header(&arg(0), &arg(1), false).map(|n| n.to_value()),
                "withData" => Ok(r.with_data(&arg(0)).to_value()),
                "getData" => Ok(r.get_data()),
                "getOptions" => Ok(r.get_options()),
                "withOptions" => r.with_options(&arg(0)).map(|n| n.to_value()),
                "toArray" => r.to_array().map(Value::Array),
                _ => Err(no_method()),
            }
        }
        h::Response::CLASS => {
            let r = h::Response::from_value(obj).ok_or_else(no_method)?;
            match method {
                "getStatusCode" => Ok(Value::Int(r.get_status_code())),
                "getHeaders" => Ok(r.get_headers()),
                "getHeader" => r.get_header(args),
                "getHeaderAsString" => r.get_header_as_string(args),
                "getBody" => Ok(r.get_body()),
                "hasHeader" => r.has_header(args).map(Value::Bool),
                "isSuccessful" => Ok(Value::Bool(r.is_successful())),
                "getData" => Ok(r.get_data()),
                "toArray" => Ok(Value::Array(r.to_array())),
                _ => Err(no_method()),
            }
        }
        h::ApiKeyRequestAuthentication::CLASS => {
            let a = h::ApiKeyRequestAuthentication {
                api_key: match obj {
                    Value::Object { properties, .. } => properties
                        .get(&Key::from_bytes(b"apiKey".to_vec()))
                        .map(Value::to_string_bytes)
                        .unwrap_or_default(),
                    _ => Vec::new(),
                },
            };
            match method {
                "authenticateRequest" => a.authenticate_request(&arg(0)).map(|r| r.to_value()),
                "getApiKey" => Ok(Value::String(a.get_api_key())),
                "toArray" => Ok(Value::Array(a.to_array())),
                _ => Err(no_method()),
            }
        }
        h::CLIENT_EXCEPTION | h::NETWORK_EXCEPTION => {
            let e = ai_http_exception_from_value(obj);
            match method {
                "getRequest" => e.get_request().map(|r| r.to_value()),
                _ => Err(no_method()),
            }
        }
        _ => Err(no_method()),
    }
}

fn ai_http_exception_from_value(v: &Value) -> wprs_http_client::ai_client::http::HttpException {
    use wprs_http_client::ai_client::http as h;
    let (class, request) = match v {
        Value::Object { class, properties } => (
            class.clone(),
            properties
                .get(&Key::from_bytes(b"request".to_vec()))
                .and_then(h::Request::from_value),
        ),
        _ => (String::new(), None),
    };
    let class: &'static str = if class == h::NETWORK_EXCEPTION {
        h::NETWORK_EXCEPTION
    } else {
        h::CLIENT_EXCEPTION
    };
    h::HttpException {
        class,
        message: Vec::new(),
        code: 0,
        request,
        previous: None,
    }
}

fn ai_http_static(
    class: &str,
    method: &str,
    args: &[Value],
    psr: &[wprs_http_client::psr7_message::Message],
) -> Result<Value, Thrown> {
    use wprs_http_client::ai_client::http as h;
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let no_method = || Thrown {
        class: "Error",
        message: format!("Call to undefined method {class}::{method}()"),
    };
    let schema = |a: wprs_php::PhpArray| Ok(Value::Array(a));
    let psr_of = |v: &Value, f: &str, pos: usize, name: &str| -> Result<usize, Thrown> {
        match v {
            Value::Object { class, properties } if class == "psr_request" => properties
                .get(&Key::from_bytes(b"idx".to_vec()))
                .map(Value::to_int)
                .map(|i| i as usize)
                .ok_or_else(no_method),
            other => Err(Thrown {
                class: "TypeError",
                message: format!(
                    "{f}(): Argument #{pos} (${name}) must be of type WordPress\\AiClientDependencies\\Psr\\Http\\Message\\RequestInterface, {} given",
                    wprs_http_client::requests::zend_type(other)
                ),
            }),
        }
    };
    let exc = |r: Result<h::HttpException, Thrown>| r.map(|e| e.to_value());
    if let Some(r) = crate::ai_obj_vectors::static_call(class, method, args) {
        return r;
    }
    match (class, method) {
        ("RequestOptions", "fromArray") => {
            h::RequestOptions::from_array_value(&arg(0), false).map(|v| v.to_value())
        }
        ("RequestOptions", "getJsonSchema") => schema(h::RequestOptions::get_json_schema()),
        ("RequestOptions", "isArrayShape") => {
            h::RequestOptions::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("Request", "fromArray") => h::Request::from_array_value(&arg(0)).map(|v| v.to_value()),
        ("Request", "getJsonSchema") => schema(h::Request::get_json_schema()),
        ("Request", "isArrayShape") => h::Request::is_array_shape(&arg(0)).map(Value::Bool),
        ("Request", "fromPsrRequest") => {
            let i = psr_of(
                &arg(0),
                "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::fromPsrRequest",
                1,
                "psrRequest",
            )?;
            h::Request::from_psr_request(&psr[i]).map(|v| v.to_value())
        }
        ("Response", "fromArray") => h::Response::from_array_value(&arg(0)).map(|v| v.to_value()),
        ("Response", "getJsonSchema") => schema(h::Response::get_json_schema()),
        ("Response", "isArrayShape") => h::Response::is_array_shape(&arg(0)).map(Value::Bool),
        ("ApiKeyRequestAuthentication", "fromArray") => {
            h::ApiKeyRequestAuthentication::from_array_value(&arg(0)).map(|v| v.to_value())
        }
        ("ApiKeyRequestAuthentication", "getJsonSchema") => {
            schema(h::ApiKeyRequestAuthentication::get_json_schema())
        }
        ("ApiKeyRequestAuthentication", "isArrayShape") => {
            h::ApiKeyRequestAuthentication::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("ClientException", "fromClientErrorResponse") => {
            exc(h::client_exception_from_response(args))
        }
        ("ServerException", "fromServerErrorResponse") => {
            exc(h::server_exception_from_response(args))
        }
        ("RedirectException", "fromRedirectResponse") => {
            exc(h::redirect_exception_from_response(args))
        }
        ("ResponseException", "fromMissingData") => {
            exc(h::response_exception_from_missing_data(args))
        }
        ("ResponseException", "fromInvalidData") => {
            exc(h::response_exception_from_invalid_data(args))
        }
        ("NetworkException", "fromPsr18NetworkException") => {
            let f = format!("{}::fromPsr18NetworkException", h::NETWORK_EXCEPTION);
            let i = psr_of(&arg(0), &f, 1, "psrRequest")?;
            let (pc, pm) = match arg(1) {
                Value::Object { class, properties } if class != "psr_request" => (
                    class,
                    properties
                        .get(&Key::from_bytes(b"message".to_vec()))
                        .map(Value::to_string_bytes)
                        .unwrap_or_default(),
                ),
                other => {
                    return Err(Thrown {
                        class: "TypeError",
                        message: format!(
                            "{f}(): Argument #2 ($networkException) must be of type Throwable, {} given",
                            wprs_http_client::requests::zend_type(&other)
                        ),
                    });
                }
            };
            exc(h::network_exception_from_psr18(&psr[i], &pc, &pm))
        }
        ("ErrorMessageExtractor", "extractFromResponseData") => {
            Ok(h::extract_error_message_method(args))
        }
        ("ResponseUtil", "throwIfNotSuccessful") => h::throw_if_not_successful(args)
            .map(|()| Value::Null)
            .map_err(|e| e.to_thrown()),
        _ => Err(no_method()),
    }
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    if let Some(spec) = input.get("mailer") {
        return mailer_program(spec);
    }
    if let Some(spec) = input.get("dsn") {
        return dsn_program(spec);
    }
    if let Some(spec) = input.get("pop3") {
        return pop3_program(spec);
    }
    if let Some(spec) = input.get("byref") {
        return byref_program(function, spec);
    }
    if let Some(spec) = input.get("pclzip") {
        return pclzip_program(spec);
    }
    if let Some(spec) = input.get("flv") {
        return flv_program(spec);
    }
    if input.get("fn").is_some() {
        return pclzip_fn(function, input);
    }
    if input.get("mailexc").is_some() {
        return mailexc_program(input);
    }
    if input.get("ai_enum").is_some() {
        return ai_enum_program(input);
    }
    if input.get("ai_dto").is_some() {
        return ai_dto_program(input);
    }
    if input.get("ai_tok_exc").is_some() {
        return ai_tok_exc_program(input);
    }
    if input.get("ai_mime").is_some() {
        return ai_mime_program(input);
    }
    if input.get("ai_file").is_some() {
        return ai_file_program(input);
    }
    if input.get("ai_http").is_some() {
        return ai_http_program(input);
    }
    if input.get("ai_model_config").is_some() {
        return ai_model_config_program(input);
    }
    if input.get("sp_enclosure").is_some() {
        return sp_enclosure_program(input);
    }
    if input.get("psr7_server").is_some() {
        return psr7_server_program(input);
    }
    if input.get("psr7_stream").is_some() {
        return psr7_stream_program(input);
    }
    if input.get("psr7_upload").is_some() {
        return psr7_upload_program(input);
    }
    if input.get("psr7_factory").is_some() {
        return psr7_factory_program(input);
    }
    if input.get("psr7").is_some() {
        return psr7_program(input);
    }
    if input.get("uri").is_some() {
        return uri_program(input);
    }
    if input.get("spobj").is_some() {
        return spobj_program(input);
    }
    if input.get("sp").is_some() {
        return sp_iri_program(input);
    }
    if input.get("filtered").is_some() {
        return filtered_program(input);
    }
    if input.get("session").is_some() {
        return session_program(input);
    }
    if input.get("jar").is_some() {
        return jar_program(input);
    }
    if (input.get("args").is_some() && input.get("ops").is_some() && input.get("ctor").is_none())
        || input.get("parse").is_some()
        || input.get("pfh").is_some()
    {
        return cookie_program(input);
    }
    if input.get("exc").is_some()
        || input.get("get_class").is_some()
        || input.get("create").is_some()
        || input.get("response").is_some()
    {
        return misc_program(input);
    }
    if input.get("kind").is_some() {
        return object_program(input);
    }
    if input.get("ops").is_some() && input.get("ctor").is_some() {
        return iri_program(input);
    }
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
        name if name.starts_with("Misc::") => return misc(name, &args),
        name if name.starts_with("getid3_lib::") => return getid3(name, &args),
        name if (name.starts_with("getid3_") || name.starts_with("getID3::"))
            && name.contains("::") =>
        {
            return getid3_module(name, &args);
        }
        name if name.starts_with("PHPMailer::") => return phpmailer(name, input, &args),
        "Parser::prepareHeaders" => {
            let function = "SimplePie\\HTTP\\Parser::prepareHeaders";
            let headers = user_string(function, 1, "headers", &arg(0));
            let count = match args.get(1) {
                Some(v) => user_int(function, 2, "count", v),
                None => Ok(1),
            };
            reply(match (headers, count) {
                (Ok(h), Ok(c)) => wprs_http_client::simplepie::http_parser::prepare_headers(&h, c)
                    .map(Value::String),
                (Err(e), _) | (_, Err(e)) => Err(e),
            })
        }
        "IPv6::uncompress" => reply(ipv6::simplepie::uncompress(&arg(0)).map(text)),
        "IPv6::compress" => reply(ipv6::simplepie::compress(&arg(0)).map(text)),
        "IPv6::check_ipv6" => reply(ipv6::simplepie::check_ipv6(&arg(0)).map(Value::Bool)),
        "IPv6::checkIPv6" => reply(ipv6::simplepie::check_ipv6_alias(&arg(0)).map(Value::Bool)),
        "IPv6::split_v6_v4" => reply(ipv6::simplepie::compress(&arg(0)).map(text)),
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
        "IdnaEncoder::encode" => reply(idna::encode(&arg(0)).map(text)),
        "IdnaEncoder::to_ascii" => reply(idna::to_ascii(&arg(0).to_string_bytes()).map(text)),
        "IdnaEncoder::is_ascii" => {
            reply(Ok(Value::Bool(idna::is_ascii(&arg(0).to_string_bytes()))))
        }
        "IdnaEncoder::nameprep" => reply(Ok(text(idna::nameprep(&arg(0).to_string_bytes())))),
        "IdnaEncoder::utf8_to_codepoints" => reply(
            idna::utf8_to_codepoints(&arg(0).to_string_bytes()).map(|points| {
                let mut out = PhpArray::new();
                for (i, p) in points.into_iter().enumerate() {
                    out.insert(Key::Int(i as i64), Value::Int(p));
                }
                Value::Array(out)
            }),
        ),
        "IdnaEncoder::punycode_encode" => {
            reply(idna::punycode_encode(&arg(0).to_string_bytes()).map(text))
        }
        "IdnaEncoder::digit_to_char" => {
            reply(idna::digit_to_char(arg(0).to_int()).map(|b| text(vec![b])))
        }
        "IdnaEncoder::adapt" => {
            reply(idna::adapt(arg(0).to_int(), arg(1).to_int(), arg(2).to_bool()).map(Value::Float))
        }
        "Requests::flatten" => {
            let items = match arg(0) {
                Value::Object { class, properties }
                    if class == "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary" =>
                {
                    let data = properties
                        .get(&Key::from_bytes(b"data".to_vec()))
                        .cloned()
                        .unwrap_or(Value::Array(PhpArray::new()));
                    match Dictionary::new(false, &data) {
                        Ok(d) => d.get_all(),
                        Err(e) => return Ok(thrown(&e)),
                    }
                }
                Value::Object { class, .. } if class == "Wprs_Rq_Traversable" => {
                    Value::Array(PhpArray::new())
                }
                other => other,
            };
            reply(session::flatten(&items))
        }
        "Requests::decode_chunked" => {
            reply(Ok(text(session::decode_chunked(&arg(0).to_string_bytes()))))
        }
        "Requests::decompress" => reply(session::decompress(&arg(0)).map(text)),
        "Requests::compatible_gzinflate" => match arg(0) {
            Value::String(data) => reply(Ok(
                session::compatible_gzinflate(&data).map_or(Value::Bool(false), text)
            )),
            other => reply(Err(wprs_http_client::requests::invalid_argument(
                "WpOrg\\Requests\\Requests",
                "compatible_gzinflate",
                1,
                "$gz_data",
                "string",
                &other,
            ))),
        },
        "Requests::parse_response" => {
            let options = match arg(4) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            reply(
                session::parse_response(&arg(0).to_string_bytes(), &arg(1), &options)
                    .map(Value::Array),
            )
        }
        other => return Err(format!("unknown requests vector {other}")),
    })
}
