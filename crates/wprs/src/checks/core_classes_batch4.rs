//! Differential checks for core `wp-includes` classes (Batch 4):
//! - `WP_Admin_Bar` (all 20 methods)
//! - `WP_Font_Face_Resolver` (`get_fonts_from_theme_json`, `get_fonts_from_style_variations`)
//! - `WP_Interactivity_API` (`print_client_interactivity_data`, `register_script_modules`,
//!   `print_router_loading_and_screen_reader_markup`, `data_wp_router_region_processor`)
//! - `WP_Widget_{Block,Custom_HTML,Recent_Comments,RSS,Text}` remaining methods.

use crate::Ctx;
use crate::interactivity_api::InteractivityApi;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::HookContext;
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::class_wp_admin_bar::{AdminBarNode, WpAdminBar};
use wprs_theme::class_wp_font_face_resolver::{
    get_fonts_from_style_variations, get_fonts_from_theme_json,
};
use wprs_theme::classic::widget_extras::{
    RssWidgetFeed, RssWidgetItem, custom_html_add_help_text, custom_html_enqueue_admin_scripts,
    custom_html_register_one, recent_comments_flush_widget_cache, recent_comments_style,
    rss_widget_render, text_widget_enqueue_admin_scripts, text_widget_enqueue_preview_scripts,
    text_widget_is_legacy_instance, text_widget_register_one,
};

fn hook_cb<F>(f: F, accepted_args: i64) -> wprs_hooks::Callback<Ctx>
where
    F: Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
{
    wprs_hooks::Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().and_then(Json::as_object);
    let op = sc
        .and_then(|o| o.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "admin_bar_full" => run_admin_bar_full(ctx),
        "font_face_and_interactivity" => run_font_face_and_interactivity(ctx),
        "widgets_batch4" => run_widgets_batch4(ctx),
        _ => Err(format!("unknown core_classes_batch4 op: {op}")),
    }
}

