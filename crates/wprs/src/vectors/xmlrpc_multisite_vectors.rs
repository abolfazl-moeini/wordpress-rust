//! wprs: auto-vector
//! Differential golden vector for `wp_xmlrpc_server::_multisite_getUsersBlogs`
//! (`wp-includes/class-wp-xmlrpc-server.php`).

use crate::xmlrpc::ixr_server::IxrError;
use crate::xmlrpc::server::WpXmlrpcServer;
use serde_json::{Value as J, json};
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &["wp_xmlrpc_server::_multisite_getUsersBlogs"];

fn json_to_php(v: &J) -> Value {
    match v {
        J::Null => Value::Null,
        J::Bool(b) => Value::Bool(*b),
        J::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        J::String(s) => Value::String(s.as_bytes().to_vec()),
        J::Array(items) => {
            let mut a = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                a.insert(Key::Int(i as i64), json_to_php(item));
            }
            Value::Array(a)
        }
        J::Object(map) => {
            let mut a = PhpArray::new();
            for (k, val) in map {
                a.insert(Key::String(k.as_bytes().to_vec()), json_to_php(val));
            }
            Value::Array(a)
        }
    }
}

fn php_to_json(v: &Value) -> J {
    match v {
        Value::Null => J::Null,
        Value::Bool(b) => J::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(b) => J::String(String::from_utf8_lossy(b).into_owned()),
        Value::Array(a) => {
            let is_list = a
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, Key::Int(n) if *n == i as i64));
            if is_list {
                J::Array(a.iter().map(|(_, v)| php_to_json(v)).collect())
            } else {
                let mut m = serde_json::Map::new();
                for (k, val) in a.iter() {
                    let ks = match k {
                        Key::Int(i) => i.to_string(),
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    };
                    m.insert(ks, php_to_json(val));
                }
                J::Object(m)
            }
        }
        Value::Object { .. } => J::Null,
    }
}

pub fn replay(function: &str, input: J) -> Result<J, Box<dyn std::error::Error>> {
    if function != "wp_xmlrpc_server::_multisite_getUsersBlogs" {
        return Err(format!("unknown xmlrpc_multisite vector: {function}").into());
    }
    if let Some(err_obj) = input.get("ixr_error").and_then(|v| v.as_object()) {
        let code = err_obj.get("code").and_then(|v| v.as_i64()).unwrap_or(403);
        let msg = err_obj
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let err = IxrError::new(code, msg);
        return Ok(json!({
            "error": {
                "code": err.code,
                "message": String::from_utf8_lossy(&err.message),
            }
        }));
    }
    let domain = input["domain"].as_str().unwrap_or("");
    let site_path = input["site_path"].as_str().unwrap_or("/");
    let http_host = input["http_host"].as_str().unwrap_or("");
    let request_uri = input["request_uri"].as_str().unwrap_or("");
    let blogs = json_to_php(&input["blogs"]);
    let out = WpXmlrpcServer::filter_multisite_users_blogs(
        domain,
        site_path,
        http_host,
        request_uri,
        blogs,
    );
    Ok(json!({ "blogs": php_to_json(&out) }))
}
