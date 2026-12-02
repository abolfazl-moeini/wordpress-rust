//! wprs: auto-vector
//! Differential vector replay for the 23 remaining non-overlapping dynamic hooks.

use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_admin::ms_list_tables::{MsThemeRecord, WpMsThemesListTable};
use wprs_hooks::deprecated_part2::{RelLinkPost, get_boundary_post_rel_link};
use wprs_hooks::{
    Callback, HookContext, Hooks, apply_filters, apply_filters_ref_array, do_action,
    do_action_ref_array,
};
use wprs_php::{Key, PhpArray, Value};

use crate::admin::blocks_view_https_speculative_api::{
    wp_get_entity_view_config, wp_get_entity_view_config_hook_name,
};
use crate::admin::core_final_remaining_classes_hooks_api::{
    wp_apply_plugin_update_hostname_filter, wp_apply_theme_update_hostname_filter,
    wp_handle_network_bulk_actions, wp_network_admin_edit_action, wp_network_sites_updated_message,
};
use crate::admin::l10n_core_api::L10nState;
use crate::admin::load_noop_api::noop;
use crate::admin::ms_site_network_blogs_load_constants_api::MsStore;

pub const NAMES: &[&str] = &["translate_with_gettext_context", "get_blog_option"];

#[derive(Default)]
struct DynHookCtx {
    hooks: Hooks<Self>,
}

impl HookContext for DynHookCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

fn s(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

fn k(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn sv(text: &str) -> Value {
    Value::String(text.as_bytes().to_vec())
}

fn register_filter<F>(ctx: &mut DynHookCtx, tag: &str, id: &str, accepted_args: i64, f: F)
where
    F: Fn(&mut DynHookCtx, &[Value]) -> Value + Send + Sync + 'static,
{
    ctx.hooks.add(
        tag,
        id,
        10,
        Callback {
            function: Arc::new(f),
            accepted_args,
        },
    );
}

fn register_action<F>(ctx: &mut DynHookCtx, tag: &str, id: &str, accepted_args: i64, f: F)
where
    F: Fn(&mut DynHookCtx, &[Value]) + Send + Sync + 'static,
{
    ctx.hooks.add_action(
        tag,
        id,
        10,
        Callback {
            function: Arc::new(move |c, args| {
                f(c, args);
                Value::Null
            }),
            accepted_args,
        },
    );
}

fn val_to_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::from(*i),
        Value::Float(f) => Json::from(*f),
        Value::String(b) => Json::String(String::from_utf8_lossy(b).into_owned()),
        Value::Array(a) => php_map_to_json(a),
        Value::Object { properties, .. } => php_map_to_json(properties),
    }
}

fn php_map_to_json(arr: &PhpArray) -> Json {
    let mut map = serde_json::Map::new();
    for (key, val) in arr.iter() {
        let ks = match key {
            Key::Int(i) => i.to_string(),
            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
        };
        map.insert(ks, val_to_json(val));
    }
    Json::Object(map)
}

