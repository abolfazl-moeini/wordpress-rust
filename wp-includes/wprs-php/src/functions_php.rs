//! Context-free helpers from wp-includes/functions.php, WordPress 7.1.4,
//! proven by the golden suites named after each function.
use crate::functions::trim_default;
use crate::{Value, absint};

/// `stream_get_wrappers()` on the pinned reference PHP build, which
/// includes the `sqlsrv` and `compress.zstd` extension wrappers.
const STREAM_WRAPPERS: &[&[u8]] = &[
    b"compress.zlib",
    b"compress.bzip2",
    b"php",
    b"file",
    b"glob",
    b"data",
    b"http",
    b"ftp",
    b"https",
    b"ftps",
    b"phar",
    b"sqlsrv",
    b"zip",
    b"compress.zstd",
];

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// is_serialized_string(): a trimmed `s:` value ending in `";`.
pub fn is_serialized_string(data: &[u8]) -> bool {
    let data = trim_default(data);
    data.len() >= 4
        && data[1] == b':'
        && data.ends_with(b";")
        && data[0] == b's'
        && data[data.len() - 2] == b'"'
}

/// bool_from_yn(): true only for `y` in either case.
pub fn bool_from_yn(yn: &[u8]) -> bool {
    yn.eq_ignore_ascii_case(b"y")
}

/// wp_is_stream(): the text before the first `://` names a registered
/// stream wrapper.
pub fn wp_is_stream(path: &[u8]) -> bool {
    find(path, b"://").is_some_and(|at| STREAM_WRAPPERS.contains(&&path[..at]))
}

/// wp_normalize_path(): backslashes become slashes, a run of slashes after
/// the first character collapses (`|(?<=.)/+|`, where `.` does not match a
/// newline), and a Windows drive letter is uppercased. A stream wrapper
/// prefix is kept as it is.
pub fn wp_normalize_path(path: &[u8]) -> Vec<u8> {
    let (wrapper, rest) = match find(path, b"://") {
        Some(at) if wp_is_stream(path) => (&path[..at + 3], &path[at + 3..]),
        _ => (&path[..0], path),
    };
    let slashed: Vec<u8> = rest
        .iter()
        .map(|&b| if b == b'\\' { b'/' } else { b })
        .collect();
    let mut out = Vec::with_capacity(slashed.len());
    let mut i = 0;
    while i < slashed.len() {
        let byte = slashed[i];
        // A match needs a non-newline byte just before the first slash.
        if byte == b'/' && i > 0 && slashed[i - 1] != b'\n' {
            out.push(b'/');
            while i < slashed.len() && slashed[i] == b'/' {
                i += 1;
            }
            continue;
        }
        out.push(byte);
        i += 1;
    }
    if out.get(1) == Some(&b':') {
        out[0] = out[0].to_ascii_uppercase();
    }
    let mut normalized = wrapper.to_vec();
    normalized.extend(out);
    normalized
}

/// path_is_absolute(). The source first accepts a stream path naming an
/// existing directory or file, and a path equal to its realpath(); on a
/// POSIX host the realpath case is always also caught by the leading `/`.
pub fn path_is_absolute(path: &[u8]) -> bool {
    if wp_is_stream(path) && stream_path_exists(path) {
        return true;
    }
    if path.is_empty() || path[0] == b'.' {
        return false;
    }
    if path.len() >= 3 && path[0].is_ascii_alphabetic() && path[1] == b':' && path[2] == b'\\' {
        return true;
    }
    path[0] == b'/' || path[0] == b'\\'
}

/// is_dir() || is_file() for a stream path. Only the `file://` wrapper
/// reaches the local filesystem; the others answer false.
fn stream_path_exists(path: &[u8]) -> bool {
    let Some(local) = path.strip_prefix(b"file://") else {
        return false;
    };
    let Ok(local) = std::str::from_utf8(local) else {
        return false;
    };
    if local.contains('\0') {
        return false;
    }
    // An empty `file://` path names the current directory.
    let local = if local.is_empty() { "." } else { local };
    std::fs::metadata(local).is_ok_and(|m| m.is_dir() || m.is_file())
}

