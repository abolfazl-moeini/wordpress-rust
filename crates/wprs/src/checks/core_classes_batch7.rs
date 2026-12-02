//! Differential checks for core `wp-includes` classes (Batch 7 — 51 symbols):
//! - `Services_JSON` & `Services_JSON_Error` (17)
//! - `WP_Text_Diff_Renderer_Table` (17)
//! - `_WP_Editors` remaining (9)
//! - `wp_atom_server` (3)
//! - `WP` remaining (`init`, `main`, `register_globals`, `set_query_var`) (4)
//! - `WP_Widget::widget` (1)

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use wprs_hooks::HookContext;
use wprs_hooks::class_json::{ServicesJson, ServicesJsonEncoded, ServicesJsonError};
use wprs_hooks::class_wp_atom_server::WpAtomServer;
use wprs_hooks::class_wp_compat::{WpCompat, wp_widget_base_error};
use wprs_hooks::class_wp_text_diff_renderer_table::{LineMatch, WpTextDiffRendererTable};
use wprs_php::Value;
use wprs_scripts::class_wp_editor_compat::WpEditorsCompat;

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
        "services_json_and_atom_server" => run_services_json_and_atom_server(ctx),
        "diff_table_renderer" => run_diff_table_renderer(ctx),
        "editors_wp_widget_base" => run_editors_wp_widget_base(ctx),
        _ => Err(format!("unknown core_classes_batch7 op: {op}")),
    }
}

fn run_services_json_and_atom_server(ctx: &mut Ctx) -> Result<Json, String> {
    let dep_fns: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let dep_ctors: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let f1 = dep_fns.clone();
    let f2 = dep_ctors.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b7_df",
        20,
        hook_cb(
            move |_ctx, a| {
                f1.lock().unwrap().push(
                    a.first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default(),
                );
                Value::Null
            },
            3,
        ),
    );
    ctx.hooks().add(
        "deprecated_constructor_run",
        "wprs_b7_dc",
        20,
        hook_cb(
            move |_ctx, a| {
                f2.lock().unwrap().push(
                    a.first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default(),
                );
                Value::Null
            },
            3,
        ),
    );

    let sj = ServicesJson::services_json(ctx, 16);
    let err_obj = ServicesJsonError::services_json_error(ctx, "bad json", Some(7));
    let is_err_true = sj.is_error(ctx, &ServicesJsonEncoded::Error(err_obj));
    let is_err_false = sj.is_error(ctx, &ServicesJsonEncoded::Ok("123".into()));

    let u16_bytes = sj.utf82utf16(ctx, "é");
    let u8_back = sj.utf162utf8(ctx, &u16_bytes);
    let u16_hex: String = u16_bytes.iter().map(|b| format!("{b:02x}")).collect();

    let payload = json!({"a": 1, "b": "hi/there", "c": [true, null]});
    let enc_unsafe = match sj.encode_unsafe(ctx, &payload) {
        ServicesJsonEncoded::Ok(s) => s,
        ServicesJsonEncoded::Error(e) => e.message,
    };
    let nv = match sj.name_value(ctx, "key", &json!(42)) {
        ServicesJsonEncoded::Ok(s) => s,
        ServicesJsonEncoded::Error(e) => e.message,
    };
    let reduced = sj.reduce_string(ctx, "  /* lead */ \n// skip\n{\"x\":1} /* trail */  ");
    let decoded = sj.decode(ctx, "/* c */ {\"x\": 9, \"ok\": true}").ok();
    let slen = sj.strlen8(ctx, "café".as_bytes());
    let ssub = String::from_utf8_lossy(&sj.substr8(ctx, b"abcdef", 1, Some(3))).into_owned();

    // wp_atom_server
    let atom = WpAtomServer::new();
    atom.call(ctx, "handle_request");
    WpAtomServer::call_static(ctx, "static_call");

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b7_df", 20);
    ctx.hooks()
        .remove("deprecated_constructor_run", "wprs_b7_dc", 20);

    let dep_list = dep_fns.lock().unwrap().clone();
    let has_atom_deps = [
        dep_list
            .iter()
            .any(|s| s == "wp_atom_server::handle_request"),
        dep_list.iter().any(|s| s == "wp_atom_server::static_call"),
    ];

    Ok(json!({
        "is_err": [is_err_true, is_err_false],
        "utf": [u16_hex, u8_back],
        "enc_unsafe": enc_unsafe,
        "nv": nv,
        "reduced": reduced,
        "decoded": decoded,
        "str8": [slen, ssub],
        "dep_ctors": *dep_ctors.lock().unwrap(),
        "has_atom_deps": has_atom_deps,
    }))
}