fn run_admin_bar_full(ctx: &mut Ctx) -> Result<Json, String> {
    let init_fired = Arc::new(Mutex::new(0usize));
    let menus_fired = Arc::new(Mutex::new(0usize));
    let dep_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let diw_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let f1 = init_fired.clone();
    let f2 = menus_fired.clone();
    let f3 = dep_calls.clone();
    let f4 = diw_calls.clone();

    ctx.hooks().add(
        "admin_bar_init",
        "wprs_ab_init",
        20,
        hook_cb(
            move |_ctx, _a| {
                *f1.lock().unwrap() += 1;
                Value::Null
            },
            1,
        ),
    );
    ctx.hooks().add(
        "add_admin_bar_menus",
        "wprs_ab_menus",
        20,
        hook_cb(
            move |_ctx, _a| {
                *f2.lock().unwrap() += 1;
                Value::Null
            },
            1,
        ),
    );
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_ab_dep",
        20,
        hook_cb(
            move |_ctx, a| {
                let name = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                f3.lock().unwrap().push(name);
                Value::Null
            },
            3,
        ),
    );
    ctx.hooks().add(
        "doing_it_wrong_run",
        "wprs_ab_diw",
        20,
        hook_cb(
            move |_ctx, a| {
                let name = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                f4.lock().unwrap().push(name);
                Value::Null
            },
            3,
        ),
    );

    let mut bar = WpAdminBar::new();
    let home_url_val = wprs_options::get(
        ctx,
        "home",
        Some(Value::String(b"http://127.0.0.1:8081".to_vec())),
    )
    .map_err(|e| e.to_string())?;
    let home_url = String::from_utf8_lossy(&home_url_val.to_string_bytes()).into_owned();
    let init_hooks = bar
        .initialize(ctx, false, &home_url, None)
        .map_err(|e| format!("{e:?}"))?;
    let menu_hooks = bar.add_menus(ctx, false, false);

    // Build nodes: top item, sub-item, nested sub-sub-item (exercises arrow),
    // group + nested group (exercises container), add_menu, remove_menu, remove_node,
    // meta merge, back-compat parent, and empty-id doing_it_wrong.
    let mut top = AdminBarNode::item("site-nav", "Site Nav");
    top.href = Some("https://example.com/".into());
    top.meta.insert(
        Key::from_bytes(b"class".to_vec()),
        Value::String(b"top-cls".to_vec()),
    );
    top.meta
        .insert(Key::from_bytes(b"tabindex".to_vec()), Value::Int(0));
    top.meta.insert(
        Key::from_bytes(b"menu_title".to_vec()),
        Value::String(b"Site Menu".to_vec()),
    );
    bar.add_node(ctx, top);

    // Merge into existing node (keep href, add title attr in meta).
    let mut top_patch = AdminBarNode {
        id: "site-nav".into(),
        ..Default::default()
    };
    top_patch.meta.insert(
        Key::from_bytes(b"title".to_vec()),
        Value::String(b"Go Home".to_vec()),
    );
    bar.add_node(ctx, top_patch);

    let mut sub = AdminBarNode::item("sub-item", "Sub Item");
    sub.parent = Some("site-nav".into());
    sub.href = Some("https://example.com/sub".into());
    sub.meta.insert(
        Key::from_bytes(b"target".to_vec()),
        Value::String(b"_blank".to_vec()),
    );
    sub.meta.insert(
        Key::from_bytes(b"rel".to_vec()),
        Value::String(b"noopener".to_vec()),
    );
    bar.add_menu(ctx, sub);

    let mut sub2 = AdminBarNode::item("sub-leaf", "Leaf");
    sub2.parent = Some("sub-item".into());
    sub2.meta.insert(
        Key::from_bytes(b"html".to_vec()),
        Value::String(b"<span class='extra'>!</span>".to_vec()),
    );
    bar.add_node(ctx, sub2);

    // Group + nested group -> container
    let mut grp1 = AdminBarNode::group("grp-outer");
    grp1.meta.insert(
        Key::from_bytes(b"class".to_vec()),
        Value::String(b"outer-cls".to_vec()),
    );
    bar.add_group(ctx, grp1);

    let mut grp2 = AdminBarNode::group("grp-inner");
    grp2.parent = Some("grp-outer".into());
    bar.add_group(ctx, grp2);

    let mut grp_item = AdminBarNode::item("grp-child", "In Group");
    grp_item.parent = Some("grp-inner".into());
    grp_item.href = Some("https://example.com/g".into());
    bar.add_node(ctx, grp_item);

    // Add & remove
    bar.add_menu(ctx, AdminBarNode::item("temp-a", "Temp A"));
    bar.remove_menu("temp-a");
    bar.add_node(ctx, AdminBarNode::item("temp-b", "Temp B"));
    bar.remove_node("temp-b");

    // Empty ID with title -> generates slug + triggers doing_it_wrong
    bar.add_node(ctx, AdminBarNode::item("", "Auto Slug"));

    let before_count = bar.get_nodes().map(|v| v.len()).unwrap_or(0);
    let merged_node = bar.get_node("site-nav");
    let merged_check = merged_node.as_ref().map(|n| {
        (
            n.title.clone(),
            n.href.clone(),
            n.meta
                .get(&Key::from_bytes(b"title".to_vec()))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
            n.meta
                .get(&Key::from_bytes(b"class".to_vec()))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
        )
    });
    let has_auto_slug = bar.get_node("auto-slug").is_some();
    let has_removed = bar.get_node("temp-a").is_some() || bar.get_node("temp-b").is_some();

    let rendered = bar
        .render(ctx, false, false)
        .map_err(|e| format!("{e:?}"))?;
    let after_bind_get = bar.get_node("site-nav").is_none();
    let after_bind_nodes = bar.get_nodes().is_none();

    // recursive_render on bound item triggers deprecated_function_run and renders item HTML
    let rec_html = bar
        .recursive_render(ctx, "grp-child", "grp-child")
        .map_err(|e| format!("{e:?}"))?;

    ctx.hooks().remove("admin_bar_init", "wprs_ab_init", 20);
    ctx.hooks()
        .remove("add_admin_bar_menus", "wprs_ab_menus", 20);
    ctx.hooks()
        .remove("deprecated_function_run", "wprs_ab_dep", 20);
    ctx.hooks().remove("doing_it_wrong_run", "wprs_ab_diw", 20);

    Ok(json!({
        "init_fired": *init_fired.lock().unwrap(),
        "menus_fired": *menus_fired.lock().unwrap(),
        "init_hook_count": init_hooks.len(),
        "menu_hook_count": menu_hooks.len(),
        "before_count": before_count,
        "merged": merged_check,
        "has_auto_slug": has_auto_slug,
        "has_removed": has_removed,
        "after_bind_null": [after_bind_get, after_bind_nodes],
        "rendered": rendered.trim(),
        "rec_html": rec_html,
        "dep_calls": *dep_calls.lock().unwrap(),
        "diw_calls": *diw_calls.lock().unwrap(),
    }))
}

