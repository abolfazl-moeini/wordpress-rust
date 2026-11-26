//! Pure helpers from pinned `wp-admin/includes/file.php`: the editable file type
//! lists, trusted signing keys, upload error array, checksum verification and
//! directory listing.

use wprs_hooks::{HookContext, apply_filters};
use wprs_php::{Key, PhpArray, Value};

const DEFAULT_EDITABLE_TYPES: [&str; 33] = [
    "bash", "conf", "css", "diff", "htm", "html", "http", "inc", "include", "js", "mjs", "json",
    "jsx", "less", "md", "patch", "php", "php3", "php4", "php5", "php7", "phps", "phtml", "sass",
    "scss", "sh", "sql", "svg", "text", "txt", "xml", "yaml", "yml",
];

fn string_list(items: &[&str]) -> Value {
    let mut arr = PhpArray::new();
    for (i, item) in items.iter().enumerate() {
        arr.insert(Key::Int(i as i64), Value::String(item.as_bytes().to_vec()));
    }
    Value::Array(arr)
}

/// PHP `(array) $value`.
fn cast_array(value: Value) -> PhpArray {
    match value {
        Value::Array(a) => a,
        Value::Null => PhpArray::new(),
        Value::Object { properties, .. } => properties,
        scalar => {
            let mut arr = PhpArray::new();
            arr.insert(Key::Int(0), scalar);
            arr
        }
    }
}

/// `wp_get_plugin_file_editable_extensions( $plugin )`.
pub(crate) fn wp_get_plugin_file_editable_extensions<C: HookContext>(
    ctx: &mut C,
    plugin: &Value,
) -> Value {
    let filtered = apply_filters(
        ctx,
        "editable_extensions",
        string_list(&DEFAULT_EDITABLE_TYPES),
        std::slice::from_ref(plugin),
    );
    Value::Array(cast_array(filtered))
}

/// `wp_get_theme_file_editable_extensions( $theme )`.
pub(crate) fn wp_get_theme_file_editable_extensions<C: HookContext>(
    ctx: &mut C,
    theme: &Value,
) -> Value {
    let defaults = string_list(&DEFAULT_EDITABLE_TYPES);
    let file_types = apply_filters(
        ctx,
        "wp_theme_editor_filetypes",
        defaults.clone(),
        std::slice::from_ref(theme),
    );
    // array_unique( array_merge( $file_types, $default_types ) ): keeps the first
    // occurrence of every value (loose string comparison), renumbering the keys.
    let mut merged: Vec<Value> = Vec::new();
    for source in [cast_array(file_types), cast_array(defaults)] {
        for (key, value) in source.iter() {
            match key {
                Key::Int(_) => merged.push((*value).clone()),
                Key::String(_) => merged.push((*value).clone()),
            }
        }
    }
    let mut seen: Vec<Vec<u8>> = Vec::new();
    let mut out = PhpArray::new();
    for (index, value) in merged.into_iter().enumerate() {
        let key = value.to_string_bytes();
        if !seen.contains(&key) {
            seen.push(key);
            out.insert(Key::Int(index as i64), value);
        }
    }
    Value::Array(out)
}

/// `wp_trusted_keys()`; the temporary key expired on 2021-04-01.
pub(crate) fn wp_trusted_keys<C: HookContext>(ctx: &mut C, now: i64) -> Value {
    let mut keys = PhpArray::new();
    if now < 1_617_235_200 {
        keys.insert(
            Key::Int(0),
            Value::String(b"fRPyrxb/MvVLbdsYi+OOEv4xc+Eqpsj+kkAS6gNOkI0=".to_vec()),
        );
    }
    apply_filters(ctx, "wp_trusted_keys", Value::Array(keys), &[])
}

fn hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

