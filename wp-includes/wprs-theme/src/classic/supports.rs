//! theme.php's add_theme_support(), get_theme_support() and
//! current_theme_supports() over the request's `$_wp_theme_features`.
use crate::{ThemeContext, ThemeError};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn list(values: Vec<Value>) -> PhpArray {
    let mut array = PhpArray::new();
    for (index, value) in values.into_iter().enumerate() {
        array.insert(Key::Int(index as i64), value);
    }
    array
}

/// array_merge() of two arrays: integer keys renumbered, string keys
/// overwritten in place.
fn array_merge(left: &PhpArray, right: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    let mut next = 0;
    for array in [left, right] {
        for (k, value) in array.iter() {
            match k {
                Key::Int(_) => {
                    out.insert(Key::Int(next), value.clone());
                    next += 1;
                }
                k => out.insert(k.clone(), value.clone()),
            }
        }
    }
    out
}

/// array_unique(): the first occurrence of each (string-compared) value.
fn array_unique(array: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    let mut seen: Vec<Value> = Vec::new();
    for (k, value) in array.iter() {
        if seen.iter().any(|known| loose_string_eq(known, value)) {
            continue;
        }
        seen.push(value.clone());
        out.insert(k.clone(), value.clone());
    }
    out
}

fn loose_string_eq(left: &Value, right: &Value) -> bool {
    fn text(value: &Value) -> Option<Vec<u8>> {
        match value {
            Value::String(s) => Some(s.clone()),
            Value::Int(n) => Some(n.to_string().into_bytes()),
            Value::Bool(true) => Some(b"1".to_vec()),
            Value::Bool(false) | Value::Null => Some(Vec::new()),
            _ => None,
        }
    }
    match (text(left), text(right)) {
        (Some(a), Some(b)) => a == b,
        _ => left == right,
    }
}

fn feature(ctx: &mut impl ThemeContext, name: &str) -> Option<Value> {
    ctx.theme_state()
        .classic
        .supports
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.clone())
}

fn set_feature(ctx: &mut impl ThemeContext, name: &str, value: Value) {
    let supports = &mut ctx.theme_state().classic.supports;
    match supports.iter_mut().find(|(known, _)| known == name) {
        Some(entry) => entry.1 = value,
        None => supports.push((name.to_string(), value)),
    }
}

/// define()/defined() for the theme-support constants.
fn constant(ctx: &mut impl ThemeContext, name: &str) -> Option<Value> {
    ctx.theme_state()
        .classic
        .constants
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.clone())
}

fn define(ctx: &mut impl ThemeContext, name: &str, value: Value) {
    if constant(ctx, name).is_none() {
        ctx.theme_state()
            .classic
            .constants
            .push((name.to_string(), value));
    }
}

/// get_post_format_slugs() without `standard`.
const POST_FORMATS: &[&str] = &[
    "aside", "chat", "gallery", "link", "image", "quote", "status", "video", "audio",
];

/// wp_parse_args( $args, $defaults ) for arrays: array_merge( $defaults, $args ).
fn parse_args(args: &PhpArray, defaults: &PhpArray) -> PhpArray {
    array_merge(defaults, args)
}

fn first_array(args: &[Value]) -> Option<PhpArray> {
    match args.first() {
        Some(Value::Array(array)) => Some(array.clone()),
        _ => None,
    }
}

