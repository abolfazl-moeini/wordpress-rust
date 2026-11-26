//! `SimplePie\Misc`: the string helpers that need no registry or network.
use super::super::requests::{Thrown, zend_type};
use wprs_php::{Key, PhpArray, Value};

const MISC: &str = "SimplePie\\Misc";

/// A `string` parameter as a weakly typed call passes it.
pub fn string_param(
    function: &str,
    position: usize,
    name: &str,
    value: &Value,
) -> Result<Vec<u8>, Thrown> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(value.to_string_bytes()),
        other => Err(type_error(function, position, name, "string", other)),
    }
}

/// An `int` parameter as a weakly typed call passes it.
pub fn int_param(
    function: &str,
    position: usize,
    name: &str,
    value: &Value,
) -> Result<i64, Thrown> {
    match value {
        Value::Int(i) => Ok(*i),
        Value::Bool(b) => Ok(i64::from(*b)),
        // A fractional float is deprecated but still truncated.
        Value::Float(f) if f.is_finite() => Ok(f.trunc() as i64),
        Value::String(s) => {
            let text = String::from_utf8_lossy(s);
            match text.trim().parse::<i64>() {
                Ok(i)
                    if !s.is_empty()
                        && s.iter()
                            .all(|b| b.is_ascii_digit() || matches!(b, b'-' | b'+' | b' ')) =>
                {
                    Ok(i)
                }
                _ => Err(type_error(function, position, name, "int", value)),
            }
        }
        other => Err(type_error(function, position, name, "int", other)),
    }
}

fn type_error(
    function: &str,
    position: usize,
    name: &str,
    expected: &str,
    value: &Value,
) -> Thrown {
    Thrown {
        class: "TypeError",
        message: format!(
            "{MISC}::{function}(): Argument #{position} (${name}) must be of type {expected}, {} given",
            zend_type(value)
        ),
    }
}

/// `codepoint_to_utf8( $codepoint )`: `None` is `false`.
pub fn codepoint_to_utf8(codepoint: i64) -> Option<Vec<u8>> {
    let cp = codepoint;
    Some(if cp < 0 {
        return None;
    } else if cp <= 0x7f {
        vec![cp as u8]
    } else if cp <= 0x7ff {
        vec![(0xc0 | (cp >> 6)) as u8, (0x80 | (cp & 0x3f)) as u8]
    } else if cp <= 0xffff {
        vec![
            (0xe0 | (cp >> 12)) as u8,
            (0x80 | ((cp >> 6) & 0x3f)) as u8,
            (0x80 | (cp & 0x3f)) as u8,
        ]
    } else if cp <= 0x10ffff {
        vec![
            (0xf0 | (cp >> 18)) as u8,
            (0x80 | ((cp >> 12) & 0x3f)) as u8,
            (0x80 | ((cp >> 6) & 0x3f)) as u8,
            (0x80 | (cp & 0x3f)) as u8,
        ]
    } else {
        vec![0xEF, 0xBF, 0xBD]
    })
}

/// `is_remote_uri( $uri )`.
pub fn is_remote_uri(uri: &[u8]) -> bool {
    matches!(
        wprs_php::pcre::preg_match(b"/^https?:\\/\\//i", uri),
        Ok(Some(_))
    )
}

/// `space_separated_tokens( $string )`.
pub fn space_separated_tokens(string: &[u8]) -> Vec<Vec<u8>> {
    let space = |b: &u8| matches!(b, 0x20 | 0x09 | 0x0A | 0x0B | 0x0C | 0x0D);
    let mut position = string.iter().take_while(|b| space(b)).count();
    let mut tokens = Vec::new();
    while position < string.len() {
        let len = string[position..].iter().take_while(|b| !space(b)).count();
        tokens.push(string[position..position + len].to_vec());
        position += len;
        position += string[position..].iter().take_while(|b| space(b)).count();
    }
    tokens
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|at| at + from)
}

/// `strip_comments( $data )`.
pub fn strip_comments(data: &[u8]) -> Vec<u8> {
    let mut data = data.to_vec();
    let mut output = Vec::new();
    while let Some(start) = find(&data, b"<!--", 0) {
        output.extend_from_slice(&data[..start]);
        match find(&data, b"-->", start) {
            Some(end) => data = data[end + 3..].to_vec(),
            None => data.clear(),
        }
    }
    output.extend(data);
    output
}

/// `time_hms( $seconds )`.
pub fn time_hms(seconds: i64) -> Vec<u8> {
    let mut time = String::new();
    let hours = (seconds as f64 / 3600.0).floor();
    let remainder = seconds % 3600;
    if hours > 0.0 {
        time.push_str(&format!("{hours}:"));
    }
    let minutes = (remainder as f64 / 60.0).floor();
    let seconds = remainder % 60;
    let minutes = if minutes < 10.0 && hours > 0.0 {
        format!("0{minutes}")
    } else {
        format!("{minutes}")
    };
    let seconds = if seconds < 10 {
        format!("0{seconds}")
    } else {
        format!("{seconds}")
    };
    time.push_str(&format!("{minutes}:{seconds}"));
    time.into_bytes()
}

