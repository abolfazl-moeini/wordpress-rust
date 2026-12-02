//! wprs: auto-vector

use crate::comment_api_vectors::hex_out;
use serde_json::{Value as Json, json};
use wprs_http_client::simplepie::simple_pie::SimplePie;
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &["SimplePie\\SimplePie::get_language"];

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut feed = SimplePie::default();
    feed.set_raw_data(input["xml"].as_str().ok_or("expected metadata XML")?.as_bytes().to_vec());
    if !feed.init_raw_data(0, 0).map_err(|error| error.message)? {
        return Err("metadata fixture did not parse".into());
    }
    if let Some(language) = input["content_language"].as_str() {
        let mut headers = PhpArray::new();
        headers.insert(Key::from_bytes(b"content-language".to_vec()), Value::String(language.as_bytes().to_vec()));
        feed.data.insert(Key::from_bytes(b"headers".to_vec()), Value::Array(headers));
    }
    let title = feed.get_title().map_err(|error| error.message)?;
    let language = feed.get_language().map_err(|error| error.message)?;
    let image_title = feed.get_image_title().map_err(|error| error.message)?;
    let initial_encoding = feed.get_encoding();
    feed.set_output_encoding(input["encoding"].as_str().ok_or("expected encoding")?.as_bytes())
        .map_err(|error| error.message)?;
    Ok(json!({
        "title": title.as_deref().map(hex_out),
        "language": language.as_deref().map(hex_out),
        "image_title": image_title.as_deref().map(hex_out),
        "width": feed.get_image_width(),
        "height": feed.get_image_height(),
        "initial_encoding": String::from_utf8(initial_encoding)?,
        "encoding": String::from_utf8(feed.get_encoding())?,
    }))
}
