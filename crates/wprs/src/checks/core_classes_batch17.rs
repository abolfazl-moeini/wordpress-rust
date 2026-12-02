//! Differential check for Slice 52 (`theme:tags-core-classes-batch17`):
//! 12 standalone `wp-includes/` files brought to 100% (52 functions).

use crate::Ctx;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use wprs_hooks::core_runtime_compat::{
    _block_bindings_pattern_overrides_get_value, _block_bindings_post_data_get_value,
    _block_bindings_post_meta_get_value, _get_component_from_parsed_url_array,
    _load_remote_block_patterns, _load_remote_featured_patterns, _maybe_update_themes,
    _register_block_bindings_pattern_overrides_source, _register_block_bindings_post_data_source,
    _register_block_bindings_post_meta_source, _register_core_block_patterns_and_categories,
    _register_remote_theme_patterns, _register_theme_block_patterns, _wp_cron,
    _wp_get_iframed_editor_assets, _wp_http_get_object, _wp_translate_php_url_constant_to_key,
    BUILD_ROUTES_REGISTRY, ClassicThemeSupports, RuntimeObjectCache, allowed_http_request_hosts,
    block_editor_rest_api_preload, cache_javascript_headers, dead_db, do_enclose, do_favicon,
    get_block_editor_settings, get_block_editor_theme_styles,
    get_classic_theme_supports_block_editor_settings, get_default_block_editor_settings,
    ms_allowed_http_request_hosts, wp, wp_cache_add_non_persistent_groups, wp_cache_close,
    wp_cache_flush_runtime, wp_cache_init, wp_cache_reset, wp_clean_update_cache, wp_cron,
    wp_filter_wp_template_unique_post_slug, wp_get_http_headers,
    wp_get_post_content_block_attributes, wp_get_translation_updates, wp_get_update_data,
    wp_http_supports, wp_maybe_auto_update, wp_ob_end_flush_all,
    wp_register_font_library_page_routes, wp_register_font_library_wp_admin_page_routes,
    wp_register_options_connectors_page_routes,
    wp_register_options_connectors_wp_admin_page_routes, wp_register_page_routes,
    wp_schedule_update_checks, wp_scheduled_delete, wp_set_unique_slug_on_create_template_part,
};
use wprs_hooks::{Callback, HookContext};
use wprs_php::Value;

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
        "http_cache_update_cron" => run_http_cache_update_cron(ctx),
        "templates_bindings_editor" => run_templates_bindings_editor(ctx, wp_root),
        "functions_patterns_routes" => run_functions_patterns_routes(ctx, wp_root),
        other => Err(format!("unknown core_classes_batch17 op: {other}")),
    }
}

fn get_opt_str(ctx: &mut Ctx, key: &str) -> String {
    match wprs_options::get(ctx, key, None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => String::new(),
    }
}

fn site_host_only(siteurl: &str) -> String {
    let rest = siteurl.split_once("://").map(|(_, r)| r).unwrap_or(siteurl);
    let authority = rest.split('/').next().unwrap_or(rest);
    authority.split(':').next().unwrap_or(authority).to_string()
}

