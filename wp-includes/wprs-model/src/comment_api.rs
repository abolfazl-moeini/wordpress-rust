//! Core comment API helpers from pinned wp-includes/comment.php:
//! `get_comment_statuses`, `get_default_comment_status`, `separate_comments`,
//! `wp_get_comment_fields_max_lengths`, `wp_check_comment_data_max_lengths`,
//! `wp_check_comment_disallowed_list`, `privacy_ping_filter`,
//! `wp_should_disable_pings_for_environment`,
//! `wp_maybe_disable_xmlrpc_pingback_for_environment`,
//! `wp_cache_set_comments_last_changed`, `wp_lazyload_comment_meta`.
//!
//! Option reads and the environment type arrive as arguments (the caller reads
//! them through the request context); messages are the English source strings
//! because translations are deferred.

use wprs_hooks::{
    HookContext, apply_filters, do_action, do_action_deprecated, wp_cache_set_last_changed,
};
use wprs_php::{Key, PhpArray, Value, functions::trim_default, pcre};

use crate::{
    meta_lazyloader::{LazyloaderContext, MetadataLazyloader},
    post_api::{PostTypeSupports, post_type_supports},
};

fn put(arr: &mut PhpArray, key: &str, value: Value) {
    arr.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
}

fn bytes(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

/// PHP `empty()` on a string-typed value: `''` and `'0'`.
fn empty_string(s: &[u8]) -> bool {
    s.is_empty() || s == b"0"
}

/// wp-includes/comment.php::get_comment_statuses() (untranslated source strings).
pub fn get_comment_statuses() -> PhpArray {
    let mut status = PhpArray::new();
    put(&mut status, "hold", bytes("Unapproved"));
    put(&mut status, "approve", bytes("Approved"));
    put(&mut status, "spam", bytes("Spam"));
    put(&mut status, "trash", bytes("Trash"));
    status
}

/// wp-includes/comment.php::get_default_comment_status( $post_type, $comment_type ).
/// `get_option` reads `default_comment_status` or `default_ping_status`.
pub fn get_default_comment_status<C: HookContext>(
    ctx: &mut C,
    supports: &PostTypeSupports,
    post_type: &[u8],
    comment_type: &[u8],
    get_option: impl FnOnce(&str) -> Value,
) -> Value {
    let (feature, option): (&[u8], &str) = match comment_type {
        b"pingback" | b"trackback" => (b"trackbacks", "default_ping_status"),
        _ => (b"comments", "default_comment_status"),
    };
    let status = if post_type == b"page" {
        bytes("closed")
    } else if post_type_supports(supports, post_type, feature) {
        get_option(option)
    } else {
        bytes("closed")
    };
    apply_filters(
        ctx,
        "get_default_comment_status",
        status,
        &[
            Value::String(post_type.to_vec()),
            Value::String(comment_type.to_vec()),
        ],
    )
}

/// wp-includes/comment.php::separate_comments( &$comments ): the comment
/// positions grouped by type, in the order PHP creates the keys (the four
/// fixed ones, then any other type in the order first seen).
pub fn separate_comments<T>(
    comments: &[T],
    comment_type: impl Fn(&T) -> &[u8],
) -> Vec<(Vec<u8>, Vec<usize>)> {
    let mut by_type: Vec<(Vec<u8>, Vec<usize>)> =
        [&b"comment"[..], b"trackback", b"pingback", b"pings"]
            .iter()
            .map(|k| (k.to_vec(), Vec::new()))
            .collect();
    fn slot<'a>(by_type: &'a mut Vec<(Vec<u8>, Vec<usize>)>, key: &[u8]) -> &'a mut Vec<usize> {
        if let Some(at) = by_type.iter().position(|(k, _)| k == key) {
            return &mut by_type[at].1;
        }
        by_type.push((key.to_vec(), Vec::new()));
        &mut by_type.last_mut().expect("just pushed").1
    }
    for (i, comment) in comments.iter().enumerate() {
        let mut kind = comment_type(comment);
        if empty_string(kind) {
            kind = b"comment";
        }
        slot(&mut by_type, kind).push(i);
        if kind == b"trackback" || kind == b"pingback" {
            slot(&mut by_type, b"pings").push(i);
        }
    }
    by_type
}

/// wp-includes/comment.php::wp_get_comment_fields_max_lengths(): the column
/// limits wpdb reports for the stock comments table (tinytext and text are
/// byte columns, so ten bytes are held back), then the filter.
pub fn wp_get_comment_fields_max_lengths<C: HookContext>(ctx: &mut C) -> Value {
    let mut lengths = PhpArray::new();
    put(&mut lengths, "comment_author", Value::Int(245));
    put(&mut lengths, "comment_author_email", Value::Int(100));
    put(&mut lengths, "comment_author_url", Value::Int(200));
    put(&mut lengths, "comment_content", Value::Int(65525));
    apply_filters(
        ctx,
        "wp_get_comment_fields_max_lengths",
        Value::Array(lengths),
        &[],
    )
}

/// The `WP_Error` code, English message and `status` data these checks return.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentDataError {
    pub code: &'static str,
    pub message: &'static str,
    pub status: i64,
}

