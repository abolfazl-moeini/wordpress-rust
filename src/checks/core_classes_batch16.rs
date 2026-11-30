//! Differential check for Slice 51 (`theme:tags-core-classes-batch16`):
//! 13 standalone `wp-includes/` files (59 functions).

use crate::Ctx;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use wprs_hooks::class_wp_url_pattern_prefixer::WpUrlPatternPrefixer;
use wprs_hooks::class_wp_view_config_data::WpViewConfigData;
use wprs_hooks::core_apis_compat::{
    _wp_get_abilities_match_meta, _wp_get_default_posttype_form,
    _wp_get_entity_view_config_posttype_page, _wp_get_entity_view_config_posttype_wp_block,
    _wp_get_entity_view_config_posttype_wp_template,
    _wp_get_entity_view_config_posttype_wp_template_part,
    _wp_prepare_json_schema_for_client_with_allowed_keywords, AbilitiesStore, AbilityEntry,
    DefaultConstants, get_currentuserinfo, get_user_by_email, get_userdatabylogin,
    set_current_user, wp_ai_client_prompt, wp_clearcookie, wp_cookie_constants,
    wp_enqueue_view_transitions_admin_css, wp_functionality_constants, wp_get_abilities,
    wp_get_ability, wp_get_cookie_login, wp_get_entity_view_config,
    wp_get_entity_view_config_hook_name, wp_get_extension_error_description,
    wp_get_https_detection_errors, wp_get_json_schema_allowed_keywords, wp_get_speculation_rules,
    wp_get_speculation_rules_configuration, wp_get_speculation_rules_default_configuration,
    wp_get_speculative_loading_override, wp_get_view_transitions_admin_css, wp_has_ability,
    wp_initial_constants, wp_is_fatal_error_handler_enabled, wp_is_home_url_using_https,
    wp_is_https_supported, wp_is_local_html_output, wp_is_site_url_using_https, wp_is_using_https,
    wp_login, wp_paused_plugins, wp_paused_themes, wp_plugin_directory_constants,
    wp_prepare_json_schema_for_client, wp_print_speculation_rules, wp_recovery_mode,
    wp_register_ability, wp_register_core_abilities, wp_register_fatal_error_handler,
    wp_replace_insecure_home_url, wp_robots_max_image_preview_large, wp_robots_noindex_embeds,
    wp_robots_noindex_search, wp_setcookie, wp_should_replace_insecure_home_url, wp_ssl_constants,
    wp_supports_ai, wp_templating_constants, wp_unregister_ability,
    wp_update_https_migration_required, wp_update_urls_to_https,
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
        "pluggable_https_err_consts" => run_pluggable_https_err_consts(ctx, wp_root),
        "speculative_view_robots_schema" => run_speculative_view_robots_schema(ctx, wp_root),
        "abilities_and_ai" => run_abilities_and_ai(ctx),
        other => Err(format!("unknown core_classes_batch16 op: {other}")),
    }
}

