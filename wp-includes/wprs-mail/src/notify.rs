//! Helpers shared by the core notification emails.

pub use wprs_formatting::decode::{Quotes, wp_specialchars_decode};

/// PHP rawurlencode.
pub fn rawurlencode(value: &[u8]) -> String {
    let mut out = String::new();
    for &byte in value {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
