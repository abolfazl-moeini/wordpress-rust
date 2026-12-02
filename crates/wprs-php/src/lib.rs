#![forbid(unsafe_code)]

pub mod class_wp_list_util;
pub mod date;
pub mod functions;
pub mod functions_php;
pub mod json;
pub mod load_env;
pub mod pcre;
pub mod sprintf;
pub mod storage;
pub mod tags;
pub mod value;
pub mod wpdb;

pub use functions::{absint, wp_validate_boolean};
pub use storage::{
    StorageError, decode_stored, encode_stored, is_serialized, maybe_unserialize_php,
    php_serialize, php_unserialize,
};
pub use value::{Key, PhpArray, Value};

/// Fast safe byte-slice substring search (replaces naive `.windows(n).position()`).
#[inline]
pub fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let nlen = needle.len();
    if nlen == 0 {
        return Some(0);
    }
    if nlen > haystack.len() {
        return None;
    }
    let first = needle[0];
    if nlen == 1 {
        return haystack.iter().position(|&b| b == first);
    }
    let last_idx = nlen - 1;
    let last = needle[last_idx];
    let end = haystack.len() - nlen;
    let mut i = 0;
    while i <= end {
        let off = haystack[i..=end].iter().position(|&b| b == first)?;
        let pos = i + off;
        if haystack[pos + last_idx] == last
            && haystack[pos + 1..pos + last_idx] == needle[1..last_idx]
        {
            return Some(pos);
        }
        i = pos + 1;
    }
    None
}

/// Fast safe byte-slice substring containment check.
#[inline]
pub fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    find_bytes(haystack, needle).is_some()
}
