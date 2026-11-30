//! Differential check adapter for all 21 remaining `wp-includes/post-template.php` hooks
//! (`theme:tags-post-template-hooks`).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::classic::{self, general, page_list, post_template};

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn s_val(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

fn s_bytes(b: Vec<u8>) -> String {
    String::from_utf8_lossy(&b).into_owned()
}

fn set_row_field(row: &mut wprs_query::Row, name: &str, val: &[u8]) {
    if let Some((_, slot)) = row.iter_mut().find(|(k, _)| k == name) {
        *slot = Some(val.to_vec());
    } else {
        row.push((name.to_owned(), Some(val.to_vec())));
    }
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc.get("op").and_then(Json::as_str).unwrap_or("");
    let query = ctx
        .theme
        .main
        .clone()
        .ok_or_else(|| "missing main query".to_owned())?;
    match op {
        "pt_body_titles_password" => {
            // 1. body_class
            ctx.hooks.add(
                "body_class",
                "wprs_pt_bc",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), text("wprs-custom-body"));
                        Value::Array(arr)
                    }),
                    accepted_args: 2,
                },
            );
            classic::ob_start(ctx);
            general::body_class(ctx).map_err(|e| format!("{e}"))?;
            let body_class_attr = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks.remove("body_class", "wprs_pt_bc", 20);

            // 2. protected_title_format & 3. private_title_format
            let post8 = wprs_query::cache::get_post(ctx, 8)
                .map_err(|e| format!("{e}"))?
                .ok_or_else(|| "fixture post 8 missing".to_owned())?;
            let post11 = wprs_query::cache::get_post(ctx, 11)
                .map_err(|e| format!("{e}"))?
                .ok_or_else(|| "fixture post 11 missing".to_owned())?;
            let post5 = wprs_query::cache::get_post(ctx, 5)
                .map_err(|e| format!("{e}"))?
                .ok_or_else(|| "fixture post 5 missing".to_owned())?;

            ctx.hooks.add(
                "protected_title_format",
                "wprs_pt_prot",
                20,
                Callback {
                    function: Arc::new(|_, _| text("Locked: %s")),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "private_title_format",
                "wprs_pt_priv",
                20,
                Callback {
                    function: Arc::new(|_, _| text("Secret: %s")),
                    accepted_args: 2,
                },
            );
            let prot_title = s_bytes(
                wprs_feeds::content::get_the_title(ctx, &post11).map_err(|e| e.to_string())?,
            );
            let priv_title = s_bytes(
                wprs_feeds::content::get_the_title(ctx, &post8).map_err(|e| e.to_string())?,
            );
            ctx.hooks
                .remove("protected_title_format", "wprs_pt_prot", 20);
            ctx.hooks.remove("private_title_format", "wprs_pt_priv", 20);

            // 4. post_password_required
            ctx.hooks.add(
                "post_password_required",
                "wprs_pt_ppr",
                20,
                Callback {
                    function: Arc::new(|_, a| Value::Bool(!a.first().is_some_and(Value::to_bool))),
                    accepted_args: 2,
                },
            );
            let ppr_pub = wprs_feeds::content::post_password_required(ctx, &post5);
            let ppr_prot = wprs_feeds::content::post_password_required(ctx, &post11);
            ctx.hooks
                .remove("post_password_required", "wprs_pt_ppr", 20);

            // 5. the_password_form & 6. the_password_form_incorrect_password
            ctx.hooks.add(
                "the_password_form_incorrect_password",
                "wprs_pt_ipw",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base} [BADPW]"))
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "the_password_form",
                "wprs_pt_pwf",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        let inv = a.get(2).map(s_val).unwrap_or_default();
                        text(&format!("{base}<!--PWF:{inv}-->"))
                    }),
                    accepted_args: 3,
                },
            );
            let pw_form_normal = s_bytes(
                wprs_feeds::content::password_form(ctx, &post11).map_err(|e| e.to_string())?,
            );
            let pw_form_invalid = s_bytes(
                wprs_feeds::content::password_form_with_invalid(ctx, &post11, true)
                    .map_err(|e| e.to_string())?,
            );
            ctx.hooks
                .remove("the_password_form_incorrect_password", "wprs_pt_ipw", 20);
            ctx.hooks.remove("the_password_form", "wprs_pt_pwf", 20);

            Ok(json!({
                "body_class_attr": body_class_attr,
                "prot_title": prot_title,
                "priv_title": priv_title,
                "ppr_pub": ppr_pub,
                "ppr_prot": ppr_prot,
                "pw_form_normal": pw_form_normal,
                "pw_form_invalid": pw_form_invalid,
            }))
        }
        "pt_content_excerpt_meta_guid" => {
            let post5 = wprs_query::cache::get_post(ctx, 5)
                .map_err(|e| format!("{e}"))?
                .ok_or_else(|| "fixture post 5 missing".to_owned())?;

            // 7. the_content, 8. the_content_more_link, 9. get_the_excerpt, 10. the_excerpt
            ctx.hooks.add(
                "the_content",
                "wprs_pt_tc",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}[TC]"))
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "the_content_more_link",
                "wprs_pt_ml",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}[ML]"))
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "get_the_excerpt",
                "wprs_pt_gte",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}[GTE]"))
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "the_excerpt",
                "wprs_pt_te",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}[TE]"))
                    }),
                    accepted_args: 1,
                },
            );

            let mut more_post = post5.clone();
            set_row_field(&mut more_post, "post_content", b"Before <!--more--> After");
            // On path '/' ($more = 0), get_the_content stops at <!--more--> and fires the_content_more_link.
            let saved_post = ctx.feed.post.clone();
            wprs_feeds::content::setup_postdata(ctx, &query, &more_post);
            ctx.feed.post = Some(more_post.clone());
            let raw_more = wprs_feeds::content::get_the_content_with(
                ctx,
                Some(b"Read on"),
                false,
                &more_post,
                false,
            )
            .map_err(|e| e.to_string())?;
            let content_out = s_bytes(
                wprs_feeds::content::the_content(ctx, &raw_more).map_err(|e| e.to_string())?,
            );

            let gte = s_bytes(
                wprs_feeds::content::get_the_excerpt(ctx, &post5).map_err(|e| e.to_string())?,
            );
            let te = s_bytes(
                wprs_feeds::content::the_excerpt(ctx, gte.as_bytes()).map_err(|e| e.to_string())?,
            );

            ctx.hooks.remove("the_content", "wprs_pt_tc", 20);
            ctx.hooks.remove("the_content_more_link", "wprs_pt_ml", 20);
            ctx.hooks.remove("get_the_excerpt", "wprs_pt_gte", 20);
            ctx.hooks.remove("the_excerpt", "wprs_pt_te", 20);

            // 11. wp_link_pages_args, 12. wp_link_pages_link, 13. wp_link_pages
            let mut paged_post = post5.clone();
            set_row_field(
                &mut paged_post,
                "post_content",
                b"First page<!--nextpage-->Second page",
            );
            wprs_feeds::content::setup_postdata(ctx, &query, &paged_post);
            ctx.feed.post = Some(paged_post.clone());
            ctx.hooks.add(
                "wp_link_pages_args",
                "wprs_pt_lpa",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"separator".to_vec()), text(" | "));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "wp_link_pages_link",
                "wprs_pt_lpl",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("[{base}]"))
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "wp_link_pages",
                "wprs_pt_lp",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}<!--LP-->"))
                    }),
                    accepted_args: 2,
                },
            );
            let link_pages = s_bytes(
                wprs_feeds::content::wp_link_pages(ctx, &paged_post).map_err(|e| e.to_string())?,
            );
            ctx.hooks.remove("wp_link_pages_args", "wprs_pt_lpa", 20);
            ctx.hooks.remove("wp_link_pages_link", "wprs_pt_lpl", 20);
            ctx.hooks.remove("wp_link_pages", "wprs_pt_lp", 20);

            // 14. the_guid & 15. the_meta_key
            ctx.feed.post = Some(post5.clone());
            ctx.hooks.add(
                "the_guid",
                "wprs_pt_tg",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}#tg"))
                    }),
                    accepted_args: 2,
                },
            );
            classic::ob_start(ctx);
            post_template::the_guid(ctx, &Value::Int(5)).map_err(|e| format!("{e}"))?;
            let guid_out = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks.remove("the_guid", "wprs_pt_tg", 20);

            // Temporarily seed a public postmeta key on post 5, run the_meta(), then clean up.
            let prefix = ctx.database.prefix().to_owned();
            ctx.database
                .query_rows(
                    &mut ctx.connection,
                    &format!(
                        "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES (5, 'wprs_pt_key', 'meta_val')"
                    ),
                )
                .map_err(|e| e.to_string())?;
            let _ = ctx.cache.delete(&Value::Int(5), b"post_meta");
            ctx.hooks.add(
                "the_meta_key",
                "wprs_pt_tmk",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("<!--MK-->{base}"))
                    }),
                    accepted_args: 3,
                },
            );
            classic::ob_start(ctx);
            let meta_res = post_template::the_meta(ctx);
            let meta_out = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks.remove("the_meta_key", "wprs_pt_tmk", 20);
            let _ = ctx.database.query_rows(
                &mut ctx.connection,
                &format!(
                    "DELETE FROM {prefix}postmeta WHERE post_id = 5 AND meta_key = 'wprs_pt_key' AND meta_value = 'meta_val'"
                ),
            );
            let _ = ctx.cache.delete(&Value::Int(5), b"post_meta");
            meta_res.map_err(|e| format!("{e}"))?;

            ctx.feed.post = saved_post;

            Ok(json!({
                "content_out": content_out,
                "gte": gte,
                "te": te,
                "link_pages": link_pages,
                "guid_out": guid_out,
                "meta_out": meta_out,
            }))
        }
        "pt_pages_and_revision" => {
            // 16. wp_list_pages_excludes & 17. wp_list_pages
            ctx.hooks.add(
                "wp_list_pages_excludes",
                "wprs_pt_lpe",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), Value::Int(12));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "wp_list_pages",
                "wprs_pt_wlp",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}<!--WLP-->"))
                    }),
                    accepted_args: 3,
                },
            );
            let mut lp_args = PhpArray::new();
            lp_args.insert(Key::from_bytes(b"echo".to_vec()), Value::Int(0));
            let list_pages = page_list::wp_list_pages(ctx, &Value::Array(lp_args))
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks
                .remove("wp_list_pages_excludes", "wprs_pt_lpe", 20);
            ctx.hooks.remove("wp_list_pages", "wprs_pt_wlp", 20);

            // 18. wp_page_menu_args & 19. wp_page_menu
            ctx.hooks.add(
                "wp_page_menu_args",
                "wprs_pt_pma",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(
                            Key::from_bytes(b"menu_class".to_vec()),
                            text("wprs-menu-cls"),
                        );
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "wp_page_menu",
                "wprs_pt_pm",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}<!--WPM-->"))
                    }),
                    accepted_args: 2,
                },
            );
            let mut pm_args = PhpArray::new();
            pm_args.insert(Key::from_bytes(b"echo".to_vec()), Value::Bool(false));
            let page_menu = page_list::wp_page_menu(ctx, &Value::Array(pm_args))
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks.remove("wp_page_menu_args", "wprs_pt_pma", 20);
            ctx.hooks.remove("wp_page_menu", "wprs_pt_pm", 20);

            // 20. wp_dropdown_pages
            ctx.hooks.add(
                "wp_dropdown_pages",
                "wprs_pt_ddp",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base}<!--DDP-->"))
                    }),
                    accepted_args: 3,
                },
            );
            let mut ddp_args = PhpArray::new();
            ddp_args.insert(Key::from_bytes(b"echo".to_vec()), Value::Int(0));
            let dropdown = s_bytes(
                page_list::wp_dropdown_pages(ctx, &Value::Array(ddp_args))
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("wp_dropdown_pages", "wprs_pt_ddp", 20);

            // 21. wp_post_revision_title_expanded
            ctx.hooks.add(
                "wp_post_revision_title_expanded",
                "wprs_pt_rte",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        text(&format!("{base} [RTE]"))
                    }),
                    accepted_args: 3,
                },
            );
            let rev_title = s_val(
                &post_template::wp_post_revision_title_expanded(ctx, &Value::Int(19), false)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks
                .remove("wp_post_revision_title_expanded", "wprs_pt_rte", 20);

            Ok(json!({
                "list_pages": list_pages,
                "page_menu": page_menu,
                "dropdown": dropdown,
                "rev_has_rte": rev_title.ends_with(" [RTE]"),
                "rev_has_avatar": rev_title.contains("<img "),
            }))
        }
        other => Err(format!("unknown post_template_hooks op: {other}")),
    }
}
