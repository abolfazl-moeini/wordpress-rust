//! Differential probes for all 55 remaining static `wp-includes/comment.php` hooks.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_model::comment_hooks as ch;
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

fn put(arr: &mut PhpArray, k: &str, v: Value) {
    arr.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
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
        "comment_check_cookie_count_hooks" => comment_check_cookie_count_hooks(ctx),
        "comment_allow_page_ping_anon_hooks" => comment_allow_page_ping_anon_hooks(ctx),
        "comment_crud_lifecycle_hooks" => comment_crud_lifecycle_hooks(ctx),
        "comment_submission_guard_hooks" => comment_submission_guard_hooks(ctx),
        other => Err(format!("unknown comment_php_hooks op: {other}")),
    }
}

fn comment_check_cookie_count_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let auto_approve_seen: Arc<Mutex<Option<(bool, i64)>>> = Arc::new(Mutex::new(None));

    // 1. check_comment: comment_text, comment_max_links_url, wp_auto_approve_ping
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "comment_text",
            "cp_ct",
            20,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("comment_text".to_owned());
                    let base = a.first().map(s).unwrap_or_default();
                    text(&format!("{base} <a href=\"https://a.example\">a</a>"))
                },
                3,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "comment_max_links_url",
            "cp_ml",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("comment_max_links_url".to_owned());
                    a.first().cloned().unwrap_or(Value::Int(0))
                },
                3,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        let seen = Arc::clone(&auto_approve_seen);
        ctx.hooks.add(
            "wp_auto_approve_ping",
            "cp_ap",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("wp_auto_approve_ping".to_owned());
                    let approve = a.first().is_some_and(Value::to_bool);
                    let src_id = a.get(1).map_or(0, Value::to_int);
                    *seen.lock().unwrap() = Some((approve, src_id));
                    Value::Bool(true)
                },
                3,
            ),
        );
    }
    let chk = ch::check_comment_hooks(ctx, "hello", "https://remote.example/p", 2, true, 0, false);

    // 2. get_comment
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "get_comment",
            "cp_gc",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("get_comment".to_owned());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                1,
            ),
        );
    }
    let _ = ch::filter_get_comment(ctx, Value::Int(1));

    // 3. comment_cookie_lifetime
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "comment_cookie_lifetime",
            "cp_ccl",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("comment_cookie_lifetime".to_owned());
                    Value::Int(3600)
                },
                1,
            ),
        );
    }
    let lifetime = ch::comment_cookie_lifetime(ctx);

    // 4. sanitize_comment_cookies: pre_comment_author_name/email/url
    for hook in [
        "pre_comment_author_name",
        "pre_comment_author_email",
        "pre_comment_author_url",
    ] {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "cp_sc",
            20,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                1,
            ),
        );
    }
    let _ = ch::sanitize_comment_cookies_hooks(ctx, "Alice", "a@example.com", "https://a.example");

    // 5. wp_get_current_commenter
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "wp_get_current_commenter",
            "cp_cur",
            10,
            hook_cb(
                move |_, a| {
                    f.lock()
                        .unwrap()
                        .push("wp_get_current_commenter".to_owned());
                    let mut arr = match a.first() {
                        Some(Value::Array(arr)) => arr.clone(),
                        _ => PhpArray::new(),
                    };
                    put(&mut arr, "comment_author", text("FilteredAuthor"));
                    Value::Array(arr)
                },
                1,
            ),
        );
    }
    let commenter = ch::wp_get_current_commenter_hooks(ctx, "Alice", "a@example.com", "");
    let commenter_author = commenter
        .get_bytes(b"comment_author")
        .map(s)
        .unwrap_or_default();

    // 6. wp_count_comments
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "wp_count_comments",
            "cp_cnt",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("wp_count_comments".to_owned());
                    let mut obj = PhpArray::new();
                    put(&mut obj, "approved", Value::Int(7));
                    Value::Array(obj)
                },
                2,
            ),
        );
    }
    let counts = ch::wp_count_comments_filter(ctx, 5);
    let count_approved = match counts {
        Value::Array(a) => a.get_bytes(b"approved").map_or(0, Value::to_int),
        _ => 0,
    };

    ctx.hooks.remove("comment_text", "cp_ct", 20);
    ctx.hooks.remove("comment_max_links_url", "cp_ml", 10);
    ctx.hooks.remove("wp_auto_approve_ping", "cp_ap", 10);
    ctx.hooks.remove("get_comment", "cp_gc", 10);
    ctx.hooks.remove("comment_cookie_lifetime", "cp_ccl", 10);
    for hook in [
        "pre_comment_author_name",
        "pre_comment_author_email",
        "pre_comment_author_url",
    ] {
        ctx.hooks.remove(hook, "cp_sc", 20);
    }
    ctx.hooks.remove("wp_get_current_commenter", "cp_cur", 10);
    ctx.hooks.remove("wp_count_comments", "cp_cnt", 10);

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    let seen_pair = auto_approve_seen
        .lock()
        .unwrap()
        .map(|(b, i)| json!([b, i]));

    Ok(json!({
        "check_ok": !chk.exceeded_links && chk.auto_approve_ping,
        "auto_approve_seen": seen_pair,
        "lifetime": lifetime,
        "commenter_author": commenter_author,
        "count_approved": count_approved,
        "fired": uniq,
    }))
}