fn base64_decode_lenient(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for &c in input {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    out
}

fn bin2hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `verify_file_md5( $filename, $expected_md5 )`; the `WP_Error` for a mismatch.
pub(crate) fn verify_file_md5(filename: &[u8], expected_md5: &[u8]) -> Value {
    let expected_raw: Vec<u8> = match expected_md5.len() {
        32 => {
            let digits: Vec<Option<u8>> = expected_md5.iter().map(|c| hex_digit(*c)).collect();
            digits
                .chunks(2)
                .map(|pair| pair[0].unwrap_or(0) << 4 | pair[1].unwrap_or(0))
                .collect()
        }
        24 => base64_decode_lenient(expected_md5),
        _ => return Value::Bool(false),
    };
    let path = String::from_utf8_lossy(filename).into_owned();
    let file_md5: Vec<u8> = match std::fs::read(&path) {
        Ok(data) => {
            let hex = wprs_php::functions::md5_hex(&data);
            hex.as_bytes()
                .chunks(2)
                .map(|pair| hex_digit(pair[0]).unwrap_or(0) << 4 | hex_digit(pair[1]).unwrap_or(0))
                .collect()
        }
        Err(_) => Vec::new(),
    };
    if file_md5 == expected_raw {
        return Value::Bool(true);
    }
    let message = format!(
        "The checksum of the file ({}) does not match the expected checksum value ({}).",
        bin2hex(&file_md5),
        bin2hex(&expected_raw)
    );
    let mut messages = PhpArray::new();
    messages.insert(Key::Int(0), Value::String(message.into_bytes()));
    let mut errors = PhpArray::new();
    errors.insert(
        Key::from_bytes(b"md5_mismatch".to_vec()),
        Value::Array(messages),
    );
    let mut properties = PhpArray::new();
    properties.insert(Key::from_bytes(b"errors".to_vec()), Value::Array(errors));
    properties.insert(
        Key::from_bytes(b"error_data".to_vec()),
        Value::Array(PhpArray::new()),
    );
    properties.insert(
        Key::from_bytes(b"\0*\0additional_data".to_vec()),
        Value::Array(PhpArray::new()),
    );
    Value::Object {
        class: "WP_Error".to_owned(),
        properties,
    }
}

/// `list_files( $folder = '', $levels = 100, $exclusions = array(), $include_hidden = false )`.
pub(crate) fn list_files(
    folder: &[u8],
    levels: i64,
    exclusions: &[Vec<u8>],
    include_hidden: bool,
) -> Value {
    if folder.is_empty() {
        return Value::Bool(false);
    }
    let mut folder = folder.to_vec();
    // trailingslashit( $folder ): untrailingslashit() then "/".
    while matches!(folder.last(), Some(b'/' | b'\\')) {
        folder.pop();
    }
    folder.push(b'/');
    if levels == 0 {
        return Value::Bool(false);
    }
    let mut files: Vec<Vec<u8>> = Vec::new();
    let folder_path = String::from_utf8_lossy(&folder).into_owned();
    if let Ok(entries) = std::fs::read_dir(&folder_path) {
        for entry in entries.flatten() {
            use std::os::unix::ffi::OsStrExt;
            let name = entry.file_name().as_bytes().to_vec();
            if (!include_hidden && name.first() == Some(&b'.')) || exclusions.contains(&name) {
                continue;
            }
            let mut full = folder.clone();
            full.extend_from_slice(&name);
            let is_dir = std::fs::metadata(String::from_utf8_lossy(&full).as_ref())
                .is_ok_and(|m| m.is_dir());
            if is_dir {
                match list_files(&full, levels - 1, &[], include_hidden) {
                    Value::Array(nested) if nested.iter().next().is_some() => {
                        files.extend(nested.iter().map(|(_, v)| v.to_string_bytes()));
                    }
                    _ => {
                        let mut dir = full;
                        dir.push(b'/');
                        files.push(dir);
                    }
                }
            } else {
                files.push(full);
            }
        }
    }
    let mut out = PhpArray::new();
    for (i, file) in files.into_iter().enumerate() {
        out.insert(Key::Int(i as i64), Value::String(file));
    }
    Value::Array(out)
}
