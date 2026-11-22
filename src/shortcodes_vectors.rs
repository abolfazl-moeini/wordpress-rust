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

/// The golden's wprs_shortcode_echo() callback and the real KSES.
#[derive(Default)]
struct Echo {
    kses: crate::url_vectors::Context,
}
impl shortcodes::ShortcodeHost for Echo {
    fn tag(
        &mut self,
        subject: &[u8],
        g: &wprs_php::pcre::Groups,
    ) -> Result<Vec<u8>, wprs_feeds::FeedError> {
        let group = |i: usize| g.get(i).copied().flatten().map(|(a, b)| &subject[a..b]);
        let atts = shortcodes::shortcode_parse_atts(group(3).unwrap_or_default())?;
        let output = match atts.get(&Key::from_bytes(b"r".to_vec())) {
            Some(Value::String(r)) => r.clone(),
            _ => [
                &b"{"[..],
                group(2).unwrap_or_default(),
                b"|",
                if g.iter().rposition(Option::is_some) >= Some(5) {
                    group(5).unwrap_or_default()
                } else {
                    &b"~"[..]
                },
                b"}",
            ]
            .concat(),
        };
        // do_shortcode_tag(): $m[1] . callback output . $m[6].
        Ok([
            group(1).unwrap_or_default(),
            &output,
            group(6).unwrap_or_default(),
        ]
        .concat())
    }
    fn one_attr(&mut self, attr: &[u8], element: &[u8]) -> Result<Vec<u8>, wprs_feeds::FeedError> {
        wprs_formatting::kses::one_attr(&mut self.kses, attr, element)
            .map_err(|e| wprs_feeds::FeedError::Unsupported(e.to_string()))
    }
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
        "do_shortcodes_in_html_tags" => bytes(
            shortcodes::do_shortcodes_in_html_tags(
                &mut Echo::default(),
                &text()?,
                program["ignore_html"] == json!(true),
                &registered()?,
            )
            .map_err(err)?,
        ),
        "do_shortcode" => {
            let input = text()?;
            let tags = shortcodes::tags_present(&input, registered()?).map_err(err)?;
            // do_shortcode()'s early returns before the HTML pass.
            if !input.contains(&b'[') || tags.is_empty() {
                bytes(input)
            } else {
                let ignore_html = program["ignore_html"] == json!(true);
                bytes(
                    shortcodes::do_shortcode_tagged(
                        &mut Echo::default(),
                        &input,
                        ignore_html,
                        &tags,
                    )
                    .map_err(err)?,
                )
            }
        }
        _ => return Err(format!("Unknown shortcode function {function}")),
    })
}