fn run_http_cache_update_cron(ctx: &mut Ctx) -> Result<Json, String> {
    let siteurl = get_opt_str(ctx, "siteurl");
    let host = site_host_only(&siteurl);

    // 1. wp-includes/http.php (6)
    let h1 = _wp_http_get_object();
    let h2 = _wp_http_get_object();
    let http_same = std::ptr::eq(h1, h2) && h1.class_name == "WP_Http";
    let sup_empty = wp_http_supports(&BTreeMap::new(), &[], None);
    let sup_ssl_list = wp_http_supports(&BTreeMap::new(), &["ssl"], None);
    let sup_https = wp_http_supports(&BTreeMap::new(), &[], Some("https://example.com/"));
    let allow_true = allowed_http_request_hosts(ctx, true, "other.example", &host);
    let allow_site = allowed_http_request_hosts(ctx, false, &host, &host);
    let allow_other = allowed_http_request_hosts(ctx, false, "other.example", &host);
    let mut ms_cache = BTreeMap::new();
    let ms_ext =
        ms_allowed_http_request_hosts(true, "other.example", None, &mut ms_cache, |_| false);
    let url_keys: Vec<Json> = [0, 1, 2, 3, 4, 5, 6, 7, 99]
        .iter()
        .map(|&c| match _wp_translate_php_url_constant_to_key(c) {
            Some(s) => Json::String(s.to_string()),
            None => Json::Bool(false),
        })
        .collect();
    let mut parts = BTreeMap::new();
    parts.insert("scheme".to_string(), json!("https"));
    parts.insert("host".to_string(), json!("example.com"));
    parts.insert("port".to_string(), json!(8443));
    parts.insert("path".to_string(), json!("/a/b"));
    let comp_all = _get_component_from_parsed_url_array(Some(&parts), -1);
    let comp_host = _get_component_from_parsed_url_array(Some(&parts), 1);
    let comp_port = _get_component_from_parsed_url_array(Some(&parts), 2);
    let comp_query = _get_component_from_parsed_url_array(Some(&parts), 6);
    let comp_false = _get_component_from_parsed_url_array(None, -1);

    // 2. wp-includes/cache.php (5)
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b17_dep",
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
    let mut cache = RuntimeObjectCache::default();
    wp_cache_init(&mut cache);
    cache.set("k1", json!("v1"), "g1");
    let before_flush = cache.get("k1", "g1").cloned().unwrap_or(json!(false));
    let flush_ok = wp_cache_flush_runtime(&mut cache);
    let after_flush = cache.get("k1", "g1").cloned().unwrap_or(json!(false));
    let close_ok = wp_cache_close();
    wp_cache_add_non_persistent_groups(&["wprs_np"]);
    wp_cache_reset(ctx, &mut cache);
    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b17_dep", 20);
    let cache_deps = dep_seen.lock().unwrap().clone();

    // 3. wp-includes/update.php (6)
    ctx.hooks().add(
        "automatic_updater_disabled",
        "wprs_b17_auto",
        20,
        hook_cb(|_ctx, _a| Value::Bool(true), 1),
    );
    let auto_ran = wp_maybe_auto_update(ctx);
    ctx.hooks()
        .remove("automatic_updater_disabled", "wprs_b17_auto", 20);

    let mut transients = BTreeMap::new();
    transients.insert(
        "update_plugins".to_string(),
        json!({
            "response": { "a/a.php": {}, "b/b.php": {} },
            "translations": [{ "type": "plugin", "slug": "demo", "language": "fr_FR" }]
        }),
    );
    transients.insert(
        "update_themes".to_string(),
        json!({
            "response": { "t1": {} },
            "translations": []
        }),
    );
    let trans_updates = wp_get_translation_updates(&transients);
    let upd_data_anon = wp_get_update_data(ctx, false, false, false, &transients, false);
    let upd_data_admin = wp_get_update_data(ctx, true, true, false, &transients, false);
    let maybe_themes_fresh = _maybe_update_themes(Some(1_700_000_000), 1_700_000_100);
    let sched_installing = wp_schedule_update_checks(true, &[]);
    let sched_empty = wp_schedule_update_checks(false, &[]);
    let cleaned = wp_clean_update_cache(ctx);

    // 4. wp-includes/cron.php (2)
    let cron_hooked = wp_cron(ctx, false);
    let has_shutdown_cron = !matches!(
        ctx.hooks().has("shutdown", Some("_wp_cron"), None),
        Value::Bool(false) | Value::Null
    );
    ctx.hooks().remove("shutdown", "_wp_cron", 10);
    let cron_self_uri = _wp_cron(
        "/wp-cron.php?doing_wp_cron=1",
        false,
        &BTreeMap::new(),
        1_700_000_000.0,
    )
    .unwrap_or(-1);
    let mut future = BTreeMap::new();
    future.insert(2_500_000_000, vec!["wprs_future".to_string()]);
    let cron_future = _wp_cron("/", false, &future, 1_700_000_000.0).unwrap_or(-1);

    Ok(json!({
        "http": {
            "same": http_same,
            "supports": [sup_empty, sup_ssl_list, sup_https],
            "allowed_hosts": [allow_true, allow_site, allow_other, ms_ext],
            "url_keys": url_keys,
            "comp": [comp_all, comp_host, comp_port, comp_query, comp_false],
        },
        "cache": {
            "before_flush": before_flush,
            "flush_ok": flush_ok,
            "after_flush": after_flush,
            "close_ok": close_ok,
            "deps": cache_deps,
        },
        "update": {
            "auto_ran": auto_ran,
            "trans_count": trans_updates.len(),
            "anon": upd_data_anon,
            "admin": upd_data_admin,
            "maybe_themes_fresh": maybe_themes_fresh,
            "sched_installing": sched_installing,
            "sched_empty": sched_empty,
            "cleaned": cleaned,
        },
        "cron": {
            "hooked": cron_hooked == "hooked_shutdown",
            "has_shutdown": has_shutdown_cron,
            "self_uri": cron_self_uri,
            "future": cron_future,
        },
    }))
}