fn comment_allow_page_ping_anon_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let mut cdata = PhpArray::new();
    put(&mut cdata, "comment_post_ID", Value::Int(5));
    put(&mut cdata, "comment_author", text("Tester"));
    put(&mut cdata, "comment_author_email", text("t@example.com"));
    put(&mut cdata, "comment_author_url", text(""));
    put(&mut cdata, "comment_author_IP", text("127.0.0.1"));
    put(&mut cdata, "comment_date_gmt", text("2024-02-01 00:00:00"));
    put(&mut cdata, "comment_content", text("Unique content"));
    put(&mut cdata, "comment_parent", Value::Int(0));
    put(&mut cdata, "comment_type", text("comment"));

    // 1. Duplicate branch: duplicate_comment_id, comment_duplicate_trigger, comment_duplicate_message
    let force_dupe = Arc::new(Mutex::new(true));
    {
        let f = Arc::clone(&fired);
        let fd = Arc::clone(&force_dupe);
        ctx.hooks.add(
            "duplicate_comment_id",
            "ca_dupe",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("duplicate_comment_id".to_owned());
                    if *fd.lock().unwrap() {
                        Value::Int(42)
                    } else {
                        Value::Null
                    }
                },
                2,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "comment_duplicate_trigger",
            "ca_dt",
            10,
            hook_cb(
                move |_, _| {
                    f.lock()
                        .unwrap()
                        .push("comment_duplicate_trigger".to_owned());
                    Value::Null
                },
                1,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "comment_duplicate_message",
            "ca_dm",
            10,
            hook_cb(
                move |_, _| {
                    f.lock()
                        .unwrap()
                        .push("comment_duplicate_message".to_owned());
                    text("Custom dup msg")
                },
                1,
            ),
        );
    }
    let dupe_msg = match ch::wp_allow_comment_hooks(ctx, Value::Null, &cdata, true, Value::Int(1)) {
        ch::AllowCommentOutcome::Duplicate(m) => m,
        other => return Err(format!("expected Duplicate, got {other:?}")),
    };

    // 2. Flood branch: check_comment_flood, wp_is_comment_flood, comment_flood_message
    *force_dupe.lock().unwrap() = false;
    let force_flood = Arc::new(Mutex::new(true));
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "check_comment_flood",
            "ca_cf",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("check_comment_flood".to_owned());
                    Value::Null
                },
                4,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        let ff = Arc::clone(&force_flood);
        ctx.hooks.add(
            "wp_is_comment_flood",
            "ca_isf",
            20,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("wp_is_comment_flood".to_owned());
                    Value::Bool(*ff.lock().unwrap())
                },
                5,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "comment_flood_message",
            "ca_fm",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("comment_flood_message".to_owned());
                    text("Custom flood msg")
                },
                1,
            ),
        );
    }
    let flood_msg = match ch::wp_allow_comment_hooks(ctx, Value::Null, &cdata, true, Value::Int(1))
    {
        ch::AllowCommentOutcome::Flood(m) => m,
        other => return Err(format!("expected Flood, got {other:?}")),
    };

    // 3. Approved branch: pre_comment_approved
    *force_flood.lock().unwrap() = false;
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "pre_comment_approved",
            "ca_pa",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("pre_comment_approved".to_owned());
                    text("spam")
                },
                2,
            ),
        );
    }
    let approved_res =
        match ch::wp_allow_comment_hooks(ctx, Value::Null, &cdata, true, Value::Int(1)) {
            ch::AllowCommentOutcome::Approved(v) => v,
            other => return Err(format!("expected Approved, got {other:?}")),
        };

    // 4. get_page_of_comment_query_args & get_page_of_comment
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "get_page_of_comment_query_args",
            "ca_pqa",
            10,
            hook_cb(
                move |_, a| {
                    f.lock()
                        .unwrap()
                        .push("get_page_of_comment_query_args".to_owned());
                    a.first().cloned().unwrap_or(Value::Array(PhpArray::new()))
                },
                1,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "get_page_of_comment",
            "ca_pg",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("get_page_of_comment".to_owned());
                    Value::Int(3)
                },
                4,
            ),
        );
    }
    let (_, page) =
        ch::get_page_of_comment_hooks(ctx, 1, PhpArray::new(), 1, PhpArray::new(), PhpArray::new());

    // 5. do_all_pings
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "do_all_pings",
            "ca_dap",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("do_all_pings".to_owned());
                    Value::Null
                },
                0,
            ),
        );
    }
    ch::do_all_pings_action(ctx);

    // 6. trackback: the_content & the_excerpt
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "the_content",
            "ca_tc",
            20,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("the_content".to_owned());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                1,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "the_excerpt",
            "ca_te",
            20,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("the_excerpt".to_owned());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                1,
            ),
        );
    }
    let _ = ch::trackback_prepare_hooks(ctx, 5, "T", "Body", "");
    let _ = ch::trackback_prepare_hooks(ctx, 5, "T", "Body", "Exc");

    // 7. wp_anonymize_comment
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "wp_anonymize_comment",
            "ca_anon",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("wp_anonymize_comment".to_owned());
                    text("Retained by hook")
                },
                3,
            ),
        );
    }
    let anon_msg = s(&ch::wp_anonymize_comment_filter(
        ctx,
        Value::Int(1),
        PhpArray::new(),
    ));

    ctx.hooks.remove("duplicate_comment_id", "ca_dupe", 10);
    ctx.hooks.remove("comment_duplicate_trigger", "ca_dt", 10);
    ctx.hooks.remove("comment_duplicate_message", "ca_dm", 10);
    ctx.hooks.remove("check_comment_flood", "ca_cf", 10);
    ctx.hooks.remove("wp_is_comment_flood", "ca_isf", 20);
    ctx.hooks.remove("comment_flood_message", "ca_fm", 10);
    ctx.hooks.remove("pre_comment_approved", "ca_pa", 10);
    ctx.hooks
        .remove("get_page_of_comment_query_args", "ca_pqa", 10);
    ctx.hooks.remove("get_page_of_comment", "ca_pg", 10);
    ctx.hooks.remove("do_all_pings", "ca_dap", 10);
    ctx.hooks.remove("the_content", "ca_tc", 20);
    ctx.hooks.remove("the_excerpt", "ca_te", 20);
    ctx.hooks.remove("wp_anonymize_comment", "ca_anon", 10);

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "dupe_msg": dupe_msg,
        "flood_msg": flood_msg,
        "approved_res": approved_res,
        "page": page,
        "anon_msg": anon_msg,
        "fired": uniq,
    }))
}

