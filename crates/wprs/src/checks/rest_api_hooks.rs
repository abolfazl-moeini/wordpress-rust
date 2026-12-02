//! Differential probes for 43 REST API hooks across:
//! - `wp-includes/rest-api/class-wp-rest-server.php` (15)
//! - `wp-includes/rest-api.php` (5)
//! - `wp-includes/rest-api/endpoints/class-wp-rest-comments-controller.php` (12)
//! - `wp-includes/rest-api/endpoints/class-wp-rest-users-controller.php` (7)
//! - `wp-includes/rest-api/endpoints/class-wp-rest-posts-controller.php` (4)

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::rest_hooks as rh;

fn hook_cb(
    f: impl Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
    accepted_args: i64,
) -> wprs_hooks::Callback<Ctx> {
    wprs_hooks::Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

fn s(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "rest_server_and_api_hooks" => rest_server_and_api_hooks(ctx),
        "rest_comments_controller_hooks" => rest_comments_controller_hooks(ctx),
        "rest_users_and_posts_controller_hooks" => rest_users_and_posts_controller_hooks(ctx),
        other => Err(format!("unknown rest_api_hooks op: {other}")),
    }
}

fn rest_server_and_api_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let passthrough: &[(&str, i64)] = &[
        ("rest_enabled", 1),
        ("rest_pre_dispatch", 3),
        ("rest_request_before_callbacks", 3),
        ("rest_dispatch_request", 4),
        ("rest_request_after_callbacks", 3),
        ("rest_post_dispatch", 3),
        ("rest_pre_serve_request", 4),
        ("rest_pre_echo_response", 3),
        ("rest_index", 2),
        ("rest_namespace_index", 2),
        ("wp_rest_server_class", 1),
        ("rest_api_init", 1),
        ("wp_rest_search_handlers", 1),
    ];
    for &(hook, nargs) in passthrough {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "ra_pt",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                nargs,
            ),
        );
    }

    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "rest_exposed_cors_headers",
            "ra_exp",
            10,
            hook_cb(
                move |_, a| {
                    f.lock()
                        .unwrap()
                        .push("rest_exposed_cors_headers".to_owned());
                    let mut arr = match a.first() {
                        Some(Value::Array(arr)) => arr.clone(),
                        _ => PhpArray::new(),
                    };
                    let idx = arr.iter().count() as i64;
                    arr.insert(Key::Int(idx), text("X-WPRS-Exposed"));
                    Value::Array(arr)
                },
                2,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "rest_allowed_cors_headers",
            "ra_all",
            10,
            hook_cb(
                move |_, a| {
                    f.lock()
                        .unwrap()
                        .push("rest_allowed_cors_headers".to_owned());
                    let mut arr = match a.first() {
                        Some(Value::Array(arr)) => arr.clone(),
                        _ => PhpArray::new(),
                    };
                    let idx = arr.iter().count() as i64;
                    arr.insert(Key::Int(idx), text("X-WPRS-Allowed"));
                    Value::Array(arr)
                },
                2,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "big_image_size_threshold",
            "ra_big",
            10,
            hook_cb(
                move |_, _| {
                    f.lock()
                        .unwrap()
                        .push("big_image_size_threshold".to_owned());
                    Value::Int(2048)
                },
                4,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "image_strip_meta",
            "ra_sm",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("image_strip_meta".to_owned());
                    Value::Bool(false)
                },
                1,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "image_max_bit_depth",
            "ra_bd",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("image_max_bit_depth".to_owned());
                    Value::Int(8)
                },
                2,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "rest_queried_resource_route",
            "ra_qrr",
            10,
            hook_cb(
                move |_, _| {
                    f.lock()
                        .unwrap()
                        .push("rest_queried_resource_route".to_owned());
                    text("/wp/v2/posts/5")
                },
                1,
            ),
        );
    }

    let serve = rh::rest_server_serve_hooks(
        ctx,
        &Value::Null,
        &Value::Null,
        "/wp/v2/types",
        &Value::Null,
        text("{}"),
    );
    let (idx_hooks, _, _) =
        rh::rest_server_index_hooks(ctx, Value::Null, Value::Null, &Value::Null);
    let mut handlers = PhpArray::new();
    handlers.insert(Key::Int(0), text("post"));
    handlers.insert(Key::Int(1), text("term"));
    handlers.insert(Key::Int(2), text("post-format"));
    let (server_class, handler_count, queried_route) =
        rh::rest_api_php_hooks(ctx, &Value::Null, &Value::Null, handlers, Value::Null, "");

    for &(hook, _) in passthrough {
        ctx.hooks.remove(hook, "ra_pt", 10);
    }
    ctx.hooks.remove("rest_exposed_cors_headers", "ra_exp", 10);
    ctx.hooks.remove("rest_allowed_cors_headers", "ra_all", 10);
    ctx.hooks.remove("big_image_size_threshold", "ra_big", 10);
    ctx.hooks.remove("image_strip_meta", "ra_sm", 10);
    ctx.hooks.remove("image_max_bit_depth", "ra_bd", 10);
    ctx.hooks
        .remove("rest_queried_resource_route", "ra_qrr", 10);

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "expose_has_custom": serve.expose_headers.iter().any(|h| h == "X-WPRS-Exposed"),
        "allow_has_custom": serve.allow_headers.iter().any(|h| h == "X-WPRS-Allowed"),
        "image_size_threshold": idx_hooks.image_size_threshold,
        "image_strip_meta": idx_hooks.image_strip_meta,
        "image_max_bit_depth": idx_hooks.image_max_bit_depth,
        "server_class": server_class,
        "handler_count": handler_count,
        "queried_route": queried_route,
        "fired": uniq,
    }))
}

