//! Differential vector replay for `WpOrg\Requests\Transport`, `Curl`, and `Fsockopen`.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json, json};
use wprs_http_client::requests::{
    Thrown,
    transport::{CURL_7_16_2, CurlTransport, FsockopenTransport, Transport},
};
use wprs_php::{Key, PhpArray, Value};

fn json_to_php(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Array(items) => {
            let mut arr = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                arr.insert(Key::Int(i as i64), json_to_php(item));
            }
            Value::Array(arr)
        }
        Json::Object(map) => {
            let mut arr = PhpArray::new();
            for (k, val) in map {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), json_to_php(val));
            }
            Value::Array(arr)
        }
    }
}

fn php_to_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(bytes) => Json::String(String::from_utf8_lossy(bytes).into_owned()),
        Value::Array(arr) => {
            let is_list = arr
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, Key::Int(n) if *n == i as i64));
            if is_list {
                Json::Array(arr.iter().map(|(_, val)| php_to_json(val)).collect())
            } else {
                let mut m = Map::new();
                for (k, val) in arr.iter() {
                    let ks = match k {
                        Key::Int(n) => n.to_string(),
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    };
                    m.insert(ks, php_to_json(val));
                }
                Json::Object(m)
            }
        }
        Value::Object { class, .. } => Json::String(class.clone()),
    }
}

fn parse_caps(v: &Json) -> BTreeMap<String, bool> {
    let mut caps = BTreeMap::new();
    if let Some(obj) = v.as_object() {
        for (k, val) in obj {
            caps.insert(k.clone(), val.as_bool().unwrap_or(false));
        }
    }
    caps
}

pub fn replay(function: &str, prog: Json) -> Result<Json, Box<dyn std::error::Error>> {
    Ok(match replay_inner(function, &prog) {
        Ok(v) => v,
        Err(e) => json!({"exception": e.class, "message": e.message}),
    })
}

