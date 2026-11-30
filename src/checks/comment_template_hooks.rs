//! Differential check adapter for all 22 `wp-includes/comment-template.php` hooks
//! (`theme:tags-comment-template-hooks`).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::classic::{self, comment_template, comment_walker};
use wprs_theme::{comment_tags, comments};

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn s_val(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

fn s_bytes(b: Vec<u8>) -> String {
    String::from_utf8_lossy(&b).into_owned()
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc.get("op").and_then(Json::as_str).unwrap_or("");
    match op {
        "ct_author_class_excerpt_link_reply" => {
            let comment1 = comments::get_comment(ctx, 1)
                .map_err(|e| format!("{e}"))?
                .ok_or_else(|| "fixture comment 1 missing".to_owned())?;

            // 1. comment_author_link_rel
            ctx.hooks.add(
                "comment_author_link_rel",
                "wprs_ct_rel",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), text("sponsored"));
                        Value::Array(arr)
                    }),
                    accepted_args: 2,
                },
            );
            let author_link = s_bytes(
                comment_tags::get_comment_author_link(ctx, &comment1)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks
                .remove("comment_author_link_rel", "wprs_ct_rel", 20);

            // 2. comment_class
            ctx.theme.comments = Default::default();
            ctx.hooks.add(
                "comment_class",
                "wprs_ct_cls",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), text("wprs-c-class"));
                        Value::Array(arr)
                    }),
                    accepted_args: 5,
                },
            );
            let classes: Vec<String> = comments::comment_classes(ctx, &comment1, Some(b"extra"))
                .map_err(|e| format!("{e}"))?
                .into_iter()
                .map(s_bytes)
                .collect();
            ctx.hooks.remove("comment_class", "wprs_ct_cls", 20);

            // 3. comment_excerpt_length, 4. get_comment_excerpt, 5. comment_excerpt
            ctx.hooks.add(
                "comment_excerpt_length",
                "wprs_ct_cel",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Int(3)),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "get_comment_excerpt",
                "wprs_ct_gce",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [GCE]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            ctx.hooks.add(
                "comment_excerpt",
                "wprs_ct_ce",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [CE]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            classic::ob_start(ctx);
            comment_tags::comment_excerpt(ctx, &comment1).map_err(|e| format!("{e}"))?;
            let excerpt = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks
                .remove("comment_excerpt_length", "wprs_ct_cel", 20);
            ctx.hooks.remove("get_comment_excerpt", "wprs_ct_gce", 20);
            ctx.hooks.remove("comment_excerpt", "wprs_ct_ce", 20);

            // 6. get_comment_link
            ctx.hooks.add(
                "get_comment_link",
                "wprs_ct_gcl",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?gcl=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 4,
                },
            );
            let link = s_bytes(comments::comment_link(ctx, &comment1).map_err(|e| format!("{e}"))?);
            ctx.hooks.remove("get_comment_link", "wprs_ct_gcl", 20);

            // 7. comment_reply_link_args
            ctx.hooks.add(
                "comment_reply_link_args",
                "wprs_ct_crla",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"reply_text".to_vec()), text("ReplyNow"));
                        Value::Array(arr)
                    }),
                    accepted_args: 3,
                },
            );
            let reply_link = comments::reply_link_with(ctx, &comment1, 1, 3, b"comment", b"", b"")
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks
                .remove("comment_reply_link_args", "wprs_ct_crla", 20);

            Ok(json!({
                "author_link": author_link,
                "classes": classes,
                "excerpt": excerpt,
                "link": link,
                "reply_link": reply_link,
            }))
        }
        "ct_form_guest_and_closed" => {
            let post1 = wprs_query::cache::get_post(ctx, 1)
                .map_err(|e| format!("{e}"))?
                .ok_or_else(|| "fixture post 1 missing".to_owned())?;

            // 8..13: comment_form_before, comment_form_top, comment_form_before_fields,
            // comment_form_after_fields, comment_form, comment_form_after
            let markers = [
                ("comment_form_before", "<!--CFB-->"),
                ("comment_form_top", "<!--CFT-->"),
                ("comment_form_before_fields", "<!--CFBF-->"),
                ("comment_form_after_fields", "<!--CFAF-->"),
                ("comment_form", "<!--CF-->"),
                ("comment_form_after", "<!--CFA-->"),
            ];
            for (hook, marker) in markers {
                let m = marker.as_bytes().to_vec();
                ctx.hooks.add(
                    hook,
                    "wprs_ct_fm",
                    20,
                    Callback {
                        function: Arc::new(move |c: &mut Ctx, _| {
                            classic::echo(c, m.clone());
                            Value::Null
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let mut gf_args = PhpArray::new();
            gf_args.insert(
                Key::from_bytes(b"submit_button".to_vec()),
                text("<input name=\"%1$s\" type=\"submit\" id=\"%2$s\" class=\"%3$s\" value=\"%4$s\" />"),
            );
            gf_args.insert(
                Key::from_bytes(b"submit_field".to_vec()),
                text("<p class=\"form-submit\">%1$s %2$s</p>"),
            );
            let guest_form = s_bytes(
                comments::comment_form_with(ctx, &post1, gf_args, false)
                    .map_err(|e| format!("{e}"))?,
            );
            for (hook, _) in markers {
                ctx.hooks.remove(hook, "wprs_ct_fm", 20);
            }

            // 14. comment_form_comments_closed
            ctx.hooks.add(
                "comments_open",
                "wprs_ct_close",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(false)),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "comment_form_comments_closed",
                "wprs_ct_cfcc",
                20,
                Callback {
                    function: Arc::new(|c: &mut Ctx, _| {
                        classic::echo(c, b"<!--CLOSED-->");
                        Value::Null
                    }),
                    accepted_args: 0,
                },
            );
            let closed_form = s_bytes(
                comments::comment_form_with(ctx, &post1, PhpArray::new(), false)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("comments_open", "wprs_ct_close", 20);
            ctx.hooks
                .remove("comment_form_comments_closed", "wprs_ct_cfcc", 20);

            // 15. comment_form_must_log_in_after
            ctx.hooks.add(
                "pre_option_comment_registration",
                "wprs_ct_cr",
                20,
                Callback {
                    function: Arc::new(|_, _| text("1")),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "comment_form_must_log_in_after",
                "wprs_ct_mlia",
                20,
                Callback {
                    function: Arc::new(|c: &mut Ctx, _| {
                        classic::echo(c, b"<!--MLIA-->");
                        Value::Null
                    }),
                    accepted_args: 0,
                },
            );
            let mut mli_args = PhpArray::new();
            mli_args.insert(
                Key::from_bytes(b"must_log_in".to_vec()),
                text("<p class=\"must-log-in\">Login</p>"),
            );
            let must_login_form = s_bytes(
                comments::comment_form_with(ctx, &post1, mli_args, false)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks
                .remove("pre_option_comment_registration", "wprs_ct_cr", 20);
            ctx.hooks
                .remove("comment_form_must_log_in_after", "wprs_ct_mlia", 20);

            Ok(json!({
                "guest_form": guest_form,
                "closed_form": closed_form,
                "must_login_form": must_login_form,
            }))
        }
        "ct_form_logged_in" => {
            let post1 = wprs_query::cache::get_post(ctx, 1)
                .map_err(|e| format!("{e}"))?
                .ok_or_else(|| "fixture post 1 missing".to_owned())?;
            let prev_user = ctx.current_user;
            ctx.current_user = 1;
            let res = (|| -> Result<Json, String> {
                // 16. comment_form_logged_in, 17. comment_form_logged_in_after
                let after_ident = Arc::new(Mutex::new(String::new()));
                let ai = Arc::clone(&after_ident);
                ctx.hooks.add(
                    "comment_form_logged_in",
                    "wprs_ct_cfli",
                    20,
                    Callback {
                        function: Arc::new(|_, a| {
                            text(&format!(
                                "{}<!--LI-->",
                                a.first().map(s_val).unwrap_or_default()
                            ))
                        }),
                        accepted_args: 3,
                    },
                );
                ctx.hooks.add(
                    "comment_form_logged_in_after",
                    "wprs_ct_cflia",
                    20,
                    Callback {
                        function: Arc::new(move |c: &mut Ctx, a| {
                            *ai.lock().unwrap() = a.get(1).map(s_val).unwrap_or_default();
                            classic::echo(c, b"<!--LIA-->");
                            Value::Null
                        }),
                        accepted_args: 2,
                    },
                );
                let mut li_args = PhpArray::new();
                li_args.insert(
                    Key::from_bytes(b"logged_in_as".to_vec()),
                    text("<p class=\"logged-in-as\">Hi</p>"),
                );
                let form = s_bytes(
                    comments::comment_form_with(ctx, &post1, li_args, false)
                        .map_err(|e| format!("{e}"))?,
                );
                ctx.hooks
                    .remove("comment_form_logged_in", "wprs_ct_cfli", 20);
                ctx.hooks
                    .remove("comment_form_logged_in_after", "wprs_ct_cflia", 20);
                Ok(json!({
                    "has_li": form.contains("<p class=\"logged-in-as\">Hi</p><!--LI-->"),
                    "has_lia": form.contains("<!--LIA-->"),
                    "after_identity": after_ident.lock().unwrap().clone(),
                }))
            })();
            ctx.current_user = prev_user;
            res
        }
        "ct_list_and_template" => {
            // 18. wp_list_comments_args
            ctx.hooks.add(
                "wp_list_comments_args",
                "wprs_ct_wlca",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"style".to_vec()), text("div"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let approved = comment_tags::get_approved_comments(ctx, 1, &PhpArray::new())
                .map_err(|e| format!("{e}"))?;
            let mut list_args = PhpArray::new();
            list_args.insert(Key::from_bytes(b"echo".to_vec()), Value::Bool(false));
            list_args.insert(Key::from_bytes(b"avatar_size".to_vec()), Value::Int(0));
            let list_html = comment_walker::wp_list_comments_args(
                ctx,
                &Value::Array(list_args),
                Some(approved),
            )
            .map_err(|e| format!("{e}"))?
            .map(s_bytes)
            .unwrap_or_default();
            ctx.hooks
                .remove("wp_list_comments_args", "wprs_ct_wlca", 20);

            // 19..22: comments_template_top_level_query_args, comments_template_query_args,
            // comments_array, comments_template
            let seen = Arc::new(Mutex::new(Vec::<String>::new()));
            ctx.hooks.add(
                "pre_option_page_comments",
                "wprs_ct_pc",
                20,
                Callback {
                    function: Arc::new(|_, _| text("1")),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "pre_option_comments_per_page",
                "wprs_ct_cpp",
                20,
                Callback {
                    function: Arc::new(|_, _| text("1")),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "pre_option_default_comments_page",
                "wprs_ct_dcp",
                20,
                Callback {
                    function: Arc::new(|_, _| text("newest")),
                    accepted_args: 1,
                },
            );
            for hook in [
                "comments_template_top_level_query_args",
                "comments_template_query_args",
                "comments_array",
            ] {
                let s = Arc::clone(&seen);
                let label = hook.to_owned();
                ctx.hooks.add(
                    hook,
                    "wprs_ct_tpl",
                    20,
                    Callback {
                        function: Arc::new(move |_, a| {
                            s.lock().unwrap().push(label.clone());
                            a.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 2,
                    },
                );
            }
            let s = Arc::clone(&seen);
            ctx.hooks.add(
                "comments_template",
                "wprs_ct_tpl",
                20,
                Callback {
                    function: Arc::new(move |_, _| {
                        s.lock().unwrap().push("comments_template".to_owned());
                        text("/dev/null")
                    }),
                    accepted_args: 1,
                },
            );
            comment_template::comments_template(ctx).map_err(|e| format!("{e}"))?;
            ctx.hooks
                .remove("pre_option_page_comments", "wprs_ct_pc", 20);
            ctx.hooks
                .remove("pre_option_comments_per_page", "wprs_ct_cpp", 20);
            ctx.hooks
                .remove("pre_option_default_comments_page", "wprs_ct_dcp", 20);
            for hook in [
                "comments_template_top_level_query_args",
                "comments_template_query_args",
                "comments_array",
                "comments_template",
            ] {
                ctx.hooks.remove(hook, "wprs_ct_tpl", 20);
            }
            let seen_hooks = seen.lock().unwrap().clone();

            Ok(json!({
                "list_html": list_html,
                "seen_hooks": seen_hooks,
            }))
        }
        other => Err(format!("unknown comment_template_hooks op: {other}")),
    }
}
