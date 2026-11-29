//! Differential probes for 42 hooks across `class-wp.php` (4),
//! `class-wp-widget.php` (4), `widgets.php` (1), and the 12 core widget
//! classes in `wp-includes/widgets/` (33).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_model::widget_hooks as wh;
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
        "wp_and_widget_base_hooks" => wp_and_widget_base_hooks(ctx),
        "core_widgets_hooks" => core_widgets_hooks(ctx),
        other => Err(format!("unknown widget_wp_hooks op: {other}")),
    }
}

fn wp_and_widget_base_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let hooks: &[(&str, i64)] = &[
        ("query_string", 1),
        ("wp_headers", 2),
        ("send_headers", 1),
        ("wp", 1),
        ("widgets_init", 0),
        ("widget_display_callback", 3),
        ("widget_update_callback", 4),
        ("widget_form_callback", 2),
        ("in_widget_form", 3),
    ];

    for &(hook, nargs) in hooks {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "ww_b",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    if hook == "wp_headers" {
                        let mut arr = match a.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"X-WPRS-WP".to_vec()), text("1"));
                        return Value::Array(arr);
                    }
                    if hook == "widget_update_callback" {
                        return Value::Bool(false);
                    }
                    a.first().cloned().unwrap_or(Value::Null)
                },
                nargs,
            ),
        );
    }

    let wp = wprs_query::wp::Wp::default();
    let qs = wp.build_query_string_filtered(ctx, "p=5");
    let hdrs = wp.send_headers_hooks(ctx, PhpArray::new());
    let has_hdr = hdrs.get_bytes(b"X-WPRS-WP").map(s).as_deref() == Some("1");
    wp.dispatch_wp_action(ctx);

    wh::widgets_init_action(ctx);
    let (_, upd, _) = wh::wp_widget_callback_hooks(
        ctx,
        &Value::Null,
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
    );

    for &(hook, _) in hooks {
        ctx.hooks.remove(hook, "ww_b", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "qs": qs,
        "has_hdr": has_hdr,
        "upd_false": matches!(upd, Value::Bool(false)),
        "fired": uniq,
    }))
}

fn core_widgets_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let title_bases: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    {
        let f = Arc::clone(&fired);
        let bases = Arc::clone(&title_bases);
        ctx.hooks.add(
            "widget_title",
            "cw_t",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("widget_title".to_owned());
                    if let Some(b) = a.get(2) {
                        bases.lock().unwrap().push(s(b));
                    }
                    let t = a.first().map(s).unwrap_or_default();
                    text(&format!("{t} [WT]"))
                },
                3,
            ),
        );
    }

    let hooks: &[(&str, i64)] = &[
        ("navigation_widgets_format", 1),
        ("widget_archives_dropdown_args", 2),
        ("widget_archives_args", 2),
        ("show_recent_comments_widget_style", 2),
        ("widget_comments_args", 2),
        ("widget_text", 3),
        ("widget_text_content", 3),
        ("the_editor_content", 2),
        ("widget_nav_menu_args", 4),
        ("widget_custom_html_content", 3),
        ("widget_meta_poweredby", 2),
        ("widget_pages_args", 2),
        ("widget_posts_args", 2),
        ("rss_widget_feed_link", 2),
        ("widget_block_content", 3),
    ];
    for &(hook, nargs) in hooks {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "cw_h",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_owned());
                    match hook {
                        "widget_meta_poweredby" => text("<li>PoweredByHook</li>"),
                        "rss_widget_feed_link" => text("https://feed.example/rss"),
                        "widget_block_content" => {
                            let c = a.first().map(s).unwrap_or_default();
                            text(&format!("{c}<!--BLK-->"))
                        }
                        "widget_custom_html_content" => {
                            let c = a.first().map(s).unwrap_or_default();
                            text(&format!("{c}<!--CH-->"))
                        }
                        _ => a.first().cloned().unwrap_or(Value::Null),
                    }
                },
                nargs,
            ),
        );
    }

    let empty = PhpArray::new();
    let _ = wh::widget_archives_hooks(ctx, "Arch", &empty);
    let (show_style, _) = wh::widget_recent_comments_hooks(ctx, "RC", &empty);
    let _ = wh::widget_text_hooks(ctx, "Txt", "Hello", &empty, &Value::Null);
    let _ = wh::widget_nav_menu_hooks(ctx, "Nav", &empty);
    let (_, ch_out) = wh::widget_custom_html_hooks(ctx, "CH", "<p>hi</p>", &empty, &Value::Null);
    let (_, powered) = wh::widget_meta_hooks(ctx, "Meta", &empty);
    let _ = wh::widget_pages_hooks(ctx, "Pages", &empty);
    let _ = wh::widget_recent_posts_hooks(ctx, "Posts", &empty);
    let (_, rss_link) = wh::widget_rss_hooks(ctx, "RSS", "https://example.com/feed", &empty);
    let blk_out = wh::widget_block_hooks(ctx, "<p>block</p>", &empty, &Value::Null);
    let _ = wh::widget_calendar_search_hooks(ctx, "Cal", "Search", &empty);

    ctx.hooks.remove("widget_title", "cw_t", 10);
    for &(hook, _) in hooks {
        ctx.hooks.remove(hook, "cw_h", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    let mut uniq_bases = title_bases.lock().unwrap().clone();
    uniq_bases.sort();
    uniq_bases.dedup();

    Ok(json!({
        "show_style": show_style,
        "powered": powered,
        "rss_link": rss_link,
        "ch_tagged": ch_out.contains("<!--CH-->"),
        "blk_tagged": blk_out.contains("<!--BLK-->"),
        "title_bases": uniq_bases,
        "fired": uniq,
    }))
}
