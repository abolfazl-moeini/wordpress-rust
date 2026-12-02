//! Differential check for Slice 47 (`theme:tags-core-classes-batch12`):
//! - `wp-includes/load.php` (22 remaining functions + 2 hooks)
//! - `wp-includes/block-template-utils.php` (16 remaining functions)
//! - `wp-includes/script-modules.php` (8 functions)
//! - `wp-includes/script-loader.php` (8 remaining functions)

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use wprs_hooks::load_compat::{
    is_login, require_wp_db, timer_float, timer_start, timer_stop, wp_check_php_mysql_versions,
    wp_clone, wp_favicon_request, wp_finalize_scraping_edited_file_errors,
    wp_get_active_and_valid_plugins, wp_get_active_and_valid_themes, wp_get_mu_plugins,
    wp_is_maintenance_mode_filtered, wp_load_translations_early, wp_maintenance, wp_not_installed,
    wp_set_internal_encoding, wp_set_lang_dir, wp_set_wpdb_vars, wp_skip_paused_plugins,
    wp_skip_paused_themes, wp_start_object_cache, wp_start_scraping_edited_file_errors,
};
use wprs_hooks::{Callback, HookContext};
use wprs_php::Value;
use wprs_scripts::script_loader_compat::{
    build_command_palette_inline_script, build_default_packages_inline_scripts,
    build_editor_block_styles_script, build_localize_community_events, plan_block_styles_assets,
    plan_registered_block_scripts_and_styles, should_hoist_classic_theme_block_styles,
    wp_enqueue_block_style_hooks,
};
use wprs_scripts::script_modules_api::ScriptModulesApi;
use wprs_theme::block_template_utils_compat::{
    TemplatePostInput, add_block_template_info, add_block_template_part_area_info,
    block_footer_area, block_header_area, block_template_part,
    build_block_template_object_from_post_object, build_block_template_result_from_file,
    build_block_template_result_from_post, build_block_templates_export_manifest,
    build_title_and_description_for_single_post_type_block_template,
    build_title_and_description_for_taxonomy_block_template, get_block_template_file,
    get_block_templates_files, get_block_templates_paths, get_block_theme_folders,
    inject_ignored_hooked_blocks_metadata_attributes,
};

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
    match op {
        "load_compat" => Ok(run_load_compat(ctx)),
        "block_template_utils_compat" => Ok(run_btu_compat()),
        "script_modules_api" => Ok(run_script_modules_api(ctx)),
        "script_loader_compat" => Ok(run_script_loader_compat(ctx)),
        other => Err(format!("unknown core_classes_batch12 op: {other}")),
    }
}

