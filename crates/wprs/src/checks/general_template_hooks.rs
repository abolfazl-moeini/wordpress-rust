//! Differential check adapter for all 62 remaining `wp-includes/general-template.php` hooks
//! (`theme:tags-general-template-hooks`).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_scripts::deps::{DepsKind, WpDeps};
use wprs_theme::classic::{self, datetime, general, head, site, tags};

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
    let query = ctx
        .theme
        .main
        .clone()
        .ok_or_else(|| "missing main query".to_owned())?;
    match op {
        "gt_bloginfo_titles_lang" => {
            // 1. bloginfo
            ctx.hooks.add(
                "bloginfo",
                "wprs_gt_bi",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [BI]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let bi = s_bytes(
                general::get_bloginfo_filtered(ctx, "name", "display")
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("bloginfo", "wprs_gt_bi", 20);

            // 2. bloginfo_url
            ctx.hooks.add(
                "bloginfo_url",
                "wprs_gt_biu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}/biu", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 2,
                },
            );
            let biu = s_bytes(
                general::get_bloginfo_filtered(ctx, "url", "display")
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("bloginfo_url", "wprs_gt_biu", 20);

            // 3. language_attributes
            ctx.hooks.add(
                "language_attributes",
                "wprs_gt_la",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} data-la=\"1\"",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let la = s_bytes(general::get_language_attributes(ctx).map_err(|e| format!("{e}"))?);
            ctx.hooks.remove("language_attributes", "wprs_gt_la", 20);

            // 4. pre_get_document_title
            let (queried, _) = wprs_query::wp_query::get_queried_object(ctx, &query)
                .map_err(|e| format!("{e}"))?;
            ctx.hooks.add(
                "pre_get_document_title",
                "wprs_gt_pgdt",
                20,
                Callback {
                    function: Arc::new(|_, _| text("Pre Doc Title")),
                    accepted_args: 1,
                },
            );
            let pre_doc = s_bytes(
                wprs_theme::page::document_title(ctx, &query, &queried)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks
                .remove("pre_get_document_title", "wprs_gt_pgdt", 20);

            // 5. document_title_separator, 6. document_title_parts, 7. document_title
            ctx.hooks.add(
                "document_title_separator",
                "wprs_gt_dts",
                20,
                Callback {
                    function: Arc::new(|_, _| text("::")),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "document_title_parts",
                "wprs_gt_dtp",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"extra".to_vec()), text("Extra"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "document_title",
                "wprs_gt_dt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [DT]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 1,
                },
            );
            let doc_title = s_bytes(
                wprs_theme::page::document_title(ctx, &query, &queried)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks
                .remove("document_title_separator", "wprs_gt_dts", 20);
            ctx.hooks.remove("document_title_parts", "wprs_gt_dtp", 20);
            ctx.hooks.remove("document_title", "wprs_gt_dt", 20);

            // 8. single_post_title
            ctx.hooks.add(
                "single_post_title",
                "wprs_gt_spt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [SPT]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let spt = s_bytes(general::single_post_title(ctx).map_err(|e| format!("{e}"))?);
            ctx.hooks.remove("single_post_title", "wprs_gt_spt", 20);

            // 9. post_type_archive_title
            let saved_main = ctx.theme.main.clone();
            if let Some(m) = ctx.theme.main.as_mut() {
                m.flags.is_post_type_archive = true;
                m.vars
                    .insert(Key::from_bytes(b"post_type".to_vec()), text("post"));
            }
            ctx.hooks.add(
                "post_type_archive_title",
                "wprs_gt_ptat",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [PTAT:{}]",
                            a.first().map(s_val).unwrap_or_default(),
                            a.get(1).map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let ptat = general::post_type_archive_title_args(ctx, b"Arch: ", false)
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks
                .remove("post_type_archive_title", "wprs_gt_ptat", 20);
            ctx.theme.main = saved_main;

            // 10. get_the_post_type_description
            ctx.hooks.add(
                "get_the_post_type_description",
                "wprs_gt_ptd",
                20,
                Callback {
                    function: Arc::new(|_, _| text("PT Desc")),
                    accepted_args: 2,
                },
            );
            let ptd =
                s_bytes(general::get_the_post_type_description(ctx).map_err(|e| format!("{e}"))?);
            ctx.hooks
                .remove("get_the_post_type_description", "wprs_gt_ptd", 20);

            // 11. wp_title_parts, 12. wp_title
            ctx.hooks.add(
                "wp_title_parts",
                "wprs_gt_wtp",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), text("Part2"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "wp_title",
                "wprs_gt_wt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [WT]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let wt = general::wp_title(ctx, b"-", false, b"")
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks.remove("wp_title_parts", "wprs_gt_wtp", 20);
            ctx.hooks.remove("wp_title", "wprs_gt_wt", 20);

            // 13. get_template_part
            let part_log = Arc::new(Mutex::new(Vec::<String>::new()));
            let pl = Arc::clone(&part_log);
            ctx.hooks.add(
                "get_template_part",
                "wprs_gt_gtp",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let slug = a.first().map(s_val).unwrap_or_default();
                        let name = a.get(1).map(s_val).unwrap_or_default();
                        pl.lock().unwrap().push(format!("{slug}|{name}"));
                        Value::Null
                    }),
                    accepted_args: 4,
                },
            );
            let mut tp_args = PhpArray::new();
            tp_args.insert(Key::from_bytes(b"k".to_vec()), text("v"));
            let _ = tags::get_template_part(ctx, "wprs-missing-part", Some("sub"), &tp_args);
            ctx.hooks.remove("get_template_part", "wprs_gt_gtp", 20);
            let gtp = part_log.lock().unwrap().clone();

            Ok(json!({
                "bloginfo": bi,
                "bloginfo_url": biu,
                "language_attributes": la,
                "pre_doc": pre_doc,
                "doc_title": doc_title,
                "single_post_title": spt,
                "post_type_archive_title": ptat,
                "post_type_description": ptd,
                "wp_title": wt,
                "get_template_part": gtp,
            }))
        }
        "gt_dates_and_times" => {
            // 14. get_post_time
            ctx.hooks.add(
                "get_post_time",
                "wprs_gt_gpt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [GPT]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let gpt = s_val(
                &datetime::get_post_time(ctx, false, "Y-m-d", false, Some(5), true)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("get_post_time", "wprs_gt_gpt", 20);

            // 15. get_post_modified_time
            ctx.hooks.add(
                "get_post_modified_time",
                "wprs_gt_gpmt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [GPMT]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let gpmt = s_val(
                &datetime::get_post_time(ctx, true, "Y-m-d", false, Some(5), true)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks
                .remove("get_post_modified_time", "wprs_gt_gpmt", 20);

            // 16. get_the_date
            ctx.hooks.add(
                "get_the_date",
                "wprs_gt_gtd",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [GTD]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let gtd =
                s_val(&datetime::get_the_date(ctx, "Y-m-d", Some(5)).map_err(|e| format!("{e}"))?);
            ctx.hooks.remove("get_the_date", "wprs_gt_gtd", 20);

            // 17. the_date
            ctx.hooks.add(
                "the_date",
                "wprs_gt_td",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [TD]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 4,
                },
            );
            let td = datetime::the_date(ctx, "Y-m-d", b"[", b"]", false)
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks.remove("the_date", "wprs_gt_td", 20);

            // 18. get_the_time
            ctx.hooks.add(
                "get_the_time",
                "wprs_gt_gtt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [GTT]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let gtt =
                s_val(&datetime::get_the_time(ctx, "H:i", Some(5)).map_err(|e| format!("{e}"))?);
            ctx.hooks.remove("get_the_time", "wprs_gt_gtt", 20);

            // 19. the_time
            ctx.hooks.add(
                "the_time",
                "wprs_gt_tt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [TT]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            classic::ob_start(ctx);
            datetime::the_time(ctx, "H:i").map_err(|e| format!("{e}"))?;
            let tt = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks.remove("the_time", "wprs_gt_tt", 20);

            // 20. get_the_modified_date
            ctx.hooks.add(
                "get_the_modified_date",
                "wprs_gt_gtmd",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [GTMD]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let gtmd = s_val(
                &datetime::get_the_modified_date(ctx, "Y-m-d", Some(5))
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks
                .remove("get_the_modified_date", "wprs_gt_gtmd", 20);

            // 21. the_modified_date
            ctx.hooks.add(
                "the_modified_date",
                "wprs_gt_tmd",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [TMD]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 4,
                },
            );
            let tmd = datetime::the_modified_date(ctx, "Y-m-d", b"[", b"]", false)
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks.remove("the_modified_date", "wprs_gt_tmd", 20);

            // 22. get_the_modified_time
            ctx.hooks.add(
                "get_the_modified_time",
                "wprs_gt_gtmt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [GTMT]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            let gtmt = s_val(
                &datetime::get_the_modified_time(ctx, "H:i", Some(5))
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks
                .remove("get_the_modified_time", "wprs_gt_gtmt", 20);

            // 23. the_modified_time
            ctx.hooks.add(
                "the_modified_time",
                "wprs_gt_tmt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [TMT]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            classic::ob_start(ctx);
            datetime::the_modified_time(ctx, "H:i").map_err(|e| format!("{e}"))?;
            let tmt = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks.remove("the_modified_time", "wprs_gt_tmt", 20);

            // 24. the_weekday
            ctx.hooks.add(
                "the_weekday",
                "wprs_gt_tw",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [TW]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 1,
                },
            );
            classic::ob_start(ctx);
            datetime::the_weekday(ctx).map_err(|e| format!("{e}"))?;
            let tw = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks.remove("the_weekday", "wprs_gt_tw", 20);

            // 25. the_weekday_date
            ctx.hooks.add(
                "the_weekday_date",
                "wprs_gt_twd",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [TWD]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 3,
                },
            );
            classic::ob_start(ctx);
            datetime::the_weekday_date(ctx, b"[", b"]").map_err(|e| format!("{e}"))?;
            let twd = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks.remove("the_weekday_date", "wprs_gt_twd", 20);

            Ok(json!({
                "get_post_time": gpt,
                "get_post_modified_time": gpmt,
                "get_the_date": gtd,
                "the_date": td,
                "get_the_time": gtt,
                "the_time": tt,
                "get_the_modified_date": gtmd,
                "the_modified_date": tmd,
                "get_the_modified_time": gtmt,
                "the_modified_time": tmt,
                "the_weekday": tw,
                "the_weekday_date": twd,
            }))
        }
        "gt_search_login_register" => {
            // 26. get_search_query
            ctx.hooks.add(
                "get_search_query",
                "wprs_gt_gsq",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [GSQ]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 1,
                },
            );
            let gsq = s_bytes(general::get_search_query(ctx, true).map_err(|e| format!("{e}"))?);
            ctx.hooks.remove("get_search_query", "wprs_gt_gsq", 20);

            // 27. the_search_query
            ctx.hooks.add(
                "the_search_query",
                "wprs_gt_tsq",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [TSQ]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 1,
                },
            );
            classic::ob_start(ctx);
            general::the_search_query(ctx).map_err(|e| format!("{e}"))?;
            let tsq = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks.remove("the_search_query", "wprs_gt_tsq", 20);

            // 28. pre_get_search_form, 29. search_form_args, 30. search_form_format, 31. get_search_form
            let sf_pre = Arc::new(Mutex::new(false));
            let sfp = Arc::clone(&sf_pre);
            ctx.hooks.add(
                "pre_get_search_form",
                "wprs_gt_pgsf",
                20,
                Callback {
                    function: Arc::new(move |_, _| {
                        *sfp.lock().unwrap() = true;
                        Value::Null
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "search_form_args",
                "wprs_gt_sfa",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"aria_label".to_vec()), text("Site Search"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "search_form_format",
                "wprs_gt_sff",
                20,
                Callback {
                    function: Arc::new(|_, _| text("xhtml")),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "get_search_form",
                "wprs_gt_gsf",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}<!--SF-->",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let mut sf_args = PhpArray::new();
            sf_args.insert(Key::from_bytes(b"echo".to_vec()), Value::Bool(false));
            let sf_html = general::get_search_form_value(ctx, sf_args)
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks.remove("pre_get_search_form", "wprs_gt_pgsf", 20);
            ctx.hooks.remove("search_form_args", "wprs_gt_sfa", 20);
            ctx.hooks.remove("search_form_format", "wprs_gt_sff", 20);
            ctx.hooks.remove("get_search_form", "wprs_gt_gsf", 20);
            let sf_pre_fired = *sf_pre.lock().unwrap();

            // 32. login_form_defaults, 33. login_form_top, 34. login_form_middle, 35. login_form_bottom
            ctx.hooks.add(
                "login_form_defaults",
                "wprs_gt_lfd",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"label_log_in".to_vec()), text("Sign In"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "login_form_top",
                "wprs_gt_lft",
                20,
                Callback {
                    function: Arc::new(|_, _| text("<!--TOP-->")),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "login_form_middle",
                "wprs_gt_lfm",
                20,
                Callback {
                    function: Arc::new(|_, _| text("<!--MID-->")),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "login_form_bottom",
                "wprs_gt_lfb",
                20,
                Callback {
                    function: Arc::new(|_, _| text("<!--BOT-->")),
                    accepted_args: 2,
                },
            );
            let mut lf_args = PhpArray::new();
            lf_args.insert(Key::from_bytes(b"echo".to_vec()), Value::Bool(false));
            lf_args.insert(
                Key::from_bytes(b"redirect".to_vec()),
                text("http://example.test/go"),
            );
            let login_form = wprs_theme::loginout::wp_login_form(ctx, lf_args)
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks.remove("login_form_defaults", "wprs_gt_lfd", 20);
            ctx.hooks.remove("login_form_top", "wprs_gt_lft", 20);
            ctx.hooks.remove("login_form_middle", "wprs_gt_lfm", 20);
            ctx.hooks.remove("login_form_bottom", "wprs_gt_lfb", 20);

            // 36. loginout
            let siteurl = wprs_options::get(ctx, "siteurl", None)
                .map_err(|e| format!("{e}"))?
                .to_string_bytes();
            ctx.hooks.add(
                "loginout",
                "wprs_gt_lo",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}<!--LO-->",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 1,
                },
            );
            let loginout = s_bytes(
                wprs_theme::loginout::wp_loginout(ctx, &siteurl, b"", false)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("loginout", "wprs_gt_lo", 20);

            // 37. logout_url
            ctx.hooks.add(
                "logout_url",
                "wprs_gt_lou",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "http://example.test/out?r={}",
                            a.get(1).map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let logout_url = s_bytes(crate::login::wp_logout_url(ctx, b"/bye")?);
            ctx.hooks.remove("logout_url", "wprs_gt_lou", 20);

            // 38. lostpassword_url
            ctx.hooks.add(
                "lostpassword_url",
                "wprs_gt_lpu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}&lp=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let lostpassword_url = s_bytes(crate::login::wp_lostpassword_url(ctx)?);
            ctx.hooks.remove("lostpassword_url", "wprs_gt_lpu", 20);

            // 39. register_url
            ctx.hooks.add(
                "register_url",
                "wprs_gt_ru",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}&ru=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 1,
                },
            );
            let register_url = s_bytes(site::wp_registration_url(ctx).map_err(|e| format!("{e}"))?);
            ctx.hooks.remove("register_url", "wprs_gt_ru", 20);

            // 40. register
            ctx.hooks.add(
                "register",
                "wprs_gt_reg",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}<!--REG-->",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 1,
                },
            );
            let register = site::wp_register(ctx, b"<li>", b"</li>", false)
                .map_err(|e| format!("{e}"))?
                .map(s_bytes)
                .unwrap_or_default();
            ctx.hooks.remove("register", "wprs_gt_reg", 20);

            Ok(json!({
                "get_search_query": gsq,
                "the_search_query": tsq,
                "sf_pre_fired": sf_pre_fired,
                "search_form": sf_html,
                "login_form": login_form,
                "loginout": loginout,
                "logout_url": logout_url,
                "lostpassword_url": lostpassword_url,
                "register_url": register_url,
                "register": register,
            }))
        }
        "gt_archives_calendar_generator" => {
            // 41. wp_get_archives_args, 42. getarchives_where, 43. getarchives_join, 44. get_archives_link
            ctx.hooks.add(
                "wp_get_archives_args",
                "wprs_gt_wgaa",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"type".to_vec()), text("yearly"));
                        arr.insert(Key::from_bytes(b"limit".to_vec()), Value::Int(1));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "getarchives_where",
                "wprs_gt_gaw",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} AND ID > 0",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "getarchives_join",
                "wprs_gt_gaj",
                20,
                Callback {
                    function: Arc::new(|_, _| text(" ")),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "get_archives_link",
                "wprs_gt_gal",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}<!--AL-->",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 7,
                },
            );
            let mut arch_args = PhpArray::new();
            arch_args.insert(Key::from_bytes(b"echo".to_vec()), Value::Int(0));
            let archives = s_bytes(
                wprs_theme::archives::wp_get_archives_args(ctx, arch_args)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("wp_get_archives_args", "wprs_gt_wgaa", 20);
            ctx.hooks.remove("getarchives_where", "wprs_gt_gaw", 20);
            ctx.hooks.remove("getarchives_join", "wprs_gt_gaj", 20);
            ctx.hooks.remove("get_archives_link", "wprs_gt_gal", 20);

            // 45. get_calendar_args, 46. get_calendar
            ctx.hooks.add(
                "get_calendar_args",
                "wprs_gt_gca",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"initial".to_vec()), Value::Bool(false));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "get_calendar",
                "wprs_gt_gc",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}<!--CAL-->",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let calendar = s_bytes(
                wprs_theme::calendar::get_calendar_default(ctx).map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("get_calendar_args", "wprs_gt_gca", 20);
            ctx.hooks.remove("get_calendar", "wprs_gt_gc", 20);

            // 47. wp_generator_type, 48. the_generator
            ctx.hooks.add(
                "wp_generator_type",
                "wprs_gt_wgt",
                20,
                Callback {
                    function: Arc::new(|_, _| text("comment")),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "the_generator",
                "wprs_gt_tg",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}<!--GEN-->",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            classic::ob_start(ctx);
            site::wp_generator(ctx).map_err(|e| format!("{e}"))?;
            let generator = s_bytes(classic::ob_get_clean(ctx).unwrap_or_default());
            ctx.hooks.remove("wp_generator_type", "wprs_gt_wgt", 20);
            ctx.hooks.remove("the_generator", "wprs_gt_tg", 20);

            Ok(json!({
                "archives": archives,
                "calendar": calendar,
                "generator": generator,
            }))
        }
        "gt_head_footer_editor_admin" => {
            // 49. wp_head, 50. wp_body_open, 51. wp_footer, 52. wp_meta
            let actions_log = Arc::new(Mutex::new(Vec::<String>::new()));
            for hook_name in ["wp_head", "wp_body_open", "wp_footer", "wp_meta"] {
                let log = Arc::clone(&actions_log);
                let label = hook_name.to_owned();
                ctx.hooks.add(
                    hook_name,
                    "wprs_gt_act",
                    20,
                    Callback {
                        function: Arc::new(move |_, _| {
                            log.lock().unwrap().push(label.clone());
                            Value::Null
                        }),
                        accepted_args: 0,
                    },
                );
            }
            classic::ob_start(ctx);
            head::wp_head(ctx).map_err(|e| format!("{e}"))?;
            head::wp_body_open(ctx).map_err(|e| format!("{e}"))?;
            head::wp_footer(ctx).map_err(|e| format!("{e}"))?;
            crate::vars::wp_meta(ctx);
            let _ = classic::ob_get_clean(ctx);
            for hook_name in ["wp_head", "wp_body_open", "wp_footer", "wp_meta"] {
                ctx.hooks.remove(hook_name, "wprs_gt_act", 20);
            }
            let actions = actions_log.lock().unwrap().clone();

            // 53. wp_resource_hints
            ctx.hooks.add(
                "wp_resource_hints",
                "wprs_gt_wrh",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        if a.get(1).map(s_val).as_deref() == Some("preconnect") {
                            let next = arr.iter().count() as i64;
                            arr.insert(Key::Int(next), text("https://cdn.example.test"));
                        }
                        Value::Array(arr)
                    }),
                    accepted_args: 2,
                },
            );
            let hints = s_bytes(crate::general_template::wp_resource_hints(ctx)?);
            ctx.hooks.remove("wp_resource_hints", "wprs_gt_wrh", 20);

            // 54. wp_preload_resources
            ctx.hooks.add(
                "wp_preload_resources",
                "wprs_gt_wpr",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let mut item = PhpArray::new();
                        item.insert(
                            Key::from_bytes(b"href".to_vec()),
                            text("https://cdn.example.test/a.css"),
                        );
                        item.insert(Key::from_bytes(b"as".to_vec()), text("style"));
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), Value::Array(item));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let preloads = s_bytes(crate::general_template::wp_preload_resources(ctx)?);
            ctx.hooks.remove("wp_preload_resources", "wprs_gt_wpr", 20);

            // 55. wp_required_field_indicator, 56. wp_required_field_message
            ctx.hooks.add(
                "wp_required_field_indicator",
                "wprs_gt_rfi",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}!", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "wp_required_field_message",
                "wprs_gt_rfm",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{} [RFM]",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 1,
                },
            );
            let req_msg =
                s_bytes(general::wp_required_field_message(ctx).map_err(|e| format!("{e}"))?);
            ctx.hooks
                .remove("wp_required_field_indicator", "wprs_gt_rfi", 20);
            ctx.hooks
                .remove("wp_required_field_message", "wprs_gt_rfm", 20);

            // 57. wp_admin_css_uri
            ctx.hooks.add(
                "wp_admin_css_uri",
                "wprs_gt_acu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}&acu=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let admin_css_uri = s_bytes(crate::general_template::wp_admin_css_uri(ctx, "login")?);
            ctx.hooks.remove("wp_admin_css_uri", "wprs_gt_acu", 20);

            // 58. wp_admin_css
            ctx.hooks.add(
                "wp_admin_css",
                "wprs_gt_ac",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}<!--AC-->",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let mut styles = WpDeps::new(DepsKind::Styles);
            let admin_css = s_bytes(crate::script_loader::wp_admin_css(
                ctx,
                &mut styles,
                "wprs-unregistered",
                true,
                false,
            )?);
            ctx.hooks.remove("wp_admin_css", "wprs_gt_ac", 20);

            // 59. user_can_richedit, 60. wp_default_editor
            let server = crate::vars::Server::default();
            let globals = crate::vars::Globals {
                pagenow: b"index.php".to_vec(),
                is_lynx: false,
                is_gecko: false,
                is_win_ie: false,
                is_mac_ie: false,
                is_opera: false,
                is_ns4: false,
                is_safari: false,
                is_chrome: Value::Bool(false),
                is_iphone: false,
                is_ie: false,
                is_edge: false,
                is_apache: false,
                is_iis: false,
                is_iis7: false,
                is_nginx: false,
                is_caddy: false,
                chrome_frame_header: false,
            };
            ctx.hooks.add(
                "user_can_richedit",
                "wprs_gt_ucr",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(true)),
                    accepted_args: 1,
                },
            );
            let richedit = crate::vars::user_can_richedit(ctx, &server, &globals, 0)?.to_bool();
            ctx.hooks.remove("user_can_richedit", "wprs_gt_ucr", 20);

            ctx.hooks.add(
                "wp_default_editor",
                "wprs_gt_wde",
                20,
                Callback {
                    function: Arc::new(|_, _| text("html")),
                    accepted_args: 1,
                },
            );
            let default_editor = s_val(&crate::vars::wp_default_editor(
                ctx,
                &server,
                &globals,
                0,
                &[],
            )?);
            ctx.hooks.remove("wp_default_editor", "wprs_gt_wde", 20);

            // 61. wp_code_editor_settings, 62. wp_enqueue_code_editor
            let ce_flag = Arc::new(Mutex::new(String::new()));
            let cef = Arc::clone(&ce_flag);
            ctx.hooks.add(
                "wp_code_editor_settings",
                "wprs_gt_ces",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"wprs_flag".to_vec()), text("yes"));
                        Value::Array(arr)
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "wp_enqueue_code_editor",
                "wprs_gt_ece",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let v = match a.first() {
                            Some(Value::Array(m)) => m
                                .get(&Key::from_bytes(b"wprs_flag".to_vec()))
                                .map(s_val)
                                .unwrap_or_default(),
                            _ => String::new(),
                        };
                        *cef.lock().unwrap() = v;
                        Value::Null
                    }),
                    accepted_args: 1,
                },
            );
            let mut scripts = WpDeps::new(DepsKind::Scripts);
            let mut ce_styles = WpDeps::new(DepsKind::Styles);
            let mut ce_args = PhpArray::new();
            ce_args.insert(Key::from_bytes(b"type".to_vec()), text("text/css"));
            let ce_res = crate::script_loader::wp_enqueue_code_editor(
                ctx,
                &mut scripts,
                &mut ce_styles,
                &ce_args,
            )?;
            ctx.hooks
                .remove("wp_code_editor_settings", "wprs_gt_ces", 20);
            ctx.hooks
                .remove("wp_enqueue_code_editor", "wprs_gt_ece", 20);
            let ce_has_flag = match ce_res {
                Value::Array(ref m) => m
                    .get(&Key::from_bytes(b"wprs_flag".to_vec()))
                    .map(s_val)
                    .unwrap_or_default(),
                _ => String::new(),
            };
            let ce_action_flag = ce_flag.lock().unwrap().clone();

            Ok(json!({
                "actions": actions,
                "hints": hints,
                "preloads": preloads,
                "req_msg": req_msg,
                "admin_css_uri": admin_css_uri,
                "admin_css": admin_css,
                "richedit": richedit,
                "default_editor": default_editor,
                "ce_has_flag": ce_has_flag,
                "ce_action_flag": ce_action_flag,
            }))
        }
        other => Err(format!("unknown general_template_hooks op: {other}")),
    }
}
