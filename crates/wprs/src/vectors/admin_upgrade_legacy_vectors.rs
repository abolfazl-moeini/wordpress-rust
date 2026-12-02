//! wprs: auto-vector
//! Differential golden vector for the remaining 34 functions of
//! `wp-admin/includes/upgrade.php`: `wp_install_maybe_enable_pretty_permalinks`,
//! `make_site_theme*`, `upgrade_100`..`upgrade_460`, `upgrade_old_slugs`,
//! and `upgrade_network`.

use serde_json::{Map, Value as J, json};
use std::collections::BTreeMap;
use wprs_admin::upgrade_legacy::{
    UPGRADE_101_INDEXES, UPGRADE_130_OBSOLETE_TABLES, UPGRADE_160_OLD_USER_FIELDS,
    UPGRADE_230_OLD_OPTIONS_FIELDS, UPGRADE_230_OLD_TABLES, clear_cron_hook_from_array,
    eval_maybe_enable_pretty_permalinks, make_site_theme, make_site_theme_from_default,
    make_site_theme_from_oldschool, upgrade_110_gmt_math, upgrade_130_deslash_and_addslashes,
    upgrade_130_normalize_active_plugins, upgrade_160_display_name, upgrade_210_post_status_type,
    upgrade_230_dedupe_slugs, upgrade_250, upgrade_260, upgrade_280, upgrade_290_eval,
    upgrade_350_per_page_meta_keys, upgrade_430_allowed_comment_length,
    upgrade_440_strip_add_users, upgrade_460_filter_uninstall_plugins, upgrade_network_eval,
};
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &[
    "wp_install_maybe_enable_pretty_permalinks",
    "make_site_theme",
    "upgrade_100",
    "upgrade_250",
];

