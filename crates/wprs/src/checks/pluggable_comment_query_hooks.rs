//! Differential probes for all 23 remaining `wp-includes/pluggable.php` hooks
//! and all 6 `wp-includes/class-wp-comment-query.php` hooks.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_php::{Key, PhpArray, Value};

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

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "pluggable_auth_redirect_hooks" => pluggable_auth_redirect_hooks(ctx),
        "pluggable_mail_avatar_hooks" => pluggable_mail_avatar_hooks(ctx),
        "comment_query_hooks" => comment_query_hooks(ctx),
        other => Err(format!("unknown pluggable_cq_hooks op: {other}")),
    }
}

fn pluggable_auth_redirect_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use wprs_auth::pluggable as ap;

    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let rec = |ctx: &mut Ctx, hook: &'static str, nargs: i64| {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "pl_ar",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_string());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                nargs,
            ),
        );
    };

    // Password hooks (4): wp_hash_password_algorithm, wp_hash_password_options,
    // password_needs_rehash, check_password
    rec(ctx, "wp_hash_password_algorithm", 1);
    rec(ctx, "wp_hash_password_options", 2);
    rec(ctx, "password_needs_rehash", 3);
    rec(ctx, "check_password", 4);
    let hash = ap::hash_password_filtered(ctx, b"wprs-secret").map_err(|e| e.to_string())?;
    let needs_rehash = ap::password_needs_rehash_filtered(ctx, &hash, Value::Int(1));
    let check_ok = ap::check_password_filtered(ctx, b"wprs-secret", &hash, Value::Int(1));

    // Auth / user / cookie / nonce hooks (8):
    // set_current_user, authenticate, wp_login_failed, wp_logout,
    // set_auth_cookie, set_logged_in_cookie, check_admin_referer, check_ajax_referer
    rec(ctx, "set_current_user", 0);
    rec(ctx, "authenticate", 3);
    rec(ctx, "wp_login_failed", 2);
    rec(ctx, "wp_logout", 1);
    rec(ctx, "set_auth_cookie", 6);
    rec(ctx, "set_logged_in_cookie", 6);
    rec(ctx, "check_admin_referer", 2);
    rec(ctx, "check_ajax_referer", 2);

    ap::wp_set_current_user_action(ctx);
    let _ = ap::wp_authenticate_hooks(ctx, "no_such_user", "wrong_pw");
    ap::wp_logout_action(ctx, 1);
    ap::wp_set_auth_cookie_hooks(ctx, ("a", "l"), 0, 100, 1, "auth", "tok");
    ap::check_admin_referer_hook(ctx, "wprs_act", Value::Int(1));
    ap::check_ajax_referer_hook(ctx, "wprs_act", Value::Int(1));

    // Redirect hooks (5): wp_safe_redirect_fallback, allowed_redirect_hosts,
    // wp_redirect, wp_redirect_status, x_redirect_by
    rec(ctx, "wp_safe_redirect_fallback", 2);
    rec(ctx, "allowed_redirect_hosts", 2);
    rec(ctx, "wp_redirect", 2);
    rec(ctx, "wp_redirect_status", 2);
    rec(ctx, "x_redirect_by", 3);

    let fallback = ap::wp_safe_redirect_fallback(ctx, "http://127.0.0.1/wp-admin/", 302);
    let validated_s = wprs_formatting::query_arg::wp_validate_redirect(
        ctx,
        b"https://untrusted.example/x",
        b"/",
        b"http://127.0.0.1",
    )
    .map(|b| String::from_utf8_lossy(&b).into_owned())
    .unwrap_or(fallback);
    let (loc, status, by) = ap::wp_redirect_hooks(ctx, &validated_s, 302, "WordPress");

    for h in [
        "wp_hash_password_algorithm",
        "wp_hash_password_options",
        "password_needs_rehash",
        "check_password",
        "set_current_user",
        "authenticate",
        "wp_login_failed",
        "wp_logout",
        "set_auth_cookie",
        "set_logged_in_cookie",
        "check_admin_referer",
        "check_ajax_referer",
        "wp_safe_redirect_fallback",
        "allowed_redirect_hosts",
        "wp_redirect",
        "wp_redirect_status",
        "x_redirect_by",
    ] {
        ctx.hooks.remove(h, "pl_ar", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    Ok(json!({
        "needs_rehash": needs_rehash,
        "check_ok": check_ok,
        "redir_status": status,
        "redir_by": by,
        "loc_has_admin": loc.contains("wp-admin"),
        "fired": uniq,
    }))
}

fn pluggable_mail_avatar_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use wprs_auth::pluggable as ap;

    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    // 1. pre_get_avatar & get_avatar
    let f1 = Arc::clone(&fired);
    ctx.hooks.add(
        "pre_get_avatar",
        "pl_ma",
        10,
        hook_cb(
            move |_, a| {
                f1.lock().unwrap().push("pre_get_avatar".into());
                a.first().cloned().unwrap_or(Value::Null)
            },
            3,
        ),
    );
    let f2 = Arc::clone(&fired);
    ctx.hooks.add(
        "get_avatar",
        "pl_ma",
        10,
        hook_cb(
            move |_, a| {
                f2.lock().unwrap().push("get_avatar".into());
                let mut html = s(a.first().unwrap_or(&Value::Null));
                html.push_str("<!--av-->");
                Value::String(html.into_bytes())
            },
            6,
        ),
    );
    let avatar = ap::get_avatar_hooks(ctx, Value::Int(1), 64, "", "User");
    ctx.hooks.remove("pre_get_avatar", "pl_ma", 10);
    ctx.hooks.remove("get_avatar", "pl_ma", 10);

    // 2. notify_moderator (return false so PHP does not attempt sending mail)
    let f3 = Arc::clone(&fired);
    ctx.hooks.add(
        "notify_moderator",
        "pl_ma",
        10,
        hook_cb(
            move |_, _| {
                f3.lock().unwrap().push("notify_moderator".into());
                Value::Bool(false)
            },
            2,
        ),
    );
    let mod_allowed = ap::wp_notify_moderator_hook(ctx, 1, true);
    ctx.hooks.remove("notify_moderator", "pl_ma", 10);

    // 3. wp_mail_embed_args, phpmailer_init, wp_mail_failed
    for (h, n) in [
        ("wp_mail_embed_args", 1),
        ("phpmailer_init", 1),
        ("wp_mail_failed", 1),
    ] {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            h,
            "pl_ma",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(h.to_string());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                n,
            ),
        );
    }
    let embed = ap::wp_mail_embed_and_fail_hooks(ctx, "/nonexistent/logo.png", "logo");
    for h in ["wp_mail_embed_args", "phpmailer_init", "wp_mail_failed"] {
        ctx.hooks.remove(h, "pl_ma", 10);
    }

    let embed_name = match &embed {
        Value::Array(a) => a.get(&Key::from_bytes(b"name".to_vec())).map(s),
        _ => None,
    };

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    Ok(json!({
        "avatar_tagged": avatar.ends_with("<!--av-->"),
        "mod_allowed": mod_allowed,
        "embed_name": embed_name,
        "fired": uniq,
    }))
}

fn comment_query_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    for (h, n) in [
        ("parse_comment_query", 1),
        ("pre_get_comments", 1),
        ("comments_pre_query", 2),
        ("comments_clauses", 2),
        ("found_comments_query", 2),
        ("the_comments", 2),
    ] {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            h,
            "cq_h",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(h.to_string());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                n,
            ),
        );
    }
    let mut q = PhpArray::new();
    q.insert(Key::from_bytes(b"number".to_vec()), Value::Int(2));
    q.insert(
        Key::from_bytes(b"no_found_rows".to_vec()),
        Value::Bool(false),
    );
    let (_, found_sql) =
        wprs_model::comment_query::query_comments_hooks(ctx, &Value::Array(q), true);
    for h in [
        "parse_comment_query",
        "pre_get_comments",
        "comments_pre_query",
        "comments_clauses",
        "found_comments_query",
        "the_comments",
    ] {
        ctx.hooks.remove(h, "cq_h", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    Ok(json!({
        "found_sql": found_sql,
        "fired": uniq,
    }))
}