fn replay_inner(function: &str, prog: &Json) -> Result<Json, Thrown> {
    match function {
        "WpOrg\\Requests\\Transport::test" => {
            let caps = parse_caps(&prog["capabilities"]);
            let ok = if prog["transport"].as_str() == Some("curl") {
                <CurlTransport as Transport>::test(&caps)
            } else {
                <FsockopenTransport as Transport>::test(&caps)
            };
            Ok(json!({"implements": true, "ok": ok}))
        }

        "WpOrg\\Requests\\Transport::request" => {
            let url = json_to_php(&prog["url"]);
            let headers = json_to_php(&prog["headers"]);
            let data = json_to_php(&prog["data"]);
            let options = json_to_php(&prog["options"]);
            let res = if prog["transport"].as_str() == Some("curl") {
                let mut t = CurlTransport::new();
                <CurlTransport as Transport>::request(&mut t, &url, &headers, &data, &options)?
            } else {
                let mut t = FsockopenTransport::default();
                <FsockopenTransport as Transport>::request(&mut t, &url, &headers, &data, &options)?
            };
            Ok(json!({"result": php_to_json(&res)}))
        }

        "WpOrg\\Requests\\Transport::request_multiple" => {
            let reqs = json_to_php(&prog["requests"]);
            let opts = json_to_php(&prog["options"]);
            let res = if prog["transport"].as_str() == Some("curl") {
                let mut t = CurlTransport::new();
                <CurlTransport as Transport>::request_multiple(&mut t, &reqs, &opts)?
            } else {
                let mut t = FsockopenTransport::default();
                <FsockopenTransport as Transport>::request_multiple(&mut t, &reqs, &opts)?
            };
            Ok(json!({"result": php_to_json(&Value::Array(res))}))
        }

        "WpOrg\\Requests\\Transport\\Curl::__construct" => {
            let c = CurlTransport::new();
            Ok(json!({
                "has_version": c.version >= CURL_7_16_2,
                "headers": String::from_utf8_lossy(&c.headers),
                "response_data": String::from_utf8_lossy(&c.response_data),
            }))
        }

        "WpOrg\\Requests\\Transport\\Curl::__destruct" => {
            let mut c = CurlTransport::new();
            c.destruct();
            Ok(json!({"ok": true}))
        }

        "WpOrg\\Requests\\Transport\\Curl::test" => {
            let caps = parse_caps(&prog["capabilities"]);
            Ok(json!({"ok": CurlTransport::test_capabilities(&caps)}))
        }

        "WpOrg\\Requests\\Transport\\Curl::format_get" => {
            let url = prog["url"].as_str().unwrap_or("");
            let data = json_to_php(&prog["data"]);
            Ok(json!({"url": CurlTransport::format_get(url, &data)}))
        }

        "WpOrg\\Requests\\Transport\\Curl::get_expect_header" => {
            let val = match prog["kind"].as_str().unwrap_or("str") {
                "str" => {
                    let n = prog["len"].as_u64().unwrap_or(0) as usize;
                    Value::String(vec![b'a'; n])
                }
                "arr" => {
                    let mut arr = PhpArray::new();
                    if let Some(sizes) = prog["sizes"].as_array() {
                        for (i, s) in sizes.iter().enumerate() {
                            arr.insert(
                                Key::Int(i as i64),
                                Value::String(vec![b'b'; s.as_u64().unwrap_or(0) as usize]),
                            );
                        }
                    }
                    Value::Array(arr)
                }
                _ => {
                    let mut inner = PhpArray::new();
                    if let Some(sizes) = prog["sizes"].as_array() {
                        for (i, s) in sizes.iter().enumerate() {
                            inner.insert(
                                Key::Int(i as i64),
                                Value::String(vec![b'c'; s.as_u64().unwrap_or(0) as usize]),
                            );
                        }
                    }
                    let mut outer = PhpArray::new();
                    outer.insert(Key::from_bytes(b"outer".to_vec()), Value::Array(inner));
                    Value::Array(outer)
                }
            };
            Ok(json!({"expect": CurlTransport::get_expect_header(&val)}))
        }

        "WpOrg\\Requests\\Transport\\Curl::stream_headers" => {
            let mut c = CurlTransport::new();
            let mut lens = Vec::new();
            if let Some(chunks) = prog["chunks"].as_array() {
                for ch in chunks {
                    lens.push(c.stream_headers(ch.as_str().unwrap_or("").as_bytes()));
                }
            }
            Ok(json!({
                "lens": lens,
                "headers": String::from_utf8_lossy(&c.headers),
            }))
        }

        "WpOrg\\Requests\\Transport\\Curl::stream_body" => {
            let mut c = CurlTransport::new();
            c.response_byte_limit = prog["limit"].as_i64();
            let mut lens = Vec::new();
            if let Some(chunks) = prog["chunks"].as_array() {
                for ch in chunks {
                    lens.push(c.stream_body(ch.as_str().unwrap_or("").as_bytes()));
                }
            }
            Ok(json!({
                "lens": lens,
                "data": String::from_utf8_lossy(&c.response_data),
                "bytes": c.response_bytes,
            }))
        }

        "WpOrg\\Requests\\Transport\\Curl::process_response" => {
            let mut c = CurlTransport::new();
            c.headers = prog["headers"].as_str().unwrap_or("").as_bytes().to_vec();
            let mut opts = PhpArray::new();
            opts.insert(
                Key::from_bytes(b"blocking".to_vec()),
                Value::Bool(prog["blocking"].as_bool().unwrap_or(true)),
            );
            let res =
                c.process_response(prog["response"].as_str().unwrap_or("").as_bytes(), &opts)?;
            Ok(json!({"result": php_to_json(&res)}))
        }

        "WpOrg\\Requests\\Transport\\Curl::setup_handle" => {
            let mut c = CurlTransport::new();
            let headers = match json_to_php(&prog["headers"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let opts = match json_to_php(&prog["options"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            c.setup_handle(
                prog["url"].as_str().unwrap_or(""),
                &headers,
                &json_to_php(&prog["data"]),
                &opts,
            )?;
            Ok(json!({"ok": true}))
        }

        "WpOrg\\Requests\\Transport\\Curl::get_subrequest_handle" => {
            let mut c = CurlTransport::new();
            let headers = match json_to_php(&prog["headers"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let opts = match json_to_php(&prog["options"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            c.get_subrequest_handle(
                prog["url"].as_str().unwrap_or(""),
                &headers,
                &json_to_php(&prog["data"]),
                &opts,
            )?;
            Ok(json!({"is_handle": true}))
        }

        "WpOrg\\Requests\\Transport\\Curl::request" => {
            let mut c = CurlTransport::new();
            let res = c.request(
                &json_to_php(&prog["url"]),
                &json_to_php(&prog["headers"]),
                &json_to_php(&prog["data"]),
                &json_to_php(&prog["options"]),
            )?;
            Ok(json!({"result": php_to_json(&res)}))
        }

        "WpOrg\\Requests\\Transport\\Curl::request_multiple" => {
            let mut c = CurlTransport::new();
            let res = c.request_multiple(
                &json_to_php(&prog["requests"]),
                &json_to_php(&prog["options"]),
            )?;
            Ok(json!({"result": php_to_json(&Value::Array(res))}))
        }

        "WpOrg\\Requests\\Transport\\Fsockopen::test" => {
            let caps = parse_caps(&prog["capabilities"]);
            Ok(json!({"ok": FsockopenTransport::test_capabilities(&caps)}))
        }

        "WpOrg\\Requests\\Transport\\Fsockopen::accept_encoding" => {
            Ok(json!({"encoding": FsockopenTransport::accept_encoding()}))
        }

        "WpOrg\\Requests\\Transport\\Fsockopen::format_get" => {
            let parts = match json_to_php(&prog["parts"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let data = json_to_php(&prog["data"]);
            Ok(json!({"path": FsockopenTransport::format_get(&parts, &data)}))
        }

        "WpOrg\\Requests\\Transport\\Fsockopen::connect_error_handler" => {
            let mut f = FsockopenTransport::default();
            let mut rets = Vec::new();
            if let Some(calls) = prog["calls"].as_array() {
                for call in calls {
                    let errno = call[0].as_i64().unwrap_or(0);
                    let errstr = call[1].as_str().unwrap_or("");
                    rets.push(f.connect_error_handler(errno, errstr));
                }
            }
            Ok(json!({"rets": rets, "error": f.connect_error}))
        }

        "WpOrg\\Requests\\Transport\\Fsockopen::verify_certificate_from_context" => {
            let mut f = FsockopenTransport::default();
            if let Some(errs) = prog["errors"].as_array() {
                for call in errs {
                    let errno = call[0].as_i64().unwrap_or(0);
                    let errstr = call[1].as_str().unwrap_or("");
                    f.connect_error_handler(errno, errstr);
                }
            }
            let ok =
                f.verify_certificate_from_context(prog["host"].as_str().unwrap_or(""), false)?;
            Ok(json!({"ok": ok}))
        }

        "WpOrg\\Requests\\Transport\\Fsockopen::request" => {
            let mut f = FsockopenTransport::default();
            let res = f.request(
                &json_to_php(&prog["url"]),
                &json_to_php(&prog["headers"]),
                &json_to_php(&prog["data"]),
                &json_to_php(&prog["options"]),
            )?;
            Ok(json!({"result": php_to_json(&res)}))
        }

        "WpOrg\\Requests\\Transport\\Fsockopen::request_multiple" => {
            let mut f = FsockopenTransport::default();
            let res = f.request_multiple(
                &json_to_php(&prog["requests"]),
                &json_to_php(&prog["options"]),
            )?;
            Ok(json!({"result": php_to_json(&Value::Array(res))}))
        }

        other => Err(Thrown {
            class: "RuntimeException",
            message: format!("Unknown function: {other}"),
        }),
    }
}
