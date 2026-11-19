use crate::Value;

/// PHP trim() with its default character list (space, tab, LF, CR, NUL, VT).
/// Form-feed is deliberately preserved, unlike Rust's ASCII trimming.
pub fn trim_default(input: &[u8]) -> &[u8] {
    let trimmed = |b: &u8| matches!(*b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 11);
    let start = input
        .iter()
        .position(|b| !trimmed(b))
        .unwrap_or(input.len());
    let end = input
        .iter()
        .rposition(|b| !trimmed(b))
        .map_or(start, |i| i + 1);
    &input[start..end]
}

/// Port of wp-includes/load.php::absint, WordPress 7.1.4.
/// PHP abs(INT_MIN) returns a float; preserve that observable type.
pub fn absint(value: &Value) -> Value {
    match value.to_int().checked_abs() {
        Some(value) => Value::Int(value),
        None => Value::Float(-(i64::MIN as f64)),
    }
}

/// Port of wp-includes/functions.php::wp_validate_boolean, WordPress 7.1.4.
pub fn wp_validate_boolean(value: &Value) -> bool {
    if let Value::String(bytes) = value
        && bytes.eq_ignore_ascii_case(b"false")
    {
        return false;
    }
    value.to_bool()
}

/// PHP urldecode: `+` is a space and valid `%XX` octets decode.
pub fn urldecode(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        match text[i] {
            b'+' => out.push(b' '),
            b'%' if text.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
                && text.get(i + 2).is_some_and(u8::is_ascii_hexdigit) =>
            {
                let hex = std::str::from_utf8(&text[i + 1..i + 3]).expect("hex digits");
                out.push(u8::from_str_radix(hex, 16).expect("hex digits"));
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    out
}

/// PHP parse_str/$_GET population for flat keys: pairs split on `&`, both
/// sides urldecoded, leading spaces dropped, and ` `/`.` in names become `_`.
/// Bracketed array keys are not ported and return None.
pub fn parse_str(query: &[u8]) -> Option<crate::PhpArray> {
    let mut out = crate::PhpArray::new();
    for pair in query.split(|c| *c == b'&') {
        if pair.is_empty() {
            continue;
        }
        let (name, value) = match pair.iter().position(|c| *c == b'=') {
            Some(at) => (&pair[..at], &pair[at + 1..]),
            None => (pair, &b""[..]),
        };
        let mut name = urldecode(name);
        while name.first() == Some(&b' ') {
            name.remove(0);
        }
        if name.is_empty() {
            continue;
        }
        if name.contains(&b'[') {
            return None;
        }
        for c in name.iter_mut() {
            if matches!(*c, b' ' | b'.') {
                *c = b'_';
            }
        }
        out.insert(
            crate::Key::from_bytes(name),
            crate::Value::String(urldecode(value)),
        );
    }
    Some(out)
}

/// parse_str() that also accepts the plain list form `name[]=value`
/// (appended to `$name`, replacing a string value) and the integer-keyed
/// form `name[5]=value` (a canonical decimal key). Every other bracketed
/// name is refused with None, as in [`parse_str`].
pub fn parse_str_lists(query: &[u8]) -> Option<crate::PhpArray> {
    let mut out = crate::PhpArray::new();
    for pair in query.split(|c| *c == b'&') {
        if pair.is_empty() {
            continue;
        }
        let (name, value) = match pair.iter().position(|c| *c == b'=') {
            Some(at) => (&pair[..at], &pair[at + 1..]),
            None => (pair, &b""[..]),
        };
        let mut name = urldecode(name);
        while name.first() == Some(&b' ') {
            name.remove(0);
        }
        if name.is_empty() {
            continue;
        }
        let list = name.ends_with(b"[]");
        let mut index = None;
        if list {
            name.truncate(name.len() - 2);
        } else if name.ends_with(b"]")
            && let Some(open) = name.iter().rposition(|c| *c == b'[')
        {
            let digits = &name[open + 1..name.len() - 1];
            let canonical = !digits.is_empty()
                && digits.iter().all(u8::is_ascii_digit)
                && (digits == b"0" || digits[0] != b'0')
                && digits.len() < 19;
            if !canonical {
                return None;
            }
            index = std::str::from_utf8(digits).ok()?.parse::<i64>().ok();
            name.truncate(open);
        }
        if name.is_empty() || name.contains(&b'[') || name.contains(&b']') {
            return None;
        }
        for c in name.iter_mut() {
            if matches!(*c, b' ' | b'.') {
                *c = b'_';
            }
        }
        let key = crate::Key::from_bytes(name);
        let value = crate::Value::String(urldecode(value));
        if let Some(index) = index {
            let mut items = match out.get(&key) {
                Some(crate::Value::Array(items)) => items.clone(),
                _ => crate::PhpArray::new(),
            };
            items.insert(crate::Key::Int(index), value);
            out.insert(key, crate::Value::Array(items));
        } else if list {
            let mut items = match out.get(&key) {
                Some(crate::Value::Array(items)) => items.clone(),
                _ => crate::PhpArray::new(),
            };
            let next = items
                .iter()
                .filter_map(|(k, _)| match k {
                    crate::Key::Int(n) => Some(*n + 1),
                    crate::Key::String(_) => None,
                })
                .max()
                .unwrap_or(0);
            items.insert(crate::Key::Int(next), value);
            out.insert(key, crate::Value::Array(items));
        } else {
            out.insert(key, value);
        }
    }
    Some(out)
}

/// PHP md5() as lowercase hex.
pub fn md5_hex(data: &[u8]) -> String {
    use md5::Digest;
    md5::Md5::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod parse_lists_tests {
    #[test]
    fn indexed_and_list_keys() {
        let parsed =
            super::parse_str_lists(b"action=delete&users%5B%5D=9&error=true&delete_option[5]=x")
                .unwrap();
        assert_eq!(parsed.iter().count(), 4);
    }
}