fn comment_crud_lifecycle_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let all_hooks: &[(&str, i64)] = &[
        ("pre_user_id", 1),
        ("pre_comment_user_agent", 1),
        ("pre_comment_author_name", 1),
        ("pre_comment_content", 1),
        ("pre_comment_user_ip", 1),
        ("pre_comment_author_url", 1),
        ("pre_comment_author_email", 1),
        ("preprocess_comment", 1),
        ("wp_insert_comment", 2),
        ("comment_post", 3),
        ("comment_save_pre", 1),
        ("wp_update_comment_data", 3),
        ("edit_comment", 2),
        ("pre_wp_update_comment_count_now", 3),
        ("edit_post", 2),
        ("clean_comment_cache", 1),
        ("trash_comment", 2),
        ("trashed_comment", 2),
        ("untrash_comment", 2),
        ("untrashed_comment", 2),
        ("spam_comment", 2),
        ("spammed_comment", 2),
        ("unspam_comment", 2),
        ("unspammed_comment", 2),
        ("delete_comment", 2),
        ("deleted_comment", 2),
        ("wp_set_comment_status", 2),
    ];

    for &(hook, nargs) in all_hooks {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "cl_h",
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

    let mut raw = PhpArray::new();
    put(&mut raw, "comment_post_ID", Value::Int(5));
    put(&mut raw, "comment_author", text("LifecycleBot"));
    put(&mut raw, "comment_author_email", text("lb@example.com"));
    put(&mut raw, "comment_author_url", text("https://lb.example"));
    put(&mut raw, "comment_author_IP", text("127.0.0.1"));
    put(&mut raw, "comment_agent", text("WPRS-Agent/1.0"));
    put(&mut raw, "comment_content", text("Lifecycle test body"));
    put(&mut raw, "user_id", Value::Int(0));

    let pre = ch::preprocess_comment_filter(ctx, raw);
    let filtered = ch::wp_filter_comment(ctx, pre);
    let is_filtered = filtered.get_bytes(b"filtered").is_some_and(Value::to_bool);
    ch::wp_insert_comment_action(ctx, 999, Value::Int(999));
    ch::comment_post_action(ctx, 999, Value::Int(1), filtered.clone());
    let _ = ch::wp_update_comment_hooks(ctx, 999, filtered.clone(), filtered.clone(), filtered);
    let _ = ch::wp_update_comment_count_now_hooks(ctx, 5, "post", Value::Int(5), 0, 0);

    ch::dispatch_comment_lifecycle(
        ctx,
        "999",
        Value::Int(999),
        "trash_comment",
        "trashed_comment",
        Some("trash"),
    );
    ch::dispatch_comment_lifecycle(
        ctx,
        "999",
        Value::Int(999),
        "untrash_comment",
        "untrashed_comment",
        Some("approve"),
    );
    ch::dispatch_comment_lifecycle(
        ctx,
        "999",
        Value::Int(999),
        "spam_comment",
        "spammed_comment",
        Some("spam"),
    );
    ch::dispatch_comment_lifecycle(
        ctx,
        "999",
        Value::Int(999),
        "unspam_comment",
        "unspammed_comment",
        Some("approve"),
    );
    ch::dispatch_comment_lifecycle(
        ctx,
        "999",
        Value::Int(999),
        "delete_comment",
        "deleted_comment",
        Some("delete"),
    );

    for &(hook, _) in all_hooks {
        ctx.hooks.remove(hook, "cl_h", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "filtered": is_filtered,
        "fired": uniq,
    }))
}