fn run_pluggable_https_err_consts(ctx: &mut Ctx, wp_root: &str) -> Result<Json, String> {
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b16_dep",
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

    let mut cur_uid = 0i64;
    let uid1 = set_current_user(ctx, &mut cur_uid, 1);
    let uid_got = get_currentuserinfo(ctx, cur_uid);
    let _ = set_current_user(ctx, &mut cur_uid, 0);
    let by_login = get_userdatabylogin(ctx, Some(1i64)).is_some();
    let by_email = get_user_by_email(ctx, Some(1i64)).is_some();
    let set_ck = wp_setcookie(ctx, Some(1), false);
    wp_clearcookie(ctx);
    let ck_login = wp_get_cookie_login(ctx);
    let mut err_msg = String::new();
    let login_bad = wp_login(ctx, Err("invalid"), &mut err_msg);

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b16_dep", 20);
    let mut seen = dep_seen.lock().unwrap().clone();
    seen.sort();
    seen.dedup();

    let home = match wprs_options::get(ctx, "home", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => "http://127.0.0.1:8081".to_string(),
    };
    let siteurl = match wprs_options::get(ctx, "siteurl", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => home.clone(),
    };

    let using_https = wp_is_using_https(ctx, &home, &siteurl);
    let home_https = wp_is_home_url_using_https(&home);
    let site_https = wp_is_site_url_using_https(ctx, &siteurl);

    ctx.hooks().add(
        "pre_wp_get_https_detection_errors",
        "wprs_b16_https",
        20,
        hook_cb(
            move |_ctx, _a| {
                let mut inner = PhpArray::new();
                inner.insert(Key::Int(0), Value::String(b"mock".to_vec()));
                let mut err = PhpArray::new();
                err.insert(Key::from_bytes(b"mock_ssl".to_vec()), Value::Array(inner));
                Value::Array(err)
            },
            1,
        ),
    );
    let https_errs = wp_get_https_detection_errors(ctx);
    let https_sup = wp_is_https_supported(ctx);
    ctx.hooks()
        .remove("pre_wp_get_https_detection_errors", "wprs_b16_https", 20);

    let rsd_url = format!("{}/xmlrpc.php?rsd", siteurl.trim_end_matches('/'));
    let local_yes = wp_is_local_html_output(
        &format!("<link href=\"{rsd_url}\" />"),
        true,
        &rsd_url,
        true,
        "",
    );
    let local_no = wp_is_local_html_output("<html>other</html>", true, &rsd_url, true, "");

    let should_rep_def = wp_should_replace_insecure_home_url(ctx, &home, &siteurl, false);
    ctx.hooks().add(
        "wp_should_replace_insecure_home_url",
        "wprs_b16_rep",
        20,
        hook_cb(move |_ctx, _a| Value::Bool(true), 1),
    );
    let replaced =
        wp_replace_insecure_home_url(ctx, &format!("Visit {home}/a"), &home, &siteurl, false);
    ctx.hooks()
        .remove("wp_should_replace_insecure_home_url", "wprs_b16_rep", 20);

    ctx.hooks().add(
        "site_url",
        "wprs_b16_surl",
        20,
        hook_cb(
            move |_ctx, _a| Value::String(b"http://forced.invalid".to_vec()),
            4,
        ),
    );
    let mut tmp_h = home.clone();
    let mut tmp_s = siteurl.clone();
    let upd_https_fail = wp_update_urls_to_https(ctx, &mut tmp_h, &mut tmp_s);
    ctx.hooks().remove("site_url", "wprs_b16_surl", 20);

    let fresh_site = wprs_options::get(ctx, "fresh_site", None)
        .map(|v| v.to_bool())
        .unwrap_or(false);
    let mig_req_true = wp_update_https_migration_required(
        false,
        "http://example.org",
        "https://example.org",
        fresh_site,
    );
    let mig_req_diff = wp_update_https_migration_required(
        false,
        "http://a.example",
        "https://b.example",
        fresh_site,
    );

    let pp = wp_paused_plugins();
    let pt = wp_paused_themes();
    let err_desc = wp_get_extension_error_description(1, 42, "/a.php", "boom");
    ctx.hooks().add(
        "wp_fatal_error_handler_enabled",
        "wprs_b16_feh",
        20,
        hook_cb(move |_ctx, _a| Value::Bool(false), 1),
    );
    let feh_enabled = wp_is_fatal_error_handler_enabled(ctx, false);
    let feh_reg = wp_register_fatal_error_handler(ctx, false);
    ctx.hooks()
        .remove("wp_fatal_error_handler_enabled", "wprs_b16_feh", 20);
    let rec = wp_recovery_mode();

    let mut consts = DefaultConstants::default();
    wp_initial_constants(&mut consts);
    wp_plugin_directory_constants(&mut consts, &format!("{wp_root}/wp-content"), &siteurl);
    wp_cookie_constants(&mut consts, &siteurl, &home);
    let ssl_admin = wp_ssl_constants(&mut consts, &siteurl);
    wp_functionality_constants(&mut consts);
    wp_templating_constants(
        &mut consts,
        &format!("{wp_root}/wp-content/themes/twentytwentyfive"),
        &format!("{wp_root}/wp-content/themes/twentytwentyfive"),
    );

    Ok(json!({
        "pluggable": [uid1, uid_got, by_login, by_email, set_ck, ck_login, login_bad, !err_msg.is_empty(), seen],
        "https": [
            using_https,
            home_https,
            site_https,
            https_errs.contains_key("mock_ssl"),
            https_sup,
            local_yes,
            local_no,
            should_rep_def,
            replaced.starts_with("Visit https://"),
            upd_https_fail,
            mig_req_true,
            mig_req_diff
        ],
        "err_prot": [pp.extension_type, pt.extension_type, err_desc, feh_enabled, feh_reg, rec.active],
        "consts": [
            consts.values.get("KB_IN_BYTES").map(Value::to_int),
            consts.values.get("DAY_IN_SECONDS").map(Value::to_int),
            consts.values.get("PLUGINDIR").map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
            consts.values.get("TEST_COOKIE").map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
            ssl_admin,
            consts.values.get("EMPTY_TRASH_DAYS").map(Value::to_int),
            consts.values.get("WP_DEFAULT_THEME").map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
        ],
    }))
}

