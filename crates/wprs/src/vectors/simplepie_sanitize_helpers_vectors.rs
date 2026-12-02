//! wprs: auto-vector

use crate::comment_api_vectors::hex_out;
use serde_json::{Value as Json, json};
use wprs_http_client::simplepie::sanitize::Sanitize;
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &["SimplePie\\Sanitize::preprocess"];

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut sanitizer = Sanitize::new();
    sanitizer.encode_instead_of_strip = input["encode"] == true;
    let html = input["html"].as_str().ok_or("expected HTML")?;
    let construct = input["type"].as_i64().ok_or("expected construct type")?;
    let mut captures = PhpArray::new();
    for (index, value) in input["captures"].as_array().ok_or("expected captures")?.iter().enumerate() {
        captures.insert(Key::Int(index as i64), value.as_str()
            .map_or(Value::Null, |text| Value::String(text.as_bytes().to_vec())));
    }
    Ok(json!({
        "document": hex_out(&Sanitize::preprocess(html.as_bytes(), construct)),
        "replacement": hex_out(&sanitizer.do_strip_htmltags(&captures)),
    }))
}
