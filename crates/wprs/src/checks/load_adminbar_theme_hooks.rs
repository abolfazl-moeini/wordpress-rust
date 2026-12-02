//! Differential probes for `wp-includes/load.php`, `wp-includes/admin-bar.php`,
//! and `wp-includes/class-wp-theme.php` hooks and runtime helpers.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::ThemeContext;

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

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "load_hooks_and_fns" => load_hooks_and_fns(ctx),
        "admin_bar_hooks" => admin_bar_hooks(ctx),
        "wp_theme_hooks" => {
            if let Some(root) = args
                .first()
                .and_then(|v| v.get("wp_root"))
                .and_then(Json::as_str)
            {
                let _ = crate::login::INSTALL_ROOT.set(std::path::PathBuf::from(root));
            }
            wp_theme_hooks(ctx)
        }
        other => Err(format!("unknown load_adminbar_theme_hooks op: {other}")),
    }
}

fn load_hooks_and_fns(ctx: &mut Ctx) -> Result<Json, String> {
    use wprs_hooks::load_php as lp;

    // Pure / runtime state helpers in wp-includes/load.php
    let is_ms = lp::is_multisite();
    let blog_id = lp::get_current_blog_id();
    let net_id = lp::get_current_network_id();
    let admin_flags = json!([
        lp::is_admin(false),
        lp::is_blog_admin(false),
        lp::is_network_admin(false),
        lp::is_user_admin(false),
    ]);
    let recovery = lp::wp_is_recovery_mode();
    let dev_mode = lp::wp_get_development_mode("");
    let is_dev_core = lp::wp_is_development_mode("", "core");
    let is_dev_all = lp::wp_is_development_mode("", "all");
    let maint_default = lp::wp_is_maintenance_mode(ctx, None, 1_700_000_000, false);

    // wp_installing toggle (returns previous value when setting)
    let inst_0 = lp::wp_installing(&mut ctx.theme_state().features, None);
    let inst_1 = lp::wp_installing(&mut ctx.theme_state().features, Some(true));
    let inst_2 = lp::wp_installing(&mut ctx.theme_state().features, None);
    let inst_3 = lp::wp_installing(&mut ctx.theme_state().features, Some(false));
    let inst_4 = lp::wp_installing(&mut ctx.theme_state().features, None);

    // wp_using_ext_object_cache toggle
    let ext_0 = lp::wp_using_ext_object_cache(&mut ctx.theme_state().features, None);
    let ext_1 = lp::wp_using_ext_object_cache(&mut ctx.theme_state().features, Some(true));
    let ext_2 = lp::wp_using_ext_object_cache(&mut ctx.theme_state().features, None);
    let ext_3 = lp::wp_using_ext_object_cache(&mut ctx.theme_state().features, Some(false));
    let ext_4 = lp::wp_using_ext_object_cache(&mut ctx.theme_state().features, None);

    // 1. wp_doing_ajax
    let ajax_default = lp::wp_doing_ajax(ctx, false);
    ctx.hooks.add(
        "wp_doing_ajax",
        "test_ajax",
        10,
        hook_cb(|_, _| Value::Bool(true), 1),
    );
    let ajax_filtered = lp::wp_doing_ajax(ctx, false);
    ctx.hooks.remove("wp_doing_ajax", "test_ajax", 10);

    // 2. wp_using_themes
    let themes_default = lp::wp_using_themes(ctx, false);
    ctx.hooks.add(
        "wp_using_themes",
        "test_themes",
        10,
        hook_cb(|_, _| Value::Bool(true), 1),
    );
    let themes_filtered = lp::wp_using_themes(ctx, false);
    ctx.hooks.remove("wp_using_themes", "test_themes", 10);

    // 3. wp_doing_cron
    let cron_default = lp::wp_doing_cron(ctx, false);
    ctx.hooks.add(
        "wp_doing_cron",
        "test_cron",
        10,
        hook_cb(|_, _| Value::Bool(true), 1),
    );
    let cron_filtered = lp::wp_doing_cron(ctx, false);
    ctx.hooks.remove("wp_doing_cron", "test_cron", 10);

    // 4. is_wp_error & is_wp_error_instance
    let err_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let err_seen_c = Arc::clone(&err_seen);
    ctx.hooks.add(
        "is_wp_error_instance",
        "test_err",
        10,
        hook_cb(
            move |_, a| {
                err_seen_c
                    .lock()
                    .unwrap()
                    .push(s(a.first().unwrap_or(&Value::Null)));
                Value::Null
            },
            1,
        ),
    );
    let is_err_false = lp::is_wp_error(ctx, &Value::String(b"not_error".to_vec()), false);
    let is_err_true = lp::is_wp_error(ctx, &Value::String(b"test_code".to_vec()), true);
    ctx.hooks.remove("is_wp_error_instance", "test_err", 10);

    // 5. wp_protected_ajax_actions & is_protected_ajax_action
    ctx.hooks.add(
        "wp_doing_ajax",
        "test_ajax_on",
        10,
        hook_cb(|_, _| Value::Bool(true), 1),
    );
    let prot_ajax_hb = lp::is_protected_ajax_action(ctx, false, Some("heartbeat"));
    let prot_ajax_custom_before = lp::is_protected_ajax_action(ctx, false, Some("wprs_custom_act"));
    let prot_ajax_count: Arc<Mutex<usize>> = Arc::new(Mutex::new(0));
    let prot_ajax_count_c = Arc::clone(&prot_ajax_count);
    ctx.hooks.add(
        "wp_protected_ajax_actions",
        "test_prot_ajax",
        10,
        hook_cb(
            move |_, a| {
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                let cnt = arr.iter().count();
                *prot_ajax_count_c.lock().unwrap() = cnt;
                arr.insert(
                    Key::Int(cnt as i64),
                    Value::String(b"wprs_custom_act".to_vec()),
                );
                Value::Array(arr)
            },
            1,
        ),
    );
    let prot_ajax_custom_after = lp::is_protected_ajax_action(ctx, false, Some("wprs_custom_act"));
    ctx.hooks
        .remove("wp_protected_ajax_actions", "test_prot_ajax", 10);
    ctx.hooks.remove("wp_doing_ajax", "test_ajax_on", 10);

    // 6. is_protected_endpoint
    let prot_ep_default = lp::is_protected_endpoint(ctx, Some("index.php"), false, false, None);
    ctx.hooks.add(
        "is_protected_endpoint",
        "test_prot_ep",
        10,
        hook_cb(|_, _| Value::Bool(true), 1),
    );
    let prot_ep_filtered = lp::is_protected_endpoint(ctx, Some("index.php"), false, false, None);
    ctx.hooks
        .remove("is_protected_endpoint", "test_prot_ep", 10);

    // 7. wp_is_site_protected_by_basic_auth
    let ba_contexts: Arc<Mutex<Vec<(bool, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let ba_contexts_c = Arc::clone(&ba_contexts);
    ctx.hooks.add(
        "wp_is_site_protected_by_basic_auth",
        "test_ba",
        10,
        hook_cb(
            move |_, a| {
                let p = a.first().is_some_and(Value::to_bool);
                let c = s(a.get(1).unwrap_or(&Value::Null));
                ba_contexts_c.lock().unwrap().push((p, c));
                Value::Bool(true)
            },
            2,
        ),
    );
    let ba_front =
        lp::wp_is_site_protected_by_basic_auth(ctx, "", Some("index.php"), false, None, None);
    let ba_login = lp::wp_is_site_protected_by_basic_auth(
        ctx,
        "login",
        Some("index.php"),
        false,
        Some("u"),
        None,
    );
    ctx.hooks
        .remove("wp_is_site_protected_by_basic_auth", "test_ba", 10);

    // 8. enable_wp_debug_mode_checks
    let dbg_seen: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
    let dbg_seen_c = Arc::clone(&dbg_seen);
    ctx.hooks.add(
        "enable_wp_debug_mode_checks",
        "test_dbg",
        10,
        hook_cb(
            move |_, a| {
                dbg_seen_c
                    .lock()
                    .unwrap()
                    .push(a.first().is_some_and(Value::to_bool));
                Value::Bool(false)
            },
            1,
        ),
    );
    let dbg_enabled = lp::wp_debug_mode_checks_enabled(ctx);
    ctx.hooks
        .remove("enable_wp_debug_mode_checks", "test_dbg", 10);

    // 9. shutdown_action_hook (does not run wp_cache_close side effects)
    let shutdown_fired: Arc<Mutex<i64>> = Arc::new(Mutex::new(0));
    let shutdown_fired_c = Arc::clone(&shutdown_fired);
    ctx.hooks.add(
        "shutdown",
        "test_shutdown",
        10,
        hook_cb(
            move |_, _| {
                *shutdown_fired_c.lock().unwrap() += 1;
                Value::Null
            },
            0,
        ),
    );
    lp::shutdown_action_hook(ctx);
    ctx.hooks.remove("shutdown", "test_shutdown", 10);

    Ok(json!({
        "is_multisite": is_ms,
        "blog_id": blog_id,
        "net_id": net_id,
        "admin_flags": admin_flags,
        "recovery": recovery,
        "dev_mode": dev_mode,
        "is_dev": [is_dev_core, is_dev_all],
        "maint_default": maint_default,
        "installing": [inst_0, inst_1, inst_2, inst_3, inst_4],
        "ext_cache": [ext_0, ext_1, ext_2, ext_3, ext_4],
        "doing_ajax": [ajax_default, ajax_filtered],
        "using_themes": [themes_default, themes_filtered],
        "doing_cron": [cron_default, cron_filtered],
        "is_wp_error": [is_err_false, is_err_true, *err_seen.lock().unwrap()],
        "protected_ajax": [prot_ajax_hb, prot_ajax_custom_before, prot_ajax_custom_after, *prot_ajax_count.lock().unwrap()],
        "protected_ep": [prot_ep_default, prot_ep_filtered],
        "basic_auth": [ba_front, ba_login, *ba_contexts.lock().unwrap()],
        "debug_checks": [dbg_enabled, *dbg_seen.lock().unwrap()],
        "shutdown_fired": *shutdown_fired.lock().unwrap(),
    }))
}

fn admin_bar_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use wprs_theme::admin_bar as ab;

    let orig_user = ctx.current_user;
    ctx.current_user = 1;
    ab::reset_show_admin_bar(ctx);

    // _get_admin_bar_pref & show_admin_bar & is_admin_bar_showing
    let pref_u1 = ab::get_admin_bar_pref(ctx, "front", 1).map_err(|e| e.to_string())?;
    let showing_default = ab::showing(ctx).map_err(|e| e.to_string())?;
    ab::set_show_admin_bar(ctx, false);
    let showing_hidden = ab::showing(ctx).map_err(|e| e.to_string())?;
    ab::set_show_admin_bar(ctx, true);

    // show_admin_bar filter
    let show_seen: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
    let show_seen_c = Arc::clone(&show_seen);
    ctx.hooks.add(
        "show_admin_bar",
        "test_show_ab",
        10,
        hook_cb(
            move |_, a| {
                let v = a.first().is_some_and(Value::to_bool);
                show_seen_c.lock().unwrap().push(v);
                Value::Bool(v)
            },
            1,
        ),
    );
    let showing_after = ab::showing(ctx).map_err(|e| e.to_string())?;
    ctx.hooks.remove("show_admin_bar", "test_show_ab", 10);

    // wp_admin_bar_class filter via _wp_admin_bar_init
    let class_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let class_seen_c = Arc::clone(&class_seen);
    ctx.hooks.add(
        "wp_admin_bar_class",
        "test_ab_class",
        10,
        hook_cb(
            move |_, a| {
                let c = s(a.first().unwrap_or(&Value::Null));
                class_seen_c.lock().unwrap().push(c);
                Value::String(b"WP_Admin_Bar".to_vec())
            },
            1,
        ),
    );
    let init_class = ab::admin_bar_init(ctx).map_err(|e| e.to_string())?;
    ctx.hooks.remove("wp_admin_bar_class", "test_ab_class", 10);

    // admin_bar_menu, wp_before_admin_bar_render, wp_after_admin_bar_render
    let order: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    for (hook, label) in [
        ("admin_bar_menu", "menu"),
        ("wp_before_admin_bar_render", "before"),
        ("wp_after_admin_bar_render", "after"),
    ] {
        let order_c = Arc::clone(&order);
        let label_s = label.to_string();
        ctx.hooks.add(
            hook,
            "test_ab_order",
            10,
            hook_cb(
                move |_, _| {
                    order_c.lock().unwrap().push(label_s.clone());
                    Value::Null
                },
                1,
            ),
        );
    }
    let rendered = ab::dispatch_render_hooks(ctx).map_err(|e| e.to_string())?;
    for hook in [
        "admin_bar_menu",
        "wp_before_admin_bar_render",
        "wp_after_admin_bar_render",
    ] {
        ctx.hooks.remove(hook, "test_ab_order", 10);
    }

    // wp_admin_bar_show_site_icons filter
    let icon_seen: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
    let icon_seen_c = Arc::clone(&icon_seen);
    ctx.hooks.add(
        "wp_admin_bar_show_site_icons",
        "test_ab_icons",
        10,
        hook_cb(
            move |_, a| {
                let v = a.first().is_some_and(Value::to_bool);
                icon_seen_c.lock().unwrap().push(v);
                Value::Bool(false)
            },
            1,
        ),
    );
    let icons_enabled = ab::show_site_icons(ctx);
    ctx.hooks
        .remove("wp_admin_bar_show_site_icons", "test_ab_icons", 10);

    ab::reset_show_admin_bar(ctx);
    ctx.current_user = orig_user;

    Ok(json!({
        "pref_u1": pref_u1,
        "showing": [showing_default, showing_hidden, showing_after, *show_seen.lock().unwrap()],
        "init_class": [init_class.is_some(), *class_seen.lock().unwrap()],
        "render_order": [rendered, *order.lock().unwrap()],
        "site_icons": [icons_enabled, *icon_seen.lock().unwrap()],
    }))
}

