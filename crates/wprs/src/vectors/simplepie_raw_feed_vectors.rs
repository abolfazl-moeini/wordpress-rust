//! wprs: auto-vector

use crate::comment_api_vectors::{hex_bytes, hex_out};
use serde_json::{Value as Json, json};
use wprs_http_client::simplepie::simple_pie::SimplePie;
use wprs_php::Value;
use wprs_php::storage::php_serialize;

pub const NAMES: &[&str] = &["SimplePie\\SimplePie::init"];

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut feed = SimplePie::default();
    let initial_raw = match feed.get_raw_data() { Value::String(bytes) => hex_out(bytes), _ => Json::Null };
    if !input["xml"].is_null() {
        feed.set_raw_data(hex_bytes(&json!({"hex": input["xml"]}))?);
    }
    let input_encoding = input["override"]
        .as_str()
        .map_or(Value::Bool(false), |label| Value::String(label.as_bytes().to_vec()));
    feed.set_input_encoding(&input_encoding);
    let success = feed.init_raw_data(1764000000, 1763000000).map_err(|error| error.message)?;
    Ok(json!({
        "success": success,
        "initial_raw": initial_raw,
        "raw": match feed.get_raw_data() { Value::String(bytes) => hex_out(bytes), _ => Json::Null },
        "error": feed.error().map(hex_out),
        "data": hex_out(&php_serialize(&Value::Array(feed.data))?),
    }))
}
