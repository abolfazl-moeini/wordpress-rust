//! wp-includes/deprecated.php: the formatting and escaping wrappers.
//!
//! Each function fires `_deprecated_function` first, exactly as the pinned PHP
//! does, then delegates to the current implementation. `wp_debug` stands for
//! `WP_DEBUG`, which only decides whether the trigger-error filter runs.
use crate::comment::addslashes;
use crate::escaping::{self, EscapeContext};
use crate::url::{self, UrlContext};
use wprs_hooks::{HookContext, deprecated_function};
use wprs_php::Value;

fn notice<C: HookContext>(
    ctx: &mut C,
    name: &[u8],
    version: &[u8],
    replacement: &[u8],
    debug: bool,
) {
    deprecated_function(ctx, name, version, replacement, debug);
}

/// deprecated.php::addslashes_gpc
pub fn addslashes_gpc<C: HookContext>(ctx: &mut C, value: Value, wp_debug: bool) -> Value {
    notice(ctx, b"addslashes_gpc", b"7.0.0", b"wp_slash()", wp_debug);
    crate::deep::wp_slash(value)
}

/// deprecated.php::attribute_escape
pub fn attribute_escape<C>(ctx: &mut C, text: &[u8], wp_debug: bool) -> Result<Value, String>
where
    C: EscapeContext,
    C::Error: std::fmt::Display,
{
    notice(ctx, b"attribute_escape", b"2.8.0", b"esc_attr()", wp_debug);
    escaping::esc_attr(ctx, text).map_err(|e| e.to_string())
}

/// deprecated.php::js_escape
pub fn js_escape<C>(ctx: &mut C, text: &[u8], wp_debug: bool) -> Result<Value, String>
where
    C: EscapeContext,
    C::Error: std::fmt::Display,
{
    notice(ctx, b"js_escape", b"2.8.0", b"esc_js()", wp_debug);
    escaping::esc_js(ctx, text).map_err(|e| e.to_string())
}

/// deprecated.php::clean_url. `$context == 'db'` names the argument in the notice.
pub fn clean_url<C>(
    ctx: &mut C,
    url_value: Value,
    protocols: Value,
    context: Value,
    wp_debug: bool,
) -> Result<Value, String>
where
    C: EscapeContext + UrlContext,
    C::Error: std::fmt::Display,
{
    if context == Value::String(b"db".to_vec()) {
        notice(
            ctx,
            b"clean_url( $context = 'db' )",
            b"3.0.0",
            b"sanitize_url()",
            wp_debug,
        );
    } else {
        notice(ctx, b"clean_url", b"3.0.0", b"esc_url()", wp_debug);
    }
    url::esc_url(ctx, url_value, protocols, context).map_err(|e| e.to_string())
}

/// The extra arguments of a `wp_specialchars()` call; `None` means a
/// one-argument call, which PHP routes to `esc_html()`.
pub struct SpecialcharsArgs<'a> {
    pub quote_style: &'a Value,
    pub charset: &'a Value,
    pub double_encode: bool,
}

/// deprecated.php::wp_specialchars
pub fn wp_specialchars<C>(
    ctx: &mut C,
    text: &[u8],
    args: Option<SpecialcharsArgs<'_>>,
    wp_debug: bool,
) -> Result<Value, String>
where
    C: EscapeContext,
    C::Error: std::fmt::Display,
{
    notice(ctx, b"wp_specialchars", b"2.8.0", b"esc_html()", wp_debug);
    match args {
        Some(a) => escaping::specialchars(ctx, text, a.quote_style, a.charset, a.double_encode)
            .map(Value::String)
            .map_err(|e| e.to_string()),
        None => escaping::esc_html(ctx, text).map_err(|e| e.to_string()),
    }
}

