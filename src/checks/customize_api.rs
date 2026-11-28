//! Differential check adapter for `wprs_customize_api` (`theme:tags-customize`).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_model::customize::controls::{
    DateTimeControl, NavMenuItemControl, NavMenuLocationControl, NewMenuControl,
    SidebarBlockEditorControl, SidebarSection, WidgetAreaCustomizeControl,
    WidgetFormCustomizeControl, nav_menu_control_json, nav_menus_panel_manage_columns,
};
use wprs_model::customize::manager::{CustomizeManager, filter_setting_update};
use wprs_model::customize::selective_refresh::{CustomizePartial, CustomizeSelectiveRefresh};
use wprs_php::{Key, PhpArray, Value};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn json_to_value(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        Json::String(s) => text(s),
        Json::Array(items) => {
            let mut a = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                a.insert(Key::Int(i as i64), json_to_value(item));
            }
            Value::Array(a)
        }
        Json::Object(map) => {
            let mut a = PhpArray::new();
            for (k, val) in map {
                a.insert(key(k), json_to_value(val));
            }
            Value::Array(a)
        }
    }
}

fn value_to_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(*i),
        Value::Float(f) => json!(*f),
        Value::String(b) => Json::String(String::from_utf8_lossy(b).into_owned()),
        Value::Array(a) => {
            let is_seq = a
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, Key::Int(n) if *n == i as i64));
            if is_seq {
                Json::Array(a.iter().map(|(_, val)| value_to_json(val)).collect())
            } else {
                let mut map = serde_json::Map::new();
                for (k, val) in a.iter() {
                    let ks = match k {
                        Key::Int(i) => i.to_string(),
                        Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                    };
                    map.insert(ks, value_to_json(val));
                }
                Json::Object(map)
            }
        }
        Value::Object { class, properties } => {
            let mut map = serde_json::Map::new();
            map.insert("__class".to_owned(), Json::String(class.clone()));
            for (k, val) in properties.iter() {
                let ks = match k {
                    Key::Int(i) => i.to_string(),
                    Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                };
                map.insert(ks, value_to_json(val));
            }
            Json::Object(map)
        }
    }
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc["op"].as_str().unwrap_or("");
    let stylesheet = wprs_options::get(ctx, "stylesheet", None)
        .map_err(|e| e.to_string())?
        .to_string_bytes();
    let template = wprs_options::get(ctx, "template", None)
        .map_err(|e| e.to_string())?
        .to_string_bytes();
    let stylesheet_str = String::from_utf8_lossy(&stylesheet).into_owned();
    let template_str = String::from_utf8_lossy(&template).into_owned();
    let theme_name = crate::wp_theme::wp_get_theme(ctx, &stylesheet)
        .ok()
        .and_then(|t| t.display(ctx, "Name", true).ok())
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
        .unwrap_or_else(|| stylesheet_str.clone());
    let home = String::from_utf8_lossy(
        &wprs_feeds::content::home_url(ctx, b"/").map_err(|e| format!("{e:?}"))?,
    )
    .into_owned();
    let home_host = match wprs_formatting::url_parse::wp_parse_url(home.as_bytes(), -1) {
        Value::Array(a) => a
            .get(&key("host"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default(),
        _ => String::new(),
    };

    match op {
        "partial_basic" => {
            let id = sc["id"].as_str().unwrap_or("blogname");
            let mut pargs = PhpArray::new();
            if let Some(obj) = sc["args"].as_object() {
                for (k, v) in obj {
                    pargs.insert(key(k), json_to_value(v));
                }
            }
            let partial = CustomizePartial::new(id, &pargs);
            let default_render = partial.render(ctx, &Value::Array(PhpArray::new()), |cb, p, _| {
                if cb == "wprs_custom_partial_cb" {
                    text(&format!("rendered:{}", p.id))
                } else {
                    Value::Bool(false)
                }
            });
            let cap_ok = partial.check_capabilities(
                |cap| cap == "edit_theme_options",
                |sid| sid != "forbidden_setting",
            );
            Ok(json!({
                "id_data": value_to_json(&partial.id_data()),
                "json": value_to_json(&partial.json()),
                "render": value_to_json(&default_render),
                "cap_ok": cap_ok,
            }))
        }
        "partial_render_filters" => {
            ctx.hooks.add(
                "customize_partial_render",
                "wprs_cp_r1",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(|_, a| {
                        let s = a
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        text(&format!("{s}|global"))
                    }),
                    accepted_args: 3,
                },
            );
            ctx.hooks.add(
                "customize_partial_render_blogname",
                "wprs_cp_r2",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(|_, a| {
                        let s = a
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        text(&format!("{s}|specific"))
                    }),
                    accepted_args: 3,
                },
            );
            let mut pargs = PhpArray::new();
            pargs.insert(key("render_callback"), text("wprs_custom_partial_cb"));
            let partial = CustomizePartial::new("blogname", &pargs);
            let out = partial.render(ctx, &Value::Array(PhpArray::new()), |_, p, _| {
                text(&format!("base:{}", p.id))
            });
            ctx.hooks
                .remove("customize_partial_render", "wprs_cp_r1", 10);
            ctx.hooks
                .remove("customize_partial_render_blogname", "wprs_cp_r2", 10);
            Ok(value_to_json(&out))
        }
        "selective_refresh" => {
            let mut sr = CustomizeSelectiveRefresh::new();
            let mut pargs = PhpArray::new();
            pargs.insert(key("selector"), text(".site-title"));
            sr.add_partial(ctx, "blogname", &pargs);

            let class_seen = Arc::new(Mutex::new(Vec::<String>::new()));
            let cref = Arc::clone(&class_seen);
            ctx.hooks.add(
                "customize_dynamic_partial_args",
                "wprs_sr_args",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(|_, a| {
                        let id = a
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if id.starts_with("dyn_") {
                            let mut m = PhpArray::new();
                            m.insert(key("selector"), text(&format!(".{id}")));
                            Value::Array(m)
                        } else {
                            a.first().cloned().unwrap_or(Value::Bool(false))
                        }
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "customize_dynamic_partial_class",
                "wprs_sr_cls",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, a| {
                        if let Some(id) = a.get(1)
                            && let Ok(mut g) = cref.lock()
                        {
                            g.push(String::from_utf8_lossy(&id.to_string_bytes()).into_owned());
                        }
                        a.first()
                            .cloned()
                            .unwrap_or_else(|| text("WP_Customize_Partial"))
                    }),
                    accepted_args: 3,
                },
            );
            let added = sr.add_dynamic_partials(
                ctx,
                &[
                    "blogname".to_owned(),
                    "dyn_one".to_owned(),
                    "skip_me".to_owned(),
                ],
            );
            ctx.hooks
                .remove("customize_dynamic_partial_args", "wprs_sr_args", 10);
            ctx.hooks
                .remove("customize_dynamic_partial_class", "wprs_sr_cls", 10);

            let has_dyn = sr.get_partial("dyn_one").is_some();
            let has_skip = sr.get_partial("skip_me").is_some();
            let before_count = sr.partials().len();
            sr.remove_partial("dyn_one");
            let after_count = sr.partials().len();

            sr.init_preview(ctx);
            sr.enqueue_preview_scripts();
            sr.current_partial_id = Some("blogname".to_owned());
            let err_ret = sr.handle_error(2, "Sample warning", Some("file.php"), Some(42));

            Ok(json!({
                "added_ids": added.iter().map(|p| p.id.clone()).collect::<Vec<_>>(),
                "class_seen": class_seen.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "has_dyn": has_dyn,
                "has_skip": has_skip,
                "before_count": before_count,
                "after_count": after_count,
                "err_ret": err_ret,
                "err_count": sr.triggered_errors.len(),
                "script_enqueued": sr.scripts_enqueued.contains(&"customize-selective-refresh".to_owned()),
            }))
        }
        "filter_setting_update" => Ok(json!(filter_setting_update(&text("ignored")))),
        "manager_registries" => {
            let mut mgr = CustomizeManager::new(&stylesheet_str, &template_str, &theme_name);
            let mut sargs = PhpArray::new();
            sargs.insert(key("default"), text("hello"));
            mgr.add_setting(ctx, "my_setting", &sargs);

            ctx.hooks.add(
                "customize_dynamic_setting_args",
                "wprs_cm_ds",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(|_, a| {
                        let id = a
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if id.starts_with("dyn_set_") {
                            let mut m = PhpArray::new();
                            m.insert(key("type"), text("option"));
                            Value::Array(m)
                        } else {
                            a.first().cloned().unwrap_or(Value::Bool(false))
                        }
                    }),
                    accepted_args: 2,
                },
            );
            let dyn_added = mgr.add_dynamic_settings(
                ctx,
                &[
                    "my_setting".to_owned(),
                    "dyn_set_1".to_owned(),
                    "ignored_set".to_owned(),
                ],
            );
            ctx.hooks
                .remove("customize_dynamic_setting_args", "wprs_cm_ds", 10);

            mgr.add_panel("p1", &PhpArray::new());
            mgr.register_panel_type("WP_Customize_Panel");
            mgr.add_section("s1", &PhpArray::new());
            mgr.register_section_type("WP_Customize_Section");
            mgr.add_control("c1", &PhpArray::new());
            mgr.register_control_type("WP_Customize_Control");

            let before = json!({
                "settings": mgr.settings().iter().map(|s| s.id.clone()).collect::<Vec<_>>(),
                "panels": mgr.panels().iter().map(|p| p.id.clone()).collect::<Vec<_>>(),
                "sections": mgr.sections().iter().map(|s| s.id.clone()).collect::<Vec<_>>(),
                "controls": mgr.controls().iter().map(|c| c.id.clone()).collect::<Vec<_>>(),
                "containers": mgr.containers().len(),
                "dyn_added": dyn_added.iter().map(|s| s.id.clone()).collect::<Vec<_>>(),
                "has_s": mgr.get_setting("my_setting").is_some(),
                "has_p": mgr.get_panel("p1").is_some(),
                "has_sec": mgr.get_section("s1").is_some(),
                "has_c": mgr.get_control("c1").is_some(),
            });
            mgr.remove_setting("dyn_set_1");
            mgr.remove_panel("p1");
            mgr.remove_section("s1");
            mgr.remove_control("c1");
            Ok(json!({
                "before": before,
                "after_removed": {
                    "has_dyn_s": mgr.get_setting("dyn_set_1").is_some(),
                    "has_p": mgr.get_panel("p1").is_some(),
                    "has_sec": mgr.get_section("s1").is_some(),
                    "has_c": mgr.get_control("c1").is_some(),
                }
            }))
        }
        "manager_post_values" => {
            let mut mgr = CustomizeManager::new(&stylesheet_str, &template_str, &theme_name);
            let fired = Arc::new(Mutex::new(Vec::<String>::new()));
            let f1 = Arc::clone(&fired);
            let f2 = Arc::clone(&fired);
            ctx.hooks.add(
                "customize_post_value_set_blogname",
                "wprs_cm_pv1",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, _| {
                        if let Ok(mut g) = f1.lock() {
                            g.push("specific".to_owned());
                        }
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "customize_post_value_set",
                "wprs_cm_pv2",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, a| {
                        let id = a
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if let Ok(mut g) = f2.lock() {
                            g.push(format!("generic:{id}"));
                        }
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );
            mgr.set_post_value(ctx, "blogname", text("New Site Title"));
            ctx.hooks
                .remove("customize_post_value_set_blogname", "wprs_cm_pv1", 10);
            ctx.hooks
                .remove("customize_post_value_set", "wprs_cm_pv2", 10);
            let unsanitized = mgr.unsanitized_post_values(false, false);
            let pv_hit = mgr.post_value("blogname", text("fallback"), true);
            let pv_miss = mgr.post_value("missing_key", text("fallback"), true);
            Ok(json!({
                "fired": fired.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "unsanitized_blogname": value_to_json(unsanitized.get(&key("blogname")).unwrap_or(&Value::Null)),
                "pv_hit": value_to_json(&pv_hit),
                "pv_miss": value_to_json(&pv_miss),
            }))
        }
        "manager_validity_and_urls" => {
            let mut mgr = CustomizeManager::new(&stylesheet_str, &template_str, &theme_name);
            mgr.changeset_uuid = "11111111-2222-3333-4444-555555555555".to_owned();
            mgr.messenger_channel = Some("preview-0".to_owned());

            let valid_true = CustomizeManager::prepare_setting_validity_for_js(&Value::Bool(true));
            let mut err_props = PhpArray::new();
            let mut errors = PhpArray::new();
            let mut m1 = PhpArray::new();
            m1.insert(Key::Int(0), text("Bad value."));
            m1.insert(Key::Int(1), text("Try again."));
            errors.insert(key("invalid"), Value::Array(m1));
            let mut err_data = PhpArray::new();
            err_data.insert(key("invalid"), text("extra"));
            err_props.insert(key("errors"), Value::Array(errors));
            err_props.insert(key("error_data"), Value::Array(err_data));
            let wp_err = Value::Object {
                class: "WP_Error".to_owned(),
                properties: err_props,
            };
            let valid_err = CustomizeManager::prepare_setting_validity_for_js(&wp_err);

            let allowed = vec![home.clone()];
            let allowed_hosts = vec![home_host.clone()];
            let state_ok = mgr.add_state_query_params(ctx, &format!("{home}sample/"), &allowed);
            let state_ext = mgr.add_state_query_params(ctx, "https://evil.example/x", &allowed);

            mgr.set_preview_url(ctx, &format!("{home}about/"), &home, &allowed_hosts);
            let prev_ok = mgr.preview_url.clone();
            mgr.set_preview_url(ctx, "https://evil.example/x", &home, &allowed_hosts);
            let prev_bad = mgr.preview_url.clone();

            mgr.set_return_url(ctx, &format!("{home}wp-admin/"), "", &allowed_hosts);
            let ret_ok = mgr.return_url.clone();

            let ios_iphone = CustomizeManager::is_ios(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) Mobile/15E148",
            );
            let ios_desktop =
                CustomizeManager::is_ios("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)");

            let hb_on = CustomizeManager::add_customize_screen_to_heartbeat_settings(
                PhpArray::new(),
                "customize.php",
            );
            let hb_off = CustomizeManager::add_customize_screen_to_heartbeat_settings(
                PhpArray::new(),
                "index.php",
            );

            mgr.store_changeset_revision = true;
            let rev_cs_true = mgr.filter_revision_post_has_changed(false, "customize_changeset");
            mgr.store_changeset_revision = false;
            let rev_cs_false = mgr.filter_revision_post_has_changed(true, "customize_changeset");
            let rev_post = mgr.filter_revision_post_has_changed(true, "post");

            let dep_calls = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
            let dref = Arc::clone(&dep_calls);
            ctx.hooks.add(
                "deprecated_function_run",
                "wprs_cm_dep404",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, a| {
                        let row: Vec<String> = a
                            .iter()
                            .take(3)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .collect();
                        if let Ok(mut g) = dref.lock() {
                            g.push(row);
                        }
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );
            CustomizeManager::customize_preview_override_404_status(ctx);
            ctx.hooks
                .remove("deprecated_function_run", "wprs_cm_dep404", 10);

            let caps_cs = CustomizeManager::grant_edit_post_capability_for_changeset(
                vec!["edit_posts".to_owned()],
                "edit_post",
                Some("customize_changeset"),
            );
            let caps_other = CustomizeManager::grant_edit_post_capability_for_changeset(
                vec!["edit_posts".to_owned()],
                "edit_post",
                Some("post"),
            );

            Ok(json!({
                "valid_true": value_to_json(&valid_true),
                "valid_err": value_to_json(&valid_err),
                "state_ok": state_ok,
                "state_ext": state_ext,
                "prev_ok": prev_ok,
                "prev_bad": prev_bad,
                "ret_ok": ret_ok,
                "ios_iphone": ios_iphone,
                "ios_desktop": ios_desktop,
                "hb_on": value_to_json(&Value::Array(hb_on)),
                "hb_off": value_to_json(&Value::Array(hb_off)),
                "rev": [rev_cs_true, rev_cs_false, rev_post],
                "dep404": dep_calls.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "theme_name": mgr.theme_name(),
                "current_theme": value_to_json(&mgr.current_theme(&text("ignored"))),
                "template_root": mgr.get_template_root(),
                "stylesheet_root": mgr.get_stylesheet_root(),
                "caps_cs": caps_cs,
                "caps_other": caps_other,
            }))
        }
        "date_time_control" => {
            let ctrl = DateTimeControl {
                min_year: 2000,
                max_year: 2050,
                allow_past_date: false,
                include_time: true,
                twelve_hour_format: false,
                ..Default::default()
            };
            let j = ctrl.json(PhpArray::new());
            let months = DateTimeControl::get_month_choices();
            let offsets: Vec<String> = [-5.5, -5.0, 0.0, 5.75, 9.25]
                .into_iter()
                .map(DateTimeControl::format_gmt_offset)
                .collect();
            let tz_utc = DateTimeControl::get_timezone_info("", 0, 1_700_000_000);
            let tz_off = DateTimeControl::get_timezone_info("", -5, 1_700_000_000);
            let tz_bad = DateTimeControl::get_timezone_info("Not/A_Zone", 0, 1_700_000_000);
            let tz_named = DateTimeControl::get_timezone_info("UTC", 0, 1_700_000_000);
            Ok(json!({
                "json": value_to_json(&Value::Array(j)),
                "months": value_to_json(&Value::Array(months)),
                "offsets": offsets,
                "tz_utc": value_to_json(&Value::Array(tz_utc)),
                "tz_off": value_to_json(&Value::Array(tz_off)),
                "tz_bad": value_to_json(&Value::Array(tz_bad)),
                "tz_named": value_to_json(&Value::Array(tz_named)),
            }))
        }
        "controls_and_sections" => {
            let sec = SidebarSection::new("sidebar-1");
            let sec_json = sec.json(PhpArray::new());
            let sec_active_yes = sec.active_callback(|id| id == "sidebar-1");
            let sec_active_no = sec.active_callback(|_| false);

            let mut loc = NavMenuLocationControl::new("primary");
            loc.label = "Primary Menu".to_owned();
            loc.description = "Choose a menu.".to_owned();
            loc.choices = vec![
                ("0".to_owned(), "— Select —".to_owned()),
                ("42".to_owned(), "Main Nav".to_owned()),
            ];
            loc.value = "42".to_owned();
            loc.link_attr = "data-customize-setting-key-link=\"default\"".to_owned();
            let loc_json = loc.to_json(PhpArray::new());
            let loc_html_selected = loc.render_content(ctx);
            loc.value = "0".to_owned();
            let loc_html_empty_val = loc.render_content(ctx);
            loc.choices.clear();
            let loc_html_no_choices = loc.render_content(ctx);

            let dep_calls = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
            let dref = Arc::clone(&dep_calls);
            ctx.hooks.add(
                "deprecated_function_run",
                "wprs_ctl_dep",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, a| {
                        let row: Vec<String> = a
                            .iter()
                            .take(3)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .collect();
                        if let Ok(mut g) = dref.lock() {
                            g.push(row);
                        }
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );
            let nmc = NewMenuControl::new(ctx, "new_menu_ctrl");
            let nmc_html = nmc.render_content(ctx);
            let cols = nav_menus_panel_manage_columns(ctx);
            ctx.hooks
                .remove("deprecated_function_run", "wprs_ctl_dep", 10);

            let sbec = SidebarBlockEditorControl::new("sidebars_widgets[sidebar-1]");
            let sbec_html = sbec.render_content();

            let wac = WidgetAreaCustomizeControl::new("sidebars_widgets[sidebar-1]", "sidebar-1");
            let wac_json = wac.to_json(PhpArray::new());
            let wac_html = wac.render_content(ctx);

            let mut wfc = WidgetFormCustomizeControl::new(
                "widget_search[2]",
                "search-2",
                "search",
                "sidebar-1",
            );
            wfc.width = Some(250);
            wfc.height = Some(200);
            wfc.is_wide = false;
            let wfc_json = wfc.to_json(PhpArray::new(), None, None);
            let wfc_html = wfc.render_content();
            let wfc_active = wfc.active_callback(|id| id == "search-2");

            let nav_menu_json = nav_menu_control_json(PhpArray::new(), 77);

            let item_ctl = NavMenuItemControl::new("nav_menu_item[99]", 99);
            let item_json = item_ctl.json(PhpArray::new());
            let custom_fields_fired = Arc::new(Mutex::new(0i64));
            let cf_ref = Arc::clone(&custom_fields_fired);
            ctx.hooks.add(
                "wp_nav_menu_item_custom_fields_customize_template",
                "wprs_nmi_cf",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, _| {
                        if let Ok(mut g) = cf_ref.lock() {
                            *g += 1;
                        }
                        Value::Null
                    }),
                    accepted_args: 0,
                },
            );
            NavMenuItemControl::fire_custom_fields_template_action(ctx);
            ctx.hooks.remove(
                "wp_nav_menu_item_custom_fields_customize_template",
                "wprs_nmi_cf",
                10,
            );

            Ok(json!({
                "sec_json": value_to_json(&Value::Array(sec_json)),
                "sec_active": [sec_active_yes, sec_active_no],
                "loc_json": value_to_json(&Value::Array(loc_json)),
                "loc_html_selected": loc_html_selected.trim(),
                "loc_html_empty_val": loc_html_empty_val.trim(),
                "loc_html_no_choices": loc_html_no_choices,
                "nmc_type": nmc.kind,
                "nmc_html": nmc_html.trim(),
                "cols": value_to_json(&Value::Array(cols)),
                "dep_calls": dep_calls.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "sbec_type": sbec.kind,
                "sbec_html": sbec_html,
                "wac_json": value_to_json(&Value::Array(wac_json)),
                "wac_html": wac_html.trim(),
                "wfc_json": value_to_json(&Value::Array(wfc_json)),
                "wfc_html": wfc_html,
                "wfc_active": wfc_active,
                "nav_menu_json": value_to_json(&Value::Array(nav_menu_json)),
                "item_json": value_to_json(&Value::Array(item_json)),
                "custom_fields_fired": *custom_fields_fired.lock().unwrap_or_else(|e| e.into_inner()),
            }))
        }
        other => Err(format!("unknown customize_api op: {other}")),
    }
}
