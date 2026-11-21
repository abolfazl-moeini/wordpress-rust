//! blocks/button.php, cover.php and list.php render callbacks.
use crate::ThemeError;
use crate::blocks::attribute;
use wprs_blocks::Block;
use wprs_html::tag_processor::{Attribute, AttributeValue, Query, TagProcessor};
use wprs_php::Value;

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

/// PHP `(float)` of a leading numeric string, printed as PHP prints floats.
fn float_text(value: &[u8]) -> Result<String, ThemeError> {
    let text = String::from_utf8_lossy(value);
    let trimmed = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let end = trimmed
        .char_indices()
        .take_while(|(i, c)| c.is_ascii_digit() || *c == '.' || (*i == 0 && matches!(c, '-' | '+')))
        .map(|(i, c)| i + c.len_utf8())
        .last()
        .unwrap_or(0);
    let number: f64 = trimmed[..end].parse().unwrap_or(0.0);
    if !number.is_finite() || number.abs() >= 1e15 {
        return unsupported("button width out of float formatting range");
    }
    if number == number.trunc() {
        Ok(format!("{}", number as i64))
    } else {
        Ok(format!("{number}"))
    }
}

/// render_block_core_button.
pub fn render(block: &Block, content: &[u8]) -> Result<Vec<u8>, ThemeError> {
    let mut p = TagProcessor::new(content.to_vec());
    let mut tag = None;
    while p.next_tag(None) {
        tag = p.get_tag();
        if matches!(tag.as_deref(), Some(b"A" | b"BUTTON")) {
            break;
        }
    }
    let Some(tag) = tag else {
        return Ok(content.to_vec());
    };
    let mut is_empty = true;
    while p.next_token() && p.get_token_name().as_deref() != Some(tag.as_slice()) && is_empty {
        if p.get_token_type().as_deref() != Some(b"#comment") {
            is_empty = false;
        }
    }
    if is_empty {
        return Ok(Vec::new());
    }
    let width = match attribute(block, &["style", "dimensions", "width"]) {
        None | Some(Value::Null) => return Ok(content.to_vec()),
        Some(Value::String(w)) => w.clone(),
        Some(_) => return unsupported("non-string button width"),
    };
    if width.is_empty() || width == b"0" {
        return Ok(content.to_vec());
    }
    if width.starts_with(b"var:preset|dimension|") {
        return unsupported("button dimension preset widths");
    }
    let mut processor = TagProcessor::new(content.to_vec());
    let query = Query {
        class_name: Some(b"wp-block-button".to_vec()),
        ..Query::default()
    };
    if !processor.next_tag(Some(&query)) {
        return Ok(content.to_vec());
    }
    processor.add_class(b"has-custom-width");
    let existing = match processor.get_attribute(b"style") {
        Some(Attribute::Value(style)) => style,
        _ => Vec::new(),
    };
    let width_style = if width.ends_with(b"%") {
        processor.add_class(b"wp-block-button__width");
        let legacy: Option<&[u8]> = match width.as_slice() {
            b"25%" => Some(b"wp-block-button__width-25"),
            b"50%" => Some(b"wp-block-button__width-50"),
            b"75%" => Some(b"wp-block-button__width-75"),
            b"100%" => Some(b"wp-block-button__width-100"),
            _ => None,
        };
        if let Some(class) = legacy {
            processor.add_class(class);
        }
        format!("--wp--block-button--width: {};", float_text(&width)?).into_bytes()
    } else {
        [b"width: ".as_slice(), &width, b";"].concat()
    };
    let style = if existing.is_empty() || existing == b"0" {
        width_style
    } else {
        [width_style.as_slice(), b" ", &existing].concat()
    };
    processor.set_attribute(b"style", AttributeValue::Text(style));
    Ok(processor.get_updated_html())
}

/// blocks/cover.php::render_block_core_cover without the oEmbed video and
/// featured-image branches, which refuse explicitly.
pub fn cover(block: &Block, content: &[u8]) -> Result<Vec<u8>, ThemeError> {
    let background = attribute(block, &["backgroundType"]);
    if matches!(background, Some(Value::String(t)) if t == b"embed-video")
        && matches!(attribute(block, &["url"]), Some(Value::String(u)) if !u.is_empty() && u != b"0")
    {
        return unsupported("cover embed-video backgrounds (oEmbed)");
    }
    let image = match background {
        None | Some(Value::Null) => true,
        Some(Value::String(t)) => t == b"image",
        Some(_) => false,
    };
    if !image || !attribute(block, &["useFeaturedImage"]).is_some_and(Value::to_bool) {
        return Ok(content.to_vec());
    }
    unsupported("cover blocks using the featured image")
}

/// blocks/list.php::block_core_list_render.
pub fn list(content: &[u8]) -> Vec<u8> {
    if content.is_empty() || content == b"0" {
        return content.to_vec();
    }
    let mut processor = TagProcessor::new(content.to_vec());
    while processor.next_tag(None) {
        if matches!(processor.get_tag().as_deref(), Some(b"OL" | b"UL")) {
            processor.add_class(b"wp-block-list");
            break;
        }
    }
    processor.get_updated_html()
}

/// The dynamic blocks this module renders (their render_callback).
pub(crate) fn renderers<C: crate::ThemeContext>() -> Vec<crate::blocks::Renderer<C>> {
    use crate::blocks::Renderer;
    vec![
        Renderer::new(b"core/button", |_, block, inner| render(block, inner)),
        Renderer::new(b"core/cover", |_, block, inner| cover(block, inner)),
        Renderer::new(b"core/list", |_, _, inner| Ok(list(inner))),
    ]
}
