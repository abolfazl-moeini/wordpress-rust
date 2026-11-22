//! Context-free helpers from wp-includes/functions.php, WordPress 7.1.4,
//! proven by the golden suites named after each function.
use crate::functions::trim_default;
use crate::{Key, PhpArray, Value, absint};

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

/// A PHP array offset from a value: null is `''`, booleans and floats are
/// integers, and numeric strings are integer keys. Arrays and objects are
/// illegal offsets (None).
fn offset(value: &Value) -> Option<Key> {
    Some(match value {
        Value::Null => Key::String(Vec::new()),
        Value::Bool(_) | Value::Int(_) | Value::Float(_) => Key::Int(value.to_int()),
        Value::String(bytes) => Key::from_bytes(bytes.clone()),
        Value::Array(_) | Value::Object { .. } => return None,
    })
}

/// `$array[] = $value`: one past the largest integer key, or 0. These
/// arrays never lose keys, so the largest current key is PHP's
/// nNextFreeElement.
fn append(array: &mut PhpArray, value: Value) {
    let next = array
        .iter()
        .filter_map(|(k, _)| match k {
            Key::Int(n) => Some(*n),
            Key::String(_) => None,
        })
        .max()
        .map_or(Some(0), |n| n.checked_add(1));
    if let Some(next) = next {
        array.insert(Key::Int(next), value);
    }
}

/// isset( $array[ $key ] ).
fn isset<'a>(array: &'a PhpArray, key: &Key) -> Option<&'a Value> {
    array.get(key).filter(|v| !matches!(v, Value::Null))
}

/// `(string)` of a scalar.
fn strval(value: &Value) -> Vec<u8> {
    match value {
        Value::String(bytes) => bytes.clone(),
        Value::Float(f) => crate::storage::php_float_string(*f).into_bytes(),
        Value::Bool(false) | Value::Null => Vec::new(),
        other => other.to_int().to_string().into_bytes(),
    }
}