/// `uncomment_rfc822( $string )`.
pub fn uncomment_rfc822(string: &[u8]) -> Vec<u8> {
    let length = string.len();
    let mut position = 0usize;
    let mut depth = 0i64;
    let mut output = Vec::new();
    while position < length {
        let Some(pos) = find(string, b"(", position) else {
            break;
        };
        output.extend_from_slice(&string[position..pos]);
        position = pos + 1;
        // $string[-1] is the last byte when the parenthesis is the first one.
        let escaped = string[if pos == 0 { length - 1 } else { pos - 1 }] == b'\\';
        if !escaped {
            depth += 1;
            while depth != 0 && position < length {
                position += string[position..]
                    .iter()
                    .take_while(|b| !matches!(b, b'(' | b')'))
                    .count();
                if position > 0 && string[position - 1] == b'\\' {
                    position += 1;
                    continue;
                } else if let Some(c) = string.get(position) {
                    match c {
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    position += 1;
                } else {
                    break;
                }
            }
        } else {
            output.push(b'(');
        }
    }
    output.extend_from_slice(string.get(position..).unwrap_or_default());
    output
}

fn lower_trim(bytes: &[u8]) -> Vec<u8> {
    wprs_php::functions::trim_default(bytes).to_ascii_lowercase()
}

fn attribute(attribs: &PhpArray, name: &str) -> Option<Vec<u8>> {
    match attribs.get(&Key::from_bytes(Vec::new())) {
        Some(Value::Array(inner)) => match inner.get(&Key::from_bytes(name.as_bytes().to_vec())) {
            Some(Value::Null) | None => None,
            Some(v) => Some(v.to_string_bytes()),
        },
        _ => None,
    }
}

/// `atom_03_construct_type( $attribs )`.
pub fn atom_03_construct_type(attribs: &PhpArray) -> i64 {
    let mode = match attribute(attribs, "mode") {
        Some(m) if lower_trim(&m) == b"base64" => 8,
        _ => 0,
    };
    match attribute(attribs, "type") {
        Some(t) => match lower_trim(&t).as_slice() {
            b"text" | b"text/plain" => 1 | mode,
            b"html" | b"text/html" => 2 | mode,
            b"xhtml" | b"application/xhtml+xml" => 4 | mode,
            _ => mode,
        },
        None => 1 | mode,
    }
}

/// `atom_10_construct_type( $attribs )`.
pub fn atom_10_construct_type(attribs: &PhpArray) -> i64 {
    match attribute(attribs, "type") {
        Some(t) => match lower_trim(&t).as_slice() {
            b"text" => 1,
            b"html" => 2,
            b"xhtml" => 4,
            _ => 0,
        },
        None => 1,
    }
}

/// `parse_mime( $mime )`.
pub fn parse_mime(mime: &[u8]) -> Vec<u8> {
    match mime.iter().position(|b| *b == b';') {
        None => wprs_php::functions::trim_default(mime).to_vec(),
        Some(pos) => wprs_php::functions::trim_default(&mime[..pos]).to_vec(),
    }
}

/// `percent_encoding_normalization( $match )` for the match `%XX`.
pub fn percent_encoding_normalization(matched: &[u8]) -> Vec<u8> {
    let hex = matched.get(1..).unwrap_or_default();
    let integer = hex
        .iter()
        .filter_map(|b| (*b as char).to_digit(16))
        .fold(0u32, |acc, d| acc * 16 + d);
    if (0x41..=0x5A).contains(&integer)
        || (0x61..=0x7A).contains(&integer)
        || (0x30..=0x39).contains(&integer)
        || matches!(integer, 0x2D | 0x2E | 0x5F | 0x7E)
    {
        return vec![integer as u8];
    }
    matched.to_ascii_uppercase()
}

/// `parse_str( $str )`: name => list of values (`Value::Null` for no `=`).
pub fn parse_str(input: &[u8]) -> PhpArray {
    let mut out = PhpArray::new();
    for section in input.split(|b| *b == b'&') {
        let (name, value) = match section.iter().position(|b| *b == b'=') {
            Some(at) => (
                wprs_php::functions::urldecode(&section[..at]),
                Value::String(wprs_php::functions::urldecode(&section[at + 1..])),
            ),
            None => (wprs_php::functions::urldecode(section), Value::Null),
        };
        let key = Key::from_bytes(name);
        let mut list = match out.get(&key) {
            Some(Value::Array(l)) => l.clone(),
            _ => PhpArray::new(),
        };
        let next = list.iter().count() as i64;
        list.insert(Key::Int(next), value);
        out.insert(key, Value::Array(list));
    }
    out
}

/// `windows_1252_to_utf8( $string )`.
pub fn windows_1252_to_utf8(string: &[u8]) -> Vec<u8> {
    const TABLE: [&[u8]; 128] = [
        &[0xE2, 0x82, 0xAC],
        &[0xEF, 0xBF, 0xBD],
        &[0xE2, 0x80, 0x9A],
        &[0xC6, 0x92],
        &[0xE2, 0x80, 0x9E],
        &[0xE2, 0x80, 0xA6],
        &[0xE2, 0x80, 0xA0],
        &[0xE2, 0x80, 0xA1],
        &[0xCB, 0x86],
        &[0xE2, 0x80, 0xB0],
        &[0xC5, 0xA0],
        &[0xE2, 0x80, 0xB9],
        &[0xC5, 0x92],
        &[0xEF, 0xBF, 0xBD],
        &[0xC5, 0xBD],
        &[0xEF, 0xBF, 0xBD],
        &[0xEF, 0xBF, 0xBD],
        &[0xE2, 0x80, 0x98],
        &[0xE2, 0x80, 0x99],
        &[0xE2, 0x80, 0x9C],
        &[0xE2, 0x80, 0x9D],
        &[0xE2, 0x80, 0xA2],
        &[0xE2, 0x80, 0x93],
        &[0xE2, 0x80, 0x94],
        &[0xCB, 0x9C],
        &[0xE2, 0x84, 0xA2],
        &[0xC5, 0xA1],
        &[0xE2, 0x80, 0xBA],
        &[0xC5, 0x93],
        &[0xEF, 0xBF, 0xBD],
        &[0xC5, 0xBE],
        &[0xC5, 0xB8],
        &[0xC2, 0xA0],
        &[0xC2, 0xA1],
        &[0xC2, 0xA2],
        &[0xC2, 0xA3],
        &[0xC2, 0xA4],
        &[0xC2, 0xA5],
        &[0xC2, 0xA6],
        &[0xC2, 0xA7],
        &[0xC2, 0xA8],
        &[0xC2, 0xA9],
        &[0xC2, 0xAA],
        &[0xC2, 0xAB],
        &[0xC2, 0xAC],
        &[0xC2, 0xAD],
        &[0xC2, 0xAE],
        &[0xC2, 0xAF],
        &[0xC2, 0xB0],
        &[0xC2, 0xB1],
        &[0xC2, 0xB2],
        &[0xC2, 0xB3],
        &[0xC2, 0xB4],
        &[0xC2, 0xB5],
        &[0xC2, 0xB6],
        &[0xC2, 0xB7],
        &[0xC2, 0xB8],
        &[0xC2, 0xB9],
        &[0xC2, 0xBA],
        &[0xC2, 0xBB],
        &[0xC2, 0xBC],
        &[0xC2, 0xBD],
        &[0xC2, 0xBE],
        &[0xC2, 0xBF],
        &[0xC3, 0x80],
        &[0xC3, 0x81],
        &[0xC3, 0x82],
        &[0xC3, 0x83],
        &[0xC3, 0x84],
        &[0xC3, 0x85],
        &[0xC3, 0x86],
        &[0xC3, 0x87],
        &[0xC3, 0x88],
        &[0xC3, 0x89],
        &[0xC3, 0x8A],
        &[0xC3, 0x8B],
        &[0xC3, 0x8C],
        &[0xC3, 0x8D],
        &[0xC3, 0x8E],
        &[0xC3, 0x8F],
        &[0xC3, 0x90],
        &[0xC3, 0x91],
        &[0xC3, 0x92],
        &[0xC3, 0x93],
        &[0xC3, 0x94],
        &[0xC3, 0x95],
        &[0xC3, 0x96],
        &[0xC3, 0x97],
        &[0xC3, 0x98],
        &[0xC3, 0x99],
        &[0xC3, 0x9A],
        &[0xC3, 0x9B],
        &[0xC3, 0x9C],
        &[0xC3, 0x9D],
        &[0xC3, 0x9E],
        &[0xC3, 0x9F],
        &[0xC3, 0xA0],
        &[0xC3, 0xA1],
        &[0xC3, 0xA2],
        &[0xC3, 0xA3],
        &[0xC3, 0xA4],
        &[0xC3, 0xA5],
        &[0xC3, 0xA6],
        &[0xC3, 0xA7],
        &[0xC3, 0xA8],
        &[0xC3, 0xA9],
        &[0xC3, 0xAA],
        &[0xC3, 0xAB],
        &[0xC3, 0xAC],
        &[0xC3, 0xAD],
        &[0xC3, 0xAE],
        &[0xC3, 0xAF],
        &[0xC3, 0xB0],
        &[0xC3, 0xB1],
        &[0xC3, 0xB2],
        &[0xC3, 0xB3],
        &[0xC3, 0xB4],
        &[0xC3, 0xB5],
        &[0xC3, 0xB6],
        &[0xC3, 0xB7],
        &[0xC3, 0xB8],
        &[0xC3, 0xB9],
        &[0xC3, 0xBA],
        &[0xC3, 0xBB],
        &[0xC3, 0xBC],
        &[0xC3, 0xBD],
        &[0xC3, 0xBE],
        &[0xC3, 0xBF],
    ];
    let mut out = Vec::with_capacity(string.len());
    for b in string {
        if *b >= 0x80 {
            out.extend_from_slice(TABLE[usize::from(*b) - 0x80]);
        } else {
            out.push(*b);
        }
    }
    out
}
