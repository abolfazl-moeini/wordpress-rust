//! blocks/search.php::render_block_core_search without style, color,
//! typography or border attributes.
use crate::blocks::{attribute, wrapper};
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_hooks::apply_filters;
use wprs_html::tag_processor::{AttributeValue, TagProcessor};
use wprs_php::{Key, Value};

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

/// The attribute with its block.json default, as prepare_attributes_for_render.
fn attr(block: &Block, name: &str) -> Option<Value> {
    attribute(block, &[name]).cloned().or_else(|| {
        wprs_blocks::registry::get_registered(b"core/search").and_then(|t| {
            t.attribute_defaults
                .get(&Key::from_bytes(name.as_bytes().to_vec()))
                .cloned()
        })
    })
}

fn text(value: Option<Value>) -> Vec<u8> {
    match value {
        Some(Value::String(s)) => s,
        _ => Vec::new(),
    }
}

fn empty(value: &Option<Value>) -> bool {
    value.as_ref().is_none_or(|v| !v.to_bool())
}

/// wp_kses_post / wp_strip_all_tags for plain text without markup.
fn plain(value: &[u8]) -> Result<Vec<u8>, ThemeError> {
    if value.iter().any(|c| matches!(c, b'<' | b'>' | b'&')) {
        return unsupported("search labels with markup or entities");
    }
    Ok(value.to_vec())
}

/// styles_for_block_core_search()['wrapper'] for the width attributes; border,
/// radius, color and typography styles come from `style`, refused above.
fn wrapper_style<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    let width = attr(block, "width");
    let unit = attr(block, "widthUnit");
    if empty(&width) || empty(&unit) {
        return Ok(Vec::new());
    }
    // sprintf( 'width: %d%s;', esc_attr( $width ), esc_attr( $widthUnit ) ).
    let width = match width.expect("non-empty") {
        Value::String(s) => Value::String(crate::blocks::escaped(ctx, &s)?).to_int(),
        Value::Float(f) if !f.is_finite() || f.abs() >= 1e15 => {
            return unsupported("search block width float-to-string cast");
        }
        value @ (Value::Int(_) | Value::Float(_) | Value::Bool(_)) => value.to_int(),
        _ => return unsupported("search block width array-to-string cast"),
    };
    let unit = match unit.expect("non-empty") {
        Value::String(s) => crate::blocks::escaped(ctx, &s)?,
        value @ (Value::Int(_) | Value::Bool(_)) => {
            wprs_php::encode_stored(&value).expect("scalar encoding")
        }
        _ => return unsupported("search block width unit string cast"),
    };
    let css = [format!("width: {width}").as_bytes(), &unit, b";"].concat();
    let css = wprs_formatting::safecss::safecss_filter_attr(ctx, &css)
        .map_err(|error| ThemeError::Unsupported(error.to_string()))?;
    let css = crate::blocks::escaped(ctx, &css)?;
    Ok([b" style=\"".as_slice(), &css, b"\""].concat())
}

