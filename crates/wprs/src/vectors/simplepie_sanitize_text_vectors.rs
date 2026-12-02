//! wprs: auto-vector

use crate::comment_api_vectors::{hex_bytes, hex_out};
use serde_json::Value as Json;
use wprs_http_client::simplepie::sanitize::Sanitize;

pub const NAMES: &[&str] = &["SimplePie\\Sanitize::sanitize"];

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let data = hex_bytes(&input["data"])?;
    let kind = input["type"].as_i64().ok_or("expected construct type")?;
    let base = input["base"].as_str().ok_or("expected base URL")?.as_bytes();
    let output = Sanitize::new().sanitize(&data, kind, base).map_err(|error| error.message)?;
    Ok(hex_out(&output))
}
