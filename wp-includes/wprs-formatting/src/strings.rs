//! Small formatting.php string helpers: slashes, padding, colours, tag and
//! MIME names, basenames and URL shortening. Each function is a direct port of
//! the pinned source; filters run through the request's hook registry.
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::Value;

/// formatting.php::untrailingslashit: rtrim( $value, '/\\' ).
pub fn untrailingslashit(value: &[u8]) -> Vec<u8> {
    let end = value
        .iter()
        .rposition(|&c| c != b'/' && c != b'\\')
        .map_or(0, |i| i + 1);
    value[..end].to_vec()
}

/// formatting.php::trailingslashit.
pub fn trailingslashit(value: &[u8]) -> Vec<u8> {
    let mut out = untrailingslashit(value);
    out.push(b'/');
    out
}

/// formatting.php::backslashit: a leading digit gains two backslashes, then
/// addcslashes( $value, 'A..Za..z' ) escapes every ASCII letter.
pub fn backslashit(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len() * 2 + 2);
    if value.first().is_some_and(u8::is_ascii_digit) {
        out.extend_from_slice(b"\\\\");
    }
    for &c in value {
        if c.is_ascii_alphabetic() {
            out.push(b'\\');
        }
        out.push(c);
    }
    out
}

/// formatting.php::zeroise: sprintf( '%0' . $threshold . 's', $number ).
/// A negative threshold reads as the `-` flag: zeros pad on the right.
pub fn zeroise(number: &[u8], threshold: i64) -> Vec<u8> {
    let width = threshold.unsigned_abs() as usize;
    if number.len() >= width {
        return number.to_vec();
    }
    let padding = vec![b'0'; width - number.len()];
    if threshold < 0 {
        [number, &padding].concat()
    } else {
        [&padding, number].concat()
    }
}

/// PCRE `$` without the D modifier also matches before one final newline.
fn before_final_newline(value: &[u8]) -> &[u8] {
    value.strip_suffix(b"\n").unwrap_or(value)
}

/// formatting.php::sanitize_hex_color: '' stays '', a match of
/// `|^#([A-Fa-f0-9]{3}){1,2}$|` is returned unchanged, anything else is null.
pub fn sanitize_hex_color(color: &[u8]) -> Option<Vec<u8>> {
    if color.is_empty() {
        return Some(Vec::new());
    }
    let body = before_final_newline(color);
    let valid = body.first() == Some(&b'#')
        && matches!(body.len() - 1, 3 | 6)
        && body[1..].iter().all(u8::is_ascii_hexdigit);
    valid.then(|| color.to_vec())
}

/// formatting.php::sanitize_hex_color_no_hash.
pub fn sanitize_hex_color_no_hash(color: &[u8]) -> Option<Vec<u8>> {
    let start = color.iter().position(|&c| c != b'#').unwrap_or(color.len());
    let color = &color[start..];
    if color.is_empty() {
        return Some(Vec::new());
    }
    // sanitize_hex_color() returns the input or '' only for '', so its
    // truthiness here is "matched and non-empty".
    let hashed = [b"#", color].concat();
    sanitize_hex_color(&hashed)
        .filter(|value| php_truthy(value))
        .map(|_| color.to_vec())
}

/// formatting.php::maybe_hash_hex_color.
pub fn maybe_hash_hex_color(color: &[u8]) -> Vec<u8> {
    match sanitize_hex_color_no_hash(color) {
        Some(unhashed) if php_truthy(&unhashed) => [b"#", unhashed.as_slice()].concat(),
        _ => color.to_vec(),
    }
}

/// A PHP string is falsy when it is '' or '0'.
fn php_truthy(value: &[u8]) -> bool {
    !value.is_empty() && value != b"0"
}

fn keep(value: &[u8], allowed: impl Fn(u8) -> bool) -> Vec<u8> {
    value.iter().copied().filter(|&c| allowed(c)).collect()
}

/// formatting.php::tag_escape: keep `[a-zA-Z0-9-_:]`, lowercase, then the
/// 'tag_escape' filter with the original name.
pub fn tag_escape<C: HookContext>(ctx: &mut C, tag_name: &[u8]) -> Value {
    let mut safe = keep(tag_name, |c| {
        c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b':')
    });
    safe.make_ascii_lowercase();
    apply_filters(
        ctx,
        "tag_escape",
        Value::String(safe),
        &[Value::String(tag_name.to_vec())],
    )
}

/// formatting.php::sanitize_mime_type: keep `[-+*.a-zA-Z0-9/]`, then the
/// 'sanitize_mime_type' filter with the original value.
pub fn sanitize_mime_type<C: HookContext>(ctx: &mut C, mime_type: &[u8]) -> Value {
    let sanitized = keep(mime_type, |c| {
        c.is_ascii_alphanumeric() || matches!(c, b'-' | b'+' | b'*' | b'.' | b'/')
    });
    apply_filters(
        ctx,
        "sanitize_mime_type",
        Value::String(sanitized),
        &[Value::String(mime_type.to_vec())],
    )
}