pub fn render<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    for name in [
        "style",
        "fontFamily",
        "fontSize",
        "borderColor",
        "textColor",
        "backgroundColor",
        "gradient",
    ] {
        if attribute(block, &[name]).is_some() {
            return unsupported(&format!("search block {name} attributes"));
        }
    }
    if matches!(attr(block, "query"), Some(Value::Array(q)) if !q.is_empty()) {
        return unsupported("search block query parameters");
    }
    // wp_parse_args defaults for label and buttonText.
    let label_attr = attribute(block, &["label"])
        .cloned()
        .or(Some(Value::String(b"Search".to_vec())));
    let button_text = attribute(block, &["buttonText"])
        .cloned()
        .or(Some(Value::String(b"Search".to_vec())));
    let position = text(attr(block, "buttonPosition"));
    if !matches!(
        position.as_slice(),
        b"button-outside" | b"button-inside" | b"no-button" | b""
    ) {
        return unsupported("expandable button-only search");
    }
    ctx.theme_state().unique_id += 1;
    let input_id = format!("wp-block-search__input-{}", ctx.theme_state().unique_id);
    let mut classnames: Vec<&str> = Vec::new();
    match position.as_slice() {
        b"button-inside" => classnames.push("wp-block-search__button-inside"),
        b"button-outside" => classnames.push("wp-block-search__button-outside"),
        b"no-button" => classnames.push("wp-block-search__no-button"),
        _ => {}
    }
    let use_icon = attr(block, "buttonUseIcon");
    if use_icon.is_some() && !position.is_empty() && position != b"no-button" {
        classnames.push(if use_icon.as_ref().is_some_and(Value::to_bool) {
            "wp-block-search__icon-button"
        } else {
            "wp-block-search__text-button"
        });
    }
    // $inline_styles = styles_for_block_core_search( $attributes ).
    let wrapper_style = wrapper_style(ctx, block)?;
    let show_label = !empty(&attr(block, "showLabel"));
    let show_button = position != b"no-button";
    let label_inner = if empty(&label_attr) {
        b"Search".to_vec()
    } else {
        plain(&text(label_attr.clone()))?
    };
    let mut label = TagProcessor::new([b"<label >".as_slice(), &label_inner, b"</label>"].concat());
    if label.next_tag(None) {
        label.set_attribute(b"for", AttributeValue::Text(input_id.clone().into_bytes()));
        label.add_class(b"wp-block-search__label");
        if !(show_label && !empty(&label_attr)) {
            label.add_class(b"screen-reader-text");
        }
    }
    let label = label.get_updated_html();
    let search = match ctx
        .theme_state()
        .main
        .as_ref()
        .and_then(|m| m.vars.get(&Key::from_bytes(b"s".to_vec())).cloned())
    {
        Some(Value::String(s)) => s,
        Some(Value::Null) | None => Vec::new(),
        Some(_) => return unsupported("non-string search query var"),
    };
    let search = match apply_filters(ctx, "get_search_query", Value::String(search), &[]) {
        Value::String(s) => s,
        _ => return unsupported("non-string get_search_query result"),
    };
    let placeholder = text(attr(block, "placeholder"));
    let mut input = TagProcessor::new(b"<input type=\"search\" name=\"s\" required />".to_vec());
    if input.next_tag(None) {
        input.add_class(b"wp-block-search__input");
        input.set_attribute(b"id", AttributeValue::Text(input_id.clone().into_bytes()));
        input.set_attribute(b"value", AttributeValue::Text(search));
        input.set_attribute(b"placeholder", AttributeValue::Text(placeholder));
    }
    let input = input.get_updated_html();
    let mut button = Vec::new();
    if show_button {
        let mut classes = String::from("wp-block-search__button");
        let inner = if use_icon.as_ref().is_some_and(Value::to_bool) {
            classes.push_str(" has-icon");
            b"<svg class=\"search-icon\" viewBox=\"0 0 24 24\" width=\"24\" height=\"24\">\n\t\t\t\t\t<path d=\"M13 5c-3.3 0-6 2.7-6 6 0 1.4.5 2.7 1.3 3.7l-3.8 3.8 1.1 1.1 3.8-3.8c1 .8 2.3 1.3 3.7 1.3 3.3 0 6-2.7 6-6S16.3 5 13 5zm0 10.5c-2.5 0-4.5-2-4.5-4.5s2-4.5 4.5-4.5 4.5 2 4.5 4.5-2 4.5-4.5 4.5z\"></path>\n\t\t\t\t</svg>".to_vec()
        } else if empty(&button_text) {
            Vec::new()
        } else {
            plain(&text(button_text.clone()))?
        };
        classes.push_str(" wp-element-button");
        let aria = plain(&text(button_text))?;
        let mut processor = TagProcessor::new(
            [
                b"<button type=\"submit\" >".as_slice(),
                &inner,
                b"</button>",
            ]
            .concat(),
        );
        if processor.next_tag(None) {
            processor.add_class(classes.as_bytes());
            processor.set_attribute(b"aria-label", AttributeValue::Text(aria));
        }
        button = processor.get_updated_html();
    }
    let field = [
        b"<div class=\"wp-block-search__inside-wrapper\" ".as_slice(),
        &wrapper_style,
        b">",
        &input,
        &button,
        b"</div>",
    ]
    .concat();
    let attributes = wrapper(ctx, block, classnames.join(" ").as_bytes())?;
    let tag_name = text(attr(block, "tagName"));
    if tag_name == b"search" {
        return unsupported("search element wrapper");
    }
    if ctx
        .hooks()
        .has("current_theme_supports-html5", None, None)
        .to_bool()
    {
        return unsupported("current_theme_supports-html5 callbacks");
    }
    let home = content::home_url(ctx, b"/")?;
    let action = content::esc_url(ctx, &home)?;
    Ok([
        b"<form role=\"search\" method=\"get\" action=\"".as_slice(),
        &action,
        b"\" ",
        &attributes,
        b" >",
        &label,
        &field,
        b"</form>",
    ]
    .concat())
}
