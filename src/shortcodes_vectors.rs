//! Development replay for the pure shortcodes.php helpers in
//! `wprs_feeds::content::shortcodes`.
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use wprs_feeds::content::shortcodes;
use wprs_php::{Key, PhpArray, Value};

fn hex(value: &Json) -> Result<Vec<u8>, String> {
    let input = value.as_str().ok_or("Missing hex input")?;
    if !input.is_ascii() || input.len() % 2 != 0 {
        return Err("Invalid hex input".into());
    }
    (0..input.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&input[i..i + 2], 16).map_err(|_| "Invalid hex input".into()))
        .collect()
}

fn list(value: &Json) -> Result<Vec<Vec<u8>>, String> {
    value
        .as_array()
        .ok_or("Missing tag list")?
        .iter()
        .map(hex)
        .collect()
}

fn bytes(value: Vec<u8>) -> Json {
    transport(&Value::String(value))
}

pub fn replay(function: &str, program: Json) -> Result<Json, String> {
    let text = || hex(&program["hex"]);
    let registered = || list(&program["registered"]);
    let err = |e: wprs_feeds::FeedError| e.to_string();
    Ok(match function {
        "get_shortcode_regex" => bytes(shortcodes::get_shortcode_regex_source(&list(
            &program["tagnames"],
        )?)),
        "get_shortcode_atts_regex" => bytes(shortcodes::SHORTCODE_ATTS_REGEX.to_vec()),
        "shortcode_parse_atts" => transport(&Value::Array(
            shortcodes::shortcode_parse_atts(&text()?).map_err(err)?,
        )),
        "unescape_invalid_shortcodes" => bytes(shortcodes::unescape_invalid_shortcodes(&text()?)),
        "get_shortcode_tags_in_content" => {
            let mut out = PhpArray::new();
            let tags =
                shortcodes::get_shortcode_tags_in_content(&text()?, &registered()?).map_err(err)?;
            for (i, tag) in tags.into_iter().enumerate() {
                out.insert(Key::Int(i as i64), Value::String(tag));
            }
            transport(&Value::Array(out))
        }
        "has_shortcode" => json!(
            shortcodes::has_shortcode(&text()?, &hex(&program["tag"])?, &registered()?)
                .map_err(err)?
        ),
        "strip_shortcodes" => {
            let input = text()?;
            let registered = registered()?;
            // strip_shortcodes()'s early returns before the tag filter.
            if !input.contains(&b'[') {
                bytes(input)
            } else {
                bytes(shortcodes::strip_shortcodes_tagged(&input, &registered).map_err(err)?)
            }
        }
        _ => return Err(format!("Unknown shortcode function {function}")),
    })
}