/// formatting.php::sanitize_locale_name: keep `[A-Za-z0-9_-]`, then the
/// 'sanitize_locale_name' filter with the original value.
pub fn sanitize_locale_name<C: HookContext>(ctx: &mut C, locale_name: &[u8]) -> Value {
    let sanitized = keep(locale_name, |c| {
        c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')
    });
    apply_filters(
        ctx,
        "sanitize_locale_name",
        Value::String(sanitized),
        &[Value::String(locale_name.to_vec())],
    )
}

/// formatting.php::seems_utf8 (deprecated in 6.9.0): the legacy byte-pattern
/// check, which still accepts 5- and 6-byte forms, overlongs and surrogates.
/// The _deprecated_function() notice is the caller's to raise.
pub fn seems_utf8(value: &[u8]) -> bool {
    let mut i = 0;
    while i < value.len() {
        let c = value[i];
        let n = if c < 0x80 {
            0
        } else if c & 0xE0 == 0xC0 {
            1
        } else if c & 0xF0 == 0xE0 {
            2
        } else if c & 0xF8 == 0xF0 {
            3
        } else if c & 0xFC == 0xF8 {
            4
        } else if c & 0xFE == 0xFC {
            5
        } else {
            return false;
        };
        for _ in 0..n {
            i += 1;
            if i == value.len() || value[i] & 0xC0 != 0x80 {
                return false;
            }
        }
        i += 1;
    }
    true
}

/// PHP basename() on POSIX for a path that holds no multibyte characters.
fn basename<'a>(path: &'a [u8], suffix: &[u8]) -> &'a [u8] {
    let end = path.iter().rposition(|&c| c != b'/').map_or(0, |i| i + 1);
    let trimmed = &path[..end];
    let start = trimmed
        .iter()
        .rposition(|&c| c == b'/')
        .map_or(0, |i| i + 1);
    let name = &trimmed[start..];
    if !suffix.is_empty() && suffix.len() < name.len() && name.ends_with(suffix) {
        &name[..name.len() - suffix.len()]
    } else {
        name
    }
}

/// formatting.php::wp_basename: urlencode, treat `%2F` and `%5C` as `/`,
/// basename() against the encoded name, then urldecode.
pub fn wp_basename(path: &[u8], suffix: &[u8]) -> Vec<u8> {
    let encoded = crate::query_arg::urlencode(path);
    let mut slashed = Vec::with_capacity(encoded.len());
    let mut i = 0;
    while i < encoded.len() {
        if encoded[i..].starts_with(b"%2F") || encoded[i..].starts_with(b"%5C") {
            slashed.push(b'/');
            i += 3;
        } else {
            slashed.push(encoded[i]);
            i += 1;
        }
    }
    wprs_php::functions::urldecode(basename(&slashed, suffix))
}

fn str_replace(value: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    let mut i = 0;
    while i < value.len() {
        if value[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(value[i]);
            i += 1;
        }
    }
    out
}

/// formatting.php::url_shorten: strip schemes and `www.`, untrailingslashit,
/// and cut to `$length - 3` bytes plus `&hellip;` when longer than `$length`.
pub fn url_shorten(url: &[u8], length: i64) -> Vec<u8> {
    let mut stripped = url.to_vec();
    for search in [&b"https://"[..], b"http://", b"www."] {
        stripped = str_replace(&stripped, search, b"");
    }
    let short = untrailingslashit(&stripped);
    if short.len() as i64 <= length {
        return short;
    }
    // substr( $short_url, 0, $length - 3 ): a negative length counts from the end.
    let keep = length - 3;
    let end = if keep >= 0 {
        (keep as usize).min(short.len())
    } else {
        short.len().saturating_sub(keep.unsigned_abs() as usize)
    };
    [&short[..end], b"&hellip;"].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_examples() {
        assert_eq!(trailingslashit(b"a/\\/"), b"a/");
        assert_eq!(backslashit(b"1a."), b"\\\\1\\a.");
        assert_eq!(zeroise(b"7", 3), b"007");
        assert_eq!(zeroise(b"7", -3), b"700");
        assert_eq!(sanitize_hex_color(b"#abc\n"), Some(b"#abc\n".to_vec()));
        assert_eq!(sanitize_hex_color(b"#abcd"), None);
        assert_eq!(maybe_hash_hex_color(b"##fff"), b"#fff");
        assert!(!seems_utf8(b"\xc3"));
        assert!(seems_utf8(b"\xf8\x80\x80\x80\x80"));
        assert_eq!(wp_basename(b"/a/b%2Fc.jpg", b".jpg"), b"b%2Fc");
        assert_eq!(
            wp_basename("/x/é .png".as_bytes(), b""),
            "é .png".as_bytes()
        );
        assert_eq!(url_shorten(b"https://www.example.com/", 35), b"example.com");
        assert_eq!(url_shorten(b"http://abcdef", 1), b"abcd&hellip;");
    }
}
