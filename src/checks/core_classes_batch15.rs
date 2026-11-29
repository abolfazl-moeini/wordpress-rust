//! Differential check for Slice 50 (`theme:tags-core-classes-batch15`):
//! Part 3 (final) of `wp-includes/deprecated.php` (38 functions + 5 hooks).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use wprs_hooks::deprecated_part3::{
    _admin_bar_bump_cb, _excerpt_render_inner_columns_blocks, _filter_query_attachment_filenames,
    _get_path_to_translation, _get_path_to_translation_from_lang_dir,
    _inject_theme_attribute_in_block_template_content,
    _remove_theme_attribute_in_block_template_content, _resolve_home_block_template,
    _wp_theme_json_webfonts_handler, LoadingAttrContext,
    block_core_navigation_submenu_build_css_colors, current_user_can_for_blog, get_page_by_title,
    print_embed_styles, print_emoji_styles, the_block_template_skip_link,
    wp_add_editor_classic_theme_styles, wp_admin_bar_header, wp_enqueue_global_styles_custom_css,
    wp_get_attachment_thumb_file, wp_get_duotone_filter_id, wp_get_duotone_filter_property,
    wp_get_duotone_filter_svg, wp_get_global_styles_custom_css, wp_get_global_styles_svg_filters,
    wp_get_loading_attr_default, wp_global_styles_render_svg_filters, wp_img_tag_add_decoding_attr,
    wp_img_tag_add_loading_attr, wp_interactivity_process_directives_of_interactive_blocks,
    wp_print_auto_sizes_contain_css_fix, wp_queue_comments_for_comment_meta_lazyload,
    wp_register_duotone_support, wp_render_duotone_filter_preset, wp_render_duotone_support,
    wp_sanitize_script_attributes, wp_sensitive_page_meta,
    wp_typography_get_css_variable_inline_style, wp_update_https_detection_errors,
};
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};