fn comment_submission_guard_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let hooks: &[(&str, i64)] = &[
        ("comment_reply_to_unapproved_comment", 2),
        ("comment_id_not_found", 1),
        ("comment_closed", 1),
        ("comment_on_trash", 1),
        ("comment_on_draft", 1),
        ("comment_on_password_protected", 1),
        ("pre_comment_on_post", 1),
        ("allow_empty_comment", 2),
    ];
    for &(hook, nargs) in hooks {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "cg_h",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    if hook == "allow_empty_comment" {
                        Value::Bool(false)
                    } else {
                        a.first().cloned().unwrap_or(Value::Null)
                    }
                },
                nargs,
            ),
        );
    }

    let empty = PhpArray::new();
    let e_reply = ch::wp_handle_comment_submission_guard(
        ctx,
        5,
        ch::SubmissionGuard::ReplyToUnapproved { parent_id: 999_999 },
        &empty,
    )
    .unwrap_err();
    let e_not_found = ch::wp_handle_comment_submission_guard(
        ctx,
        999_999,
        ch::SubmissionGuard::PostNotFound,
        &empty,
    )
    .unwrap_err();
    let e_closed =
        ch::wp_handle_comment_submission_guard(ctx, 2, ch::SubmissionGuard::CommentsClosed, &empty)
            .unwrap_err();
    let e_trash =
        ch::wp_handle_comment_submission_guard(ctx, 18, ch::SubmissionGuard::PostTrash, &empty)
            .unwrap_err();
    let e_draft =
        ch::wp_handle_comment_submission_guard(ctx, 9, ch::SubmissionGuard::PostDraft, &empty)
            .unwrap_err();
    let e_pw = ch::wp_handle_comment_submission_guard(
        ctx,
        11,
        ch::SubmissionGuard::PasswordProtected,
        &empty,
    )
    .unwrap_err();
    let e_empty = ch::wp_handle_comment_submission_guard(
        ctx,
        5,
        ch::SubmissionGuard::Allowed {
            empty_content: true,
        },
        &empty,
    )
    .unwrap_err();

    for &(hook, _) in hooks {
        ctx.hooks.remove(hook, "cg_h", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "errors": [e_reply, e_not_found, e_closed, e_trash, e_draft, e_pw, e_empty],
        "fired": uniq,
    }))
}