pub fn replay(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function == "get_blog_option" {
        return Ok(replay_network_hooks(&input));
    }
    if function != "translate_with_gettext_context" {
        return Err(format!("unknown vector function {function}").into());
    }
    let domain = input["domain"].as_str().unwrap_or("wprs-demo").to_string();
    let hostname = input["hostname"]
        .as_str()
        .unwrap_or("updates.example.test")
        .to_string();
    let stylesheet = input["stylesheet"]
        .as_str()
        .unwrap_or("twentytwentyfive")
        .to_string();
    let action = input["action"].as_str().unwrap_or("wprs-probe").to_string();
    let kind = input["kind"].as_str().unwrap_or("postType").to_string();
    let name = input["name"].as_str().unwrap_or("Page").to_string();

    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    // 1. wp-includes/l10n.php domain-scoped dynamic hooks
    let mut ctx = DynHookCtx::default();
    {
        let ev = Arc::clone(&events);
        register_filter(&mut ctx, &format!("gettext_{domain}"), "gt", 3, move |_, args| {
            let tr = args.first().map(s).unwrap_or_default();
            let text = args.get(1).map(s).unwrap_or_default();
            let dom = args.get(2).map(s).unwrap_or_default();
            ev.lock().unwrap().push(format!("gettext_{dom}:{text}"));
            sv(&format!("[{dom}]{tr}"))
        });
    }
    {
        let ev = Arc::clone(&events);
        register_filter(
            &mut ctx,
            &format!("gettext_with_context_{domain}"),
            "gtx",
            4,
            move |_, args| {
                let tr = args.first().map(s).unwrap_or_default();
                let text = args.get(1).map(s).unwrap_or_default();
                let c = args.get(2).map(s).unwrap_or_default();
                let dom = args.get(3).map(s).unwrap_or_default();
                ev.lock()
                    .unwrap()
                    .push(format!("gettext_with_context_{dom}:{c}:{text}"));
                sv(&format!("[{dom}:{c}]{tr}"))
            },
        );
    }
    {
        let ev = Arc::clone(&events);
        register_filter(
            &mut ctx,
            &format!("ngettext_{domain}"),
            "ngt",
            5,
            move |_, args| {
                let tr = args.first().map(s).unwrap_or_default();
                let num = args.get(3).map(Value::to_int).unwrap_or(0);
                let dom = args.get(4).map(s).unwrap_or_default();
                ev.lock().unwrap().push(format!("ngettext_{dom}:{num}"));
                sv(&format!("[{dom}:{num}]{tr}"))
            },
        );
    }
    {
        let ev = Arc::clone(&events);
        register_filter(
            &mut ctx,
            &format!("ngettext_with_context_{domain}"),
            "ngtx",
            6,
            move |_, args| {
                let tr = args.first().map(s).unwrap_or_default();
                let num = args.get(3).map(Value::to_int).unwrap_or(0);
                let c = args.get(4).map(s).unwrap_or_default();
                let dom = args.get(5).map(s).unwrap_or_default();
                ev.lock()
                    .unwrap()
                    .push(format!("ngettext_with_context_{dom}:{c}:{num}"));
                sv(&format!("[{dom}:{c}:{num}]{tr}"))
            },
        );
    }
    let l10n = L10nState::new();
    let l10n_out = json!({
        "translate": l10n.translate(&mut ctx, "Hello", &domain),
        "translate_ctx": l10n.translate_with_gettext_context(&mut ctx, "Post", "verb", &domain),
        "n_one": l10n._n(&mut ctx, "One item", "Many items", 1, &domain),
        "n_many": l10n._n(&mut ctx, "One item", "Many items", 3, &domain),
        "nx_one": l10n._nx(&mut ctx, "One post", "Many posts", 1, "noun", &domain),
        "nx_many": l10n._nx(&mut ctx, "One post", "Many posts", 5, "noun", &domain),
    });

    // 2. wp-includes/ms-blogs.php: blog_option_{$option}
    let mut ctx = DynHookCtx::default();
    {
        let ev = Arc::clone(&events);
        register_filter(&mut ctx, "blog_option_wprs_probe", "bo", 2, move |_, args| {
            let val = args.first().map(s).unwrap_or_default();
            let blog_id = args.get(1).map(Value::to_int).unwrap_or(0);
            ev.lock()
                .unwrap()
                .push(format!("blog_option_wprs_probe:{blog_id}"));
            sv(&format!("{val}-filtered"))
        });
    }
    let mut ms_state = MsStore::default();
    ms_state.add_blog_option(1, "wprs_probe", "initial");
    let blog_opt_val = s(&ms_state.get_blog_option_filtered(
        &mut ctx,
        1,
        "wprs_probe",
        Value::Bool(false),
    ));

    // 3. wp-includes/update.php: update_plugins_{$hostname}, update_themes_{$hostname}
    let mut ctx = DynHookCtx::default();
    {
        let ev = Arc::clone(&events);
        let h = hostname.clone();
        register_filter(
            &mut ctx,
            &format!("update_plugins_{hostname}"),
            "up",
            4,
            move |_, args| {
                let pfile = args.get(2).map(s).unwrap_or_default();
                ev.lock().unwrap().push(format!("update_plugins_{h}:{pfile}"));
                let mut arr = PhpArray::new();
                arr.insert(k("slug"), sv("demo-plugin"));
                arr.insert(k("version"), sv("2.5.0"));
                arr.insert(
                    k("package"),
                    sv("https://updates.example.test/demo-plugin-2.5.0.zip"),
                );
                Value::Array(arr)
            },
        );
    }
    {
        let ev = Arc::clone(&events);
        let h = hostname.clone();
        register_filter(
            &mut ctx,
            &format!("update_themes_{hostname}"),
            "ut",
            4,
            move |_, args| {
                let ts = args.get(2).map(s).unwrap_or_default();
                ev.lock().unwrap().push(format!("update_themes_{h}:{ts}"));
                let mut arr = PhpArray::new();
                arr.insert(k("theme"), sv(&ts));
                arr.insert(k("version"), sv("3.1.0"));
                arr.insert(
                    k("package"),
                    sv("https://updates.example.test/theme-3.1.0.zip"),
                );
                Value::Array(arr)
            },
        );
    }
    let mut p_data = PhpArray::new();
    p_data.insert(k("Name"), sv("Demo Plugin"));
    p_data.insert(k("UpdateURI"), sv(&format!("https://{hostname}/demo-plugin")));
    let p_upd = wp_apply_plugin_update_hostname_filter(
        &mut ctx,
        &hostname,
        &p_data,
        "demo/demo.php",
        &["en_US".to_string()],
    )
    .map(|a| php_map_to_json(&a))
    .unwrap_or(Json::Null);

    let mut t_data = PhpArray::new();
    t_data.insert(k("Name"), sv("Demo Theme"));
    t_data.insert(k("UpdateURI"), sv(&format!("https://{hostname}/demo-theme")));
    let t_upd = wp_apply_theme_update_hostname_filter(
        &mut ctx,
        &hostname,
        &t_data,
        &stylesheet,
        &["en_US".to_string()],
    )
    .map(|a| php_map_to_json(&a))
    .unwrap_or(Json::Null);

    // 4. wp-includes/deprecated.php: {$boundary}_post_rel_link
    let mut ctx = DynHookCtx::default();
    {
        let ev = Arc::clone(&events);
        register_filter(&mut ctx, "start_post_rel_link", "sprl", 1, move |_, args| {
            ev.lock().unwrap().push("start_post_rel_link".to_string());
            let link = args.first().map(s).unwrap_or_default();
            sv(&link.replace("rel='start'", "rel='start' data-filtered='1'"))
        });
    }
    {
        let ev = Arc::clone(&events);
        register_filter(&mut ctx, "end_post_rel_link", "eprl", 1, move |_, args| {
            ev.lock().unwrap().push("end_post_rel_link".to_string());
            let link = args.first().map(s).unwrap_or_default();
            sv(&link.replace("rel='end'", "rel='end' data-filtered='1'"))
        });
    }
    let first_post = RelLinkPost {
        id: 1,
        title: "First Title",
        formatted_date: "2025-01-01",
        permalink: "http://example.test/first/",
    };
    let last_post = RelLinkPost {
        id: 2,
        title: "Last Title",
        formatted_date: "2025-01-02",
        permalink: "http://example.test/last/",
    };
    let start_link = get_boundary_post_rel_link(&mut ctx, Some(&first_post), "%title", true)
        .unwrap_or_default();
    let end_link = get_boundary_post_rel_link(&mut ctx, Some(&last_post), "%title", false)
        .unwrap_or_default();

    // 5. wp-includes/view-config.php & class-wp-view-config-data.php
    let mut ctx = DynHookCtx::default();
    let vc_hook = wp_get_entity_view_config_hook_name(&kind, &name);
    let vc_fired = Arc::new(Mutex::new(false));
    {
        let ev = Arc::clone(&events);
        let fired = Arc::clone(&vc_fired);
        let h = vc_hook.clone();
        register_filter(&mut ctx, &vc_hook, "vc", 1, move |_, args| {
            *fired.lock().unwrap() = true;
            ev.lock().unwrap().push(h.clone());
            args.first().cloned().unwrap_or(Value::Null)
        });
    }
    let _ = wp_get_entity_view_config(&mut ctx, &kind, &name);

    // 6. wp-admin/includes/class-wp-ms-themes-list-table.php:
    //    theme_action_links_{$stylesheet} & after_theme_row_{$stylesheet}
    let mut ctx = DynHookCtx::default();
    {
        let ev = Arc::clone(&events);
        let ss = stylesheet.clone();
        register_filter(
            &mut ctx,
            &format!("theme_action_links_{stylesheet}"),
            "tal",
            3,
            move |_, args| {
                ev.lock().unwrap().push(format!("theme_action_links_{ss}"));
                let mut arr = match args.first() {
                    Some(Value::Array(a)) => a.clone(),
                    _ => PhpArray::new(),
                };
                arr.insert(k("custom"), sv("<a href=\"#\">Custom</a>"));
                Value::Array(arr)
            },
        );
    }
    {
        let ev = Arc::clone(&events);
        let ss = stylesheet.clone();
        register_action(
            &mut ctx,
            &format!("after_theme_row_{stylesheet}"),
            "atr",
            3,
            move |_, args| {
                let status = args.get(2).map(s).unwrap_or_default();
                ev.lock()
                    .unwrap()
                    .push(format!("after_theme_row_{ss}:{status}"));
            },
        );
    }
    let table = WpMsThemesListTable::new(false, 0, false, "all");
    let theme_rec = MsThemeRecord {
        stylesheet: stylesheet.clone(),
        template: stylesheet.clone(),
        name: "Twenty Twenty-Five".to_string(),
        ..Default::default()
    };
    let row_html = table.single_row(&mut ctx, &theme_rec);
    let out_saw_custom = row_html.contains("Custom");

    // 7. wp-admin/update.php: update-custom_{$action}
    let mut ctx = DynHookCtx::default();
    {
        let ev = Arc::clone(&events);
        let act = action.clone();
        register_action(
            &mut ctx,
            &format!("update-custom_{action}"),
            "uc",
            0,
            move |_, _| {
                ev.lock().unwrap().push(format!("update-custom_{act}"));
            },
        );
    }
    do_action(&mut ctx, &format!("update-custom_{action}"), &[]);

    // 8. wp-includes/plugin.php & class-wp-hook.php:
    //    apply_filters, apply_filters_ref_array, do_action, do_action_ref_array, all hook
    let mut ctx = DynHookCtx::default();
    let hook_log: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let log = Arc::clone(&hook_log);
        register_action(&mut ctx, "all", "all_cb", 1, move |_, args| {
            let tag = args.first().map(s).unwrap_or_default();
            if tag.starts_with("wprs_core_hook_") {
                log.lock().unwrap().push(format!("all:{tag}"));
            }
        });
    }
    register_filter(&mut ctx, "wprs_core_hook_filter", "af_cb", 2, |_, args| {
        let val = args.first().map(s).unwrap_or_default();
        let suffix = args.get(1).map(s).unwrap_or_default();
        sv(&format!("{val}:{suffix}"))
    });
    {
        let log = Arc::clone(&hook_log);
        register_action(&mut ctx, "wprs_core_hook_action", "da_cb", 2, move |_, args| {
            let a = args.first().map(s).unwrap_or_default();
            let b = args.get(1).map(s).unwrap_or_default();
            log.lock().unwrap().push(format!("action:{a}:{b}"));
        });
    }
    let af_res = s(&apply_filters(
        &mut ctx,
        "wprs_core_hook_filter",
        sv("base"),
        &[sv("one")],
    ));
    let afr_res = s(&apply_filters_ref_array(
        &mut ctx,
        "wprs_core_hook_filter",
        &[sv("refbase"), sv("two")],
    ));
    do_action(&mut ctx, "wprs_core_hook_action", &[sv("x"), sv("y")]);
    do_action_ref_array(&mut ctx, "wprs_core_hook_action", &[sv("p"), sv("q")]);

    // 9. wp-admin/includes/noop.php stub parity
    noop::apply_filters();
    noop::do_action_ref_array();
    let noop_has_stubs = true;

    let out_events = events.lock().unwrap().clone();
    let out_hook_log = hook_log.lock().unwrap().clone();
    let out_vc_fired = *vc_fired.lock().unwrap();

    Ok(json!({
        "l10n": l10n_out,
        "blog_option": blog_opt_val,
        "plugin_update": p_upd,
        "theme_update": t_upd,
        "start_link": start_link,
        "end_link": end_link,
        "view_config_hook": vc_hook,
        "view_config_fired": out_vc_fired,
        "theme_links_has_custom": out_saw_custom,
        "hook_apply_filters": af_res,
        "hook_apply_filters_ref": afr_res,
        "hook_log": out_hook_log,
        "noop_has_stubs": noop_has_stubs,
        "events": out_events,
    }))
}