/// wp-includes/comment.php::wp_check_comment_data_max_lengths( $comment_data ).
pub fn wp_check_comment_data_max_lengths<C: HookContext>(
    ctx: &mut C,
    comment_data: &PhpArray,
) -> Result<(), CommentDataError> {
    let max_lengths = match wp_get_comment_fields_max_lengths(ctx) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let limit = |key: &str| {
        max_lengths
            .get_bytes(key.as_bytes())
            .map_or(0, Value::to_int)
    };
    let too_long = |key: &str| {
        comment_data
            .get_bytes(key.as_bytes())
            .filter(|v| !matches!(v, Value::Null))
            .is_some_and(|v| (v.to_string_bytes().len() as i64) > limit(key))
    };
    let checks = [
        (
            "comment_author",
            "comment_author_column_length",
            "<strong>Error:</strong> Your name is too long.",
        ),
        (
            "comment_author_email",
            "comment_author_email_column_length",
            "<strong>Error:</strong> Your email address is too long.",
        ),
        (
            "comment_author_url",
            "comment_author_url_column_length",
            "<strong>Error:</strong> Your URL is too long.",
        ),
        (
            "comment_content",
            "comment_content_column_length",
            "<strong>Error:</strong> Your comment is too long.",
        ),
    ];
    for (field, code, message) in checks {
        if too_long(field) {
            return Err(CommentDataError {
                code,
                message,
                status: 200,
            });
        }
    }
    Ok(())
}

/// The six strings `wp_check_comment_disallowed_list()` takes.
#[derive(Clone, Copy, Debug)]
pub struct DisallowedListSubject<'a> {
    pub author: &'a [u8],
    pub email: &'a [u8],
    pub url: &'a [u8],
    pub comment: &'a [u8],
    pub user_ip: &'a [u8],
    pub user_agent: &'a [u8],
}

/// wp-includes/comment.php::wp_check_comment_disallowed_list(). `disallowed_keys`
/// is the `disallowed_keys` option and `wp_debug` mirrors `WP_DEBUG`.
/// Subjects that are not valid UTF-8 never match, as with a `u` pattern.
pub fn wp_check_comment_disallowed_list<C: HookContext>(
    ctx: &mut C,
    subject: DisallowedListSubject<'_>,
    disallowed_keys: &[u8],
    wp_debug: bool,
) -> bool {
    let DisallowedListSubject {
        author,
        email,
        url,
        comment,
        user_ip,
        user_agent,
    } = subject;
    let args = [
        Value::String(author.to_vec()),
        Value::String(email.to_vec()),
        Value::String(url.to_vec()),
        Value::String(comment.to_vec()),
        Value::String(user_ip.to_vec()),
        Value::String(user_agent.to_vec()),
    ];
    do_action_deprecated(
        ctx,
        "wp_blacklist_check",
        &args,
        b"5.5.0",
        b"wp_check_comment_disallowed_list",
        b"Please consider writing more inclusive code.",
        wp_debug,
    );
    do_action(ctx, "wp_check_comment_disallowed_list", &args);

    let mod_keys = trim_default(disallowed_keys);
    if mod_keys.is_empty() {
        return false;
    }
    let comment_without_html = wprs_formatting::text::strip_all_tags::<std::convert::Infallible>(
        &Value::String(comment.to_vec()),
        false,
    )
    .unwrap_or_else(|_| comment.to_vec());

    for word in mod_keys.split(|&b| b == b'\n') {
        let word = trim_default(word);
        if empty_string(word) {
            continue;
        }
        let mut pattern = b"#".to_vec();
        pattern.extend(pcre::preg_quote(word, Some(b'#')));
        pattern.extend_from_slice(b"#iu");
        // preg_match() with the `u` modifier is false on a subject that is not valid UTF-8.
        let hit = |subject: &[u8]| {
            std::str::from_utf8(subject).is_ok()
                && matches!(pcre::preg_match(&pattern, subject), Ok(Some(_)))
        };
        if hit(author)
            || hit(email)
            || hit(url)
            || hit(comment)
            || hit(&comment_without_html)
            || hit(user_ip)
            || hit(user_agent)
        {
            return true;
        }
    }
    false
}

/// wp-includes/comment.php::privacy_ping_filter( $sites ).
pub fn privacy_ping_filter(sites: Value, blog_public: &Value) -> Value {
    if matches!(blog_public, Value::String(s) if s == b"0") {
        bytes("")
    } else {
        sites
    }
}

/// wp-includes/comment.php::wp_should_disable_pings_for_environment().
pub fn wp_should_disable_pings_for_environment<C: HookContext>(
    ctx: &mut C,
    environment_type: &[u8],
) -> Value {
    apply_filters(
        ctx,
        "wp_should_disable_pings_for_environment",
        Value::Bool(environment_type != b"production"),
        &[Value::String(environment_type.to_vec())],
    )
}

/// wp-includes/comment.php::wp_maybe_disable_xmlrpc_pingback_for_environment( $methods ).
pub fn wp_maybe_disable_xmlrpc_pingback_for_environment<C: HookContext>(
    ctx: &mut C,
    environment_type: &[u8],
    mut methods: PhpArray,
) -> PhpArray {
    if wp_should_disable_pings_for_environment(ctx, environment_type).to_bool() {
        methods.remove(&Key::from_bytes(b"pingback.ping".to_vec()));
    }
    methods
}

/// wp-includes/comment.php::wp_cache_set_comments_last_changed().
pub fn wp_cache_set_comments_last_changed<C: HookContext>(
    ctx: &mut C,
    time: Vec<u8>,
    get_prev: impl FnOnce(&[u8]) -> Value,
    set_val: impl FnOnce(&[u8], Value),
) -> Vec<u8> {
    wp_cache_set_last_changed(ctx, b"comment", time, get_prev, set_val)
}

/// wp-includes/comment.php::wp_lazyload_comment_meta( array $comment_ids ).
pub fn wp_lazyload_comment_meta<C: LazyloaderContext>(ctx: &mut C, comment_ids: &[i64]) {
    if comment_ids.is_empty() {
        return;
    }
    let _ = MetadataLazyloader::queue_objects(ctx, "comment", comment_ids);
}
