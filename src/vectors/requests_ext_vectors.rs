//! Differential vector replay for `WpOrg\Requests` core classes, interfaces, and Session methods.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json, json};
use wprs_http_client::requests::{
    Thrown,
    core::{
        Auth, Autoload, Capability, CurlHandle, HookManager, MockTransport, Proxy as ProxyTrait,
        RecordedRequest, RequestsState, basic_curl_before_send, proxy_curl_before_send,
    },
    hooks::{Basic, Hooks, Proxy as ProxyHttp},
    session::Session,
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

fn thrown_json(e: Thrown) -> Json {
    json!({
        "exception": e.class,
        "message": e.message,
    })
}

fn dump_hooks(hooks: &Hooks) -> Json {
    let mut out = Map::new();
    if let Value::Array(raw) = hooks.dump() {
        for (hook_k, priorities) in raw.iter() {
            let hook_name = match hook_k {
                Key::Int(n) => n.to_string(),
                Key::String(b) => String::from_utf8_lossy(b).into_owned(),
            };
            let mut p_items: Vec<(String, Json)> = Vec::new();
            let mut is_list = true;
            if let Value::Array(p_arr) = priorities {
                for (idx, (prio_k, cbs)) in p_arr.iter().enumerate() {
                    let prio_s = match prio_k {
                        Key::Int(n) => {
                            if *n != idx as i64 {
                                is_list = false;
                            }
                            n.to_string()
                        }
                        Key::String(b) => {
                            let s = String::from_utf8_lossy(b).into_owned();
                            if s != idx.to_string() {
                                is_list = false;
                            }
                            s
                        }
                    };
                    let mut c_out = Vec::new();
                    if let Value::Array(cb_arr) = cbs {
                        for (_, cb) in cb_arr.iter() {
                            match cb {
                                Value::Array(pair) => {
                                    if let (
                                        Some(Value::Object { class, .. }),
                                        Some(Value::String(m)),
                                    ) = (pair.get(&Key::Int(0)), pair.get(&Key::Int(1)))
                                    {
                                        c_out.push(json!([
                                            class,
                                            String::from_utf8_lossy(m).into_owned()
                                        ]));
                                    } else {
                                        c_out.push(json!("callable"));
                                    }
                                }
                                Value::String(s) => {
                                    c_out.push(json!(String::from_utf8_lossy(s).into_owned()))
                                }
                                _ => c_out.push(json!("callable")),
                            }
                        }
                    }
                    p_items.push((prio_s, Json::Array(c_out)));
                }
            }
            let p_val = if is_list {
                Json::Array(p_items.into_iter().map(|(_, v)| v).collect())
            } else {
                Json::Object(p_items.into_iter().collect())
            };
            out.insert(hook_name, p_val);
        }
    }
    Json::Object(out)
}

fn dump_recorded(recorded: &[RecordedRequest]) -> Json {
    Json::Array(
        recorded
            .iter()
            .map(|r| {
                json!({
                    "url": String::from_utf8_lossy(&r.url),
                    "headers": php_to_json(&r.headers),
                    "data": php_to_json(&r.data),
                    "method": String::from_utf8_lossy(&r.method),
                    "data_format": String::from_utf8_lossy(&r.data_format),
                })
            })
            .collect(),
    )
}

fn parse_capabilities(v: &Json) -> BTreeMap<String, bool> {
    let mut caps = BTreeMap::new();
    if let Some(obj) = v.as_object() {
        for (k, val) in obj {
            caps.insert(k.clone(), val.as_bool().unwrap_or(false));
        }
    }
    caps
}

fn parse_responses(v: &Json) -> Vec<Vec<u8>> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|s| s.as_str().unwrap_or_default().as_bytes().to_vec())
                .collect()
        })
        .unwrap_or_default()
}

fn cb_obj(tag: &str) -> Value {
    let mut props = PhpArray::new();
    props.insert(
        Key::from_bytes(b"tag".to_vec()),
        Value::String(tag.as_bytes().to_vec()),
    );
    Value::Object {
        class: "Wprs_Rq_Cb".to_owned(),
        properties: props,
    }
}

