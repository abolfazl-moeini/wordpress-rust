//! Shared pieces of the widget-style dynamic blocks (archives, calendar,
//! categories, tag cloud, latest comments): attribute defaults, the
//! untranslated-locale guard, query-var reads and dropdown scripts.
use crate::{ThemeContext, ThemeError};
use wprs_blocks::{Block, registry};
use wprs_feeds::content;
use wprs_php::{Key, PhpArray, Value};

pub(crate) fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

pub(crate) fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

/// WP_Block's `$attributes`: the parsed attributes over block.json defaults.
pub(crate) fn attributes(block: &Block) -> PhpArray {
    let name = block.name.as_deref().unwrap_or_default();
    let mut attrs = registry::get_registered(name)
        .map(|t| t.attribute_defaults.clone())
        .unwrap_or_default();
    if let Value::Array(given) = &block.attrs {
        for (name, value) in given.iter() {
            attrs.insert(name.clone(), value.clone());
        }
    }
    attrs
}

pub(crate) fn get(attrs: &PhpArray, name: &str) -> Value {
    attrs.get(&key(name)).cloned().unwrap_or(Value::Null)
}

/// `! empty( $attributes[ $name ] )`.
pub(crate) fn truthy(attrs: &PhpArray, name: &str) -> bool {
    attrs
        .get(&key(name))
        .is_some_and(|v| !matches!(v, Value::Null) && v.to_bool())
}

pub(crate) fn require_unhooked<C: ThemeContext>(
    ctx: &mut C,
    hooks: &[&str],
) -> Result<(), ThemeError> {
    for hook in hooks {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    Ok(())
}

/// The ported strings are the untranslated `__()` source strings.
pub(crate) fn default_locale<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let locale = wprs_options::get(ctx, "WPLANG", None)?;
    if locale.to_bool() && locale != Value::String(b"en_US".to_vec()) {
        return unsupported("localized widget block strings");
    }
    require_unhooked(ctx, &["gettext", "gettext_with_context", "locale"])
}

/// get_query_var() on the main query ('' when unset).
pub(crate) fn query_var<C: ThemeContext>(ctx: &mut C, name: &str) -> Value {
    ctx.theme_state()
        .main
        .as_ref()
        .and_then(|main| main.vars.get(&key(name)).cloned())
        .unwrap_or(Value::String(Vec::new()))
}

/// PHP `(string)` for scalar values.
pub(crate) fn strval(value: &Value) -> Result<Vec<u8>, ThemeError> {
    Ok(match value {
        Value::String(s) => s.clone(),
        Value::Int(i) => i.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        Value::Bool(false) | Value::Null => Vec::new(),
        Value::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => {
            (*f as i64).to_string().into_bytes()
        }
        _ => return unsupported("string conversion of a non-scalar value"),
    })
}

/// WP_Locale::get_month() in the untranslated locale.
pub(crate) fn month_name(month: i64) -> Result<&'static str, ThemeError> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    usize::try_from(month - 1)
        .ok()
        .and_then(|i| MONTHS.get(i).copied())
        .map_or_else(|| unsupported("month number outside 1-12"), Ok)
}

/// The `build_dropdown_script` helpers of the archives and categories blocks:
/// the buffered script (`js` holds it up to the exports argument), trimmed,
/// with its sourceURL comment, through wp_get_inline_script_tag().
pub(crate) fn dropdown_script<C: ThemeContext>(
    ctx: &mut C,
    js: &str,
    dropdown_id: &str,
    function: &str,
) -> Result<Vec<u8>, ThemeError> {
    let home = content::home_url(ctx, b"")?;
    let exports = format!(
        "[{},{}]",
        crate::page::json_string(dropdown_id.as_bytes())?,
        crate::page::json_string(&home)?
    );
    let script = format!("{js}{exports} );\n//# sourceURL={function}");
    wprs_scripts::wp_get_inline_script_tag(ctx, &script, Vec::new())
        .map_err(|e| ThemeError::Unsupported(e.to_string()))
}