fn run_load_compat(ctx: &mut Ctx) -> Json {
    let site = match wprs_options::get(ctx, "siteurl", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => "http://127.0.0.1:8081".to_string(),
    };
    let req_ok =
        wp_check_php_mysql_versions("8.3.0", "7.4.0", &["json"], &["json"], true, false, "7.1.4")
            .is_ok();
    let req_bad_php =
        wp_check_php_mysql_versions("7.0.0", "7.4.0", &[], &[], true, false, "7.1.4").is_err();
    let fav_none = wp_favicon_request("/index.php").is_none();
    let fav_hit = wp_favicon_request("/favicon.ico") == Some("image/vnd.microsoft.icon");

    // Maintenance mode + enable_maintenance_mode filter
    let maint_off = wp_is_maintenance_mode_filtered(ctx, false, false, 1000, 1100, None, None);
    let maint_on_def = wp_is_maintenance_mode_filtered(ctx, true, false, 1000, 1100, None, None);
    ctx.hooks().add(
        "enable_maintenance_mode",
        "wprs_b12_maint",
        20,
        hook_cb(|_ctx, _a| Value::Bool(false), 2),
    );
    let maint_filtered = wp_is_maintenance_mode_filtered(ctx, true, false, 1000, 1100, None, None);
    ctx.hooks()
        .remove("enable_maintenance_mode", "wprs_b12_maint", 20);
    let maint_fn_off = wp_maintenance(false, false).is_none();
    let maint_fn_503 = wp_maintenance(true, false).map(|(c, h, _)| (c, h));

    // Timers
    let mut ts = 0.0;
    let ts_ok = timer_start(&mut ts, 100.0);
    let tf_ok = timer_float(100.25, 100.0) >= 0.0;
    let tstop = timer_stop(ts, 100.125, 3);
    let tstop_fmt = tstop.len() == 5 && tstop.as_bytes()[1] == b'.';

    // Lang dir, db, wpdb vars, object cache + enable_loading_object_cache_dropin
    let (lang_dir, _) = wp_set_lang_dir("/wp/wp-content", "/wp/wp-includes", false, false);
    let (db_init, _) = require_wp_db(true, false, "wp");
    let field_count = wp_set_wpdb_vars("wp_").unwrap_or(0);
    let bad_prefix = wp_set_wpdb_vars("wp-bad!").is_err();

    let mut first = true;
    ctx.hooks().add(
        "enable_loading_object_cache_dropin",
        "wprs_b12_oc",
        20,
        hook_cb(|_ctx, _a| Value::Bool(false), 1),
    );
    let (ext_blocked, glob_cnt, non_pers_cnt) = wp_start_object_cache(ctx, &mut first, true);
    ctx.hooks()
        .remove("enable_loading_object_cache_dropin", "wprs_b12_oc", 20);

    let not_inst_noop = wp_not_installed(true, false, false, &site).is_none();
    let mu_list = wp_get_mu_plugins(Path::new("/nonexistent/wprs_b12_mu"));
    let mu_all_php = mu_list.iter().all(|p| p.ends_with(".php"));
    let active_empty =
        wp_get_active_and_valid_plugins(&[], Path::new("/nonexistent"), false).is_empty();
    let skipped_p = wp_skip_paused_plugins(&["/p/a/a.php", "/p/b/b.php"], "/p", &[]);
    let themes_list = wp_get_active_and_valid_themes(
        false,
        "index.php",
        false,
        "/t/twentytwentyfive",
        "/t/twentytwentyfive",
    );
    let skipped_t = wp_skip_paused_themes(&["/t/twentytwentyfive"], &[]);

    let enc = wp_set_internal_encoding("UTF-8");
    let orig = vec![1i64];
    let mut cloned = wp_clone(&orig);
    cloned[0] = 2;

    let login_url = format!("{}/wp-login.php", site.trim_end_matches('/'));
    let is_login_front = is_login(&login_url, "/index.php");
    let is_login_yes = is_login(&login_url, "/wp-login.php");

    let mut tr_loaded = false;
    let tr_early_after_init = wp_load_translations_early(&mut tr_loaded, true);

    let (scrape_noop, _) = wp_start_scraping_edited_file_errors(None, None, None);
    let scrape_fin = wp_finalize_scraping_edited_file_errors("abc123", None, "/wp/");

    json!({
        "req": [req_ok, req_bad_php],
        "favicon": [fav_none, fav_hit],
        "maint": [maint_off, maint_on_def, maint_filtered, maint_fn_off, maint_fn_503],
        "timers": [ts_ok, tf_ok, tstop_fmt],
        "lang_ends": lang_dir.ends_with("/languages"),
        "db": [db_init, field_count, bad_prefix],
        "obj_cache": [ext_blocked, glob_cnt, non_pers_cnt],
        "not_inst_noop": not_inst_noop,
        "plugins_themes": [mu_all_php, active_empty, skipped_p.len(), themes_list.len(), skipped_t.len()],
        "enc": enc,
        "cloned": [orig[0], cloned[0]],
        "is_login": [is_login_front, is_login_yes],
        "tr_early": tr_early_after_init,
        "scrape": [scrape_noop, scrape_fin],
    })
}