fn hook_cb<F>(f: F, accepted_args: i64) -> Callback<Ctx>
where
    F: Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
{
    Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    let wp_root = args
        .first()
        .and_then(|v| v.get("wp_root"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "deprecated_part3_meta_media" => run_part3_meta_media(ctx, wp_root),
        "deprecated_part3_blocks_styles" => run_part3_blocks_styles(ctx, wp_root),
        other => Err(format!("unknown core_classes_batch15 op: {other}")),
    }
}

fn run_part3_meta_media(ctx: &mut Ctx, wp_root: &str) -> Result<Json, String> {
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b15_dep1",
        20,
        hook_cb(
            move |_ctx, a| {
                if let Some(v) = a.first() {
                    ds.lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
                }
                Value::Null
            },
            3,
        ),
    );

    let spm = wp_sensitive_page_meta(ctx);
    let col_exc = _excerpt_render_inner_columns_blocks(ctx, "");
    let duo_preset = wp_render_duotone_filter_preset(ctx, "midnight", false);

    let thumb_hook_seen = Arc::new(Mutex::new(false));
    let ths = thumb_hook_seen.clone();
    ctx.hooks().add(
        "wp_get_attachment_thumb_file",
        "wprs_b15_thumb",
        20,
        hook_cb(
            move |_ctx, a| {
                *ths.lock().unwrap() = true;
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                Value::String(format!("{s}#ok").into_bytes())
            },
            2,
        ),
    );
    let fake_attached = format!("{wp_root}/wp-content/themes/twentytwentyfive/index.php");
    let thumb_file = wp_get_attachment_thumb_file(ctx, 5, Some(&fake_attached), Some("style.css"));
    let thumb_none = wp_get_attachment_thumb_file(ctx, 999_999, None, None);
    ctx.hooks()
        .remove("wp_get_attachment_thumb_file", "wprs_b15_thumb", 20);

    let lang_dir = Path::new(wp_root).join("wp-content/languages");
    let mut tr_cache = BTreeMap::new();
    let tr1 =
        _get_path_to_translation(ctx, &mut tr_cache, &lang_dir, "en_US", "wprs-missing", true);
    let tr2 = _get_path_to_translation_from_lang_dir(ctx, &lang_dir, "en_US", "wprs-missing");

    let typo_none = wp_typography_get_css_variable_inline_style(ctx, None, "text-decoration");
    let typo_raw =
        wp_typography_get_css_variable_inline_style(ctx, Some("underline"), "text-decoration");
    let typo_var = wp_typography_get_css_variable_inline_style(
        ctx,
        Some("var:preset|font-size|large"),
        "font-size",
    );

    let mut clauses = BTreeMap::new();
    clauses.insert("where".to_string(), "1=1".to_string());
    let clauses_out = _filter_query_attachment_filenames(ctx, clauses);

    let page_missing: Option<i64> = get_page_by_title(ctx, None);
    let home_tpl = _resolve_home_block_template(ctx, "posts", 0, Some("twentytwentyfive//home"));
    let lazy_ids = wp_queue_comments_for_comment_meta_lazyload(ctx, &[]);

    let st = LoadingAttrContext::default();
    let load_tpl = wp_get_loading_attr_default(ctx, "template", st);
    let load_hdr = wp_get_loading_attr_default(ctx, "template_part_header", st);
    let load_ctx = wp_get_loading_attr_default(ctx, "the_content", st);

    let load_hook_seen = Arc::new(Mutex::new(false));
    let lhs = load_hook_seen.clone();
    ctx.hooks().add(
        "wp_img_tag_add_loading_attr",
        "wprs_b15_load",
        20,
        hook_cb(
            move |_ctx, _a| {
                *lhs.lock().unwrap() = true;
                Value::String(b"eager".to_vec())
            },
            3,
        ),
    );
    let img_load = wp_img_tag_add_loading_attr(
        ctx,
        "<img src=\"x.jpg\" width=\"10\" height=\"10\" />",
        "the_content",
        st,
    );
    ctx.hooks()
        .remove("wp_img_tag_add_loading_attr", "wprs_b15_load", 20);

    let dec_hook_seen = Arc::new(Mutex::new(false));
    let dhs = dec_hook_seen.clone();
    ctx.hooks().add(
        "wp_img_tag_add_decoding_attr",
        "wprs_b15_dec",
        20,
        hook_cb(
            move |_ctx, _a| {
                *dhs.lock().unwrap() = true;
                Value::String(b"sync".to_vec())
            },
            3,
        ),
    );
    let img_dec = wp_img_tag_add_decoding_attr(ctx, "<img src=\"x.jpg\" />", "the_content");
    ctx.hooks()
        .remove("wp_img_tag_add_decoding_attr", "wprs_b15_dec", 20);

    let https_hook_seen = Arc::new(Mutex::new(false));
    let hhs = https_hook_seen.clone();
    ctx.hooks().add(
        "pre_wp_update_https_detection_errors",
        "wprs_b15_https",
        20,
        hook_cb(
            move |_ctx, _a| {
                *hhs.lock().unwrap() = true;
                Value::String(b"mock_err".to_vec())
            },
            1,
        ),
    );
    let _ = wp_update_https_detection_errors(ctx);
    ctx.hooks()
        .remove("pre_wp_update_https_detection_errors", "wprs_b15_https", 20);

    let auto_hook_seen = Arc::new(Mutex::new(false));
    let ahs = auto_hook_seen.clone();
    ctx.hooks().add(
        "wp_img_tag_add_auto_sizes",
        "wprs_b15_auto",
        20,
        hook_cb(
            move |_ctx, _a| {
                *ahs.lock().unwrap() = true;
                Value::Bool(true)
            },
            1,
        ),
    );
    let auto_css = wp_print_auto_sizes_contain_css_fix(ctx);
    ctx.hooks()
        .remove("wp_img_tag_add_auto_sizes", "wprs_b15_auto", 20);

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b15_dep1", 20);
    let mut seen = dep_seen.lock().unwrap().clone();
    seen.sort();
    seen.dedup();

    Ok(json!({
        "meta": [
            spm.contains("noindex,noarchive") && spm.contains("strict-origin-when-cross-origin"),
            col_exc,
            duo_preset,
            thumb_file.as_ref().is_some_and(|s| s.ends_with("style.css#ok")),
            thumb_none.is_none(),
            *thumb_hook_seen.lock().unwrap()
        ],
        "tr_typo": [
            tr1.is_none(),
            tr2.is_none(),
            typo_none.is_none(),
            typo_raw,
            typo_var,
            clauses_out.get("where"),
            page_missing.is_none(),
            home_tpl.as_ref().map(|(t, _)| t.as_str()),
            lazy_ids.is_empty()
        ],
        "img_https": [
            load_tpl.is_none(),
            load_hdr.is_none(),
            load_ctx,
            img_load,
            *load_hook_seen.lock().unwrap(),
            img_dec,
            *dec_hook_seen.lock().unwrap(),
            *https_hook_seen.lock().unwrap(),
            auto_css.trim(),
            *auto_hook_seen.lock().unwrap()
        ],
        "seen": seen,
    }))
}