fn run_speculative_view_robots_schema(ctx: &mut Ctx, wp_root: &str) -> Result<Json, String> {
    let ov = wp_get_speculative_loading_override("WPRS_NONEXISTENT_SPEC_ENV");
    let (def_m, def_e) = wp_get_speculation_rules_default_configuration();
    let cfg_off = wp_get_speculation_rules_configuration(ctx, false, false);

    ctx.hooks().add(
        "wp_speculation_rules_configuration",
        "wprs_b16_spec",
        20,
        hook_cb(
            move |_ctx, _a| {
                let mut a = PhpArray::new();
                a.insert(
                    Key::from_bytes(b"mode".to_vec()),
                    Value::String(b"prefetch".to_vec()),
                );
                a.insert(
                    Key::from_bytes(b"eagerness".to_vec()),
                    Value::String(b"moderate".to_vec()),
                );
                Value::Array(a)
            },
            1,
        ),
    );
    let cfg_on = wp_get_speculation_rules_configuration(ctx, false, false);
    let prefixer = WpUrlPatternPrefixer::new(BTreeMap::new());
    let rules = wp_get_speculation_rules(ctx, false, false, &prefixer);
    let printed = wp_print_speculation_rules(ctx, false, false, &prefixer);
    ctx.hooks()
        .remove("wp_speculation_rules_configuration", "wprs_b16_spec", 20);

    let hook_name = wp_get_entity_view_config_hook_name("postType", "Page");
    let def_form = _wp_get_default_posttype_form();
    let page_cfg = wp_get_entity_view_config(ctx, "postType", "page", Some("All Pages"));
    let mut d_page_map = Map::new();
    d_page_map.insert("view_list".to_string(), json!([]));
    let mut d_page = WpViewConfigData::new(d_page_map);
    _wp_get_entity_view_config_posttype_page(&mut d_page);
    let mut d_blk = WpViewConfigData::new(Map::new());
    _wp_get_entity_view_config_posttype_wp_block(&mut d_blk, &[]);
    let mut d_tp = WpViewConfigData::new(Map::new());
    _wp_get_entity_view_config_posttype_wp_template_part(&mut d_tp, &[]);
    let mut d_tpl = WpViewConfigData::new(Map::new());
    _wp_get_entity_view_config_posttype_wp_template(&mut d_tpl, &[]);

    let r_emb = wp_robots_noindex_embeds(BTreeMap::new(), false, true);
    let r_srch = wp_robots_noindex_search(BTreeMap::new(), true, true);
    let r_max = wp_robots_max_image_preview_large(BTreeMap::new(), true);

    let mut enq = Vec::new();
    wp_enqueue_view_transitions_admin_css(&mut enq);
    let vt_css = wp_get_view_transitions_admin_css(Path::new(wp_root), false);

    let kw_rest = wp_get_json_schema_allowed_keywords(ctx, "rest-api");
    let kw_d4 = wp_get_json_schema_allowed_keywords(ctx, "draft-04");
    let raw_schema: Map<String, Json> = serde_json::from_value(json!({
        "type": "object",
        "x-internal": true,
        "properties": {
            "name": { "type": "string", "required": true, "arg_options": {} },
            "opt": { "type": "integer", "required": false }
        }
    }))
    .unwrap();
    let prep = wp_prepare_json_schema_for_client(ctx, &raw_schema, "draft-04");
    let allowed_set = kw_d4.iter().cloned().collect();
    let prep_direct =
        _wp_prepare_json_schema_for_client_with_allowed_keywords(&raw_schema, &allowed_set);

    Ok(json!({
        "speculative": [
            ov,
            [def_m, def_e],
            cfg_off.is_none(),
            cfg_on.map(|(m, e)| [m, e]),
            rules.is_some(),
            printed.contains("type=\"speculationrules\"") && printed.contains("\"prefetch\"")
        ],
        "view_config": [
            hook_name,
            def_form["layout"]["type"],
            page_cfg["default_view"]["type"],
            d_page.get_data().get("default_view").and_then(|v| v.get("type")),
            d_blk.get_data().get("default_view").and_then(|v| v.get("type")),
            d_tp.get_data().get("default_view").and_then(|v| v.get("type")),
            d_tpl.get_data().get("default_view").and_then(|v| v.get("type"))
        ],
        "robots": [
            r_emb.is_empty(),
            r_srch.contains_key("noindex") && r_srch.contains_key("follow"),
            r_max.get("max-image-preview").map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
        ],
        "view_transitions": [
            enq.contains(&"wp-view-transitions-admin".to_string()),
            !vt_css.is_empty()
        ],
        "json_schema": [
            kw_rest.contains(&"type".to_string()) && !kw_rest.contains(&"$schema".to_string()),
            kw_d4.contains(&"$schema".to_string()) && kw_d4.contains(&"allOf".to_string()),
            !prep.contains_key("x-internal"),
            prep.get("required"),
            prep == prep_direct
        ],
    }))
}

