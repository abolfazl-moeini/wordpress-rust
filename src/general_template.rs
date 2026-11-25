//! wp-includes/general-template.php: small helpers (selected/checked family,
//! calendar_week_mod, allowed_tags, the referrer meta tag, the calendar cache
//! and the template part loaders).
use crate::Ctx;
use wprs_php::Value;

type Result<T> = std::result::Result<T, String>;

/// `(string) $value` for the scalars these helpers receive.
fn php_string(value: &Value) -> Result<Vec<u8>> {
    match value {
        Value::Null | Value::Bool(false) => Ok(Vec::new()),
        Value::Bool(true) => Ok(b"1".to_vec()),
        Value::Array(_) | Value::Object { .. } => Err("array to string conversion".into()),
        other => Ok(other.to_string_bytes()),
    }
}

/// __checked_selected_helper( $helper, $current, $display, $type ): the
/// returned markup, which is also echoed when `display` is true.
pub(crate) fn checked_selected_helper(
    helper: &Value,
    current: &Value,
    kind: &str,
) -> Result<String> {
    if php_string(helper)? == php_string(current)? {
        Ok(format!(" {kind}='{kind}'"))
    } else {
        Ok(String::new())
    }
}

/// calendar_week_mod( $num ): `$num - 7 * floor( $num / 7 )` as a float.
pub(crate) fn calendar_week_mod(num: f64) -> f64 {
    num - 7.0 * (num / 7.0).floor()
}

/// The `$allowedtags` global of kses.php, in declaration order.
const ALLOWED_TAGS: &[(&str, &[&str])] = &[
    ("a", &["href", "title"]),
    ("abbr", &["title"]),
    ("acronym", &["title"]),
    ("b", &[]),
    ("blockquote", &["cite"]),
    ("cite", &[]),
    ("code", &[]),
    ("del", &["datetime"]),
    ("em", &[]),
    ("i", &[]),
    ("q", &["cite"]),
    ("s", &[]),
    ("strike", &[]),
    ("strong", &[]),
];

/// allowed_tags(): the tag list, through htmlentities().
pub(crate) fn allowed_tags() -> String {
    let mut allowed = String::new();
    for (tag, attributes) in ALLOWED_TAGS {
        allowed.push('<');
        allowed.push_str(tag);
        for attribute in *attributes {
            allowed.push_str(&format!(" {attribute}=\"\""));
        }
        allowed.push_str("> ");
    }
    // htmlentities( ENT_QUOTES | ENT_SUBSTITUTE | ENT_HTML401 ): < > & and "
    allowed
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// wp_strict_cross_origin_referrer(): the markup it prints.
pub(crate) fn wp_strict_cross_origin_referrer() -> &'static str {
    "\t<meta name='referrer' content='strict-origin-when-cross-origin' />\n\t"
}

/// delete_get_calendar_cache()
pub(crate) fn delete_get_calendar_cache(ctx: &mut Ctx) -> Result<()> {
    use wprs_options::OptionsContext;
    ctx.cache()
        .delete(&Value::String(b"get_calendar".to_vec()), b"calendar")
        .map_err(|_| "invalid cache key".to_string())?;
    Ok(())
}