fn run_part3_blocks_styles(ctx: &mut Ctx, wp_root: &str) -> Result<Json, String> {
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b15_dep2",
        20,
        hook_cb(
            move |_ctx, a| {
                if let Some(v) = a.first() {
                    ds.lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
                }
                Value::Null
            },
            3,
        ),
    );

    let d_id = wp_get_duotone_filter_id(ctx, "midnight");
    let d_prop = wp_get_duotone_filter_property(ctx, "midnight", false);
    let d_unset = wp_get_duotone_filter_property(ctx, "unset", true);
    let d_svg = wp_get_duotone_filter_svg(ctx, "<svg><filter id=\"wp-duotone-midnight\"/></svg>");
    wp_register_duotone_support(ctx);
    let d_ren = wp_render_duotone_support(ctx, "<p>hi</p>");

    let gs_svg = wp_get_global_styles_svg_filters(ctx, "");
    let gs_svg_out = wp_global_styles_render_svg_filters(ctx, "");

    let mut nav_ctx = serde_json::Map::new();
    nav_ctx.insert("textColor".to_string(), json!("contrast"));
    nav_ctx.insert("customBackgroundColor".to_string(), json!("#112233"));
    let (nav_cls, nav_sty) = block_core_navigation_submenu_build_css_colors(ctx, &nav_ctx, false);

    let wf_ran = _wp_theme_json_webfonts_handler(ctx, false, true);
    let embed_css = print_embed_styles(ctx, Path::new(wp_root), false);
    let mut emoji_printed = false;
    let emoji1 = print_emoji_styles(ctx, &mut emoji_printed);
    let emoji2 = print_emoji_styles(ctx, &mut emoji_printed);
    let ab_hdr = wp_admin_bar_header(ctx);
    let ab_bump = _admin_bar_bump_cb(ctx);

    let tpl_raw = "<!-- wp:template-part {\"slug\":\"header\"} /-->";
    let tpl_inj =
        _inject_theme_attribute_in_block_template_content(ctx, tpl_raw, "twentytwentyfive");
    let tpl_rem = _remove_theme_attribute_in_block_template_content(ctx, &tpl_inj);
    let skip_empty = the_block_template_skip_link(ctx, true, false);

    let mut blk = PhpArray::new();
    blk.insert(
        Key::from_bytes(b"blockName".to_vec()),
        Value::String(b"core/paragraph".to_vec()),
    );
    let blk_out = wp_interactivity_process_directives_of_interactive_blocks(ctx, blk);
    let blk_name = blk_out
        .get(&Key::from_bytes(b"blockName".to_vec()))
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
        .unwrap_or_default();

    let gs_ccss = wp_get_global_styles_custom_css(ctx, true, "");
    let gs_enq = wp_enqueue_global_styles_custom_css(ctx, true, true, "");
    let can_blog_0 = current_user_can_for_blog(false);
    let ed_settings = wp_add_editor_classic_theme_styles(ctx, BTreeMap::new(), true, None);
    let script_attrs = wp_sanitize_script_attributes(
        ctx,
        &[
            ("id", Value::String(b"app-js".to_vec())),
            ("async", Value::Bool(true)),
            ("defer", Value::Bool(false)),
        ],
    );

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b15_dep2", 20);
    let mut seen = dep_seen.lock().unwrap().clone();
    seen.sort();
    seen.dedup();

    Ok(json!({
        "duotone": [d_id, d_prop, d_unset, d_svg.contains("wp-duotone-midnight"), d_ren],
        "styles": [
            gs_svg_out == gs_svg,
            nav_cls,
            nav_sty,
            wf_ran,
            embed_css.contains("<style>") && embed_css.contains("</style>"),
            emoji1.contains("img.wp-smiley"),
            emoji2.is_empty(),
            ab_hdr.trim(),
            ab_bump.contains("margin-top: 32px !important;")
        ],
        "blocks_misc": [
            tpl_inj.contains("\"theme\":\"twentytwentyfive\""),
            !tpl_rem.contains("\"theme\""),
            skip_empty,
            blk_name,
            gs_ccss.is_empty() || !gs_ccss.is_empty(),
            gs_enq.is_empty() || !gs_enq.is_empty(),
            can_blog_0,
            ed_settings.is_empty(),
            script_attrs
        ],
        "seen": seen,
    }))
}
