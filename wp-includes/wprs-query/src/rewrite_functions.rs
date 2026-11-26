//! Global wrappers from pinned `wp-includes/rewrite.php` that edit the
//! `$wp_rewrite` tag and permastruct tables and `$wp->public_query_vars`.

use crate::rewrite::Rewrite;
use wprs_php::Value;

/// `add_rewrite_tag( $tag, $regex, $query = '' )`.
pub fn add_rewrite_tag(
    rw: &mut Rewrite,
    public_query_vars: &mut Vec<String>,
    tag: &str,
    regex: &str,
    query: &str,
) {
    let bytes = tag.as_bytes();
    if bytes.len() < 3 || bytes[0] != b'%' || bytes[bytes.len() - 1] != b'%' {
        return;
    }
    let mut query = query.to_string();
    if query.is_empty() || query == "0" {
        let qv = tag.trim_matches('%').to_string();
        if !public_query_vars.contains(&qv) {
            public_query_vars.push(qv.clone());
        }
        query = format!("{qv}=");
    }
    rw.add_rewrite_tag(tag, regex, &query);
}

/// `remove_rewrite_tag( $tag )`.
pub fn remove_rewrite_tag(rw: &mut Rewrite, tag: &str) {
    rw.remove_rewrite_tag(tag);
}

/// `add_permastruct( $name, $struct, $args = array() )`; only the `with_front` and
/// `ep_mask` arguments reach the Rust permastruct table.
pub fn add_permastruct(rw: &mut Rewrite, name: &str, structure: &str, args: &Value) {
    let (with_front, ep_mask) = match args {
        Value::Array(a) => (
            a.get_bytes(b"with_front").is_none_or(Value::to_bool),
            a.get_bytes(b"ep_mask").map_or(0, Value::to_int),
        ),
        // Back-compat: the old signature passed $with_front as the third argument.
        other => (other.to_bool(), 0),
    };
    rw.add_permastruct_args(name, structure, with_front, ep_mask as u32);
}

/// `remove_permastruct( $name )`.
pub fn remove_permastruct(rw: &mut Rewrite, name: &str) {
    rw.remove_permastruct(name);
}
