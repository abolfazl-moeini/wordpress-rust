//! wprs: auto-vector

use serde_json::{Value as Json, json};
use wprs_http_client::simplepie::item::Item;
use wprs_http_client::simplepie::registry::Registry;
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &["SimplePie\\RegistryAware::set_registry"];

fn text(value: &str) -> Value {
    Value::String(value.as_bytes().to_vec())
}

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut registry = Registry::default();
    if input["custom"] == true
        && !registry
            .register(&[text("SimplePie\\Author"), text("Wprs_Sp_Sub_Author")])
            .map_err(|error| error.message)?
    {
        return Err("could not register fixture author".into());
    }
    let kind = input["type"].as_str().ok_or("expected SimplePie class")?;
    let feed = Value::Object {
        class: "SimplePie\\SimplePie".to_owned(),
        properties: PhpArray::new(),
    };
    let empty = Value::Array(PhpArray::new());
    let mut params = PhpArray::new();
    match kind {
        "Item" => {
            params.insert(Key::Int(0), feed);
            params.insert(Key::Int(1), empty);
        }
        "Source" => {
            let item = Item::new(&[feed, empty.clone()]).map_err(|error| error.message)?;
            params.insert(Key::Int(0), item.to_value());
            params.insert(Key::Int(1), empty);
        }
        _ => {}
    }
    let Value::Object { class, properties } = registry
        .create(&[text(&format!("SimplePie\\{kind}")), Value::Array(params)])
        .map_err(|error| error.message)?
    else {
        return Err("registry did not create an object".into());
    };
    let injected = properties.get_bytes(b"registry").ok_or("missing registry field")?;
    let Value::Object { class: registry_class, .. } = injected else {
        return Err("injected registry is not an object".into());
    };
    let author = Registry::from_value(injected)
        .ok_or("invalid injected registry")?
        .get_class(&text("SimplePie\\Author"))
        .map_err(|error| error.message)?;
    Ok(json!({
        "class": class,
        "registry": registry_class,
        "author": String::from_utf8(author.to_string_bytes())?,
    }))
}
