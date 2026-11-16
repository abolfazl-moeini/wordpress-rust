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