/// path_join(): an absolute `$path` wins; otherwise `$base` without its
/// trailing slashes, a slash and `$path`.
pub fn path_join(base: &[u8], path: &[u8]) -> Vec<u8> {
    if path_is_absolute(path) {
        return path.to_vec();
    }
    let end = base.iter().rposition(|&b| b != b'/').map_or(0, |i| i + 1);
    let mut out = base[..end].to_vec();
    out.push(b'/');
    out.extend_from_slice(path);
    out
}

/// mb_substr( $text, -3, 3 ) on UTF-8: the last three characters, where an
/// invalid byte counts as one character.
fn last_three_chars(text: &[u8]) -> &[u8] {
    let mut starts = Vec::new();
    let mut i = 0;
    while i < text.len() {
        starts.push(i);
        let width = match text[i] {
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => 1,
        };
        let valid = width > 1
            && i + width <= text.len()
            && std::str::from_utf8(&text[i..i + width]).is_ok();
        i += if valid { width } else { 1 };
    }
    let from = if starts.len() >= 3 {
        starts[starts.len() - 3]
    } else {
        0
    };
    &text[from..]
}

/// validate_file(): 0 valid, 1 directory traversal, 2 Windows drive path,
/// 3 not in the non-empty allow list.
pub fn validate_file(file: &[u8], allowed_files: &[Vec<u8>]) -> i32 {
    if file.is_empty() {
        return 0;
    }
    let file = wp_normalize_path(file);
    let allowed: Vec<Vec<u8>> = allowed_files.iter().map(|f| wp_normalize_path(f)).collect();
    if file == b"../" {
        return 1;
    }
    let mut traversals = 0;
    let mut i = 0;
    while let Some(at) = find(&file[i..], b"../") {
        traversals += 1;
        i += at + 3;
    }
    if traversals > 1 {
        return 1;
    }
    if traversals == 1 && last_three_chars(&file) != b"../" {
        return 1;
    }
    if !allowed.is_empty() && !allowed.contains(&file) {
        return 3;
    }
    if file.get(1) == Some(&b':') {
        return 2;
    }
    0
}

/// wp_is_uuid( $uuid, $version ): `version` is the integer value of a
/// numeric `$version` argument. A version other than 4 is refused (the
/// source also raises _doing_it_wrong there).
pub fn wp_is_uuid(uuid: &[u8], version: Option<i64>) -> bool {
    let groups: &[usize] = &[8, 4, 4, 4, 12];
    if version.is_some_and(|v| v != 4) {
        return false;
    }
    // `$` also matches before a final newline.
    let uuid = uuid.strip_suffix(b"\n").unwrap_or(uuid);
    let parts: Vec<&[u8]> = uuid.split(|&b| b == b'-').collect();
    let shaped = parts.len() == groups.len()
        && parts.iter().zip(groups).all(|(part, &len)| {
            part.len() == len && part.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        });
    shaped
        && (version.is_none()
            || (parts[2][0] == b'4' && matches!(parts[3][0], b'8' | b'9' | b'a' | b'b')))
}

/// get_status_header_desc(): the reason phrase for absint( $code ), or ''.
pub fn get_status_header_desc(code: &Value) -> &'static str {
    let Value::Int(code) = absint(code) else {
        return "";
    };
    match code {
        100 => "Continue",
        101 => "Switching Protocols",
        102 => "Processing",
        103 => "Early Hints",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        203 => "Non-Authoritative Information",
        204 => "No Content",
        205 => "Reset Content",
        206 => "Partial Content",
        207 => "Multi-Status",
        226 => "IM Used",
        300 => "Multiple Choices",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        305 => "Use Proxy",
        306 => "Reserved",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        402 => "Payment Required",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        406 => "Not Acceptable",
        407 => "Proxy Authentication Required",
        408 => "Request Timeout",
        409 => "Conflict",
        410 => "Gone",
        411 => "Length Required",
        412 => "Precondition Failed",
        413 => "Request Entity Too Large",
        414 => "Request-URI Too Long",
        415 => "Unsupported Media Type",
        416 => "Requested Range Not Satisfiable",
        417 => "Expectation Failed",
        418 => "I'm a teapot",
        421 => "Misdirected Request",
        422 => "Unprocessable Entity",
        423 => "Locked",
        424 => "Failed Dependency",
        425 => "Too Early",
        426 => "Upgrade Required",
        428 => "Precondition Required",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        451 => "Unavailable For Legal Reasons",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        505 => "HTTP Version Not Supported",
        506 => "Variant Also Negotiates",
        507 => "Insufficient Storage",
        510 => "Not Extended",
        511 => "Network Authentication Required",
        _ => "",
    }
}