fn run_btu_compat() -> Json {
    let tt5_dir = Path::new("reference/wordpress/wp-content/themes/twentytwentyfive");
    let folders = get_block_theme_folders(Some(tt5_dir));

    let part_paths = get_block_templates_paths(&tt5_dir.join("parts"));
    let mut part_basenames: Vec<String> = part_paths
        .iter()
        .filter_map(|p| {
            Path::new(p)
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
        })
        .collect();
    part_basenames.sort();

    let mut template_parts = BTreeMap::new();
    template_parts.insert(
        "header".to_string(),
        ("Header".to_string(), "header".to_string()),
    );
    template_parts.insert(
        "header-large-title".to_string(),
        ("Header with large title".to_string(), "header".to_string()),
    );
    template_parts.insert(
        "footer".to_string(),
        ("Footer".to_string(), "footer".to_string()),
    );
    template_parts.insert(
        "vertical-header".to_string(),
        ("Vertical Site Header".to_string(), "header".to_string()),
    );
    let mut custom_templates = BTreeMap::new();
    custom_templates.insert(
        "page-no-title".to_string(),
        ("Page No Title".to_string(), vec!["page".to_string()]),
    );

    let f_index = get_block_template_file(
        "wp_template",
        "index",
        "twentytwentyfive",
        tt5_dir,
        &custom_templates,
        &template_parts,
    );
    let f_header = get_block_template_file(
        "wp_template_part",
        "header",
        "twentytwentyfive",
        tt5_dir,
        &custom_templates,
        &template_parts,
    );
    let f_invalid = get_block_template_file(
        "invalid_type",
        "index",
        "twentytwentyfive",
        tt5_dir,
        &custom_templates,
        &template_parts,
    );

    let header_files = get_block_templates_files(
        "wp_template_part",
        "twentytwentyfive",
        tt5_dir,
        &[],
        &[],
        Some("header"),
        None,
        &["index"],
        &custom_templates,
        &template_parts,
    )
    .unwrap_or_default();
    let mut header_slugs: Vec<String> = header_files.iter().map(|f| f.slug.clone()).collect();
    header_slugs.sort();

    let info_item = add_block_template_info(
        wprs_theme::block_template_utils_compat::BlockTemplateFile {
            slug: "page-no-title".to_string(),
            path: String::new(),
            theme: "twentytwentyfive".to_string(),
            template_type: "wp_template".to_string(),
            title: None,
            area: None,
            post_types: None,
        },
        &custom_templates,
    );
    let part_info = add_block_template_part_area_info(
        wprs_theme::block_template_utils_compat::BlockTemplateFile {
            slug: "unknown-part".to_string(),
            path: String::new(),
            theme: "twentytwentyfive".to_string(),
            template_type: "wp_template_part".to_string(),
            title: None,
            area: None,
            post_types: None,
        },
        &template_parts,
    );

    let mut default_types = BTreeMap::new();
    default_types.insert(
        "index",
        (
            "Index",
            "Used as a fallback template for all pages when a more specific template is not defined.",
        ),
    );
    let built_file = f_index
        .as_ref()
        .map(|f| build_block_template_result_from_file(f, "wp_template", &default_types));

    let single_nf = build_title_and_description_for_single_post_type_block_template(
        "Post",
        "nonexistent-slug-b12",
        None,
        0,
    );
    let tax_uncat = build_title_and_description_for_taxonomy_block_template(
        "Category",
        "uncategorized",
        Some("Uncategorized"),
        1,
    );

    let p_in = TemplatePostInput {
        id: 5,
        post_name: "index",
        post_type: "wp_template",
        post_title: "Index",
        post_excerpt: "",
        post_content: "<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->",
        post_status: "publish",
    };
    let obj_err = build_block_template_object_from_post_object(
        &p_in,
        None,
        None,
        None,
        false,
        true,
        &["index"],
    )
    .is_err();
    let obj_ok = build_block_template_object_from_post_object(
        &p_in,
        Some("twentytwentyfive"),
        None,
        Some("theme"),
        false,
        true,
        &["index"],
    )
    .ok();
    let res_post_err =
        build_block_template_result_from_post(&p_in, None, None, None, false, false, &["index"])
            .is_err();

    let btp_missing = block_template_part(None);
    let header_html = block_header_area(f_header.as_ref().map(|_| "<header>ok</header>"));
    let footer_html = block_footer_area(Some("<footer>ok</footer>"));

    let (export_entries, export_schema) =
        build_block_templates_export_manifest(&["index"], &["header"], "7.1.4");
    let (_, inj_meta_none) = inject_ignored_hooked_blocks_metadata_attributes(
        Some("<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->"),
        false,
        "wp_template_part",
        &[],
        &[],
    );
    let (_, inj_meta_some) = inject_ignored_hooked_blocks_metadata_attributes(
        Some("<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->"),
        true,
        "wp_template_part",
        &[],
        &["plugin/b12".to_string()],
    );

    json!({
        "folders": [folders.wp_template, folders.wp_template_part],
        "part_basenames": part_basenames,
        "files": [
            f_index.as_ref().map(|f| (&f.slug, &f.theme)),
            f_header.as_ref().map(|f| (&f.slug, f.area.as_deref())),
            f_invalid.is_some(),
        ],
        "header_slugs": header_slugs,
        "info": [info_item.title, info_item.post_types, part_info.area],
        "built_file": built_file.map(|b| json!([b.id, b.slug, b.source, b.is_custom, b.title, b.has_theme_file])),
        "single_nf": [single_nf.0, single_nf.1, single_nf.2],
        "tax_uncat": [tax_uncat.0, tax_uncat.1, tax_uncat.2],
        "post_obj": [
            obj_err,
            obj_ok.map(|o| json!([o.id, o.source, o.origin, o.is_custom])),
            res_post_err,
        ],
        "areas": [btp_missing.is_empty(), !header_html.is_empty(), !footer_html.is_empty()],
        "export": [
            export_entries.contains(&"templates/index.html".to_string()),
            export_entries.contains(&"parts/header.html".to_string()),
            export_entries.contains(&"theme.json".to_string()),
            export_schema,
        ],
        "inject": [inj_meta_none, inj_meta_some],
    })
}

