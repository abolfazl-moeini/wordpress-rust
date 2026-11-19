//! theme.php's get_theme_mods() and get_theme_mod(), and the custom logo and
//! background reads built on them.
use crate::{ThemeContext, ThemeError};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

/// get_theme_mods(). The deprecated `mods_{$theme_name}` fallback is read
/// only when the current option is missing; the admin-only migration of that
/// option is not part of front-end requests.
pub fn get_theme_mods<C: ThemeContext>(ctx: &mut C) -> Result<PhpArray, ThemeError> {
    let slug = match wprs_options::get(ctx, "stylesheet", None)? {
        Value::String(s) => s,
        _ => return unsupported("non-string stylesheet option"),
    };
    let name = format!("theme_mods_{}", String::from_utf8_lossy(&slug));
    let mods = wprs_options::get(ctx, &name, None)?;
    let mods = if mods == Value::Bool(false) {
        let theme_name = match wprs_options::get(ctx, "current_theme", None)? {
            Value::String(s) => s,
            Value::Bool(false) => {
                return unsupported("theme mods without the current_theme option");
            }
            _ => return unsupported("non-string current_theme option"),
        };
        let name = format!("mods_{}", String::from_utf8_lossy(&theme_name));
        wprs_options::get(ctx, &name, None)?
    } else {
        mods
    };
    Ok(match mods {
        Value::Array(mods) => mods,
        _ => PhpArray::new(),
    })
}

/// get_theme_mod( $name, $default_value ).
pub fn get_theme_mod<C: ThemeContext>(
    ctx: &mut C,
    name: &str,
    default: Value,
) -> Result<Value, ThemeError> {
    let mods = get_theme_mods(ctx)?;
    let value = match mods.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(value) if *value != Value::Null => value.clone(),
        _ => {
            if let Value::String(s) = &default
                && s.contains(&b'%')
            {
                return unsupported("theme mod defaults with sprintf() patterns");
            }
            default
        }
    };
    let filtered = apply_filters(ctx, &format!("theme_mod_{name}"), value, &[]);
    super::take_hook_error(ctx)?;
    Ok(filtered)
}

/// has_custom_logo().
pub fn has_custom_logo<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    let id = get_theme_mod(ctx, "custom_logo", Value::Bool(false))?;
    if id.to_bool() {
        return unsupported("custom logos");
    }
    Ok(false)
}

/// get_background_color() and get_background_image() differ from the
/// registered defaults: the body_class() `custom-background` condition.
pub fn has_custom_background<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    let default_color = super::supports::get_theme_support(
        ctx,
        "custom-background",
        &[Value::String(b"default-color".to_vec())],
    );
    let color = get_theme_mod(ctx, "background_color", default_color.clone())?;
    let default_image = super::supports::get_theme_support(
        ctx,
        "custom-background",
        &[Value::String(b"default-image".to_vec())],
    );
    let image = get_theme_mod(ctx, "background_image", default_image)?;
    // `!==` between the two values.
    Ok(color != default_color || image.to_bool())
}