/// wp_parse_list( $input_list ): a string split on `[\s,]+` with empty
/// pieces dropped, or an array's scalar entries with their keys.
pub fn wp_parse_list(input_list: &Value) -> PhpArray {
    let mut out = PhpArray::new();
    if let Value::Array(array) = input_list {
        for (k, v) in array.iter() {
            if matches!(
                v,
                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
            ) {
                out.insert(k.clone(), v.clone());
            }
        }
        return out;
    }
    // PCRE \s without the u modifier: ASCII space, \t, \n, \v, \f, \r.
    let text = strval(input_list);
    for (i, piece) in text
        .split(|b| matches!(*b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r' | b','))
        .filter(|p| !p.is_empty())
        .enumerate()
    {
        out.insert(Key::Int(i as i64), Value::String(piece.to_vec()));
    }
    out
}

/// wp_parse_id_list( $input_list ): array_unique( array_map( 'absint', ... ) ),
/// keeping the first key of each value.
pub fn wp_parse_id_list(input_list: &Value) -> PhpArray {
    let mut out = PhpArray::new();
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for (k, v) in wp_parse_list(input_list).iter() {
        let id = absint(v);
        // array_unique compares (string) values.
        let text = strval(&id);
        if !seen.contains(&text) {
            seen.push(text);
            out.insert(k.clone(), id);
        }
    }
    out
}

/// wp_is_numeric_array( $data ): an array with no string keys.
pub fn wp_is_numeric_array(data: &Value) -> bool {
    matches!(data, Value::Array(a) if a.iter().all(|(k, _)| matches!(k, Key::Int(_))))
}

/// wp_array_slice_assoc( $input_array, $keys ): the set (non-null) entries
/// named by `$keys`, in the order of `$keys`.
pub fn wp_array_slice_assoc(input_array: &PhpArray, keys: &PhpArray) -> PhpArray {
    let mut slice = PhpArray::new();
    for (_, key) in keys.iter() {
        if let Some(key) = offset(key)
            && let Some(value) = isset(input_array, &key)
        {
            slice.insert(key, value.clone());
        }
    }
    slice
}

/// _wp_array_get( $input_array, $path, $default_value ).
pub fn _wp_array_get(input_array: &Value, path: &Value, default_value: &Value) -> Value {
    let Value::Array(path) = path else {
        return default_value.clone();
    };
    if path.is_empty() {
        return default_value.clone();
    }
    let mut current = input_array;
    for (_, element) in path.iter() {
        let Value::Array(array) = current else {
            return default_value.clone();
        };
        // A null element fails both isset() checks; other types are refused.
        let key = match element {
            Value::String(_) | Value::Int(_) => offset(element),
            _ => None,
        };
        match key.and_then(|k| array.get(&k)) {
            Some(next) => current = next,
            None => return default_value.clone(),
        }
    }
    current.clone()
}

/// _wp_array_set( &$input_array, $path, $value ). `$path` is read as a list
/// (`$path[ $i ]`); its values are taken in order here.
pub fn _wp_array_set(input_array: &mut Value, path: &Value, value: Value) {
    let (Value::Array(array), Value::Array(path)) = (input_array, path) else {
        return;
    };
    if path.is_empty()
        || !path
            .iter()
            .all(|(_, e)| matches!(e, Value::String(_) | Value::Int(_) | Value::Null))
    {
        return;
    }
    let keys: Vec<Key> = path.iter().filter_map(|(_, e)| offset(e)).collect();
    fn set(array: &mut PhpArray, keys: &[Key], value: Value) {
        let (last, parents) = keys.split_last().expect("non-empty path");
        let Some((first, rest)) = parents.split_first() else {
            array.insert(last.clone(), value);
            return;
        };
        if !matches!(array.get(first), Some(Value::Array(_))) {
            array.insert(first.clone(), Value::Array(PhpArray::new()));
        }
        if let Some(Value::Array(inner)) = array.get_mut(first) {
            let mut path = rest.to_vec();
            path.push(last.clone());
            set(inner, &path, value);
        }
    }
    set(array, &keys, value);
}

/// wp_checkdate( $month, $day, $year, $source_date ) with no `wp_checkdate`
/// filter: PHP checkdate() of the integer casts when all three are numeric.
pub fn wp_checkdate(month: &Value, day: &Value, year: &Value) -> bool {
    if [month, day, year]
        .iter()
        .any(|v| v.numeric_value().is_none())
    {
        return false;
    }
    let (m, d, y) = (month.to_int(), day.to_int(), year.to_int());
    if !(1..=32767).contains(&y) || !(1..=12).contains(&m) || d < 1 {
        return false;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    d <= days
}

/// wp_list_pluck( $input_list, $field, $index_key ) for array rows
/// (WP_List_Util::pluck). Other rows are skipped after _doing_it_wrong; a
/// missing field reads null.
pub fn wp_list_pluck(input_list: &Value, field: &Value, index_key: &Value) -> PhpArray {
    let mut out = PhpArray::new();
    let Value::Array(list) = input_list else {
        return out;
    };
    let Some(field) = offset(field) else {
        return out;
    };
    let pick = |row: &PhpArray| row.get(&field).cloned().unwrap_or(Value::Null);
    if !index_key.to_bool() {
        for (k, row) in list.iter() {
            if let Value::Array(row) = row {
                out.insert(k.clone(), pick(row));
            }
        }
        return out;
    }
    let index = offset(index_key);
    for (_, row) in list.iter() {
        let Value::Array(row) = row else { continue };
        let key = index.as_ref().and_then(|i| isset(row, i)).and_then(offset);
        match key {
            Some(key) => out.insert(key, pick(row)),
            None => append(&mut out, pick(row)),
        }
    }
    out
}

/// maybe_serialize( $data ): arrays and objects serialized, strings that
/// already look serialized (non-strict) serialized again, anything else
/// unchanged.
pub fn maybe_serialize(data: &Value) -> Value {
    let serialize = |value: &Value| {
        crate::storage::php_serialize(value).map_or(Value::Bool(false), Value::String)
    };
    match data {
        Value::Array(_) | Value::Object { .. } => serialize(data),
        Value::String(text) if crate::storage::is_serialized(text, false) => serialize(data),
        _ => data.clone(),
    }
}

/// maybe_unserialize( $data ): `@unserialize( trim( $data ) )` when the
/// string is strictly serialized, false when that fails.
pub fn maybe_unserialize(data: &Value) -> Value {
    match data {
        Value::String(text) if crate::storage::is_serialized(text, true) => {
            crate::storage::php_unserialize_prefix(trim_default(text)).unwrap_or(Value::Bool(false))
        }
        _ => data.clone(),
    }
}

/// wp_filter_object_list( $input_list, $args, $operator, $field ):
/// WP_List_Util::filter() with PHP 8 loose `==`, then pluck() when `$field`
/// is truthy. A list that is not an array gives an empty array.
pub fn wp_filter_object_list(
    input_list: &Value,
    args: &PhpArray,
    operator: &[u8],
    field: &Value,
) -> PhpArray {
    let Value::Array(list) = input_list else {
        return PhpArray::new();
    };
    let output = list_util_filter(list, args, operator);
    if field.to_bool() {
        return wp_list_pluck(&Value::Array(output), field, &Value::Null);
    }
    output
}

/// wp_list_filter( $input_list, $args, $operator ).
pub fn wp_list_filter(input_list: &Value, args: &PhpArray, operator: &[u8]) -> PhpArray {
    wp_filter_object_list(input_list, args, operator, &Value::Bool(false))
}

/// WP_List_Util::filter( $args, $operator ).
fn list_util_filter(list: &PhpArray, args: &PhpArray, operator: &[u8]) -> PhpArray {
    if args.is_empty() {
        return list.clone();
    }
    let operator = operator.to_ascii_uppercase();
    if !matches!(operator.as_slice(), b"AND" | b"OR" | b"NOT") {
        return PhpArray::new();
    }
    let count = args.iter().count();
    let mut filtered = PhpArray::new();
    for (key, obj) in list.iter() {
        let matched = args
            .iter()
            .filter(|(m_key, m_value)| match obj {
                Value::Array(row) => row.get(m_key).is_some_and(|v| m_value.loose_eq(v)),
                Value::Object { properties, .. } => {
                    isset(properties, m_key).is_some_and(|v| m_value.loose_eq(v))
                }
                _ => false,
            })
            .count();
        let keep = match operator.as_slice() {
            b"AND" => matched == count,
            b"OR" => matched > 0,
            _ => matched == 0,
        };
        if keep {
            filtered.insert(key.clone(), obj.clone());
        }
    }
    filtered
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
