//! wprs: auto-vector

use crate::comment_api_vectors::{hex_bytes, hex_out};
use serde_json::{Value as Json, json};
use wprs_http_client::simplepie::cache::CallableNameFilter;
use wprs_http_client::simplepie::simple_pie::SimplePie;
use wprs_php::Value;

pub const NAMES: &[&str] = &["SimplePie\\SimplePie::get_cache_filename"];

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let callback = input["callback"].as_str().map(str::as_bytes);
    let mut feed = SimplePie::default();
    match input["api"].as_str() {
        Some("function") => feed.set_cache_name_function(callback).map_err(|error| error.message)?,
        Some("interface") => {
            let callback = callback.ok_or("expected callback name")?;
            let filter = CallableNameFilter::new(&[Value::String(callback.to_vec())])
                .map_err(|error| error.message)?;
            feed.set_cache_namefilter(Box::new(filter));
        }
        Some("default") => {}
        _ => return Err("expected cache name filter API".into()),
    }
    feed.force_feed = input["force"] == true;
    let name = hex_bytes(&input["name"])?;
    Ok(match feed.get_cache_filename(&name) {
        Ok(bytes) => json!({"bytes": hex_out(&bytes)}),
        Err(error) => json!({"thrown": [error.class, error.message]}),
    })
}