fn k(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

pub fn replay(function: &str, input: J) -> Result<J, Box<dyn std::error::Error>> {
    match function {
        "wp_install_maybe_enable_pretty_permalinks" => {
            let current = input["current_structure"].as_str().unwrap_or("");
            let pingback_url = input["pingback_url"].as_str().unwrap_or("");
            let probe_responses = input["probe_headers"].as_object();
            let (enabled, final_struct, attempted) =
                eval_maybe_enable_pretty_permalinks(current, pingback_url, |s| {
                    probe_responses
                        .and_then(|m| m.get(s))
                        .and_then(|v| v.as_str())
                        .map(ToOwned::to_owned)
                });
            Ok(json!({
                "enabled": enabled,
                "permalink_structure": final_struct,
                "attempted": attempted,
            }))
        }
        "make_site_theme" => {
            let op = input["op"].as_str().unwrap_or("");
            let base = std::env::temp_dir().join(format!(
                "wprs_site_theme_test_{}_{}",
                std::process::id(),
                op
            ));
            let _ = std::fs::remove_dir_all(&base);
            let wp_content = base.join("wp-content");
            let themes = wp_content.join("themes");
            let default_dir = themes.join("twentytwentyfive");
            std::fs::create_dir_all(default_dir.join("images"))?;
            std::fs::write(
                default_dir.join("style.css"),
                "/*\nTheme Name: Default\nTheme URI: https://example.org/\nDescription: Default desc\nVersion: 1.0\nAuthor: WordPress\n*/\nbody{}\n",
            )?;
            std::fs::write(default_dir.join("index.php"), "<?php // default index\n")?;
            std::fs::write(default_dir.join("images/logo.txt"), "img")?;

            let result = match op {
                "oldschool_missing" => {
                    std::fs::create_dir_all(themes.join("my-blog"))?;
                    let ok = make_site_theme_from_oldschool(
                        "My Blog",
                        "my-blog",
                        &base,
                        &base,
                        &wp_content,
                        "twentytwentyfive",
                        "http://example.com",
                    );
                    json!({ "ok": ok })
                }
                "oldschool_valid" => {
                    std::fs::create_dir_all(themes.join("my-blog"))?;
                    std::fs::write(
                        base.join("index.php"),
                        "<?php require('./wp-blog-header.php'); ?>\n<link href=\"<?php echo __get_option('siteurl'); ?>/wp-layout.css\" />\n<?php include(ABSPATH . 'wp-comments.php'); ?>",
                    )?;
                    std::fs::write(base.join("wp-layout.css"), "body { color: #000; }")?;
                    std::fs::write(base.join("wp-comments.php"), "<!-- comments -->")?;
                    std::fs::write(base.join("wp-comments-popup.php"), "<!-- popup -->")?;
                    let ok = make_site_theme_from_oldschool(
                        "My Blog",
                        "my-blog",
                        &base,
                        &base,
                        &wp_content,
                        "twentytwentyfive",
                        "http://example.com",
                    );
                    let index_out = std::fs::read_to_string(themes.join("my-blog/index.php"))?;
                    let style_out = std::fs::read_to_string(themes.join("my-blog/style.css"))?;
                    json!({
                        "ok": ok,
                        "index": index_out,
                        "style": style_out,
                    })
                }
                "from_default" => {
                    std::fs::create_dir_all(themes.join("my-site"))?;
                    let ret = make_site_theme_from_default(
                        "My Site",
                        "my-site",
                        &wp_content,
                        "twentytwentyfive",
                        "http://example.com",
                    );
                    let style_out = std::fs::read_to_string(themes.join("my-site/style.css"))?;
                    let has_img = themes.join("my-site/images/logo.txt").exists();
                    json!({
                        "returned_false": ret == Some(false),
                        "style": style_out,
                        "has_img": has_img,
                    })
                }
                "make_site_theme_existing" => {
                    std::fs::create_dir_all(themes.join("existing-blog"))?;
                    let ret = make_site_theme(
                        "Existing Blog",
                        &base,
                        &base,
                        &wp_content,
                        "twentytwentyfive",
                        "http://example.com",
                        "http://example.com",
                    );
                    json!({ "result": ret })
                }
                other => return Err(format!("unknown make_site_theme op: {other}").into()),
            };
            let _ = std::fs::remove_dir_all(&base);
            Ok(result)
        }
        "upgrade_100" => {
            let step = input["step"].as_str().unwrap_or("");
            match step {
                "100" => {
                    let titles: Vec<String> = input["titles"]
                        .as_array()
                        .unwrap_or(&Vec::new())
                        .iter()
                        .map(|v| {
                            wprs_admin::upgrade_legacy::sanitize_slug_simple(
                                v.as_str().unwrap_or(""),
                            )
                        })
                        .collect();
                    let val = input["rating_image"].as_str().unwrap_or("");
                    let replaced = val.replace("wp-links/links-images/", "wp-images/links/");
                    Ok(json!({ "slugs": titles, "rating_image": replaced }))
                }
                "101" => Ok(json!({
                    "indexes": UPGRADE_101_INDEXES.iter().map(|(t, i)| json!([t, i])).collect::<Vec<_>>()
                })),
                "110" => {
                    let td = input["time_difference"].as_f64().unwrap_or(0.0);
                    let tz = input["server_tz_offset"].as_i64().unwrap_or(0);
                    let (gmt_offset, add_hours, add_minutes) = upgrade_110_gmt_math(td, tz);
                    Ok(json!({
                        "gmt_offset": gmt_offset,
                        "add_hours": add_hours,
                        "add_minutes": add_minutes,
                    }))
                }
                "130" => {
                    let plugins = upgrade_130_normalize_active_plugins(
                        input["active_plugins_raw"].as_str().unwrap_or(""),
                    );
                    let content = input["slashed"].as_str().unwrap_or("");
                    let transformed = String::from_utf8_lossy(
                        &upgrade_130_deslash_and_addslashes(content.as_bytes()),
                    )
                    .into_owned();
                    Ok(json!({
                        "active_plugins": plugins,
                        "transformed": transformed,
                        "obsolete_tables": UPGRADE_130_OBSOLETE_TABLES,
                    }))
                }
                "160" => {
                    let modes = [
                        "nickname",
                        "login",
                        "firstname",
                        "lastname",
                        "namefl",
                        "namelf",
                        "",
                    ];
                    let mut display = Map::new();
                    for m in modes {
                        display.insert(
                            m.to_string(),
                            J::String(upgrade_160_display_name(
                                m, "nick", "jdoe", "Jane", "Doe",
                            )),
                        );
                    }
                    Ok(json!({
                        "display_names": display,
                        "old_user_fields": UPGRADE_160_OLD_USER_FIELDS,
                    }))
                }
                "210" => {
                    let mut mapped = Map::new();
                    for st in ["static", "attachment", "publish", "draft"] {
                        let (ns, nt) = upgrade_210_post_status_type(st);
                        mapped.insert(st.to_string(), json!({ "status": ns, "type": nt }));
                    }
                    Ok(json!({ "mapped": mapped }))
                }
                "230" => {
                    let raw: Vec<&str> = input["slugs"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(|v| v.as_str())
                        .collect();
                    let deduped = upgrade_230_dedupe_slugs(&raw);
                    Ok(json!({
                        "deduped": deduped.into_iter().map(|(s, g)| json!({"slug": s, "term_group": g})).collect::<Vec<_>>(),
                        "dropped_option_cols": UPGRADE_230_OLD_OPTIONS_FIELDS,
                        "dropped_tables": UPGRADE_230_OLD_TABLES,
                    }))
                }
                other => Err(format!("unknown upgrade_legacy_100_230 step: {other}").into()),
            }
        }
        "upgrade_250" => {
            let step = input["step"].as_str().unwrap_or("");
            match step {
                "thresholds" => {
                    let ver = input["db_version"].as_i64().unwrap_or(0);
                    Ok(json!({
                        "250": upgrade_250(ver),
                        "260": upgrade_260(ver),
                        "280": upgrade_280(ver),
                    }))
                }
                "290" => {
                    let ver = input["db_version"].as_i64().unwrap_or(0);
                    let depth = input["depth"].as_i64().unwrap_or(1);
                    let tc = input["thread_comments"].as_i64().unwrap_or(1);
                    let (nd, ntc) = upgrade_290_eval(ver, depth, tc);
                    Ok(json!({
                        "thread_comments_depth": nd,
                        "thread_comments": ntc,
                    }))
                }
                "350" => {
                    let names: Vec<&str> = input["names"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(|v| v.as_str())
                        .collect();
                    Ok(json!({ "meta_keys": upgrade_350_per_page_meta_keys(&names) }))
                }
                "cron_clear" => {
                    let hook = input["hook"].as_str().unwrap_or("");
                    let mut crons = PhpArray::new();
                    let mut hooks_100 = PhpArray::new();
                    hooks_100.insert(k("wp_auto_updates_maybe_update"), Value::Array(PhpArray::new()));
                    hooks_100.insert(k("wp_maybe_auto_update"), Value::Array(PhpArray::new()));
                    hooks_100.insert(k("keep_me"), Value::Array(PhpArray::new()));
                    crons.insert(Key::Int(100), Value::Array(hooks_100));
                    let (updated, changed) = clear_cron_hook_from_array(&crons, hook);
                    let remaining: Vec<String> = match updated.get(&Key::Int(100)) {
                        Some(Value::Array(h)) => h
                            .iter()
                            .map(|(hk, _)| match hk {
                                Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                                Key::Int(i) => i.to_string(),
                            })
                            .collect(),
                        _ => Vec::new(),
                    };
                    Ok(json!({ "changed": changed, "remaining": remaining }))
                }
                "430_comments" => {
                    let col_type = input["col_type"].as_str().unwrap_or("byte");
                    let col_len = input["col_length"].as_i64().unwrap_or(65535);
                    Ok(json!({ "allowed_length": upgrade_430_allowed_comment_length(col_type, col_len) }))
                }
                "440_roles" => {
                    let mut roles = PhpArray::new();
                    let mut admin_caps = PhpArray::new();
                    admin_caps.insert(k("manage_options"), Value::Bool(true));
                    admin_caps.insert(k("add_users"), Value::Bool(true));
                    let mut admin = PhpArray::new();
                    admin.insert(k("name"), Value::String(b"Administrator".to_vec()));
                    admin.insert(k("capabilities"), Value::Array(admin_caps));
                    roles.insert(k("administrator"), Value::Array(admin));
                    let changed = upgrade_440_strip_add_users(&mut roles);
                    let has_add_users = match roles.get(&k("administrator")) {
                        Some(Value::Array(r)) => match r.get(&k("capabilities")) {
                            Some(Value::Array(c)) => c.get(&k("add_users")).is_some(),
                            _ => false,
                        },
                        _ => false,
                    };
                    Ok(json!({ "changed": changed, "has_add_users": has_add_users }))
                }
                "460_uninstall" => {
                    let mut uninstall = PhpArray::new();
                    uninstall.insert(k("fn-plugin/p.php"), Value::String(b"my_uninstall_fn".to_vec()));
                    let mut static_cb = PhpArray::new();
                    static_cb.insert(Key::Int(0), Value::String(b"MyClass".to_vec()));
                    static_cb.insert(Key::Int(1), Value::String(b"uninstall".to_vec()));
                    uninstall.insert(k("static-plugin/p.php"), Value::Array(static_cb));
                    let mut obj_cb = PhpArray::new();
                    obj_cb.insert(
                        Key::Int(0),
                        Value::Object {
                            class: "stdClass".into(),
                            properties: PhpArray::new(),
                        },
                    );
                    obj_cb.insert(Key::Int(1), Value::String(b"uninstall".to_vec()));
                    uninstall.insert(k("obj-plugin/p.php"), Value::Array(obj_cb));
                    let filtered = upgrade_460_filter_uninstall_plugins(&uninstall);
                    let kept: Vec<String> = filtered
                        .iter()
                        .map(|(fk, _)| match fk {
                            Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                            Key::Int(i) => i.to_string(),
                        })
                        .collect();
                    Ok(json!({ "kept": kept }))
                }
                "network" => {
                    let ver = input["db_version"].as_i64().unwrap_or(0);
                    let mut opts = BTreeMap::new();
                    if let Some(obj) = input["opts"].as_object() {
                        for (ok, ov) in obj {
                            opts.insert(ok.clone(), ov.clone());
                        }
                    }
                    let mut themes = BTreeMap::new();
                    if let Some(obj) = input["themes"].as_object() {
                        for (tk, tv) in obj {
                            if let Some(s) = tv.as_str() {
                                themes.insert(tk.clone(), s.to_string());
                            }
                        }
                    }
                    let out = upgrade_network_eval(ver, opts, &themes);
                    Ok(J::Object(out.into_iter().collect()))
                }
                other => Err(format!("unknown upgrade_legacy_250_460 step: {other}").into()),
            }
        }
        other => Err(format!("unknown admin_upgrade_legacy vector: {other}").into()),
    }
}
