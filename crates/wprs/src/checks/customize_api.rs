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
use wprs_model::customize::nav_menus::{
    CustomizeErrorInfo, CustomizeNavMenus, NavMenuItemResolver, NavMenuItemSetting,
    NavMenuQueryTerm, NavMenuSetting,
};
use wprs_model::customize::selective_refresh::{CustomizePartial, CustomizeSelectiveRefresh};
use wprs_model::customize::setting::{AggregatedMultidimensionals, MultidimensionalSetting};
use wprs_model::customize::widgets::{
    AvailableWidgetInput, CustomizeWidgetsController, RegisteredSidebarInfo,
};
use wprs_model::widgets_api::WidgetRegistry;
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
        "nav_menu_setting" => {
            let err_no_nm = NavMenuSetting::new(false, "nav_menu[-1]", &PhpArray::new())
                .err()
                .map(Json::String)
                .unwrap_or(Json::Null);
            let err_bad_id = NavMenuSetting::new(true, "bad_id", &PhpArray::new())
                .err()
                .map(Json::String)
                .unwrap_or(Json::Null);

            let mut s = NavMenuSetting::new(true, "nav_menu[-5]", &PhpArray::new())
                .map_err(|e| format!("unexpected err: {e}"))?;
            let san_false = s.sanitize(ctx, &Value::Bool(false));
            let san_str = s.sanitize(ctx, &text("nope"));
            let mut empty_in = PhpArray::new();
            empty_in.insert(key("name"), text("   "));
            empty_in.insert(key("description"), text("<b>hi</b> there"));
            empty_in.insert(key("parent"), Value::Int(-3));
            empty_in.insert(key("auto_add"), Value::Int(1));
            let san_empty = s.sanitize(ctx, &Value::Array(empty_in));
            let mut norm_in = PhpArray::new();
            norm_in.insert(key("name"), text("  Main & Top  "));
            norm_in.insert(key("description"), text("Footer links"));
            norm_in.insert(key("parent"), Value::Int(4));
            norm_in.insert(key("auto_add"), Value::Bool(false));
            norm_in.insert(key("extra"), Value::Int(1));
            let san_norm = s.sanitize(ctx, &Value::Array(norm_in));

            let mut base_opts = PhpArray::new();
            let mut aa = PhpArray::new();
            aa.insert(Key::Int(0), Value::Int(10));
            base_opts.insert(key("auto_add"), Value::Array(aa));
            let opts_added = s.filter_nav_menu_options_value(&base_opts, -5, true);
            let opts_removed = s.filter_nav_menu_options_value(&opts_added, -5, false);

            let dep_calls = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
            let dref = Arc::clone(&dep_calls);
            ctx.hooks.add(
                "deprecated_function_run",
                "wprs_nms_dep",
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
            let mk_name = |n: &str| {
                let mut a = PhpArray::new();
                a.insert(key("name"), text(n));
                a
            };
            let cmp_lt = NavMenuSetting::sort_menus_by_orderby(
                ctx,
                "name",
                &mk_name("Alpha"),
                &mk_name("Beta"),
            );
            let cmp_eq = NavMenuSetting::sort_menus_by_orderby(
                ctx,
                "name",
                &mk_name("Same"),
                &mk_name("Same"),
            );
            let cmp_gt = NavMenuSetting::sort_menus_by_orderby(
                ctx,
                "name",
                &mk_name("Zeta"),
                &mk_name("Alpha"),
            );
            ctx.hooks
                .remove("deprecated_function_run", "wprs_nms_dep", 10);

            let empty_opts = PhpArray::new();
            let val_default = s.value(|_| None, &empty_opts);
            let mut pv = PhpArray::new();
            pv.insert(key("name"), text("Preview Menu"));
            pv.insert(key("description"), text("D"));
            pv.insert(key("parent"), Value::Int(0));
            pv.insert(key("auto_add"), Value::Bool(true));
            s.post_value = Some(Value::Array(pv));
            let prev1 = s.preview(|_| None, &empty_opts);
            let prev2 = s.preview(|_| None, &empty_opts);
            let val_preview = s.value(|_| None, &empty_opts);

            let mut opt2 = PhpArray::new();
            let mut aa2 = PhpArray::new();
            aa2.insert(Key::Int(0), Value::Int(2));
            opt2.insert(key("auto_add"), Value::Array(aa2));
            let filtered_opts = s.filter_nav_menu_options(&opt2, |_| None);
            let filtered_obj_hit = s.filter_wp_get_nav_menu_object(
                ctx,
                Value::Null,
                &Value::Int(-5),
                |_| None,
                &empty_opts,
            );
            let filtered_obj_miss = s.filter_wp_get_nav_menu_object(
                ctx,
                text("orig"),
                &text("-5"),
                |_| None,
                &empty_opts,
            );
            let mut zebra = PhpArray::new();
            zebra.insert(key("term_id"), Value::Int(99));
            zebra.insert(key("name"), text("Zebra"));
            let mut sort_args = PhpArray::new();
            sort_args.insert(key("orderby"), text("name"));
            let filtered_menus: Vec<Json> = s
                .filter_wp_get_nav_menus(ctx, vec![zebra], &sort_args, |_| None, &empty_opts)
                .into_iter()
                .map(|m| value_to_json(&Value::Array(m)))
                .collect();

            let mut s_clean = NavMenuSetting::new(true, "nav_menu[99999]", &PhpArray::new())
                .map_err(|e| format!("unexpected err: {e}"))?;
            let clean_prev = s_clean.preview(|_| None, &empty_opts);

            // Update scenarios
            let mut s_del_ph = NavMenuSetting::new(true, "nav_menu[-9]", &PhpArray::new())
                .map_err(|e| format!("unexpected err: {e}"))?;
            let del_ph_ok = s_del_ph.update(
                &Value::Bool(false),
                |_| Ok(()),
                |_, _, _, _| Ok(1),
                PhpArray::new,
                |_| {},
            );
            let del_ph_resp =
                s_del_ph.amend_customize_save_response(PhpArray::new(), |_| None, &empty_opts);

            // Simulate term store for insert + collision rename + real delete
            let mut store_menus: Vec<(i64, String, String, i64)> = Vec::new();
            let stored_opts = std::cell::RefCell::new(PhpArray::new());
            let mut next_term_id = 500i64;

            let mut s_ins1 = NavMenuSetting::new(true, "nav_menu[-11]", &PhpArray::new())
                .map_err(|e| format!("unexpected err: {e}"))?;
            let mut ins1_val = PhpArray::new();
            ins1_val.insert(key("name"), text("WprsTestMenu"));
            ins1_val.insert(key("description"), text("Desc1"));
            ins1_val.insert(key("parent"), Value::Int(0));
            ins1_val.insert(key("auto_add"), Value::Bool(true));
            let ins1_ok = s_ins1.update(
                &Value::Array(ins1_val),
                |_| Ok(()),
                |_id, name, desc, parent| {
                    if store_menus.iter().any(|(_, n, _, _)| n == name) {
                        return Err(CustomizeErrorInfo::new("menu_exists", "Menu exists"));
                    }
                    let id = next_term_id;
                    next_term_id += 1;
                    store_menus.push((id, name.to_owned(), desc.to_owned(), parent));
                    Ok(id)
                },
                || stored_opts.borrow().clone(),
                |o| *stored_opts.borrow_mut() = o,
            );
            let mut ins1_resp = s_ins1.amend_customize_save_response(
                PhpArray::new(),
                |tid| {
                    store_menus
                        .iter()
                        .find(|(id, _, _, _)| *id == tid)
                        .map(|(id, n, d, p)| {
                            let mut a = PhpArray::new();
                            a.insert(key("term_id"), Value::Int(*id));
                            a.insert(key("name"), text(n));
                            a.insert(key("description"), text(d));
                            a.insert(key("parent"), Value::Int(*p));
                            a
                        })
                },
                &stored_opts.borrow(),
            );
            if let Some(Value::Array(updates)) = ins1_resp.get_mut(&key("nav_menu_updates"))
                && let Some(Value::Array(first)) = updates.get_mut(&Key::Int(0))
            {
                let tid = first
                    .remove(&key("term_id"))
                    .map(|v| v.to_int())
                    .unwrap_or(0);
                first.insert(key("term_id_positive"), Value::Bool(tid > 0));
            }

            let mut s_ins2 = NavMenuSetting::new(true, "nav_menu[-12]", &PhpArray::new())
                .map_err(|e| format!("unexpected err: {e}"))?;
            let mut ins2_val = PhpArray::new();
            ins2_val.insert(key("name"), text("WprsTestMenu"));
            ins2_val.insert(key("description"), text(""));
            ins2_val.insert(key("parent"), Value::Int(0));
            ins2_val.insert(key("auto_add"), Value::Bool(false));
            let ins2_ok = s_ins2.update(
                &Value::Array(ins2_val),
                |_| Ok(()),
                |_id, name, desc, parent| {
                    if store_menus.iter().any(|(_, n, _, _)| n == name) {
                        return Err(CustomizeErrorInfo::new("menu_exists", "Menu exists"));
                    }
                    let id = next_term_id;
                    next_term_id += 1;
                    store_menus.push((id, name.to_owned(), desc.to_owned(), parent));
                    Ok(id)
                },
                || stored_opts.borrow().clone(),
                |o| *stored_opts.borrow_mut() = o,
            );
            let ins2_name = store_menus
                .iter()
                .find(|(id, _, _, _)| *id == s_ins2.term_id)
                .map(|(_, n, _, _)| n.clone())
                .unwrap_or_default();

            let mut s_del_real = NavMenuSetting::new(
                true,
                &format!("nav_menu[{}]", s_ins1.term_id),
                &PhpArray::new(),
            )
            .map_err(|e| format!("unexpected err: {e}"))?;
            let del_real_ok = s_del_real.update(
                &Value::Bool(false),
                |tid| {
                    store_menus.retain(|(id, _, _, _)| *id != tid);
                    Ok(())
                },
                |_, _, _, _| Ok(1),
                || stored_opts.borrow().clone(),
                |o| *stored_opts.borrow_mut() = o,
            );

            Ok(json!({
                "err_no_nm": err_no_nm,
                "err_bad_id": err_bad_id,
                "san_false": value_to_json(&san_false),
                "san_str": value_to_json(&san_str),
                "san_empty": value_to_json(&san_empty),
                "san_norm": value_to_json(&san_norm),
                "opts_added": value_to_json(&Value::Array(opts_added)),
                "opts_removed": value_to_json(&Value::Array(opts_removed)),
                "cmp": [cmp_lt, cmp_eq, cmp_gt],
                "dep_calls": dep_calls.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "val_default": value_to_json(&val_default),
                "prev": [prev1, prev2, clean_prev],
                "val_preview": value_to_json(&val_preview),
                "filtered_opts": value_to_json(&Value::Array(filtered_opts)),
                "filtered_obj_hit": value_to_json(&filtered_obj_hit),
                "filtered_obj_miss": value_to_json(&filtered_obj_miss),
                "filtered_menus": filtered_menus,
                "del_ph": [del_ph_ok, value_to_json(&Value::Array(del_ph_resp))],
                "ins1": [ins1_ok, value_to_json(&Value::Array(ins1_resp))],
                "ins2": [ins2_ok, ins2_name],
                "del_real": [del_real_ok, s_del_real.update_status],
            }))
        }
        "nav_menu_item_setting" => {
            struct FixtureResolver {
                post5_title: String,
                post5_url: String,
                cat1_name: String,
                cat1_url: String,
            }
            impl NavMenuItemResolver for FixtureResolver {
                fn post_title(&mut self, post_id: i64) -> Option<String> {
                    (post_id == 5).then(|| self.post5_title.clone())
                }
                fn post_permalink(&mut self, post_id: i64) -> Option<String> {
                    (post_id == 5).then(|| self.post5_url.clone())
                }
                fn post_nav_menu_ids(&mut self, _post_id: i64) -> Vec<i64> {
                    Vec::new()
                }
                fn term_name(&mut self, term_id: i64, taxonomy: &str) -> Option<String> {
                    (term_id == 1 && taxonomy == "category").then(|| self.cat1_name.clone())
                }
                fn term_link(&mut self, term_id: i64, taxonomy: &str) -> Option<String> {
                    (term_id == 1 && taxonomy == "category").then(|| self.cat1_url.clone())
                }
                fn post_type_exists(&self, post_type: &str) -> bool {
                    matches!(post_type, "post" | "page" | "attachment")
                }
                fn post_type_singular_label(&self, post_type: &str) -> Option<String> {
                    match post_type {
                        "post" => Some("Post".to_owned()),
                        "page" => Some("Page".to_owned()),
                        _ => None,
                    }
                }
                fn post_type_archives_label(&self, post_type: &str) -> Option<String> {
                    match post_type {
                        "post" => Some("Post Archives".to_owned()),
                        "page" => Some("Page Archives".to_owned()),
                        _ => None,
                    }
                }
                fn post_type_archive_link(&mut self, _post_type: &str) -> Option<String> {
                    None
                }
                fn taxonomy_exists(&self, taxonomy: &str) -> bool {
                    matches!(taxonomy, "category" | "post_tag")
                }
                fn taxonomy_singular_label(&self, taxonomy: &str) -> Option<String> {
                    match taxonomy {
                        "category" => Some("Category".to_owned()),
                        "post_tag" => Some("Tag".to_owned()),
                        _ => None,
                    }
                }
                fn setup_nav_menu_item_post(&mut self, _post_id: i64) -> Option<(PhpArray, bool)> {
                    None
                }
            }

            let post5 = wprs_theme::classic::post::get_post(ctx, 5)
                .map_err(|e| format!("{e}"))?
                .ok_or_else(|| "fixture post 5 missing".to_owned())?;
            let post5_title = post5
                .iter()
                .find(|(k, _)| k == "post_title")
                .and_then(|(_, v)| v.as_ref())
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default();
            let post5_url = String::from_utf8_lossy(
                &wprs_theme::classic::post::get_permalink_of(ctx, &post5)
                    .map_err(|e| format!("{e}"))?,
            )
            .into_owned();
            let prefix = ctx.database.prefix().to_owned();
            let cat_rows = ctx
                .database
                .query_rows(
                    &mut ctx.connection,
                    &format!("SELECT name FROM {prefix}terms WHERE term_id = 1"),
                )
                .map_err(|e| format!("{e}"))?;
            let cat1_name = cat_rows
                .first()
                .and_then(|r| r.first())
                .and_then(|(_, v)| v.as_ref())
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_else(|| "Uncategorized".to_owned());
            let home_url = String::from_utf8_lossy(
                &wprs_theme::classic::general::home_url(ctx, "").map_err(|e| format!("{e}"))?,
            )
            .into_owned();
            let mut resolver = FixtureResolver {
                post5_title,
                post5_url,
                cat1_name,
                cat1_url: format!("{home_url}/?cat=1"),
            };

            let err_no_nm = NavMenuItemSetting::new(
                false,
                "nav_menu_item[-1]",
                &PhpArray::new(),
                &mut resolver,
            )
            .err()
            .map(Json::String)
            .unwrap_or(Json::Null);
            let err_bad_id =
                NavMenuItemSetting::new(true, "bad_item", &PhpArray::new(), &mut resolver)
                    .err()
                    .map(Json::String)
                    .unwrap_or(Json::Null);
            let mut missing_args = PhpArray::new();
            let mut missing_val = PhpArray::new();
            missing_val.insert(key("title"), text("OnlyTitle"));
            missing_args.insert(key("value"), Value::Array(missing_val));
            let err_missing =
                NavMenuItemSetting::new(true, "nav_menu_item[-2]", &missing_args, &mut resolver)
                    .err()
                    .map(Json::String)
                    .unwrap_or(Json::Null);

            let mut init_val = PhpArray::new();
            init_val.insert(key("object_id"), text("5"));
            init_val.insert(key("object"), text("post"));
            init_val.insert(key("menu_item_parent"), text("0"));
            init_val.insert(key("menu_order"), Value::Int(3));
            init_val.insert(key("type"), text("post_type"));
            init_val.insert(key("title"), text("My Link"));
            init_val.insert(key("url"), text("https://example.com/"));
            init_val.insert(key("target"), text("_blank"));
            init_val.insert(key("attr_title"), text("Attr"));
            init_val.insert(key("description"), text("Short desc"));
            let mut cls = PhpArray::new();
            cls.insert(Key::Int(0), text("cls-a"));
            cls.insert(Key::Int(1), text("cls-b"));
            init_val.insert(key("classes"), Value::Array(cls));
            let mut xfn = PhpArray::new();
            xfn.insert(Key::Int(0), text("noopener"));
            xfn.insert(Key::Int(1), text("nofollow"));
            init_val.insert(key("xfn"), Value::Array(xfn));
            init_val.insert(key("post_status"), text("publish"));
            init_val.insert(key("nav_menu_term_id"), text("10"));
            init_val.insert(key("ID"), Value::Int(999));
            init_val.insert(key("post_type"), text("nav_menu_item"));
            let mut init_args = PhpArray::new();
            init_args.insert(key("value"), Value::Array(init_val));

            let mut item_s =
                NavMenuItemSetting::new(true, "nav_menu_item[-7]", &init_args, &mut resolver)
                    .map_err(|e| format!("unexpected err: {e}"))?;
            let val_init = item_s.value(ctx, &mut resolver);
            let js_val_init = item_s.js_value(ctx, &mut resolver);
            item_s.flush_cached_value(10, -7);
            let val_after_flush = item_s.value(ctx, &mut resolver);

            let mk_item = |t: &str, o: &str, oid: i64| {
                let mut a = PhpArray::new();
                a.insert(key("type"), text(t));
                a.insert(key("object"), text(o));
                a.insert(key("object_id"), Value::Int(oid));
                a
            };
            let type_labels = json!({
                "post": item_s.get_type_label(&mk_item("post_type", "post", 0), &resolver),
                "unknown_pt": item_s.get_type_label(&mk_item("post_type", "bogus_pt", 0), &resolver),
                "cat": item_s.get_type_label(&mk_item("taxonomy", "category", 0), &resolver),
                "unknown_tax": item_s.get_type_label(&mk_item("taxonomy", "bogus_tax", 0), &resolver),
                "archive": item_s.get_type_label(&mk_item("post_type_archive", "post", 0), &resolver),
                "custom": item_s.get_type_label(&mk_item("custom", "", 0), &resolver),
            });
            let orig_titles = json!({
                "post5": item_s.get_original_title(ctx, &mk_item("post_type", "post", 5), &mut resolver),
                "cat1": item_s.get_original_title(ctx, &mk_item("taxonomy", "category", 1), &mut resolver),
                "archive": item_s.get_original_title(ctx, &mk_item("post_type_archive", "post", 0), &mut resolver),
                "custom": item_s.get_original_title(ctx, &mk_item("custom", "", 0), &mut resolver),
            });

            let hooks_seen = Arc::new(Mutex::new(Vec::<String>::new()));
            let add_tag_hook = |ctx: &mut Ctx, hook: &str, id: &str, suffix: &'static str| {
                let hr = Arc::clone(&hooks_seen);
                let hname = hook.to_owned();
                ctx.hooks.add(
                    hook,
                    id,
                    10,
                    wprs_hooks::Callback {
                        function: Arc::new(move |_, a| {
                            if let Ok(mut g) = hr.lock() {
                                g.push(hname.clone());
                            }
                            let s = a
                                .first()
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            text(&format!("{s}{suffix}"))
                        }),
                        accepted_args: 1,
                    },
                );
            };
            add_tag_hook(ctx, "title_save_pre", "wprs_nmi_t", " [T]");
            add_tag_hook(ctx, "excerpt_save_pre", "wprs_nmi_e", " [E]");
            add_tag_hook(ctx, "content_save_pre", "wprs_nmi_c", " [C]");

            let san_false = item_s.sanitize(ctx, &Value::Bool(false)).unwrap();
            let san_str = item_s.sanitize(ctx, &text("bad")).unwrap();
            let mut san_in = PhpArray::new();
            san_in.insert(key("object_id"), text("-4"));
            san_in.insert(key("type"), text("Custom-Type!"));
            san_in.insert(key("object"), text("My_Obj"));
            san_in.insert(key("target"), text("_BLANK"));
            san_in.insert(key("title"), text("Hello"));
            san_in.insert(key("attr_title"), text("Tip"));
            san_in.insert(key("description"), text("Desc"));
            san_in.insert(key("classes"), text("good bad$class %20x"));
            let mut xfn_in = PhpArray::new();
            xfn_in.insert(Key::Int(0), text("rel-a"));
            xfn_in.insert(Key::Int(1), text("rel!b"));
            san_in.insert(key("xfn"), Value::Array(xfn_in));
            san_in.insert(key("url"), text("https://example.org/a?b=1"));
            san_in.insert(key("status"), text("pending"));
            san_in.insert(key("position"), text("5"));
            san_in.insert(key("nav_menu_term_id"), text("-2"));
            let san_ok = item_s.sanitize(ctx, &Value::Array(san_in)).unwrap();

            let mut bad_url_in = PhpArray::new();
            bad_url_in.insert(key("url"), text("javascript:alert(1)"));
            let san_bad_url = match item_s.sanitize(ctx, &Value::Array(bad_url_in)) {
                Err(e) => json!([e.code, e.message]),
                Ok(v) => value_to_json(&v),
            };
            ctx.hooks.remove("title_save_pre", "wprs_nmi_t", 10);
            ctx.hooks.remove("excerpt_save_pre", "wprs_nmi_e", 10);
            ctx.hooks.remove("content_save_pre", "wprs_nmi_c", 10);

            let mut pv = NavMenuItemSetting::default_value();
            pv.insert(key("object_id"), Value::Int(5));
            pv.insert(key("object"), text("post"));
            pv.insert(key("position"), Value::Int(2));
            pv.insert(key("type"), text("post_type"));
            pv.insert(key("attr_title"), text("TipTitle"));
            pv.insert(key("description"), text("One two three"));
            pv.insert(key("classes"), text("a b"));
            pv.insert(key("nav_menu_term_id"), Value::Int(77));
            item_s.post_value = Some(Value::Array(pv));
            let prev_ok = item_s.preview(ctx, &mut resolver);

            add_tag_hook(ctx, "nav_menu_attr_title", "wprs_nmi_at", "!");
            add_tag_hook(ctx, "nav_menu_description", "wprs_nmi_ds", "!");
            let hr_su = Arc::clone(&hooks_seen);
            ctx.hooks.add(
                "wp_setup_nav_menu_item",
                "wprs_nmi_su",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, a| {
                        if let Ok(mut g) = hr_su.lock() {
                            g.push("wp_setup_nav_menu_item".to_owned());
                        }
                        a.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 1,
                },
            );
            let as_post = item_s.value_as_wp_post_nav_menu_item(ctx, 1, &mut resolver);
            let mut existing = PhpArray::new();
            existing.insert(key("db_id"), Value::Int(101));
            existing.insert(key("menu_order"), Value::Int(5));
            existing.insert(key("_invalid"), Value::Bool(false));
            let filtered_items =
                item_s.filter_wp_get_nav_menu_items(ctx, vec![existing], 77, 1, &mut resolver);
            ctx.hooks.remove("nav_menu_attr_title", "wprs_nmi_at", 10);
            ctx.hooks.remove("nav_menu_description", "wprs_nmi_ds", 10);
            ctx.hooks
                .remove("wp_setup_nav_menu_item", "wprs_nmi_su", 10);

            let mk_sort = |db_id: i64, order: i64, inv: bool| {
                let mut a = PhpArray::new();
                a.insert(key("db_id"), Value::Int(db_id));
                a.insert(key("menu_order"), Value::Int(order));
                a.insert(key("_invalid"), Value::Bool(inv));
                a
            };
            let mut sort_args = PhpArray::new();
            sort_args.insert(key("output"), text("ARRAY_A"));
            sort_args.insert(key("output_key"), text("menu_order"));
            let sorted_out: Vec<Json> = NavMenuItemSetting::sort_wp_get_nav_menu_items(
                vec![
                    mk_sort(10, 5, false),
                    mk_sort(11, 1, true),
                    mk_sort(12, 2, false),
                ],
                &sort_args,
                false,
            )
            .into_iter()
            .map(|a| {
                json!({
                    "db_id": a.get(&key("db_id")).map(Value::to_int).unwrap_or(0),
                    "menu_order": a.get(&key("menu_order")).map(Value::to_int).unwrap_or(0),
                })
            })
            .collect();

            let mut s_del = NavMenuItemSetting::new(
                true,
                "nav_menu_item[-20]",
                &PhpArray::new(),
                &mut resolver,
            )?;
            let del_ok = s_del.update(
                &Value::Bool(false),
                |_| true,
                |_| Ok(1),
                |_| Ok(1),
                |_, _, _| Ok(1),
            );
            let del_resp = s_del.amend_customize_save_response(PhpArray::new());

            let mut s_bad_menu = NavMenuItemSetting::new(
                true,
                "nav_menu_item[-21]",
                &PhpArray::new(),
                &mut resolver,
            )?;
            let mut bad_menu_val = NavMenuItemSetting::default_value();
            bad_menu_val.insert(key("nav_menu_term_id"), Value::Int(-999));
            let bad_menu_ok = s_bad_menu.update(
                &Value::Array(bad_menu_val),
                |_| true,
                |_| Err(CustomizeErrorInfo::new("unexpected_nav_menu_setting", "")),
                |_| Ok(1),
                |_, _, _| Ok(1),
            );
            let bad_menu_resp = s_bad_menu.amend_customize_save_response(PhpArray::new());

            let mut s_bad_parent = NavMenuItemSetting::new(
                true,
                "nav_menu_item[-22]",
                &PhpArray::new(),
                &mut resolver,
            )?;
            let mut bad_parent_val = NavMenuItemSetting::default_value();
            bad_parent_val.insert(key("menu_item_parent"), Value::Int(-888));
            let bad_parent_ok = s_bad_parent.update(
                &Value::Array(bad_parent_val),
                |_| true,
                |_| Ok(1),
                |_| {
                    Err(CustomizeErrorInfo::new(
                        "unexpected_nav_menu_item_setting",
                        "",
                    ))
                },
                |_, _, _| Ok(1),
            );
            let bad_parent_resp = s_bad_parent.amend_customize_save_response(PhpArray::new());

            let get_field = |name: &str| {
                as_post
                    .get(&key(name))
                    .map(value_to_json)
                    .unwrap_or(Json::Null)
            };

            Ok(json!({
                "err_no_nm": err_no_nm,
                "err_bad_id": err_bad_id,
                "err_missing": err_missing,
                "val_init": value_to_json(&val_init),
                "js_val_init": value_to_json(&js_val_init),
                "val_after_flush": value_to_json(&val_after_flush),
                "type_labels": type_labels,
                "orig_titles": orig_titles,
                "san_false": value_to_json(&san_false),
                "san_str": value_to_json(&san_str),
                "san_ok": value_to_json(&san_ok),
                "san_bad_url": san_bad_url,
                "prev_ok": prev_ok,
                "hooks_seen": hooks_seen.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "as_post": {
                    "ID": get_field("ID"),
                    "db_id": get_field("db_id"),
                    "post_type": get_field("post_type"),
                    "post_status": get_field("post_status"),
                    "menu_order": get_field("menu_order"),
                    "title": get_field("title"),
                    "post_title": get_field("post_title"),
                    "classes": get_field("classes"),
                    "url": get_field("url"),
                    "attr_title": get_field("attr_title"),
                    "description": get_field("description"),
                    "post_author": get_field("post_author"),
                    "type_label": get_field("type_label"),
                },
                "filtered_count": filtered_items.len(),
                "sorted_out": sorted_out,
                "del": [del_ok, value_to_json(&Value::Array(del_resp))],
                "bad_menu": [bad_menu_ok, value_to_json(&Value::Array(bad_menu_resp))],
                "bad_parent": [bad_parent_ok, value_to_json(&Value::Array(bad_parent_resp))],
            }))
        }
        "nav_menus_manager" => {
            let mut nm = CustomizeNavMenus::default();
            let intvals = vec![
                CustomizeNavMenus::intval_base10(&text("0123")),
                CustomizeNavMenus::intval_base10(&text("-42abc")),
                CustomizeNavMenus::intval_base10(&text("  +99")),
                CustomizeNavMenus::intval_base10(&Value::Int(0)),
                CustomizeNavMenus::intval_base10(&text("")),
            ];
            let dyn_args = json!({
                "menu": value_to_json(&CustomizeNavMenus::filter_dynamic_setting_args(Value::Bool(false), "nav_menu[-3]")),
                "item": value_to_json(&CustomizeNavMenus::filter_dynamic_setting_args(Value::Bool(false), "nav_menu_item[12]")),
                "other": value_to_json(&CustomizeNavMenus::filter_dynamic_setting_args(Value::Bool(false), "blogname")),
            });
            let mk_type = |t: &str| {
                let mut a = PhpArray::new();
                a.insert(key("type"), text(t));
                a
            };
            let dyn_cls = json!({
                "menu": CustomizeNavMenus::filter_dynamic_setting_class("WP_Customize_Setting", "nav_menu[-3]", &mk_type("nav_menu")),
                "item": CustomizeNavMenus::filter_dynamic_setting_class("WP_Customize_Setting", "nav_menu_item[12]", &mk_type("nav_menu_item")),
                "other": CustomizeNavMenus::filter_dynamic_setting_class("WP_Customize_Setting", "blogname", &mk_type("option")),
            });
            let hex = "a".repeat(32);
            let part_hit = CustomizeNavMenus::customize_dynamic_partial_args(
                Value::Bool(false),
                &format!("nav_menu_instance[{hex}]"),
            );
            let part_miss = CustomizeNavMenus::customize_dynamic_partial_args(
                Value::Bool(false),
                "nav_menu_instance[short]",
            );

            // Alphabetically sorted sample_args to match PHP ksort($sample_args)
            let mut ksorted = PhpArray::new();
            ksorted.insert(key("container"), text("div"));
            ksorted.insert(key("echo"), Value::Bool(true));
            ksorted.insert(key("fallback_cb"), text("wp_page_menu"));
            ksorted.insert(key("menu"), text(""));
            ksorted.insert(key("theme_location"), text("primary"));
            ksorted.insert(key("walker"), text(""));
            let direct_hmac = CustomizeNavMenus::hash_nav_menu_args(ctx, &ksorted);

            let mut sample_args = PhpArray::new();
            sample_args.insert(key("echo"), Value::Bool(true));
            sample_args.insert(key("theme_location"), text("primary"));
            sample_args.insert(key("container"), text("div"));
            sample_args.insert(key("fallback_cb"), text("wp_page_menu"));
            sample_args.insert(key("walker"), text(""));
            sample_args.insert(key("menu"), text(""));
            let filtered_ok = nm.filter_wp_nav_menu_args(ctx, sample_args);

            let mut no_args = PhpArray::new();
            no_args.insert(key("echo"), Value::Bool(false));
            no_args.insert(key("theme_location"), text("primary"));
            no_args.insert(key("container"), text("div"));
            no_args.insert(key("fallback_cb"), text("cb"));
            no_args.insert(key("walker"), text("w"));
            let filtered_no = nm.filter_wp_nav_menu_args(ctx, no_args);

            let filtered_html = CustomizeNavMenus::filter_wp_nav_menu(
                ctx,
                "<div class=\"menu\"><ul></ul></div>",
                &filtered_ok,
            );
            let filtered_html_no = CustomizeNavMenus::filter_wp_nav_menu(
                ctx,
                "<div class=\"menu\"></div>",
                &filtered_no,
            );

            let mut base_resp = PhpArray::new();
            base_resp.insert(key("existing"), Value::Int(1));
            let partial_resp = nm.export_partial_rendered_nav_menu_instances(base_resp);
            let partial_resp_keys: Vec<String> =
                match partial_resp.get(&key("nav_menu_instance_args")) {
                    Some(Value::Array(a)) => a
                        .iter()
                        .map(|(k, _)| match k {
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                            Key::Int(i) => i.to_string(),
                        })
                        .collect(),
                    _ => Vec::new(),
                };
            let preview_data_html = nm.export_preview_data();

            let mut r_miss_args = PhpArray::new();
            r_miss_args.insert(key("theme_location"), text("primary"));
            let render_missing = nm.render_nav_menu_partial(ctx, r_miss_args, |_| String::new());
            let mut r_bad_args = PhpArray::new();
            r_bad_args.insert(key("theme_location"), text("primary"));
            r_bad_args.insert(key("args_hmac"), text(&"0".repeat(32)));
            let render_bad = nm.render_nav_menu_partial(ctx, r_bad_args, |_| String::new());

            nm.customize_preview_init();
            let hooks_ok: Vec<i64> = nm
                .preview_hooks_registered
                .iter()
                .map(|(_, _, p)| *p)
                .collect();
            nm.customize_preview_enqueue_deps();
            let enq_ok = nm
                .preview_scripts_enqueued
                .iter()
                .any(|s| s == "customize-preview-nav-menus");
            nm.make_auto_draft_status_previewable();
            let prot_ok = nm.auto_draft_protected;

            let filtered_ok_hmac = match filtered_ok.get(&key("customize_preview_nav_menus_args")) {
                Some(Value::Array(a)) => a
                    .get(&key("args_hmac"))
                    .map(value_to_json)
                    .unwrap_or(Json::Null),
                _ => Json::Null,
            };
            let filtered_no_fb = match filtered_no.get(&key("customize_preview_nav_menus_args")) {
                Some(Value::Array(a)) => a
                    .get(&key("fallback_cb"))
                    .map(value_to_json)
                    .unwrap_or(Json::Null),
                _ => Json::Null,
            };

            Ok(json!({
                "intvals": intvals,
                "dyn_args": dyn_args,
                "dyn_cls": dyn_cls,
                "part_hit_keys": value_to_json(&part_hit),
                "part_miss": value_to_json(&part_miss),
                "direct_hmac": direct_hmac,
                "filtered_ok_can": filtered_ok.get(&key("can_partial_refresh")).map(value_to_json).unwrap_or(Json::Null),
                "filtered_ok_hmac": filtered_ok_hmac,
                "filtered_no_can": filtered_no.get(&key("can_partial_refresh")).map(value_to_json).unwrap_or(Json::Null),
                "filtered_no_fb": filtered_no_fb,
                "filtered_html": filtered_html,
                "filtered_html_no": filtered_html_no,
                "partial_resp_keys": partial_resp_keys,
                "preview_data_html": preview_data_html,
                "render_missing": render_missing.is_some(),
                "render_bad": render_bad.is_some(),
                "hooks_ok": hooks_ok,
                "enq_ok": enq_ok,
                "prot_ok": prot_ok,
            }))
        }
        "nav_menus_queries_and_ajax" => {
            let uuid = "12345678-1234-4234-8234-1234567890ab";
            let mut p_no_pt = PhpArray::new();
            p_no_pt.insert(key("post_title"), text("T"));
            let e_pt = CustomizeNavMenus::insert_auto_draft_post(ctx, uuid, &p_no_pt, |_| Ok(1))
                .unwrap_err()
                .code;
            let mut p_no_ti = PhpArray::new();
            p_no_ti.insert(key("post_type"), text("page"));
            p_no_ti.insert(key("post_title"), text(""));
            let e_ti = CustomizeNavMenus::insert_auto_draft_post(ctx, uuid, &p_no_ti, |_| Ok(1))
                .unwrap_err()
                .code;
            let mut p_st = PhpArray::new();
            p_st.insert(key("post_type"), text("page"));
            p_st.insert(key("post_title"), text("T"));
            p_st.insert(key("post_status"), text("publish"));
            let e_st = CustomizeNavMenus::insert_auto_draft_post(ctx, uuid, &p_st, |_| Ok(1))
                .unwrap_err()
                .code;

            let mut p_ok = PhpArray::new();
            p_ok.insert(key("post_type"), text("page"));
            p_ok.insert(key("post_title"), text("Wprs Draft Page"));
            let mut captured_status = String::new();
            let mut captured_draft_name = String::new();
            let mut captured_uuid = String::new();
            let ins_id = CustomizeNavMenus::insert_auto_draft_post(ctx, uuid, &p_ok, |prep| {
                captured_status = prep
                    .get(&key("post_status"))
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                if let Some(Value::Array(meta)) = prep.get(&key("meta_input")) {
                    captured_draft_name = meta
                        .get(&key("_customize_draft_post_name"))
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    captured_uuid = meta
                        .get(&key("_customize_changeset_uuid"))
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                }
                Ok(777)
            })
            .map_err(|e| e.code)?;

            let mut ids_arr = PhpArray::new();
            ids_arr.insert(Key::Int(0), Value::Int(0));
            ids_arr.insert(Key::Int(1), Value::Int(5));
            ids_arr.insert(Key::Int(2), Value::Int(ins_id));
            let san_created = CustomizeNavMenus::sanitize_nav_menus_created_posts(
                &Value::Array(ids_arr),
                |id| {
                    if id == ins_id {
                        Some((ins_id, "auto-draft".to_owned(), "page".to_owned()))
                    } else if id == 5 {
                        Some((5, "publish".to_owned(), "post".to_owned()))
                    } else {
                        None
                    }
                },
                |_, _| true,
            );
            let san_kept_ins = san_created == vec![ins_id];

            let after_save_status = std::cell::RefCell::new(captured_status.clone());
            let after_save_meta = std::cell::RefCell::new(captured_draft_name.clone());
            CustomizeNavMenus::save_nav_menus_created_posts(
                &[ins_id],
                |id| (id == ins_id).then(|| after_save_status.borrow().clone()),
                |id| (id == ins_id).then(|| "page".to_owned()),
                |id| (id == ins_id).then(|| after_save_meta.borrow().clone()),
                |_id, target_status, _slug| {
                    *after_save_status.borrow_mut() = target_status.to_owned();
                },
                |_id| {
                    after_save_meta.borrow_mut().clear();
                },
            );
            let after_save_status = after_save_status.into_inner();
            let after_save_meta = after_save_meta.into_inner();

            // load_available_items_query
            let home_url = String::from_utf8_lossy(
                &wprs_theme::classic::general::home_url(ctx, "").map_err(|e| format!("{e}"))?,
            )
            .into_owned();
            let load_bad_code = CustomizeNavMenus::load_available_items_query(
                ctx,
                "post_type",
                "no_such_type",
                0,
                false,
                &home_url,
                true,
                None,
                &[],
                None,
            )
            .unwrap_err()
            .code;
            let load_pages = CustomizeNavMenus::load_available_items_query(
                ctx,
                "post_type",
                "page",
                0,
                true,
                &home_url,
                true,
                None,
                &[],
                None,
            )
            .map_err(|e| e.code)?;
            let load_pages_first = load_pages
                .get(&Key::Int(0))
                .map(value_to_json)
                .unwrap_or(Json::Null);

            // Query fixture categories matching get_terms(taxonomy=category, orderby=count, order=DESC, hide_empty=false)
            let prefix = ctx.database.prefix().to_owned();
            let cat_rows = ctx
                .database
                .query_rows(
                    &mut ctx.connection,
                    &format!(
                        "SELECT t.term_id, t.name FROM {prefix}terms t INNER JOIN {prefix}term_taxonomy tt ON t.term_id = tt.term_id WHERE tt.taxonomy = 'category' ORDER BY tt.count DESC, t.name ASC LIMIT 10"
                    ),
                )
                .map_err(|e| format!("{e}"))?;
            let cat_terms: Vec<NavMenuQueryTerm> = cat_rows
                .into_iter()
                .map(|r| {
                    let tid = r
                        .first()
                        .and_then(|(_, v)| v.as_ref())
                        .and_then(|b| std::str::from_utf8(b).ok())
                        .and_then(|s| s.parse::<i64>().ok())
                        .unwrap_or(0);
                    let name = r
                        .get(1)
                        .and_then(|(_, v)| v.as_ref())
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .unwrap_or_default();
                    NavMenuQueryTerm {
                        term_id: tid,
                        name,
                        taxonomy: "category".to_owned(),
                        type_label: "Category".to_owned(),
                        url: format!("{home_url}/?cat={tid}"),
                    }
                })
                .collect();
            let load_cats = CustomizeNavMenus::load_available_items_query(
                ctx,
                "taxonomy",
                "category",
                0,
                true,
                &home_url,
                false,
                None,
                &[],
                Some(&cat_terms),
            )
            .map_err(|e| e.code)?;

            let mut search_args = PhpArray::new();
            search_args.insert(key("s"), text("Home"));
            search_args.insert(key("pagenum"), Value::Int(1));
            let search_home = CustomizeNavMenus::search_available_items_query(
                ctx,
                &search_args,
                &[],
                &[],
                false,
                &home_url,
            );

            let resp_to_json = |r: wprs_model::customize::nav_menus::NavMenuAjaxResponse| {
                json!({
                    "success": r.success.unwrap_or(false),
                    "data": value_to_json(&r.data),
                })
            };
            let ajax_load_err = resp_to_json(CustomizeNavMenus::ajax_load_available_items(
                ctx,
                true,
                true,
                &PhpArray::new(),
                |_, _, _, _| Ok(PhpArray::new()),
            ));
            let mut post_load_ok = PhpArray::new();
            let mut itypes = PhpArray::new();
            let mut it0 = PhpArray::new();
            it0.insert(key("type"), text("taxonomy"));
            it0.insert(key("object"), text("category"));
            it0.insert(key("page"), Value::Int(0));
            itypes.insert(Key::Int(0), Value::Array(it0));
            post_load_ok.insert(key("item_types"), Value::Array(itypes));
            let ajax_load_ok = resp_to_json(CustomizeNavMenus::ajax_load_available_items(
                ctx,
                true,
                true,
                &post_load_ok,
                |c, ot, on, pg| {
                    CustomizeNavMenus::load_available_items_query(
                        c,
                        ot,
                        on,
                        pg,
                        true,
                        &home_url,
                        false,
                        None,
                        &[],
                        Some(&cat_terms),
                    )
                },
            ));

            let ajax_search_err = resp_to_json(CustomizeNavMenus::ajax_search_available_items(
                ctx,
                true,
                true,
                &PhpArray::new(),
                |_, _| PhpArray::new(),
            ));
            let mut post_search_empty = PhpArray::new();
            post_search_empty.insert(key("search"), text("zzz_no_match_999"));
            let ajax_search_empty = resp_to_json(CustomizeNavMenus::ajax_search_available_items(
                ctx,
                true,
                true,
                &post_search_empty,
                |_, _| PhpArray::new(),
            ));

            let ajax_ins_bad_nonce = resp_to_json(CustomizeNavMenus::ajax_insert_auto_draft_post(
                ctx,
                uuid,
                false,
                true,
                &PhpArray::new(),
                |_| Some((true, "Page".to_owned())),
                |_| Ok((1, String::new())),
            ));
            let ajax_ins_missing = resp_to_json(CustomizeNavMenus::ajax_insert_auto_draft_post(
                ctx,
                uuid,
                true,
                true,
                &PhpArray::new(),
                |_| Some((true, "Page".to_owned())),
                |_| Ok((1, String::new())),
            ));
            let mut post_illegal = PhpArray::new();
            let mut p_ill = PhpArray::new();
            p_ill.insert(key("post_type"), text("page"));
            p_ill.insert(key("post_title"), text("X"));
            p_ill.insert(key("bogus"), Value::Int(1));
            post_illegal.insert(key("params"), Value::Array(p_ill));
            let ajax_ins_illegal = resp_to_json(CustomizeNavMenus::ajax_insert_auto_draft_post(
                ctx,
                uuid,
                true,
                true,
                &post_illegal,
                |_| Some((true, "Page".to_owned())),
                |_| Ok((1, String::new())),
            ));
            let mut post_empty_title = PhpArray::new();
            let mut p_et = PhpArray::new();
            p_et.insert(key("post_type"), text("page"));
            p_et.insert(key("post_title"), text("   "));
            post_empty_title.insert(key("params"), Value::Array(p_et));
            let ajax_ins_empty_title =
                resp_to_json(CustomizeNavMenus::ajax_insert_auto_draft_post(
                    ctx,
                    uuid,
                    true,
                    true,
                    &post_empty_title,
                    |_| Some((true, "Page".to_owned())),
                    |_| Ok((1, String::new())),
                ));

            Ok(json!({
                "insert_errs": [e_pt, e_ti, e_st],
                "ins_status": captured_status,
                "ins_draft_name": captured_draft_name,
                "ins_uuid_match": captured_uuid == uuid,
                "san_kept_ins": san_kept_ins,
                "after_save_status": after_save_status,
                "after_save_meta": after_save_meta,
                "load_bad_code": load_bad_code,
                "load_pages_first": load_pages_first,
                "load_cats": value_to_json(&Value::Array(load_cats)),
                "search_home": value_to_json(&Value::Array(search_home)),
                "ajax_load_err": ajax_load_err,
                "ajax_load_ok": ajax_load_ok,
                "ajax_search_err": ajax_search_err,
                "ajax_search_empty": ajax_search_empty,
                "ajax_ins_bad_nonce": ajax_ins_bad_nonce,
                "ajax_ins_missing": ajax_ins_missing,
                "ajax_ins_illegal": ajax_ins_illegal,
                "ajax_ins_empty_title": ajax_ins_empty_title,
            }))
        }
        "setting_multidimensional" => {
            let mut agg = AggregatedMultidimensionals::default();
            agg.reset();

            let mut s1 = MultidimensionalSetting::new("wprs_md_opt[a][b]", "option", text("def_b"));
            let mut s2 = MultidimensionalSetting::new("wprs_md_opt[a][c]", "option", text("def_c"));
            s1.aggregate_multidimensional(&mut agg, || Value::Array(PhpArray::new()));
            s2.aggregate_multidimensional(&mut agg, || Value::Array(PhpArray::new()));

            let mut inner = PhpArray::new();
            inner.insert(key("b"), text("hello"));
            inner.insert(key("n"), Value::Null);
            let mut root_arr = PhpArray::new();
            root_arr.insert(key("a"), Value::Array(inner));
            let root = Value::Array(root_arr);

            let ks = |xs: &[&str]| xs.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
            let get_hit = MultidimensionalSetting::multidimensional_get(
                &root,
                &ks(&["a", "b"]),
                text("fallback"),
            );
            let get_miss = MultidimensionalSetting::multidimensional_get(
                &root,
                &ks(&["a", "missing"]),
                text("fallback"),
            );
            let get_empty_keys =
                MultidimensionalSetting::multidimensional_get(&root, &ks(&[]), text("fallback"));
            let get_null_root = MultidimensionalSetting::multidimensional_get(
                &Value::Null,
                &ks(&[]),
                text("fallback"),
            );

            let isset_hit =
                MultidimensionalSetting::multidimensional_isset(&root, &ks(&["a", "b"]));
            let isset_null =
                MultidimensionalSetting::multidimensional_isset(&root, &ks(&["a", "n"]));
            let isset_miss =
                MultidimensionalSetting::multidimensional_isset(&root, &ks(&["x", "y"]));

            let rep_nested = MultidimensionalSetting::multidimensional_replace(
                root.clone(),
                &ks(&["a", "c"]),
                &text("world"),
            );
            let rep_new_branch = MultidimensionalSetting::multidimensional_replace(
                Value::Array(PhpArray::new()),
                &ks(&["x", "y", "z"]),
                &Value::Int(42),
            );
            let mut scalar_root = PhpArray::new();
            scalar_root.insert(key("a"), text("str"));
            let rep_override_scalar = MultidimensionalSetting::multidimensional_replace(
                Value::Array(scalar_root),
                &ks(&["a", "sub"]),
                &text("ok"),
            );
            let rep_null_noop = MultidimensionalSetting::multidimensional_replace(
                root.clone(),
                &ks(&["a", "b"]),
                &Value::Null,
            );
            let rep_root = MultidimensionalSetting::multidimensional_replace(
                root,
                &ks(&[]),
                &text("replaced_root"),
            );

            let mut md_root = Value::Array(PhpArray::new());
            let md_miss_nocreate =
                MultidimensionalSetting::multidimensional(&mut md_root, &ks(&["p", "q"]), false);
            let md_created =
                MultidimensionalSetting::multidimensional(&mut md_root, &ks(&["p", "q"]), true);
            let md_created_key = md_created.map(|(_, k)| k);

            s1.post_value = Some(text("post_b"));
            s1.register_previewed_instance(&mut agg, 1);
            s2.register_previewed_instance(&mut agg, 1);
            let filtered1 =
                s1.multidimensional_preview_filter(&mut agg, Value::Array(PhpArray::new()), 1);

            s1.post_value = Some(text("post_b2"));
            s1.register_previewed_instance(&mut agg, 1);
            s1.clear_aggregated_multidimensional_preview_applied_flag(&mut agg);
            let filtered2 =
                s1.multidimensional_preview_filter(&mut agg, Value::Array(PhpArray::new()), 1);

            agg.reset();
            let mut orig = PhpArray::new();
            orig.insert(key("orig"), Value::Int(1));
            let after_reset = s1.multidimensional_preview_filter(&mut agg, Value::Array(orig), 1);

            Ok(json!({
                "get": [
                    value_to_json(&get_hit),
                    value_to_json(&get_miss),
                    value_to_json(&get_empty_keys),
                    value_to_json(&get_null_root),
                ],
                "isset": [isset_hit, isset_null, isset_miss],
                "rep_nested": value_to_json(&rep_nested),
                "rep_new_branch": value_to_json(&rep_new_branch),
                "rep_override_scalar": value_to_json(&rep_override_scalar),
                "rep_null_noop": value_to_json(&rep_null_noop),
                "rep_root": value_to_json(&rep_root),
                "md_miss_nocreate": md_miss_nocreate.is_some().then_some(true),
                "md_created_key": md_created_key,
                "md_root_after": value_to_json(&md_root),
                "filtered1": value_to_json(&filtered1),
                "filtered2": value_to_json(&filtered2),
                "after_reset": value_to_json(&after_reset),
            }))
        }
        "manager_lifecycle_and_changeset" => {
            let mut mgr =
                CustomizeManager::new("twentytwentyfive", "twentytwentyfive", "Twenty Twenty-Five");
            mgr.changeset_uuid = "11111111-2222-4333-8444-555555555555".to_owned();

            let dep_calls = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
            let dref = Arc::clone(&dep_calls);
            ctx.hooks.add(
                "deprecated_function_run",
                "wprs_mgr_dep",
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
            let die_h_default = CustomizeManager::wp_die_handler(ctx, false, false);
            let die_h_post = CustomizeManager::wp_die_handler(ctx, false, true);
            ctx.hooks
                .remove("deprecated_function_run", "wprs_mgr_dep", 10);

            let die_default_msg = mgr.wp_die_message(&Value::Int(-1), None, false, "");
            let die_custom_msg = mgr.wp_die_message(&Value::Int(-1), Some("Custom err"), false, "");

            let preview_events = Arc::new(Mutex::new(Vec::<String>::new()));
            let pe1 = Arc::clone(&preview_events);
            let pe2 = Arc::clone(&preview_events);
            ctx.hooks.add(
                "start_previewing_theme",
                "wprs_p_start",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, _| {
                        if let Ok(mut g) = pe1.lock() {
                            g.push("start".to_owned());
                        }
                        Value::Null
                    }),
                    accepted_args: 0,
                },
            );
            ctx.hooks.add(
                "stop_previewing_theme",
                "wprs_p_stop",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, _| {
                        if let Ok(mut g) = pe2.lock() {
                            g.push("stop".to_owned());
                        }
                        Value::Null
                    }),
                    accepted_args: 0,
                },
            );
            mgr.start_previewing_theme(ctx);
            let is_prev_after_start = mgr.is_preview();
            mgr.start_previewing_theme(ctx);
            mgr.stop_previewing_theme(ctx);
            let is_prev_after_stop = mgr.is_preview();
            mgr.stop_previewing_theme(ctx);
            ctx.hooks
                .remove("start_previewing_theme", "wprs_p_start", 10);
            ctx.hooks.remove("stop_previewing_theme", "wprs_p_stop", 10);

            let uuid_kept = mgr.establish_loaded_changeset(
                "index.php",
                false,
                true,
                || None,
                || "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee".to_owned(),
                |_| {},
            );
            let mut mgr_fresh =
                CustomizeManager::new("twentytwentyfive", "twentytwentyfive", "Twenty Twenty-Five");
            let gen_uuid = mgr_fresh.establish_loaded_changeset(
                "index.php",
                false,
                true,
                || None,
                || "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee".to_owned(),
                |_| {},
            );
            let uuid_gen_valid = gen_uuid.len() == 36;

            let reg_fired = Arc::new(Mutex::new(0i64));
            let rf = Arc::clone(&reg_fired);
            ctx.hooks.add(
                "customize_register",
                "wprs_wl_reg",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, _| {
                        if let Ok(mut g) = rf.lock() {
                            *g += 1;
                        }
                        Value::Null
                    }),
                    accepted_args: 0,
                },
            );
            let mut mgr_wl =
                CustomizeManager::new("twentytwentyfive", "twentytwentyfive", "Twenty Twenty-Five");
            mgr_wl.wp_loaded(ctx, false);
            ctx.hooks.remove("customize_register", "wprs_wl_reg", 10);

            ctx.hooks.add(
                "customize_dynamic_setting_args",
                "wprs_dyn_mgr",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(|_, a| {
                        let id = a
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if id == "dyn_mgr_test" {
                            let mut out = PhpArray::new();
                            out.insert(key("type"), text("option"));
                            out.insert(key("default"), text("v"));
                            Value::Array(out)
                        } else {
                            a.first().cloned().unwrap_or(Value::Bool(false))
                        }
                    }),
                    accepted_args: 2,
                },
            );
            mgr.set_post_value(ctx, "dyn_mgr_test", text("hello"));
            mgr.register_dynamic_settings(ctx, true);
            ctx.hooks
                .remove("customize_dynamic_setting_args", "wprs_dyn_mgr", 10);
            let dyn_registered = mgr.get_setting("dyn_mgr_test").is_some();

            let gpd_empty =
                CustomizeManager::get_changeset_post_data(0, |_| None, |_| None).unwrap_err();
            let gpd_missing =
                CustomizeManager::get_changeset_post_data(9999999, |_| None, |_| None).unwrap_err();
            let gpd_wrong = CustomizeManager::get_changeset_post_data(
                5,
                |_| Some(("post".to_owned(), 0, "{}".to_owned())),
                |_| None,
            )
            .unwrap_err();
            let gpd_bad_json = CustomizeManager::get_changeset_post_data(
                1002,
                |_| Some(("customize_changeset".to_owned(), 0, "{invalid".to_owned())),
                |_| None,
            )
            .unwrap_err();
            let gpd_ok = CustomizeManager::get_changeset_post_data(
                1001,
                |_| {
                    Some((
                        "customize_changeset".to_owned(),
                        0,
                        "{\"blogname\":{\"value\":\"TestSite\"}}".to_owned(),
                    ))
                },
                |_| None,
            )
            .unwrap();

            let mut d_cs = PhpArray::new();
            d_cs.insert(key("post_type"), text("customize_changeset"));
            d_cs.insert(key("post_content"), text("sanitized"));
            let mut u_cs = PhpArray::new();
            u_cs.insert(key("post_content"), text("{\"raw\":\"<script>\"}"));
            let pres_cs =
                CustomizeManager::preserve_insert_changeset_post_content(d_cs, &u_cs, |_| None);

            let mut d_oth = PhpArray::new();
            d_oth.insert(key("post_type"), text("post"));
            d_oth.insert(key("post_content"), text("sanitized"));
            let mut u_oth = PhpArray::new();
            u_oth.insert(key("post_content"), text("raw"));
            let pres_other =
                CustomizeManager::preserve_insert_changeset_post_content(d_oth, &u_oth, |_| None);

            let stored_lock = std::cell::RefCell::new("1000:1".to_owned());
            CustomizeManager::refresh_changeset_lock(
                1001,
                1,
                1_700_000_000,
                |_| stored_lock.borrow().clone(),
                |_, nl| *stored_lock.borrow_mut() = nl.to_owned(),
            );
            let stored_lock = stored_lock.into_inner();
            let lock_parts: Vec<&str> = stored_lock.split(':').collect();
            let lock_refreshed_ok = lock_parts.len() == 2
                && lock_parts[0].parse::<i64>().unwrap_or(0) > 1000
                && lock_parts[1] == "1";

            let mut hb_data = PhpArray::new();
            hb_data.insert(key("check_changeset_lock"), Value::Bool(true));
            hb_data.insert(
                key("changeset_uuid"),
                text("22222222-3333-4444-8555-666666666666"),
            );
            let hb_wrong_screen = mgr.check_changeset_lock_with_heartbeat(
                PhpArray::new(),
                &hb_data,
                "dashboard",
                |_| Some(1001),
                |_| true,
                |_| None,
                |_| None,
                |_| {},
            );
            let hb_own_lock = mgr.check_changeset_lock_with_heartbeat(
                PhpArray::new(),
                &hb_data,
                "customize",
                |_| Some(1001),
                |_| true,
                |_| None,
                |_| None,
                |_| {},
            );

            let _gcp_args = CustomizeManager::build_get_changeset_posts_args(&PhpArray::new(), 1);
            let mut dismissed_set = std::collections::BTreeSet::new();
            let ids = vec![1001i64, 1002i64];
            let dismissed_cnt =
                mgr.dismiss_user_auto_draft_changesets(&ids, |id| dismissed_set.insert(id));
            let dismissed_ok = dismissed_cnt == 2 && dismissed_set.len() == 2;

            let trash_hooks = Arc::new(Mutex::new(Vec::<String>::new()));
            let add_th = |ctx: &mut Ctx, hook: &str, id: &str, is_filter: bool| {
                let tr = Arc::clone(&trash_hooks);
                let hn = hook.to_owned();
                ctx.hooks.add(
                    hook,
                    id,
                    10,
                    wprs_hooks::Callback {
                        function: Arc::new(move |_, a| {
                            if let Ok(mut g) = tr.lock() {
                                g.push(hn.clone());
                            }
                            if is_filter {
                                a.first().cloned().unwrap_or(Value::Null)
                            } else {
                                Value::Null
                            }
                        }),
                        accepted_args: 3,
                    },
                );
            };
            add_th(ctx, "pre_trash_post", "wprs_th_pre", true);
            add_th(ctx, "wp_trash_post", "wprs_th_wp", false);
            add_th(ctx, "edit_post", "wprs_th_ed", false);
            add_th(ctx, "save_post", "wprs_th_sv", false);
            add_th(ctx, "wp_insert_post", "wprs_th_in", false);
            add_th(ctx, "trashed_post", "wprs_th_tr", false);
            let trashed = CustomizeManager::trash_changeset_post_with_hooks(
                ctx,
                1001,
                "customize_changeset",
                "auto-draft",
                30,
                |_| {},
            );
            ctx.hooks.remove("pre_trash_post", "wprs_th_pre", 10);
            ctx.hooks.remove("wp_trash_post", "wprs_th_wp", 10);
            ctx.hooks.remove("edit_post", "wprs_th_ed", 10);
            ctx.hooks.remove("save_post", "wprs_th_sv", 10);
            ctx.hooks.remove("wp_insert_post", "wprs_th_in", 10);
            ctx.hooks.remove("trashed_post", "wprs_th_tr", 10);
            let trashed_status = match trashed {
                Value::Array(ref a) => a
                    .get(&key("post_status"))
                    .map(value_to_json)
                    .unwrap_or(Json::Null),
                _ => Json::Null,
            };

            let mut existing_stash = PhpArray::new();
            let mut active_mods = PhpArray::new();
            active_mods.insert(key("old_active"), Value::Int(1));
            existing_stash.insert(key("twentytwentyfive"), Value::Array(active_mods));
            let mut other_mods = PhpArray::new();
            other_mods.insert(key("a"), Value::Int(1));
            existing_stash.insert(key("other-theme"), Value::Array(other_mods));

            let mut incoming_stash = PhpArray::new();
            let mut inc_other = PhpArray::new();
            inc_other.insert(key("b"), Value::Int(2));
            incoming_stash.insert(key("other-theme"), Value::Array(inc_other));
            let mut inc_third = PhpArray::new();
            inc_third.insert(key("c"), Value::Int(3));
            incoming_stash.insert(key("third-theme"), Value::Array(inc_third));
            let stashed_out = mgr.update_stashed_theme_mod_settings(
                &incoming_stash,
                || Value::Array(existing_stash),
                |_| true,
            );

            Ok(json!({
                "dep_calls": dep_calls.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "die_handlers": [die_h_default, die_h_post],
                "die_msgs": [value_to_json(&die_default_msg), value_to_json(&die_custom_msg)],
                "preview_events": preview_events.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "preview_flags": [is_prev_after_start, is_prev_after_stop],
                "uuid_kept": uuid_kept,
                "uuid_gen_valid": uuid_gen_valid,
                "wl_reg_fired": *reg_fired.lock().unwrap_or_else(|e| e.into_inner()),
                "wl_panels": mgr_wl.registered_panel_types,
                "wl_sections": mgr_wl.registered_section_types,
                "wl_controls": mgr_wl.registered_control_types,
                "dyn_registered": dyn_registered,
                "gpd_errs": [gpd_empty, gpd_missing, gpd_wrong, gpd_bad_json],
                "gpd_ok": value_to_json(&Value::Array(gpd_ok)),
                "pres_cs": pres_cs.get(&key("post_content")).map(value_to_json).unwrap_or(Json::Null),
                "pres_other": pres_other.get(&key("post_content")).map(value_to_json).unwrap_or(Json::Null),
                "lock_refreshed_ok": lock_refreshed_ok,
                "hb_wrong_screen": value_to_json(&Value::Array(hb_wrong_screen)),
                "hb_own_lock": value_to_json(&Value::Array(hb_own_lock)),
                "dismissed_ok": dismissed_ok,
                "trash_hooks": trash_hooks.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "trashed_status": trashed_status,
                "stashed_out": value_to_json(&stashed_out),
            }))
        }
        "manager_starter_and_misc" => {
            let v_bad = CustomizeManager::validate_header_video(Some("/tmp/x.avi"), Some(1));
            let v_ok = CustomizeManager::validate_header_video(Some("/tmp/x.mp4"), Some(1));
            let v_none = CustomizeManager::validate_header_video(None, None);

            let mut base_ehv = PhpArray::new();
            base_ehv.insert(key("a"), Value::Int(1));
            let ehv_miss = CustomizeManager::export_header_video_settings(
                base_ehv.clone(),
                &PhpArray::new(),
                PhpArray::new,
            );
            let mut part_ch = PhpArray::new();
            part_ch.insert(key("custom_header"), Value::Bool(true));
            let ehv_hit =
                CustomizeManager::export_header_video_settings(base_ehv, &part_ch, PhpArray::new);

            let logo_partial = CustomizeManager::render_custom_logo_partial(String::new);

            let psa_empty = CustomizeManager::prepare_starter_content_attachments(
                ctx,
                &PhpArray::new(),
                |_| None,
                |_| None,
            );
            let mut psa_in = PhpArray::new();
            let mut a1 = PhpArray::new();
            a1.insert(key("file"), text("https://"));
            psa_in.insert(key("bad_url"), Value::Array(a1));
            let mut a2 = PhpArray::new();
            a2.insert(key("file"), text("/nonexistent/path/img.png"));
            psa_in.insert(key("missing"), Value::Array(a2));
            let mut a3 = PhpArray::new();
            a3.insert(key("file"), text("/tmp/bad.avi"));
            psa_in.insert(key("bad_ext"), Value::Array(a3));
            let mut a4 = PhpArray::new();
            a4.insert(key("file"), text("/tmp/ok.mp4"));
            a4.insert(key("post_title"), text("Hero Video!"));
            psa_in.insert(key("good_mp4"), Value::Array(a4));

            let mut psa_res = CustomizeManager::prepare_starter_content_attachments(
                ctx,
                &psa_in,
                |f| {
                    if f == "/tmp/ok.mp4" || f == "/tmp/bad.avi" {
                        Some(f.to_owned())
                    } else {
                        None
                    }
                },
                |name| name.ends_with(".mp4").then(|| "video/mp4".to_owned()),
            );
            if let Some(Value::Array(good)) = psa_res.get_mut(&key("good_mp4")) {
                let fn_ok = good.get(&key("file_name")).is_some_and(|v| {
                    String::from_utf8_lossy(&v.to_string_bytes()).ends_with(".mp4")
                });
                let fp_ok = good.get(&key("file_path")).is_some_and(|v| {
                    String::from_utf8_lossy(&v.to_string_bytes()) == "/tmp/ok.mp4"
                });
                good.remove(&key("file"));
                good.remove(&key("file_name"));
                good.remove(&key("file_path"));
                good.insert(key("file_name_ends_mp4"), Value::Bool(fn_ok));
                good.insert(key("file_path_matches"), Value::Bool(fp_ok));
            }

            let mut mgr_sc =
                CustomizeManager::new("twentytwentyfive", "twentytwentyfive", "Twenty Twenty-Five");
            let mut sc = PhpArray::new();
            let mut sc_opts = PhpArray::new();
            sc_opts.insert(key("blogdescription"), text("Starter Tagline"));
            let mut sc_mods = PhpArray::new();
            sc_mods.insert(key("custom_mod"), text("starter_val"));
            sc.insert(key("options"), Value::Array(sc_opts));
            sc.insert(key("theme_mods"), Value::Array(sc_mods));
            mgr_sc.import_theme_starter_content(ctx, &sc, None, &std::collections::BTreeMap::new());
            let sc_pv = mgr_sc.unsanitized_post_values(false, false);
            let sc_vals = json!({
                "blogdescription": sc_pv.get(&key("blogdescription")).map(value_to_json).unwrap_or(Json::Null),
                "custom_mod": sc_pv.get(&key("custom_mod")).map(value_to_json).unwrap_or(Json::Null),
            });

            let mut mgr_empty_sc =
                CustomizeManager::new("twentytwentyfive", "twentytwentyfive", "Twenty Twenty-Five");
            mgr_empty_sc.save_starter_content_changeset(|_| {});
            let empty_sc_saved = mgr_empty_sc.saved_starter_content_changeset;

            let _after = CustomizeManager::after_setup_theme(false, false, true);

            let mut mgr_st =
                CustomizeManager::new("twentytwentyfive", "twentytwentyfive", "Twenty Twenty-Five");
            mgr_st
                .setup_theme(ctx, "index.php", true, true, true, true, None, true, false)
                .map_err(|e| e.1)?;
            let st_previewing = mgr_st.is_preview();
            mgr_st.stop_previewing_theme(ctx);

            let (lm_ok, lm_data) = CustomizeManager::handle_load_themes_request(
                ctx,
                true,
                true,
                true,
                &PhpArray::new(),
                Vec::new,
            );
            let load_missing = json!({
                "success": lm_ok.unwrap_or(false),
                "data": value_to_json(&lm_data),
            });

            let mut post_inst = PhpArray::new();
            post_inst.insert(key("theme_action"), text("installed"));
            post_inst.insert(key("customized_theme"), text("twentytwentyfive"));
            let (li_ok, li_data) = CustomizeManager::handle_load_themes_request(
                ctx,
                true,
                true,
                true,
                &post_inst,
                || {
                    let mut t1 = PhpArray::new();
                    t1.insert(key("id"), text("twentytwentyfive"));
                    let mut t2 = PhpArray::new();
                    t2.insert(key("id"), text("twentytwentyfour"));
                    vec![t1, t2]
                },
            );
            let (has_themes, all_installed, active_count) = match li_data {
                Value::Array(ref d) => match d.get(&key("themes")) {
                    Some(Value::Array(ts)) => {
                        let items: Vec<&PhpArray> = ts
                            .iter()
                            .filter_map(|(_, v)| match v {
                                Value::Array(a) => Some(a),
                                _ => None,
                            })
                            .collect();
                        let has = !items.is_empty();
                        let all_i = has
                            && items.iter().all(|t| {
                                t.get(&key("type")).is_some_and(|v| {
                                    String::from_utf8_lossy(&v.to_string_bytes()) == "installed"
                                })
                            });
                        let act = items
                            .iter()
                            .filter(|t| matches!(t.get(&key("active")), Some(Value::Bool(true))))
                            .count();
                        (has, all_i, act)
                    }
                    _ => (false, false, 0),
                },
                _ => (false, false, 0),
            };
            let load_inst_summary = json!({
                "success": li_ok.unwrap_or(false),
                "has_themes": has_themes,
                "all_installed": all_installed,
                "active_count": active_count,
            });

            Ok(json!({
                "v_bad_codes": v_bad.iter().map(|(c, _)| *c).collect::<Vec<_>>(),
                "v_bad_msg": v_bad.first().map(|(_, m)| *m).unwrap_or(""),
                "v_ok_codes": v_ok.iter().map(|(c, _)| *c).collect::<Vec<_>>(),
                "v_none_codes": v_none.iter().map(|(c, _)| *c).collect::<Vec<_>>(),
                "ehv_miss": value_to_json(&Value::Array(ehv_miss)),
                "ehv_hit_has_key": ehv_hit.get(&key("custom_header_settings")).is_some(),
                "logo_partial": logo_partial,
                "psa_empty": value_to_json(&Value::Array(psa_empty)),
                "psa_res": value_to_json(&Value::Array(psa_res)),
                "sc_vals": sc_vals,
                "empty_sc_saved": empty_sc_saved,
                "st_previewing": st_previewing,
                "load_missing": load_missing,
                "load_inst_summary": load_inst_summary,
            }))
        }
        "widgets_core_and_sanitize" => {
            let mut mgr =
                CustomizeManager::new("twentytwentyfive", "twentytwentyfive", "Twenty Twenty-Five");
            let mut w = CustomizeWidgetsController::new(true);

            let find_hook_prio = |hook: &str, method: &str| {
                w.registered_hooks
                    .iter()
                    .find(|(h, m, _)| *h == hook && *m == method)
                    .map(|(_, _, p)| *p)
                    .unwrap_or(0)
            };
            let ctor_hooks = vec![
                find_hook_prio(
                    "customize_dynamic_setting_args",
                    "filter_customize_dynamic_setting_args",
                ),
                find_hook_prio("widgets_init", "register_settings"),
                find_hook_prio("customize_register", "schedule_customize_register"),
                find_hook_prio("wp_loaded", "override_sidebars_widgets_for_theme_switch"),
                find_hook_prio("customize_refresh_nonces", "refresh_nonces"),
                find_hook_prio(
                    "should_load_block_editor_scripts_and_styles",
                    "should_load_block_editor_scripts_and_styles",
                ),
                find_hook_prio(
                    "customize_dynamic_partial_args",
                    "customize_dynamic_partial_args",
                ),
                find_hook_prio("customize_preview_init", "selective_refresh_init"),
            ];

            let mut sample_inst = PhpArray::new();
            sample_inst.insert(key("title"), text("Search Box"));
            let ser_sample = wprs_php::storage::php_serialize(&Value::Array(sample_inst.clone()))
                .unwrap_or_default();
            let hash_val = CustomizeWidgetsController::get_instance_hash_key(ctx, &ser_sample);

            let js_inst = CustomizeWidgetsController::sanitize_widget_js_instance(
                ctx,
                &sample_inst,
                None,
                true,
                false,
            );
            let js_inst_idemp = CustomizeWidgetsController::sanitize_widget_js_instance(
                ctx, &js_inst, None, true, false,
            );
            let san_empty = CustomizeWidgetsController::sanitize_widget_instance(
                ctx,
                &PhpArray::new(),
                None,
                true,
                false,
                true,
            )
            .unwrap_or(Value::Null);
            let san_roundtrip = CustomizeWidgetsController::sanitize_widget_instance(
                ctx, &js_inst, None, true, false, true,
            )
            .unwrap_or(Value::Null);
            let mut tampered = js_inst.clone();
            tampered.insert(key("instance_hash_key"), text(&"0".repeat(32)));
            let san_tampered = CustomizeWidgetsController::sanitize_widget_instance(
                ctx, &tampered, None, true, false, true,
            )
            .unwrap_or(Value::Null);
            let mut not_js = PhpArray::new();
            not_js.insert(key("title"), text("not-js"));
            let san_missing = CustomizeWidgetsController::sanitize_widget_instance(
                ctx, &not_js, None, true, false, true,
            )
            .unwrap_or(Value::Null);

            let mut post_map = PhpArray::new();
            post_map.insert(key("wprs_test_k"), text("hello\\'world"));
            let gpv_hit =
                CustomizeWidgetsController::get_post_value(&post_map, "wprs_test_k", text("def"));
            let gpv_miss = CustomizeWidgetsController::get_post_value(
                &post_map,
                "wprs_missing_k",
                text("def"),
            );

            let wcsa_seen = Arc::new(Mutex::new(Vec::<String>::new()));
            let wr = Arc::clone(&wcsa_seen);
            ctx.hooks.add(
                "widget_customizer_setting_args",
                "wprs_wcsa",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, a| {
                        if let Some(id) = a.get(1)
                            && let Ok(mut g) = wr.lock()
                        {
                            g.push(String::from_utf8_lossy(&id.to_string_bytes()).into_owned());
                        }
                        a.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 2,
                },
            );
            let dyn_widget = w.filter_customize_dynamic_setting_args(
                ctx,
                Value::Bool(false),
                "widget_search[2]",
                false,
                &[],
            );
            let dyn_sidebar = w.filter_customize_dynamic_setting_args(
                ctx,
                Value::Bool(false),
                "sidebars_widgets[sidebar-1]",
                false,
                &[],
            );
            let dyn_other = w.filter_customize_dynamic_setting_args(
                ctx,
                Value::Bool(false),
                "blogname",
                false,
                &[],
            );
            ctx.hooks
                .remove("widget_customizer_setting_args", "wprs_wcsa", 10);

            // Wire filter_customize_dynamic_setting_args for register_settings
            ctx.hooks.add(
                "customize_dynamic_setting_args",
                "wprs_reg_w",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(|_, a| {
                        let id = a
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if !matches!(
                            wprs_model::customize_widgets::get_setting_type(id.as_bytes()),
                            Value::Null
                        ) {
                            let mut out = PhpArray::new();
                            out.insert(key("type"), text("option"));
                            Value::Array(out)
                        } else {
                            a.first().cloned().unwrap_or(Value::Bool(false))
                        }
                    }),
                    accepted_args: 2,
                },
            );
            mgr.set_post_value(ctx, "widget_search[2]", Value::Array(js_inst.clone()));
            mgr.set_post_value(ctx, "blogname", text("Ignored"));
            w.register_settings(ctx, &mut mgr, true, false, None);
            ctx.hooks
                .remove("customize_dynamic_setting_args", "wprs_reg_w", 10);
            let reg_has_widget = mgr.get_setting("widget_search[2]").is_some();
            let reg_has_blogname = mgr.get_setting("blogname").is_some();

            let mk_wname = |n: &str| {
                let mut a = PhpArray::new();
                a.insert(key("name"), text(n));
                a
            };
            let sort_cmp = vec![
                CustomizeWidgetsController::sort_name_callback(
                    &mk_wname("Widget 2"),
                    &mk_wname("Widget 10"),
                ) < 0,
                CustomizeWidgetsController::sort_name_callback(
                    &mk_wname("archives"),
                    &mk_wname("Archives"),
                ) == 0,
                CustomizeWidgetsController::sort_name_callback(
                    &mk_wname("Text"),
                    &mk_wname("Calendar"),
                ) > 0,
            ];

            let panel_empty = CustomizeWidgetsController::is_panel_active(0);
            let panel_active = CustomizeWidgetsController::is_panel_active(1);

            let mut opt_sw = PhpArray::new();
            opt_sw.insert(key("array_version"), Value::Int(3));
            let preview_sw = CustomizeWidgetsController::preview_sidebars_widgets(opt_sw);
            let preview_sw_has_ver = preview_sw.get(&key("array_version")).is_some();

            let mut g_sw = PhpArray::new();
            let mut sb1 = PhpArray::new();
            sb1.insert(Key::Int(0), text("search-2"));
            g_sw.insert(key("sidebar-1"), Value::Array(sb1));
            let ts_sw =
                CustomizeWidgetsController::filter_option_sidebars_widgets_for_theme_switch(g_sw);

            let _ = w.override_sidebars_widgets_for_theme_switch(
                ctx,
                &mut mgr,
                false,
                PhpArray::new,
                |a| a.clone(),
            );
            let mut old_sw = PhpArray::new();
            let mut t1 = PhpArray::new();
            t1.insert(Key::Int(0), text("text-1"));
            old_sw.insert(key("sidebar-1"), Value::Array(t1));
            w.old_sidebars_widgets = old_sw;
            let old_sw_filtered = w.filter_customize_value_old_sidebars_widgets_data();

            let mut base_nonces = PhpArray::new();
            base_nonces.insert(key("a"), text("1"));
            let nonces = CustomizeWidgetsController::refresh_nonces(base_nonces, "abcdef1234");
            let nonces_ok = nonces
                .get(&key("update-widget"))
                .is_some_and(|v| !v.to_string_bytes().is_empty());

            let block_ed_t =
                CustomizeWidgetsController::should_load_block_editor_scripts_and_styles(true, true);
            let block_ed_f =
                CustomizeWidgetsController::should_load_block_editor_scripts_and_styles(
                    false, true,
                );

            let cwu_malf = w
                .call_widget_update(
                    ctx,
                    &mut mgr,
                    "search-2",
                    Some("false"),
                    true,
                    false,
                    true,
                    |_, _, _, _| {},
                    |_| String::new(),
                )
                .err();
            let cwu_unsan = w
                .call_widget_update(
                    ctx,
                    &mut mgr,
                    "search-2",
                    Some("{\"title\":\"unsigned\"}"),
                    true,
                    false,
                    true,
                    |_, _, _, _| {},
                    |_| String::new(),
                )
                .err();

            let dep_calls = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
            let dref = Arc::clone(&dep_calls);
            ctx.hooks.add(
                "deprecated_function_run",
                "wprs_w_dep",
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
            CustomizeWidgetsController::setup_widget_addition_previews(ctx);
            CustomizeWidgetsController::prepreview_added_sidebars_widgets(ctx);
            CustomizeWidgetsController::prepreview_added_widget_instance(ctx);
            CustomizeWidgetsController::remove_prepreview_filters(ctx);
            ctx.hooks
                .remove("deprecated_function_run", "wprs_w_dep", 10);

            let get_type_field = |v: &Value| match v {
                Value::Array(a) => a.get(&key("type")).map(value_to_json).unwrap_or(Json::Null),
                other => value_to_json(other),
            };

            Ok(json!({
                "ctor_hooks": ctor_hooks,
                "hash_val": hash_val,
                "js_inst": value_to_json(&Value::Array(js_inst)),
                "js_inst_idemp": value_to_json(&Value::Array(js_inst_idemp)),
                "san_empty": value_to_json(&san_empty),
                "san_roundtrip": value_to_json(&san_roundtrip),
                "san_tampered": value_to_json(&san_tampered),
                "san_missing": value_to_json(&san_missing),
                "gpv": [value_to_json(&gpv_hit), value_to_json(&gpv_miss)],
                "wcsa_seen": wcsa_seen.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "dyn_widget_type": get_type_field(&dyn_widget),
                "dyn_sidebar_type": get_type_field(&dyn_sidebar),
                "dyn_other": value_to_json(&dyn_other),
                "reg_flags": [reg_has_widget, reg_has_blogname],
                "sort_cmp": sort_cmp,
                "panel_active": [panel_empty, panel_active],
                "preview_sw_has_ver": preview_sw_has_ver,
                "ts_sw": value_to_json(&Value::Array(ts_sw)),
                "old_sw_filtered": value_to_json(&Value::Array(old_sw_filtered)),
                "nonces_ok": nonces_ok,
                "block_ed": [block_ed_t, block_ed_f],
                "cwu_errs": [cwu_malf, cwu_unsan],
                "dep_calls": dep_calls.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            }))
        }
        "widgets_hooks_preview_and_controls" => {
            let mut mgr =
                CustomizeManager::new("twentytwentyfive", "twentytwentyfive", "Twenty Twenty-Five");
            let mut w = CustomizeWidgetsController::new(true);

            let hooks_fired = Arc::new(Mutex::new(Vec::<String>::new()));
            let watch_hooks = [
                "load-widgets.php",
                "widgets.php",
                "sidebar_admin_setup",
                "admin_print_styles-widgets.php",
                "admin_print_styles",
                "admin_print_scripts-widgets.php",
                "admin_print_scripts",
                "admin_print_footer_scripts-widgets.php",
                "admin_print_footer_scripts",
                "admin_footer-widgets.php",
                "admin_enqueue_scripts",
                "enqueue_block_editor_assets",
            ];
            for hk in watch_hooks {
                let hr = Arc::clone(&hooks_fired);
                let hn = hk.to_owned();
                ctx.hooks.add(
                    hk,
                    &format!("wprs_wh_{hk}"),
                    10,
                    wprs_hooks::Callback {
                        function: Arc::new(move |_, _| {
                            if let Ok(mut g) = hr.lock() {
                                g.push(hn.clone());
                            }
                            Value::Null
                        }),
                        accepted_args: 0,
                    },
                );
            }
            CustomizeWidgetsController::customize_controls_init(ctx);
            CustomizeWidgetsController::print_styles(ctx);
            CustomizeWidgetsController::print_scripts(ctx);
            CustomizeWidgetsController::print_footer_scripts(ctx);

            let sec_args_seen = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
            let sr_ref = Arc::clone(&sec_args_seen);
            ctx.hooks.add(
                "customizer_widgets_section_args",
                "wprs_wsa",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, a| {
                        let title = match a.first() {
                            Some(Value::Array(arr)) => arr
                                .get(&key("title"))
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default(),
                            _ => String::new(),
                        };
                        let sec_id = a
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let sb_id = a
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if let Ok(mut g) = sr_ref.lock() {
                            g.push(vec![sec_id, sb_id, title]);
                        }
                        a.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 3,
                },
            );
            let wide_seen = Arc::new(Mutex::new(Vec::<String>::new()));
            let ws_ref = Arc::clone(&wide_seen);
            ctx.hooks.add(
                "is_wide_widget_in_customizer",
                "wprs_wide",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, a| {
                        if let Some(wid) = a.get(1)
                            && let Ok(mut g) = ws_ref.lock()
                        {
                            g.push(String::from_utf8_lossy(&wid.to_string_bytes()).into_owned());
                        }
                        a.first().cloned().unwrap_or(Value::Bool(false))
                    }),
                    accepted_args: 2,
                },
            );

            w.schedule_customize_register(false);
            let has_wp_hook: i64 = if w.customize_register_deferred_to_wp {
                10
            } else {
                0
            };
            let sidebars = vec![RegisteredSidebarInfo {
                id: "sidebar-1".to_owned(),
                name: "Main Sidebar".to_owned(),
                description: "Primary area".to_owned(),
            }];
            w.customize_register(
                ctx,
                &mut mgr,
                false,
                false,
                &sidebars,
                &["search-2".to_owned()],
                &PhpArray::new(),
                &[],
            );
            let mut reg = WidgetRegistry::default();
            let mut search_ctl = PhpArray::new();
            search_ctl.insert(key("width"), Value::Int(250));
            reg.controls
                .insert(key("search-2"), Value::Array(search_ctl));
            let wide_check = w
                .hermetic
                .is_wide_widget(ctx, &reg, &text("search-2"))
                .to_bool();
            ctx.hooks
                .remove("customizer_widgets_section_args", "wprs_wsa", 10);
            ctx.hooks
                .remove("is_wide_widget_in_customizer", "wprs_wide", 10);

            let has_widgets_panel = mgr.get_panel("widgets").is_some();
            let has_sb_section = mgr.get_section("sidebar-widgets-sidebar-1").is_some();
            let has_sb_setting = mgr.get_setting("sidebars_widgets[sidebar-1]").is_some();

            w.enqueue_scripts(ctx, true);
            let enq_style = w.enqueued_styles.iter().any(|s| s == "customize-widgets");
            let enq_script = w.enqueued_scripts.iter().any(|s| s == "customize-widgets");

            let tpl_html = CustomizeWidgetsController::output_widget_control_templates(
                ctx,
                Some("Widgets"),
                &[],
            );
            let tpl_checks = vec![
                tpl_html.contains("<div id=\"widgets-left\">"),
                tpl_html.contains("<div id=\"available-widgets\">"),
                tpl_html.contains("<div id=\"available-widgets-list\">"),
                tpl_html.contains("Add a Widget"),
                tpl_html.contains("No widgets found."),
            ];

            let avail = w.get_available_widgets(
                ctx,
                &reg,
                &[AvailableWidgetInput {
                    id: "search-2".to_owned(),
                    name: "Search".to_owned(),
                    callback_key: "WP_Widget_Search::display_callback".to_owned(),
                    id_base: Some("search".to_owned()),
                    number: Some(2),
                    next_multi_number: 3,
                    active_sidebar: None,
                    width: 250,
                    height: 200,
                    control_tpl: String::new(),
                }],
                false,
                &[],
            );
            let avail_has_search = avail.iter().any(|x| {
                x.get(&key("id_base"))
                    .is_some_and(|v| String::from_utf8_lossy(&v.to_string_bytes()) == "search")
            });

            let render_dummy = |a0: &PhpArray| {
                let bf = a0
                    .get(&key("before_form"))
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                let af = a0
                    .get(&key("after_form"))
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                let bwc = a0
                    .get(&key("before_widget_content"))
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                let awc = a0
                    .get(&key("after_widget_content"))
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                format!("{bf}{bwc}<p>Inner Form</p>{awc}{af}")
            };
            let ctrl_html =
                CustomizeWidgetsController::get_widget_control(PhpArray::new(), render_dummy);
            let (ctrl_shell, ctrl_content) =
                CustomizeWidgetsController::get_widget_control_parts(PhpArray::new(), render_dummy);

            w.customize_preview_init();
            let prev_hooks: Vec<i64> = w.preview_hooks.iter().map(|(_, _, p)| *p).collect();
            w.customize_preview_enqueue();
            let prev_enq = w
                .enqueued_scripts
                .iter()
                .any(|s| s == "customize-preview-widgets");
            let prev_css = CustomizeWidgetsController::print_preview_css()
                .trim()
                .to_owned();
            let prev_export = w.export_preview_data(&[], &PhpArray::new(), false, &[]);
            let prev_export_ok = prev_export.contains("var _wpWidgetCustomizerPreviewSettings =")
                && prev_export
                    .contains("//# sourceURL=WP_Customize_Widgets%3A%3Aexport_preview_data");

            let sr_part_hit = CustomizeWidgetsController::customize_dynamic_partial_args(
                Value::Bool(false),
                "widget[search-2]",
                true,
            );
            let sr_part_miss = CustomizeWidgetsController::customize_dynamic_partial_args(
                Value::Bool(false),
                "blogname",
                true,
            );
            w.selective_refresh_init(true);
            let sr_hooks: Vec<i64> = w
                .selective_refresh_hooks
                .iter()
                .map(|(_, _, p)| *p)
                .collect();

            let mut bad_ctx = PhpArray::new();
            bad_ctx.insert(key("sidebar_id"), text("nonexistent_sb"));
            let render_bad_ctx = w
                .render_widget_partial(
                    &["search-2".to_owned()],
                    &Value::Array(bad_ctx),
                    |_| false,
                    |_, _| String::new(),
                )
                .is_some();

            for hk in watch_hooks {
                ctx.hooks.remove(hk, &format!("wprs_wh_{hk}"), 10);
            }

            Ok(json!({
                "hooks_fired": hooks_fired.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "sec_args_seen": sec_args_seen.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "wide_check": wide_check,
                "wide_seen_nonempty": !wide_seen.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
                "has_wp_hook": has_wp_hook,
                "reg_created": [has_widgets_panel, has_sb_section, has_sb_setting],
                "enq": [enq_style, enq_script],
                "tpl_checks": tpl_checks,
                "avail_has_search": avail_has_search,
                "ctrl_has_form": ctrl_html.contains("<div class=\"form\">") && ctrl_html.contains("<p>Inner Form</p>"),
                "ctrl_parts_content": ctrl_content,
                "ctrl_parts_empty_content": ctrl_shell.contains("<div class=\"widget-content\"></div><!-- .widget-content -->"),
                "prev_hooks": prev_hooks,
                "prev_enq": prev_enq,
                "prev_css": prev_css,
                "prev_export_ok": prev_export_ok,
                "sr_part_hit": value_to_json(&sr_part_hit),
                "sr_part_miss": value_to_json(&sr_part_miss),
                "sr_hooks": sr_hooks,
                "render_bad_ctx": render_bad_ctx,
            }))
        }
        other => Err(format!("unknown customize_api op: {other}")),
    }
}