fn run_font_face_and_interactivity(ctx: &mut Ctx) -> Result<Json, String> {
    // WP_Font_Face_Resolver
    let theme_fonts = get_fonts_from_theme_json(ctx).map_err(|e| format!("{e:?}"))?;
    let var_fonts = get_fonts_from_style_variations(ctx).map_err(|e| format!("{e:?}"))?;

    let summarize_fonts = |arr: &PhpArray| -> Vec<(String, usize)> {
        let mut out = Vec::new();
        for (_, group) in arr.iter() {
            if let Value::Array(faces) = group {
                let first_family = faces
                    .iter()
                    .next()
                    .and_then(|(_, f)| match f {
                        Value::Array(fa) => fa
                            .get(&Key::from_bytes(b"font-family".to_vec()))
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
                        _ => None,
                    })
                    .unwrap_or_default();
                out.push((first_family, faces.iter().count()));
            }
        }
        out
    };
    let theme_summary = summarize_fonts(&theme_fonts);
    let var_summary = summarize_fonts(&var_fonts);

    // WP_Interactivity_API remaining methods
    let dep_calls: Arc<Mutex<Vec<(String, String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let f_dep = dep_calls.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_ia_dep",
        20,
        hook_cb(
            move |_ctx, a| {
                let s = |i: usize| {
                    a.get(i)
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default()
                };
                f_dep.lock().unwrap().push((s(0), s(1), s(2)));
                Value::Null
            },
            3,
        ),
    );

    let mut api = InteractivityApi::new();
    api.self_link = b"http://127.0.0.1:8081/".to_vec();
    api.print_client_interactivity_data(ctx);
    api.register_script_modules(ctx);
    let legacy_router_markup = api.print_router_loading_and_screen_reader_markup(ctx);
    let processed_router = api.process_directives(
        ctx,
        b"<div data-wp-interactive=\"myPlugin\" data-wp-router-region=\"main\">Hello</div>",
    );
    let router_state = api.state(Some(b"core/router"), None);
    let router_has_url = router_state
        .get(&Key::from_bytes(b"url".to_vec()))
        .is_some_and(|v| !v.to_string_bytes().is_empty());

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_ia_dep", 20);

    Ok(json!({
        "theme_fonts": theme_summary,
        "var_fonts_count": var_summary.len(),
        "var_fonts_first": var_summary.first(),
        "ia_dep_calls": *dep_calls.lock().unwrap(),
        "ia_legacy_markup": legacy_router_markup,
        "ia_router_processed": String::from_utf8_lossy(&processed_router),
        "ia_router_flag": api.has_processed_router_region,
        "ia_router_has_url": router_has_url,
    }))
}

