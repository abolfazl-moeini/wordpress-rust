//! wprs: auto-vector

use serde_json::{Value as Json, json};
use wprs_http_client::simplepie::iri::Iri;
use wprs_php::Value;

pub const NAMES: &[&str] = &["SimplePie\\IRI::__destruct"];

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let value = input["iri"]
        .as_str()
        .map_or(Value::Null, |iri| Value::String(iri.as_bytes().to_vec()));
    let iri = Iri::new(&value).map_err(|error| error.message)?;
    let encode = |value: Option<Vec<u8>>| {
        value.map(|bytes| json!({ "bytes": bytes.iter().map(|b| format!("{b:02x}")).collect::<String>() }))
    };
    let before = encode(iri.get_iri());
    iri.destruct();
    Ok(json!({ "before": before, "after": encode(iri.get_iri()) }))
}