fn run_abilities_and_ai(ctx: &mut Ctx) -> Result<Json, String> {
    let mut store = AbilitiesStore::default();
    let reg_outside = wp_register_ability(
        ctx,
        &mut store,
        AbilityEntry {
            name: "wprs/outside".to_string(),
            label: "Outside".to_string(),
            description: "Desc".to_string(),
            category: "site".to_string(),
            meta: Map::new(),
        },
    )
    .is_none();

    let store_arc = Arc::new(Mutex::new(store));
    let sa = store_arc.clone();
    ctx.hooks().add(
        "wp_abilities_api_init",
        "wprs_b16_ab",
        20,
        hook_cb(
            move |ctx, _a| {
                let mut st = sa.lock().unwrap();
                wp_register_core_abilities(ctx, &mut st);
                let mut m = Map::new();
                m.insert("public".to_string(), Json::Bool(true));
                m.insert("nested".to_string(), json!({ "k": "v" }));
                wp_register_ability(
                    ctx,
                    &mut st,
                    AbilityEntry {
                        name: "wprs/demo".to_string(),
                        label: "Demo".to_string(),
                        description: "Demo desc".to_string(),
                        category: "site".to_string(),
                        meta: m,
                    },
                );
                Value::Null
            },
            0,
        ),
    );
    wprs_hooks::do_action(ctx, "wp_abilities_api_init", &[]);
    ctx.hooks()
        .remove("wp_abilities_api_init", "wprs_b16_ab", 20);

    let mut st = store_arc.lock().unwrap();
    let has_core = wp_has_ability(&st, "core/get-site-info");
    let has_demo = wp_has_ability(&st, "wprs/demo");
    let demo_label = wp_get_ability(&st, "wprs/demo").map(|a| a.label.clone());
    let ns_wprs = wp_get_abilities(ctx, &st, None, Some("wprs"), None);
    let cond_ok: Map<String, Json> =
        serde_json::from_value(json!({ "nested": { "k": "v" } })).unwrap();
    let cond_bad: Map<String, Json> =
        serde_json::from_value(json!({ "nested": { "k": "x" } })).unwrap();
    let demo_meta = st.abilities.get("wprs/demo").unwrap().meta.clone();
    let match_ok = _wp_get_abilities_match_meta(&demo_meta, &cond_ok);
    let match_bad = _wp_get_abilities_match_meta(&demo_meta, &cond_bad);
    let unreg_ok = wp_unregister_ability(&mut st, "wprs/demo").is_some();
    let has_after = wp_has_ability(&st, "wprs/demo");

    let ai_default = wp_supports_ai(ctx, None);
    ctx.hooks().add(
        "wp_supports_ai",
        "wprs_b16_ai",
        20,
        hook_cb(move |_ctx, _a| Value::Bool(false), 1),
    );
    let ai_filtered = wp_supports_ai(ctx, None);
    ctx.hooks().remove("wp_supports_ai", "wprs_b16_ai", 20);
    let pb = wp_ai_client_prompt(Some("Hello"));

    Ok(json!({
        "abilities": [
            reg_outside,
            has_core,
            has_demo,
            demo_label,
            ns_wprs.len(),
            match_ok,
            match_bad,
            unreg_ok,
            has_after
        ],
        "ai": [ai_default, ai_filtered, pb.prompt.is_some()],
    }))
}