fn run_templates_bindings_editor(ctx: &mut Ctx, wp_root: &str) -> Result<Json, String> {
    let siteurl = get_opt_str(ctx, "siteurl");
    let stylesheet = get_opt_str(ctx, "stylesheet");
    let admin_url = format!("{}/wp-admin/", siteurl.trim_end_matches('/'));
    let wp_root_path = Path::new(wp_root);

    // 5. wp-includes/theme-templates.php (2)
    let (tp_slug_pub, tp_theme_pub) = wp_set_unique_slug_on_create_template_part(
        "publish",
        "hello-world",
        true,
        &stylesheet,
        "abc",
    );
    let slug_post_pass = wp_filter_wp_template_unique_post_slug(None, "my-slug", "post", &[]);
    let slug_tpl_new =
        wp_filter_wp_template_unique_post_slug(None, "unique-wprs-tpl", "wp_template", &[]);
    let slug_tpl_override = wp_filter_wp_template_unique_post_slug(
        Some("overridden-wprs-tpl"),
        "orig-slug",
        "wp_template_part",
        &[],
    );

    // 6-8. wp-includes/block-bindings/* (6)
    let pm_src = _register_block_bindings_post_meta_source();
    let pd_src = _register_block_bindings_post_data_source();
    let po_src = _register_block_bindings_pattern_overrides_source();

    let empty_args = Map::new();
    let pm_empty =
        _block_bindings_post_meta_get_value(&empty_args, Some(1), true, false, false, true, None);
    let mut pm_prot_args = Map::new();
    pm_prot_args.insert("key".to_string(), json!("_edit_lock"));
    let pm_prot =
        _block_bindings_post_meta_get_value(&pm_prot_args, Some(1), true, false, true, true, None);

    let p1 = crate::post_template::get_post(ctx, &Value::Int(1))
        .map_err(|e| format!("{e:?}"))?
        .ok_or_else(|| "post 1 not found".to_string())?;
    let date_iso = wprs_theme::classic::datetime::get_the_date(ctx, "c", Some(1))
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
        .unwrap_or_default();
    let date_ts = wprs_theme::classic::datetime::get_the_date(ctx, "U", Some(1))
        .map(|v| v.to_int())
        .unwrap_or(0);
    let mod_iso = wprs_theme::classic::datetime::get_the_modified_date(ctx, "c", Some(1))
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
        .unwrap_or_default();
    let mod_ts = wprs_theme::classic::datetime::get_the_modified_date(ctx, "U", Some(1))
        .map(|v| v.to_int())
        .unwrap_or(0);
    let post1_link = match wprs_feeds::permalinks::get_permalink(ctx, &p1) {
        Ok(u) => wprs_theme::classic::general::esc_url(ctx, &u)
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned()),
        _ => None,
    };

    let mut pd_date_args = Map::new();
    pd_date_args.insert("field".to_string(), json!("date"));
    let pd_date = _block_bindings_post_data_get_value(
        &pd_date_args,
        "core/paragraph",
        None,
        Some(1),
        true,
        false,
        &date_iso,
        date_ts,
        &mod_iso,
        mod_ts,
        post1_link.as_deref(),
    );
    let mut pd_mod_args = Map::new();
    pd_mod_args.insert("field".to_string(), json!("modified"));
    let pd_mod = _block_bindings_post_data_get_value(
        &pd_mod_args,
        "core/paragraph",
        None,
        Some(1),
        true,
        false,
        &date_iso,
        date_ts,
        &mod_iso,
        mod_ts,
        post1_link.as_deref(),
    );
    let mut pd_link_args = Map::new();
    pd_link_args.insert("field".to_string(), json!("link"));
    let pd_link = _block_bindings_post_data_get_value(
        &pd_link_args,
        "core/navigation-link",
        Some(1),
        None,
        true,
        false,
        &date_iso,
        date_ts,
        &mod_iso,
        mod_ts,
        post1_link.as_deref(),
    );
    let pd_empty = _block_bindings_post_data_get_value(
        &empty_args,
        "core/paragraph",
        None,
        Some(1),
        true,
        false,
        &date_iso,
        date_ts,
        &mod_iso,
        mod_ts,
        post1_link.as_deref(),
    );

    let po_val = _block_bindings_pattern_overrides_get_value(
        &json!({ "metadata": { "name": "hero-title" } }),
        &json!({ "pattern/overrides": { "hero-title": { "content": "Custom Heading" } } }),
        "content",
    );
    let po_miss = _block_bindings_pattern_overrides_get_value(&json!({}), &json!({}), "content");

    // 9. wp-includes/block-editor.php (7)
    let supports = ClassicThemeSupports::default();
    let classic_supports = get_classic_theme_supports_block_editor_settings(&supports);
    let theme_dir = wp_root_path.join(format!("wp-content/themes/{stylesheet}"));
    let is_block_theme = theme_dir.join("templates/index.html").is_file()
        || theme_dir.join("block-templates/index.html").is_file();
    let theme_styles = get_block_editor_theme_styles(false, &[], &theme_dir, "");
    let post_content_attrs_no_id = wp_get_post_content_block_attributes(is_block_theme, 0, None);
    let def_settings = get_default_block_editor_settings(
        ctx,
        &supports,
        0,
        "large",
        wp_root_path,
        &admin_url,
        false,
    );
    let iframed_seen = Arc::new(Mutex::new(false));
    let ifs = iframed_seen.clone();
    ctx.hooks().add(
        "enqueue_block_assets",
        "wprs_b17_iframe",
        20,
        hook_cb(
            move |_ctx, _a| {
                *ifs.lock().unwrap() = true;
                Value::Null
            },
            1,
        ),
    );
    let iframed = _wp_get_iframed_editor_assets(ctx);
    ctx.hooks()
        .remove("enqueue_block_assets", "wprs_b17_iframe", 20);
    let mut custom = Map::new();
    custom.insert("wprsCustomFlag".to_string(), json!(42));
    let editor_settings = get_block_editor_settings(
        ctx,
        &custom,
        false,
        &supports,
        is_block_theme,
        false,
        false,
        wp_root_path,
        &admin_url,
    );
    let preload_empty = block_editor_rest_api_preload(ctx, &[], false);
    let preload_norm = block_editor_rest_api_preload(
        ctx,
        &[json!("wp/v2/types"), json!(["wp/v2/settings", "OPTIONS"])],
        false,
    );

    Ok(json!({
        "templates": {
            "pub_noop": [tp_slug_pub, tp_theme_pub],
            "slug_post": slug_post_pass,
            "slug_tpl_new": slug_tpl_new,
            "slug_tpl_override": slug_tpl_override,
        },
        "bindings": {
            "sources": [pm_src, pd_src, po_src],
            "post_meta": [pm_empty, pm_prot],
            "post_data": [pd_date, pd_mod, pd_link, pd_empty],
            "pattern_overrides": [po_val, po_miss],
        },
        "editor": {
            "classic_keys": classic_supports.keys().cloned().collect::<Vec<_>>(),
            "theme_styles_empty": theme_styles.is_empty(),
            "post_content_no_id": post_content_attrs_no_id,
            "def_image_default": def_settings.get("imageDefaultSize").cloned().unwrap_or(Json::Null),
            "def_image_sizes": def_settings.get("imageSizes").cloned().unwrap_or(Json::Null),
            "def_dashboard_link": def_settings.get("__experimentalDashboardLink").cloned().unwrap_or(Json::Null),
            "def_has_default_styles": def_settings
                .get("defaultEditorStyles")
                .and_then(Json::as_array)
                .map(|a| !a.is_empty())
                .unwrap_or(false),
            "iframed_hook_fired": *iframed_seen.lock().unwrap(),
            "iframed_has_keys": iframed.get("styles").is_some() && iframed.get("scripts").is_some(),
            "settings_custom": editor_settings.get("wprsCustomFlag").cloned().unwrap_or(Json::Null),
            "settings_autosave": editor_settings.get("localAutosaveInterval").cloned().unwrap_or(Json::Null),
            "settings_block_theme": editor_settings.get("__unstableIsBlockBasedTheme").cloned().unwrap_or(Json::Null),
            "settings_can_edit_css": editor_settings.get("canEditCSS").cloned().unwrap_or(Json::Null),
            "preload_empty": preload_empty,
            "preload_norm": preload_norm,
        },
    }))
}