/// add_theme_support( $feature, ...$args ). Returns `false` where PHP does.
pub fn add_theme_support<C: ThemeContext>(
    ctx: &mut C,
    name: &str,
    args: Vec<Value>,
) -> Result<bool, ThemeError> {
    // `true` when no arguments were passed.
    let mut stored: Option<Vec<Value>> = (!args.is_empty()).then_some(args);
    match name {
        "post-thumbnails" => {
            if feature(ctx, name) == Some(Value::Bool(true)) {
                return Ok(true);
            }
            if let Some(args) = &mut stored
                && let Some(Value::Array(types)) = args.first().cloned()
                && let Some(Value::Array(previous)) = feature(ctx, name)
            {
                let previous = match previous.get(&Key::Int(0)) {
                    Some(Value::Array(previous)) => previous.clone(),
                    _ => return unsupported("non-array post-thumbnails support"),
                };
                args[0] = Value::Array(array_unique(&array_merge(&previous, &types)));
            }
        }
        "post-formats" => {
            let Some(args) = &mut stored else {
                return Ok(false);
            };
            let Some(formats) = first_array(args) else {
                return Ok(false);
            };
            // array_intersect( $args[0], array_keys( $post_formats ) ).
            let mut kept = PhpArray::new();
            for (k, value) in formats.iter() {
                let known = POST_FORMATS.iter().any(|format| {
                    loose_string_eq(&Value::String(format.as_bytes().to_vec()), value)
                });
                if known {
                    kept.insert(k.clone(), value.clone());
                }
            }
            args[0] = Value::Array(kept);
        }
        "html5" => {
            let types = stored.as_ref().and_then(|args| first_array(args));
            let mut args = match types {
                Some(types) if !types.is_empty() => stored.take().expect("html5 args"),
                _ => {
                    // _doing_it_wrong(): a non-empty scalar refuses; otherwise
                    // the back-compat type list is used.
                    if stored
                        .as_ref()
                        .and_then(|args| args.first())
                        .is_some_and(Value::to_bool)
                    {
                        return Ok(false);
                    }
                    vec![Value::Array(list(
                        ["comment-list", "comment-form", "search-form"]
                            .iter()
                            .map(|t| Value::String(t.as_bytes().to_vec()))
                            .collect(),
                    ))]
                }
            };
            if let Some(previous) = feature(ctx, name) {
                let previous = match previous {
                    Value::Array(previous) => match previous.get(&Key::Int(0)) {
                        Some(Value::Array(types)) => types.clone(),
                        _ => return unsupported("non-array html5 support"),
                    },
                    _ => return unsupported("non-array html5 support"),
                };
                let Value::Array(types) = &args[0] else {
                    return unsupported("non-array html5 types");
                };
                args[0] = Value::Array(array_merge(&previous, types));
            }
            stored = Some(args);
        }
        "custom-logo" => {
            let given = match &stored {
                None => PhpArray::new(),
                Some(args) => match first_array(args) {
                    Some(given) => given,
                    None => return unsupported("non-array custom-logo arguments"),
                },
            };
            let mut defaults = PhpArray::new();
            for (k, v) in [
                ("width", Value::Null),
                ("height", Value::Null),
                ("flex-width", Value::Bool(false)),
                ("flex-height", Value::Bool(false)),
                ("header-text", Value::String(Vec::new())),
                ("unlink-homepage-logo", Value::Bool(false)),
            ] {
                defaults.insert(key(k), v);
            }
            let mut intersect = PhpArray::new();
            for (k, v) in given.iter() {
                if defaults.get(k).is_some() {
                    intersect.insert(k.clone(), v.clone());
                }
            }
            let mut logo = parse_args(&intersect, &defaults);
            if logo.get(&key("width")) == Some(&Value::Null)
                && logo.get(&key("height")) == Some(&Value::Null)
            {
                logo.insert(key("flex-width"), Value::Bool(true));
                logo.insert(key("flex-height"), Value::Bool(true));
            }
            let mut args = stored.unwrap_or_default();
            if args.is_empty() {
                args.push(Value::Null);
            }
            args[0] = Value::Array(logo);
            stored = Some(args);
        }
        "custom-header-uploads" | "custom-header" => {
            return unsupported("custom-header theme support");
        }
        "custom-background" => {
            let mut background = match &stored {
                None => PhpArray::new(),
                Some(args) => match first_array(args) {
                    Some(given) => given,
                    None => return unsupported("non-array custom-background arguments"),
                },
            };
            if background.remove(&key("__jit")).is_some() {
                return unsupported("custom-background just-in-time registration");
            }
            if let Some(Value::Array(previous)) = feature(ctx, name) {
                let Some(Value::Array(previous)) = previous.get(&Key::Int(0)).cloned() else {
                    return unsupported("non-array custom-background support");
                };
                background = parse_args(&previous, &background);
            }
            for (setting, name) in [
                ("default-color", "BACKGROUND_COLOR"),
                ("default-image", "BACKGROUND_IMAGE"),
            ] {
                if let Some(value) = constant(ctx, name) {
                    background.insert(key(setting), value);
                } else if let Some(value) = background.get(&key(setting))
                    && *value != Value::Null
                {
                    let value = value.clone();
                    define(ctx, name, value);
                }
            }
            let mut args = stored.unwrap_or_default();
            if args.is_empty() {
                args.push(Value::Null);
            }
            args[0] = Value::Array(background);
            stored = Some(args);
        }
        // Must be registered before wp_loaded.
        "title-tag" if ctx.hooks().did_action("wp_loaded") > 0 => return Ok(false),
        _ => {}
    }
    let value = match stored {
        Some(args) => Value::Array(list(args)),
        None => Value::Bool(true),
    };
    set_feature(ctx, name, value);
    Ok(true)
}

