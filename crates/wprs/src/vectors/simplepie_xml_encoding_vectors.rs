//! wprs: auto-vector

use serde_json::{Value, json};
use wprs_http_client::simplepie::misc::xml_encoding;

pub const NAMES: &[&str] = &["SimplePie\\Misc::xml_encoding"];

pub fn replay(_: &str, input: Value) -> Result<Value, Box<dyn std::error::Error>> {
    let hex = input["xml"].as_str().ok_or("expected XML bytes in hex")?;
    if !hex.len().is_multiple_of(2) || !hex.is_ascii() {
        return Err("invalid XML hex".into());
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|position| u8::from_str_radix(&hex[position..position + 2], 16))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!(xml_encoding(&bytes)
        .iter()
        .map(|encoding| encoding.iter().map(|b| format!("{b:02x}")).collect::<String>())
        .collect::<Vec<_>>()))
}
