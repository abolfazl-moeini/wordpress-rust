//! Inline typography and spacing branches of WP_Block_Supports.
use crate::{ThemeError, blocks::attribute};
use wprs_blocks::{Block, registry};
use wprs_php::Value;

#[derive(Default)]
pub struct Styles {
    pub css: Vec<u8>,
    pub classes: Vec<u8>,
}

fn value(value: &Value) -> Result<Vec<u8>, ThemeError> {
    let Value::String(value) = value else {
        return Err(ThemeError::Unsupported(
            "non-string inline CSS value".into(),
        ));
    };
    if let Some(slug) = value.strip_prefix(b"var:preset|spacing|") {
        if !slug.is_empty()
            && slug
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == &b'-')
        {
            return Ok([b"var(--wp--preset--spacing--".as_slice(), slug, b")"].concat());
        }
    } else if value
        .iter()
        .all(|byte| byte.is_ascii_alphanumeric() || b" .%+-".contains(byte))
    {
        return Ok(wprs_formatting::protocols::trim(value).to_vec());
    }
    Err(ThemeError::Unsupported(
        "inline CSS value sanitization".into(),
    ))
}

pub fn apply(block: &Block) -> Result<Styles, ThemeError> {
    let block_type = block.name.as_deref().and_then(registry::get_registered);
    let mut styles = Styles::default();
    if let Some(Value::Array(style)) = attribute(block, &["style"])
        && style.iter().any(|(key, _)| !matches!(key, wprs_php::Key::String(name) if name == b"typography" || name == b"spacing" || name == b"layout"))
    {
        return Err(ThemeError::Unsupported("dynamic inline style feature".into()));
    }
    let mut declarations = Vec::new();
    if let Some(Value::Array(properties)) = attribute(block, &["style", "typography"]) {
        for (key, _) in properties.iter() {
            if !matches!(key, wprs_php::Key::String(name) if matches!(name.as_slice(), b"fontStyle" | b"fontWeight" | b"lineHeight" | b"textColumns" | b"textDecoration" | b"textIndent" | b"textTransform" | b"letterSpacing" | b"writingMode" | b"textAlign"))
            {
                return Err(ThemeError::Unsupported("dynamic typography feature".into()));
            }
        }
        for (property, support, css) in [
            ("fontStyle", "__experimentalFontStyle", "font-style"),
            ("fontWeight", "__experimentalFontWeight", "font-weight"),
            ("lineHeight", "lineHeight", "line-height"),
            ("textColumns", "textColumns", "column-count"),
            (
                "textDecoration",
                "__experimentalTextDecoration",
                "text-decoration",
            ),
            ("textIndent", "textIndent", "text-indent"),
            (
                "textTransform",
                "__experimentalTextTransform",
                "text-transform",
            ),
            (
                "letterSpacing",
                "__experimentalLetterSpacing",
                "letter-spacing",
            ),
            ("writingMode", "__experimentalWritingMode", "writing-mode"),
        ] {
            if !registry::block_has_support(block_type, &["typography", support], false)
                || registry::should_skip_serialization(block_type, "typography", Some(property))
            {
                continue;
            }
            if let Some(value_) = attribute(block, &["style", "typography", property])
                .filter(|value| !matches!(value, Value::Null))
            {
                let value = value(value_)?;
                if !value.is_empty() {
                    declarations.push([css.as_bytes(), b":", &value].concat());
                }
            }
        }
        if registry::block_has_support(block_type, &["typography", "textAlign"], false)
            && !registry::should_skip_serialization(block_type, "typography", Some("textAlign"))
            && let Some(Value::String(align)) =
                attribute(block, &["style", "typography", "textAlign"])
        {
            styles.classes = [b"has-text-align-".as_slice(), align].concat();
        }
    }
    if let Some(Value::Array(properties)) = attribute(block, &["style", "spacing"]) {
        if properties.iter().any(|(key, _)| !matches!(key, wprs_php::Key::String(name) if matches!(name.as_slice(), b"padding" | b"margin" | b"blockGap"))) {
            return Err(ThemeError::Unsupported("dynamic spacing feature".into()));
        }
        for property in ["padding", "margin"] {
            if !registry::block_has_support(block_type, &["spacing", property], false)
                || registry::should_skip_serialization(block_type, "spacing", Some(property))
            {
                continue;
            }
            if let Some(style) = attribute(block, &["style", "spacing", property])
                .filter(|value| !matches!(value, Value::Null))
            {
                if let Value::Array(sides) = style {
                    if sides.iter().any(|(key, _)| !matches!(key, wprs_php::Key::String(name) if matches!(name.as_slice(), b"top" | b"right" | b"bottom" | b"left"))) {
                        return Err(ThemeError::Unsupported("dynamic logical spacing".into()));
                    }
                    for side in ["top", "right", "bottom", "left"] {
                        if let Some(style) = registry::array_get(sides, &[side])
                            .filter(|value| !matches!(value, Value::Null))
                        {
                            let value = value(style)?;
                            if !value.is_empty() {
                                declarations.push(
                                    [format!("{property}-{side}:").as_bytes(), &value].concat(),
                                );
                            }
                        }
                    }
                } else {
                    let value = value(style)?;
                    if !value.is_empty() {
                        declarations.push([property.as_bytes(), b":", &value].concat());
                    }
                }
            }
        }
    }
    styles.css = declarations.join(&b';');
    Ok(styles)
}
