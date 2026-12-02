//! wprs: auto-vector

use serde_json::{Value as Json, json};
use wprs_http_client::simplepie::simple_pie::SimplePie;

pub const NAMES: &[&str] = &["SimplePie\\SimplePie::get_latitude"];

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut feed = SimplePie::default();
    feed.set_raw_data(input["xml"].as_str().ok_or("expected geodata fixture XML")?.as_bytes().to_vec());
    if !feed.init_raw_data(0, 0).map_err(|error| error.message)? {
        return Err("geodata fixture did not parse".into());
    }
    Ok(json!([feed.get_latitude(), feed.get_longitude()]))
}
