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

/// PCRE `\s` without UTF/UCP: the ASCII whitespace set, VT included.
fn pcre_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

/// formatting.php::_split_str_by_whitespace: breaks `text` into chunks of at
/// most `goal` bytes at whitespace, each chunk keeping its trailing space;
/// a word longer than `goal` stays whole. A falsy rest ("" or "0") is dropped.
pub fn split_str_by_whitespace(text: &[u8], goal: i64) -> Vec<Vec<u8>> {
    // strtr() maps whitespace to NUL, so a NUL already in the text splits too.
    let space = |c: u8| matches!(c, b'\r' | b'\n' | b'\t' | b'\x0b' | b'\x0c' | b' ' | b'\0');
    let mut chunks = Vec::new();
    let mut text = text;
    while goal < text.len() as i64 {
        // strrpos(substr($nullspace, 0, $goal + 1), "\0"); a negative goal
        // makes substr() count from the end.
        let head = php_substr_len(text.len(), goal + 1);
        let pos = match text[..head].iter().rposition(|&c| space(c)) {
            Some(pos) => pos,
            None => {
                // strpos($nullspace, "\0", $goal + 1); the loop guard keeps
                // the offset within the string.
                let from = (goal + 1).max(0) as usize;
                match text[from.min(text.len())..].iter().position(|&c| space(c)) {
                    Some(at) => from + at,
                    None => break,
                }
            }
        };
        chunks.push(text[..=pos].to_vec());
        text = &text[pos + 1..];
    }
    if !text.is_empty() && text != b"0" {
        chunks.push(text.to_vec());
    }
    chunks
}

/// Byte count of PHP substr($s, 0, $length) for a string of `len` bytes.
fn php_substr_len(len: usize, length: i64) -> usize {
    if length >= 0 {
        (length as usize).min(len)
    } else {
        len.saturating_sub(length.unsigned_abs() as usize)
    }
}

/// formatting.php::normalize_whitespace: trim, CR to LF, then runs of LF to
/// one LF and runs of spaces and tabs to one space.
pub fn normalize_whitespace(text: &[u8]) -> Vec<u8> {
    let trimmed = crate::protocols::trim(text);
    let mut out: Vec<u8> = Vec::with_capacity(trimmed.len());
    let lf: Vec<u8> = trimmed
        .iter()
        .map(|&c| if c == b'\r' { b'\n' } else { c })
        .collect();
    for &c in &lf {
        if c == b'\n' && out.last() == Some(&b'\n') {
            continue;
        }
        out.push(c);
    }
    let mut collapsed = Vec::with_capacity(out.len());
    let mut in_run = false;
    for c in out {
        if matches!(c, b' ' | b'\t') {
            if !in_run {
                collapsed.push(b' ');
            }
            in_run = true;
        } else {
            collapsed.push(c);
            in_run = false;
        }
    }
    collapsed
}

/// formatting.php::wp_make_link_relative:
/// preg_replace( '|^(https?:)?//[^/]+(/?.*)|i', '$2', $link ).
pub fn wp_make_link_relative(link: &[u8]) -> Vec<u8> {
    let lower = link.to_ascii_lowercase();
    let start = if lower.starts_with(b"https://") {
        8
    } else if lower.starts_with(b"http://") {
        7
    } else if lower.starts_with(b"//") {
        2
    } else {
        return link.to_vec();
    };
    let host = link[start..].iter().take_while(|&&c| c != b'/').count();
    if host == 0 {
        return link.to_vec();
    }
    // `/?.*`: the match ends where `.` stops, at the first newline.
    let rest = start + host;
    let end = link[rest..]
        .iter()
        .position(|&c| c == b'\n')
        .map_or(link.len(), |i| rest + i);
    let mut out = link[rest..end].to_vec();
    out.extend_from_slice(&link[end..]);
    out
}

/// formatting.php::sanitize_sql_orderby: the ORDER BY validator. Returns the
/// input unchanged when it is a comma list of plain or backquoted names, each
/// optionally followed by ASC or DESC, or RAND(); otherwise None (false).
pub fn sanitize_sql_orderby(orderby: &[u8]) -> Option<Vec<u8>> {
    (orderby_list(orderby) || orderby_rand(orderby)).then(|| orderby.to_vec())
}

fn skip_space(s: &[u8], mut at: usize) -> usize {
    while at < s.len() && pcre_space(s[at]) {
        at += 1;
    }
    at
}

/// PCRE `$` without the D modifier: the end, or just before a final newline.
fn at_dollar(s: &[u8], at: usize) -> bool {
    at == s.len() || (at + 1 == s.len() && s[at] == b'\n')
}