/// remove_theme_support( $feature ) for features without special removal
/// handling.
pub fn remove_theme_support<C: ThemeContext>(ctx: &mut C, name: &str) -> Result<bool, ThemeError> {
    if matches!(
        name,
        "editor-style" | "custom-background" | "custom-header" | "custom-header-uploads"
    ) {
        return unsupported(format!("remove_theme_support( {name} )"));
    }
    let supports = &mut ctx.theme_state().classic.supports;
    let before = supports.len();
    supports.retain(|(known, _)| known != name);
    Ok(supports.len() != before)
}

/// get_theme_support( $feature, ...$args ): `false` when unsupported.
pub fn get_theme_support<C: ThemeContext>(ctx: &mut C, name: &str, args: &[Value]) -> Value {
    let Some(value) = feature(ctx, name) else {
        return Value::Bool(false);
    };
    match (args.first(), name) {
        (Some(arg), "custom-logo" | "custom-header" | "custom-background") => {
            sub_setting(&value, arg).unwrap_or(Value::Bool(false))
        }
        _ => value,
    }
}

fn sub_setting(value: &Value, arg: &Value) -> Option<Value> {
    let Value::Array(args) = value else {
        return None;
    };
    let Some(Value::Array(settings)) = args.get(&Key::Int(0)) else {
        return None;
    };
    let k = match arg {
        Value::String(s) => Key::from_bytes(s.clone()),
        Value::Int(n) => Key::Int(*n),
        _ => return None,
    };
    settings.get(&k).cloned()
}

fn in_array_strict(value: &Value, arg: &Value) -> bool {
    let Value::Array(args) = value else {
        return false;
    };
    let Some(Value::Array(list)) = args.get(&Key::Int(0)) else {
        return false;
    };
    list.iter().any(|(_, item)| item == arg)
}

/// current_theme_supports( $feature, ...$args ).
pub fn current_theme_supports<C: ThemeContext>(
    ctx: &mut C,
    name: &str,
    args: &[Value],
) -> Result<bool, ThemeError> {
    if name == "custom-header-uploads" {
        return current_theme_supports(ctx, "custom-header", &[Value::String(b"uploads".to_vec())]);
    }
    let Some(value) = feature(ctx, name) else {
        return Ok(false);
    };
    if let Some(arg) = args.first() {
        match name {
            "post-thumbnails" => {
                return Ok(value == Value::Bool(true) || in_array_strict(&value, arg));
            }
            "html5" | "post-formats" => return Ok(in_array_strict(&value, arg)),
            "custom-logo" | "custom-header" | "custom-background" => {
                return Ok(sub_setting(&value, arg).is_some_and(|v| v.to_bool()));
            }
            _ => {}
        }
    }
    let filtered = apply_filters(
        ctx,
        &format!("current_theme_supports-{name}"),
        Value::Bool(true),
        &[Value::Array(list(args.to_vec())), value],
    );
    super::take_hook_error(ctx)?;
    Ok(filtered.to_bool())
}