fn rest_comments_controller_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let hooks: &[(&str, i64)] = &[
        ("rest_comment_collection_params", 1),
        ("rest_comment_query", 2),
        ("rest_allow_anonymous_comments", 2),
        ("rest_preprocess_comment", 2),
        ("allow_empty_comment", 2),
        ("rest_pre_insert_comment", 2),
        ("rest_insert_comment", 3),
        ("rest_after_insert_comment", 3),
        ("comment_text", 3),
        ("rest_prepare_comment", 3),
        ("rest_comment_trashable", 2),
        ("rest_delete_comment", 3),
    ];
    for &(hook, nargs) in hooks {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "rc_h",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                nargs,
            ),
        );
    }

    let (allow_anon, allow_empty, trashable) =
        rh::rest_comments_controller_hooks(ctx, &Value::Null, &Value::Null, &Value::Null);

    for &(hook, _) in hooks {
        ctx.hooks.remove(hook, "rc_h", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "allow_anon": allow_anon,
        "allow_empty": allow_empty,
        "trashable": trashable,
        "fired": uniq,
    }))
}

fn rest_users_and_posts_controller_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let hooks: &[(&str, i64)] = &[
        ("rest_user_collection_params", 1),
        ("rest_user_query", 2),
        ("rest_pre_insert_user", 2),
        ("rest_insert_user", 3),
        ("rest_after_insert_user", 3),
        ("rest_prepare_user", 3),
        ("rest_delete_user", 3),
        ("rest_block_hooks_post_types", 3),
        ("the_content", 1),
        ("get_the_excerpt", 2),
        ("the_excerpt", 1),
    ];
    for &(hook, nargs) in hooks {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "rup_h",
            20,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    if hook == "rest_block_hooks_post_types" {
                        let mut arr = match a.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        let idx = arr.iter().count() as i64;
                        arr.insert(Key::Int(idx), text("post"));
                        return Value::Array(arr);
                    }
                    if hook == "the_excerpt" {
                        let v = a.first().map(s).unwrap_or_default();
                        return text(&format!("{v} [EX]"));
                    }
                    a.first().cloned().unwrap_or(Value::Null)
                },
                nargs,
            ),
        );
    }

    rh::rest_users_controller_hooks(ctx, &Value::Null, &Value::Null, &Value::Null);
    let (bh_types, _, excerpt) =
        rh::rest_posts_controller_hooks(ctx, "post", &Value::Null, "Body", "Summary");

    for &(hook, _) in hooks {
        ctx.hooks.remove(hook, "rup_h", 20);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "bh_has_post": bh_types.iter().any(|t| t == "post"),
        "excerpt_tagged": excerpt.ends_with(" [EX]"),
        "fired": uniq,
    }))
}
