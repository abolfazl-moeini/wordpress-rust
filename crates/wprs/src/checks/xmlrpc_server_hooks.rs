//! Differential check adapter for the remaining 30 `wp-includes/class-wp-xmlrpc-server.php` hooks
//! (`theme:tags-xmlrpc-hooks`). Combined with the 13 hooks already tested in `theme:tags-pings`,
//! this verifies all 43 hooks of `class-wp-xmlrpc-server.php`.

use crate::Ctx;
use crate::xmlrpc::ixr_server::CallOutcome;
use crate::xmlrpc::server::WpXmlrpcServer;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::QueryContext;

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn s_val(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

fn arr_of(items: Vec<Value>) -> PhpArray {
    let mut a = PhpArray::new();
    for (i, v) in items.into_iter().enumerate() {
        a.insert(Key::Int(i as i64), v);
    }
    a
}

fn map_of(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut a = PhpArray::new();
    for (k, v) in pairs {
        a.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
    }
    a
}

fn keys_sorted(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Value::Array(a) = v {
        for (k, _) in a.iter() {
            out.push(match k {
                Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                Key::Int(n) => n.to_string(),
            });
        }
    }
    out.sort();
    out
}

fn cleanup_comment(ctx: &mut Ctx, cid: i64, post_id: i64) {
    if cid <= 0 {
        return;
    }
    let prefix = ctx.table_prefix().to_owned();
    let _ = ctx.query_column(&format!(
        "DELETE FROM {prefix}commentmeta WHERE comment_id = {cid}"
    ));
    let _ = ctx.query_column(&format!(
        "DELETE FROM {prefix}comments WHERE comment_ID = {cid}"
    ));
    let _ = ctx.query_column(&format!(
        "UPDATE {prefix}posts SET comment_count = (SELECT COUNT(*) FROM {prefix}comments WHERE comment_post_ID = {post_id} AND comment_approved = '1') WHERE ID = {post_id}"
    ));
    wprs_query::cache::clean_post_cache(ctx, &[post_id]);
}

/// Valid 1x1 RGB PNG (67 bytes) for `metaWeblog.newMediaObject`.
const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc.get("op").and_then(Json::as_str).unwrap_or("");
    let pw = sc.get("pw").and_then(Json::as_str).unwrap_or("");

    match op {
        "xr_enable_and_defaults" => {
            // 1. pre_option_enable_xmlrpc (override to 0 -> disabled)
            ctx.hooks.add(
                "pre_option_enable_xmlrpc",
                "wprs_xr_pre",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Int(0)),
                    accepted_args: 2,
                },
            );
            let mut srv_pre = WpXmlrpcServer::new(ctx)?;
            ctx.hooks
                .remove("pre_option_enable_xmlrpc", "wprs_xr_pre", 20);
            let pre_disabled_code = match srv_pre.login(ctx, b"wprs_admin", pw.as_bytes()) {
                Err(crate::xmlrpc::server::LoginFailure::Fault(e)) => e.code,
                _ => 0,
            };

            // 2. option_enable_xmlrpc (override to 0 -> disabled)
            ctx.hooks.add(
                "option_enable_xmlrpc",
                "wprs_xr_opt",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Int(0)),
                    accepted_args: 1,
                },
            );
            let mut srv_opt = WpXmlrpcServer::new(ctx)?;
            ctx.hooks.remove("option_enable_xmlrpc", "wprs_xr_opt", 20);
            let opt_disabled_code = match srv_opt.login(ctx, b"wprs_admin", pw.as_bytes()) {
                Err(crate::xmlrpc::server::LoginFailure::Fault(e)) => e.code,
                _ => 0,
            };

            // 3. xmlrpc_enabled (override to false -> disabled)
            ctx.hooks.add(
                "xmlrpc_enabled",
                "wprs_xr_en",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(false)),
                    accepted_args: 1,
                },
            );
            let mut srv_en = WpXmlrpcServer::new(ctx)?;
            ctx.hooks.remove("xmlrpc_enabled", "wprs_xr_en", 20);
            let en_disabled_code = match srv_en.login(ctx, b"wprs_admin", pw.as_bytes()) {
                Err(crate::xmlrpc::server::LoginFailure::Fault(e)) => e.code,
                _ => 0,
            };

            // 4. xmlrpc_call + 5. xmlrpc_text_filters
            let mut srv = WpXmlrpcServer::new(ctx)?;
            let calls_seen = Arc::new(Mutex::new(Vec::<String>::new()));
            let cs = Arc::clone(&calls_seen);
            ctx.hooks.add(
                "xmlrpc_call",
                "wprs_xr_call",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        if let Some(m) = a.first() {
                            cs.lock().unwrap().push(s_val(m));
                        }
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "xmlrpc_text_filters",
                "wprs_xr_tf",
                20,
                Callback {
                    function: Arc::new(|_, _| {
                        let entry = map_of(vec![("key", text("wprs")), ("label", text("WPRS"))]);
                        Value::Array(arr_of(vec![Value::Array(entry)]))
                    }),
                    accepted_args: 1,
                },
            );
            let tf_out = srv.call(ctx, "mt.supportedTextFilters", PhpArray::new());
            ctx.hooks.remove("xmlrpc_text_filters", "wprs_xr_tf", 20);
            let tf_first_key = match tf_out {
                CallOutcome::Value(Value::Array(a)) => match a.get(&Key::Int(0)) {
                    Some(Value::Array(item)) => item
                        .get(&Key::from_bytes(b"key".to_vec()))
                        .map(s_val)
                        .unwrap_or_default(),
                    _ => String::new(),
                },
                _ => String::new(),
            };

            // 6. xmlrpc_default_post_fields
            ctx.hooks.add(
                "xmlrpc_default_post_fields",
                "wprs_xr_dpf",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Array(arr_of(vec![text("post")]))),
                    accepted_args: 2,
                },
            );
            let post_res = srv.call(
                ctx,
                "wp.getPost",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Int(5),
                ]),
            );
            ctx.hooks
                .remove("xmlrpc_default_post_fields", "wprs_xr_dpf", 20);
            let post_keys = match post_res {
                CallOutcome::Value(v) => keys_sorted(&v),
                _ => Vec::new(),
            };

            // 7. xmlrpc_default_revision_fields
            let rev_method_seen = Arc::new(Mutex::new(String::new()));
            let rms = Arc::clone(&rev_method_seen);
            ctx.hooks.add(
                "xmlrpc_default_revision_fields",
                "wprs_xr_drf",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *rms.lock().unwrap() = a.get(1).map(s_val).unwrap_or_default();
                        Value::Array(arr_of(vec![text("post")]))
                    }),
                    accepted_args: 2,
                },
            );
            let _ = srv.call(
                ctx,
                "wp.getRevisions",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Int(5),
                ]),
            );
            ctx.hooks
                .remove("xmlrpc_default_revision_fields", "wprs_xr_drf", 20);

            // 8. xmlrpc_default_posttype_fields
            ctx.hooks.add(
                "xmlrpc_default_posttype_fields",
                "wprs_xr_dptf",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Array(arr_of(vec![text("labels")]))),
                    accepted_args: 2,
                },
            );
            let pt_res = srv.call(
                ctx,
                "wp.getPostType",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    text("post"),
                ]),
            );
            ctx.hooks
                .remove("xmlrpc_default_posttype_fields", "wprs_xr_dptf", 20);
            let pt_has_labels = match pt_res {
                CallOutcome::Value(Value::Array(a)) => {
                    a.get(&Key::from_bytes(b"labels".to_vec())).is_some()
                        && a.get(&Key::from_bytes(b"cap".to_vec())).is_none()
                }
                _ => false,
            };

            // 9. xmlrpc_default_taxonomy_fields
            ctx.hooks.add(
                "xmlrpc_default_taxonomy_fields",
                "wprs_xr_dtf",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Array(arr_of(vec![text("labels")]))),
                    accepted_args: 2,
                },
            );
            let tax_res = srv.call(
                ctx,
                "wp.getTaxonomy",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    text("category"),
                ]),
            );
            ctx.hooks
                .remove("xmlrpc_default_taxonomy_fields", "wprs_xr_dtf", 20);
            let tax_has_labels = match tax_res {
                CallOutcome::Value(Value::Array(a)) => {
                    a.get(&Key::from_bytes(b"labels".to_vec())).is_some()
                        && a.get(&Key::from_bytes(b"cap".to_vec())).is_none()
                }
                _ => false,
            };

            // 10. xmlrpc_default_user_fields
            ctx.hooks.add(
                "xmlrpc_default_user_fields",
                "wprs_xr_duf",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Array(arr_of(vec![text("username")]))),
                    accepted_args: 2,
                },
            );
            let user_res = srv.call(
                ctx,
                "wp.getUser",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Int(1),
                ]),
            );
            ctx.hooks
                .remove("xmlrpc_default_user_fields", "wprs_xr_duf", 20);
            let user_keys = match user_res {
                CallOutcome::Value(v) => keys_sorted(&v),
                _ => Vec::new(),
            };

            // 11. xmlrpc_allow_post_type_writes
            ctx.hooks.add(
                "xmlrpc_allow_post_type_writes",
                "wprs_xr_aptw",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(false)),
                    accepted_args: 2,
                },
            );
            let write_blocked_code = match srv.call(
                ctx,
                "wp.newPost",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Array(map_of(vec![
                        ("post_type", text("post")),
                        ("post_title", text("Blocked")),
                    ])),
                ]),
            ) {
                CallOutcome::Fault(e) => e.code,
                _ => 0,
            };
            ctx.hooks
                .remove("xmlrpc_allow_post_type_writes", "wprs_xr_aptw", 20);
            ctx.hooks.remove("xmlrpc_call", "wprs_xr_call", 20);
            ctx.current_user = 0;

            Ok(json!({
                "pre_disabled_code": pre_disabled_code,
                "opt_disabled_code": opt_disabled_code,
                "en_disabled_code": en_disabled_code,
                "tf_first_key": tf_first_key,
                "post_has_title": post_keys.iter().any(|k| k == "post_title"),
                "post_has_terms": post_keys.iter().any(|k| k == "terms"),
                "rev_method_seen": *rev_method_seen.lock().unwrap(),
                "pt_has_labels": pt_has_labels,
                "tax_has_labels": tax_has_labels,
                "user_keys": user_keys,
                "write_blocked_code": write_blocked_code,
                "calls_seen": *calls_seen.lock().unwrap(),
            }))
        }
        "xr_comments_and_media" => {
            let mut srv = WpXmlrpcServer::new(ctx)?;

            // 12. xmlrpc_allow_anonymous_comments (default false -> 403 when empty creds)
            let anon_seen = Arc::new(Mutex::new(0i64));
            let as1 = Arc::clone(&anon_seen);
            ctx.hooks.add(
                "xmlrpc_allow_anonymous_comments",
                "wprs_xr_anon",
                20,
                Callback {
                    function: Arc::new(move |_, _| {
                        *as1.lock().unwrap() += 1;
                        Value::Bool(false)
                    }),
                    accepted_args: 1,
                },
            );
            let anon_code = match srv.call(
                ctx,
                "wp.newComment",
                arr_of(vec![
                    Value::Int(1),
                    text(""),
                    text(""),
                    Value::Int(5),
                    Value::Array(map_of(vec![("content", text("anon"))])),
                ]),
            ) {
                CallOutcome::Fault(e) => e.code,
                _ => 0,
            };
            ctx.hooks
                .remove("xmlrpc_allow_anonymous_comments", "wprs_xr_anon", 20);
            // Fresh server instance so sticky auth_failed from the anonymous call does not block subsequent calls.
            let mut srv = WpXmlrpcServer::new(ctx)?;

            // 13. allow_empty_comment (empty content -> fault)
            let empty_seen = Arc::new(Mutex::new(0i64));
            let es1 = Arc::clone(&empty_seen);
            ctx.hooks.add(
                "allow_empty_comment",
                "wprs_xr_emp",
                20,
                Callback {
                    function: Arc::new(move |_, _| {
                        *es1.lock().unwrap() += 1;
                        Value::Bool(false)
                    }),
                    accepted_args: 1,
                },
            );
            let empty_code = match srv.call(
                ctx,
                "wp.newComment",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Int(5),
                    Value::Array(map_of(vec![("content", text(""))])),
                ]),
            ) {
                CallOutcome::Fault(e) => e.code,
                _ => 0,
            };
            ctx.hooks.remove("allow_empty_comment", "wprs_xr_emp", 20);

            // 14-16. xmlrpc_call_success_wp_newComment / editComment / deleteComment
            let fired = Arc::new(Mutex::new(Vec::<String>::new()));
            for hook in [
                "xmlrpc_call_success_wp_newComment",
                "xmlrpc_call_success_wp_editComment",
                "xmlrpc_call_success_wp_deleteComment",
            ] {
                let f = Arc::clone(&fired);
                let h = hook.to_owned();
                ctx.hooks.add(
                    hook,
                    "wprs_xr_cm",
                    20,
                    Callback {
                        function: Arc::new(move |_, _| {
                            f.lock().unwrap().push(h.clone());
                            Value::Null
                        }),
                        accepted_args: 2,
                    },
                );
            }
            let cid = match srv.call(
                ctx,
                "wp.newComment",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Int(5),
                    Value::Array(map_of(vec![("content", text("XMLRPC hook test comment"))])),
                ]),
            ) {
                CallOutcome::Value(v) => v.to_int(),
                CallOutcome::Fault(e) => {
                    return Err(format!("wp.newComment fault {}: {:?}", e.code, e.message));
                }
                CallOutcome::Unsupported(e) => return Err(e),
            };
            let edited = matches!(
                srv.call(
                    ctx,
                    "wp.editComment",
                    arr_of(vec![
                        Value::Int(1),
                        text("wprs_admin"),
                        text(pw),
                        Value::Int(cid),
                        Value::Array(map_of(vec![
                            ("content", text("XMLRPC hook test edited")),
                            ("status", text("approve")),
                        ])),
                    ]),
                ),
                CallOutcome::Value(Value::Bool(true))
            );
            let deleted = matches!(
                srv.call(
                    ctx,
                    "wp.deleteComment",
                    arr_of(vec![
                        Value::Int(1),
                        text("wprs_admin"),
                        text(pw),
                        Value::Int(cid),
                    ]),
                ),
                CallOutcome::Value(Value::Bool(true))
            );
            for hook in [
                "xmlrpc_call_success_wp_newComment",
                "xmlrpc_call_success_wp_editComment",
                "xmlrpc_call_success_wp_deleteComment",
            ] {
                ctx.hooks.remove(hook, "wprs_xr_cm", 20);
            }
            cleanup_comment(ctx, cid, 5);

            // 17. pre_upload_error
            ctx.hooks.add(
                "pre_upload_error",
                "wprs_xr_pue",
                20,
                Callback {
                    function: Arc::new(|_, _| text("Blocked upload")),
                    accepted_args: 1,
                },
            );
            let upload_blocked = match srv.call(
                ctx,
                "metaWeblog.newMediaObject",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Array(map_of(vec![
                        ("name", text("wprs-xr-test.png")),
                        ("type", text("image/png")),
                        ("bits", Value::String(TINY_PNG.to_vec())),
                    ])),
                ]),
            ) {
                CallOutcome::Fault(e) => {
                    format!("{}:{}", e.code, String::from_utf8_lossy(&e.message))
                }
                _ => String::new(),
            };
            ctx.hooks.remove("pre_upload_error", "wprs_xr_pue", 20);

            // 18. xmlrpc_call_success_mw_newMediaObject
            let tmp_root =
                std::env::temp_dir().join(format!("wprs_xr_root_{}", std::process::id()));
            let _ = std::fs::create_dir_all(tmp_root.join("wp-content").join("uploads"));
            let _ = crate::login::INSTALL_ROOT.set(tmp_root.clone());
            let media_fired = Arc::new(Mutex::new(false));
            let mf = Arc::clone(&media_fired);
            ctx.hooks.add(
                "xmlrpc_call_success_mw_newMediaObject",
                "wprs_xr_nmo",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *mf.lock().unwrap() = a.first().map_or(0, Value::to_int) > 0;
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let media_out = srv.call(
                ctx,
                "metaWeblog.newMediaObject",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Array(map_of(vec![
                        ("name", text("wprs-xr-ok.png")),
                        ("type", text("image/png")),
                        ("bits", Value::String(TINY_PNG.to_vec())),
                    ])),
                ]),
            );
            ctx.hooks
                .remove("xmlrpc_call_success_mw_newMediaObject", "wprs_xr_nmo", 20);
            let (media_ok, attach_id) = match media_out {
                CallOutcome::Value(Value::Array(a)) => {
                    let id = a
                        .get(&Key::from_bytes(b"id".to_vec()))
                        .map_or(0, Value::to_int);
                    let file_path = a
                        .get(&Key::from_bytes(b"file".to_vec()))
                        .map(s_val)
                        .unwrap_or_default();
                    if !file_path.is_empty() {
                        let _ = std::fs::remove_file(&file_path);
                    }
                    // Also remove file via _wp_attached_file meta if `file` was basename.
                    if id > 0 {
                        let prefix = ctx.table_prefix().to_owned();
                        if let Ok(rows) = ctx.query_column(&format!(
                            "SELECT meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = '_wp_attached_file'"
                        )) && let Some(rel) = rows.first()
                            && let Ok(dir) = wprs_rest::media_writes::upload_dir(ctx, None)
                        {
                            let full = dir.basedir.join(String::from_utf8_lossy(rel).as_ref());
                            let _ = std::fs::remove_file(full);
                        }
                        let _ = wprs_rest::wp_delete_post(ctx, id, true);
                        wprs_query::cache::clean_post_cache(ctx, &[id]);
                    }
                    (id > 0, id)
                }
                CallOutcome::Fault(e) => {
                    return Err(format!("newMediaObject fault {}: {:?}", e.code, e.message));
                }
                CallOutcome::Unsupported(e) => return Err(e),
                _ => (false, 0),
            };
            ctx.current_user = 0;
            let _ = std::fs::remove_dir_all(&tmp_root);

            Ok(json!({
                "anon_seen": *anon_seen.lock().unwrap(),
                "anon_code": anon_code,
                "empty_seen": *empty_seen.lock().unwrap(),
                "empty_code": empty_code,
                "comment_hooks": *fired.lock().unwrap(),
                "edited": edited,
                "deleted": deleted,
                "upload_blocked": upload_blocked,
                "media_fired": *media_fired.lock().unwrap(),
                "media_ok": media_ok && attach_id > 0,
            }))
        }
        "xr_posts_and_terms_success" => {
            let mut srv = WpXmlrpcServer::new(ctx)?;
            let fired = Arc::new(Mutex::new(Vec::<String>::new()));
            let hooks = [
                "xmlrpc_call_success_mw_newPost",
                "xmlrpc_call_success_mw_editPost",
                "xmlrpc_call_success_blogger_newPost",
                "xmlrpc_call_success_blogger_editPost",
                "xmlrpc_call_success_blogger_deletePost",
                "xmlrpc_call_success_wp_deletePage",
                "xmlrpc_call_success_wp_newCategory",
                "xmlrpc_call_success_wp_deleteCategory",
            ];
            for hook in hooks {
                let f = Arc::clone(&fired);
                let h = hook.to_owned();
                ctx.hooks.add(
                    hook,
                    "wprs_xr_pt",
                    20,
                    Callback {
                        function: Arc::new(move |_, _| {
                            f.lock().unwrap().push(h.clone());
                            Value::Null
                        }),
                        accepted_args: 2,
                    },
                );
            }

            // 19-20. metaWeblog.newPost + metaWeblog.editPost
            let mw_pid = match srv.call(
                ctx,
                "metaWeblog.newPost",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Array(map_of(vec![
                        ("title", text("MW Hook Post")),
                        ("description", text("MW Body")),
                    ])),
                    Value::Bool(false),
                ]),
            ) {
                CallOutcome::Value(v) => v.to_int(),
                CallOutcome::Fault(e) => {
                    return Err(format!("mw.newPost fault {}: {:?}", e.code, e.message));
                }
                CallOutcome::Unsupported(e) => return Err(e),
            };
            let _ = srv.call(
                ctx,
                "metaWeblog.editPost",
                arr_of(vec![
                    Value::Int(mw_pid),
                    text("wprs_admin"),
                    text(pw),
                    Value::Array(map_of(vec![
                        ("title", text("MW Hook Post Edited")),
                        ("description", text("MW Body 2")),
                    ])),
                    Value::Bool(false),
                ]),
            );
            let _ = wprs_rest::wp_delete_post(ctx, mw_pid, true);
            wprs_query::cache::clean_post_cache(ctx, &[mw_pid]);

            // 21-23. blogger.newPost + blogger.editPost + blogger.deletePost
            let bl_pid = match srv.call(
                ctx,
                "blogger.newPost",
                arr_of(vec![
                    text("appkey"),
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    text("<title>Blogger Hook</title>Body"),
                    Value::Bool(false),
                ]),
            ) {
                CallOutcome::Value(v) => v.to_int(),
                CallOutcome::Fault(e) => {
                    return Err(format!("blogger.newPost fault {}: {:?}", e.code, e.message));
                }
                CallOutcome::Unsupported(e) => return Err(e),
            };
            let _ = srv.call(
                ctx,
                "blogger.editPost",
                arr_of(vec![
                    text("appkey"),
                    Value::Int(bl_pid),
                    text("wprs_admin"),
                    text(pw),
                    text("<title>Blogger Hook 2</title>Body 2"),
                    Value::Bool(false),
                ]),
            );
            let _ = srv.call(
                ctx,
                "blogger.deletePost",
                arr_of(vec![
                    text("appkey"),
                    Value::Int(bl_pid),
                    text("wprs_admin"),
                    text(pw),
                    Value::Bool(false),
                ]),
            );
            let _ = wprs_rest::wp_delete_post(ctx, bl_pid, true);
            wprs_query::cache::clean_post_cache(ctx, &[bl_pid]);

            // 24. wp.deletePage
            let pg_pid = match srv.call(
                ctx,
                "wp.newPost",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Array(map_of(vec![
                        ("post_type", text("page")),
                        ("post_status", text("draft")),
                        ("post_title", text("Temp Page Hook")),
                    ])),
                ]),
            ) {
                CallOutcome::Value(v) => v.to_int(),
                CallOutcome::Fault(e) => {
                    return Err(format!(
                        "wp.newPost(page) fault {}: {:?}",
                        e.code, e.message
                    ));
                }
                CallOutcome::Unsupported(e) => return Err(e),
            };
            let _ = srv.call(
                ctx,
                "wp.deletePage",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Int(pg_pid),
                ]),
            );
            let _ = wprs_rest::wp_delete_post(ctx, pg_pid, true);
            wprs_query::cache::clean_post_cache(ctx, &[pg_pid]);

            // 25-26. wp.newCategory + wp.deleteCategory
            let cat_id = match srv.call(
                ctx,
                "wp.newCategory",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Array(map_of(vec![
                        ("name", text("WPRS Hook Temp Cat")),
                        ("slug", text("wprs-hook-temp-cat")),
                    ])),
                ]),
            ) {
                CallOutcome::Value(v) => v.to_int(),
                CallOutcome::Fault(e) => {
                    return Err(format!("wp.newCategory fault {}: {:?}", e.code, e.message));
                }
                CallOutcome::Unsupported(e) => return Err(e),
            };
            let _ = srv.call(
                ctx,
                "wp.deleteCategory",
                arr_of(vec![
                    Value::Int(1),
                    text("wprs_admin"),
                    text(pw),
                    Value::Int(cat_id),
                ]),
            );

            for hook in hooks {
                ctx.hooks.remove(hook, "wprs_xr_pt", 20);
            }
            ctx.current_user = 0;

            Ok(json!({
                "fired": *fired.lock().unwrap(),
                "ids_positive": mw_pid > 0 && bl_pid > 0 && pg_pid > 0 && cat_id > 0,
            }))
        }
        "xr_pingback_hooks" => {
            // 27-30: pingback_ping_source_uri, http_headers_useragent, pre_remote_source, pingback_post
            let mut srv = WpXmlrpcServer::new(ctx)?;
            let home = wprs_options::get(ctx, "home", None)
                .map_err(|e| e.to_string())?
                .to_string_bytes();
            let target = format!("{}/?p=5", String::from_utf8_lossy(&home));
            let source = "https://pb-source.example/article";

            let src_uri_seen = Arc::new(Mutex::new(String::new()));
            let su = Arc::clone(&src_uri_seen);
            ctx.hooks.add(
                "pingback_ping_source_uri",
                "wprs_xr_pbsu",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let s = a.first().map(s_val).unwrap_or_default();
                        *su.lock().unwrap() = s.clone();
                        text(&s)
                    }),
                    accepted_args: 2,
                },
            );

            let ua_seen = Arc::new(Mutex::new(false));
            let uas = Arc::clone(&ua_seen);
            ctx.hooks.add(
                "http_headers_useragent",
                "wprs_xr_ua",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let s = a.first().map(s_val).unwrap_or_default();
                        *uas.lock().unwrap() = s.starts_with("WordPress/");
                        text(&format!("{s}; WPRS"))
                    }),
                    accepted_args: 2,
                },
            );

            let target_html = format!(
                "<html><head><title>PB Source Title</title></head><body><p>Linking to <a href=\"{target}\">Target Post</a> now.</p></body></html>"
            );
            ctx.hooks.add(
                "pre_http_request",
                "wprs_xr_http",
                20,
                Callback {
                    function: Arc::new(move |_, _| {
                        let resp = map_of(vec![
                            ("headers", Value::Array(PhpArray::new())),
                            ("body", text(&target_html)),
                            (
                                "response",
                                Value::Array(map_of(vec![
                                    ("code", Value::Int(200)),
                                    ("message", text("OK")),
                                ])),
                            ),
                            ("cookies", Value::Array(PhpArray::new())),
                            ("filename", Value::Null),
                        ]);
                        Value::Array(resp)
                    }),
                    accepted_args: 3,
                },
            );

            let prs_seen = Arc::new(Mutex::new(false));
            let prss = Arc::clone(&prs_seen);
            ctx.hooks.add(
                "pre_remote_source",
                "wprs_xr_prs",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let body = a.first().map(s_val).unwrap_or_default();
                        *prss.lock().unwrap() = body.contains("PB Source Title");
                        text(&body)
                    }),
                    accepted_args: 2,
                },
            );

            let pb_cid = Arc::new(Mutex::new(0i64));
            let pbc = Arc::clone(&pb_cid);
            ctx.hooks.add(
                "pingback_post",
                "wprs_xr_pbp",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *pbc.lock().unwrap() = a.first().map_or(0, Value::to_int);
                        Value::Null
                    }),
                    accepted_args: 1,
                },
            );

            let pb_res = srv.call(
                ctx,
                "pingback.ping",
                arr_of(vec![text(source), text(&target)]),
            );
            ctx.hooks
                .remove("pingback_ping_source_uri", "wprs_xr_pbsu", 20);
            ctx.hooks.remove("http_headers_useragent", "wprs_xr_ua", 20);
            ctx.hooks.remove("pre_http_request", "wprs_xr_http", 20);
            ctx.hooks.remove("pre_remote_source", "wprs_xr_prs", 20);
            ctx.hooks.remove("pingback_post", "wprs_xr_pbp", 20);

            let created_cid = *pb_cid.lock().unwrap();
            cleanup_comment(ctx, created_cid, 5);

            let pb_msg = match pb_res {
                CallOutcome::Value(v) => s_val(&v),
                CallOutcome::Fault(e) => {
                    format!("FAULT:{}:{}", e.code, String::from_utf8_lossy(&e.message))
                }
                CallOutcome::Unsupported(e) => format!("UNSUPPORTED:{e}"),
            };

            Ok(json!({
                "src_uri_seen": *src_uri_seen.lock().unwrap(),
                "ua_seen": *ua_seen.lock().unwrap(),
                "prs_seen": *prs_seen.lock().unwrap(),
                "pb_cid_positive": created_cid > 0,
                "pb_msg": pb_msg,
            }))
        }
        _ => Err(format!("unknown xmlrpc_server_hooks op: {op}")),
    }
}
