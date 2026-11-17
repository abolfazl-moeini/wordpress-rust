//! Inline typography and spacing branches of WP_Block_Supports.
use crate::{ThemeError, blocks::attribute};
use wprs_blocks::{Block, registry};
use wprs_php::Value;

#[derive(Default)]
pub struct Styles {
    /// Inline declarations from the typography support.
    pub typography_css: Vec<u8>,
    /// Inline declarations from the spacing support.
    pub spacing_css: Vec<u8>,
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
        && style.iter().any(|(key, _)| !matches!(key, wprs_php::Key::String(name) if matches!(name.as_slice(), b"typography" | b"spacing" | b"layout" | b"color" | b"border" | b"elements")))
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
    styles.typography_css = declarations.join(&b';');
    declarations.clear();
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
    styles.spacing_css = declarations.join(&b';');
    Ok(styles)
}

fn key(name: &str) -> wprs_php::Key {
    wprs_php::Key::from_bytes(name.as_bytes().to_vec())
}

/// `isset( $value )` on an optional value.
fn isset(value: Option<&Value>) -> bool {
    value.is_some_and(|value| !matches!(value, Value::Null))
}

/// A string block attribute as prepare_attributes_for_render leaves it: values
/// failing the registered `string` schema are dropped.
fn preset_attribute(block: &Block, name: &str) -> Option<Vec<u8>> {
    match attribute(block, &[name]) {
        Some(Value::String(value)) => Some(value.clone()),
        _ => None,
    }
}

/// Classes and inline style returned by one WP_Block_Supports `apply` callback.
#[derive(Default)]
pub struct Applied {
    pub class: Vec<u8>,
    pub style: Vec<u8>,
}

fn styles_to_applied(styles: crate::style_engine::Styles) -> Applied {
    Applied {
        class: styles.classnames,
        style: styles.css,
    }
}

/// block-supports/colors.php::wp_apply_colors_support.
pub fn colors<C: crate::ThemeContext>(ctx: &mut C, block: &Block) -> Result<Applied, ThemeError> {
    let Some(block_type) = block.name.as_deref().and_then(registry::get_registered) else {
        return Ok(Applied::default());
    };
    let support = registry::array_get(&block_type.supports, &["color"]);
    let is_array = matches!(support, Some(Value::Array(_)));
    if is_array && registry::should_skip_serialization(Some(block_type), "color", None) {
        return Ok(Applied::default());
    }
    let is_true = matches!(support, Some(Value::Bool(true)));
    let feature = |name: &str| -> Option<&Value> {
        match support {
            Some(Value::Array(support)) => registry::array_get(support, &[name]),
            _ => None,
        }
    };
    let has_text = is_true
        || isset(feature("text")) && feature("text").is_some_and(Value::to_bool)
        || is_array && !isset(feature("text"));
    let has_background = is_true
        || isset(feature("background")) && feature("background").is_some_and(Value::to_bool)
        || is_array && !isset(feature("background"));
    let has_gradients = feature("gradients").is_some_and(Value::to_bool);
    let mut color = wprs_php::PhpArray::new();
    let custom = |name: &str| attribute(block, &["style", "color", name]).cloned();
    let pick = |preset: Option<Vec<u8>>, kind: &str, custom: Option<Value>| match preset {
        Some(slug) => Value::String([format!("var:preset|{kind}|").into_bytes(), slug].concat()),
        None => custom.unwrap_or(Value::Null),
    };
    if has_text && !registry::should_skip_serialization(Some(block_type), "color", Some("text")) {
        color.insert(
            key("text"),
            pick(
                preset_attribute(block, "textColor"),
                "color",
                custom("text"),
            ),
        );
    }
    if has_background
        && !registry::should_skip_serialization(Some(block_type), "color", Some("background"))
    {
        color.insert(
            key("background"),
            pick(
                preset_attribute(block, "backgroundColor"),
                "color",
                custom("background"),
            ),
        );
    }
    let background_gradient_support =
        registry::block_has_support(Some(block_type), &["background", "gradient"], false);
    let background_gradient_value =
        attribute(block, &["style", "background", "gradient"]).is_some_and(Value::to_bool);
    if has_gradients
        && !registry::should_skip_serialization(Some(block_type), "color", Some("gradients"))
        && !(background_gradient_support && background_gradient_value)
    {
        color.insert(
            key("gradient"),
            pick(
                preset_attribute(block, "gradient"),
                "gradient",
                custom("gradient"),
            ),
        );
    }
    let mut styles = wprs_php::PhpArray::new();
    styles.insert(key("color"), Value::Array(color));
    let styles = crate::style_engine::get_styles(ctx, &Value::Array(styles), None, false, true)?;
    Ok(styles_to_applied(styles))
}