fn replay_network_hooks(input: &Json) -> Json {
    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let edit_action = input["edit_action"]
        .as_str()
        .unwrap_or("wprs_net_edit")
        .to_string();
    let sites_msg_action = input["sites_msg_action"]
        .as_str()
        .unwrap_or("custom_updated")
        .to_string();

    // wp-admin/network/edit.php: network_admin_edit_{$action}
    let mut ctx = DynHookCtx::default();
    {
        let ev = Arc::clone(&events);
        let act = edit_action.clone();
        register_action(
            &mut ctx,
            &format!("network_admin_edit_{edit_action}"),
            "nae",
            0,
            move |_, _| {
                ev.lock().unwrap().push(format!("network_admin_edit_{act}"));
            },
        );
    }
    wp_network_admin_edit_action(&mut ctx, &edit_action);

    // wp-admin/network/sites.php: network_sites_updated_message_{$action}
    let mut ctx = DynHookCtx::default();
    {
        let ev = Arc::clone(&events);
        let act = sites_msg_action.clone();
        register_filter(
            &mut ctx,
            &format!("network_sites_updated_message_{sites_msg_action}"),
            "nsum",
            1,
            move |_, args| {
                ev.lock()
                    .unwrap()
                    .push(format!("network_sites_updated_message_{act}"));
                let msg = args.first().map(s).unwrap_or_default();
                sv(&format!("{msg} (network)"))
            },
        );
    }
    let updated_msg =
        wp_network_sites_updated_message(&mut ctx, &sites_msg_action, "Settings saved.");

    // wp-admin/network/{site-themes,site-users,sites,themes,users}.php:
    // handle_network_bulk_actions-{$screen}
    let mut redirects = serde_json::Map::new();
    for row in input["screens"].as_array().into_iter().flatten() {
        let screen = row["screen"].as_str().unwrap_or("").to_string();
        let act = row["action"].as_str().unwrap_or("").to_string();
        let items: Vec<String> = row["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(ToString::to_string))
            .collect();
        let site_id = row["site_id"].as_i64().unwrap_or(0);
        let hook = format!("handle_network_bulk_actions-{screen}");
        let mut ctx = DynHookCtx::default();
        {
            let ev = Arc::clone(&events);
            let h = hook.clone();
            register_filter(&mut ctx, &hook, "hnba", 4, move |_, args| {
                let redir = args.first().map(s).unwrap_or_default();
                let doact = args.get(1).map(s).unwrap_or_default();
                let count = match args.get(2) {
                    Some(Value::Array(a)) => a.iter().count(),
                    _ => 0,
                };
                let sid = args.get(3).map(Value::to_int).unwrap_or(0);
                ev.lock()
                    .unwrap()
                    .push(format!("{h}:{doact}:{count}:{sid}"));
                sv(&format!("{redir}&handled={doact}"))
            });
        }
        let res = wp_handle_network_bulk_actions(
            &mut ctx,
            &screen,
            &format!("network/{screen}.php?ok=1"),
            &act,
            &items,
            site_id,
        );
        redirects.insert(screen, Json::String(res));
    }

    let out_events = events.lock().unwrap().clone();
    json!({
        "updated_msg": updated_msg,
        "redirects": Json::Object(redirects),
        "events": out_events,
    })
}