fn wp_theme_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use crate::wp_theme::{WpTheme, wp_get_theme};
    use crate::wp_theme_files::get_page_templates;

    let theme = wp_get_theme(ctx, b"twentytwentyfive")?;

    // 1. theme_file_path
    let tfp_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let tfp_seen_c = Arc::clone(&tfp_seen);
    ctx.hooks.add(
        "theme_file_path",
        "test_tfp",
        10,
        hook_cb(
            move |_, a| {
                tfp_seen_c
                    .lock()
                    .unwrap()
                    .push(s(a.get(1).unwrap_or(&Value::Null)));
                let mut p = s(a.first().unwrap_or(&Value::Null));
                p.push_str("#wprs");
                Value::String(p.into_bytes())
            },
            2,
        ),
    );
    let file_path = String::from_utf8_lossy(&theme.get_file_path(ctx, b"style.css")?).into_owned();
    ctx.hooks.remove("theme_file_path", "test_tfp", 10);

    // 2. theme_templates & theme_page_templates
    let tt_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let tt_seen_c = Arc::clone(&tt_seen);
    ctx.hooks.add(
        "theme_templates",
        "test_tt",
        10,
        hook_cb(
            move |_, a| {
                tt_seen_c
                    .lock()
                    .unwrap()
                    .push(s(a.get(3).unwrap_or(&Value::Null)));
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                arr.insert(
                    Key::from_bytes(b"tpl-generic.php".to_vec()),
                    Value::String(b"Generic Template".to_vec()),
                );
                Value::Array(arr)
            },
            4,
        ),
    );
    let tpt_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let tpt_seen_c = Arc::clone(&tpt_seen);
    ctx.hooks.add(
        "theme_page_templates",
        "test_tpt",
        10,
        hook_cb(
            move |_, a| {
                tpt_seen_c
                    .lock()
                    .unwrap()
                    .push(s(a.get(3).unwrap_or(&Value::Null)));
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                arr.insert(
                    Key::from_bytes(b"tpl-page.php".to_vec()),
                    Value::String(b"Page Template".to_vec()),
                );
                Value::Array(arr)
            },
            4,
        ),
    );
    let templates = get_page_templates(ctx, &theme, "page")?;
    ctx.hooks.remove("theme_templates", "test_tt", 10);
    ctx.hooks.remove("theme_page_templates", "test_tpt", 10);
    let has_generic = templates
        .get(&Key::from_bytes(b"tpl-generic.php".to_vec()))
        .map(s);
    let has_page = templates
        .get(&Key::from_bytes(b"tpl-page.php".to_vec()))
        .map(s);

    // 3. allowed_themes, network_allowed_themes, site_allowed_themes
    ctx.hooks.add(
        "allowed_themes",
        "test_at",
        10,
        hook_cb(
            |_, a| {
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                arr.insert(Key::from_bytes(b"net-theme".to_vec()), Value::Bool(true));
                Value::Array(arr)
            },
            1,
        ),
    );
    ctx.hooks.add(
        "network_allowed_themes",
        "test_nat",
        10,
        hook_cb(
            |_, a| {
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                arr.insert(Key::from_bytes(b"net2-theme".to_vec()), Value::Bool(true));
                Value::Array(arr)
            },
            2,
        ),
    );
    ctx.hooks.add(
        "site_allowed_themes",
        "test_sat",
        10,
        hook_cb(
            |_, a| {
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                arr.insert(Key::from_bytes(b"site-theme".to_vec()), Value::Bool(true));
                Value::Array(arr)
            },
            2,
        ),
    );
    let allowed = WpTheme::get_allowed(ctx)?;
    ctx.hooks.remove("allowed_themes", "test_at", 10);
    ctx.hooks.remove("network_allowed_themes", "test_nat", 10);
    ctx.hooks.remove("site_allowed_themes", "test_sat", 10);
    let mut allowed_keys: Vec<String> = allowed
        .iter()
        .map(|(k, _)| match k {
            Key::Int(n) => n.to_string(),
            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
        })
        .collect();
    allowed_keys.sort();

    // 4. wp_cache_themes_persistently (already verified in theme_hooks too; also checked here)
    let persist_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let persist_seen_c = Arc::clone(&persist_seen);
    ctx.hooks.add(
        "wp_cache_themes_persistently",
        "test_persist",
        10,
        hook_cb(
            move |_, a| {
                persist_seen_c
                    .lock()
                    .unwrap()
                    .push(s(a.get(1).unwrap_or(&Value::Null)));
                Value::Bool(false)
            },
            2,
        ),
    );
    let _ = crate::theme_functions::search_theme_directories(ctx);
    ctx.hooks
        .remove("wp_cache_themes_persistently", "test_persist", 10);

    Ok(json!({
        "file_path_ends": file_path.ends_with("/twentytwentyfive/style.css#wprs"),
        "tfp_seen": *tfp_seen.lock().unwrap(),
        "templates": [has_generic, has_page, *tt_seen.lock().unwrap(), *tpt_seen.lock().unwrap()],
        "allowed_keys": allowed_keys,
        "persist_seen": *persist_seen.lock().unwrap(),
    }))
}
