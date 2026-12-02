//! Differential checks for 8 core `wp-includes/` classes (Batch 2, 83 symbols):
//! `WP_View_Config_Data`, `WP_Abilities_Registry`, `WP_Navigation_Fallback`,
//! `WP_Recovery_Mode_Cookie_Service`, `WP_Recovery_Mode_Key_Service`,
//! `WP_Recovery_Mode_Link_Service`, `WP_Recovery_Mode_Email_Service`, and
//! `WP_Recovery_Mode`.

use crate::Ctx;
use serde_json::{Map, Value as Json, json};
use wprs_auth::recovery_mode_full::{
    RecoveryExtension, WpRecoveryMode, WpRecoveryModeCookieService, WpRecoveryModeEmailService,
    WpRecoveryModeKeyService, WpRecoveryModeLinkService,
};
use wprs_hooks::class_wp_view_config_data::WpViewConfigData;
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::class_wp_abilities_registry::WpAbilitiesRegistry;
use wprs_theme::class_wp_navigation_fallback::{ClassicNavMenu, WpNavigationFallback};

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

pub(super) fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc["op"].as_str().unwrap_or("");
    match op {
        "view_config_data" => run_view_config_data(ctx),
        "abilities_and_nav_fallback" => run_abilities_and_nav_fallback(ctx),
        "recovery_mode_services" => run_recovery_mode_services(ctx),
        _ => Err(format!("unknown core_classes_batch2 op: {op}")),
    }
}

fn run_view_config_data(ctx: &mut Ctx) -> Result<Json, String> {
    let base = json!({
        "default_view": {
            "type": "table",
            "fields": ["title", "author", "date"],
            "sort": {"field": "date", "direction": "desc"}
        },
        "default_layouts": {
            "table": {"layout": {"primaryField": "title"}}
        },
        "view_list": [
            {"slug": "all", "title": "All"},
            {"slug": "published", "title": "Published"}
        ],
        "form": {"fields": ["title"]}
    })
    .as_object()
    .unwrap()
    .clone();

    let mut vc = WpViewConfigData::new(base);

    // merge(): associative key merge + list merge by identity + nested null delete
    let merge_patch = json!({
        "default_view": {
            "fields": ["author", "status"],
            "sort": {"direction": null}
        },
        "view_list": [
            {"slug": "published", "title": "Live"},
            {"slug": "draft", "title": "Drafts"}
        ],
        "unknown_key": {"ignored": true}
    })
    .as_object()
    .unwrap()
    .clone();
    vc.merge(&merge_patch, 1);
    let after_merge = Json::Object(vc.get_data().clone());

    // invalid version is ignored
    let bad_ver_patch = json!({"default_view": {"type": "grid"}})
        .as_object()
        .unwrap()
        .clone();
    vc.merge(&bad_ver_patch, 99);
    let after_bad_ver = Json::Object(vc.get_data().clone());

    // replace(): swaps lists wholesale, drops nulls inside lists
    let replace_patch = json!({
        "default_view": {"fields": ["title", null, "slug"]}
    })
    .as_object()
    .unwrap()
    .clone();
    vc.replace(&replace_patch, 1);
    let after_replace = Json::Object(vc.get_data().clone());

    // remove(): prune nested key + list member by identity + reset top-level key
    vc.remove(
        &json!({
            "default_view": {"fields": ["slug"]},
            "view_list": ["draft"]
        }),
        1,
    );
    let after_remove_nested = Json::Object(vc.get_data().clone());

    // set(): wholesale swap with strip_nulls
    let set_patch = json!({
        "form": {"fields": ["a", null, "b"], "extra": null, "keep": true}
    })
    .as_object()
    .unwrap()
    .clone();
    vc.set(&set_patch, 1);
    let after_set = Json::Object(vc.get_data().clone());

    // top-level remove resets key to defaults
    vc.remove(&json!(["form"]), 1);
    let after_reset_form = Json::Object(vc.get_data().clone());

    // apply_filters returns documented keys only
    let filtered = Json::Object(vc.apply_filters(ctx, "wprsKind", "custom"));

    // list_item_identity coverage
    let ids = [
        vc.list_item_identity(&json!("scalar")),
        vc.list_item_identity(&json!(42)),
        vc.list_item_identity(&json!({"id": "i1", "slug": "s1"})),
        vc.list_item_identity(&json!({"slug": "s2", "field": "f2"})),
        vc.list_item_identity(&json!({"field": "f3"})),
        vc.list_item_identity(&json!(["nested"])),
    ];

    Ok(json!({
        "after_merge": after_merge,
        "after_bad_ver": after_bad_ver,
        "after_replace": after_replace,
        "after_remove_nested": after_remove_nested,
        "after_set": after_set,
        "after_reset_form": after_reset_form,
        "filtered": filtered,
        "ids": ids,
    }))
}