fn run_diff_table_renderer(ctx: &mut Ctx) -> Result<Json, String> {
    let trig: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let t1 = trig.clone();
    ctx.hooks().add(
        "wp_trigger_error_always_run",
        "wprs_b7_te",
        20,
        hook_cb(
            move |_ctx, a| {
                t1.lock().unwrap().push(
                    a.first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default(),
                );
                Value::Null
            },
            3,
        ),
    );

    let mut tbl = WpTextDiffRendererTable::new(Some(true));
    let sb = tbl.start_block("hdr");
    tbl.lines(&["a"], " ");
    let cells = [
        tbl.added_line("A"),
        tbl.deleted_line("D"),
        tbl.context_line("C"),
        tbl.empty_line().to_string(),
    ];
    let rows_split = [
        tbl.added(ctx, &["<a&b>"], true),
        tbl.deleted(ctx, &["old"], true),
        tbl.context(ctx, &["same"], true),
    ];

    let tbl_inline = WpTextDiffRendererTable::new(Some(false));
    let rows_nosplit = [
        tbl_inline.added(ctx, &["add"], true),
        tbl_inline.deleted(ctx, &["del"], true),
        tbl_inline.context(ctx, &["ctx"], true),
    ];

    let diff_num = WpTextDiffRendererTable::difference(3, 10);
    let dist_same = tbl.compute_string_distance("hello", "hello");
    let dist_diff = tbl.compute_string_distance("abcd", "abxy");
    let dist_empty = tbl.compute_string_distance("", "abc");

    let (om, fm, orows, frows) =
        tbl.interleave_changed_lines(&["alpha one", "beta two"], &["alpha one!", "gamma three"]);
    let fmt_matches = |m: &BTreeMap<usize, LineMatch>| -> Vec<Json> {
        m.values()
            .map(|v| match v {
                LineMatch::Index(i) => json!(*i),
                LineMatch::NoMatch => json!("x"),
            })
            .collect()
    };

    // Compat magic methods
    let g_split = tbl.magic_get(ctx, "_show_split_view").to_bool();
    tbl.magic_set(ctx, "_diff_threshold", Value::Float(0.75));
    let g_thresh = tbl.magic_get(ctx, "_diff_threshold").to_float();
    let is_before = tbl.magic_isset(ctx, "_diff_threshold");
    tbl.magic_unset(ctx, "_diff_threshold");
    let is_after = tbl.magic_isset(ctx, "_diff_threshold");

    // Dynamic property triggers deprecation via wp_trigger_error_run
    let _ = tbl.magic_get(ctx, "no_such_prop");
    tbl.magic_set(ctx, "no_such_prop", Value::Int(1));
    let _ = tbl.magic_isset(ctx, "no_such_prop");
    tbl.magic_unset(ctx, "no_such_prop");

    ctx.hooks()
        .remove("wp_trigger_error_always_run", "wprs_b7_te", 20);

    Ok(json!({
        "sb": sb,
        "cells": cells,
        "rows_split": rows_split,
        "rows_nosplit": rows_nosplit,
        "math": [diff_num, dist_same, dist_diff, dist_empty],
        "interleave": [fmt_matches(&om), fmt_matches(&fm), orows, frows],
        "magic": [g_split, g_thresh, is_before, is_after],
        "trig": *trig.lock().unwrap(),
    }))
}

fn run_editors_wp_widget_base(ctx: &mut Ctx) -> Result<Json, String> {
    // 1. _WP_Editors remaining methods
    let mut ed = WpEditorsCompat::new();
    let mut enq_events = 0usize;
    let ev_cnt = Arc::new(Mutex::new(0usize));
    let ev_c = ev_cnt.clone();
    ctx.hooks().add(
        "wp_enqueue_editor",
        "wprs_b7_ed",
        20,
        hook_cb(
            move |_ctx, _a| {
                *ev_c.lock().unwrap() += 1;
                Value::Null
            },
            1,
        ),
    );
    ed.enqueue_scripts(ctx, true);
    enq_events += *ev_cnt.lock().unwrap();
    let scripts_enq = ed.enqueued_scripts.clone();
    let styles_enq = ed.enqueued_styles.clone();

    // enqueue_default_editor bails when did_action('wp_enqueue_editor') > 0
    let def_ed_hooks = ed.enqueue_default_editor(ctx, false);

    // editor_settings + force_uncompressed_tinymce + editor_js
    ed.editor_settings(ctx, "wprs_ed", true, true);
    let force_no_theme = ed.force_uncompressed_tinymce();
    ed.mce_settings
        .get_mut("wprs_ed")
        .unwrap()
        .insert("theme_url".into(), "http://example.com/theme.js".into());
    let force_with_theme = ed.force_uncompressed_tinymce();
    let ed_js_has_preinit = ed.editor_js(ctx).contains("tinyMCEPreInit");
    let ed_html = ed.editor(ctx, "Hello", "myed", 5, "myed");
    let ed_html_ok = ed_html.contains("id=\"wp-myed-wrap\"") && ed_html.contains("id=\"myed\"");

    // wp_link_query against a nonexistent search returns false/None
    let lq_empty = WpEditorsCompat::wp_link_query(ctx, Some("wprs_no_match_zzz_999"), 1, &[]);
    ctx.hooks().remove("wp_enqueue_editor", "wprs_b7_ed", 20);

    // 2. WP remaining methods (set_query_var, init, register_globals, main)
    let wp_fired = Arc::new(Mutex::new(0usize));
    let wf = wp_fired.clone();
    ctx.hooks().add(
        "wp",
        "wprs_b7_wp",
        20,
        hook_cb(
            move |_ctx, _a| {
                *wf.lock().unwrap() += 1;
                Value::Null
            },
            1,
        ),
    );
    let mut wp = WpCompat::new();
    wp.set_query_var("wprs_custom_qv", Value::String(b"val123".to_vec()));
    wp.query_string = "wprs_custom_qv=val123".to_string();
    wp.main(ctx, true, true);
    let qv_val = wp
        .query_vars
        .get("wprs_custom_qv")
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
    let glob_more = wp.globals.get("more").map(Value::to_int);
    ctx.hooks().remove("wp", "wprs_b7_wp", 20);

    // 3. WP_Widget::widget base message
    let base_w_err = wp_widget_base_error();

    Ok(json!({
        "editors": {
            "enq_events": enq_events,
            "scripts": scripts_enq,
            "styles": styles_enq,
            "def_hooks_after_did": def_ed_hooks.len(),
            "force_uncomp": [force_no_theme, force_with_theme],
            "js_has_preinit": ed_js_has_preinit,
            "ed_html_ok": ed_html_ok,
            "lq_empty": lq_empty.is_none(),
        },
        "wp": [qv_val, wp.did_init, glob_more, *wp_fired.lock().unwrap()],
        "widget_base": base_w_err,
    }))
}