pub fn replay(function: &str, prog: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let res = replay_inner(function, &prog);
    Ok(match res {
        Ok(val) => val,
        Err(thrown) => thrown_json(thrown),
    })
}

fn replay_inner(function: &str, prog: &Json) -> Result<Json, Thrown> {
    match function {
        "WpOrg\\Requests\\Capability" => Ok(json!({
            "ssl": Capability::SSL,
            "all": Capability::ALL,
        })),

        "WpOrg\\Requests\\Auth::register" => {
            let basic = Basic::new(&json_to_php(&prog["args"]))?;
            let mut hooks = Hooks::default();
            <Basic as Auth>::register(&basic, &mut hooks)?;
            Ok(json!({
                "implements": true,
                "hooks": dump_hooks(&hooks),
            }))
        }

        "WpOrg\\Requests\\Proxy::register" => {
            let proxy = ProxyHttp::new(&json_to_php(&prog["args"]))?;
            let mut hooks = Hooks::default();
            <ProxyHttp as ProxyTrait>::register(&proxy, &mut hooks)?;
            Ok(json!({
                "implements": true,
                "hooks": dump_hooks(&hooks),
            }))
        }

        "WpOrg\\Requests\\HookManager::register" => {
            let mut hooks = Hooks::default();
            <Hooks as HookManager>::register(
                &mut hooks,
                &json_to_php(&prog["hook"]),
                &cb_obj("cb"),
                &json_to_php(&prog["priority"]),
            )?;
            Ok(json!({
                "implements": true,
                "hooks": dump_hooks(&hooks),
            }))
        }

        "WpOrg\\Requests\\HookManager::dispatch" => {
            let mut hooks = Hooks::default();
            if let Some(regs) = prog["register"].as_array() {
                for (idx, spec) in regs.iter().enumerate() {
                    let tag = format!("cb{idx}");
                    <Hooks as HookManager>::register(
                        &mut hooks,
                        &json_to_php(&spec[0]),
                        &cb_obj(&tag),
                        &json_to_php(&spec[1]),
                    )?;
                }
            }
            let (ok, called) = <Hooks as HookManager>::dispatch(
                &mut hooks,
                &json_to_php(&prog["dispatch"]),
                &json_to_php(&prog["params"]),
            )?;
            let calls: Vec<Json> = called
                .into_iter()
                .map(|(cb, params)| {
                    let tag = match cb {
                        Value::Object { properties, .. } => properties
                            .get(&Key::from_bytes(b"tag".to_vec()))
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default(),
                        _ => String::new(),
                    };
                    let p: Vec<Json> = params.iter().map(php_to_json).collect();
                    json!([tag, p])
                })
                .collect();
            Ok(json!({
                "implements": true,
                "result": ok,
                "calls": calls,
            }))
        }

        "WpOrg\\Requests\\Auth\\Basic::curl_before_send" => {
            let basic = Basic::new(&json_to_php(&prog["args"]))?;
            match prog["handle"].as_str().unwrap_or("") {
                "curl" => {
                    let mut ch = CurlHandle::default();
                    basic_curl_before_send(&basic, &Value::Null, Some(&mut ch))?;
                    Ok(json!({
                        "ok": true,
                        "auth": php_to_json(&basic.get_auth_string()),
                    }))
                }
                "null" => {
                    basic_curl_before_send(&basic, &Value::Null, None)?;
                    Ok(json!({"ok": true}))
                }
                _ => {
                    basic_curl_before_send(&basic, &Value::Int(42), None)?;
                    Ok(json!({"ok": true}))
                }
            }
        }

        "WpOrg\\Requests\\Proxy\\Http::curl_before_send" => {
            let proxy = ProxyHttp::new(&json_to_php(&prog["args"]))?;
            match prog["handle"].as_str().unwrap_or("") {
                "curl" => {
                    let mut ch = CurlHandle::default();
                    proxy_curl_before_send(&proxy, &Value::Null, Some(&mut ch))?;
                    Ok(json!({
                        "ok": true,
                        "proxy": php_to_json(&proxy.proxy),
                        "use_auth": proxy.use_authentication.to_bool(),
                    }))
                }
                "null" => {
                    proxy_curl_before_send(&proxy, &Value::Null, None)?;
                    Ok(json!({"ok": true}))
                }
                _ => {
                    proxy_curl_before_send(&proxy, &Value::String(b"not-a-handle".to_vec()), None)?;
                    Ok(json!({"ok": true}))
                }
            }
        }

        "WpOrg\\Requests\\Autoload::register" => {
            let mut registered = false;
            Autoload::register(&mut registered);
            Ok(json!({"defined": registered}))
        }

        "WpOrg\\Requests\\Autoload::load" => {
            let class_name = prog["class"].as_str().unwrap_or("");
            Ok(json!({"loaded": Autoload::load(class_name)}))
        }

        "WpOrg\\Requests\\Requests::__construct" => Ok(json!({"private": true})),

        "WpOrg\\Requests\\Requests::add_transport" => {
            let mut state = RequestsState::default();
            state.add_transport(prog["transport"].as_str().unwrap_or(""));
            Ok(json!({"transports": state.transports}))
        }

        "WpOrg\\Requests\\Requests::get_transport_class" => {
            let mut state = RequestsState::default();
            let caps = parse_capabilities(&prog["capabilities"]);
            Ok(json!({"class": state.get_transport_class(&caps)}))
        }

        "WpOrg\\Requests\\Requests::get_transport" => {
            let mut state = RequestsState::default();
            let caps = parse_capabilities(&prog["capabilities"]);
            let cls = state.get_transport(&caps)?;
            Ok(json!({"class": cls}))
        }

        "WpOrg\\Requests\\Requests::has_capabilities" => {
            let mut state = RequestsState::default();
            let caps = parse_capabilities(&prog["capabilities"]);
            Ok(json!({"has": state.has_capabilities(&caps)}))
        }

        "WpOrg\\Requests\\Requests::get_certificate_path" => {
            let mut state = RequestsState::default();
            if prog.get("op").and_then(Json::as_str) == Some("default_suffix") {
                let p = String::from_utf8_lossy(&state.get_certificate_path().to_string_bytes())
                    .into_owned();
                return Ok(json!({
                    "ends_with_cacert": p.ends_with("wp-includes/Requests/src/../certificates/cacert.pem")
                }));
            }
            state.set_certificate_path(&json_to_php(&prog["set"]))?;
            Ok(json!({"path": php_to_json(&state.get_certificate_path())}))
        }

        "WpOrg\\Requests\\Requests::set_certificate_path" => {
            let mut state = RequestsState::default();
            state.set_certificate_path(&json_to_php(&prog["path"]))?;
            Ok(json!({"path": php_to_json(&state.get_certificate_path())}))
        }

        "WpOrg\\Requests\\Requests::get_default_options" => {
            let mut state = RequestsState::default();
            state.set_certificate_path(&Value::String(b"/etc/ssl/cacert.pem".to_vec()))?;
            let multi = prog["multirequest"].as_bool().unwrap_or(false);
            let opts = state.get_default_options(multi);
            Ok(json!({"options": php_to_json(&Value::Array(opts))}))
        }

        "WpOrg\\Requests\\Requests::set_defaults" => {
            let mut state = RequestsState::default();
            state.set_certificate_path(&Value::String(b"/etc/ssl/cacert.pem".to_vec()))?;
            let defaults = state.get_default_options(false);
            let extra = match json_to_php(&prog["options"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let mut options = wprs_http_client::requests::session::array_merge(&defaults, &extra);
            let mut url = json_to_php(&prog["url"]);
            let mut headers = Value::Array(PhpArray::new());
            let mut data = Value::Array(PhpArray::new());
            let mut req_type = json_to_php(&prog["type"]);
            let hooks = RequestsState::set_defaults(
                &mut url,
                &mut headers,
                &mut data,
                &mut req_type,
                &mut options,
            )?;
            let key = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
            let obj_or_val = |v: Option<&Value>| match v {
                Some(Value::Object { class, .. }) => Json::String(class.clone()),
                Some(other) => php_to_json(other),
                None => Json::Null,
            };
            Ok(json!({
                "url": php_to_json(&url),
                "type": php_to_json(&req_type),
                "data_format": php_to_json(options.get(&key("data_format")).unwrap_or(&Value::Null)),
                "auth_class": obj_or_val(options.get(&key("auth"))),
                "proxy_class": obj_or_val(options.get(&key("proxy"))),
                "cookies_class": obj_or_val(options.get(&key("cookies"))),
                "hooks": dump_hooks(&hooks),
            }))
        }

        "WpOrg\\Requests\\Requests::request" => {
            let state = RequestsState::default();
            let mut tr = MockTransport::new(parse_responses(&prog["responses"]));
            let resp = state.request(
                &json_to_php(&prog["url"]),
                &json_to_php(&prog["headers"]),
                &json_to_php(&prog["data"]),
                &json_to_php(&prog["type"]),
                &json_to_php(&prog["options"]),
                &mut tr,
            )?;
            Ok(json!({
                "response": php_to_json(&Value::Array(resp)),
                "recorded": dump_recorded(&tr.recorded),
            }))
        }

        "WpOrg\\Requests\\Requests::get"
        | "WpOrg\\Requests\\Requests::head"
        | "WpOrg\\Requests\\Requests::delete"
        | "WpOrg\\Requests\\Requests::trace" => {
            let state = RequestsState::default();
            let mut tr = MockTransport::new(parse_responses(&prog["responses"]));
            let url = json_to_php(&prog["url"]);
            let headers = json_to_php(&prog["headers"]);
            let options = json_to_php(&prog["options"]);
            let resp = match function {
                "WpOrg\\Requests\\Requests::get" => state.get(&url, &headers, &options, &mut tr)?,
                "WpOrg\\Requests\\Requests::head" => {
                    state.head(&url, &headers, &options, &mut tr)?
                }
                "WpOrg\\Requests\\Requests::delete" => {
                    state.delete(&url, &headers, &options, &mut tr)?
                }
                _ => state.trace(&url, &headers, &options, &mut tr)?,
            };
            Ok(json!({
                "response": php_to_json(&Value::Array(resp)),
                "recorded": dump_recorded(&tr.recorded),
            }))
        }

        "WpOrg\\Requests\\Requests::post"
        | "WpOrg\\Requests\\Requests::put"
        | "WpOrg\\Requests\\Requests::options"
        | "WpOrg\\Requests\\Requests::patch" => {
            let state = RequestsState::default();
            let mut tr = MockTransport::new(parse_responses(&prog["responses"]));
            let url = json_to_php(&prog["url"]);
            let headers = json_to_php(&prog["headers"]);
            let data = json_to_php(&prog["data"]);
            let options = json_to_php(&prog["options"]);
            let resp = match function {
                "WpOrg\\Requests\\Requests::post" => {
                    state.post(&url, &headers, &data, &options, &mut tr)?
                }
                "WpOrg\\Requests\\Requests::put" => {
                    state.put(&url, &headers, &data, &options, &mut tr)?
                }
                "WpOrg\\Requests\\Requests::options" => {
                    state.options(&url, &headers, &data, &options, &mut tr)?
                }
                _ => state.patch(&url, &headers, &data, &options, &mut tr)?,
            };
            Ok(json!({
                "response": php_to_json(&Value::Array(resp)),
                "recorded": dump_recorded(&tr.recorded),
            }))
        }

        "WpOrg\\Requests\\Requests::parse_multiple" => {
            let state = RequestsState::default();
            let raw = prog["raw"].as_str().unwrap_or("").as_bytes();
            let req = match json_to_php(&prog["request"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let result = match state.parse_multiple(raw, &req, None) {
                Ok(resp) => php_to_json(&Value::Array(resp)),
                Err(thrown) => thrown_json(thrown),
            };
            Ok(json!({"result": result}))
        }

        "WpOrg\\Requests\\Requests::request_multiple" => {
            let state = RequestsState::default();
            let mut tr = MockTransport::new(parse_responses(&prog["responses"]));
            let resps = state.request_multiple(
                &json_to_php(&prog["requests"]),
                &json_to_php(&prog["options"]),
                &mut tr,
            )?;
            Ok(json!({
                "responses": php_to_json(&Value::Array(resps)),
                "recorded": dump_recorded(&tr.recorded),
            }))
        }

        "WpOrg\\Requests\\Session::request" => {
            let state = RequestsState::default();
            let mut tr = MockTransport::new(parse_responses(&prog["responses"]));
            let sess = Session::new(
                &json_to_php(&prog["base_url"]),
                &json_to_php(&prog["base_headers"]),
                &json_to_php(&prog["base_data"]),
                &json_to_php(&prog["base_options"]),
            )?;
            let resp = sess.request(
                &state,
                &json_to_php(&prog["url"]),
                &json_to_php(&prog["headers"]),
                &json_to_php(&prog["data"]),
                &json_to_php(&prog["type"]),
                &json_to_php(&prog["options"]),
                &mut tr,
            )?;
            Ok(json!({
                "response": php_to_json(&Value::Array(resp)),
                "recorded": dump_recorded(&tr.recorded),
            }))
        }

        "WpOrg\\Requests\\Session::get"
        | "WpOrg\\Requests\\Session::head"
        | "WpOrg\\Requests\\Session::delete" => {
            let state = RequestsState::default();
            let mut tr = MockTransport::new(parse_responses(&prog["responses"]));
            let sess = Session::new(
                &json_to_php(&prog["base_url"]),
                &json_to_php(&prog["base_headers"]),
                &Value::Array(PhpArray::new()),
                &Value::Array(PhpArray::new()),
            )?;
            let url = json_to_php(&prog["url"]);
            let headers = json_to_php(&prog["headers"]);
            let options = json_to_php(&prog["options"]);
            let resp = match function {
                "WpOrg\\Requests\\Session::get" => {
                    sess.get_req(&state, &url, &headers, &options, &mut tr)?
                }
                "WpOrg\\Requests\\Session::head" => {
                    sess.head(&state, &url, &headers, &options, &mut tr)?
                }
                _ => sess.delete(&state, &url, &headers, &options, &mut tr)?,
            };
            Ok(json!({
                "response": php_to_json(&Value::Array(resp)),
                "recorded": dump_recorded(&tr.recorded),
            }))
        }

        "WpOrg\\Requests\\Session::post"
        | "WpOrg\\Requests\\Session::put"
        | "WpOrg\\Requests\\Session::patch" => {
            let state = RequestsState::default();
            let mut tr = MockTransport::new(parse_responses(&prog["responses"]));
            let sess = Session::new(
                &json_to_php(&prog["base_url"]),
                &json_to_php(&prog["base_headers"]),
                &Value::Array(PhpArray::new()),
                &Value::Array(PhpArray::new()),
            )?;
            let url = json_to_php(&prog["url"]);
            let headers = json_to_php(&prog["headers"]);
            let data = json_to_php(&prog["data"]);
            let options = json_to_php(&prog["options"]);
            let resp = match function {
                "WpOrg\\Requests\\Session::post" => {
                    sess.post(&state, &url, &headers, &data, &options, &mut tr)?
                }
                "WpOrg\\Requests\\Session::put" => {
                    sess.put(&state, &url, &headers, &data, &options, &mut tr)?
                }
                _ => sess.patch(&state, &url, &headers, &data, &options, &mut tr)?,
            };
            Ok(json!({
                "response": php_to_json(&Value::Array(resp)),
                "recorded": dump_recorded(&tr.recorded),
            }))
        }

        "WpOrg\\Requests\\Session::request_multiple" => {
            let state = RequestsState::default();
            let mut tr = MockTransport::new(parse_responses(&prog["responses"]));
            let sess = Session::new(
                &json_to_php(&prog["base_url"]),
                &json_to_php(&prog["base_headers"]),
                &Value::Array(PhpArray::new()),
                &Value::Array(PhpArray::new()),
            )?;
            let resps = sess.request_multiple(
                &state,
                &json_to_php(&prog["requests"]),
                &json_to_php(&prog["options"]),
                &mut tr,
            )?;
            Ok(json!({
                "responses": php_to_json(&Value::Array(resps)),
                "recorded": dump_recorded(&tr.recorded),
            }))
        }

        other => Err(Thrown {
            class: "RuntimeException",
            message: format!("Unknown function: {other}"),
        }),
    }
}
