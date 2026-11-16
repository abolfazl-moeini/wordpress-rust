//! WordPress UTF-8 primitives (wp-includes/utf8.php and compat.php).
//!
//! Rust's validator and lossy decoder implement the same well-formed UTF-8 and
//! Unicode maximal-subpart replacement rules as the pinned WordPress functions.
use wprs_php::Value;

/// wp_is_valid_utf8: rejects overlong forms, surrogates and out-of-range scalars;
/// Unicode noncharacters remain valid UTF-8.
pub fn wp_is_valid_utf8(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok()
}

/// wp_scrub_utf8: replaces each maximal ill-formed subpart with U+FFFD.
pub fn wp_scrub_utf8(bytes: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(bytes).into_owned().into_bytes()
}

/// compat.php::_is_utf8_charset does not coerce non-string values or trim text.
pub fn is_utf8_charset_slug(value: &Value) -> bool {
    matches!(value, Value::String(bytes) if bytes.eq_ignore_ascii_case(b"UTF-8") || bytes.eq_ignore_ascii_case(b"UTF8"))
}

/// The PHP function caches the charset only for the current request. Implementors
/// keep this slot in their request context; option retrieval remains fallible.
pub trait Utf8Context {
    type Error;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool>;
    fn blog_charset(&mut self) -> Result<Value, Self::Error>;
}

/// functions.php::is_utf8_charset, including null's option-lookup behavior.
pub fn is_utf8_charset<C: Utf8Context>(
    ctx: &mut C,
    charset: Option<&Value>,
) -> Result<bool, C::Error> {
    match charset {
        Some(value) if !matches!(value, Value::Null) => Ok(is_utf8_charset_slug(value)),
        _ => Ok(is_utf8_charset_slug(&ctx.blog_charset()?)),
    }
}

/// formatting.php::wp_check_invalid_utf8, using a byte-string API. Empty input
/// skips charset retrieval; the first nonempty call fixes the charset for this
/// request even when the option changes later. This never changes stored bytes.
pub fn wp_check_invalid_utf8<C: Utf8Context>(
    ctx: &mut C,
    text: &[u8],
    strip: bool,
) -> Result<Vec<u8>, C::Error> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let is_utf8 = match *ctx.cached_utf8_charset() {
        Some(value) => value,
        None => {
            let value = is_utf8_charset(ctx, None)?;
            *ctx.cached_utf8_charset() = Some(value);
            value
        }
    };
    Ok(if !is_utf8 || wp_is_valid_utf8(text) {
        text.to_vec()
    } else if strip {
        wp_scrub_utf8(text)
    } else {
        Vec::new()
    })
}