/// deprecated.php::like_escape
pub fn like_escape<C: HookContext>(ctx: &mut C, text: &[u8], wp_debug: bool) -> Vec<u8> {
    notice(ctx, b"like_escape", b"4.0.0", b"wpdb::esc_like()", wp_debug);
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        if b == b'%' || b == b'_' {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

/// deprecated.php::format_to_post
pub fn format_to_post<C: HookContext>(ctx: &mut C, content: Value, wp_debug: bool) -> Value {
    notice(ctx, b"format_to_post", b"3.9.0", b"", wp_debug);
    content
}

/// deprecated.php::wp_kses_js_entities: `%&\s*\{[^}]*(\}\s*;?|$)%` removed.
pub fn wp_kses_js_entities<C: HookContext>(ctx: &mut C, content: &[u8], wp_debug: bool) -> Vec<u8> {
    notice(ctx, b"wp_kses_js_entities", b"4.7.0", b"", wp_debug);
    let is_space = |b: u8| matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r');
    let mut out = Vec::with_capacity(content.len());
    let mut i = 0;
    while i < content.len() {
        if content[i] == b'&' {
            let mut j = i + 1;
            while j < content.len() && is_space(content[j]) {
                j += 1;
            }
            if content.get(j) == Some(&b'{') {
                j += 1;
                while j < content.len() && content[j] != b'}' {
                    j += 1;
                }
                if j < content.len() {
                    j += 1; // the closing brace
                    while j < content.len() && is_space(content[j]) {
                        j += 1;
                    }
                    // `;?` backtracks nothing: trailing space is taken before it.
                    if content.get(j) == Some(&b';') {
                        j += 1;
                    }
                }
                i = j;
                continue;
            }
        }
        out.push(content[i]);
        i += 1;
    }
    out
}

/// The argument of `clean_pre()`: a preg match array or a plain string.
pub enum CleanPre<'a> {
    Matches(&'a [u8], &'a [u8]),
    Text(&'a [u8]),
}

fn replace_all(text: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

/// deprecated.php::clean_pre
pub fn clean_pre<C: HookContext>(ctx: &mut C, matches: CleanPre<'_>, wp_debug: bool) -> Vec<u8> {
    notice(ctx, b"clean_pre", b"3.4.0", b"", wp_debug);
    let mut text = match matches {
        CleanPre::Matches(a, b) => [a, b, b"</pre>".as_slice()].concat(),
        CleanPre::Text(t) => t.to_vec(),
    };
    for br in [b"<br />".as_slice(), b"<br/>", b"<br>"] {
        text = replace_all(&text, br, b"");
    }
    text = replace_all(&text, b"<p>", b"\n");
    replace_all(&text, b"</p>", b"")
}

/// deprecated.php::funky_javascript_callback
pub fn funky_javascript_callback(hex_digits: &[u8]) -> Vec<u8> {
    let mut n: u64 = 0;
    for &b in hex_digits {
        if let Some(d) = (b as char).to_digit(16) {
            n = n.wrapping_mul(16).wrapping_add(u64::from(d));
        }
    }
    format!("&#{n};").into_bytes()
}

/// deprecated.php::funky_javascript_fix. `ie` is `$is_winIE || $is_macIE`.
pub fn funky_javascript_fix<C: HookContext>(
    ctx: &mut C,
    text: &[u8],
    ie: bool,
    wp_debug: bool,
) -> Vec<u8> {
    notice(ctx, b"funky_javascript_fix", b"3.0.0", b"", wp_debug);
    if !ie {
        return text.to_vec();
    }
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i] == b'%'
            && text.get(i + 1) == Some(&b'u')
            && text.len() >= i + 6
            && text[i + 2..i + 6]
                .iter()
                .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(b))
        {
            out.extend(funky_javascript_callback(&text[i + 2..i + 6]));
            i += 6;
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

/// deprecated.php::addslashes_strings_only
pub fn addslashes_strings_only(value: Value) -> Value {
    match value {
        Value::String(s) => Value::String(addslashes(&s)),
        other => other,
    }
}

/// deprecated.php::wp_slash_strings_only
pub fn wp_slash_strings_only(value: Value) -> Value {
    crate::deep::map_deep(value, &mut addslashes_strings_only)
}