fn run_script_modules_api(ctx: &mut Ctx) -> Json {
    let site = match wprs_options::get(ctx, "siteurl", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => "http://127.0.0.1:8081".to_string(),
    };
    let inc = format!("{}/wp-includes", site.trim_end_matches('/'));
    let mut api = ScriptModulesApi::wp_script_modules();
    api.wp_register_script_module(
        "wprs-b12-mod",
        "http://127.0.0.1:8081/m.js",
        &[],
        Some("1.0"),
        false,
        "",
    );
    let reg_ok = api.is_registered("wprs-b12-mod");
    api.wp_enqueue_script_module("wprs-b12-mod", "", &[], None, false, "");
    let enq_ok = api.is_enqueued("wprs-b12-mod");
    let tr_ok = api.wp_set_script_module_translations("wprs-b12-mod", "wprs-dom", "/tmp");
    let tr_miss = api.wp_set_script_module_translations("wprs-b12-missing", "wprs-dom", "/tmp");
    api.wp_dequeue_script_module("wprs-b12-mod");
    let deq_ok = !api.is_enqueued("wprs-b12-mod");
    api.wp_deregister_script_module("wprs-b12-mod");
    let dereg_ok = !api.is_registered("wprs-b12-mod");

    api.wp_default_script_modules(
        &[
            ("interactivity/index.js", "1.0"),
            ("block-library/navigation/view.js", "1.0"),
            ("a11y/index.js", "1.0"),
        ],
        &inc,
        ".min",
    );
    let has_interactivity = api.is_registered("@wordpress/interactivity");
    let inter_low = api
        .get("@wordpress/interactivity")
        .is_some_and(|r| r.in_footer && r.fetchpriority == "low");
    api.wp_enqueue_block_editor_script_modules();
    let latex_enq = api.is_enqueued("@wordpress/latex-to-mathml/loader");
    api.wp_dequeue_script_module("@wordpress/latex-to-mathml/loader");

    json!({
        "lifecycle": [reg_ok, enq_ok, tr_ok, tr_miss, deq_ok, dereg_ok],
        "defaults": [has_interactivity, inter_low, latex_enq],
    })
}

fn run_script_loader_compat(ctx: &mut Ctx) -> Json {
    let site = match wprs_options::get(ctx, "siteurl", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => "http://127.0.0.1:8081".to_string(),
    };
    let rest_url = format!("{}/?rest_route=/", site.trim_end_matches('/'));
    let ajax_url = format!(
        "{}/wp-admin/admin-ajax.php?action=rest-nonce",
        site.trim_end_matches('/')
    );
    let (root_mw, nonce_mw, data_js) =
        build_default_packages_inline_scripts(&rest_url, "n1", &ajax_url, 0);

    let comm_none = build_localize_community_events(false, "n1", "g:i a").is_none();
    let (reg_styles, reg_scripts) =
        plan_registered_block_scripts_and_styles(true, true, false, false, &[]);
    let (bs_handles, bs_inline) = plan_block_styles_assets(
        true,
        &[("wprs-b12/box", Some("wprs-sh"), Some(".x{color:red}"), None)],
    );
    let ed_script =
        build_editor_block_styles_script(&[("wprs-b12/box", "fancy", "Fancy", Some(true))]);
    let style_hooks = wp_enqueue_block_style_hooks(false, true);
    let cp_script = build_command_palette_inline_script(
        false,
        Some(&[(
            "Posts <span class=\"update-plugins\">2</span>",
            "edit.php",
            &[("Add Post", "post-new.php")],
        )]),
    );
    let hoist_tt5 = should_hoist_classic_theme_block_styles(true, true, true, true);
    let hoist_classic = should_hoist_classic_theme_block_styles(false, true, true, true);

    json!({
        "inline_pkgs": [
            root_mw.contains("createRootURLMiddleware"),
            nonce_mw.contains("createNonceMiddleware"),
            data_js.contains("WP_DATA_USER_0"),
        ],
        "comm_none": comm_none,
        "reg_on_demand_empty": [reg_styles.is_empty(), reg_scripts.is_empty()],
        "bs_plan": [bs_handles.is_empty(), bs_inline.len()],
        "ed_script_has_fancy": ed_script.contains("wp.blocks.registerBlockStyle( 'wprs-b12/box', {\"name\":\"fancy\",\"label\":\"Fancy\",\"isDefault\":true} );"),
        "style_hooks": style_hooks,
        "cp_script": cp_script,
        "hoist": [hoist_tt5, hoist_classic],
    })
}
