#![forbid(unsafe_code)]
//! Source-backed formatting/sanitization ports; unported branches fail explicitly.
pub mod email;
pub mod entities;
mod entity_names;
pub mod escaping;
pub mod utf8;

use std::{error::Error, fmt};
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::{Value, absint, encode_stored};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizeError(pub &'static str);
impl fmt::Display for SanitizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Option sanitizer is not implemented: {}", self.0)
    }
}
impl Error for SanitizeError {}
fn php_bytes(value: &Value) -> Result<Vec<u8>, SanitizeError> {
    match value {
        Value::String(bytes) => Ok(bytes.clone()),
        Value::Array(_) => Ok(b"Array".to_vec()),
        Value::Object { .. } => Err(SanitizeError("object-to-string diagnostic adapter")),
        value => Ok(encode_stored(value).expect("scalar encoding is infallible")),
    }
}

/// wp-includes/formatting.php::sanitize_option. Numeric/charset/status branches,
/// valid email settings and the default custom-option filter are ported. HTML, URL,
/// language, timezone and role branches return explicit errors until implemented.
pub fn sanitize_option<C: HookContext>(
    ctx: &mut C,
    option: &str,
    value: Value,
) -> Result<Value, SanitizeError> {
    let original = value.clone();
    let value = match option {
        "thumbnail_size_w"
        | "thumbnail_size_h"
        | "medium_size_w"
        | "medium_size_h"
        | "medium_large_size_w"
        | "medium_large_size_h"
        | "large_size_w"
        | "large_size_h"
        | "mailserver_port"
        | "comment_max_links"
        | "page_on_front"
        | "page_for_posts"
        | "rss_excerpt_length"
        | "default_category"
        | "default_email_category"
        | "default_link_category"
        | "close_comments_days_old"
        | "comments_per_page"
        | "thread_comments_depth"
        | "users_can_register"
        | "start_of_week"
        | "site_icon"
        | "fileupload_maxk" => absint(&value),
        "posts_per_page" | "posts_per_rss" => {
            let number = value.to_int();
            if number == 0 {
                Value::Int(1)
            } else if number < -1 {
                absint(&value)
            } else {
                Value::Int(number)
            }
        }
        "default_ping_status" | "default_comment_status" => {
            if php_bytes(&value)? == b"0" || value == Value::String(Vec::new()) {
                Value::String(b"closed".to_vec())
            } else {
                value
            }
        }
        "blog_charset" => {
            let bytes = if let Value::String(bytes) = value {
                bytes
                    .into_iter()
                    .filter(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                    .collect()
            } else {
                Vec::new()
            };
            Value::String(bytes)
        }
        "blog_public" => Value::Int(if matches!(value, Value::Null) {
            1
        } else {
            value.to_int()
        }),
        "gmt_offset" => Value::String(if value.numeric_value().is_some() {
            php_bytes(&value)?
                .into_iter()
                .filter(|b| b.is_ascii_digit() || matches!(b, b':' | b'.' | b'-'))
                .collect()
        } else {
            Vec::new()
        }),
        "admin_email" | "new_admin_email" => {
            let Value::String(bytes) = &value else {
                return Err(SanitizeError(
                    "email column encoding/type diagnostic adapter",
                ));
            };
            // These supported database configurations store utf8mb4. Invalid
            // UTF-8 requires wpdb's diagnostic/fallback path, still unported.
            std::str::from_utf8(bytes)
                .map_err(|_| SanitizeError("invalid email column text diagnostic adapter"))?;
            let sanitized = email::sanitize_email(ctx, bytes);
            let Value::String(bytes) = &sanitized else {
                return Err(SanitizeError(
                    "non-string sanitized email diagnostic adapter",
                ));
            };
            if !email::is_email(ctx, bytes).to_bool() {
                return Err(SanitizeError("invalid email setting diagnostic adapter"));
            }
            sanitized
        }
        "blogdescription"
        | "blogname"
        | "date_format"
        | "time_format"
        | "mailserver_url"
        | "mailserver_login"
        | "mailserver_pass"
        | "upload_path"
        | "ping_sites"
        | "siteurl"
        | "home"
        | "WPLANG"
        | "illegal_names"
        | "limited_email_domains"
        | "banned_email_domains"
        | "timezone_string"
        | "permalink_structure"
        | "category_base"
        | "tag_base"
        | "default_role"
        | "moderation_keys"
        | "disallowed_keys" => {
            return Err(SanitizeError("dependent core setting sanitizer"));
        }
        _ => value,
    };
    Ok(apply_filters(
        ctx,
        &format!("sanitize_option_{option}"),
        value,
        &[Value::String(option.as_bytes().to_vec()), original],
    ))
}