fn run_functions_patterns_routes(ctx: &mut Ctx, wp_root: &str) -> Result<Json, String> {
    let siteurl = get_opt_str(ctx, "siteurl");
    let stylesheet = get_opt_str(ctx, "stylesheet");
    let includes_url = format!("{}/wp-includes/", siteurl.trim_end_matches('/'));
    let wp_root_path = Path::new(wp_root);

    // 10. wp-includes/functions.php (8)
    let enclose_missing = do_enclose(ctx, Some("https://example.com/a.mp3"), None, "", &[])
        .map(|_| true)
        .unwrap_or(false);
    let seen_links = Arc::new(Mutex::new(Vec::<String>::new()));
    let sl = seen_links.clone();
    ctx.hooks().add(
        "enclosure_links",
        "wprs_b17_enc",
        20,
        hook_cb(
            move |_ctx, a| {
                if let Some(Value::Array(arr)) = a.first() {
                    let mut g = sl.lock().unwrap();
                    for (_, v) in arr.iter() {
                        g.push(String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
                    }
                }
                Value::Array(wprs_php::PhpArray::new())
            },
            2,
        ),
    );
    let _ = do_enclose(
        ctx,
        Some("Check https://example.com/media/clip.mp3 and https://example.com/"),
        Some(1),
        "",
        &[],
    );
    ctx.hooks().remove("enclosure_links", "wprs_b17_enc", 20);
    let enc_extracted = seen_links.lock().unwrap().clone();

    let dep_arg_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let das = dep_arg_seen.clone();
    ctx.hooks().add(
        "deprecated_argument_run",
        "wprs_b17_deparg",
        20,
        hook_cb(
            move |_ctx, a| {
                if let Some(v) = a.first() {
                    das.lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
                }
                Value::Null
            },
            3,
        ),
    );
    let mut mock_hdrs = BTreeMap::new();
    mock_hdrs.insert("content-type".to_string(), "audio/mpeg".to_string());
    let http_hdrs_ok = wp_get_http_headers(ctx, true, Ok(mock_hdrs));
    let http_hdrs_err = wp_get_http_headers(ctx, false, Err(()));
    ctx.hooks()
        .remove("deprecated_argument_run", "wprs_b17_deparg", 20);
    let dep_args = dep_arg_seen.lock().unwrap().clone();

    let mut wp_main_arg = String::new();
    let mut wp_the_query_set = false;
    wp("p=1", &mut wp_the_query_set, |qv| {
        wp_main_arg = qv.to_string();
    });

    let js_hdrs = cache_javascript_headers("UTF-8", "Wed, 21 Oct 2015 07:28:00 GMT");

    let fav_fired = Arc::new(Mutex::new(false));
    let ff = fav_fired.clone();
    ctx.hooks().add(
        "do_faviconico",
        "wprs_b17_fav",
        20,
        hook_cb(
            move |_ctx, _a| {
                *ff.lock().unwrap() = true;
                Value::Null
            },
            1,
        ),
    );
    let fallback_icon = format!("{includes_url}images/w-logo-gray-white-bg.png");
    let fav_url = do_favicon(ctx, None, &fallback_icon);
    ctx.hooks().remove("do_faviconico", "wprs_b17_fav", 20);

    let ob_flushed = wp_ob_end_flush_all(2);
    let (dead_msg, dead_title) = dead_db(false, false, "");
    let (sched_del_posts, sched_del_comments) = wp_scheduled_delete(1_700_000_000, 30, &[], &[]);

    // 11. wp-includes/block-patterns.php (5)
    let (core_pats, core_cats) = _register_core_block_patterns_and_categories(true);
    ctx.hooks().add(
        "should_load_remote_block_patterns",
        "wprs_b17_noremote",
        20,
        hook_cb(|_ctx, _a| Value::Bool(false), 1),
    );
    let remote_core = _load_remote_block_patterns(ctx, None, true);
    let remote_feat = _load_remote_featured_patterns(ctx, true);
    let remote_theme = _register_remote_theme_patterns(ctx, true, &["demo".to_string()]);
    ctx.hooks()
        .remove("should_load_remote_block_patterns", "wprs_b17_noremote", 20);
    let theme_patterns_dir = wp_root_path.join(format!("wp-content/themes/{stylesheet}/patterns"));
    let theme_pat_slugs = _register_theme_block_patterns(true, &theme_patterns_dir);

    // 12. wp-includes/build/routes.php (5)
    let all_routes =
        wp_register_page_routes(BUILD_ROUTES_REGISTRY, wp_root_path, &includes_url, false);
    let oc_routes = wp_register_options_connectors_page_routes(wp_root_path, &includes_url, false);
    let oc_admin_routes =
        wp_register_options_connectors_wp_admin_page_routes(wp_root_path, &includes_url, false);
    let fl_routes = wp_register_font_library_page_routes(wp_root_path, &includes_url, false);
    let fl_admin_routes =
        wp_register_font_library_wp_admin_page_routes(wp_root_path, &includes_url, false);

    let fmt_routes = |rs: &[wprs_hooks::core_runtime_compat::RegisteredBuildRoute]| -> Vec<Json> {
        rs.iter()
            .map(|r| {
                let mut m = Map::new();
                m.insert("path".to_string(), json!(r.path));
                if let Some(ref cm) = r.content_module {
                    m.insert("content_module".to_string(), json!(cm));
                }
                if let Some(ref rm) = r.route_module {
                    m.insert("route_module".to_string(), json!(rm));
                }
                Json::Object(m)
            })
            .collect()
    };

    Ok(json!({
        "functions": {
            "enclose_missing": enclose_missing,
            "enclose_extracted": enc_extracted,
            "http_hdrs_ok": http_hdrs_ok,
            "http_hdrs_err": http_hdrs_err,
            "dep_args": dep_args,
            "wp_call": [wp_main_arg, wp_the_query_set],
            "js_hdr_ct": js_hdrs[0],
            "js_hdr_vary": js_hdrs[1],
            "favicon": [*fav_fired.lock().unwrap(), fav_url],
            "ob_flushed": ob_flushed,
            "dead_db": [dead_msg, dead_title],
            "scheduled_delete": [sched_del_posts.len(), sched_del_comments.len()],
        },
        "patterns": {
            "core_pattern_count": core_pats.len(),
            "core_cat_count": core_cats.len(),
            "remote_disabled": [remote_core, remote_feat, remote_theme],
            "theme_pattern_count": theme_pat_slugs.len(),
        },
        "routes": {
            "all_count": all_routes.len(),
            "oc": fmt_routes(&oc_routes),
            "oc_admin": fmt_routes(&oc_admin_routes),
            "fl": fmt_routes(&fl_routes),
            "fl_admin": fmt_routes(&fl_admin_routes),
        },
    }))
}