/// wp_fuzzy_number_match( $expected, $actual, $precision ):
/// `abs( (float) $expected - (float) $actual ) <= $precision`.
pub fn wp_fuzzy_number_match(expected: &Value, actual: &Value, precision: &Value) -> bool {
    // A numeric precision compares as a float; NAN never matches.
    (expected.to_float() - actual.to_float()).abs() <= precision.to_float()
}

/// wp_is_heic_image_mime_type( $mime_type ): a strict in_array().
pub fn wp_is_heic_image_mime_type(mime_type: &[u8]) -> bool {
    matches!(
        mime_type,
        b"image/heic" | b"image/heif" | b"image/heic-sequence" | b"image/heif-sequence"
    )
}

/// human_readable_duration( $duration ) without a locale: false (None)
/// unless the trimmed duration is `ii:ss` or `HH:ii:ss`.
pub fn human_readable_duration(duration: &[u8]) -> Option<String> {
    // empty( $duration ): '' and '0'.
    if duration.is_empty() || duration == b"0" {
        return None;
    }
    let duration = trim_default(duration);
    let duration = duration.strip_prefix(b"-").unwrap_or(duration);
    let parts: Vec<&[u8]> = duration.split(|b| *b == b':').collect();
    // `[0-5]?[0-9]` and `[0-9]+`; the regex `$` would also accept one
    // final newline, but trim() already removed it.
    let digits = |s: &[u8], bounded: bool| {
        !s.is_empty()
            && s.iter().all(u8::is_ascii_digit)
            && (!bounded || s.len() == 1 || (s.len() == 2 && s[0] <= b'5'))
    };
    let (hour, minute, second) = match parts.as_slice() {
        [h, m, s] if digits(h, false) && digits(m, true) && digits(s, true) => (Some(*h), *m, *s),
        [m, s] if digits(m, true) && digits(s, true) => (None, *m, *s),
        _ => return None,
    };
    let unit = |value: &[u8], one: &str, many: &str| {
        // (int) saturates; _n() is singular only when (int) $number is 1.
        let n = Value::String(value.to_vec()).to_int();
        format!("{n} {}", if n == 1 { one } else { many })
    };
    let mut out = Vec::new();
    if let Some(hour) = hour {
        out.push(unit(hour, "hour", "hours"));
    }
    out.push(unit(minute, "minute", "minutes"));
    out.push(unit(second, "second", "seconds"));
    Some(out.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_keeps_newline_preceded_slash_runs() {
        assert_eq!(wp_normalize_path(b"\n//x"), b"\n//x");
        assert_eq!(wp_normalize_path(b"a\\\\b//c"), b"a/b/c");
        assert_eq!(wp_normalize_path(b"//share//x"), b"//share/x");
        assert_eq!(wp_normalize_path(b"c:\\x"), b"C:/x");
        assert_eq!(wp_normalize_path(b"php://a//b"), b"php://a/b");
    }

    #[test]
    fn duration_and_fuzzy_match() {
        assert_eq!(
            human_readable_duration(b" -01:02:03\n").as_deref(),
            Some("1 hour, 2 minutes, 3 seconds")
        );
        assert_eq!(human_readable_duration(b"60:00"), None);
        assert!(wp_fuzzy_number_match(
            &Value::String(b" 1.5abc".to_vec()),
            &Value::Int(2),
            &Value::Int(1)
        ));
        assert!(!wp_fuzzy_number_match(
            &Value::Float(f64::NAN),
            &Value::Int(0),
            &Value::Int(1)
        ));
    }

    #[test]
    fn validate_file_codes() {
        assert_eq!(validate_file(b"dir/../", &[]), 0);
        assert_eq!(validate_file(b"a/../b", &[]), 1);
        assert_eq!(validate_file(b"C:/x", &[]), 2);
        assert_eq!(validate_file(b"x", &[b"y".to_vec()]), 3);
    }
}
