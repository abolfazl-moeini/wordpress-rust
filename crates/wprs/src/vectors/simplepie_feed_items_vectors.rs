//! wprs: auto-vector

use crate::comment_api_vectors::hex_out;
use serde_json::{Value as Json, json};
use wprs_http_client::simplepie::{item::Item, simple_pie::SimplePie};
use wprs_php::Value;

pub const NAMES: &[&str] = &["SimplePie\\SimplePie::get_items"];

fn view(mut item: Item) -> Result<Json, Box<dyn std::error::Error>> {
    let id = item.get_id(&[]).map_err(|error| error.message)?;
    let date = item.get_date(&[Value::String(b"U".to_vec())]).map_err(|error| error.message)?;
    let enclosure = match item.get_enclosure(&[]).map_err(|error| error.message)? {
        Value::Object { properties, .. } => properties.get_bytes(b"link")
            .map(|value| String::from_utf8_lossy(&value.to_string_bytes()).into_owned()),
        _ => None,
    };
    Ok(json!({
        "id": hex_out(&id.to_string_bytes()),
        "date": match date { Value::Int(date) => Some(date), _ => None },
        "enclosure": enclosure,
    }))
}

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut feed = SimplePie::default();
    feed.enable_order_by_date(input["order"] == true);
    feed.set_raw_data(input["xml"].as_str().ok_or("expected item XML")?.as_bytes().to_vec());
    if !feed.init_raw_data(0, 0).map_err(|error| error.message)? {
        return Err("item fixture did not parse".into());
    }
    let mut all = feed.get_items(0, 0).map_err(|error| error.message)?;
    let comparison = if let [a, b, ..] = all.as_mut_slice() {
        Some(SimplePie::sort_items(a, b).map_err(|error| error.message)?)
    } else {
        None
    };
    let integer = |key: &str| input[key].as_i64().ok_or("expected item index or count");
    let items = feed.get_items(integer("start")?, integer("end")?)
        .map_err(|error| error.message)?.into_iter().map(view).collect::<Result<Vec<_>, _>>()?;
    let item = feed.get_item(integer("key")?).map_err(|error| error.message)?.map(view).transpose()?;
    let quantity = feed.get_item_quantity(integer("max")?).map_err(|error| error.message)?;
    Ok(json!({"items": items, "item": item, "quantity": quantity, "comparison": comparison}))
}
