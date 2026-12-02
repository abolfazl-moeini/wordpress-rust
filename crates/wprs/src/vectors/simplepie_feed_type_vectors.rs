//! wprs: auto-vector

use crate::comment_api_vectors::hex_out;
use serde_json::{Value as Json, json};
use wprs_http_client::simplepie::parser::Parser;
use wprs_http_client::simplepie::simple_pie::SimplePie;
use wprs_php::storage::php_serialize;
use wprs_php::{PhpArray, Value};

pub const NAMES: &[&str] = &["SimplePie\\SimplePie::get_type"];

fn encode(tags: Option<PhpArray>) -> Result<Json, Box<dyn std::error::Error>> {
    let value = tags.map_or(Value::Null, Value::Array);
    let bytes = php_serialize(&value)?;
    Ok(hex_out(&bytes))
}

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let xml = input["xml"].as_str().ok_or("expected fixture XML")?;
    let namespace = input["namespace"].as_str().ok_or("expected namespace")?.as_bytes();
    let mut parser = Parser::new();
    if !parser.parse(&[
        Value::String(xml.as_bytes().to_vec()),
        Value::String(b"UTF-8".to_vec()),
    ]).map_err(|error| error.message)? {
        return Err(format!("fixture XML did not parse: {:?}", parser.get_error_string()).into());
    }
    let mut feed = SimplePie::from_parsed_data(parser.get_data());
    let feed_type = feed.get_type();
    let stored_type = feed.data.get_bytes(b"type").and_then(|value| match value {
        Value::Int(number) => Some(*number),
        _ => None,
    });
    Ok(json!({
        "type": feed_type,
        "stored_type": stored_type,
        "feed": encode(feed.get_feed_tags(namespace, b"title").cloned())?,
        "channel": encode(feed.get_channel_tags(namespace, b"title"))?,
        "image": encode(feed.get_image_tags(namespace, b"title"))?,
        "missing": encode(feed.get_channel_tags(namespace, b"missing"))?,
    }))
}
