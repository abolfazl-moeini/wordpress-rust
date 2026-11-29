//! Differential check adapter for all 31 single-site `wp-includes/link-template.php` hooks
//! (`theme:tags-link-template-hooks`).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_formatting::smilies::SmiliesContext;
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::classic::{self, comment_template, general, post};
use wprs_theme::{comments, link_echo, posts_links};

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
        "lt_core_urls" => {
            // 1. set_url_scheme
            ctx.hooks.add(
                "set_url_scheme",
                "wprs_lt_sus",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}#sus", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 3,
                },
            );
            let sus = s_bytes(crate::login::set_url_scheme(
                ctx,
                b"http://example.test/a",
                Some("https"),
            )?);
            ctx.hooks.remove("set_url_scheme", "wprs_lt_sus", 20);

            // 2. site_url
            ctx.hooks.add(
                "site_url",
                "wprs_lt_su",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?su=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 4,
                },
            );
            let su = s_bytes(crate::login::site_url(ctx, "/s", Some("http"))?);
            ctx.hooks.remove("site_url", "wprs_lt_su", 20);

            // 3. home_url
            ctx.hooks.add(
                "home_url",
                "wprs_lt_hu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?hu=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 4,
                },
            );
            let hu = s_bytes(
                wprs_feeds::links::home_url(ctx, b"/h", text("http"))
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("home_url", "wprs_lt_hu", 20);

            // 4. admin_url
            ctx.hooks.add(
                "admin_url",
                "wprs_lt_au",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?au=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 4,
                },
            );
            let au = s_bytes(
                wprs_feeds::links::admin_url(ctx, b"index.php").map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("admin_url", "wprs_lt_au", 20);

            // 5. includes_url
            ctx.hooks.add(
                "includes_url",
                "wprs_lt_iu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?iu=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let iu = s_bytes(ctx.includes_url(b"js/a.js"));
            ctx.hooks.remove("includes_url", "wprs_lt_iu", 20);

            // 6. content_url
            ctx.hooks.add(
                "content_url",
                "wprs_lt_cu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?cu=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let cu = s_bytes(crate::login::content_url(ctx, "uploads/a.png")?);
            ctx.hooks.remove("content_url", "wprs_lt_cu", 20);

            // 7. user_admin_url
            ctx.hooks.add(
                "user_admin_url",
                "wprs_lt_uau",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?uau=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let uau = s_bytes(crate::login::user_admin_url(ctx, "profile.php", "admin")?);
            ctx.hooks.remove("user_admin_url", "wprs_lt_uau", 20);

            // 8. self_admin_url
            ctx.hooks.add(
                "self_admin_url",
                "wprs_lt_sau",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?sau=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let sau = s_bytes(crate::login::self_admin_url(ctx, "tools.php", "admin")?);
            ctx.hooks.remove("self_admin_url", "wprs_lt_sau", 20);

            // 9. parent_theme_file_uri
            ctx.hooks.add(
                "parent_theme_file_uri",
                "wprs_lt_ptfu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?ptfu=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let ptfu = s_bytes(crate::login::get_parent_theme_file_uri(ctx, "style.css")?);
            ctx.hooks
                .remove("parent_theme_file_uri", "wprs_lt_ptfu", 20);

            // 10. theme_file_uri
            ctx.hooks.add(
                "theme_file_uri",
                "wprs_lt_tfu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?tfu=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let tfu = s_bytes(crate::login::get_theme_file_uri(ctx, "style.css")?);
            ctx.hooks.remove("theme_file_uri", "wprs_lt_tfu", 20);

            // 11. wp_internal_hosts
            ctx.hooks.add(
                "wp_internal_hosts",
                "wprs_lt_ih",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), text("cdn.example.test"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let internal_cdn = wprs_formatting::rel::is_internal_link(
                ctx,
                b"https://cdn.example.test/x",
                &mut |c| wprs_feeds::links::home_url(c, b"", Value::Null),
            )
            .map_err(|e| format!("{e}"))?;
            let internal_ext = wprs_formatting::rel::is_internal_link(
                ctx,
                b"https://other.example.test/x",
                &mut |c| wprs_feeds::links::home_url(c, b"", Value::Null),
            )
            .map_err(|e| format!("{e}"))?;
            ctx.hooks.remove("wp_internal_hosts", "wprs_lt_ih", 20);

            // 12. privacy_policy_url, 13. the_privacy_policy_link
            ctx.hooks.add(
                "privacy_policy_url",
                "wprs_lt_ppu",
                20,
                Callback {
                    function: Arc::new(|_, _| text("http://example.test/privacy")),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "the_privacy_policy_link",
                "wprs_lt_ppl",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "<a href=\"{}\">Policy</a>",
                            a.get(1).map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let ppu = s_bytes(
                general::privacy_policy_url(ctx)
                    .map_err(|e| format!("{e}"))?
                    .0,
            );
            let ppl = s_bytes(
                general::get_the_privacy_policy_link(ctx, "[", "]").map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("privacy_policy_url", "wprs_lt_ppu", 20);
            ctx.hooks
                .remove("the_privacy_policy_link", "wprs_lt_ppl", 20);

            Ok(json!({
                "set_url_scheme": sus,
                "site_url": su,
                "home_url": hu,
                "admin_url": au,
                "includes_url": iu,
                "content_url": cu,
                "user_admin_url": uau,
                "self_admin_url": sau,
                "parent_theme_file_uri": ptfu,
                "theme_file_uri": tfu,
                "internal_cdn": internal_cdn,
                "internal_ext": internal_ext,
                "privacy_policy_url": ppu,
                "the_privacy_policy_link": ppl,
            }))
        }
        "lt_edit_delete_shortlink" => {
            let prev_user = ctx.current_user;
            ctx.current_user = 1;
            let res = (|| -> Result<Json, String> {
                // 14. get_edit_post_link, 15. edit_post_link
                ctx.hooks.add(
                    "get_edit_post_link",
                    "wprs_lt_gepl",
                    20,
                    Callback {
                        function: Arc::new(|_, a| {
                            text(&format!(
                                "{}&gepl=1",
                                a.first().map(s_val).unwrap_or_default()
                            ))
                        }),
                        accepted_args: 3,
                    },
                );
                ctx.hooks.add(
                    "edit_post_link",
                    "wprs_lt_epl",
                    20,
                    Callback {
                        function: Arc::new(|_, a| {
                            text(&format!(
                                "{}<!--EPL-->",
                                a.first().map(s_val).unwrap_or_default()
                            ))
                        }),
                        accepted_args: 3,
                    },
                );
                let gepl = post::get_edit_post_link(ctx)
                    .map_err(|e| format!("{e}"))?
                    .map(s_bytes)
                    .unwrap_or_default();
                classic::ob_start(ctx);
                post::edit_post_link(ctx, b"Edit", b"[", b"]").map_err(|e| format!("{e}"))?;
                let epl = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
                ctx.hooks.remove("get_edit_post_link", "wprs_lt_gepl", 20);
                ctx.hooks.remove("edit_post_link", "wprs_lt_epl", 20);

                // 16. get_delete_post_link
                let post5 = wprs_query::cache::get_post(ctx, 5)
                    .map_err(|e| format!("{e}"))?
                    .ok_or_else(|| "fixture post 5 missing".to_owned())?;
                ctx.hooks.add(
                    "get_delete_post_link",
                    "wprs_lt_gdpl",
                    20,
                    Callback {
                        function: Arc::new(|_, a| {
                            let id = a.get(1).map(Value::to_int).unwrap_or(0);
                            let force = a.get(2).is_some_and(Value::to_bool);
                            text(&format!(
                                "http://example.test/del?id={id}&f={}",
                                i32::from(force)
                            ))
                        }),
                        accepted_args: 3,
                    },
                );
                let gdpl = crate::link_template::get_delete_post_link(ctx, &post5, false)?
                    .map(s_bytes)
                    .unwrap_or_default();
                ctx.hooks.remove("get_delete_post_link", "wprs_lt_gdpl", 20);

                // 17. get_edit_bookmark_link
                ctx.hooks.add(
                    "get_edit_bookmark_link",
                    "wprs_lt_gebl",
                    20,
                    Callback {
                        function: Arc::new(|_, a| {
                            text(&format!(
                                "{}&gebl=1",
                                a.first().map(s_val).unwrap_or_default()
                            ))
                        }),
                        accepted_args: 2,
                    },
                );
                let gebl = crate::link_template::get_edit_bookmark_link(ctx, 7)?
                    .map(s_bytes)
                    .unwrap_or_default();
                ctx.hooks
                    .remove("get_edit_bookmark_link", "wprs_lt_gebl", 20);

                // 18. edit_comment_link
                let comment1 = comments::get_comment(ctx, 1)
                    .map_err(|e| format!("{e}"))?
                    .ok_or_else(|| "fixture comment 1 missing".to_owned())?;
                ctx.hooks.add(
                    "edit_comment_link",
                    "wprs_lt_ecl",
                    20,
                    Callback {
                        function: Arc::new(|_, a| {
                            text(&format!(
                                "{}<!--ECL-->",
                                a.first().map(s_val).unwrap_or_default()
                            ))
                        }),
                        accepted_args: 3,
                    },
                );
                classic::ob_start(ctx);
                comment_template::edit_comment_link(ctx, &comment1, b"EditC", b"[", b"]")
                    .map_err(|e| format!("{e}"))?;
                let ecl = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
                ctx.hooks.remove("edit_comment_link", "wprs_lt_ecl", 20);

                // 19. pre_get_shortlink
                ctx.hooks.add(
                    "pre_get_shortlink",
                    "wprs_lt_pgs",
                    20,
                    Callback {
                        function: Arc::new(|_, _| text("http://example.test/pre-short")),
                        accepted_args: 4,
                    },
                );
                let pre_sl = s_bytes(
                    wprs_theme::page::wp_get_shortlink(ctx, 5, "post", true, None)
                        .map_err(|e| format!("{e}"))?,
                );
                ctx.hooks.remove("pre_get_shortlink", "wprs_lt_pgs", 20);

                // 20. get_shortlink, 21. the_shortlink
                ctx.hooks.add(
                    "get_shortlink",
                    "wprs_lt_gs",
                    20,
                    Callback {
                        function: Arc::new(|_, a| {
                            text(&format!(
                                "{}&sl=1",
                                a.first().map(s_val).unwrap_or_default()
                            ))
                        }),
                        accepted_args: 4,
                    },
                );
                ctx.hooks.add(
                    "the_shortlink",
                    "wprs_lt_ts",
                    20,
                    Callback {
                        function: Arc::new(|_, a| {
                            text(&format!(
                                "{}<!--TS-->",
                                a.first().map(s_val).unwrap_or_default()
                            ))
                        }),
                        accepted_args: 4,
                    },
                );
                classic::ob_start(ctx);
                link_echo::the_shortlink(ctx, "Short", "<", ">").map_err(|e| format!("{e}"))?;
                let the_sl = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
                ctx.hooks.remove("get_shortlink", "wprs_lt_gs", 20);
                ctx.hooks.remove("the_shortlink", "wprs_lt_ts", 20);

                Ok(json!({
                    "get_edit_post_link": gepl,
                    "edit_post_link": epl,
                    "get_delete_post_link": gdpl,
                    "get_edit_bookmark_link": gebl,
                    "edit_comment_link": ecl,
                    "pre_shortlink": pre_sl,
                    "the_shortlink": the_sl,
                }))
            })();
            ctx.current_user = prev_user;
            res
        }
        "lt_avatar_hooks" => {
            // 22. get_avatar_comment_types
            ctx.hooks.add(
                "get_avatar_comment_types",
                "wprs_lt_gact",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), text("pingback"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let pingback_allowed = comments::is_avatar_comment_type(ctx, b"pingback");
            let trackback_allowed = comments::is_avatar_comment_type(ctx, b"trackback");
            ctx.hooks
                .remove("get_avatar_comment_types", "wprs_lt_gact", 20);

            // 23. pre_get_avatar_data
            ctx.hooks.add(
                "pre_get_avatar_data",
                "wprs_lt_pgad",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(
                            Key::from_bytes(b"url".to_vec()),
                            text("https://example.test/pre.png"),
                        );
                        Value::Array(arr)
                    }),
                    accepted_args: 2,
                },
            );
            let pre_av = comments::get_avatar_data(ctx, &Value::Int(1), PhpArray::new())
                .map_err(|e| format!("{e}"))?;
            let pre_url = pre_av
                .get(&Key::from_bytes(b"url".to_vec()))
                .map(s_val)
                .unwrap_or_default();
            ctx.hooks.remove("pre_get_avatar_data", "wprs_lt_pgad", 20);

            // 24. get_avatar_url, 25. get_avatar_data
            ctx.hooks.add(
                "get_avatar_url",
                "wprs_lt_gau",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}&au=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            ctx.hooks.add(
                "get_avatar_data",
                "wprs_lt_gad",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let u = arr
                            .get(&Key::from_bytes(b"url".to_vec()))
                            .map(s_val)
                            .unwrap_or_default();
                        arr.insert(Key::from_bytes(b"url".to_vec()), text(&format!("{u}&ad=1")));
                        Value::Array(arr)
                    }),
                    accepted_args: 2,
                },
            );
            let mut av_args = PhpArray::new();
            av_args.insert(Key::from_bytes(b"size".to_vec()), Value::Int(64));
            let av = comments::get_avatar_data(ctx, &text("alice@example.test"), av_args)
                .map_err(|e| format!("{e}"))?;
            let av_url = av
                .get(&Key::from_bytes(b"url".to_vec()))
                .map(s_val)
                .unwrap_or_default();
            let av_found = av
                .get(&Key::from_bytes(b"found_avatar".to_vec()))
                .is_some_and(Value::to_bool);
            ctx.hooks.remove("get_avatar_url", "wprs_lt_gau", 20);
            ctx.hooks.remove("get_avatar_data", "wprs_lt_gad", 20);

            Ok(json!({
                "pingback_allowed": pingback_allowed,
                "trackback_allowed": trackback_allowed,
                "pre_url": pre_url,
                "av_url": av_url,
                "av_found": av_found,
            }))
        }
        "lt_posts_pagination" => {
            let saved_main = ctx.theme.main.clone();
            if let Some(m) = ctx.theme.main.as_mut() {
                m.max_num_pages = 3;
                m.vars
                    .insert(Key::from_bytes(b"paged".to_vec()), Value::Int(2));
            }
            // 26. next_posts_link_attributes, 27. previous_posts_link_attributes
            ctx.hooks.add(
                "next_posts_link_attributes",
                "wprs_lt_npla",
                20,
                Callback {
                    function: Arc::new(|_, _| text("class=\"next-link\"")),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "previous_posts_link_attributes",
                "wprs_lt_ppla",
                20,
                Callback {
                    function: Arc::new(|_, _| text("class=\"prev-link\"")),
                    accepted_args: 1,
                },
            );
            let next_posts = posts_links::get_next_posts_link(ctx, Some("Next"), 3)
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            let prev_posts = posts_links::get_previous_posts_link(ctx, Some("Prev"))
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks
                .remove("next_posts_link_attributes", "wprs_lt_npla", 20);
            ctx.hooks
                .remove("previous_posts_link_attributes", "wprs_lt_ppla", 20);

            // 28. the_posts_pagination_args, 29. navigation_markup_template
            ctx.hooks.add(
                "the_posts_pagination_args",
                "wprs_lt_tppa",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"class".to_vec()), text("custom-pag"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "navigation_markup_template",
                "wprs_lt_nmt",
                20,
                Callback {
                    function: Arc::new(|_, _| {
                        text("<nav class=\"nav %1$s\" aria-label=\"%4$s\"><h3>%2$s</h3><div>%3$s</div></nav>")
                    }),
                    accepted_args: 2,
                },
            );
            let pagination = s_bytes(
                post::get_the_posts_pagination(ctx, PhpArray::new()).map_err(|e| format!("{e}"))?,
            );
            ctx.hooks
                .remove("the_posts_pagination_args", "wprs_lt_tppa", 20);
            ctx.hooks
                .remove("navigation_markup_template", "wprs_lt_nmt", 20);
            ctx.theme.main = saved_main;

            Ok(json!({
                "next_posts": next_posts,
                "prev_posts": prev_posts,
                "pagination": pagination,
            }))
        }
        "lt_comments_pagination" => {
            // 30. previous_comments_link_attributes, 31. next_comments_link_attributes
            ctx.hooks.add(
                "previous_comments_link_attributes",
                "wprs_lt_pcla",
                20,
                Callback {
                    function: Arc::new(|_, _| text("class=\"prev-c\"")),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "next_comments_link_attributes",
                "wprs_lt_ncla",
                20,
                Callback {
                    function: Arc::new(|_, _| text("class=\"next-c\"")),
                    accepted_args: 1,
                },
            );
            let prev_c = comments::get_previous_comments_link(ctx, Some("Older"), Some(2))
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            let next_c = comments::get_next_comments_link(ctx, Some("Newer"), 3, Some(1))
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks
                .remove("previous_comments_link_attributes", "wprs_lt_pcla", 20);
            ctx.hooks
                .remove("next_comments_link_attributes", "wprs_lt_ncla", 20);

            Ok(json!({
                "prev_comments": prev_c,
                "next_comments": next_c,
            }))
        }
        other => Err(format!("unknown link_template_hooks op: {other}")),
    }
}