fn run_abilities_and_nav_fallback(ctx: &mut Ctx) -> Result<Json, String> {
    // WP_Abilities_Registry
    let mut reg = WpAbilitiesRegistry::new();
    let cats = ["site", "user"];
    let mut args = PhpArray::new();
    args.insert(Key::String(b"label".to_vec()), text("My Ability"));
    args.insert(Key::String(b"description".to_vec()), text("Does stuff"));
    args.insert(Key::String(b"category".to_vec()), text("site"));
    args.insert(
        Key::String(b"execute_callback".to_vec()),
        text("__return_true"),
    );
    args.insert(
        Key::String(b"permission_callback".to_vec()),
        text("__return_true"),
    );

    let bad_name = reg.register(ctx, "BadName", args.clone(), &cats).is_none();
    let mut bad_cat_args = args.clone();
    bad_cat_args.insert(Key::String(b"category".to_vec()), text("missing-cat"));
    let bad_cat = reg.register(ctx, "wprs/a1", bad_cat_args, &cats).is_none();

    let reg_ok = reg.register(ctx, "wprs/demo", args.clone(), &cats);
    let reg_dup = reg.register(ctx, "wprs/demo", args, &cats).is_none();
    let is_reg = reg.is_registered("wprs/demo");
    let got_label = reg.get_registered("wprs/demo").map(|a| a.label.clone());
    let all_names: Vec<String> = reg
        .get_all_registered()
        .iter()
        .map(|(n, _)| n.clone())
        .collect();
    let unreg_ok = reg.unregister("wprs/demo").is_some();
    let unreg_miss = reg.unregister("wprs/demo").is_none();
    let inst_ok = WpAbilitiesRegistry::get_instance(ctx, true).is_some();
    let sleep_err = reg.sleep().is_err();
    let wakeup_err = reg.wakeup().is_err();

    // WP_Navigation_Fallback
    let schema = json!({
        "properties": {
            "status": {"context": ["view", "edit"]},
            "content": {
                "context": ["view", "edit"],
                "properties": {
                    "raw": {"context": ["edit"]},
                    "rendered": {"context": ["view", "edit"]},
                    "block_version": {"context": ["edit"]}
                }
            },
            "title": {
                "properties": {
                    "raw": {"context": ["edit"]}
                }
            }
        }
    })
    .as_object()
    .unwrap()
    .clone();
    let updated_schema = Json::Object(WpNavigationFallback::update_wp_navigation_post_schema(
        schema,
    ));

    let menus = vec![
        ClassicNavMenu {
            term_id: 10,
            name: "Footer".into(),
            slug: "footer".into(),
            blocks_markup: "<!-- wp:navigation-link /-->".into(),
        },
        ClassicNavMenu {
            term_id: 25,
            name: "Primary".into(),
            slug: "primary".into(),
            blocks_markup: "<!-- wp:navigation-link /-->".into(),
        },
        ClassicNavMenu {
            term_id: 30,
            name: "Newest".into(),
            slug: "newest".into(),
            blocks_markup: "<!-- wp:navigation-link /-->".into(),
        },
    ];
    let newest_slug =
        WpNavigationFallback::get_most_recently_created_nav_menu(&menus).map(|m| m.slug);
    let primary_slug = WpNavigationFallback::get_nav_menu_with_primary_slug(&menus).map(|m| m.slug);
    let loc_slug =
        WpNavigationFallback::get_nav_menu_at_primary_location(&menus, Some(10)).map(|m| m.slug);
    let fb_classic_loc =
        WpNavigationFallback::get_fallback_classic_menu(&menus, Some(10)).map(|m| m.slug);
    let fb_classic_slug =
        WpNavigationFallback::get_fallback_classic_menu(&menus, None).map(|m| m.slug);
    let default_blocks_on = WpNavigationFallback::get_default_fallback_blocks(true);
    let default_blocks_off = WpNavigationFallback::get_default_fallback_blocks(false);
    let default_post = WpNavigationFallback::create_default_fallback(true);

    Ok(json!({
        "ab_bad_name": bad_name,
        "ab_bad_cat": bad_cat,
        "ab_reg_ok": reg_ok.is_some(),
        "ab_reg_dup": reg_dup,
        "ab_is_reg": is_reg,
        "ab_got_label": got_label,
        "ab_all_names": all_names,
        "ab_unreg_ok": unreg_ok,
        "ab_unreg_miss": unreg_miss,
        "ab_inst_ok": inst_ok,
        "ab_sleep_err": sleep_err,
        "ab_wakeup_err": wakeup_err,
        "nav_schema": updated_schema,
        "nav_newest_slug": newest_slug,
        "nav_primary_slug": primary_slug,
        "nav_loc_slug": loc_slug,
        "nav_fb_loc": fb_classic_loc,
        "nav_fb_slug": fb_classic_slug,
        "nav_default_blocks": [default_blocks_on, default_blocks_off],
        "nav_default_title": default_post.post_title,
    }))
}