/// block-supports/border.php::wp_has_border_feature_support.
fn has_border_feature(block_type: &registry::BlockType, feature: &str) -> bool {
    if matches!(
        registry::array_get(&block_type.supports, &["__experimentalBorder"]),
        Some(Value::Bool(true))
    ) {
        return true;
    }
    registry::block_has_support(Some(block_type), &["__experimentalBorder", feature], false)
}

fn px(value: &Value) -> Result<Value, ThemeError> {
    if value.numeric_value().is_some() {
        let text = crate::style_engine::php_string(value)?;
        return Ok(Value::String([text, b"px".to_vec()].concat()));
    }
    Ok(value.clone())
}

/// block-supports/border.php::wp_apply_border_support.
pub fn border<C: crate::ThemeContext>(ctx: &mut C, block: &Block) -> Result<Applied, ThemeError> {
    let Some(block_type) = block.name.as_deref().and_then(registry::get_registered) else {
        return Ok(Applied::default());
    };
    if registry::should_skip_serialization(Some(block_type), "border", None) {
        return Ok(Applied::default());
    }
    let skip = |feature: &str| {
        registry::should_skip_serialization(Some(block_type), "__experimentalBorder", Some(feature))
    };
    let mut border = wprs_php::PhpArray::new();
    let has_color = has_border_feature(block_type, "color");
    let has_width = has_border_feature(block_type, "width");
    let stored = |name: &str| attribute(block, &["style", "border", name]);
    if has_border_feature(block_type, "radius") && isset(stored("radius")) && !skip("radius") {
        border.insert(key("radius"), px(stored("radius").unwrap())?);
    }
    if has_border_feature(block_type, "style") && isset(stored("style")) && !skip("style") {
        border.insert(key("style"), stored("style").unwrap().clone());
    }
    if has_width && isset(stored("width")) && !skip("width") {
        border.insert(key("width"), px(stored("width").unwrap())?);
    }
    if has_color && !skip("color") {
        let value = match preset_attribute(block, "borderColor") {
            Some(slug) => Value::String([b"var:preset|color|".to_vec(), slug].concat()),
            None => stored("color").cloned().unwrap_or(Value::Null),
        };
        border.insert(key("color"), value);
    }
    if has_color || has_width {
        for side in ["top", "right", "bottom", "left"] {
            let side_value = stored(side);
            let field = |name: &str| -> Value {
                let value = match side_value {
                    Some(Value::Array(side)) => registry::array_get(side, &[name]),
                    _ => None,
                };
                if isset(value) && !skip(name) {
                    value.unwrap().clone()
                } else {
                    Value::Null
                }
            };
            let mut values = wprs_php::PhpArray::new();
            values.insert(key("width"), field("width"));
            values.insert(key("color"), field("color"));
            values.insert(key("style"), field("style"));
            border.insert(key(side), Value::Array(values));
        }
    }
    let mut styles = wprs_php::PhpArray::new();
    styles.insert(key("border"), Value::Array(border));
    let styles = crate::style_engine::get_styles(ctx, &Value::Array(styles), None, false, false)?;
    Ok(styles_to_applied(styles))
}