fn orderby_list(s: &[u8]) -> bool {
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut at = skip_space(s, 0);
    loop {
        // ([a-z0-9_]+|`[a-z0-9_]+`)
        if s.get(at) == Some(&b'`') {
            let n = s[at + 1..].iter().take_while(|&&c| ident(c)).count();
            if n == 0 || s.get(at + 1 + n) != Some(&b'`') {
                return false;
            }
            at += n + 2;
        } else {
            let n = s[at..].iter().take_while(|&&c| ident(c)).count();
            if n == 0 {
                return false;
            }
            at += n;
        }
        // (\s+(ASC|DESC))?\s*
        let spaced = skip_space(s, at);
        if spaced > at {
            let word = &s[spaced..];
            for dir in [&b"asc"[..], b"desc"] {
                if word.len() >= dir.len() && word[..dir.len()].eq_ignore_ascii_case(dir) {
                    let after = skip_space(s, spaced + dir.len());
                    if s.get(after) == Some(&b',') || at_dollar(s, after) {
                        at = spaced + dir.len();
                    }
                    break;
                }
            }
        }
        at = skip_space(s, at);
        // (,\s*(?=[a-z0-9_`])|$)
        if s.get(at) == Some(&b',') {
            let next = skip_space(s, at + 1);
            match s.get(next) {
                Some(&c) if ident(c) || c == b'`' => at = next,
                _ => return false,
            }
        } else {
            return at_dollar(s, at);
        }
    }
}

fn orderby_rand(s: &[u8]) -> bool {
    let at = skip_space(s, 0);
    if s.len() < at + 5 || !s[at..at + 5].eq_ignore_ascii_case(b"rand(") {
        return false;
    }
    let at = skip_space(s, at + 5);
    if s.get(at) != Some(&b')') {
        return false;
    }
    skip_space(s, at + 1) == s.len()
}

/// formatting.php::sanitize_key for a string key: lowercase ASCII, keep
/// `[a-z0-9_-]`, then the 'sanitize_key' filter with the original key.
pub fn sanitize_key<C: HookContext>(ctx: &mut C, key: &[u8]) -> Value {
    let sanitized = keep(&key.to_ascii_lowercase(), |c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-')
    });
    apply_filters(
        ctx,
        "sanitize_key",
        Value::String(sanitized),
        &[Value::String(key.to_vec())],
    )
}

/// mb_substr( $text, 0, $count ) for UTF-8. mbstring decodes the string
/// first, so each maximal invalid subsequence becomes one `?` character in
/// the result, whether or not the cut reaches it.
fn mb_substr_head(text: &[u8], count: i64) -> Vec<u8> {
    let mut chars: Vec<&[u8]> = Vec::new();
    for chunk in text.utf8_chunks() {
        let valid = chunk.valid();
        let mut at = 0;
        for c in valid.chars() {
            chars.push(&valid.as_bytes()[at..at + c.len_utf8()]);
            at += c.len_utf8();
        }
        if !chunk.invalid().is_empty() {
            chars.push(b"?");
        }
    }
    let total = chars.len() as i64;
    let take = if count >= 0 {
        count.min(total)
    } else {
        (total + count).max(0)
    };
    chars[..take as usize].concat()
}

/// formatting.php::wp_html_excerpt: strip all tags (and line breaks), cut to
/// `count` characters, drop a trailing partial entity, then trim and append
/// `more` when anything was cut.
pub fn wp_html_excerpt<E>(
    text: &[u8],
    count: i64,
    more: &[u8],
) -> Result<Vec<u8>, crate::escaping::EscapeError<E>> {
    let stripped = crate::text::strip_all_tags::<E>(&Value::String(text.to_vec()), true)?;
    let mut excerpt = mb_substr_head(&stripped, count);
    // preg_replace( '/&[^;\s]{0,6}$/', '', $excerpt ), byte mode.
    let len = excerpt.len();
    let ok = |c: &u8| *c != b';' && !pcre_space(*c);
    let end = if len > 0 && excerpt[len - 1] == b'\n' {
        len - 1
    } else {
        len
    };
    if let Some(i) = (0..end)
        .find(|&i| excerpt[i] == b'&' && end - i - 1 <= 6 && excerpt[i + 1..end].iter().all(ok))
    {
        excerpt.drain(i..end);
    }
    if excerpt != stripped {
        let mut out = crate::protocols::trim(&excerpt).to_vec();
        out.extend_from_slice(more);
        excerpt = out;
    }
    Ok(excerpt)
}

