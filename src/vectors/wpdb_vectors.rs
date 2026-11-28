//! Development-only replay of the wpdb goldens.
use serde_json::{Value as Json, json};
use wprs_php::Value;
use wprs_php::wpdb;

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn replay(function: &str, input: Json) -> Result<Json, String> {
    let bytes = |key: &str| crate::url_vectors::bytes(&input[key]);
    let value = Value::from_json(input["value"].clone());
    let transport = |v: &Value| crate::url_vectors::transport(v);
    Ok(match function {
        "wpdb::prepare" => {
            let query = if input["query"].is_null() {
                None
            } else {
                Some(bytes("query")?)
            };
            let args: Vec<Value> = match input["mode"].as_str() {
                Some("array") => vec![Value::from_json(input["args"].clone())],
                _ => input["args"]
                    .as_array()
                    .map(|a| a.iter().map(|v| Value::from_json(v.clone())).collect())
                    .unwrap_or_default(),
            };
            let unsafe_params = input["unsafe"].as_bool().unwrap_or(true);
            match wpdb::prepare(query.as_deref(), &args, unsafe_params) {
                Ok(Some(q)) => json!(hex(q)),
                Ok(None) => Json::Null,
                Err(wpdb::PrepareError::ArgumentCount) => json!({"error": "ArgumentCountError"}),
                Err(wpdb::PrepareError::Value(_)) => json!({"error": "ValueError"}),
                Err(wpdb::PrepareError::Pcre(e)) => return Err(e),
            }
        }
        "wpdb::esc_like" => json!(hex(wpdb::esc_like(&bytes("text")?))),
        "wpdb::quote_identifier" => json!(hex(wpdb::quote_identifier(&bytes("text")?))),
        "wpdb::check_ascii" => json!(wpdb::check_ascii(&bytes("text")?)),
        "wpdb::get_table_from_query" => match wpdb::get_table_from_query(&bytes("query")?)? {
            Some(t) => json!(hex(t)),
            None => json!(false),
        },
        "wpdb::_real_escape" => transport(&Value::String(wpdb::real_escape(&value))),
        "wpdb::_escape" => transport(&wpdb::escape_deep(&value)),
        "wpdb::escape" => transport(&wpdb::escape_weak_deep(&value)),
        "wpdb::_weak_escape" => transport(&Value::String(wpdb::weak_escape(&value))),
        "wpdb::escape_by_ref" => transport(&wpdb::escape_by_ref(&value)),
        other => return Err(format!("unknown wpdb vector {other}")),
    })
}