fn run_recovery_mode_services(ctx: &mut Ctx) -> Result<Json, String> {
    let now = 1_700_000_000i64;
    let auth_key = "wprs-test-auth-key-1234567890";
    let auth_salt = "wprs-test-auth-salt-1234567890";

    // Cookie Service
    let mut cs = WpRecoveryModeCookieService::new(auth_key, auth_salt);
    let cs_init_set = cs.is_cookie_set();
    let cookie = cs.generate_cookie(now, "fixedrandom123456789");
    let cs_parsed_len = cs.parse_cookie(&cookie).map(|p| p.len()).unwrap_or(0);
    let cs_val_ok = cs.validate_cookie(ctx, Some(&cookie), now + 100).is_ok();
    let cs_val_expired = cs
        .validate_cookie(ctx, Some(&cookie), now + 7 * 86_400 + 10)
        .err()
        .map(|e| e.code);
    let cs_val_bad_fmt = cs
        .validate_cookie(ctx, Some("not-valid"), now)
        .err()
        .map(|e| e.code);
    let cs_session = cs
        .get_session_id_from_cookie(Some(&cookie))
        .unwrap_or_default();
    let _ = cs.set_cookie(ctx, now);
    let cs_after_set = cs.is_cookie_set();
    cs.clear_cookie();
    let cs_after_clear = cs.is_cookie_set();

    // Key Service
    let ks = WpRecoveryModeKeyService::new();
    let tok = ks.generate_recovery_mode_token();
    let tok_len = tok.len();
    let key = ks
        .generate_and_store_recovery_mode_key(ctx, &tok, now)
        .map_err(|e| e.to_string())?;
    let key_len = key.len();
    let ks_val_ok = ks
        .validate_recovery_mode_key(ctx, &tok, &key, 86_400, now + 10)
        .map_err(|e| e.to_string())?
        .is_ok();
    let ks_val_reused = ks
        .validate_recovery_mode_key(ctx, &tok, &key, 86_400, now + 10)
        .map_err(|e| e.to_string())?
        .err()
        .map(|e| e.code);
    let tok2 = ks.generate_recovery_mode_token();
    let _k2 = ks
        .generate_and_store_recovery_mode_key(ctx, &tok2, now - 10_000)
        .map_err(|e| e.to_string())?;
    ks.clean_expired_keys(ctx, 100, now)
        .map_err(|e| e.to_string())?;
    let ks_after_clean = ks.get_keys(ctx).map_err(|e| e.to_string())?.iter().count();

    // Link Service
    let mut ls = WpRecoveryModeLinkService::new(
        WpRecoveryModeCookieService::new(auth_key, auth_salt),
        WpRecoveryModeKeyService::new(),
        "http://example.com/wp-login.php",
    );
    let begin_url = ls.get_recovery_mode_begin_url(ctx, "tokA", "keyB");
    let gen_url = ls.generate_url(ctx, now).map_err(|e| e.to_string())?;
    let gen_has_enter = gen_url.contains("action=enter_recovery_mode");
    let noop_begin = ls
        .handle_begin_link(ctx, "index.php", None, None, None, 86_400, now)
        .map_err(|e| e.to_string())?
        .is_none();

    // Email Service
    let es = WpRecoveryModeEmailService::new(ls.clone());
    let ext_plug = RecoveryExtension {
        kind: "plugin".into(),
        slug: "nonexistent-plug".into(),
    };
    let ext_theme = RecoveryExtension {
        kind: "theme".into(),
        slug: "nonexistent-theme".into(),
    };
    let plugins: Vec<(String, String, String)> = Vec::new();
    let cause_plug = es.get_cause(&ext_plug, &plugins);
    let cause_theme = es.get_cause(&ext_theme, &plugins);
    let found_plug = es.get_plugin(&ext_plug, &plugins).is_some();
    let debug_arr = es.get_debug(None, &plugins);
    let mut debug_keys: Vec<String> = debug_arr
        .iter()
        .map(|(k, _)| match k {
            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
            Key::Int(i) => i.to_string(),
        })
        .collect();
    debug_keys.sort();
    let email_addr = es
        .get_recovery_mode_email_address(ctx, None)
        .map_err(|e| e.to_string())?;
    let send1 = es
        .maybe_send_recovery_mode_email(ctx, 86_400, Some(&ext_plug), now, true)
        .map_err(|e| e.to_string())?
        .is_ok();
    let send2_code = es
        .maybe_send_recovery_mode_email(ctx, 86_400, Some(&ext_plug), now + 10, true)
        .map_err(|e| e.to_string())?
        .err()
        .map(|e| e.code);
    let cleared_rl = es.clear_rate_limit(ctx).map_err(|e| e.to_string())?;

    // WP_Recovery_Mode
    let mut rm = WpRecoveryMode::new(auth_key, auth_salt, "http://example.com/wp-login.php");
    rm.wp_plugin_dir = "/var/www/wp-content/plugins".into();
    rm.wp_theme_directories = vec!["/var/www/wp-content/themes".into()];
    let rm_init_before = [
        rm.is_initialized(),
        rm.is_active(),
        !rm.get_session_id().is_empty(),
    ];
    let _ = rm.initialize(ctx, Some("forced_sid_123"), now);
    let rm_init_after = [
        rm.is_initialized(),
        rm.is_active(),
        rm.get_session_id() == "forced_sid_123",
    ];
    let rm_rate = rm.get_email_rate_limit(ctx);
    let rm_ttl = rm.get_link_ttl(ctx);
    let ext_from_plug = rm
        .get_extension_for_error(Some("/var/www/wp-content/plugins/akismet/akismet.php"))
        .map(|e| json!([e.kind, e.slug]));
    let ext_from_theme = rm
        .get_extension_for_error(Some(
            "/var/www/wp-content/themes/twentytwentyone/functions.php",
        ))
        .map(|e| json!([e.kind, e.slug]));
    let ext_from_core = rm
        .get_extension_for_error(Some("/var/www/wp-includes/functions.php"))
        .is_none();
    let net_plug_single = rm.is_network_plugin(&ext_plug, &["my-plugin/my-plugin.php".into()]);
    let handle_core_err = rm
        .handle_error(
            ctx,
            Some("/var/www/wp-includes/functions.php"),
            &[],
            now,
            true,
        )
        .map_err(|e| e.to_string())?
        .err()
        .map(|e| e.code);
    let handle_plug_ok = rm
        .handle_error(
            ctx,
            Some("/var/www/wp-content/plugins/akismet/akismet.php"),
            &[],
            now,
            true,
        )
        .map_err(|e| e.to_string())?
        .is_ok();
    let exit_ok = rm.exit_recovery_mode(ctx).map_err(|e| e.to_string())?;
    let redirect_url = rm.redirect_protected(false, "example.com", "/wp-admin/");

    // Clean up recovery_keys created by generate_url
    ks.update_keys(ctx, PhpArray::new())
        .map_err(|e| e.to_string())?;
    let _ = wprs_options::delete(ctx, "recovery_keys");

    let mut out = Map::new();
    out.insert("cs_init_set".into(), json!(cs_init_set));
    out.insert("cs_parsed_len".into(), json!(cs_parsed_len));
    out.insert("cs_val_ok".into(), json!(cs_val_ok));
    out.insert("cs_val_expired".into(), json!(cs_val_expired));
    out.insert("cs_val_bad_fmt".into(), json!(cs_val_bad_fmt));
    out.insert("cs_session".into(), json!(cs_session));
    out.insert("cs_after_set".into(), json!(cs_after_set));
    out.insert("cs_after_clear".into(), json!(cs_after_clear));
    out.insert("ks_lens".into(), json!([tok_len, key_len]));
    out.insert("ks_val_ok".into(), json!(ks_val_ok));
    out.insert("ks_val_reused".into(), json!(ks_val_reused));
    out.insert("ks_after_clean".into(), json!(ks_after_clean));
    out.insert("ls_begin_url".into(), json!(begin_url));
    out.insert("ls_gen_has_enter".into(), json!(gen_has_enter));
    out.insert("ls_noop_begin".into(), json!(noop_begin));
    out.insert("es_cause_plug".into(), json!(cause_plug));
    out.insert("es_cause_theme".into(), json!(cause_theme));
    out.insert("es_found_plug".into(), json!(found_plug));
    out.insert("es_debug_keys".into(), json!(debug_keys));
    out.insert("es_email_addr".into(), json!(email_addr));
    out.insert("es_send1".into(), json!(send1));
    out.insert("es_send2_code".into(), json!(send2_code));
    out.insert("es_cleared_rl".into(), json!(cleared_rl));
    out.insert("rm_init_before".into(), json!(rm_init_before));
    out.insert("rm_init_after".into(), json!(rm_init_after));
    out.insert("rm_rate_ttl".into(), json!([rm_rate, rm_ttl]));
    out.insert("rm_ext_plug".into(), json!(ext_from_plug));
    out.insert("rm_ext_theme".into(), json!(ext_from_theme));
    out.insert("rm_ext_core_none".into(), json!(ext_from_core));
    out.insert("rm_net_plug_single".into(), json!(net_plug_single));
    out.insert("rm_handle_core_err".into(), json!(handle_core_err));
    out.insert("rm_handle_plug_ok".into(), json!(handle_plug_ok));
    out.insert("rm_exit_ok".into(), json!(exit_ok));
    out.insert("rm_redirect_url".into(), json!(redirect_url));
    Ok(Json::Object(out))
}
