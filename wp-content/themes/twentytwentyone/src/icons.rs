//! classes/class-twenty-twenty-one-svg-icons.php: the `ui` icon group.
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::{ThemeContext, ThemeError};

const UI: &[(&str, &str)] = &[
    (
        "arrow_right",
        r#"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path fill-rule="evenodd" clip-rule="evenodd" d="m4 13v-2h12l-4-4 1-2 7 7-7 7-1-2 4-4z" fill="currentColor"/></svg>"#,
    ),
    (
        "arrow_left",
        r#"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path fill-rule="evenodd" clip-rule="evenodd" d="M20 13v-2H8l4-4-1-2-7 7 7 7 1-2-4-4z" fill="currentColor"/></svg>"#,
    ),
    (
        "close",
        r#"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path fill-rule="evenodd" clip-rule="evenodd" d="M12 10.9394L5.53033 4.46973L4.46967 5.53039L10.9393 12.0001L4.46967 18.4697L5.53033 19.5304L12 13.0607L18.4697 19.5304L19.5303 18.4697L13.0607 12.0001L19.5303 5.53039L18.4697 4.46973L12 10.9394Z" fill="currentColor"/></svg>"#,
    ),
    (
        "menu",
        r#"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path fill-rule="evenodd" clip-rule="evenodd" d="M4.5 6H19.5V7.5H4.5V6ZM4.5 12H19.5V13.5H4.5V12ZM19.5 18H4.5V19.5H19.5V18Z" fill="currentColor"/></svg>"#,
    ),
    (
        "plus",
        r#"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path fill-rule="evenodd" clip-rule="evenodd" d="M18 11.2h-5.2V6h-1.6v5.2H6v1.6h5.2V18h1.6v-5.2H18z" fill="currentColor"/></svg>"#,
    ),
    (
        "minus",
        r#"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path fill-rule="evenodd" clip-rule="evenodd" d="M6 11h12v2H6z" fill="currentColor"/></svg>"#,
    ),
];

/// Twenty_Twenty_One_SVG_Icons::get_svg( 'ui', $icon, $size ). The social
/// group is not ported and refuses.
pub fn get_icon_svg<C: ThemeContext>(
    ctx: &mut C,
    group: &str,
    icon: &str,
    size: i64,
) -> Result<Vec<u8>, ThemeError> {
    if group != "ui" {
        return Err(ThemeError::Unsupported(
            "Twenty Twenty-One social icons".into(),
        ));
    }
    let mut icons = PhpArray::new();
    for (name, svg) in UI {
        icons.insert(
            Key::from_bytes(name.as_bytes().to_vec()),
            Value::String(svg.as_bytes().to_vec()),
        );
    }
    let icons = wprs_hooks::apply_filters(
        ctx,
        "twenty_twenty_one_svg_icons_ui",
        Value::Array(icons),
        &[],
    );
    wprs_theme::classic::take_hook_error(ctx)?;
    let svg = match &icons {
        Value::Array(icons) => match icons.get(&Key::from_bytes(icon.as_bytes().to_vec())) {
            Some(Value::String(svg)) => svg.clone(),
            _ => return Ok(Vec::new()),
        },
        _ => {
            return Err(ThemeError::Unsupported(
                "non-array twenty_twenty_one_svg_icons_ui results".into(),
            ));
        }
    };
    let svg = String::from_utf8_lossy(&svg).trim().to_owned();
    let replacement = format!(
        "<svg class=\"svg-icon\" width=\"{size}\" height=\"{size}\" aria-hidden=\"true\" role=\"img\" focusable=\"false\" "
    );
    Ok(match svg.strip_prefix("<svg ") {
        Some(rest) => format!("{replacement}{rest}").into_bytes(),
        None => svg.into_bytes(),
    })
}