/// formatting.php::links_add_target with _links_add_target as its callback:
/// on each opening tag named in `tags` (case-insensitive), drop existing
/// ` target="..."` attributes and append ` target="esc_attr($target)"`.
/// Tag names are spliced into the PHP pattern unescaped; names holding
/// pattern syntax are refused rather than guessed.
pub fn links_add_target<C: crate::escaping::EscapeContext>(
    ctx: &mut C,
    content: &[u8],
    target: &[u8],
    tags: &[Vec<u8>],
) -> Result<Vec<u8>, crate::escaping::EscapeError<C::Error>> {
    if tags
        .iter()
        .any(|tag| !tag.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-'))
    {
        return Err(crate::escaping::EscapeError::Unsupported(
            "links_add_target tag names with pattern syntax",
        ));
    }
    // implode( '|', array() ) is '': one empty alternative, matching `<>`.
    let empty = [Vec::new()];
    let tags = if tags.is_empty() { &empty[..] } else { tags };
    let mut out = Vec::with_capacity(content.len());
    let mut at = 0;
    while at < content.len() {
        if content[at] == b'<'
            && let Some((name_end, attrs_end, end)) = add_target_match(content, at, tags)
        {
            let escaped = crate::text::bytes(&crate::escaping::esc_attr(ctx, target)?)?;
            out.push(b'<');
            out.extend_from_slice(&content[at + 1..name_end]);
            out.extend(strip_target_attrs(&content[name_end..attrs_end]));
            out.extend_from_slice(b" target=\"");
            out.extend(escaped);
            out.extend_from_slice(b"\">");
            at = end;
            continue;
        }
        out.push(content[at]);
        at += 1;
    }
    Ok(out)
}

/// `<($tags)((\s[^>]*)?)>` at `at`: the alternation tries each tag in order.
/// Returns the end of the name, the end of the attributes and of the match.
fn add_target_match(content: &[u8], at: usize, tags: &[Vec<u8>]) -> Option<(usize, usize, usize)> {
    tags.iter().find_map(|tag| {
        let name_end = at + 1 + tag.len();
        if !content
            .get(at + 1..name_end)
            .is_some_and(|name| name.eq_ignore_ascii_case(tag))
        {
            return None;
        }
        match content.get(name_end) {
            Some(b'>') => Some((name_end, name_end, name_end + 1)),
            Some(&c) if pcre_space(c) => content[name_end..]
                .iter()
                .position(|&c| c == b'>')
                .map(|gt| (name_end, name_end + gt, name_end + gt + 1)),
            _ => None,
        }
    })
}

/// preg_replace( '|( target=([\'"])(.*?)\2)|i', '', $attrs ).
fn strip_target_attrs(attrs: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(attrs.len());
    let mut at = 0;
    while at < attrs.len() {
        if attrs.len() >= at + 9
            && attrs[at..at + 8].eq_ignore_ascii_case(b" target=")
            && matches!(attrs[at + 8], b'"' | b'\'')
        {
            let quote = attrs[at + 8];
            let body = &attrs[at + 9..];
            if let Some(close) = body.iter().position(|&c| c == quote || c == b'\n')
                && body[close] == quote
            {
                at += 9 + close + 1;
                continue;
            }
        }
        out.push(attrs[at]);
        at += 1;
    }
    out
}

/// formatting.php::_wp_iso_convert: `chr( hexdec( strtolower( $matches[1] ) ) )`.
pub fn wp_iso_convert(hex: &[u8]) -> Vec<u8> {
    let mut acc: u64 = 0;
    for &b in hex {
        let d = match b {
            b'0'..=b'9' => u64::from(b - b'0'),
            b'a'..=b'f' => u64::from(b - b'a' + 10),
            b'A'..=b'F' => u64::from(b - b'A' + 10),
            _ => continue,
        };
        acc = acc.wrapping_mul(16).wrapping_add(d);
    }
    vec![(acc & 0xff) as u8]
}

/// formatting.php::wp_iso_descrambler: decodes RFC 2047 Q-encoded headers
/// matching `#\=\?(.+)\?Q\?(.+)\?\=#i`.
pub fn wp_iso_descrambler(subject: &[u8]) -> Result<Vec<u8>, wprs_php::pcre::PcreError> {
    let Some(groups) = wprs_php::pcre::preg_match(br"#\=\?(.+)\?Q\?(.+)\?\=#i", subject)? else {
        return Ok(subject.to_vec());
    };
    let Some(Some((start, end))) = groups.get(2) else {
        return Ok(subject.to_vec());
    };
    let replaced: Vec<u8> = subject[*start..*end]
        .iter()
        .map(|&b| if b == b'_' { b' ' } else { b })
        .collect();
    let mut out = Vec::with_capacity(replaced.len());
    let mut i = 0;
    while i < replaced.len() {
        if replaced[i] == b'='
            && i + 2 < replaced.len()
            && replaced[i + 1].is_ascii_hexdigit()
            && replaced[i + 2].is_ascii_hexdigit()
        {
            out.extend_from_slice(&wp_iso_convert(&replaced[i + 1..i + 3]));
            i += 3;
        } else {
            out.push(replaced[i]);
            i += 1;
        }
    }
    Ok(out)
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