fn run_widgets_batch4(ctx: &mut Ctx) -> Result<Json, String> {
    let dep_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let f_dep = dep_calls.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_wg_dep",
        20,
        hook_cb(
            move |_ctx, a| {
                let name = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                f_dep.lock().unwrap().push(name);
                Value::Null
            },
            3,
        ),
    );

    // 1. WP_Widget_Custom_HTML: _register_one, enqueue_admin_scripts, add_help_text
    let mut ch_reg = false;
    let ch_r1 = custom_html_register_one(&mut ch_reg);
    let ch_r2 = custom_html_register_one(&mut ch_reg);
    let (ch_handle, ch_inline) = custom_html_enqueue_admin_scripts("custom_html", None);
    let site_val = wprs_options::get(
        ctx,
        "siteurl",
        Some(Value::String(b"http://127.0.0.1:8081".to_vec())),
    )
    .map_err(|e| e.to_string())?;
    let site_url = String::from_utf8_lossy(&site_val.to_string_bytes())
        .trim_end_matches('/')
        .to_string();
    let profile_url = format!("{site_url}/wp-admin/profile.php");
    let (help_id, help_title, help_content) =
        custom_html_add_help_text(ctx, true, &profile_url).map_err(|e| format!("{e:?}"))?;

    // 2. WP_Widget_Recent_Comments: recent_comments_style, flush_widget_cache
    let rc_style_on = recent_comments_style(ctx, true, "recent-comments");
    ctx.hooks().add(
        "show_recent_comments_widget_style",
        "wprs_rc_off",
        20,
        hook_cb(|_ctx, _a| Value::Bool(false), 2),
    );
    let rc_style_off = recent_comments_style(ctx, true, "recent-comments");
    ctx.hooks()
        .remove("show_recent_comments_widget_style", "wprs_rc_off", 20);
    recent_comments_flush_widget_cache(ctx);

    // 3. WP_Widget_RSS::widget (error guard, self-url guard, valid feed render)
    let home_val = wprs_options::get(
        ctx,
        "home",
        Some(Value::String(b"http://127.0.0.1:8081".to_vec())),
    )
    .map_err(|e| e.to_string())?;
    let home_url = String::from_utf8_lossy(&home_val.to_string_bytes())
        .trim_end_matches('/')
        .to_string();
    let icon_url = format!("{site_url}/wp-includes/images/rss.png");

    let mut inst_err = PhpArray::new();
    inst_err.insert(Key::from_bytes(b"error".to_vec()), Value::Bool(true));
    inst_err.insert(
        Key::from_bytes(b"url".to_vec()),
        Value::String(b"http://example.com/feed".to_vec()),
    );
    let rss_err_out = rss_widget_render(
        ctx,
        "<div class=\"w\">",
        "</div>",
        "<h2>",
        "</h2>",
        &inst_err,
        &site_url,
        &home_url,
        &icon_url,
        false,
        true,
        Err("boom".into()),
        false,
    )
    .map_err(|e| format!("{e:?}"))?;

    let mut inst_self = PhpArray::new();
    inst_self.insert(
        Key::from_bytes(b"url".to_vec()),
        Value::String(format!("{home_url}/").into_bytes()),
    );
    let rss_self_out = rss_widget_render(
        ctx,
        "<div class=\"w\">",
        "</div>",
        "<h2>",
        "</h2>",
        &inst_self,
        &site_url,
        &home_url,
        &icon_url,
        false,
        true,
        Err("boom".into()),
        false,
    )
    .map_err(|e| format!("{e:?}"))?;

    let mut inst_ok = PhpArray::new();
    inst_ok.insert(
        Key::from_bytes(b"url".to_vec()),
        Value::String(b"http://example.com/rss.xml".to_vec()),
    );
    inst_ok.insert(
        Key::from_bytes(b"title".to_vec()),
        Value::String(Vec::new()),
    );
    inst_ok.insert(Key::from_bytes(b"items".to_vec()), Value::Int(2));
    let sample_feed = RssWidgetFeed {
        title: "Sample Feed".into(),
        description: "Feed Desc".into(),
        permalink: "http://example.com/".into(),
        items: vec![
            RssWidgetItem {
                title: "Item One".into(),
                link: "http://example.com/1".into(),
                description: "Body 1".into(),
                date_formatted: None,
                author: None,
            },
            RssWidgetItem {
                title: "Item Two".into(),
                link: "http://example.com/2".into(),
                description: "Body 2".into(),
                date_formatted: None,
                author: None,
            },
        ],
    };
    let rss_ok_out = rss_widget_render(
        ctx,
        "<div class=\"w\">",
        "</div>",
        "<h2>",
        "</h2>",
        &inst_ok,
        &site_url,
        &home_url,
        &icon_url,
        false,
        true,
        Ok(sample_feed),
        false,
    )
    .map_err(|e| format!("{e:?}"))?;

    // 4. WP_Widget_Text: _register_one, enqueue_admin_scripts, enqueue_preview_scripts, is_legacy_instance
    let mut tx_reg = false;
    let tx_r1 = text_widget_register_one(&mut tx_reg, true);
    let tx_r2 = text_widget_register_one(&mut tx_reg, true);
    let (tx_handle, tx_inline) = text_widget_enqueue_admin_scripts("text");
    let (tx_prev_scripts, tx_prev_styles) = text_widget_enqueue_preview_scripts();

    let mk = |pairs: &[(&str, Value)]| {
        let mut a = PhpArray::new();
        for (k, v) in pairs {
            a.insert(Key::from_bytes(k.as_bytes().to_vec()), v.clone());
        }
        a
    };
    let legacy_checks = vec![
        text_widget_is_legacy_instance(&mk(&[("visual", Value::Bool(true))])),
        text_widget_is_legacy_instance(&mk(&[("visual", Value::Bool(false))])),
        text_widget_is_legacy_instance(&mk(&[("filter", Value::String(b"content".to_vec()))])),
        text_widget_is_legacy_instance(&mk(&[("text", Value::String(Vec::new()))])),
        text_widget_is_legacy_instance(&mk(&[("text", Value::String(b"Line 1\nLine 2".to_vec()))])),
        text_widget_is_legacy_instance(&mk(&[
            ("text", Value::String(b"Line 1\nLine 2".to_vec())),
            ("filter", Value::Bool(true)),
        ])),
        text_widget_is_legacy_instance(&mk(&[(
            "text",
            Value::String(b"<!-- comment -->hi".to_vec()),
        )])),
        text_widget_is_legacy_instance(&mk(&[(
            "text",
            Value::String(
                b"<strong>Bold</strong> and <a href=\"https://example.com\">link</a>".to_vec(),
            ),
        )])),
        text_widget_is_legacy_instance(&mk(&[(
            "text",
            Value::String(b"<div class=\"custom\">hi</div>".to_vec()),
        )])),
        text_widget_is_legacy_instance(&mk(&[(
            "text",
            Value::String(b"<a href=\"https://example.com\" target=\"_blank\">link</a>".to_vec()),
        )])),
        text_widget_is_legacy_instance(&mk(&[(
            "text",
            Value::String(b"<strong></strong>".to_vec()),
        )])),
    ];

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_wg_dep", 20);

    Ok(json!({
        "ch_reg_counts": [ch_r1.len(), ch_r2.len()],
        "ch_script": [ch_handle, ch_inline.len()],
        "ch_help": [help_id, help_title, help_content],
        "rc_styles": [rc_style_on, rc_style_off],
        "rss_err_self": [rss_err_out, rss_self_out],
        "rss_ok": rss_ok_out,
        "tx_reg_counts": [tx_r1.len(), tx_r2.len()],
        "tx_script": [tx_handle, tx_inline.len()],
        "tx_prev": [tx_prev_scripts, tx_prev_styles],
        "tx_legacy": legacy_checks,
        "dep_calls": *dep_calls.lock().unwrap(),
    }))
}
