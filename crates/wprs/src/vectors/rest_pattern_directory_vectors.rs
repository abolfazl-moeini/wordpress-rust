//! wprs: auto-vector
//! Differential golden vector for `WP_REST_Pattern_Directory_Controller::get_items`
//! (`GET /wp/v2/pattern-directory/patterns`).

use serde_json::{Value as J, json};
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::pattern_directory::{build_api_url, build_query_args, get_transient_key};

pub const NAMES: &[&str] = &["WP_REST_Pattern_Directory_Controller::get_items"];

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

pub fn replay(function: &str, input: J) -> Result<J, Box<dyn std::error::Error>> {
    if function != "WP_REST_Pattern_Directory_Controller::get_items" {
        return Err(format!("unknown pattern_directory vector: {function}").into());
    }
    let params = match json_to_php(&input["params"]) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let locale = input["locale"].as_str().unwrap_or("en_US").as_bytes();
    let wp_version = input["wp_version"].as_str().unwrap_or("7.1.4");
    let query_args = build_query_args(&params, locale, wp_version);
    let transient_key = get_transient_key(&query_args);
    let api_url = build_api_url(&query_args).map_err(|e| format!("{e:?}"))?;
    let message = format!("User has blocked requests through HTTP to the URL: {api_url}.");
    Ok(json!({
        "status": 500,
        "code": "http_request_not_executed",
        "message": message,
        "transient_key": transient_key,
    }))
}
