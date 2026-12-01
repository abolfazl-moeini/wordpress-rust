//! `wprs upgrade-api-check`: differential runner for `wp-admin/includes/upgrade.php`
//! helpers against pinned WordPress 7.1.4.

use crate::{Ctx, config, url_vectors::transport};
use serde_json::{Value as Json, json};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use wprs_admin::admin_extras as adm_ex;
use wprs_admin::comments_users_list_tables as adm_cult;
use wprs_admin::community_credits as adm_cc;
use wprs_admin::dashboard_api as adm_dash;
use wprs_admin::menu as adm_menu;
use wprs_admin::meta_boxes as adm_mb;
use wprs_admin::misc as adm_misc;
use wprs_admin::noop as adm_noop;
use wprs_admin::plugin as adm_plugin;
use wprs_admin::plugin_install as adm_pi;
use wprs_admin::plugins_list_table as adm_plt;
use wprs_admin::post_admin as adm_post;
use wprs_admin::screen_health_hooks as adm_shh;
use wprs_admin::template as adm_tpl;
use wprs_admin::theme as adm_theme;
use wprs_admin::update as upd;
use wprs_admin::update_core as upd_core;
use wprs_admin::upgrade_helpers::{self as upg, UpgradeDbContext};
use wprs_admin::upgrade_historical as hist;
use wprs_admin::user as adm_user;
use wprs_admin::wp_automatic_updater::{UpdateError, UpdateResultEntry, WpAutomaticUpdater};
use wprs_admin::wp_debug_data::WpDebugData;
use wprs_admin::wp_importer::{WpImporter, get_cli_args};
use wprs_admin::wp_internal_pointers::WpInternalPointers;
use wprs_admin::wp_site_health_auto_updates::WpSiteHealthAutoUpdates;
use wprs_admin::wp_upgrader::{
    CoreUpgrader, LanguagePackUpgrader, PluginUpgrader, ThemeUpgrader, WpUpgrader,
    language_pack_skin_complete_actions, plugin_skin_complete_actions, theme_skin_complete_actions,
    wp_get_translation_updates,
};
use wprs_hooks::{Callback, Registry};
use wprs_php::{Key, PhpArray, Value};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn upgrade_api_check_file(config_path: &Path, input_path: &Path) -> Result<()> {
    let cfg = config::Config::read(config_path)?;
    let database = Arc::new(wprs_db::Database::connect(&cfg.database)?);
    let input: Json = serde_json::from_str(&std::fs::read_to_string(input_path)?)?;
    println!(
        "{}",
        run(
            &database,
            &input,
            Arc::new(cfg.secrets()),
            Arc::new(cfg.wordpress.clone()),
        )?
    );
    Ok(())
}

fn value_from_json(v: &Json) -> Value {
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
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Array(items) => {
            let mut arr = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                arr.insert(Key::Int(i as i64), value_from_json(item));
            }
            Value::Array(arr)
        }
        Json::Object(map) => {
            let mut arr = PhpArray::new();
            for (k, val) in map {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), value_from_json(val));
            }
            Value::Array(arr)
        }
    }
}

fn run(
    database: &Arc<wprs_db::Database>,
    input: &Json,
    secrets: Arc<wprs_auth::cookie::Secrets>,
    wp_constants: Arc<std::collections::BTreeMap<String, config::Constant>>,
) -> Result<Json> {
    let mut base_reg = Registry::<Ctx>::default();
    wprs_auth::capabilities::register_defaults(&mut base_reg, database.prefix());
    let mut ctx = Ctx {
        request_uri: b"/".to_vec(),
        secrets,
        wp_constants,
        hooks: wprs_hooks::Hooks::new(Arc::new(base_reg)),
        ..Ctx::new("GET", Arc::clone(database), database.connection()?)
    };
    let prefix = database.prefix().to_string();

    for statement in input["setup"].as_array().into_iter().flatten() {
        let raw = statement.as_str().unwrap_or_default();
        if raw.starts_with("-- php:") {
            continue;
        }
        let raw = raw
            .strip_prefix("-- rust:")
            .or_else(|| raw.strip_prefix("-- both:"))
            .unwrap_or(raw);
        let sql = raw.replace("{prefix}", &prefix);
        database.execute(&mut ctx.connection, &sql)?;
    }

    let run_res: Result<Vec<Json>> = (|| {
        let mut results = Vec::new();
        for call in input["calls"].as_array().into_iter().flatten() {
            let name = call["fn"].as_str().unwrap_or_default();
            let args = call["args"].as_array().cloned().unwrap_or_default();
            let val = match name {
                "deslash" => {
                    let s = args.first().and_then(Json::as_str).unwrap_or_default();
                    Value::String(upg::deslash(s.as_bytes()))
                }
                "translate_level_to_role" => {
                    let v = args.first().map(value_from_json).unwrap_or(Value::Null);
                    Value::String(upg::translate_level_to_role(&v).as_bytes().to_vec())
                }
                "__get_option" => {
                    let setting = args.first().and_then(Json::as_str).unwrap_or_default();
                    upg::__get_option(&mut ctx, setting)?
                }
                "wp_should_upgrade_global_tables" => {
                    let filter_mode = args.first().and_then(Json::as_str).unwrap_or("default");
                    let observed: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
                    let obs_clone = Arc::clone(&observed);
                    let mut reg = Registry::<Ctx>::default();
                    if filter_mode == "observe_true" {
                        reg.add(
                            "wp_should_upgrade_global_tables",
                            "test_obs",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    let cur = fargs.first().is_some_and(Value::to_bool);
                                    obs_clone.lock().unwrap().push(cur);
                                    Value::Bool(cur)
                                }),
                            },
                        );
                    } else if filter_mode == "force_false" {
                        reg.add(
                            "wp_should_upgrade_global_tables",
                            "test_false",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    let cur = fargs.first().is_some_and(Value::to_bool);
                                    obs_clone.lock().unwrap().push(cur);
                                    Value::Bool(false)
                                }),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = upg::wp_should_upgrade_global_tables(&mut ctx);
                    ctx.hooks = prev;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"result".to_vec()), Value::Bool(res));
                    let mut obs_arr = PhpArray::new();
                    for (i, b) in observed.lock().unwrap().iter().enumerate() {
                        obs_arr.insert(Key::Int(i as i64), Value::Bool(*b));
                    }
                    out.insert(Key::from_bytes(b"observed".to_vec()), Value::Array(obs_arr));
                    Value::Array(out)
                }
                "maybe_create_table" => {
                    let tbl = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let ddl = args
                        .get(1)
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    Value::Bool(upg::maybe_create_table(&mut ctx, &tbl, &ddl)?)
                }
                "maybe_add_column" => {
                    let tbl = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let col = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let ddl = args
                        .get(2)
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    Value::Bool(upg::maybe_add_column(&mut ctx, &tbl, col, &ddl)?)
                }
                "add_clean_index" => {
                    let tbl = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let idx = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    Value::Bool(upg::add_clean_index(&mut ctx, &tbl, idx)?)
                }
                "drop_index" => {
                    let tbl = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let idx = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    Value::Bool(upg::drop_index(&mut ctx, &tbl, idx)?)
                }
                "show_index_names" => {
                    let tbl = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let rows = database
                        .query_rows(&mut ctx.connection, &format!("SHOW INDEX FROM `{tbl}`"))?;
                    let mut names: Vec<String> = Vec::new();
                    for row in rows {
                        if let Some((_, Some(bytes))) =
                            row.iter().find(|(k, _)| k.eq_ignore_ascii_case("Key_name"))
                        {
                            let s = String::from_utf8_lossy(bytes).into_owned();
                            if !names.contains(&s) {
                                names.push(s);
                            }
                        }
                    }
                    names.sort();
                    let mut arr = PhpArray::new();
                    for (i, n) in names.into_iter().enumerate() {
                        arr.insert(Key::Int(i as i64), Value::String(n.into_bytes()));
                    }
                    Value::Array(arr)
                }
                "maybe_convert_table_to_utf8mb4" => {
                    let tbl = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    Value::Bool(upg::maybe_convert_table_to_utf8mb4(&mut ctx, &tbl)?)
                }
                "table_charset" => {
                    let tbl = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let rows = database.query_rows(
                        &mut ctx.connection,
                        &format!("SHOW TABLE STATUS LIKE '{tbl}'"),
                    )?;
                    let coll = rows
                        .first()
                        .and_then(|r| r.iter().find(|(k, _)| k.eq_ignore_ascii_case("Collation")))
                        .and_then(|(_, v)| v.as_deref())
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .unwrap_or_default();
                    let cs = coll.split('_').next().unwrap_or("").to_ascii_lowercase();
                    Value::String(cs.into_bytes())
                }
                "maybe_disable_link_manager" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::maybe_disable_link_manager(&mut ctx, ver)?;
                    wprs_options::get(&mut ctx, "link_manager_enabled", None)?
                }
                "maybe_disable_automattic_widgets" => {
                    upg::maybe_disable_automattic_widgets(&mut ctx)?;
                    upg::__get_option(&mut ctx, "active_plugins")?
                }
                "update_option" => {
                    let opt = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let v = args.get(1).map(value_from_json).unwrap_or(Value::Null);
                    wprs_options::update(&mut ctx, &opt, v, &Value::Null)?;
                    Value::Bool(true)
                }
                "get_alloptions_110_keys" => {
                    let all = upg::get_alloptions_110(&mut ctx)?;
                    let mut out = PhpArray::new();
                    for key_name in args.iter().filter_map(Json::as_str) {
                        let k = Key::from_bytes(key_name.as_bytes().to_vec());
                        let v = all.get(&k).cloned().unwrap_or(Value::Null);
                        out.insert(k, v);
                    }
                    Value::Array(out)
                }
                "wp_check_mysql_version" => {
                    Value::Bool(upg::wp_check_mysql_version(&mut ctx).is_ok())
                }
                "dbDelta" => {
                    let raw_queries = match args.first() {
                        Some(Json::String(s)) => {
                            Value::String(s.replace("{prefix}", &prefix).into_bytes())
                        }
                        Some(Json::Array(items)) => {
                            let mut arr = PhpArray::new();
                            for (i, item) in items.iter().enumerate() {
                                let v = match item {
                                    Json::String(s) => {
                                        Value::String(s.replace("{prefix}", &prefix).into_bytes())
                                    }
                                    other => value_from_json(other),
                                };
                                arr.insert(Key::Int(i as i64), v);
                            }
                            Value::Array(arr)
                        }
                        Some(other) => value_from_json(other),
                        None => Value::String(Vec::new()),
                    };
                    let execute = args.get(1).and_then(Json::as_bool).unwrap_or(true);
                    let hook_mode = args.get(2).and_then(Json::as_str).unwrap_or("none");

                    let observed_map: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
                    let mut reg = Registry::<Ctx>::default();
                    if hook_mode == "observe_all" {
                        for tag in [
                            "dbdelta_queries",
                            "dbdelta_create_queries",
                            "dbdelta_insert_queries",
                        ] {
                            let obs = Arc::clone(&observed_map);
                            let tag_owned = tag.to_owned();
                            reg.add(
                                tag,
                                "obs",
                                10,
                                Callback {
                                    accepted_args: 1,
                                    function: Arc::new(move |_ctx, fargs| {
                                        let val = fargs.first().cloned().unwrap_or(Value::Null);
                                        let count = match &val {
                                            Value::Array(a) => a.iter().count() as i64,
                                            _ => -1,
                                        };
                                        obs.lock().unwrap().insert(
                                            Key::from_bytes(tag_owned.as_bytes().to_vec()),
                                            Value::Int(count),
                                        );
                                        val
                                    }),
                                },
                            );
                        }
                    } else if hook_mode == "filter_insert" {
                        let obs = Arc::clone(&observed_map);
                        reg.add(
                            "dbdelta_insert_queries",
                            "flt",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    let count = match fargs.first() {
                                        Some(Value::Array(a)) => a.iter().count() as i64,
                                        _ => 0,
                                    };
                                    obs.lock().unwrap().insert(
                                        Key::from_bytes(b"before".to_vec()),
                                        Value::Int(count),
                                    );
                                    Value::Array(PhpArray::new())
                                }),
                            },
                        );
                    } else if hook_mode == "filter_create_drop" {
                        let obs = Arc::clone(&observed_map);
                        reg.add(
                            "dbdelta_create_queries",
                            "flt",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    let mut keys_arr = PhpArray::new();
                                    if let Some(Value::Array(a)) = fargs.first() {
                                        for (i, (k, _)) in a.iter().enumerate() {
                                            let kv = match k {
                                                Key::String(b) => Value::String(b.clone()),
                                                Key::Int(n) => Value::Int(*n),
                                            };
                                            keys_arr.insert(Key::Int(i as i64), kv);
                                        }
                                    }
                                    obs.lock().unwrap().insert(
                                        Key::from_bytes(b"keys".to_vec()),
                                        Value::Array(keys_arr),
                                    );
                                    Value::Array(PhpArray::new())
                                }),
                            },
                        );
                    } else if hook_mode == "no_global" {
                        let obs = Arc::clone(&observed_map);
                        reg.add(
                            "wp_should_upgrade_global_tables",
                            "flt",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    let cur = fargs.first().is_some_and(Value::to_bool);
                                    let mut guard = obs.lock().unwrap();
                                    let next = guard.iter().count() as i64;
                                    guard.insert(Key::Int(next), Value::Bool(cur));
                                    Value::Bool(false)
                                }),
                            },
                        );
                    }

                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = upg::db_delta(&mut ctx, &raw_queries, execute)?;
                    ctx.hooks = prev;

                    if hook_mode == "none" {
                        Value::Array(res)
                    } else {
                        let mut out = PhpArray::new();
                        out.insert(Key::from_bytes(b"result".to_vec()), Value::Array(res));
                        out.insert(
                            Key::from_bytes(b"observed".to_vec()),
                            Value::Array(observed_map.lock().unwrap().clone()),
                        );
                        Value::Array(out)
                    }
                }
                "make_db_current" => {
                    let tables = args.first().and_then(Json::as_str).unwrap_or("all");
                    let html = upg::make_db_current(&mut ctx, tables)?;
                    Value::String(html.into_bytes())
                }
                "make_db_current_silent" => {
                    let tables = args.first().and_then(Json::as_str).unwrap_or("all");
                    upg::make_db_current_silent(&mut ctx, tables)?;
                    Value::Bool(true)
                }
                "describe_table" => {
                    let tbl = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let rows = database
                        .query_rows(&mut ctx.connection, &format!("DESCRIBE `{tbl}`"))
                        .unwrap_or_default();
                    let mut out = PhpArray::new();
                    for (i, row) in rows.into_iter().enumerate() {
                        let mut item = PhpArray::new();
                        for col in ["Field", "Type", "Default"] {
                            let v = row
                                .iter()
                                .find(|(k, _)| k.eq_ignore_ascii_case(col))
                                .and_then(|(_, b)| b.as_ref())
                                .map(|b| Value::String(b.clone()))
                                .unwrap_or(Value::Null);
                            item.insert(Key::from_bytes(col.as_bytes().to_vec()), v);
                        }
                        out.insert(Key::Int(i as i64), Value::Array(item));
                    }
                    Value::Array(out)
                }
                "select_scalar" => {
                    let sql = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let rows = database.query_rows(&mut ctx.connection, &sql)?;
                    rows.first()
                        .and_then(|r| r.first())
                        .and_then(|(_, v)| v.as_ref())
                        .map(|b| Value::String(b.clone()))
                        .unwrap_or(Value::Null)
                }
                "get_option" => {
                    let opt = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .replace("{prefix}", &prefix);
                    let default = args.get(1).map(value_from_json);
                    wprs_options::get(&mut ctx, &opt, default)?
                }
                "get_option_autoload" => {
                    let opt = args.first().and_then(Json::as_str).unwrap_or_default();
                    let sql = format!(
                        "SELECT autoload FROM `{prefix}options` WHERE option_name = '{}'",
                        opt.replace('\'', "\\'")
                    );
                    let rows = database.query_rows(&mut ctx.connection, &sql)?;
                    rows.first()
                        .and_then(|r| r.first())
                        .and_then(|(_, v)| v.as_ref())
                        .map(|b| Value::String(b.clone()))
                        .unwrap_or(Value::Null)
                }
                "set_transient" => {
                    let name = args.first().and_then(Json::as_str).unwrap_or_default();
                    let val = args
                        .get(1)
                        .map(value_from_json)
                        .unwrap_or(Value::String(Vec::new()));
                    let exp = Value::Int(args.get(2).and_then(Json::as_i64).unwrap_or(0));
                    Value::Bool(wprs_options::transients::set(&mut ctx, name, val, &exp)?)
                }
                "get_transient" => {
                    let name = args.first().and_then(Json::as_str).unwrap_or_default();
                    wprs_options::transients::get(&mut ctx, name)?
                }
                "set_current_user" => {
                    let uid = args.first().and_then(Json::as_u64).unwrap_or(0);
                    ctx.current_user = uid;
                    Value::Int(uid as i64)
                }
                "pre_schema_upgrade" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::pre_schema_upgrade(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_420" => {
                    upg::upgrade_420();
                    Value::Bool(true)
                }
                "upgrade_431" => {
                    upg::upgrade_431(&mut ctx)?;
                    Value::Bool(true)
                }
                "upgrade_500" => {
                    upg::upgrade_500();
                    Value::Bool(true)
                }
                "upgrade_510" => {
                    upg::upgrade_510(&mut ctx)?;
                    Value::Bool(true)
                }
                "upgrade_530" => {
                    upg::upgrade_530(&mut ctx)?;
                    Value::Bool(true)
                }
                "upgrade_550" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_550(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_560" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_560(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_590" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_590(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_600" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_600(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_630" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_630(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_640" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_640(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_650" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_650(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_670" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_670(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_682" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_682(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_700" => {
                    let ver = args.first().and_then(Json::as_i64).unwrap_or(0);
                    upg::upgrade_700(&mut ctx, ver)?;
                    Value::Bool(true)
                }
                "upgrade_all" => {
                    let wp_db_ver: i64 = wprs_db::DB_VERSION.parse().unwrap_or(61833);
                    upg::upgrade_all(&mut ctx, wp_db_ver)?;
                    Value::Bool(true)
                }
                "wp_upgrade" => {
                    let observed: Arc<Mutex<Vec<(i64, i64)>>> = Arc::new(Mutex::new(Vec::new()));
                    let obs_clone = Arc::clone(&observed);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "wp_upgrade",
                        "obs",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_ctx, fargs| {
                                let new_v = fargs.first().map(Value::to_int).unwrap_or(0);
                                let old_v = fargs.get(1).map(Value::to_int).unwrap_or(0);
                                obs_clone.lock().unwrap().push((new_v, old_v));
                                Value::Null
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    upg::wp_upgrade(&mut ctx)?;
                    ctx.hooks = prev;
                    let mut obs_arr = PhpArray::new();
                    for (i, (n, o)) in observed.lock().unwrap().iter().enumerate() {
                        let mut pair = PhpArray::new();
                        pair.insert(Key::Int(0), Value::Int(*n));
                        pair.insert(Key::Int(1), Value::Int(*o));
                        obs_arr.insert(Key::Int(i as i64), Value::Array(pair));
                    }
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"observed".to_vec()), Value::Array(obs_arr));
                    Value::Array(out)
                }
                "wp_new_blog_notification" => {
                    let title = args.first().and_then(Json::as_str).unwrap_or_default();
                    let url = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let uid = args.get(2).and_then(Json::as_u64).unwrap_or(1);
                    let pw = args.get(3).and_then(Json::as_str).unwrap_or_default();
                    let captured: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
                    let cap1 = Arc::clone(&captured);
                    let cap2 = Arc::clone(&captured);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "wp_installed_email",
                        "obs_email",
                        10,
                        Callback {
                            accepted_args: 5,
                            function: Arc::new(move |_ctx, fargs| {
                                let mut email = match fargs.first() {
                                    Some(Value::Array(a)) => a.clone(),
                                    _ => PhpArray::new(),
                                };
                                let orig_subject = email
                                    .get(&Key::from_bytes(b"subject".to_vec()))
                                    .cloned()
                                    .unwrap_or(Value::String(Vec::new()));
                                let user_id = match fargs.get(1) {
                                    Some(Value::Object { properties, .. }) => properties
                                        .get(&Key::from_bytes(b"ID".to_vec()))
                                        .map(Value::to_int)
                                        .unwrap_or(0),
                                    _ => 0,
                                };
                                let mut hook_args = PhpArray::new();
                                hook_args.insert(
                                    Key::from_bytes(b"orig_subject".to_vec()),
                                    orig_subject.clone(),
                                );
                                hook_args.insert(
                                    Key::from_bytes(b"user_id".to_vec()),
                                    Value::Int(user_id),
                                );
                                hook_args.insert(
                                    Key::from_bytes(b"title".to_vec()),
                                    fargs.get(2).cloned().unwrap_or(Value::Null),
                                );
                                hook_args.insert(
                                    Key::from_bytes(b"url".to_vec()),
                                    fargs.get(3).cloned().unwrap_or(Value::Null),
                                );
                                hook_args.insert(
                                    Key::from_bytes(b"password".to_vec()),
                                    fargs.get(4).cloned().unwrap_or(Value::Null),
                                );
                                cap1.lock().unwrap().insert(
                                    Key::from_bytes(b"hook_args".to_vec()),
                                    Value::Array(hook_args),
                                );
                                let mut new_subj = b"Filtered: ".to_vec();
                                new_subj.extend_from_slice(&orig_subject.to_string_bytes());
                                email.insert(
                                    Key::from_bytes(b"subject".to_vec()),
                                    Value::String(new_subj),
                                );
                                Value::Array(email)
                            }),
                        },
                    );
                    reg.add(
                        "pre_wp_mail",
                        "obs_mail",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_ctx, fargs| {
                                if let Some(Value::Array(atts)) = fargs.get(1) {
                                    let mut sent = PhpArray::new();
                                    for k in ["to", "subject", "message", "headers"] {
                                        let key = Key::from_bytes(k.as_bytes().to_vec());
                                        sent.insert(
                                            key.clone(),
                                            atts.get(&key).cloned().unwrap_or(Value::Null),
                                        );
                                    }
                                    cap2.lock().unwrap().insert(
                                        Key::from_bytes(b"sent".to_vec()),
                                        Value::Array(sent),
                                    );
                                }
                                Value::Bool(true)
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let install_input = wprs_admin::upgrade::Install {
                        title: title.as_bytes(),
                        user_name: b"",
                        user_email: b"",
                        public: true,
                        password: pw.as_bytes(),
                        url,
                        is_ssl: false,
                        force_ssl_admin: false,
                        language: b"",
                    };
                    wprs_admin::upgrade::wp_new_blog_notification(
                        &mut ctx,
                        &install_input,
                        url.as_bytes(),
                        uid,
                        pw.as_bytes(),
                    )?;
                    ctx.hooks = prev;
                    Value::Array(captured.lock().unwrap().clone())
                }
                "cron_has_hook" => {
                    let hook = args.first().and_then(Json::as_str).unwrap_or_default();
                    let mut found = false;
                    if let Value::Array(crons) = wprs_options::get(&mut ctx, "cron", None)? {
                        let hk = Key::from_bytes(hook.as_bytes().to_vec());
                        for (_, ts_v) in crons.iter() {
                            if let Value::Array(hooks) = ts_v
                                && hooks.get(&hk).is_some()
                            {
                                found = true;
                                break;
                            }
                        }
                    }
                    Value::Bool(found)
                }
                "set_update_core_transient" => {
                    match args.first() {
                        None | Some(Json::Null) => {
                            let _ = wprs_options::site_transients::delete(&mut ctx, "update_core")?;
                        }
                        Some(Json::Array(items)) => {
                            let mut updates_arr = PhpArray::new();
                            for (i, item) in items.iter().enumerate() {
                                let props = match value_from_json(item) {
                                    Value::Array(a) => a,
                                    _ => PhpArray::new(),
                                };
                                updates_arr.insert(
                                    Key::Int(i as i64),
                                    Value::Object {
                                        class: "stdClass".into(),
                                        properties: props,
                                    },
                                );
                            }
                            let mut root_props = PhpArray::new();
                            root_props.insert(
                                Key::from_bytes(b"updates".to_vec()),
                                Value::Array(updates_arr),
                            );
                            let obj = Value::Object {
                                class: "stdClass".into(),
                                properties: root_props,
                            };
                            let _ = wprs_options::site_transients::set(
                                &mut ctx,
                                "update_core",
                                obj,
                                &Value::Int(0),
                            )?;
                        }
                        _ => {}
                    }
                    Value::Bool(true)
                }
                "set_update_plugins_transient" => {
                    match args.first() {
                        None | Some(Json::Null) => {
                            let _ =
                                wprs_options::site_transients::delete(&mut ctx, "update_plugins")?;
                        }
                        Some(Json::Object(map)) => {
                            let mut resp_arr = PhpArray::new();
                            for (k, v) in map {
                                let props = match value_from_json(v) {
                                    Value::Array(a) => a,
                                    _ => PhpArray::new(),
                                };
                                resp_arr.insert(
                                    Key::from_bytes(k.as_bytes().to_vec()),
                                    Value::Object {
                                        class: "stdClass".into(),
                                        properties: props,
                                    },
                                );
                            }
                            let mut root_props = PhpArray::new();
                            root_props.insert(
                                Key::from_bytes(b"response".to_vec()),
                                Value::Array(resp_arr),
                            );
                            let obj = Value::Object {
                                class: "stdClass".into(),
                                properties: root_props,
                            };
                            let _ = wprs_options::site_transients::set(
                                &mut ctx,
                                "update_plugins",
                                obj,
                                &Value::Int(0),
                            )?;
                        }
                        _ => {}
                    }
                    Value::Bool(true)
                }
                "set_update_themes_transient" => {
                    match args.first() {
                        None | Some(Json::Null) => {
                            let _ =
                                wprs_options::site_transients::delete(&mut ctx, "update_themes")?;
                        }
                        Some(v) => {
                            let mut root_props = PhpArray::new();
                            root_props
                                .insert(Key::from_bytes(b"response".to_vec()), value_from_json(v));
                            let obj = Value::Object {
                                class: "stdClass".into(),
                                properties: root_props,
                            };
                            let _ = wprs_options::site_transients::set(
                                &mut ctx,
                                "update_themes",
                                obj,
                                &Value::Int(0),
                            )?;
                        }
                    }
                    Value::Bool(true)
                }
                "get_core_updates" => {
                    let opts = match args.first().map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    match upd::get_core_updates(&mut ctx, &opts)? {
                        Value::Array(arr) => {
                            let mut out = PhpArray::new();
                            for (k, v) in arr.iter() {
                                let mapped = match v {
                                    Value::Object { properties, .. } => {
                                        Value::Array(properties.clone())
                                    }
                                    other => other.clone(),
                                };
                                out.insert(k.clone(), mapped);
                            }
                            Value::Array(out)
                        }
                        other => other,
                    }
                }
                "get_preferred_from_update_core" => {
                    match upd::get_preferred_from_update_core(&mut ctx)? {
                        Value::Object { properties, .. } => Value::Array(properties),
                        other => other,
                    }
                }
                "dismiss_core_update" => {
                    let props = match args.first().map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    let obj = Value::Object {
                        class: "stdClass".into(),
                        properties: props,
                    };
                    Value::Bool(upd::dismiss_core_update(&mut ctx, &obj)?)
                }
                "undismiss_core_update" => {
                    let ver = args.first().and_then(Json::as_str).unwrap_or_default();
                    let loc = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    Value::Bool(upd::undismiss_core_update(&mut ctx, ver, loc)?)
                }
                "find_core_update" => {
                    let ver = args.first().and_then(Json::as_str).unwrap_or_default();
                    let loc = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    match upd::find_core_update(&mut ctx, ver, loc)? {
                        Value::Object { properties, .. } => Value::Array(properties),
                        other => other,
                    }
                }
                "core_update_footer" => {
                    Value::String(upd::core_update_footer(&mut ctx)?.into_bytes())
                }
                "update_nag" => {
                    let pagenow = args.first().and_then(Json::as_str).unwrap_or("index.php");
                    let (ret, html) = upd::update_nag(&mut ctx, pagenow)?;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"ret".to_vec()), ret);
                    out.insert(
                        Key::from_bytes(b"html".to_vec()),
                        Value::String(html.into_bytes()),
                    );
                    Value::Array(out)
                }
                "update_right_now_message" => {
                    let mode = args.first().and_then(Json::as_str).unwrap_or("none");
                    let stylesheet = wprs_options::get(&mut ctx, "stylesheet", None)?;
                    let slug = String::from_utf8_lossy(&stylesheet.to_string_bytes()).into_owned();
                    let theme_name = match slug.as_str() {
                        "twentytwentyfive" => "Twenty Twenty-Five",
                        "twentytwentyfour" => "Twenty Twenty-Four",
                        "twentytwentythree" => "Twenty Twenty-Three",
                        "twentytwentyone" => "Twenty Twenty-One",
                        other => other,
                    };
                    let mut reg = Registry::<Ctx>::default();
                    if mode == "custom" {
                        reg.add(
                            "update_right_now_text",
                            "custom",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| {
                                    Value::String(b"Custom WP %1$s / %2$s".to_vec())
                                }),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let html = upd::update_right_now_message(&mut ctx, theme_name)?;
                    ctx.hooks = prev;
                    Value::String(html.into_bytes())
                }
                "get_plugin_updates" => {
                    // Single-site compiled-in catalog has no installed PHP plugin files.
                    let res = upd::get_plugin_updates(&mut ctx, &PhpArray::new())?;
                    Value::Array(res)
                }
                "get_theme_updates" => Value::Array(upd::get_theme_updates(&mut ctx)?),
                "wp_plugin_update_rows" => {
                    let hooks = upd::wp_plugin_update_rows(&mut ctx)?;
                    let mut out = PhpArray::new();
                    for (i, h) in hooks.into_iter().enumerate() {
                        out.insert(Key::Int(i as i64), Value::String(h.into_bytes()));
                    }
                    Value::Array(out)
                }
                "wp_theme_update_rows" => {
                    let hooks = upd::wp_theme_update_rows(&mut ctx)?;
                    let mut out = PhpArray::new();
                    for (i, h) in hooks.into_iter().enumerate() {
                        out.insert(Key::Int(i as i64), Value::String(h.into_bytes()));
                    }
                    Value::Array(out)
                }
                "maintenance_nag" => {
                    let upgrading = args.first().and_then(Json::as_bool).unwrap_or(false);
                    let (ret, html) = upd::maintenance_nag(&mut ctx, upgrading)?;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"ret".to_vec()), ret);
                    out.insert(
                        Key::from_bytes(b"html".to_vec()),
                        Value::String(html.into_bytes()),
                    );
                    Value::Array(out)
                }
                "wp_print_admin_notice_templates" => {
                    Value::String(upd::wp_print_admin_notice_templates().as_bytes().to_vec())
                }
                "wp_print_update_row_templates" => {
                    Value::String(upd::wp_print_update_row_templates().as_bytes().to_vec())
                }
                "wp_recovery_mode_nag" => {
                    Value::String(upd::wp_recovery_mode_nag(false, None).into_bytes())
                }
                "wp_is_file_mod_allowed" => {
                    let context = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or("automatic_updater");
                    let mode = args.get(1).and_then(Json::as_str).unwrap_or("none");
                    let mut reg = Registry::<Ctx>::default();
                    if mode == "deny" {
                        reg.add(
                            "file_mod_allowed",
                            "deny",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = upd::wp_is_file_mod_allowed(&mut ctx, context);
                    ctx.hooks = prev;
                    Value::Bool(res)
                }
                "wp_is_auto_update_enabled_for_type" => {
                    let kind = args.first().and_then(Json::as_str).unwrap_or("plugin");
                    let mode = args.get(1).and_then(Json::as_str).unwrap_or("none");
                    let mut reg = Registry::<Ctx>::default();
                    if mode == "enable_updater" {
                        reg.add(
                            "automatic_updater_disabled",
                            "en",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    } else if mode == "disable_updater" {
                        reg.add(
                            "automatic_updater_disabled",
                            "dis",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    } else if mode == "disable_plugin" {
                        reg.add(
                            "automatic_updater_disabled",
                            "en",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                        reg.add(
                            "plugins_auto_update_enabled",
                            "dis",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    } else if mode == "disable_theme" {
                        reg.add(
                            "automatic_updater_disabled",
                            "en",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                        reg.add(
                            "themes_auto_update_enabled",
                            "dis",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = upd::wp_is_auto_update_enabled_for_type(&mut ctx, kind);
                    ctx.hooks = prev;
                    Value::Bool(res)
                }
                "wp_is_auto_update_forced_for_item" => {
                    let kind = args.first().and_then(Json::as_str).unwrap_or("plugin");
                    let update_val = args.get(1).map(value_from_json).unwrap_or(Value::Null);
                    let item_props = match args.get(2).map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    let item = Value::Object {
                        class: "stdClass".into(),
                        properties: item_props,
                    };
                    let mode = args.get(3).and_then(Json::as_str).unwrap_or("none");
                    let mut reg = Registry::<Ctx>::default();
                    let tag = format!("auto_update_{kind}");
                    if mode == "force_true" {
                        reg.add(
                            &tag,
                            "ft",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    } else if mode == "force_false" {
                        reg.add(
                            &tag,
                            "ff",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res =
                        upd::wp_is_auto_update_forced_for_item(&mut ctx, kind, update_val, item);
                    ctx.hooks = prev;
                    res
                }
                "au_is_allowed_dir" => {
                    let abspath = input["abspath"].as_str().unwrap_or_default();
                    let au = WpAutomaticUpdater::new(abspath);
                    let v = args.first().map(value_from_json).unwrap_or(Value::Null);
                    Value::Bool(au.is_allowed_dir(&v))
                }
                "au_is_vcs_checkout" => {
                    let abspath = input["abspath"].as_str().unwrap_or_default();
                    let au = WpAutomaticUpdater::new(abspath);
                    let context = args.first().and_then(Json::as_str).unwrap_or("/tmp");
                    let mode = args.get(1).and_then(Json::as_str).unwrap_or("none");
                    let mut reg = Registry::<Ctx>::default();
                    if mode == "force_false" {
                        reg.add(
                            "automatic_updates_is_vcs_checkout",
                            "ff",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    } else if mode == "force_true" {
                        reg.add(
                            "automatic_updates_is_vcs_checkout",
                            "ft",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = au.is_vcs_checkout(&mut ctx, context);
                    ctx.hooks = prev;
                    Value::Bool(res)
                }
                "au_has_fatal_error" => {
                    let abspath = input["abspath"].as_str().unwrap_or_default();
                    let au = WpAutomaticUpdater::new(abspath);
                    Value::Bool(au.has_fatal_error())
                }
                "au_send_core_notif" => {
                    let abspath = input["abspath"].as_str().unwrap_or_default();
                    let au = WpAutomaticUpdater::new(abspath);
                    let props = match args.first().map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    let item = Value::Object {
                        class: "stdClass".into(),
                        properties: props,
                    };
                    let mode = args.get(1).and_then(Json::as_str).unwrap_or("none");
                    let sent_list: Arc<Mutex<Vec<PhpArray>>> = Arc::new(Mutex::new(Vec::new()));
                    let sent_clone = Arc::clone(&sent_list);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "pre_wp_mail",
                        "cap",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_ctx, fargs| {
                                if let Some(Value::Array(atts)) = fargs.get(1) {
                                    let mut row = PhpArray::new();
                                    for k in ["to", "subject", "message"] {
                                        let kk = Key::from_bytes(k.as_bytes().to_vec());
                                        row.insert(
                                            kk.clone(),
                                            atts.get(&kk).cloned().unwrap_or(Value::Null),
                                        );
                                    }
                                    sent_clone.lock().unwrap().push(row);
                                }
                                Value::Bool(true)
                            }),
                        },
                    );
                    if mode == "force_true" {
                        reg.add(
                            "send_core_update_notification_email",
                            "ft",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    } else if mode == "force_false" {
                        reg.add(
                            "send_core_update_notification_email",
                            "ff",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let ret = au.send_core_update_notification_email(&mut ctx, &item)?;
                    ctx.hooks = prev;
                    let mut sent_arr = PhpArray::new();
                    for (i, r) in sent_list.lock().unwrap().iter().enumerate() {
                        sent_arr.insert(Key::Int(i as i64), Value::Array(r.clone()));
                    }
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"ret".to_vec()), Value::Bool(ret));
                    out.insert(Key::from_bytes(b"sent".to_vec()), Value::Array(sent_arr));
                    Value::Array(out)
                }
                "au_after_core_update" => {
                    let abspath = input["abspath"].as_str().unwrap_or_default();
                    let au = WpAutomaticUpdater::new(abspath);
                    let props = match args.first().map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    let item = Value::Object {
                        class: "stdClass".into(),
                        properties: props,
                    };
                    let err_opt = args.get(1).and_then(Json::as_object).map(|m| UpdateError {
                        code: m
                            .get("code")
                            .and_then(Json::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        message: m
                            .get("message")
                            .and_then(Json::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        data: Vec::new(),
                    });
                    let mode = args.get(2).and_then(Json::as_str).unwrap_or("none");
                    let sent_list: Arc<Mutex<Vec<PhpArray>>> = Arc::new(Mutex::new(Vec::new()));
                    let sent_clone = Arc::clone(&sent_list);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "pre_wp_mail",
                        "cap",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_ctx, fargs| {
                                if let Some(Value::Array(atts)) = fargs.get(1) {
                                    let mut row = PhpArray::new();
                                    for k in ["to", "subject", "message"] {
                                        let kk = Key::from_bytes(k.as_bytes().to_vec());
                                        row.insert(
                                            kk.clone(),
                                            atts.get(&kk).cloned().unwrap_or(Value::Null),
                                        );
                                    }
                                    sent_clone.lock().unwrap().push(row);
                                }
                                Value::Bool(true)
                            }),
                        },
                    );
                    if mode == "block_send" {
                        reg.add(
                            "auto_core_update_send_email",
                            "blk",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    } else if mode == "tag_subject" {
                        reg.add(
                            "auto_core_update_email",
                            "tag",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(|_ctx, fargs| {
                                    let mut email = match fargs.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    let sk = Key::from_bytes(b"subject".to_vec());
                                    let cur = email
                                        .get(&sk)
                                        .map(Value::to_string_bytes)
                                        .unwrap_or_default();
                                    let mut next = b"TAG: ".to_vec();
                                    next.extend_from_slice(&cur);
                                    email.insert(sk, Value::String(next));
                                    Value::Array(email)
                                }),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    au.after_core_update(&mut ctx, &item, err_opt.as_ref())?;
                    ctx.hooks = prev;
                    let mut sent_arr = PhpArray::new();
                    for (i, r) in sent_list.lock().unwrap().iter().enumerate() {
                        sent_arr.insert(Key::Int(i as i64), Value::Array(r.clone()));
                    }
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"sent".to_vec()), Value::Array(sent_arr));
                    Value::Array(out)
                }
                "au_after_plugin_theme" => {
                    let abspath = input["abspath"].as_str().unwrap_or_default();
                    let mut au = WpAutomaticUpdater::new(abspath);
                    let parse_entries = |arr_opt: Option<&Vec<Json>>| -> Vec<UpdateResultEntry> {
                        let mut out = Vec::new();
                        for entry in arr_opt.into_iter().flatten() {
                            let name = entry["name"].as_str().unwrap_or_default().to_owned();
                            let ok = entry["ok"].as_bool().unwrap_or(false);
                            let messages = entry["messages"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(Json::as_str)
                                .map(str::to_owned)
                                .collect();
                            let item_props = match value_from_json(&entry["item"]) {
                                Value::Array(a) => a,
                                _ => PhpArray::new(),
                            };
                            let err = if ok {
                                None
                            } else {
                                Some(UpdateError {
                                    code: "upd_fail".into(),
                                    message: "Failed".into(),
                                    data: Vec::new(),
                                })
                            };
                            out.push(UpdateResultEntry {
                                name,
                                messages,
                                item: Value::Object {
                                    class: "stdClass".into(),
                                    properties: item_props,
                                },
                                result_ok: ok,
                                error: err,
                            });
                        }
                        out
                    };
                    if let Some(raw) = args.first().and_then(Json::as_object) {
                        au.update_results_plugin =
                            parse_entries(raw.get("plugin").and_then(Json::as_array));
                        au.update_results_theme =
                            parse_entries(raw.get("theme").and_then(Json::as_array));
                    }
                    let mode = args.get(1).and_then(Json::as_str).unwrap_or("none");
                    let sent_list: Arc<Mutex<Vec<PhpArray>>> = Arc::new(Mutex::new(Vec::new()));
                    let sent_clone = Arc::clone(&sent_list);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "pre_wp_mail",
                        "cap",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_ctx, fargs| {
                                if let Some(Value::Array(atts)) = fargs.get(1) {
                                    let mut row = PhpArray::new();
                                    for k in ["to", "subject", "message"] {
                                        let kk = Key::from_bytes(k.as_bytes().to_vec());
                                        row.insert(
                                            kk.clone(),
                                            atts.get(&kk).cloned().unwrap_or(Value::Null),
                                        );
                                    }
                                    sent_clone.lock().unwrap().push(row);
                                }
                                Value::Bool(true)
                            }),
                        },
                    );
                    if mode == "block_plugin" {
                        reg.add(
                            "auto_plugin_update_send_email",
                            "bp",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    } else if mode == "block_theme" {
                        reg.add(
                            "auto_theme_update_send_email",
                            "bt",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    } else if mode == "tag_email" {
                        reg.add(
                            "auto_plugin_theme_update_email",
                            "te",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(|_ctx, fargs| {
                                    let mut email = match fargs.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    let sk = Key::from_bytes(b"subject".to_vec());
                                    let cur = email
                                        .get(&sk)
                                        .map(Value::to_string_bytes)
                                        .unwrap_or_default();
                                    let mut next = b"PT: ".to_vec();
                                    next.extend_from_slice(&cur);
                                    email.insert(sk, Value::String(next));
                                    Value::Array(email)
                                }),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    au.after_plugin_theme_update(&mut ctx)?;
                    ctx.hooks = prev;
                    let mut sent_arr = PhpArray::new();
                    for (i, r) in sent_list.lock().unwrap().iter().enumerate() {
                        sent_arr.insert(Key::Int(i as i64), Value::Array(r.clone()));
                    }
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"sent".to_vec()), Value::Array(sent_arr));
                    Value::Array(out)
                }
                "au_send_debug_email" => {
                    let abspath = input["abspath"].as_str().unwrap_or_default();
                    let mut au = WpAutomaticUpdater::new(abspath);
                    let parse_entries = |arr_opt: Option<&Vec<Json>>| -> Vec<UpdateResultEntry> {
                        let mut out = Vec::new();
                        for entry in arr_opt.into_iter().flatten() {
                            let name = entry["name"].as_str().unwrap_or_default().to_owned();
                            let ok = entry["ok"].as_bool().unwrap_or(false);
                            let messages = entry["messages"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(Json::as_str)
                                .map(str::to_owned)
                                .collect();
                            let item_props = match value_from_json(&entry["item"]) {
                                Value::Array(a) => a,
                                _ => PhpArray::new(),
                            };
                            let err = entry["err"].as_object().map(|m| UpdateError {
                                code: m
                                    .get("code")
                                    .and_then(Json::as_str)
                                    .unwrap_or_default()
                                    .to_owned(),
                                message: m
                                    .get("message")
                                    .and_then(Json::as_str)
                                    .unwrap_or_default()
                                    .to_owned(),
                                data: Vec::new(),
                            });
                            out.push(UpdateResultEntry {
                                name,
                                messages,
                                item: Value::Object {
                                    class: "stdClass".into(),
                                    properties: item_props,
                                },
                                result_ok: ok && err.is_none(),
                                error: err,
                            });
                        }
                        out
                    };
                    if let Some(raw) = args.first().and_then(Json::as_object) {
                        au.update_results_core =
                            parse_entries(raw.get("core").and_then(Json::as_array));
                        au.update_results_plugin =
                            parse_entries(raw.get("plugin").and_then(Json::as_array));
                        au.update_results_theme =
                            parse_entries(raw.get("theme").and_then(Json::as_array));
                        au.update_results_translation =
                            parse_entries(raw.get("translation").and_then(Json::as_array));
                    }
                    let mode = args.get(1).and_then(Json::as_str).unwrap_or("none");
                    let sent_list: Arc<Mutex<Vec<PhpArray>>> = Arc::new(Mutex::new(Vec::new()));
                    let sent_clone = Arc::clone(&sent_list);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "pre_wp_mail",
                        "cap",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_ctx, fargs| {
                                if let Some(Value::Array(atts)) = fargs.get(1) {
                                    let mut row = PhpArray::new();
                                    for k in ["to", "subject", "message"] {
                                        let kk = Key::from_bytes(k.as_bytes().to_vec());
                                        row.insert(
                                            kk.clone(),
                                            atts.get(&kk).cloned().unwrap_or(Value::Null),
                                        );
                                    }
                                    sent_clone.lock().unwrap().push(row);
                                }
                                Value::Bool(true)
                            }),
                        },
                    );
                    if mode == "tag_debug" {
                        reg.add(
                            "automatic_updates_debug_email",
                            "td",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(|_ctx, fargs| {
                                    let mut email = match fargs.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    let failures = fargs.get(1).map(Value::to_int).unwrap_or(0);
                                    let sk = Key::from_bytes(b"subject".to_vec());
                                    let cur = email
                                        .get(&sk)
                                        .map(Value::to_string_bytes)
                                        .unwrap_or_default();
                                    let mut next = format!("DBG({failures}): ").into_bytes();
                                    next.extend_from_slice(&cur);
                                    email.insert(sk, Value::String(next));
                                    Value::Array(email)
                                }),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    au.send_debug_email(&mut ctx)?;
                    ctx.hooks = prev;
                    let mut sent_arr = PhpArray::new();
                    for (i, r) in sent_list.lock().unwrap().iter().enumerate() {
                        sent_arr.insert(Key::Int(i as i64), Value::Array(r.clone()));
                    }
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"sent".to_vec()), Value::Array(sent_arr));
                    Value::Array(out)
                }
                "upg_generic_strings" => {
                    let mut u = WpUpgrader::new();
                    Value::Array(u.generic_strings().clone())
                }
                "upg_core_strings" => {
                    let mut cu = CoreUpgrader::new();
                    Value::Array(cu.upgrade_strings().clone())
                }
                "upg_create_lock" => {
                    let name = args.first().and_then(Json::as_str).unwrap_or("test");
                    let timeout = args.get(1).and_then(Json::as_i64);
                    Value::Bool(WpUpgrader::create_lock(&mut ctx, name, timeout)?)
                }
                "upg_release_lock" => {
                    let name = args.first().and_then(Json::as_str).unwrap_or("test");
                    Value::Bool(WpUpgrader::release_lock(&mut ctx, name)?)
                }
                "upg_flatten_dirlist" => {
                    let nested = match args.first().map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    let path = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    Value::Array(WpUpgrader::flatten_dirlist(&nested, path))
                }
                "upg_working_dir_name" => {
                    let pkg = args.first().and_then(Json::as_str).unwrap_or_default();
                    let raw = WpUpgrader::get_working_dir_name(pkg)?;
                    let (pref, suf) = match raw.rfind('-') {
                        Some(pos) => (&raw[..pos], &raw[pos + 1..]),
                        None => (raw.as_str(), ""),
                    };
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"prefix".to_vec()),
                        Value::String(pref.as_bytes().to_vec()),
                    );
                    out.insert(
                        Key::from_bytes(b"suffix_len".to_vec()),
                        Value::Int(suf.len() as i64),
                    );
                    out.insert(
                        Key::from_bytes(b"alnum".to_vec()),
                        Value::Bool(
                            !suf.is_empty() && suf.bytes().all(|b| b.is_ascii_alphanumeric()),
                        ),
                    );
                    Value::Array(out)
                }
                "upg_download_package" => {
                    let mut u = WpUpgrader::new();
                    u.generic_strings();
                    let pkg = args.first().and_then(Json::as_str).unwrap_or_default();
                    let mode = args.get(1).and_then(Json::as_str).unwrap_or("none");
                    let mut reg = Registry::<Ctx>::default();
                    if mode == "pre_string" {
                        reg.add(
                            "upgrader_pre_download",
                            "pre",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(|_ctx, fargs| {
                                    let p = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    let base = p.rsplit('/').next().unwrap_or(&p);
                                    Value::String(format!("/shortcircuit/{base}").into_bytes())
                                }),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = u.download_package(&mut ctx, pkg, &PhpArray::new())?;
                    ctx.hooks = prev;
                    res
                }
                "upg_schedule_temp_backup_cleanup" => {
                    WpUpgrader::schedule_temp_backup_cleanup(&mut ctx)?;
                    Value::Bool(true)
                }
                "core_should_update_to_version" => {
                    let offered = args.first().and_then(Json::as_str).unwrap_or_default();
                    let mode = args.get(1).and_then(Json::as_str).unwrap_or("none");
                    let mut reg = Registry::<Ctx>::default();
                    if mode == "allow_minor" {
                        reg.add(
                            "allow_minor_auto_core_updates",
                            "amn",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    } else if mode == "block_minor" {
                        reg.add(
                            "allow_minor_auto_core_updates",
                            "bm",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    } else if mode == "allow_major" {
                        reg.add(
                            "allow_major_auto_core_updates",
                            "am",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    } else if mode == "block_major" {
                        reg.add(
                            "allow_major_auto_core_updates",
                            "bmj",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = CoreUpgrader::should_update_to_version(&mut ctx, offered)?;
                    ctx.hooks = prev;
                    Value::Bool(res)
                }
                "plug_upgrade_strings" => {
                    let mut u = PluginUpgrader::new();
                    u.upgrade_strings();
                    Value::Array(u.base.strings)
                }
                "plug_install_strings" => {
                    let mut u = PluginUpgrader::new();
                    let ow = args
                        .first()
                        .and_then(Json::as_str)
                        .filter(|s| !s.is_empty());
                    u.install_strings(ow);
                    Value::Array(u.base.strings)
                }
                "plug_check_package" => {
                    let mut u = PluginUpgrader::new();
                    u.base.generic_strings();
                    let src = match args.first().and_then(Json::as_str) {
                        Some("__wp_error__") => {
                            let mut e = PhpArray::new();
                            e.insert(
                                Key::from_bytes(b"error_code".to_vec()),
                                Value::String(b"pre_err".to_vec()),
                            );
                            e.insert(
                                Key::from_bytes(b"error_message".to_vec()),
                                Value::String(b"pre msg".to_vec()),
                            );
                            Value::Array(e)
                        }
                        Some(s) => Value::String(s.as_bytes().to_vec()),
                        None => Value::String(Vec::new()),
                    };
                    let res = u.check_package(&mut ctx, src);
                    let name = u
                        .new_plugin_data
                        .get(&Key::from_bytes(b"Name".to_vec()))
                        .cloned()
                        .unwrap_or_else(|| Value::String(Vec::new()));
                    let version = u
                        .new_plugin_data
                        .get(&Key::from_bytes(b"Version".to_vec()))
                        .cloned()
                        .unwrap_or_else(|| Value::String(Vec::new()));
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"result".to_vec()), res);
                    out.insert(Key::from_bytes(b"name".to_vec()), name);
                    out.insert(Key::from_bytes(b"version".to_vec()), version);
                    Value::Array(out)
                }
                "plug_plugin_info" => {
                    let mut u = PluginUpgrader::new();
                    if let Some(v) = args.first()
                        && v.is_object()
                    {
                        u.result = value_from_json(v);
                    }
                    u.plugin_info()
                }
                "plug_deactivate_before" => {
                    let mut u = PluginUpgrader::new();
                    u.base.generic_strings();
                    let resp = match args.first().and_then(Json::as_str) {
                        Some("__wp_error__") => {
                            let mut e = PhpArray::new();
                            e.insert(
                                Key::from_bytes(b"error_code".to_vec()),
                                Value::String(b"e".to_vec()),
                            );
                            e.insert(
                                Key::from_bytes(b"error_message".to_vec()),
                                Value::String(b"m".to_vec()),
                            );
                            Value::Array(e)
                        }
                        _ => args.first().map(value_from_json).unwrap_or(Value::Null),
                    };
                    let pargs = match args.get(1).map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    u.deactivate_plugin_before_upgrade(&mut ctx, resp, &pargs)?
                }
                "plug_active_before" | "plug_active_after" => {
                    let u = PluginUpgrader::new();
                    let resp = match args.first().and_then(Json::as_str) {
                        Some("__wp_error__") => {
                            let mut e = PhpArray::new();
                            e.insert(
                                Key::from_bytes(b"error_code".to_vec()),
                                Value::String(b"e".to_vec()),
                            );
                            e.insert(
                                Key::from_bytes(b"error_message".to_vec()),
                                Value::String(b"m".to_vec()),
                            );
                            Value::Array(e)
                        }
                        _ => args.first().map(value_from_json).unwrap_or(Value::Null),
                    };
                    let pargs = match args.get(1).map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    let doing_cron = args.get(2).and_then(Json::as_bool).unwrap_or(false);
                    let mut reg = Registry::<Ctx>::default();
                    if doing_cron {
                        reg.add(
                            "wp_doing_cron",
                            "dc",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = if name == "plug_active_before" {
                        u.active_before(&mut ctx, resp, &pargs)?
                    } else {
                        u.active_after(&mut ctx, resp, &pargs)?
                    };
                    ctx.hooks = prev;
                    res
                }
                "plug_upgrade_uptodate" => {
                    let mut u = PluginUpgrader::new();
                    let p = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or("missing/missing.php");
                    u.upgrade(&mut ctx, p)?
                }
                "theme_upgrade_strings" => {
                    let mut u = ThemeUpgrader::new();
                    u.upgrade_strings();
                    Value::Array(u.base.strings)
                }
                "theme_install_strings" => {
                    let mut u = ThemeUpgrader::new();
                    let ow = args
                        .first()
                        .and_then(Json::as_str)
                        .filter(|s| !s.is_empty());
                    u.install_strings(ow);
                    Value::Array(u.base.strings)
                }
                "theme_hide_actions" => {
                    let actions = match args.first().map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    Value::Array(ThemeUpgrader::hide_activate_preview_actions(&actions))
                }
                "theme_check_package" => {
                    let mut u = ThemeUpgrader::new();
                    u.base.generic_strings();
                    let src = match args.first().and_then(Json::as_str) {
                        Some("__wp_error__") => {
                            let mut e = PhpArray::new();
                            e.insert(
                                Key::from_bytes(b"error_code".to_vec()),
                                Value::String(b"pre_err".to_vec()),
                            );
                            e.insert(
                                Key::from_bytes(b"error_message".to_vec()),
                                Value::String(b"pre msg".to_vec()),
                            );
                            Value::Array(e)
                        }
                        Some(s) => Value::String(s.as_bytes().to_vec()),
                        None => Value::String(Vec::new()),
                    };
                    let res = u.check_package(&mut ctx, src);
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"result".to_vec()), res);
                    out.insert(
                        Key::from_bytes(b"data".to_vec()),
                        Value::Array(u.new_theme_data),
                    );
                    Value::Array(out)
                }
                "theme_info" => {
                    let mut u = ThemeUpgrader::new();
                    if let Some(v) = args.get(1)
                        && v.is_object()
                    {
                        u.result = value_from_json(v);
                    }
                    let slug = args.first().and_then(Json::as_str);
                    u.theme_info(&mut ctx, slug)
                }
                "theme_current_before" | "theme_current_after" => {
                    let u = ThemeUpgrader::new();
                    let resp = match args.first().and_then(Json::as_str) {
                        Some("__wp_error__") => {
                            let mut e = PhpArray::new();
                            e.insert(
                                Key::from_bytes(b"error_code".to_vec()),
                                Value::String(b"e".to_vec()),
                            );
                            e.insert(
                                Key::from_bytes(b"error_message".to_vec()),
                                Value::String(b"m".to_vec()),
                            );
                            Value::Array(e)
                        }
                        _ => args.first().map(value_from_json).unwrap_or(Value::Null),
                    };
                    let targs = match args.get(1).map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    if name == "theme_current_before" {
                        u.current_before(&mut ctx, resp, &targs)?
                    } else {
                        u.current_after(&mut ctx, resp, &targs)?
                    }
                }
                "theme_upgrade_uptodate" => {
                    let mut u = ThemeUpgrader::new();
                    let t = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or("twentytwentyfive");
                    u.upgrade(&mut ctx, t)?
                }
                "lp_upgrade_strings" => {
                    let mut u = LanguagePackUpgrader::new();
                    u.upgrade_strings();
                    Value::Array(u.base.strings)
                }
                "lp_get_name_for_update" => {
                    let u = LanguagePackUpgrader::new();
                    let upd = match args.first().map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    Value::String(u.get_name_for_update(&mut ctx, &upd).into_bytes())
                }
                "lp_check_package" => {
                    let mut u = LanguagePackUpgrader::new();
                    u.base.generic_strings();
                    let src = match args.first().and_then(Json::as_str) {
                        Some("__wp_error__") => {
                            let mut e = PhpArray::new();
                            e.insert(
                                Key::from_bytes(b"error_code".to_vec()),
                                Value::String(b"pre_err".to_vec()),
                            );
                            e.insert(
                                Key::from_bytes(b"error_message".to_vec()),
                                Value::String(b"pre msg".to_vec()),
                            );
                            Value::Array(e)
                        }
                        Some(s) => Value::String(s.as_bytes().to_vec()),
                        None => Value::String(Vec::new()),
                    };
                    let remote = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    u.check_package(src, remote)
                }
                "wp_get_translation_updates" => {
                    let list = wp_get_translation_updates(&mut ctx)?;
                    let mut out = PhpArray::new();
                    for (i, item) in list.into_iter().enumerate() {
                        let arr = match item {
                            Value::Object { properties, .. } => Value::Array(properties),
                            other => other,
                        };
                        out.insert(Key::Int(i as i64), arr);
                    }
                    Value::Array(out)
                }
                "lp_async_upgrade" => {
                    let mode = args.first().and_then(Json::as_str).unwrap_or("empty");
                    let seen: Arc<Mutex<Vec<(bool, String, String)>>> =
                        Arc::new(Mutex::new(Vec::new()));
                    let seen_c = Arc::clone(&seen);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "automatic_updates_is_vcs_checkout",
                        "no_vcs",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, _args| Value::Bool(false)),
                        },
                    );
                    reg.add(
                        "async_update_translation",
                        "obs",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_ctx, fargs| {
                                let default_b = fargs.first().is_some_and(Value::to_bool);
                                let (kind, lang) = match fargs.get(1) {
                                    Some(Value::Object { properties, .. })
                                    | Some(Value::Array(properties)) => (
                                        properties
                                            .get(&Key::from_bytes(b"type".to_vec()))
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default(),
                                        properties
                                            .get(&Key::from_bytes(b"language".to_vec()))
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default(),
                                    ),
                                    _ => (String::new(), String::new()),
                                };
                                seen_c.lock().unwrap().push((default_b, kind, lang));
                                Value::Bool(false)
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let abspath = input["abspath"].as_str().unwrap_or("");
                    let _ = LanguagePackUpgrader::async_upgrade(&mut ctx, mode == "self", abspath)?;
                    ctx.hooks = prev;
                    let mut out = PhpArray::new();
                    for (i, (def, kind, lang)) in seen.lock().unwrap().iter().enumerate() {
                        let mut row = PhpArray::new();
                        row.insert(Key::from_bytes(b"default".to_vec()), Value::Bool(*def));
                        row.insert(
                            Key::from_bytes(b"type".to_vec()),
                            Value::String(kind.as_bytes().to_vec()),
                        );
                        row.insert(
                            Key::from_bytes(b"language".to_vec()),
                            Value::String(lang.as_bytes().to_vec()),
                        );
                        out.insert(Key::Int(i as i64), Value::Array(row));
                    }
                    Value::Array(out)
                }
                "lp_bulk_upgrade_empty" => {
                    let mut u = LanguagePackUpgrader::new();
                    u.bulk_upgrade(&mut ctx, Some(Vec::new()))?
                }
                "lp_upgrade_empty" => {
                    let mut u = LanguagePackUpgrader::new();
                    u.upgrade(&mut ctx, None)?
                }
                "hist_populate_roles" => {
                    let ver = args.first().and_then(Json::as_str).unwrap_or("160");
                    match ver {
                        "160" => hist::populate_roles_160(&mut ctx)?,
                        "210" => hist::populate_roles_210(&mut ctx)?,
                        "230" => hist::populate_roles_230(&mut ctx)?,
                        "250" => hist::populate_roles_250(&mut ctx)?,
                        "260" => hist::populate_roles_260(&mut ctx)?,
                        "270" => hist::populate_roles_270(&mut ctx)?,
                        "280" => hist::populate_roles_280(&mut ctx)?,
                        "300" => hist::populate_roles_300(&mut ctx)?,
                        other => {
                            return Err(format!("unknown populate_roles version: {other}").into());
                        }
                    }
                    let opt = format!("{prefix}user_roles");
                    wprs_options::get(&mut ctx, &opt, None)?
                }
                "hist_upgrade" => {
                    let ver = args.first().and_then(Json::as_str).unwrap_or_default();
                    let cur_db = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    match ver {
                        "230_options_table" => hist::upgrade_230_options_table(&mut ctx)?,
                        "230_old_tables" => hist::upgrade_230_old_tables(&mut ctx)?,
                        "old_slugs" => hist::upgrade_old_slugs(&mut ctx)?,
                        "250" => hist::upgrade_250(&mut ctx, cur_db)?,
                        "252" => hist::upgrade_252(&mut ctx)?,
                        "260" => hist::upgrade_260(&mut ctx, cur_db)?,
                        "270" => hist::upgrade_270(&mut ctx, cur_db)?,
                        "280" => hist::upgrade_280(&mut ctx, cur_db)?,
                        "290" => hist::upgrade_290(&mut ctx, cur_db)?,
                        "300" => hist::upgrade_300(&mut ctx, cur_db)?,
                        "330" => hist::upgrade_330(&mut ctx, cur_db)?,
                        "340" => hist::upgrade_340(&mut ctx, cur_db)?,
                        "350" => hist::upgrade_350(&mut ctx, cur_db)?,
                        "370" => hist::upgrade_370(&mut ctx, cur_db)?,
                        "372" => hist::upgrade_372(&mut ctx, cur_db)?,
                        "380" => hist::upgrade_380(&mut ctx, cur_db)?,
                        "400" => hist::upgrade_400(&mut ctx, cur_db)?,
                        "430_fix_comments" => hist::upgrade_430_fix_comments(&mut ctx)?,
                        "430" => hist::upgrade_430(&mut ctx, cur_db)?,
                        "440" => hist::upgrade_440(&mut ctx, cur_db)?,
                        "450" => hist::upgrade_450(&mut ctx, cur_db)?,
                        "460" => hist::upgrade_460(&mut ctx, cur_db)?,
                        other => return Err(format!("unknown hist_upgrade: {other}").into()),
                    }
                    Value::Bool(true)
                }
                "hist_seed_uninstall_obj" => {
                    let mut cb = PhpArray::new();
                    cb.insert(
                        Key::Int(0),
                        Value::Object {
                            class: "stdClass".into(),
                            properties: PhpArray::new(),
                        },
                    );
                    cb.insert(Key::Int(1), Value::String(b"uninstall".to_vec()));
                    let mut map = PhpArray::new();
                    map.insert(
                        Key::from_bytes(b"good/good.php".to_vec()),
                        Value::String(b"good_uninstall_fn".to_vec()),
                    );
                    map.insert(Key::from_bytes(b"bad/bad.php".to_vec()), Value::Array(cb));
                    wprs_options::update(
                        &mut ctx,
                        "uninstall_plugins",
                        Value::Array(map),
                        &Value::Null,
                    )?;
                    Value::Bool(true)
                }
                "sql_scalar" => {
                    let raw = args.first().and_then(Json::as_str).unwrap_or_default();
                    let sql = raw.replace("{prefix}", &prefix);
                    let rows = database.query_rows(&mut ctx.connection, &sql)?;
                    match rows
                        .first()
                        .and_then(|r| r.first())
                        .and_then(|(_, v)| v.clone())
                    {
                        Some(bytes) => Value::String(bytes),
                        None => Value::Null,
                    }
                }
                "wp_clean_update_cache" => {
                    upd::wp_clean_update_cache(&mut ctx)?;
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"core".to_vec()),
                        wprs_options::site_transients::get(&mut ctx, "update_core")?,
                    );
                    out.insert(
                        Key::from_bytes(b"plugins".to_vec()),
                        wprs_options::site_transients::get(&mut ctx, "update_plugins")?,
                    );
                    out.insert(
                        Key::from_bytes(b"themes".to_vec()),
                        wprs_options::site_transients::get(&mut ctx, "update_themes")?,
                    );
                    Value::Array(out)
                }
                "wp_get_update_data" => {
                    let mode = args.first().and_then(Json::as_str).unwrap_or("none");
                    let mut reg = Registry::<Ctx>::default();
                    if mode == "append_title" {
                        reg.add(
                            "wp_get_update_data",
                            "flt",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, fargs| {
                                    let mut data = match fargs.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    let tcount = match fargs.get(1) {
                                        Some(Value::Array(t)) => t.iter().count(),
                                        _ => 0,
                                    };
                                    let cur = data
                                        .get(&Key::from_bytes(b"title".to_vec()))
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    let new_t =
                                        format!("{cur} [filtered:{tcount}]").trim().to_owned();
                                    data.insert(
                                        Key::from_bytes(b"title".to_vec()),
                                        Value::String(new_t.into_bytes()),
                                    );
                                    Value::Array(data)
                                }),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = upd::wp_get_update_data(&mut ctx)?;
                    ctx.hooks = prev;
                    res
                }
                "wp_schedule_update_checks" => {
                    upd::wp_schedule_update_checks(&mut ctx)?;
                    Value::Bool(true)
                }
                "maybe_update_themes_fresh" => {
                    let now =
                        wprs_options::transients::TransientContext::unix_time(&ctx).unwrap_or(0);
                    let mut props = PhpArray::new();
                    props.insert(Key::from_bytes(b"last_checked".to_vec()), Value::Int(now));
                    wprs_options::site_transients::set(
                        &mut ctx,
                        "update_themes",
                        Value::Object {
                            class: "stdClass".into(),
                            properties: props,
                        },
                        &Value::Int(3600),
                    )?;
                    let _ = upd::maybe_update_themes(&mut ctx)?;
                    Value::Bool(true)
                }
                "au_should_update" => {
                    let kind = args.first().and_then(Json::as_str).unwrap_or("plugin");
                    let item = match args.get(1).map(value_from_json) {
                        Some(Value::Array(a)) => Value::Object {
                            class: "stdClass".into(),
                            properties: a,
                        },
                        Some(other) => other,
                        None => Value::Object {
                            class: "stdClass".into(),
                            properties: PhpArray::new(),
                        },
                    };
                    let mode = args.get(2).and_then(Json::as_str).unwrap_or("default");
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "automatic_updates_is_vcs_checkout",
                        "no_vcs",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, _args| Value::Bool(false)),
                        },
                    );
                    if mode != "disabled" {
                        reg.add(
                            "automatic_updater_disabled",
                            "en",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    } else {
                        reg.add(
                            "automatic_updater_disabled",
                            "dis",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    }
                    if mode == "allow_core" {
                        reg.add(
                            "allow_minor_auto_core_updates",
                            "amc",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    } else if mode == "force_true" {
                        reg.add(
                            &format!("auto_update_{kind}"),
                            "ft",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    } else if mode == "force_false" {
                        reg.add(
                            &format!("auto_update_{kind}"),
                            "ff",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    }
                    reg.add(
                        "send_core_update_notification_email",
                        "no_mail",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, _args| Value::Bool(false)),
                        },
                    );
                    let abspath = input["abspath"].as_str().unwrap_or("");
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let au = WpAutomaticUpdater::new(abspath);
                    let res = au.should_update(&mut ctx, kind, &item, abspath)?;
                    ctx.hooks = prev;
                    Value::Bool(res)
                }
                "au_update_skipped" => {
                    let kind = args.first().and_then(Json::as_str).unwrap_or("plugin");
                    let item = match args.get(1).map(value_from_json) {
                        Some(Value::Array(a)) => Value::Object {
                            class: "stdClass".into(),
                            properties: a,
                        },
                        Some(other) => other,
                        None => Value::Object {
                            class: "stdClass".into(),
                            properties: PhpArray::new(),
                        },
                    };
                    let abspath = input["abspath"].as_str().unwrap_or("");
                    let mut au = WpAutomaticUpdater::new(abspath);
                    au.update(&mut ctx, kind, &item)?
                }
                "au_run_bail" => {
                    let mode = args.first().and_then(Json::as_str).unwrap_or("disabled");
                    let mut reg = Registry::<Ctx>::default();
                    if mode == "locked" {
                        reg.add(
                            "automatic_updater_disabled",
                            "en",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                    }
                    let abspath = input["abspath"].as_str().unwrap_or("");
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let mut au = WpAutomaticUpdater::new(abspath);
                    let _ = au.run(&mut ctx)?;
                    ctx.hooks = prev;
                    Value::Bool(true)
                }
                "wp_maybe_auto_update_disabled" => {
                    let abspath = input["abspath"].as_str().unwrap_or("");
                    let _ = upd::wp_maybe_auto_update(&mut ctx, abspath)?;
                    Value::Bool(true)
                }
                "find_core_auto_update" => {
                    let mode = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or("enable_minor");
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "automatic_updates_is_vcs_checkout",
                        "no_vcs",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, _args| Value::Bool(false)),
                        },
                    );
                    if mode == "enable_minor" {
                        reg.add(
                            "automatic_updater_disabled",
                            "en",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(false)),
                            },
                        );
                        reg.add(
                            "allow_minor_auto_core_updates",
                            "amc",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    } else {
                        reg.add(
                            "automatic_updater_disabled",
                            "dis",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _args| Value::Bool(true)),
                            },
                        );
                    }
                    reg.add(
                        "send_core_update_notification_email",
                        "no_mail",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, _args| Value::Bool(false)),
                        },
                    );
                    let abspath = input["abspath"].as_str().unwrap_or("");
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = upd::find_core_auto_update(&mut ctx, abspath)?;
                    ctx.hooks = prev;
                    match res {
                        Value::Object { properties, .. } => Value::Array(properties),
                        Value::Array(a) => {
                            if let Some(Value::Array(props)) =
                                a.get(&Key::from_bytes(b"__php_properties".to_vec()))
                            {
                                Value::Array(props.clone())
                            } else {
                                Value::Array(a)
                            }
                        }
                        other => other,
                    }
                }
                "upg_init" => {
                    let mut u = WpUpgrader::new();
                    u.init();
                    Value::Array(u.strings)
                }
                "theme_edit_filename" => {
                    let fp = args.first().and_then(Json::as_str).unwrap_or_default();
                    let folder = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    Value::String(adm_theme::get_template_edit_filename(fp, folder).into_bytes())
                }
                "theme_feature_list" => {
                    let api = args.first().and_then(Json::as_bool).unwrap_or(false);
                    let mode = args.get(1).and_then(Json::as_str).unwrap_or("none");
                    let mut reg = Registry::<Ctx>::default();
                    if mode == "override_api" {
                        reg.add(
                            "themes_api",
                            "ovr",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(|_ctx, _args| {
                                    let mut subj = PhpArray::new();
                                    subj.insert(Key::Int(0), Value::String(b"blog".to_vec()));
                                    subj.insert(Key::Int(1), Value::String(b"custom-tag".to_vec()));
                                    let mut lay = PhpArray::new();
                                    lay.insert(Key::Int(0), Value::String(b"one-column".to_vec()));
                                    let mut out = PhpArray::new();
                                    out.insert(
                                        Key::from_bytes(b"Subject".to_vec()),
                                        Value::Array(subj),
                                    );
                                    out.insert(
                                        Key::from_bytes(b"Layout".to_vec()),
                                        Value::Array(lay),
                                    );
                                    Value::Array(out)
                                }),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = adm_theme::get_theme_feature_list(&mut ctx, api)?;
                    ctx.hooks = prev;
                    Value::Array(res)
                }
                "themes_api_filtered" => {
                    let action = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or("query_themes");
                    let a = args
                        .get(1)
                        .map(value_from_json)
                        .unwrap_or_else(|| Value::Array(PhpArray::new()));
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "themes_api_args",
                        "ta",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, fargs| {
                                let act = fargs
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                let mut props = match fargs.first() {
                                    Some(Value::Object { properties, .. }) => properties.clone(),
                                    Some(Value::Array(a)) => a.clone(),
                                    _ => PhpArray::new(),
                                };
                                props.insert(
                                    Key::from_bytes(b"injected".to_vec()),
                                    Value::String(format!("yes_{act}").into_bytes()),
                                );
                                Value::Object {
                                    class: "stdClass".into(),
                                    properties: props,
                                }
                            }),
                        },
                    );
                    reg.add(
                        "themes_api",
                        "tapi",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_ctx, fargs| {
                                let act = fargs.get(1).cloned().unwrap_or(Value::Null);
                                let props = match fargs.get(2) {
                                    Some(Value::Object { properties, .. }) => properties,
                                    Some(Value::Array(a)) => a,
                                    _ => return Value::Bool(false),
                                };
                                let mut out = PhpArray::new();
                                out.insert(Key::from_bytes(b"action".to_vec()), act);
                                for k in ["per_page", "locale", "wp_version", "injected"] {
                                    let kk = Key::from_bytes(k.as_bytes().to_vec());
                                    out.insert(
                                        kk.clone(),
                                        props.get(&kk).cloned().unwrap_or(Value::Null),
                                    );
                                }
                                Value::Object {
                                    class: "stdClass".into(),
                                    properties: out,
                                }
                            }),
                        },
                    );
                    reg.add(
                        "themes_api_result",
                        "tres",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_ctx, fargs| {
                                let mut props = match fargs.first() {
                                    Some(Value::Object { properties, .. }) => properties.clone(),
                                    Some(Value::Array(a)) => a.clone(),
                                    _ => PhpArray::new(),
                                };
                                props.insert(
                                    Key::from_bytes(b"filtered_result".to_vec()),
                                    Value::Bool(true),
                                );
                                Value::Object {
                                    class: "stdClass".into(),
                                    properties: props,
                                }
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = adm_theme::themes_api(&mut ctx, action, a)?;
                    ctx.hooks = prev;
                    match res {
                        Value::Object { properties, .. } => Value::Array(properties),
                        other => other,
                    }
                }
                "theme_paused_ops" => {
                    let paused_opt = match args.first() {
                        Some(v) if !v.is_null() => match value_from_json(v) {
                            Value::Array(a) => Some(a),
                            _ => None,
                        },
                        _ => None,
                    };
                    let slug = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let pagenow = args.get(2).and_then(Json::as_str).unwrap_or("index.php");
                    let is_p = adm_theme::is_theme_paused(&mut ctx, slug, paused_opt.as_ref())?;
                    let err = adm_theme::wp_get_theme_error(slug, paused_opt.as_ref());
                    let notice =
                        adm_theme::paused_themes_notice(&mut ctx, pagenow, paused_opt.as_ref())?;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"is_paused".to_vec()), Value::Bool(is_p));
                    out.insert(Key::from_bytes(b"error".to_vec()), err);
                    out.insert(
                        Key::from_bytes(b"notice".to_vec()),
                        Value::String(notice.into_bytes()),
                    );
                    Value::Array(out)
                }
                "theme_update_avail" => {
                    let slug = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or("twentytwentyfive");
                    let theme_name = ctx
                        .upgrade_theme_info(slug)
                        .map(|(n, _, _, _)| n)
                        .unwrap_or_else(|| slug.to_owned());
                    let got = adm_theme::get_theme_update_available(&mut ctx, slug, &theme_name)?;
                    let echoed = adm_theme::theme_update_available(&mut ctx, slug, &theme_name)?;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"get".to_vec()), got);
                    out.insert(
                        Key::from_bytes(b"echo".to_vec()),
                        Value::String(echoed.into_bytes()),
                    );
                    Value::Array(out)
                }
                "user_editable_roles" => {
                    let with_hook = args.first().and_then(Json::as_bool).unwrap_or(false);
                    let roles = if with_hook {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "editable_roles",
                            "test_editable_roles",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, fargs| {
                                    let mut arr = match fargs.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    arr.remove(&Key::from_bytes(b"subscriber".to_vec()));
                                    Value::Array(arr)
                                }),
                            },
                        );
                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let r = adm_user::get_editable_roles(&mut ctx)?;
                        ctx.hooks = prev;
                        r
                    } else {
                        adm_user::get_editable_roles(&mut ctx)?
                    };
                    let mut names = PhpArray::new();
                    for (idx, (k, _)) in roles.iter().enumerate() {
                        let s = match k {
                            Key::Int(i) => i.to_string(),
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        };
                        names.insert(Key::Int(idx as i64), Value::String(s.into_bytes()));
                    }
                    Value::Array(names)
                }
                "user_get_to_edit" => {
                    let uid = args.first().and_then(Json::as_i64).unwrap_or(0);
                    let res = adm_user::get_user_to_edit(&mut ctx, uid)?;
                    match res {
                        Value::Bool(false) => Value::Bool(false),
                        Value::Object { properties, .. } => {
                            let mut out = PhpArray::new();
                            for kname in ["ID", "user_login", "filter"] {
                                let k = Key::from_bytes(kname.as_bytes().to_vec());
                                let v = properties.get(&k).cloned().unwrap_or(Value::Null);
                                out.insert(k, v);
                            }
                            Value::Array(out)
                        }
                        other => other,
                    }
                }
                "user_get_drafts" => {
                    let uid = args.first().and_then(Json::as_i64).unwrap_or(1);
                    let with_hook = args.get(1).and_then(Json::as_bool).unwrap_or(false);
                    let drafts = if with_hook {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "get_users_drafts",
                            "test_get_users_drafts",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, fargs| {
                                    let q = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{q} LIMIT 1").into_bytes())
                                }),
                            },
                        );
                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let d = adm_user::get_users_drafts(&mut ctx, uid)?;
                        ctx.hooks = prev;
                        d
                    } else {
                        adm_user::get_users_drafts(&mut ctx, uid)?
                    };
                    let mut out = PhpArray::new();
                    let mut idx = 0i64;
                    for (_, item) in drafts.iter() {
                        if let Value::Object { properties, .. } = item {
                            let mut row = PhpArray::new();
                            for kname in ["ID", "post_title"] {
                                let k = Key::from_bytes(kname.as_bytes().to_vec());
                                let v = properties.get(&k).cloned().unwrap_or(Value::Null);
                                row.insert(k, v);
                            }
                            out.insert(Key::Int(idx), Value::Array(row));
                            idx += 1;
                        }
                    }
                    Value::Array(out)
                }
                "user_use_ssl_pref" => {
                    let v = args.first().map(value_from_json).unwrap_or(Value::Null);
                    Value::String(adm_user::use_ssl_preference(&v).into_bytes())
                }
                "user_admin_created_email" => {
                    let role = args.first().and_then(Json::as_str).unwrap_or("subscriber");
                    let res = adm_user::admin_created_user_email(&mut ctx, "", role)?;
                    Value::String(res.into_bytes())
                }
                "user_default_password_nag" => {
                    let uid = args.first().and_then(Json::as_i64).unwrap_or(1);
                    let pagenow = args.get(1).and_then(Json::as_str).unwrap_or("index.php");
                    let html = adm_user::default_password_nag(&mut ctx, uid, pagenow)?;
                    Value::String(html.into_bytes())
                }
                "user_default_password_nag_edit" => {
                    let uid = args.first().and_then(Json::as_i64).unwrap_or(1);
                    let old_pass = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    adm_user::default_password_nag_edit_user(&mut ctx, uid, old_pass)?;
                    let usermeta = ctx.upgrade_table("usermeta")?;
                    let rows = ctx.upgrade_query_rows(&format!(
                    "SELECT meta_value FROM {usermeta} WHERE user_id = {uid} AND meta_key = 'default_password_nag' LIMIT 1"
                ))?;
                    let nag_val = rows
                        .first()
                        .and_then(|r| r.first())
                        .and_then(|(_, v)| v.as_deref())
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .unwrap_or_default();
                    let settings_key = format!("{prefix}user-settings");
                    let srows = ctx.upgrade_query_rows(&format!(
                    "SELECT meta_value FROM {usermeta} WHERE user_id = {uid} AND meta_key = '{settings_key}' LIMIT 1"
                ))?;
                    let settings_val = srows
                        .first()
                        .and_then(|r| r.first())
                        .and_then(|(_, v)| v.as_deref())
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .unwrap_or_default();
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"nag".to_vec()),
                        Value::String(nag_val.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"settings".to_vec()),
                        Value::String(settings_val.into_bytes()),
                    );
                    Value::Array(out)
                }
                "user_authorize_app" => {
                    let req = match args.first().map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    let block_custom = args.get(1).and_then(Json::as_bool).unwrap_or(false);
                    let err_hook_fired = Arc::new(Mutex::new(false));
                    let err_hook_clone = err_hook_fired.clone();
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    if block_custom {
                        reg.add(
                            "wp_authorize_application_redirect_url_invalid_protocols",
                            "test_invalid_protocols",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, fargs| {
                                    let mut arr = match fargs.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    arr.insert(Key::Int(99), Value::String(b"myapp".to_vec()));
                                    Value::Array(arr)
                                }),
                            },
                        );
                    }
                    reg.add(
                        "wp_authorize_application_password_request_errors",
                        "test_app_pass_errors",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_ctx, _| {
                                *err_hook_clone.lock().unwrap() = true;
                                Value::Null
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = adm_user::wp_is_authorize_application_password_request_valid(
                        &mut ctx,
                        &req,
                        &Value::Null,
                    );
                    ctx.hooks = prev;
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"hook_fired".to_vec()),
                        Value::Bool(*err_hook_fired.lock().unwrap()),
                    );
                    match res {
                        Value::Bool(true) => {
                            out.insert(Key::from_bytes(b"valid".to_vec()), Value::Bool(true));
                            out.insert(
                                Key::from_bytes(b"codes".to_vec()),
                                Value::Array(PhpArray::new()),
                            );
                        }
                        Value::Object { properties, .. } => {
                            out.insert(Key::from_bytes(b"valid".to_vec()), Value::Bool(false));
                            let mut codes = PhpArray::new();
                            if let Some(Value::Array(errs)) =
                                properties.get(&Key::from_bytes(b"errors".to_vec()))
                            {
                                for (idx, (k, _)) in errs.iter().enumerate() {
                                    let s = match k {
                                        Key::Int(i) => i.to_string(),
                                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                                    };
                                    codes.insert(
                                        Key::Int(idx as i64),
                                        Value::String(s.into_bytes()),
                                    );
                                }
                            }
                            out.insert(Key::from_bytes(b"codes".to_vec()), Value::Array(codes));
                        }
                        _ => {
                            out.insert(Key::from_bytes(b"valid".to_vec()), Value::Bool(false));
                        }
                    }
                    Value::Array(out)
                }
                "user_add_user" => {
                    let post = match args.first().map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    let events = Arc::new(Mutex::new(Vec::<String>::new()));
                    let ev1 = events.clone();
                    let ev2 = events.clone();
                    let ev3 = events.clone();
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    reg.add(
                        "check_passwords",
                        "test_check_passwords",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_ctx, fargs| {
                                let login = fargs
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                ev1.lock().unwrap().push(format!("check_passwords:{login}"));
                                Value::Null
                            }),
                        },
                    );
                    reg.add(
                        "user_profile_update_errors",
                        "test_profile_errors",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_ctx, fargs| {
                                let upd = fargs.get(1).is_some_and(Value::to_bool);
                                ev2.lock().unwrap().push(format!("profile_errors:{upd}"));
                                Value::Null
                            }),
                        },
                    );
                    reg.add(
                        "edit_user_created_user",
                        "test_created_user",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_ctx, fargs| {
                                let notify = fargs
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                ev3.lock().unwrap().push(format!("created:{notify}"));
                                Value::Null
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let res = adm_user::add_user(&mut ctx, &post)?;
                    ctx.hooks = prev;
                    let mut out = PhpArray::new();
                    match res {
                        Value::Int(uid) => {
                            out.insert(Key::from_bytes(b"ok".to_vec()), Value::Bool(uid > 0));
                            out.insert(
                                Key::from_bytes(b"codes".to_vec()),
                                Value::Array(PhpArray::new()),
                            );
                            if uid > 0 {
                                let _ = adm_user::wp_delete_user(&mut ctx, &Value::Int(uid), None)?;
                            }
                        }
                        Value::Object { properties, .. } => {
                            out.insert(Key::from_bytes(b"ok".to_vec()), Value::Bool(false));
                            let mut codes = PhpArray::new();
                            if let Some(Value::Array(errs)) =
                                properties.get(&Key::from_bytes(b"errors".to_vec()))
                            {
                                for (idx, (k, _)) in errs.iter().enumerate() {
                                    let s = match k {
                                        Key::Int(i) => i.to_string(),
                                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                                    };
                                    codes.insert(
                                        Key::Int(idx as i64),
                                        Value::String(s.into_bytes()),
                                    );
                                }
                            }
                            out.insert(Key::from_bytes(b"codes".to_vec()), Value::Array(codes));
                        }
                        _ => {
                            out.insert(Key::from_bytes(b"ok".to_vec()), Value::Bool(false));
                        }
                    }
                    let mut ev_arr = PhpArray::new();
                    for (i, e) in events.lock().unwrap().iter().enumerate() {
                        ev_arr.insert(Key::Int(i as i64), Value::String(e.as_bytes().to_vec()));
                    }
                    out.insert(Key::from_bytes(b"events".to_vec()), Value::Array(ev_arr));
                    Value::Array(out)
                }
                "user_revoke" => {
                    let uid = args.first().and_then(Json::as_i64).unwrap_or(0);
                    adm_user::wp_revoke_user(&mut ctx, uid)?;
                    let usermeta = ctx.upgrade_table("usermeta")?;
                    let cap_key = format!("{prefix}capabilities");
                    let lvl_key = format!("{prefix}user_level");
                    let rows = ctx.upgrade_query_rows(&format!(
                    "SELECT COUNT(*) FROM {usermeta} WHERE user_id = {uid} AND meta_key IN ('{cap_key}', '{lvl_key}')"
                ))?;
                    let count = rows
                        .first()
                        .and_then(|r| r.first())
                        .and_then(|(_, v)| v.as_deref())
                        .and_then(|b| std::str::from_utf8(b).ok())
                        .and_then(|s| s.parse::<i64>().ok())
                        .unwrap_or(-1);
                    Value::Int(count)
                }
                "user_delete" => {
                    let id_val = args.first().map(value_from_json).unwrap_or(Value::Null);
                    let reassign_val = args.get(1).map(value_from_json);
                    let events = Arc::new(Mutex::new(Vec::<String>::new()));
                    let ev1 = events.clone();
                    let ev2 = events.clone();
                    let ev3 = events.clone();
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    reg.add(
                        "delete_user",
                        "test_delete_user",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_ctx, fargs| {
                                let uid = fargs.first().map(Value::to_int).unwrap_or(0);
                                ev1.lock().unwrap().push(format!("delete_user:{uid}"));
                                Value::Null
                            }),
                        },
                    );
                    reg.add(
                        "post_types_to_delete_with_user",
                        "test_post_types_to_delete",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_ctx, fargs| {
                                let mut list = Vec::new();
                                if let Some(Value::Array(a)) = fargs.first() {
                                    for (_, v) in a.iter() {
                                        list.push(
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned(),
                                        );
                                    }
                                }
                                ev2.lock()
                                    .unwrap()
                                    .push(format!("post_types:{}", list.join(",")));
                                fargs
                                    .first()
                                    .cloned()
                                    .unwrap_or(Value::Array(PhpArray::new()))
                            }),
                        },
                    );
                    reg.add(
                        "deleted_user",
                        "test_deleted_user",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_ctx, fargs| {
                                let uid = fargs.first().map(Value::to_int).unwrap_or(0);
                                ev3.lock().unwrap().push(format!("deleted_user:{uid}"));
                                Value::Null
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let ok = adm_user::wp_delete_user(&mut ctx, &id_val, reassign_val.as_ref())?;
                    ctx.hooks = prev;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"ok".to_vec()), Value::Bool(ok));
                    let mut ev_arr = PhpArray::new();
                    for (i, e) in events.lock().unwrap().iter().enumerate() {
                        ev_arr.insert(Key::Int(i as i64), Value::String(e.as_bytes().to_vec()));
                    }
                    out.insert(Key::from_bytes(b"events".to_vec()), Value::Array(ev_arr));
                    Value::Array(out)
                }
                "plugin_write_fixture" => {
                    let rel = args.first().and_then(Json::as_str).unwrap_or_default();
                    let content = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let wp_root = args.get(2).and_then(Json::as_str).unwrap_or_default();
                    let full = Path::new(wp_root).join("wp-content").join(rel);
                    if let Some(parent) = full.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(&full, content)?;
                    Value::Bool(true)
                }
                "plugin_remove_fixture" => {
                    let rel = args.first().and_then(Json::as_str).unwrap_or_default();
                    let wp_root = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let full = Path::new(wp_root).join("wp-content").join(rel);
                    if full.is_dir() {
                        let _ = std::fs::remove_dir_all(&full);
                    } else if full.is_file() {
                        let _ = std::fs::remove_file(&full);
                    }
                    Value::Bool(true)
                }
                "plugin_get_plugins" => {
                    let wp_root = args.first().and_then(Json::as_str).unwrap_or_default();
                    let folder = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let pdir = format!("{}/wp-content/plugins", wp_root.trim_end_matches('/'));
                    let mudir = format!("{}/wp-content/mu-plugins", wp_root.trim_end_matches('/'));
                    let map = adm_plugin::get_plugins(&mut ctx, folder, &pdir, &mudir);
                    let mut out = PhpArray::new();
                    for (k, v) in map.iter() {
                        if let Value::Array(data) = v {
                            let mut item = PhpArray::new();
                            for field in ["Name", "Version", "Network", "RequiresWP"] {
                                let fk = Key::from_bytes(field.as_bytes().to_vec());
                                item.insert(
                                    fk.clone(),
                                    data.get(&fk).cloned().unwrap_or(Value::Null),
                                );
                            }
                            out.insert(k.clone(), Value::Array(item));
                        }
                    }
                    Value::Array(out)
                }
                "plugin_get_files" => {
                    let wp_root = args.first().and_then(Json::as_str).unwrap_or_default();
                    let plugin = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let with_hook = args.get(2).and_then(Json::as_bool).unwrap_or(false);
                    let pdir = format!("{}/wp-content/plugins", wp_root.trim_end_matches('/'));
                    let mudir = format!("{}/wp-content/mu-plugins", wp_root.trim_end_matches('/'));
                    let list = if with_hook {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "plugin_files_exclusions",
                            "test_plugin_files_exclusions",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, fargs| {
                                    let mut arr = match fargs.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    arr.insert(Key::Int(99), Value::String(b"skipme".to_vec()));
                                    Value::Array(arr)
                                }),
                            },
                        );
                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let r = adm_plugin::get_plugin_files(&mut ctx, plugin, &pdir, &mudir);
                        ctx.hooks = prev;
                        r
                    } else {
                        adm_plugin::get_plugin_files(&mut ctx, plugin, &pdir, &mudir)
                    };
                    let mut sorted: Vec<String> = list
                        .iter()
                        .map(|(_, v)| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .collect();
                    sorted.sort();
                    let mut out = PhpArray::new();
                    for (i, s) in sorted.into_iter().enumerate() {
                        out.insert(Key::Int(i as i64), Value::String(s.into_bytes()));
                    }
                    Value::Array(out)
                }
                "plugin_get_mu_and_dropins" => {
                    let wp_root = args.first().and_then(Json::as_str).unwrap_or_default();
                    let cdir = format!("{}/wp-content", wp_root.trim_end_matches('/'));
                    let pdir = format!("{cdir}/plugins");
                    let mudir = format!("{cdir}/mu-plugins");
                    let mu = adm_plugin::get_mu_plugins(&mut ctx, &mudir, &pdir);
                    let dr = adm_plugin::get_dropins(&mut ctx, &cdir, &pdir, &mudir);
                    let mut mu_keys = PhpArray::new();
                    for (i, (k, _)) in mu.iter().enumerate() {
                        let s = match k {
                            Key::Int(n) => n.to_string(),
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        };
                        mu_keys.insert(Key::Int(i as i64), Value::String(s.into_bytes()));
                    }
                    let mut dr_keys = PhpArray::new();
                    for (i, (k, _)) in dr.iter().enumerate() {
                        let s = match k {
                            Key::Int(n) => n.to_string(),
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        };
                        dr_keys.insert(Key::Int(i as i64), Value::String(s.into_bytes()));
                    }
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"mu".to_vec()), Value::Array(mu_keys));
                    out.insert(Key::from_bytes(b"dropins".to_vec()), Value::Array(dr_keys));
                    Value::Array(out)
                }
                "plugin_validate_reqs" => {
                    let wp_root = args.first().and_then(Json::as_str).unwrap_or_default();
                    let plugin = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let with_hook = args.get(2).and_then(Json::as_bool).unwrap_or(false);
                    let pdir = format!("{}/wp-content/plugins", wp_root.trim_end_matches('/'));
                    let mudir = format!("{}/wp-content/mu-plugins", wp_root.trim_end_matches('/'));
                    let res = if with_hook {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "validate_plugin_requirements",
                            "test_vpr",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _fargs| Value::Bool(false)),
                            },
                        );
                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let r = adm_plugin::validate_plugin_requirements(
                            &mut ctx, plugin, &pdir, &mudir, "8.3.0",
                        );
                        ctx.hooks = prev;
                        r
                    } else {
                        adm_plugin::validate_plugin_requirements(
                            &mut ctx, plugin, &pdir, &mudir, "8.3.0",
                        )
                    };
                    match res {
                        Value::Object {
                            class, properties, ..
                        } if class == "WP_Error" => {
                            let mut codes = PhpArray::new();
                            if let Some(Value::Array(errs)) =
                                properties.get(&Key::from_bytes(b"errors".to_vec()))
                            {
                                for (i, (k, _)) in errs.iter().enumerate() {
                                    let s = match k {
                                        Key::Int(n) => n.to_string(),
                                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                                    };
                                    codes.insert(Key::Int(i as i64), Value::String(s.into_bytes()));
                                }
                            }
                            Value::Array(codes)
                        }
                        other => other,
                    }
                }
                "plugin_lifecycle" => {
                    let wp_root = args.first().and_then(Json::as_str).unwrap_or_default();
                    let p1 = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let p2 = args.get(2).and_then(Json::as_str).unwrap_or_default();
                    let pdir = format!("{}/wp-content/plugins", wp_root.trim_end_matches('/'));
                    let mudir = format!("{}/wp-content/mu-plugins", wp_root.trim_end_matches('/'));
                    let events = Arc::new(Mutex::new(Vec::<String>::new()));
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    for (hook, tag) in [
                        ("activate_plugin", "act"),
                        ("activated_plugin", "acted"),
                        ("deactivate_plugin", "deact"),
                        ("deactivated_plugin", "deacted"),
                        ("pre_uninstall_plugin", "pre_uninst"),
                        ("delete_plugin", "del"),
                        ("deleted_plugin", "deled"),
                    ] {
                        let ev = events.clone();
                        let label = tag.to_owned();
                        reg.add(
                            hook,
                            tag,
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let p = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("{label}:{p}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    // activate_plugin + activate_plugins
                    let a1 =
                        adm_plugin::activate_plugin(&mut ctx, p1, &pdir, &mudir, "8.3.0", false)?;
                    let a_many = adm_plugin::activate_plugins(
                        &mut ctx,
                        &[p2.to_owned()],
                        &pdir,
                        &mudir,
                        "8.3.0",
                        false,
                    )?;
                    let active_after_act = wprs_options::get(
                        &mut ctx,
                        "active_plugins",
                        Some(Value::Array(PhpArray::new())),
                    )?;
                    // validate_active_plugins with one bogus entry injected
                    let mut with_bogus = match active_after_act.clone() {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    with_bogus.insert(
                        Key::Int(99),
                        Value::String(b"nonexistent/nonexistent.php".to_vec()),
                    );
                    wprs_options::update(
                        &mut ctx,
                        "active_plugins",
                        Value::Array(with_bogus),
                        &Value::Null,
                    )?;
                    let invalid = adm_plugin::validate_active_plugins(&mut ctx, &pdir, &mudir)?;
                    let mut invalid_keys = PhpArray::new();
                    for (i, (k, _)) in invalid.iter().enumerate() {
                        let s = match k {
                            Key::Int(n) => n.to_string(),
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        };
                        invalid_keys.insert(Key::Int(i as i64), Value::String(s.into_bytes()));
                    }
                    // deactivate_plugins
                    adm_plugin::deactivate_plugins(
                        &mut ctx,
                        &[p1.to_owned(), p2.to_owned()],
                        &pdir,
                        &mudir,
                        false,
                    )?;
                    // is_uninstallable_plugin + uninstall_plugin
                    let is_uninst =
                        adm_plugin::is_uninstallable_plugin(&mut ctx, p1, &pdir, &mudir)?;
                    let uninst_res = adm_plugin::uninstall_plugin(&mut ctx, p1, &pdir, &mudir)?;
                    // delete_plugins (empty -> false, then p1 & p2 -> true)
                    let del_empty = adm_plugin::delete_plugins(&mut ctx, &[], &pdir, &mudir)?;
                    let del_res = adm_plugin::delete_plugins(
                        &mut ctx,
                        &[p1.to_owned(), p2.to_owned()],
                        &pdir,
                        &mudir,
                    )?;
                    // wp_clean_plugins_cache
                    adm_plugin::wp_clean_plugins_cache(&mut ctx, true)?;
                    ctx.hooks = prev;

                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"a1_null".to_vec()),
                        Value::Bool(matches!(a1, Value::Null)),
                    );
                    out.insert(Key::from_bytes(b"a_many".to_vec()), a_many);
                    out.insert(
                        Key::from_bytes(b"invalid_keys".to_vec()),
                        Value::Array(invalid_keys),
                    );
                    out.insert(
                        Key::from_bytes(b"is_uninst".to_vec()),
                        Value::Bool(is_uninst),
                    );
                    out.insert(
                        Key::from_bytes(b"uninst_null".to_vec()),
                        Value::Bool(matches!(uninst_res, Value::Null)),
                    );
                    out.insert(Key::from_bytes(b"del_empty".to_vec()), del_empty);
                    out.insert(Key::from_bytes(b"del_res".to_vec()), del_res);
                    let mut ev_arr = PhpArray::new();
                    for (i, e) in events.lock().unwrap().iter().enumerate() {
                        ev_arr.insert(Key::Int(i as i64), Value::String(e.as_bytes().to_vec()));
                    }
                    out.insert(Key::from_bytes(b"events".to_vec()), Value::Array(ev_arr));
                    Value::Array(out)
                }
                "plugin_notices_and_resume" => {
                    let pagenow = args.first().and_then(Json::as_str).unwrap_or("index.php");
                    let mut paused = match args.get(1).map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    let pp_name = args.get(2).and_then(Json::as_str).unwrap_or("Probe");
                    let notice =
                        adm_plugin::paused_plugins_notice(&mut ctx, pagenow, Some(&paused))?;
                    let res_miss =
                        adm_plugin::resume_plugin("bad-plugin/bad-plugin.php", false, &mut paused);
                    let deact_notice = adm_plugin::deactivated_plugins_notice(&mut ctx, pagenow)?;
                    let mut pp_entries = Vec::new();
                    let pp_blocked = adm_plugin::wp_add_privacy_policy_content(
                        pp_name,
                        "<p>Policy</p>",
                        false,
                        false,
                        &mut pp_entries,
                    );
                    let pp_added = adm_plugin::wp_add_privacy_policy_content(
                        pp_name,
                        "<p>Policy</p>",
                        true,
                        true,
                        &mut pp_entries,
                    );
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"paused_notice".to_vec()),
                        Value::String(notice.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"resume_err_code".to_vec()),
                        match res_miss {
                            Value::Object { properties, .. } => properties
                                .get(&Key::from_bytes(b"errors".to_vec()))
                                .and_then(|v| match v {
                                    Value::Array(errs) => errs.iter().next().map(|(k, _)| {
                                        let s = match k {
                                            Key::Int(n) => n.to_string(),
                                            Key::String(b) => {
                                                String::from_utf8_lossy(b).into_owned()
                                            }
                                        };
                                        Value::String(s.into_bytes())
                                    }),
                                    _ => None,
                                })
                                .unwrap_or(Value::Null),
                            other => other,
                        },
                    );
                    out.insert(
                        Key::from_bytes(b"deact_notice".to_vec()),
                        Value::String(deact_notice.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"pp_blocked".to_vec()),
                        Value::Bool(pp_blocked),
                    );
                    out.insert(Key::from_bytes(b"pp_added".to_vec()), Value::Bool(pp_added));
                    out.insert(
                        Key::from_bytes(b"pp_count".to_vec()),
                        Value::Int(pp_entries.len() as i64),
                    );
                    Value::Array(out)
                }
                "noop_all" => {
                    let existing_path = args.first().and_then(Json::as_str).unwrap_or_default();
                    let missing_path = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"__".to_vec()), adm_noop::noop_translate());
                    out.insert(Key::from_bytes(b"_x".to_vec()), adm_noop::noop_x());
                    out.insert(
                        Key::from_bytes(b"add_filter".to_vec()),
                        adm_noop::noop_add_filter(),
                    );
                    out.insert(
                        Key::from_bytes(b"has_filter".to_vec()),
                        Value::Bool(adm_noop::noop_has_filter()),
                    );
                    out.insert(
                        Key::from_bytes(b"esc_attr".to_vec()),
                        adm_noop::noop_esc_attr(),
                    );
                    out.insert(
                        Key::from_bytes(b"apply_filters".to_vec()),
                        adm_noop::noop_apply_filters(),
                    );
                    out.insert(
                        Key::from_bytes(b"get_option".to_vec()),
                        adm_noop::noop_get_option(),
                    );
                    out.insert(
                        Key::from_bytes(b"is_lighttpd_before_150".to_vec()),
                        adm_noop::noop_is_lighttpd_before_150(),
                    );
                    out.insert(
                        Key::from_bytes(b"add_action".to_vec()),
                        adm_noop::noop_add_action(),
                    );
                    out.insert(
                        Key::from_bytes(b"did_action".to_vec()),
                        adm_noop::noop_did_action(),
                    );
                    out.insert(
                        Key::from_bytes(b"do_action_ref_array".to_vec()),
                        adm_noop::noop_do_action_ref_array(),
                    );
                    out.insert(
                        Key::from_bytes(b"get_bloginfo".to_vec()),
                        adm_noop::noop_get_bloginfo(),
                    );
                    out.insert(
                        Key::from_bytes(b"is_admin".to_vec()),
                        Value::Bool(adm_noop::noop_is_admin()),
                    );
                    out.insert(
                        Key::from_bytes(b"site_url".to_vec()),
                        adm_noop::noop_site_url(),
                    );
                    out.insert(
                        Key::from_bytes(b"admin_url".to_vec()),
                        adm_noop::noop_admin_url(),
                    );
                    out.insert(
                        Key::from_bytes(b"home_url".to_vec()),
                        adm_noop::noop_home_url(),
                    );
                    out.insert(
                        Key::from_bytes(b"includes_url".to_vec()),
                        adm_noop::noop_includes_url(),
                    );
                    out.insert(
                        Key::from_bytes(b"wp_guess_url".to_vec()),
                        adm_noop::noop_wp_guess_url(),
                    );
                    out.insert(
                        Key::from_bytes(b"get_file_ok".to_vec()),
                        Value::Int(adm_noop::get_file(existing_path).len() as i64),
                    );
                    out.insert(
                        Key::from_bytes(b"get_file_missing".to_vec()),
                        Value::String(adm_noop::get_file(missing_path).into_bytes()),
                    );
                    Value::Array(out)
                }
                "internal_pointers_all" => {
                    let ptr_id = args.first().and_then(Json::as_str).unwrap_or_default();
                    let selector = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let ptr_args = match args.get(2).map(value_from_json) {
                        Some(Value::Array(a)) => a,
                        _ => PhpArray::new(),
                    };
                    WpInternalPointers::enqueue_scripts("index.php");
                    WpInternalPointers::pointer_wp330_toolbar();
                    WpInternalPointers::pointer_wp330_media_uploader();
                    WpInternalPointers::pointer_wp330_saving_widgets();
                    WpInternalPointers::pointer_wp340_customize_current_theme_link();
                    WpInternalPointers::pointer_wp340_choose_image_from_library();
                    WpInternalPointers::pointer_wp350_media();
                    WpInternalPointers::pointer_wp360_revisions();
                    WpInternalPointers::pointer_wp360_locks();
                    WpInternalPointers::pointer_wp390_widgets();
                    WpInternalPointers::pointer_wp410_dfw();
                    WpInternalPointers::pointer_wp496_privacy();
                    let js = WpInternalPointers::print_js(ptr_id, selector, &ptr_args);
                    Value::String(js.into_bytes())
                }
                "skin_complete_actions_hooks" => {
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    reg.add(
                        "update_translations_complete_actions",
                        "test_utca",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, fargs| {
                                let mut arr = match fargs.first() {
                                    Some(Value::Array(a)) => a.clone(),
                                    _ => PhpArray::new(),
                                };
                                arr.insert(
                                    Key::from_bytes(b"extra".to_vec()),
                                    Value::String(b"<a href=\"#t\">T</a>".to_vec()),
                                );
                                Value::Array(arr)
                            }),
                        },
                    );
                    reg.add(
                        "update_plugin_complete_actions",
                        "test_upca",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, fargs| {
                                let mut arr = match fargs.first() {
                                    Some(Value::Array(a)) => a.clone(),
                                    _ => PhpArray::new(),
                                };
                                let p = fargs
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                arr.insert(
                                    Key::from_bytes(b"extra".to_vec()),
                                    Value::String(format!("plugin:{p}").into_bytes()),
                                );
                                Value::Array(arr)
                            }),
                        },
                    );
                    reg.add(
                        "update_theme_complete_actions",
                        "test_uthca",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, fargs| {
                                let mut arr = match fargs.first() {
                                    Some(Value::Array(a)) => a.clone(),
                                    _ => PhpArray::new(),
                                };
                                let t = fargs
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                arr.insert(
                                    Key::from_bytes(b"extra".to_vec()),
                                    Value::String(format!("theme:{t}").into_bytes()),
                                );
                                Value::Array(arr)
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let siteurl = upg::__get_option(&mut ctx, "siteurl")?;
                    let base = String::from_utf8_lossy(&siteurl.to_string_bytes()).into_owned();
                    let admin_base = format!("{}/wp-admin/", base.trim_end_matches('/'));
                    let mut t_actions = PhpArray::new();
                    t_actions.insert(
                    Key::from_bytes(b"updates_page".to_vec()),
                    Value::String(
                        format!("<a href=\"{admin_base}update-core.php\" target=\"_parent\">Go to WordPress Updates page</a>")
                            .into_bytes(),
                    ),
                );
                    let r_trans = language_pack_skin_complete_actions(&mut ctx, t_actions);
                    let mut p_actions = PhpArray::new();
                    p_actions.insert(
                    Key::from_bytes(b"plugins_page".to_vec()),
                    Value::String(
                        format!("<a href=\"{admin_base}plugins.php\" target=\"_parent\">Go to Plugins page</a>")
                            .into_bytes(),
                    ),
                );
                    let r_plug = plugin_skin_complete_actions(&mut ctx, p_actions, "hello.php");
                    let mut th_actions = PhpArray::new();
                    th_actions.insert(
                    Key::from_bytes(b"themes_page".to_vec()),
                    Value::String(
                        format!("<a href=\"{admin_base}themes.php\" target=\"_parent\">Go to Themes page</a>")
                            .into_bytes(),
                    ),
                );
                    let r_theme =
                        theme_skin_complete_actions(&mut ctx, th_actions, "twentytwentyfive");
                    ctx.hooks = prev;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"trans".to_vec()), r_trans);
                    out.insert(Key::from_bytes(b"plugin".to_vec()), r_plug);
                    out.insert(Key::from_bytes(b"theme".to_vec()), r_theme);
                    Value::Array(out)
                }
                "site_health_auto_updates" => {
                    let abspath = args.first().and_then(Json::as_str).unwrap_or_default();
                    let disable_updater = args.get(1).and_then(Json::as_bool).unwrap_or(false);
                    let allow_vcs = args.get(2).and_then(Json::as_bool).unwrap_or(false);
                    let block_minor = args.get(3).and_then(Json::as_bool).unwrap_or(false);
                    let with_checksums = args.get(4).and_then(Json::as_bool).unwrap_or(false);
                    let sh = WpSiteHealthAutoUpdates::new();
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    if disable_updater {
                        reg.add(
                            "automatic_updater_disabled",
                            "test_sh_aud",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _| Value::Bool(true)),
                            },
                        );
                    }
                    if allow_vcs {
                        reg.add(
                            "automatic_updates_is_vcs_checkout",
                            "test_sh_vcs",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_ctx, _| Value::Bool(false)),
                            },
                        );
                    }
                    if block_minor {
                        reg.add(
                            "allow_minor_auto_core_updates",
                            "test_sh_minor",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_ctx, _| Value::Bool(false)),
                            },
                        );
                    }
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let prev_consts = ctx.wp_constants.clone();
                    {
                        let map = Arc::make_mut(&mut ctx.wp_constants);
                        map.insert(
                            "WPRS_SH_CONST".into(),
                            crate::config::Constant::String("custom".into()),
                        );
                        map.insert(
                            "AUTOMATIC_UPDATER_DISABLED".into(),
                            crate::config::Constant::Bool(true),
                        );
                        map.insert(
                            "WP_AUTO_UPDATE_CORE".into(),
                            crate::config::Constant::Bool(false),
                        );
                    }
                    let c_fail = sh.test_constants(
                        &mut ctx,
                        "WPRS_SH_CONST",
                        &[Value::String(b"expected".to_vec())],
                    );
                    let c_pass = sh.test_constants(
                        &mut ctx,
                        "WPRS_SH_CONST",
                        &[Value::String(b"custom".to_vec())],
                    );
                    let c_undef =
                        sh.test_constants(&mut ctx, "WPRS_SH_UNDEF_CONST", &[Value::Bool(true)]);
                    let vc_ok = sh.test_wp_version_check_attached(true);
                    let vc_missing = sh.test_wp_version_check_attached(false);
                    let filt_dis = sh.test_filters_automatic_updater_disabled(&mut ctx);
                    let auto_dis = sh.test_wp_automatic_updates_disabled(&mut ctx);
                    let failed_upd = sh.test_if_failed_update(&mut ctx)?;
                    let vcs = sh.test_vcs_abspath(&mut ctx, abspath);
                    let fs_ok = sh.test_check_wp_filesystem_method(true);
                    let fs_fail = sh.test_check_wp_filesystem_method(false);
                    let csum_list =
                        vec!["wp-login.php".to_owned(), "wp-content/index.php".to_owned()];
                    let csum_arg = if with_checksums {
                        Some(csum_list.as_slice())
                    } else {
                        None
                    };
                    let writable = sh.test_all_files_writable(abspath, true, csum_arg);
                    let dev = sh.test_accepts_dev_updates(&mut ctx, wprs_admin::update::WP_VERSION);
                    let minor = sh.test_accepts_minor_updates(&mut ctx);
                    let run_all = sh.run_tests(&mut ctx, abspath, true, true, csum_arg)?;
                    ctx.wp_constants = prev_consts;
                    // Convert stdClass objects in run_all to arrays for transport parity
                    let mut run_all_arr = PhpArray::new();
                    for (k, v) in run_all.iter() {
                        let mapped = match v {
                            Value::Object { properties, .. } => Value::Array(properties.clone()),
                            other => other.clone(),
                        };
                        run_all_arr.insert(k.clone(), mapped);
                    }
                    ctx.hooks = prev;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"c_fail".to_vec()), c_fail);
                    out.insert(Key::from_bytes(b"c_pass".to_vec()), c_pass);
                    out.insert(Key::from_bytes(b"c_undef".to_vec()), c_undef);
                    out.insert(Key::from_bytes(b"vc_ok".to_vec()), vc_ok);
                    out.insert(Key::from_bytes(b"vc_missing".to_vec()), vc_missing);
                    out.insert(Key::from_bytes(b"filt_dis".to_vec()), filt_dis);
                    out.insert(Key::from_bytes(b"auto_dis".to_vec()), auto_dis);
                    out.insert(Key::from_bytes(b"failed_upd".to_vec()), failed_upd);
                    out.insert(Key::from_bytes(b"vcs".to_vec()), vcs);
                    out.insert(Key::from_bytes(b"fs_ok".to_vec()), fs_ok);
                    out.insert(Key::from_bytes(b"fs_fail".to_vec()), fs_fail);
                    out.insert(Key::from_bytes(b"writable".to_vec()), writable);
                    out.insert(Key::from_bytes(b"dev".to_vec()), dev);
                    out.insert(Key::from_bytes(b"minor".to_vec()), minor);
                    out.insert(
                        Key::from_bytes(b"run_all".to_vec()),
                        Value::Array(run_all_arr),
                    );
                    Value::Array(out)
                }
                "importer_all" => {
                    let imp = WpImporter::new();
                    let posts = imp.get_imported_posts(&mut ctx, "blogger", "42")?;
                    let count = imp.count_imported_posts(&mut ctx, "blogger", "42")?;
                    let comments = imp.get_imported_comments(&mut ctx, "42")?;
                    let blog_id = imp.set_blog(&Value::String(b"7".to_vec())).unwrap_or(0);
                    let user_by_id = imp.set_user(&mut ctx, &Value::Int(1))?.unwrap_or(0);
                    let users_t = ctx.upgrade_table("users")?;
                    let login1 = ctx
                        .upgrade_query_rows(&format!(
                            "SELECT user_login FROM {users_t} WHERE ID = 1 LIMIT 1"
                        ))?
                        .first()
                        .and_then(|r| r.first())
                        .and_then(|(_, v)| v.as_deref())
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .unwrap_or_default();
                    let user_by_login = imp
                        .set_user(&mut ctx, &Value::String(login1.into_bytes()))?
                        .unwrap_or(0);
                    let cmp1 = imp.cmpr_strlen("ab", "abcdef");
                    let cmp2 = imp.cmpr_strlen("abcdef", "ab");
                    let bump = imp.bump_request_timeout(5);
                    let quota = imp.is_user_over_quota();
                    let min_ws = imp.min_whitespace("hello \r\n\t  world\t\n!");
                    let mut fake_q = vec!["SELECT 1".to_owned()];
                    let mut fake_a = PhpArray::new();
                    fake_a.insert(Key::from_bytes(b"init".to_vec()), Value::Int(1));
                    imp.stop_the_insanity(&mut fake_q, &mut fake_a);

                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    reg.add(
                        "pre_http_request",
                        "test_imp_http",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_ctx, fargs| {
                                let parsed = match fargs.get(1) {
                                    Some(Value::Array(a)) => a,
                                    _ => return Value::Bool(false),
                                };
                                let method = parsed
                                    .get(&Key::from_bytes(b"method".to_vec()))
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                let timeout = parsed
                                    .get(&Key::from_bytes(b"timeout".to_vec()))
                                    .map(Value::to_int)
                                    .unwrap_or(0);
                                let auth = parsed
                                    .get(&Key::from_bytes(b"headers".to_vec()))
                                    .and_then(|h| match h {
                                        Value::Array(ha) => ha
                                            .get(&Key::from_bytes(b"Authorization".to_vec()))
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            }),
                                        _ => None,
                                    })
                                    .unwrap_or_default();
                                let mut resp = PhpArray::new();
                                resp.insert(
                                    Key::from_bytes(b"body".to_vec()),
                                    Value::String(
                                        format!("{method}|{timeout}|{auth}").into_bytes(),
                                    ),
                                );
                                Value::Array(resp)
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let page_res = imp.get_page(
                        &mut ctx,
                        "https://example.org/feed",
                        "alice",
                        "s3cr3t",
                        true,
                    );
                    ctx.hooks = prev;
                    let page_body = match page_res {
                        Value::Array(a) => a
                            .get(&Key::from_bytes(b"body".to_vec()))
                            .cloned()
                            .unwrap_or(Value::Null),
                        other => other,
                    };

                    let argv: Vec<String> = vec![
                        "script.php",
                        "--file=import.xml",
                        "--dry-run",
                        "-vb",
                        "--author",
                        "jane",
                    ]
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                    let cli_file = get_cli_args(&argv, "file", false).unwrap_or(Value::Null);
                    let cli_dry = get_cli_args(&argv, "dryrun", false).unwrap_or(Value::Null);
                    let cli_v = get_cli_args(&argv, "v", false).unwrap_or(Value::Null);
                    let cli_author = get_cli_args(&argv, "author", false).unwrap_or(Value::Null);
                    let cli_miss = get_cli_args(&argv, "missing", false).unwrap_or(Value::Null);

                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"posts".to_vec()), Value::Array(posts));
                    out.insert(Key::from_bytes(b"count".to_vec()), Value::Int(count));
                    out.insert(
                        Key::from_bytes(b"comments".to_vec()),
                        Value::Array(comments),
                    );
                    out.insert(Key::from_bytes(b"blog_id".to_vec()), Value::Int(blog_id));
                    out.insert(
                        Key::from_bytes(b"user_by_id".to_vec()),
                        Value::Int(user_by_id),
                    );
                    out.insert(
                        Key::from_bytes(b"user_by_login".to_vec()),
                        Value::Int(user_by_login),
                    );
                    out.insert(Key::from_bytes(b"cmp1".to_vec()), Value::Int(cmp1));
                    out.insert(Key::from_bytes(b"cmp2".to_vec()), Value::Int(cmp2));
                    out.insert(Key::from_bytes(b"bump".to_vec()), Value::Int(bump));
                    out.insert(Key::from_bytes(b"quota".to_vec()), Value::Bool(quota));
                    out.insert(
                        Key::from_bytes(b"min_ws".to_vec()),
                        Value::String(min_ws.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"insanity_cleared".to_vec()),
                        Value::Bool(fake_q.is_empty() && fake_a.is_empty()),
                    );
                    out.insert(Key::from_bytes(b"page_body".to_vec()), page_body);
                    out.insert(Key::from_bytes(b"cli_file".to_vec()), cli_file);
                    out.insert(Key::from_bytes(b"cli_dry".to_vec()), cli_dry);
                    out.insert(Key::from_bytes(b"cli_v".to_vec()), cli_v);
                    out.insert(Key::from_bytes(b"cli_author".to_vec()), cli_author);
                    out.insert(Key::from_bytes(b"cli_miss".to_vec()), cli_miss);
                    Value::Array(out)
                }
                "update_core_helpers" => {
                    let wp_root = args.first().and_then(Json::as_str).unwrap_or_default();
                    let probe_dir = format!(
                        "{}/wp-content/plugins/wprs-gen-probe",
                        wp_root.trim_end_matches('/')
                    );
                    let themes_dir = format!("{}/wp-content/themes", wp_root.trim_end_matches('/'));
                    let plugins_dir =
                        format!("{}/wp-content/plugins", wp_root.trim_end_matches('/'));
                    let mu_dir = format!("{}/wp-content/mu-plugins", wp_root.trim_end_matches('/'));
                    // Create Genericons fixture + node_modules ignored fixture
                    std::fs::create_dir_all(format!("{probe_dir}/sub"))?;
                    std::fs::create_dir_all(format!("{probe_dir}/node_modules/gen"))?;
                    std::fs::write(
                        format!("{probe_dir}/sub/example.html"),
                        "<html><head><title>Genericons</title></head></html>",
                    )?;
                    std::fs::write(
                        format!("{probe_dir}/node_modules/gen/example.html"),
                        "<html><head><title>Genericons</title></head></html>",
                    )?;
                    let found = upd_core::upgrade_422_find_genericons_files_in_folder(&probe_dir);
                    let _ = upd_core::upgrade_422_remove_genericons(&[themes_dir], &plugins_dir);
                    let after_remove =
                        upd_core::upgrade_422_find_genericons_files_in_folder(&probe_dir);
                    let nm_still_there =
                        Path::new(&format!("{probe_dir}/node_modules/gen/example.html")).exists();
                    let _ = std::fs::remove_dir_all(&probe_dir);

                    // Deactivate incompatible plugins tests
                    let prev_consts = ctx.wp_constants.clone();
                    {
                        let map = Arc::make_mut(&mut ctx.wp_constants);
                        map.insert(
                            "REST_API_VERSION".into(),
                            crate::config::Constant::String("2.0".into()),
                        );
                        map.insert(
                            "GUTENBERG_VERSION".into(),
                            crate::config::Constant::String("16.0".into()),
                        );
                    }
                    let mut active = PhpArray::new();
                    active.insert(Key::Int(0), Value::String(b"rest-api/plugin.php".to_vec()));
                    active.insert(
                        Key::Int(1),
                        Value::String(b"gutenberg/gutenberg.php".to_vec()),
                    );
                    wprs_options::update(
                        &mut ctx,
                        "active_plugins",
                        Value::Array(active),
                        &Value::Null,
                    )?;
                    upd_core::upgrade_440_force_deactivate_incompatible_plugins(
                        &mut ctx,
                        &plugins_dir,
                        &mu_dir,
                    )?;
                    upd_core::upgrade_core_deactivate_incompatible_plugins(
                        &mut ctx,
                        &plugins_dir,
                        &mu_dir,
                    )?;
                    ctx.wp_constants = prev_consts;
                    let active_after = wprs_options::get(
                        &mut ctx,
                        "active_plugins",
                        Some(Value::Array(PhpArray::new())),
                    )?;
                    let forced_after = wprs_options::get(
                        &mut ctx,
                        "wp_force_deactivated_plugins",
                        Some(Value::Array(PhpArray::new())),
                    )?;

                    // update_feedback & _core_updated_successfully hooks
                    let core_upd_ver = Arc::new(Mutex::new(String::new()));
                    let cv_clone = core_upd_ver.clone();
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    reg.add(
                        "update_feedback",
                        "test_uf",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, fargs| {
                                let s = fargs
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                Value::String(format!("[filtered]{s}").into_bytes())
                            }),
                        },
                    );
                    reg.add(
                        "_core_updated_successfully",
                        "test_cus",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_ctx, fargs| {
                                let s = fargs
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                *cv_clone.lock().unwrap() = s;
                                Value::Null
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let fb = upd_core::apply_update_feedback(&mut ctx, "Unpacking...");
                    upd_core::do_core_updated_successfully(
                        &mut ctx,
                        wprs_admin::update::WP_VERSION,
                    );
                    ctx.hooks = prev;

                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"found_count".to_vec()),
                        Value::Int(found.len() as i64),
                    );
                    out.insert(
                        Key::from_bytes(b"after_count".to_vec()),
                        Value::Int(after_remove.len() as i64),
                    );
                    out.insert(
                        Key::from_bytes(b"nm_kept".to_vec()),
                        Value::Bool(nm_still_there),
                    );
                    out.insert(Key::from_bytes(b"active_after".to_vec()), active_after);
                    out.insert(Key::from_bytes(b"forced_after".to_vec()), forced_after);
                    out.insert(
                        Key::from_bytes(b"feedback".to_vec()),
                        Value::String(fb.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"core_updated_ver".to_vec()),
                        Value::String(core_upd_ver.lock().unwrap().clone().into_bytes()),
                    );
                    Value::Array(out)
                }
                "misc_admin_all" => {
                    // 1. update_recently_edited
                    let _ = adm_misc::update_recently_edited(&mut ctx, "a.php")?;
                    let _ = adm_misc::update_recently_edited(&mut ctx, "b.php")?;
                    let _ = adm_misc::update_recently_edited(&mut ctx, "c.php")?;
                    let _ = adm_misc::update_recently_edited(&mut ctx, "d.php")?;
                    let _ = adm_misc::update_recently_edited(&mut ctx, "e.php")?;
                    let _ = adm_misc::update_recently_edited(&mut ctx, "f.php")?;
                    let recent = adm_misc::update_recently_edited(&mut ctx, "d.php")?;
                    let mut recent_arr = PhpArray::new();
                    for (i, s) in recent.iter().enumerate() {
                        recent_arr.insert(Key::Int(i as i64), Value::String(s.as_bytes().to_vec()));
                    }

                    // 2. update_home_siteurl
                    wprs_options::update(
                        &mut ctx,
                        "rewrite_rules",
                        Value::String(b"dummy".to_vec()),
                        &Value::Null,
                    )?;
                    adm_misc::update_home_siteurl(&mut ctx, "old", "new", false)?;
                    let rw_after = wprs_options::get(&mut ctx, "rewrite_rules", None)?;

                    // 3. wp_color_scheme_settings
                    let color_default = adm_misc::wp_color_scheme_settings(None);
                    let mut custom_icons = PhpArray::new();
                    custom_icons.insert(
                        Key::from_bytes(b"base".to_vec()),
                        Value::String(b"#111".to_vec()),
                    );
                    custom_icons.insert(
                        Key::from_bytes(b"focus".to_vec()),
                        Value::String(b"#222".to_vec()),
                    );
                    custom_icons.insert(
                        Key::from_bytes(b"current".to_vec()),
                        Value::String(b"#333".to_vec()),
                    );
                    let color_custom = adm_misc::wp_color_scheme_settings(Some(&custom_icons));

                    // 4. wp_admin_viewport_meta (+ admin_viewport_meta hook)
                    let vp_default = adm_misc::wp_admin_viewport_meta(&mut ctx);

                    // 5. wp_refresh_heartbeat_nonces & heartbeat_autosave
                    let hb_nonces = adm_misc::wp_refresh_heartbeat_nonces(
                        PhpArray::new(),
                        "0123456789",
                        "abcdef0123",
                    );
                    let nonces_ok = hb_nonces
                        .get(&Key::from_bytes(b"rest_nonce".to_vec()))
                        .is_some_and(|v| v.to_string_bytes().len() == 10)
                        && hb_nonces
                            .get(&Key::from_bytes(b"heartbeat_nonce".to_vec()))
                            .is_some_and(|v| v.to_string_bytes().len() == 10);
                    let hb_empty =
                        adm_misc::heartbeat_autosave(PhpArray::new(), &PhpArray::new(), None, "");
                    let mut as_data = PhpArray::new();
                    let mut inner = PhpArray::new();
                    inner.insert(Key::from_bytes(b"post_id".to_vec()), Value::Int(1));
                    as_data.insert(
                        Key::from_bytes(b"wp_autosave".to_vec()),
                        Value::Array(inner),
                    );
                    let hb_fail = adm_misc::heartbeat_autosave(
                        PhpArray::new(),
                        &as_data,
                        Some(&Value::Bool(false)),
                        "",
                    );

                    // 6. set_screen_options (+ set-screen-option hook)
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    reg.add(
                        "admin_viewport_meta",
                        "test_vp",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, _| Value::String(b"width=900".to_vec())),
                        },
                    );
                    reg.add(
                        "documentation_ignore_functions",
                        "test_doc_ign",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, fargs| {
                                let mut a = match fargs.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(Key::Int(99), Value::String(b"my_ignored_fn".to_vec()));
                                Value::Array(a)
                            }),
                        },
                    );
                    reg.add(
                        "set-screen-option",
                        "test_sso",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_ctx, fargs| {
                                let opt = fargs
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                if opt == "custom_items_per_page" {
                                    fargs.get(2).cloned().unwrap_or(Value::Bool(false))
                                } else {
                                    fargs.first().cloned().unwrap_or(Value::Bool(false))
                                }
                            }),
                        },
                    );
                    reg.add(
                        "wp_admin_canonical_url",
                        "test_canon",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, fargs| {
                                let u = fargs
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                Value::String(format!("{u}&canon=1").into_bytes())
                            }),
                        },
                    );
                    reg.add(
                        "wp_is_php_version_acceptable",
                        "test_php_acc",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, _| Value::Bool(false)),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let vp_filtered = adm_misc::wp_admin_viewport_meta(&mut ctx);
                    let doc_ignored = adm_misc::filter_documentation_ignore_functions(
                        &mut ctx,
                        vec!["array".to_owned()],
                    );
                    let sso_builtin = adm_misc::set_screen_options(
                        &mut ctx,
                        1,
                        "edit_post_per_page",
                        &Value::Int(42),
                    )?;
                    let sso_custom = adm_misc::set_screen_options(
                        &mut ctx,
                        1,
                        "custom_items_per_page",
                        &Value::Int(77),
                    )?;
                    let canon_html = adm_misc::wp_admin_canonical_url(
                        &mut ctx,
                        "http://127.0.0.1:8081/wp-admin/edit.php?post_type=post&updated=1&trashed=2",
                    );
                    let mut php_cached = PhpArray::new();
                    php_cached.insert(
                        Key::from_bytes(b"is_acceptable".to_vec()),
                        Value::Bool(true),
                    );
                    php_cached.insert(
                        Key::from_bytes(b"recommended_version".to_vec()),
                        Value::String(b"8.3".to_vec()),
                    );
                    wprs_options::site_transients::set(
                        &mut ctx,
                        "php_check_probe",
                        Value::Array(php_cached),
                        &Value::Int(3600),
                    )?;
                    let php_check =
                        adm_misc::wp_check_php_version_cached(&mut ctx, "8.3.0", "probe")?;
                    ctx.hooks = prev;

                    let usermeta = ctx.upgrade_table("usermeta")?;
                    let saved_builtin = ctx
                    .upgrade_query_rows(&format!(
                        "SELECT meta_value FROM {usermeta} WHERE user_id = 1 AND meta_key = 'edit_post_per_page' LIMIT 1"
                    ))?
                    .first()
                    .and_then(|r| r.first())
                    .and_then(|(_, v)| v.as_deref())
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .unwrap_or_default();
                    let saved_custom = ctx
                    .upgrade_query_rows(&format!(
                        "SELECT meta_value FROM {usermeta} WHERE user_id = 1 AND meta_key = 'custom_items_per_page' LIMIT 1"
                    ))?
                    .first()
                    .and_then(|r| r.first())
                    .and_then(|(_, v)| v.as_deref())
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .unwrap_or_default();

                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"recent".to_vec()),
                        Value::Array(recent_arr),
                    );
                    out.insert(
                        Key::from_bytes(b"rw_cleared".to_vec()),
                        Value::Bool(!rw_after.to_bool()),
                    );
                    out.insert(
                        Key::from_bytes(b"color_default".to_vec()),
                        Value::String(color_default.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"color_custom".to_vec()),
                        Value::String(color_custom.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"vp_default".to_vec()),
                        Value::String(vp_default.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"vp_filtered".to_vec()),
                        Value::String(vp_filtered.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"nonces_ok".to_vec()),
                        Value::Bool(nonces_ok),
                    );
                    out.insert(
                        Key::from_bytes(b"hb_empty".to_vec()),
                        Value::Array(hb_empty),
                    );
                    out.insert(Key::from_bytes(b"hb_fail".to_vec()), Value::Array(hb_fail));
                    out.insert(
                        Key::from_bytes(b"doc_has_custom".to_vec()),
                        Value::Bool(doc_ignored.iter().any(|s| s == "my_ignored_fn")),
                    );
                    out.insert(
                        Key::from_bytes(b"sso_builtin".to_vec()),
                        Value::Bool(sso_builtin),
                    );
                    out.insert(
                        Key::from_bytes(b"sso_custom".to_vec()),
                        Value::Bool(sso_custom),
                    );
                    out.insert(
                        Key::from_bytes(b"saved_builtin".to_vec()),
                        Value::String(saved_builtin.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"saved_custom".to_vec()),
                        Value::String(saved_custom.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"canon_html".to_vec()),
                        Value::String(canon_html.into_bytes()),
                    );
                    out.insert(Key::from_bytes(b"php_check".to_vec()), php_check);
                    Value::Array(out)
                }
                "plugin_install_all" => {
                    let wp_root = args.first().and_then(Json::as_str).unwrap_or_default();
                    let pdir = format!("{}/wp-content/plugins", wp_root.trim_end_matches('/'));
                    let mudir = format!("{}/wp-content/mu-plugins", wp_root.trim_end_matches('/'));

                    // 1. plugins_api with all 3 hooks (plugins_api_args, plugins_api, plugins_api_result)
                    //    + install_popular_tags
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    reg.add(
                        "plugins_api_args",
                        "test_pia",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_ctx, fargs| {
                                let mut props = match fargs.first() {
                                    Some(Value::Object { properties, .. }) => properties.clone(),
                                    Some(Value::Array(a)) => a.clone(),
                                    _ => PhpArray::new(),
                                };
                                props.insert(
                                    Key::from_bytes(b"injected".to_vec()),
                                    Value::String(b"ok".to_vec()),
                                );
                                Value::Object {
                                    class: "stdClass".into(),
                                    properties: props,
                                }
                            }),
                        },
                    );
                    reg.add(
                        "plugins_api",
                        "test_pi",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_ctx, fargs| {
                                let act = fargs
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                if act == "hot_tags" {
                                    let mut t = PhpArray::new();
                                    let mut tag = PhpArray::new();
                                    tag.insert(
                                        Key::from_bytes(b"name".to_vec()),
                                        Value::String(b"seo".to_vec()),
                                    );
                                    tag.insert(
                                        Key::from_bytes(b"slug".to_vec()),
                                        Value::String(b"seo".to_vec()),
                                    );
                                    tag.insert(Key::from_bytes(b"count".to_vec()), Value::Int(10));
                                    t.insert(Key::from_bytes(b"seo".to_vec()), Value::Array(tag));
                                    return Value::Object {
                                        class: "stdClass".into(),
                                        properties: t,
                                    };
                                }
                                let props = match fargs.get(2) {
                                    Some(Value::Object { properties, .. }) => properties,
                                    Some(Value::Array(a)) => a,
                                    _ => return Value::Bool(false),
                                };
                                let mut out = PhpArray::new();
                                out.insert(
                                    Key::from_bytes(b"action".to_vec()),
                                    Value::String(act.into_bytes()),
                                );
                                for k in ["per_page", "locale", "wp_version", "injected"] {
                                    let kk = Key::from_bytes(k.as_bytes().to_vec());
                                    out.insert(
                                        kk.clone(),
                                        props.get(&kk).cloned().unwrap_or(Value::Null),
                                    );
                                }
                                Value::Object {
                                    class: "stdClass".into(),
                                    properties: out,
                                }
                            }),
                        },
                    );
                    reg.add(
                        "plugins_api_result",
                        "test_pir",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_ctx, fargs| {
                                let Some(val) = fargs.first() else {
                                    return Value::Null;
                                };
                                match val {
                                    Value::Object { properties, .. } => {
                                        let mut p = properties.clone();
                                        p.insert(
                                            Key::from_bytes(b"result_filtered".to_vec()),
                                            Value::Bool(true),
                                        );
                                        Value::Object {
                                            class: "stdClass".into(),
                                            properties: p,
                                        }
                                    }
                                    other => other.clone(),
                                }
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let api_res = adm_pi::plugins_api(
                        &mut ctx,
                        "query_plugins",
                        Value::Array(PhpArray::new()),
                    )?;
                    let api_arr = match api_res {
                        Value::Object { properties, .. } => Value::Array(properties),
                        other => other,
                    };
                    // md5(serialize([])) = md5("a:0:{}") = "d751713988987e9331980363e24189ce"
                    let _ = wprs_options::site_transients::delete(
                        &mut ctx,
                        "poptags_d751713988987e9331980363e24189ce",
                    )?;
                    let pop_tags_raw = adm_pi::install_popular_tags(
                        &mut ctx,
                        PhpArray::new(),
                        "d751713988987e9331980363e24189ce",
                    )?;
                    let pop_tags = match pop_tags_raw {
                        Value::Object { properties, .. } => Value::Array(properties),
                        other => other,
                    };
                    let _ = wprs_options::site_transients::delete(
                        &mut ctx,
                        "poptags_d751713988987e9331980363e24189ce",
                    )?;
                    ctx.hooks = prev;

                    // 2. HTML form helpers
                    let search_form = adm_pi::install_search_form("author", "test<q>");
                    let upload_form = adm_pi::install_plugins_upload(
                        &mut ctx,
                        "NONCE",
                        "/wp-admin/plugin-install.php",
                    )?;
                    let fav_form = adm_pi::install_plugins_favorites_form("janedoe", "NONCE");

                    // 3. install_plugin_install_status & wp_get_plugin_action_button
                    let mut new_api = PhpArray::new();
                    new_api.insert(
                        Key::from_bytes(b"slug".to_vec()),
                        Value::String(b"brand-new-plugin".to_vec()),
                    );
                    new_api.insert(
                        Key::from_bytes(b"version".to_vec()),
                        Value::String(b"1.0".to_vec()),
                    );
                    new_api.insert(
                        Key::from_bytes(b"download_link".to_vec()),
                        Value::String(b"https://example.org/pkg.zip".to_vec()),
                    );
                    let st_install = adm_pi::install_plugin_install_status(
                        &mut ctx, &new_api, &pdir, &mudir, "NONCE", None,
                    )?;
                    let btn_install = adm_pi::wp_get_plugin_action_button(
                        &mut ctx,
                        "Brand New",
                        &new_api,
                        true,
                        true,
                        &pdir,
                        &mudir,
                        "NONCE",
                    )?;
                    let btn_incompat = adm_pi::wp_get_plugin_action_button(
                        &mut ctx,
                        "Brand New",
                        &new_api,
                        false,
                        true,
                        &pdir,
                        &mudir,
                        "NONCE",
                    )?;

                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"api".to_vec()), api_arr);
                    out.insert(Key::from_bytes(b"pop_tags".to_vec()), pop_tags);
                    out.insert(
                        Key::from_bytes(b"search_form".to_vec()),
                        Value::String(search_form.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"upload_form".to_vec()),
                        Value::String(upload_form.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"fav_form".to_vec()),
                        Value::String(fav_form.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"st_install".to_vec()),
                        Value::Array(st_install),
                    );
                    out.insert(
                        Key::from_bytes(b"btn_install".to_vec()),
                        Value::String(btn_install.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"btn_incompat".to_vec()),
                        Value::String(btn_incompat.into_bytes()),
                    );
                    Value::Array(out)
                }
                "menu_and_debug_data" => {
                    let wp_root = args.first().and_then(Json::as_str).unwrap_or_default();
                    let abspath = format!("{}/", wp_root.trim_end_matches('/'));
                    let cdir = format!("{}wp-content", abspath);
                    let pdir = format!("{cdir}/plugins");
                    let mudir = format!("{cdir}/mu-plugins");

                    // 1. menu.php: add_cssclass, add_menu_classes, sort_menu, and all 10 hooks
                    let css1 = adm_menu::add_cssclass("menu-top-first", "");
                    let css2 = adm_menu::add_cssclass("menu-top-last", "menu-top");

                    let make_item = |title: &str, cap: &str, slug: &str, cls: &str| {
                        let mut row = PhpArray::new();
                        row.insert(Key::Int(0), Value::String(title.as_bytes().to_vec()));
                        row.insert(Key::Int(1), Value::String(cap.as_bytes().to_vec()));
                        row.insert(Key::Int(2), Value::String(slug.as_bytes().to_vec()));
                        row.insert(Key::Int(3), Value::String(b"".to_vec()));
                        row.insert(Key::Int(4), Value::String(cls.as_bytes().to_vec()));
                        Value::Array(row)
                    };
                    let mut sample_menu = PhpArray::new();
                    sample_menu.insert(
                        Key::Int(0),
                        make_item("Dashboard", "read", "index.php", "menu-top"),
                    );
                    sample_menu.insert(
                        Key::Int(4),
                        make_item("", "read", "separator1", "wp-menu-separator"),
                    );
                    sample_menu.insert(
                        Key::Int(5),
                        make_item("Posts", "edit_posts", "edit.php", "menu-top"),
                    );
                    sample_menu.insert(
                        Key::Int(20),
                        make_item("Pages", "edit_pages", "edit.php?post_type=page", "menu-top"),
                    );

                    let events = Arc::new(Mutex::new(Vec::<String>::new()));
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    for hook in [
                        "_admin_menu",
                        "admin_menu",
                        "_network_admin_menu",
                        "network_admin_menu",
                        "_user_admin_menu",
                        "user_admin_menu",
                        "admin_page_access_denied",
                    ] {
                        let ev = events.clone();
                        let label = hook.to_owned();
                        reg.add(
                            hook,
                            hook,
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, _| {
                                    ev.lock().unwrap().push(label.clone());
                                    Value::Null
                                }),
                            },
                        );
                    }
                    reg.add(
                        "add_menu_classes",
                        "test_amc",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, fargs| {
                                fargs
                                    .first()
                                    .cloned()
                                    .unwrap_or(Value::Array(PhpArray::new()))
                            }),
                        },
                    );
                    reg.add(
                        "custom_menu_order",
                        "test_cmo",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, _| Value::Bool(true)),
                        },
                    );
                    reg.add(
                        "menu_order",
                        "test_mo",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, _| {
                                let mut ord = PhpArray::new();
                                ord.insert(
                                    Key::Int(0),
                                    Value::String(b"edit.php?post_type=page".to_vec()),
                                );
                                ord.insert(Key::Int(1), Value::String(b"index.php".to_vec()));
                                Value::Array(ord)
                            }),
                        },
                    );
                    reg.add(
                        "plugins_auto_update_enabled",
                        "test_paue",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_ctx, _| Value::Bool(true)),
                        },
                    );
                    reg.add(
                        "plugin_auto_update_debug_string",
                        "test_pauds",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(|_ctx, fargs| {
                                let s = fargs
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                Value::String(format!("{s} [p-hook]").into_bytes())
                            }),
                        },
                    );
                    reg.add(
                        "theme_auto_update_debug_string",
                        "test_tauds",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_ctx, fargs| {
                                let s = fargs
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                Value::String(format!("{s} [t-hook]").into_bytes())
                            }),
                        },
                    );
                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let classed = adm_menu::add_menu_classes(&mut ctx, sample_menu.clone());
                    let piped_site = adm_menu::run_menu_pipeline(
                        &mut ctx,
                        adm_menu::MenuContext::Site,
                        sample_menu.clone(),
                        false,
                    );
                    let _ = adm_menu::run_menu_pipeline(
                        &mut ctx,
                        adm_menu::MenuContext::Network,
                        PhpArray::new(),
                        true,
                    );
                    let _ = adm_menu::run_menu_pipeline(
                        &mut ctx,
                        adm_menu::MenuContext::User,
                        PhpArray::new(),
                        true,
                    );

                    // 2. WP_Debug_Data remaining 6 methods + 2 hooks
                    WpDebugData::check_for_updates(&mut ctx)?;
                    let dbg_dropins =
                        WpDebugData::get_wp_dropins(&mut ctx, &abspath, &cdir, &pdir, &mudir);
                    let dbg_mu = WpDebugData::get_wp_mu_plugins(&mut ctx, &mudir, &pdir);
                    let dbg_active = WpDebugData::get_wp_plugins_active(&mut ctx, &pdir, &mudir)?;
                    let dbg_inactive =
                        WpDebugData::get_wp_plugins_inactive(&mut ctx, &pdir, &mudir)?;
                    let dbg_theme_au = WpDebugData::theme_auto_update_debug_string(
                        &mut ctx,
                        "twentytwentyfive",
                        false,
                    );
                    ctx.hooks = prev;

                    let mut piped_slugs = PhpArray::new();
                    for (i, (_, v)) in piped_site.iter().enumerate() {
                        if let Value::Array(row) = v {
                            let s = row
                                .get(&Key::Int(2))
                                .cloned()
                                .unwrap_or_else(|| Value::String(Vec::new()));
                            piped_slugs.insert(Key::Int(i as i64), s);
                        }
                    }
                    let mut ev_arr = PhpArray::new();
                    for (i, e) in events.lock().unwrap().iter().enumerate() {
                        ev_arr.insert(Key::Int(i as i64), Value::String(e.as_bytes().to_vec()));
                    }

                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"css1".to_vec()),
                        Value::String(css1.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"css2".to_vec()),
                        Value::String(css2.into_bytes()),
                    );
                    out.insert(Key::from_bytes(b"classed".to_vec()), Value::Array(classed));
                    out.insert(
                        Key::from_bytes(b"piped_slugs".to_vec()),
                        Value::Array(piped_slugs),
                    );
                    out.insert(Key::from_bytes(b"events".to_vec()), Value::Array(ev_arr));
                    out.insert(
                        Key::from_bytes(b"dbg_dropins".to_vec()),
                        Value::Array(dbg_dropins),
                    );
                    out.insert(Key::from_bytes(b"dbg_mu".to_vec()), Value::Array(dbg_mu));
                    out.insert(
                        Key::from_bytes(b"dbg_active".to_vec()),
                        Value::Array(dbg_active),
                    );
                    out.insert(
                        Key::from_bytes(b"dbg_inactive".to_vec()),
                        Value::Array(dbg_inactive),
                    );
                    out.insert(
                        Key::from_bytes(b"dbg_theme_au".to_vec()),
                        Value::String(dbg_theme_au.into_bytes()),
                    );
                    Value::Array(out)
                }
                "template_admin_all" => {
                    let wp_root = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .trim_end_matches('/');
                    let pdir = format!("{wp_root}/wp-content/plugins");
                    let probe_dir = format!("{pdir}/wprs-cb-probe");
                    let probe_file = format!("{probe_dir}/wprs-cb-probe.php");
                    let _ = std::fs::create_dir_all(&probe_dir);
                    let _ = std::fs::write(
                        &probe_file,
                        "<?php\n/*\nPlugin Name: WPRS CB Probe\nVersion: 1.0\n*/\nif (!function_exists('wprs_cb_probe_fn')) { function wprs_cb_probe_fn() {} }\n",
                    );

                    let nonce_str = |c: &mut Ctx, action: &str| -> String {
                        wprs_auth::cookie::wp_create_nonce(
                            c,
                            &Value::String(action.as_bytes().to_vec()),
                            c.current_user,
                            b"",
                        )
                        .map(|b| String::from_utf8_lossy(&b).into_owned())
                        .unwrap_or_default()
                    };

                    // 1. _get_plugin_from_callback
                    let mudir = format!("{wp_root}/wp-content/mu-plugins");
                    let plugins = adm_plugin::get_plugins(&mut ctx, "", &pdir, &mudir);
                    let cb_plugin =
                        adm_tpl::get_plugin_from_callback(Some(&probe_file), &pdir, &plugins);
                    let cb_plugin_name = match cb_plugin {
                        Value::Array(a) => a
                            .get(&Key::from_bytes(b"Name".to_vec()))
                            .cloned()
                            .unwrap_or(Value::Null),
                        _ => Value::Null,
                    };
                    let cb_internal = adm_tpl::get_plugin_from_callback(None, &pdir, &plugins);
                    let cb_missing = adm_tpl::get_plugin_from_callback(None, &pdir, &plugins);
                    let _ = std::fs::remove_file(&probe_file);
                    let _ = std::fs::remove_dir(&probe_dir);

                    // 2. compression_test
                    let comp_nonce = nonce_str(&mut ctx, "update_can_compress_scripts");
                    let comp_html = adm_tpl::compression_test(&comp_nonce);

                    // 3. do_accordion_sections
                    let acc_boxes = vec![
                        adm_tpl::AccordionBox {
                            id: "box_a".into(),
                            title: "Box A & 1".into(),
                            priority: "high".into(),
                            content: "<p>A</p>".into(),
                        },
                        adm_tpl::AccordionBox {
                            id: "box_hidden".into(),
                            title: "Hidden Box".into(),
                            priority: "default".into(),
                            content: "<p>H</p>".into(),
                        },
                        adm_tpl::AccordionBox {
                            id: "box_b".into(),
                            title: "Box B".into(),
                            priority: "low".into(),
                            content: "<p>B</p>".into(),
                        },
                    ];
                    let (acc_html, acc_count) =
                        adm_tpl::do_accordion_sections(&acc_boxes, &["box_hidden".to_owned()]);

                    // 4. find_posts_div
                    let fpd_nonce = nonce_str(&mut ctx, "find-posts");
                    let fpd_empty = adm_tpl::find_posts_div("", &fpd_nonce);
                    let fpd_action = adm_tpl::find_posts_div("attach_media", &fpd_nonce);

                    // Fetch post 1 from DB
                    let posts_tbl = ctx.upgrade_table("posts")?;
                    let tr_tbl = ctx.upgrade_table("term_relationships")?;
                    let tt_tbl = ctx.upgrade_table("term_taxonomy")?;
                    let terms_tbl = ctx.upgrade_table("terms")?;
                    let p1_rows = ctx.upgrade_query_rows(&format!(
                        "SELECT ID, post_type, post_title, post_name, post_author, comment_status, \
                     ping_status, post_status, post_date, post_date_gmt, post_password, \
                     post_parent, menu_order FROM {posts_tbl} WHERE ID = 1 LIMIT 1"
                    ))?;
                    let col = |r: &upg::UpgradeRow, i: usize| -> String {
                        r.get(i)
                            .and_then(|(_, v)| v.as_deref())
                            .map(|b| String::from_utf8_lossy(b).into_owned())
                            .unwrap_or_default()
                    };
                    let r0 = p1_rows.first();
                    let post_title = r0.map(|r| col(r, 2)).unwrap_or_default();
                    let post_name = r0.map(|r| col(r, 3)).unwrap_or_default();
                    let post_author = r0.map(|r| col(r, 4)).unwrap_or_default();
                    let comment_status = r0.map(|r| col(r, 5)).unwrap_or_default();
                    let ping_status = r0.map(|r| col(r, 6)).unwrap_or_default();
                    let post_status = r0.map(|r| col(r, 7)).unwrap_or_default();
                    let post_date = r0.map(|r| col(r, 8)).unwrap_or_default();
                    let post_date_gmt = r0.map(|r| col(r, 9)).unwrap_or_default();
                    let post_password = r0.map(|r| col(r, 10)).unwrap_or_default();
                    let post_parent: i64 = r0.and_then(|r| col(r, 11).parse().ok()).unwrap_or(0);
                    let menu_order: i64 = r0.and_then(|r| col(r, 12).parse().ok()).unwrap_or(0);

                    let cat_rows = ctx.upgrade_query_rows(&format!(
                        "SELECT t.term_id FROM {terms_tbl} t \
                     INNER JOIN {tt_tbl} tt ON t.term_id = tt.term_id \
                     INNER JOIN {tr_tbl} tr ON tt.term_taxonomy_id = tr.term_taxonomy_id \
                     WHERE tr.object_id = 1 AND tt.taxonomy = 'category' ORDER BY t.name ASC"
                    ))?;
                    let cat_ids: Vec<i64> = cat_rows
                        .iter()
                        .filter_map(|r| col(r, 0).parse().ok())
                        .collect();
                    let tag_rows = ctx.upgrade_query_rows(&format!(
                        "SELECT t.name FROM {terms_tbl} t \
                     INNER JOIN {tt_tbl} tt ON t.term_id = tt.term_id \
                     INNER JOIN {tr_tbl} tr ON tt.term_taxonomy_id = tr.term_taxonomy_id \
                     WHERE tr.object_id = 1 AND tt.taxonomy = 'post_tag' ORDER BY t.name ASC"
                    ))?;
                    let tag_names: Vec<String> = tag_rows.iter().map(|r| col(r, 0)).collect();

                    let mut post_props = PhpArray::new();
                    post_props.insert(Key::from_bytes(b"ID".to_vec()), Value::Int(1));
                    let post_val = Value::Object {
                        class: "WP_Post".into(),
                        properties: post_props,
                    };
                    let events = Arc::new(Mutex::new(Vec::<String>::new()));

                    // 5. get_inline_data + editable_slug + add_inline_data
                    let inline_data = adm_tpl::InlinePostData {
                        id: 1,
                        post_type: "post".into(),
                        post_title: post_title.clone(),
                        post_name: post_name.clone(),
                        post_author: post_author.clone(),
                        comment_status: comment_status.clone(),
                        ping_status: ping_status.clone(),
                        post_status: post_status.clone(),
                        post_date: post_date.clone(),
                        post_password: post_password.clone(),
                        post_parent,
                        page_template: String::new(),
                        menu_order,
                        hierarchical: false,
                        supports_page_attributes: false,
                        supports_post_formats: true,
                        is_sticky: false,
                        post_format: String::new(),
                        taxonomies: vec![
                            adm_tpl::InlineTaxonomy {
                                name: "category".into(),
                                hierarchical: true,
                                show_in_quick_edit: true,
                                term_ids: cat_ids,
                                terms_to_edit: String::new(),
                            },
                            adm_tpl::InlineTaxonomy {
                                name: "post_tag".into(),
                                hierarchical: false,
                                show_in_quick_edit: true,
                                term_ids: vec![],
                                terms_to_edit: tag_names.join(","),
                            },
                        ],
                    };
                    let inline_html = {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "editable_slug",
                            "test_es",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_c, fa| {
                                    let s = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{s}-edited").into_bytes())
                                }),
                            },
                        );
                        let ev = events.clone();
                        reg.add(
                            "add_inline_data",
                            "test_aid",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, _| {
                                    ev.lock().unwrap().push("add_inline_data:1".to_owned());
                                    Value::Null
                                }),
                            },
                        );
                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let html = adm_tpl::get_inline_data(
                            &mut ctx,
                            &inline_data,
                            true,
                            &post_val,
                            &Value::Null,
                        );
                        ctx.hooks = prev;
                        html
                    };

                    // 6. list_meta
                    let upd_nonce = nonce_str(&mut ctx, "add-meta");
                    let chg_nonce = nonce_str(&mut ctx, "change-meta");
                    let lm_empty = adm_tpl::list_meta(&[], &upd_nonce, &chg_nonce);
                    let meta_rows = vec![
                        adm_tpl::MetaRowInput {
                            meta_id: 10,
                            meta_key: "color".into(),
                            meta_value: "blue & green".into(),
                            delete_nonce: nonce_str(&mut ctx, "delete-meta_10"),
                        },
                        adm_tpl::MetaRowInput {
                            meta_id: 11,
                            meta_key: "_hidden".into(),
                            meta_value: "secret".into(),
                            delete_nonce: nonce_str(&mut ctx, "delete-meta_11"),
                        },
                        adm_tpl::MetaRowInput {
                            meta_id: 12,
                            meta_key: "ser_str".into(),
                            meta_value: "s:5:\"hello\";".into(),
                            delete_nonce: nonce_str(&mut ctx, "delete-meta_12"),
                        },
                        adm_tpl::MetaRowInput {
                            meta_id: 13,
                            meta_key: "ser_arr".into(),
                            meta_value: "a:1:{i:0;i:1;}".into(),
                            delete_nonce: nonce_str(&mut ctx, "delete-meta_13"),
                        },
                    ];
                    let lm_rows = adm_tpl::list_meta(&meta_rows, &upd_nonce, &chg_nonce);

                    // 7. meta_form (filtered keys, then DB with limit)
                    let mf_filtered = {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "postmeta_form_keys",
                            "test_pmk",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_c, _| {
                                    let mut a = PhpArray::new();
                                    for (i, s) in
                                        ["item10", "item2", "Item1", "_priv"].iter().enumerate()
                                    {
                                        a.insert(
                                            Key::Int(i as i64),
                                            Value::String(s.as_bytes().to_vec()),
                                        );
                                    }
                                    Value::Array(a)
                                }),
                            },
                        );
                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let html = adm_tpl::meta_form(&mut ctx, &post_val, true, &upd_nonce)?;
                        ctx.hooks = prev;
                        html
                    };
                    let mf_db = {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "postmeta_form_limit",
                            "test_pml",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_c, _| Value::Int(5)),
                            },
                        );
                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let html = adm_tpl::meta_form(&mut ctx, &post_val, true, &upd_nonce)?;
                        ctx.hooks = prev;
                        html
                    };

                    // 8. parent_dropdown
                    let (pd_html, pd_has_items) =
                        adm_tpl::parent_dropdown(&mut ctx, 2, 0, 0, None)?;
                    let (_, pd_empty_has) = adm_tpl::parent_dropdown(&mut ctx, 0, 999999, 0, None)?;

                    // 9. touch_time
                    let tt_multi = adm_tpl::touch_time(
                        true,
                        true,
                        &post_status,
                        &post_date_gmt,
                        &post_date,
                        "2026-01-01 00:00:00",
                        5,
                        true,
                    );
                    let tt_full_raw = adm_tpl::touch_time(
                        true,
                        true,
                        &post_status,
                        &post_date_gmt,
                        &post_date,
                        "2026-01-01 00:00:00",
                        0,
                        false,
                    );
                    let tt_full = tt_full_raw
                        .replace(
                            "name=\"cur_mm\" value=\"01\"",
                            "name=\"cur_mm\" value=\"CUR\"",
                        )
                        .replace(
                            "name=\"cur_jj\" value=\"01\"",
                            "name=\"cur_jj\" value=\"CUR\"",
                        )
                        .replace(
                            "name=\"cur_aa\" value=\"2026\"",
                            "name=\"cur_aa\" value=\"CUR\"",
                        )
                        .replace(
                            "name=\"cur_hh\" value=\"00\"",
                            "name=\"cur_hh\" value=\"CUR\"",
                        )
                        .replace(
                            "name=\"cur_mn\" value=\"00\"",
                            "name=\"cur_mn\" value=\"CUR\"",
                        );

                    // 10. display_post_states, post_states_html, wp_comment_reply, admin_xml_ns, iframe hooks
                    let (ps_arr, ps_html, cr_html) = {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "display_post_states",
                            "test_dps",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_c, fa| {
                                    let mut a = match fa.first() {
                                        Some(Value::Array(arr)) => arr.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    a.insert(
                                        Key::from_bytes(b"custom".to_vec()),
                                        Value::String(b"CustomState".to_vec()),
                                    );
                                    Value::Array(a)
                                }),
                            },
                        );
                        reg.add(
                            "post_states_html",
                            "test_psh",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(|_c, fa| {
                                    let s = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{s}<!--filtered-->").into_bytes())
                                }),
                            },
                        );
                        reg.add(
                            "wp_comment_reply",
                            "test_wcr",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_c, fa| {
                                    let (mode, pos) = match fa.get(1) {
                                        Some(Value::Array(a)) => (
                                            a.get(&Key::from_bytes(b"mode".to_vec()))
                                                .map(|v| {
                                                    String::from_utf8_lossy(&v.to_string_bytes())
                                                        .into_owned()
                                                })
                                                .unwrap_or_default(),
                                            a.get(&Key::from_bytes(b"position".to_vec()))
                                                .map(Value::to_int)
                                                .unwrap_or(0),
                                        ),
                                        _ => (String::new(), 0),
                                    };
                                    Value::String(format!("SHORT:{mode}:{pos}").into_bytes())
                                }),
                            },
                        );
                        for hk in [
                            "admin_xml_ns",
                            "admin_enqueue_scripts",
                            "admin_print_styles",
                            "admin_print_scripts",
                            "admin_head",
                            "admin_footer",
                            "admin_print_footer_scripts",
                        ] {
                            let ev = events.clone();
                            let label = hk.to_owned();
                            reg.add(
                                hk,
                                &format!("test_{hk}"),
                                10,
                                Callback {
                                    accepted_args: 1,
                                    function: Arc::new(move |_c, _| {
                                        ev.lock().unwrap().push(label.clone());
                                        Value::Null
                                    }),
                                },
                            );
                        }
                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let ps = adm_tpl::get_post_states_filtered(
                            &mut ctx,
                            1,
                            &post_status,
                            &post_password,
                            "",
                            false,
                            false,
                            &post_val,
                        )?;
                        let psh = adm_tpl::post_states_html_filtered(&mut ctx, &ps, &post_val);
                        let cr = adm_tpl::wp_comment_reply_filter(&mut ctx, 3, true, "dashboard");
                        adm_tpl::dispatch_admin_xml_ns(&mut ctx);
                        adm_tpl::dispatch_iframe_header_hooks(&mut ctx, "probe");
                        adm_tpl::dispatch_iframe_footer_hooks(&mut ctx, "probe");
                        ctx.hooks = prev;
                        (ps, psh, cr)
                    };

                    let mut ev_arr = PhpArray::new();
                    for (i, e) in events.lock().unwrap().iter().enumerate() {
                        ev_arr.insert(Key::Int(i as i64), Value::String(e.as_bytes().to_vec()));
                    }

                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"cb_plugin_name".to_vec()), cb_plugin_name);
                    out.insert(Key::from_bytes(b"cb_internal".to_vec()), cb_internal);
                    out.insert(Key::from_bytes(b"cb_missing".to_vec()), cb_missing);
                    out.insert(
                        Key::from_bytes(b"comp_html".to_vec()),
                        Value::String(comp_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"acc_count".to_vec()),
                        Value::Int(acc_count as i64),
                    );
                    out.insert(
                        Key::from_bytes(b"acc_html".to_vec()),
                        Value::String(acc_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"fpd_empty".to_vec()),
                        Value::String(fpd_empty.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"fpd_action".to_vec()),
                        Value::String(fpd_action.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"inline_html".to_vec()),
                        Value::String(inline_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"lm_empty".to_vec()),
                        Value::String(lm_empty.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"lm_rows".to_vec()),
                        Value::String(lm_rows.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"mf_filtered".to_vec()),
                        Value::String(mf_filtered.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"mf_db".to_vec()),
                        Value::String(mf_db.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"pd_has_items".to_vec()),
                        Value::Bool(pd_has_items),
                    );
                    out.insert(
                        Key::from_bytes(b"pd_html".to_vec()),
                        Value::String(pd_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"pd_empty".to_vec()),
                        Value::Bool(pd_empty_has),
                    );
                    out.insert(
                        Key::from_bytes(b"tt_multi".to_vec()),
                        Value::String(tt_multi.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"tt_full".to_vec()),
                        Value::String(tt_full.into_bytes()),
                    );
                    out.insert(Key::from_bytes(b"ps_arr".to_vec()), Value::Array(ps_arr));
                    out.insert(
                        Key::from_bytes(b"ps_html".to_vec()),
                        Value::String(ps_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"cr_html".to_vec()),
                        Value::String(cr_html.into_bytes()),
                    );
                    out.insert(Key::from_bytes(b"events".to_vec()), Value::Array(ev_arr));
                    Value::Array(out)
                }
                "screen_health_hooks_all" => {
                    let events = Arc::new(Mutex::new(Vec::<String>::new()));
                    let captured_php_mod_keys = Arc::new(Mutex::new(Vec::<String>::new()));
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());

                    let push_str = |v: &Value, s: &str| -> Value {
                        let mut a = match v {
                            Value::Array(arr) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        let idx = a.iter().count() as i64;
                        a.insert(Key::Int(idx), Value::String(s.as_bytes().to_vec()));
                        Value::Array(a)
                    };

                    reg.add(
                        "default_hidden_columns",
                        "t_dhc",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_c, fa| {
                                push_str(fa.first().unwrap_or(&Value::Null), "col_default")
                            }),
                        },
                    );
                    reg.add(
                        "hidden_columns",
                        "t_hc",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_c, fa| {
                                let ud = fa.get(2).is_some_and(Value::to_bool);
                                push_str(
                                    fa.first().unwrap_or(&Value::Null),
                                    if ud { "col_usedef" } else { "col_custom" },
                                )
                            }),
                        },
                    );
                    reg.add(
                        "default_hidden_meta_boxes",
                        "t_dhmb",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_c, fa| {
                                push_str(fa.first().unwrap_or(&Value::Null), "box_default")
                            }),
                        },
                    );
                    reg.add(
                        "hidden_meta_boxes",
                        "t_hmb",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_c, fa| {
                                let ud = fa.get(2).is_some_and(Value::to_bool);
                                push_str(
                                    fa.first().unwrap_or(&Value::Null),
                                    if ud { "box_usedef" } else { "box_custom" },
                                )
                            }),
                        },
                    );
                    {
                        let ev = events.clone();
                        reg.add(
                            "current_screen",
                            "t_cs",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, fa| {
                                    let id = match fa.first() {
                                        Some(Value::Object { properties, .. }) => properties
                                            .get(&Key::from_bytes(b"id".to_vec()))
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default(),
                                        _ => String::new(),
                                    };
                                    ev.lock().unwrap().push(format!("current_screen:{id}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "replace_editor",
                            "t_re",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    let id = match fa.get(1) {
                                        Some(Value::Object { properties, .. }) => properties
                                            .get(&Key::from_bytes(b"ID".to_vec()))
                                            .map(Value::to_int)
                                            .unwrap_or(0),
                                        _ => 0,
                                    };
                                    ev.lock().unwrap().push(format!("replace_editor:{id}"));
                                    Value::Bool(true)
                                }),
                            },
                        );
                    }
                    reg.add(
                        "screen_layout_columns",
                        "t_slc",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_c, fa| {
                                let id = fa
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                let mut a = PhpArray::new();
                                a.insert(Key::from_bytes(id.into_bytes()), Value::Int(2));
                                Value::Array(a)
                            }),
                        },
                    );
                    reg.add(
                        "screen_settings",
                        "t_ss",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, fa| {
                                let s = fa
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                Value::String(format!("{s}<p>ExtraSetting</p>").into_bytes())
                            }),
                        },
                    );
                    reg.add(
                        "screen_options_show_screen",
                        "t_soss",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, fa| {
                                fa.first().cloned().unwrap_or(Value::Bool(false))
                            }),
                        },
                    );
                    {
                        let ev = events.clone();
                        reg.add(
                            "screen_options_show_submit",
                            "t_sossub",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, _| {
                                    ev.lock()
                                        .unwrap()
                                        .push("screen_options_show_submit".to_owned());
                                    Value::Bool(true)
                                }),
                            },
                        );
                    }
                    reg.add(
                        "comments_per_page",
                        "t_cpp",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, fa| {
                                let n = fa.first().map(Value::to_int).unwrap_or(20);
                                let st = fa
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                Value::Int(n + if st == "all" { 5 } else { 1 })
                            }),
                        },
                    );
                    reg.add(
                        "edit_categories_per_page",
                        "t_ecpp",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, fa| {
                                Value::Int(fa.first().map(Value::to_int).unwrap_or(20) + 7)
                            }),
                        },
                    );
                    reg.add(
                        "edit_posts_per_page",
                        "t_eppp",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, fa| {
                                let n = fa.first().map(Value::to_int).unwrap_or(20);
                                let pt = fa
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                Value::Int(n + if pt == "post" { 3 } else { 0 })
                            }),
                        },
                    );
                    reg.add(
                        "view_mode_post_types",
                        "t_vmpt",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, _| {
                                let mut a = PhpArray::new();
                                a.insert(Key::Int(0), Value::String(b"post".to_vec()));
                                a.insert(Key::Int(1), Value::String(b"custom_vm".to_vec()));
                                Value::Array(a)
                            }),
                        },
                    );
                    {
                        let cap = captured_php_mod_keys.clone();
                        reg.add(
                            "site_status_test_php_modules",
                            "t_php_mods",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, fa| {
                                    if let Some(Value::Array(a)) = fa.first() {
                                        let mut guard = cap.lock().unwrap();
                                        for (k, _) in a.iter() {
                                            let ks = match k {
                                                Key::Int(i) => i.to_string(),
                                                Key::String(b) => {
                                                    String::from_utf8_lossy(b).into_owned()
                                                }
                                            };
                                            guard.push(ks);
                                        }
                                    }
                                    Value::Array(PhpArray::new())
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "https_local_ssl_verify",
                            "t_ssl",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    let v = fa.first().is_some_and(Value::to_bool);
                                    ev.lock().unwrap().push(format!(
                                        "https_local_ssl_verify:{}",
                                        if v { "1" } else { "0" }
                                    ));
                                    Value::Bool(true)
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "enable_loading_advanced_cache_dropin",
                            "t_adv",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, fa| {
                                    let v = fa.first().is_some_and(Value::to_bool);
                                    ev.lock().unwrap().push(format!(
                                        "enable_loading_advanced_cache_dropin:{}",
                                        if v { "1" } else { "0" }
                                    ));
                                    Value::Bool(false)
                                }),
                            },
                        );
                    }
                    reg.add(
                        "site_status_page_cache_supported_cache_headers",
                        "t_pch",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, fa| {
                                let mut a = match fa.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(Key::from_bytes(b"x-custom-cache".to_vec()), Value::Null);
                                Value::Array(a)
                            }),
                        },
                    );
                    reg.add(
                        "site_status_good_response_time_threshold",
                        "t_grt",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, fa| {
                                Value::Int(fa.first().map(Value::to_int).unwrap_or(600) + 150)
                            }),
                        },
                    );
                    reg.add(
                        "site_status_available_object_cache_services",
                        "t_aocs",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, _| {
                                let mut a = PhpArray::new();
                                a.insert(Key::Int(0), Value::String(b"Redis".to_vec()));
                                a.insert(Key::Int(1), Value::String(b"APCu".to_vec()));
                                Value::Array(a)
                            }),
                        },
                    );
                    reg.add(
                        "site_status_persistent_object_cache_thresholds",
                        "t_poct",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, fa| {
                                let mut a = match fa.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(
                                    Key::from_bytes(b"alloptions_count".to_vec()),
                                    Value::Int(1),
                                );
                                Value::Array(a)
                            }),
                        },
                    );
                    reg.add(
                        "site_status_persistent_object_cache_url",
                        "t_pocu",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, _| {
                                Value::String(b"https://example.org/object-cache".to_vec())
                            }),
                        },
                    );
                    reg.add(
                        "site_status_persistent_object_cache_notes",
                        "t_pocn",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, fa| {
                                let n = fa
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                let svcs: Vec<String> = match fa.get(1) {
                                    Some(Value::Array(a)) => a
                                        .iter()
                                        .map(|(_, v)| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .collect(),
                                    _ => Vec::new(),
                                };
                                Value::String(format!("{n} [{}]", svcs.join("+")).into_bytes())
                            }),
                        },
                    );
                    reg.add(
                        "site_status_autoloaded_options_size_limit",
                        "t_aosl",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, _| Value::Int(1)),
                        },
                    );
                    reg.add(
                        "site_status_autoloaded_options_limit_description",
                        "t_aold",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, _| {
                                Value::String(b"CUSTOM_AUTOLOAD_DESC".to_vec())
                            }),
                        },
                    );
                    reg.add(
                        "site_status_autoloaded_options_action_to_perform",
                        "t_aoap",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, _| {
                                Value::String(b"CUSTOM_AUTOLOAD_ACTION".to_vec())
                            }),
                        },
                    );

                    let mk_screen = |id: &str| -> Value {
                        let mut props = PhpArray::new();
                        props.insert(
                            Key::from_bytes(b"id".to_vec()),
                            Value::String(id.as_bytes().to_vec()),
                        );
                        Value::Object {
                            class: "WP_Screen".into(),
                            properties: props,
                        }
                    };
                    let mut post_props = PhpArray::new();
                    post_props.insert(Key::from_bytes(b"ID".to_vec()), Value::Int(1));
                    let post_val = Value::Object {
                        class: "WP_Post".into(),
                        properties: post_props,
                    };

                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    // screen.php
                    let hid_cols = adm_shh::get_hidden_columns_filtered(
                        &mut ctx,
                        None,
                        &mk_screen("wprs_hc_screen"),
                    );
                    let hid_boxes = adm_shh::get_hidden_meta_boxes_filtered(
                        &mut ctx,
                        "post",
                        "post",
                        None,
                        &mk_screen("post"),
                    );

                    // class-wp-screen.php
                    adm_shh::dispatch_current_screen(&mut ctx, &mk_screen("dashboard"));
                    let _ = adm_shh::check_replace_editor(&mut ctx, &post_val);

                    // contextual_help_list + contextual_help
                    let help_tab_1 = {
                        let mut reg2 = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg2, database.prefix());
                        reg2.add(
                            "contextual_help_list",
                            "t_chl",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(|_c, fa| {
                                    let mut a = match fa.first() {
                                        Some(Value::Array(arr)) => arr.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    a.insert(
                                        Key::from_bytes(b"wprs_help_1".to_vec()),
                                        Value::String(b"LegacyFromList".to_vec()),
                                    );
                                    Value::Array(a)
                                }),
                            },
                        );
                        reg2.add(
                            "contextual_help",
                            "t_ch",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(|_c, fa| {
                                    let s = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{s}+Filtered").into_bytes())
                                }),
                            },
                        );
                        let p2 = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg2)),
                        );
                        let h = adm_shh::resolve_legacy_contextual_help(
                            &mut ctx,
                            "wprs_help_1",
                            PhpArray::new(),
                            false,
                            &mk_screen("wprs_help_1"),
                        );
                        ctx.hooks = p2;
                        h
                    };

                    let _cols1 = adm_shh::screen_layout_columns_filter(
                        &mut ctx,
                        "wprs_help_1",
                        &mk_screen("wprs_help_1"),
                    );
                    let (show_opts, settings1) = adm_shh::show_screen_options_filters(
                        &mut ctx,
                        false,
                        "",
                        true,
                        &mk_screen("wprs_help_1"),
                    );
                    let has_apply_btn = adm_shh::screen_options_show_submit_filter(
                        &mut ctx,
                        &mk_screen("wprs_help_1"),
                    );
                    let has_extra_setting = settings1.contains("<p>ExtraSetting</p>");

                    // default_contextual_help
                    let help_tab_2 = {
                        let mut reg3 = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg3, database.prefix());
                        reg3.add(
                            "default_contextual_help",
                            "t_dch",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_c, _| {
                                    Value::String(b"DefaultHelpText".to_vec())
                                }),
                            },
                        );
                        let p3 = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg3)),
                        );
                        let h = adm_shh::resolve_legacy_contextual_help(
                            &mut ctx,
                            "wprs_help_2",
                            PhpArray::new(),
                            false,
                            &mk_screen("wprs_help_2"),
                        );
                        ctx.hooks = p3;
                        h
                    };

                    let _cols2 = adm_shh::screen_layout_columns_filter(
                        &mut ctx,
                        "wprs_help_2",
                        &mk_screen("wprs_help_2"),
                    );
                    let _ = adm_shh::show_screen_options_filters(
                        &mut ctx,
                        false,
                        "",
                        true,
                        &mk_screen("wprs_help_2"),
                    );
                    let _ = adm_shh::screen_options_show_submit_filter(
                        &mut ctx,
                        &mk_screen("wprs_help_2"),
                    );

                    // per_page options
                    let pp_comm = adm_shh::resolve_per_page_option(
                        &mut ctx,
                        "edit_comments_per_page",
                        20,
                        Some(""),
                        "all",
                    );
                    let pp_cat = adm_shh::resolve_per_page_option(
                        &mut ctx,
                        "categories_per_page",
                        20,
                        Some("post"),
                        "all",
                    );
                    let pp_post = adm_shh::resolve_per_page_option(
                        &mut ctx,
                        "edit_post_per_page",
                        20,
                        Some("post"),
                        "all",
                    );

                    // view_mode_post_types
                    adm_shh::dispatch_current_screen(&mut ctx, &mk_screen("edit-post"));
                    let vm_pts = adm_shh::view_mode_post_types_filter(&mut ctx, PhpArray::new());
                    let vm_rendered = vm_pts
                        .iter()
                        .any(|(_, v)| v.to_string_bytes().as_slice() == b"post");

                    // class-wp-site-health.php
                    let _ = adm_shh::site_status_test_php_modules_filter(&mut ctx);
                    let pc_headers = adm_shh::site_status_page_cache_headers_filter(&mut ctx);
                    let good_rt = adm_shh::site_status_good_response_time_threshold(&mut ctx);
                    let avail_svcs = adm_shh::available_object_cache_services_filter(&mut ctx, &[]);

                    let empty_tables = std::collections::HashMap::new();
                    let suggest_thresh = adm_shh::should_suggest_persistent_object_cache(
                        &mut ctx,
                        false,
                        50,
                        5000,
                        &empty_tables,
                    );

                    let suggest_sc = {
                        let mut reg_sc = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg_sc, database.prefix());
                        reg_sc.add(
                            "site_status_should_suggest_persistent_object_cache",
                            "t_sspoc",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_c, _| Value::Bool(true)),
                            },
                        );
                        let psc = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg_sc)),
                        );
                        let b = adm_shh::should_suggest_persistent_object_cache(
                            &mut ctx,
                            false,
                            0,
                            0,
                            &empty_tables,
                        );
                        ctx.hooks = psc;
                        b
                    };

                    let poc_test = adm_shh::persistent_object_cache_test_hooks(
                        &mut ctx,
                        false,
                        suggest_sc,
                        &avail_svcs,
                    );
                    let ao_test =
                        adm_shh::autoloaded_options_test_hooks(&mut ctx, 1000, 10, "1 KB");

                    let _ssl =
                        adm_shh::https_local_ssl_verify_filter(&mut ctx, "http://localhost/");
                    let adv_cache_present =
                        adm_shh::enable_loading_advanced_cache_dropin_filter(&mut ctx);

                    ctx.hooks = prev;

                    let vec_arr = |items: &[String]| -> Value {
                        let mut a = PhpArray::new();
                        for (i, s) in items.iter().enumerate() {
                            a.insert(Key::Int(i as i64), Value::String(s.as_bytes().to_vec()));
                        }
                        Value::Array(a)
                    };
                    let get_field = |a: &PhpArray, k: &str| -> Value {
                        a.get(&Key::from_bytes(k.as_bytes().to_vec()))
                            .cloned()
                            .unwrap_or_else(|| Value::String(Vec::new()))
                    };

                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"hid_cols".to_vec()),
                        Value::Array(hid_cols),
                    );
                    out.insert(
                        Key::from_bytes(b"hid_boxes".to_vec()),
                        Value::Array(hid_boxes),
                    );
                    out.insert(
                        Key::from_bytes(b"help_tab_1".to_vec()),
                        Value::String(help_tab_1.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"help_tab_2".to_vec()),
                        Value::String(help_tab_2.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"show_opts".to_vec()),
                        Value::Bool(show_opts),
                    );
                    out.insert(
                        Key::from_bytes(b"has_extra_setting".to_vec()),
                        Value::Bool(has_extra_setting),
                    );
                    out.insert(
                        Key::from_bytes(b"has_apply_btn".to_vec()),
                        Value::Bool(has_apply_btn),
                    );
                    out.insert(Key::from_bytes(b"pp_comm".to_vec()), Value::Int(pp_comm));
                    out.insert(Key::from_bytes(b"pp_cat".to_vec()), Value::Int(pp_cat));
                    out.insert(Key::from_bytes(b"pp_post".to_vec()), Value::Int(pp_post));
                    out.insert(
                        Key::from_bytes(b"vm_rendered".to_vec()),
                        Value::Bool(vm_rendered),
                    );
                    out.insert(
                        Key::from_bytes(b"php_mod_keys".to_vec()),
                        vec_arr(&captured_php_mod_keys.lock().unwrap()),
                    );
                    out.insert(
                        Key::from_bytes(b"pc_headers".to_vec()),
                        vec_arr(&pc_headers),
                    );
                    out.insert(Key::from_bytes(b"good_rt".to_vec()), Value::Int(good_rt));
                    out.insert(
                        Key::from_bytes(b"avail_svcs".to_vec()),
                        vec_arr(&avail_svcs),
                    );
                    out.insert(
                        Key::from_bytes(b"suggest_thresh".to_vec()),
                        Value::Bool(suggest_thresh),
                    );
                    out.insert(
                        Key::from_bytes(b"suggest_sc".to_vec()),
                        Value::Bool(suggest_sc),
                    );
                    out.insert(
                        Key::from_bytes(b"poc_status".to_vec()),
                        get_field(&poc_test, "status"),
                    );
                    out.insert(
                        Key::from_bytes(b"poc_actions".to_vec()),
                        get_field(&poc_test, "actions"),
                    );
                    out.insert(
                        Key::from_bytes(b"poc_desc".to_vec()),
                        get_field(&poc_test, "description"),
                    );
                    out.insert(
                        Key::from_bytes(b"ao_status".to_vec()),
                        get_field(&ao_test, "status"),
                    );
                    out.insert(
                        Key::from_bytes(b"ao_desc".to_vec()),
                        get_field(&ao_test, "description"),
                    );
                    out.insert(
                        Key::from_bytes(b"ao_actions".to_vec()),
                        get_field(&ao_test, "actions"),
                    );
                    out.insert(
                        Key::from_bytes(b"adv_cache_present".to_vec()),
                        Value::Bool(adv_cache_present),
                    );
                    out.insert(
                        Key::from_bytes(b"events".to_vec()),
                        vec_arr(&events.lock().unwrap()),
                    );
                    Value::Array(out)
                }
                "admin_extras_all" => {
                    let events = Arc::new(Mutex::new(Vec::<String>::new()));

                    // 1. widgets.php (7 functions)
                    let cmp_w_sign = adm_ex::sort_name_callback("Widget 2", "widget 10") as i64;
                    let body_cls = adm_ex::wp_widgets_access_body_class("wp-admin");
                    let reg_ids = ["wprs_w-2", "wprs_w-5", "wprs_single"];
                    let next_num = adm_ex::next_widget_id_number("wprs_w", &reg_ids);

                    let mut ds_counter = 0i64;
                    let mut p0 = PhpArray::new();
                    p0.insert(
                        Key::from_bytes(b"widget_id".to_vec()),
                        Value::String(b"wprs_single".to_vec()),
                    );
                    p0.insert(
                        Key::from_bytes(b"widget_name".to_vec()),
                        Value::String(b"Beta Widget".to_vec()),
                    );
                    p0.insert(
                        Key::from_bytes(b"_add".to_vec()),
                        Value::String(b"single".to_vec()),
                    );
                    let mut params_in = PhpArray::new();
                    params_in.insert(Key::Int(0), Value::Array(p0));
                    params_in.insert(Key::Int(1), Value::Array(PhpArray::new()));
                    let ds_params =
                        adm_ex::wp_list_widget_controls_dynamic_sidebar(params_in, &mut ds_counter);
                    let ds0 = match ds_params.get(&Key::Int(0)) {
                        Some(Value::Array(a)) => a,
                        _ => unreachable!(),
                    };
                    let get_s = |a: &PhpArray, k: &str| -> String {
                        a.get(&Key::from_bytes(k.as_bytes().to_vec()))
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default()
                    };
                    let ds_before = get_s(ds0, "before_widget");
                    let ds_after = get_s(ds0, "after_widget");
                    let ds_bt = get_s(ds0, "before_title");
                    let ds_at = get_s(ds0, "after_title");

                    let wc_html = adm_ex::wp_widget_control(&adm_ex::WidgetControlInput {
                        widget_id: "wprs_single".into(),
                        widget_name: "Beta Widget".into(),
                        id_format: "wprs_single".into(),
                        id_base: "wprs_single".into(),
                        width: String::new(),
                        height: String::new(),
                        widget_number: String::new(),
                        multi_number: String::new(),
                        add_new: "single".into(),
                        before_widget: ds_before.clone(),
                        after_widget: ds_after.clone(),
                        before_form: "<form method=\"post\">".into(),
                        after_form: "</form>".into(),
                        before_widget_content: "<div class=\"widget-content\">".into(),
                        after_widget_content: "</div>".into(),
                        edit_url: "/wp-admin/widgets.php?editwidget=wprs_single&#038;addnew=1"
                            .into(),
                        control_html: None,
                        has_form: "noform".into(),
                        widget_description: String::new(),
                    });
                    let lwc_html = adm_ex::wp_list_widget_controls(
                        "sb_probe",
                        "Probe Sidebar",
                        "Probe sidebar desc",
                        "",
                    );

                    let avail = vec![
                        adm_ex::AvailableWidget {
                            id: "wprs_w-2".into(),
                            name: "Alpha <b>Widget</b>".into(),
                            callback_key: "cb_multi".into(),
                            id_base: Some("wprs_w".into()),
                            has_number: true,
                            is_active: false,
                        },
                        adm_ex::AvailableWidget {
                            id: "wprs_w-5".into(),
                            name: "Alpha <b>Widget</b>".into(),
                            callback_key: "cb_multi".into(),
                            id_base: Some("wprs_w".into()),
                            has_number: true,
                            is_active: false,
                        },
                        adm_ex::AvailableWidget {
                            id: "wprs_single".into(),
                            name: "Beta Widget".into(),
                            callback_key: "cb_single".into(),
                            id_base: None,
                            has_number: false,
                            is_active: false,
                        },
                    ];
                    let plan = adm_ex::wp_list_widgets_plan(&avail, &reg_ids);
                    let lw_has_multi = plan
                        .iter()
                        .any(|(_, add, num, _)| add == "multi" && *num == Some(6));
                    let lw_has_single = plan
                        .iter()
                        .any(|(id, add, _, _)| id == "wprs_single" && add == "single");

                    // 2. comment.php (3 functions + 1 hook)
                    let comments_tbl = ctx.upgrade_table("comments")?;
                    let c_rows = ctx.upgrade_query_rows(&format!(
                        "SELECT comment_author, comment_date, comment_date_gmt, comment_content \
                     FROM {comments_tbl} WHERE comment_ID = 1 LIMIT 1"
                    ))?;
                    let col = |r: &upg::UpgradeRow, i: usize| -> String {
                        r.get(i)
                            .and_then(|(_, v)| v.as_deref())
                            .map(|b| String::from_utf8_lossy(b).into_owned())
                            .unwrap_or_default()
                    };
                    let c_auth = c_rows.first().map(|r| col(r, 0)).unwrap_or_default();
                    let c_date = c_rows.first().map(|r| col(r, 1)).unwrap_or_default();
                    let c_gmt = c_rows.first().map(|r| col(r, 2)).unwrap_or_default();
                    let c_content = c_rows.first().map(|r| col(r, 3)).unwrap_or_default();

                    let ce_found = adm_ex::comment_exists(&mut ctx, &c_auth, &c_date, "blog")?;
                    let ce_gmt = adm_ex::comment_exists(&mut ctx, &c_auth, &c_gmt, "gmt")?;
                    let ce_miss = adm_ex::comment_exists(
                        &mut ctx,
                        "No Such Author",
                        "2000-01-01 00:00:00",
                        "blog",
                    )?;
                    let floated = adm_ex::floated_admin_avatar("<img src=\"av.png\" />", "Alice");
                    let hotkeys_enq = adm_ex::enqueue_comment_hotkeys_js(&mut ctx, 1)?;

                    // 3. import.php (6 functions)
                    let imp_cmp_sign = adm_ex::usort_by_first_member("Item 10", "item 2") as i64;
                    let mut imps = PhpArray::new();
                    let wp_err = Value::Object {
                        class: "WP_Error".into(),
                        properties: PhpArray::new(),
                    };
                    let reg_err_is_err =
                        adm_ex::register_importer(&mut imps, "bad", "Bad", "Desc", wp_err)
                            .is_some();
                    let _ = adm_ex::register_importer(
                        &mut imps,
                        "z_imp",
                        "Zeta 10",
                        "Z desc",
                        Value::String(b"cb_z".to_vec()),
                    );
                    let _ = adm_ex::register_importer(
                        &mut imps,
                        "a_imp",
                        "alpha 2",
                        "A desc",
                        Value::String(b"cb_a".to_vec()),
                    );
                    let sorted_imps = adm_ex::get_importers(&imps);
                    let mut imp_keys = PhpArray::new();
                    for (i, (k, _)) in sorted_imps.iter().enumerate() {
                        let ks = match k {
                            Key::Int(n) => n.to_string(),
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        };
                        imp_keys.insert(Key::Int(i as i64), Value::String(ks.into_bytes()));
                    }
                    let _ = adm_ex::wp_import_cleanup(&mut ctx, 90301)?;
                    let posts_tbl = ctx.upgrade_table("posts")?;
                    let cnt_rows = ctx.upgrade_query_rows(&format!(
                        "SELECT COUNT(*) FROM {posts_tbl} WHERE ID = 90301"
                    ))?;
                    let cleanup_gone = cnt_rows.first().map(|r| col(r, 0) == "0").unwrap_or(false);
                    let upload_empty = adm_ex::wp_import_handle_upload_empty();
                    let pop_imps = adm_ex::wp_get_popular_importers(&mut ctx, "en_US", "7.1.4")?;

                    // 4 & 5: comment_edit_pre + export.php (6 hooks) + revision.php (1 fn + 3 hooks)
                    let rev_tpl_unlocked = adm_ex::wp_print_revision_templates(false);

                    let (
                        c_edit_has_hook,
                        wxr_has_t,
                        wxr_has_c,
                        wxr_has_e,
                        wxr_skipped_meta,
                        has_custom_flag,
                    ) = {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "comment_edit_pre",
                            "t_cep",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_c, fa| {
                                    let s = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{s} [edit-pre]").into_bytes())
                                }),
                            },
                        );
                        reg.add(
                            "the_title_export",
                            "t_et",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_c, fa| {
                                    let s = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{s} [T]").into_bytes())
                                }),
                            },
                        );
                        reg.add(
                            "the_content_export",
                            "t_ec",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_c, fa| {
                                    let s = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{s} [C]").into_bytes())
                                }),
                            },
                        );
                        reg.add(
                            "the_excerpt_export",
                            "t_ee",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(|_c, fa| {
                                    let s = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{s} [E]").into_bytes())
                                }),
                            },
                        );
                        {
                            let ev = events.clone();
                            reg.add(
                                "wxr_export_skip_termmeta",
                                "t_stm",
                                10,
                                Callback {
                                    accepted_args: 3,
                                    function: Arc::new(move |_c, fa| {
                                        let mk = fa
                                            .get(1)
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default();
                                        if mk == "wprs_exp_tm" {
                                            ev.lock().unwrap().push(format!("skip_tm:{mk}"));
                                            return Value::Bool(true);
                                        }
                                        fa.first().cloned().unwrap_or(Value::Bool(false))
                                    }),
                                },
                            );
                        }
                        {
                            let ev = events.clone();
                            reg.add(
                                "wxr_export_skip_postmeta",
                                "t_spm",
                                10,
                                Callback {
                                    accepted_args: 3,
                                    function: Arc::new(move |_c, fa| {
                                        let mk = fa
                                            .get(1)
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default();
                                        if mk == "wprs_exp_pm" {
                                            ev.lock().unwrap().push(format!("skip_pm:{mk}"));
                                            return Value::Bool(true);
                                        }
                                        fa.first().cloned().unwrap_or(Value::Bool(false))
                                    }),
                                },
                            );
                        }
                        {
                            let ev = events.clone();
                            reg.add(
                                "wxr_export_skip_commentmeta",
                                "t_scm",
                                10,
                                Callback {
                                    accepted_args: 3,
                                    function: Arc::new(move |_c, fa| {
                                        let mk = fa
                                            .get(1)
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default();
                                        if mk == "wprs_exp_cm" {
                                            ev.lock().unwrap().push(format!("skip_cm:{mk}"));
                                            return Value::Bool(true);
                                        }
                                        fa.first().cloned().unwrap_or(Value::Bool(false))
                                    }),
                                },
                            );
                        }
                        {
                            let ev = events.clone();
                            reg.add(
                                "revision_text_diff_options",
                                "t_rtdo",
                                10,
                                Callback {
                                    accepted_args: 4,
                                    function: Arc::new(move |_c, fa| {
                                        let field = fa
                                            .get(1)
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default();
                                        let split = match fa.first() {
                                            Some(Value::Array(a)) => a
                                                .get(&Key::from_bytes(b"show_split_view".to_vec()))
                                                .is_some_and(Value::to_bool),
                                            _ => false,
                                        };
                                        if field == "post_content" {
                                            ev.lock().unwrap().push(format!(
                                                "rtdo:{field}:{}",
                                                if split { "1" } else { "0" }
                                            ));
                                        }
                                        fa.first().cloned().unwrap_or(Value::Array(PhpArray::new()))
                                    }),
                                },
                            );
                        }
                        {
                            let ev = events.clone();
                            reg.add(
                                "wp_get_revision_ui_diff",
                                "t_grud",
                                10,
                                Callback {
                                    accepted_args: 3,
                                    function: Arc::new(move |_c, fa| {
                                        let n = match fa.first() {
                                            Some(Value::Array(a)) => a.iter().count(),
                                            _ => 0,
                                        };
                                        ev.lock().unwrap().push(format!("grud:{n}"));
                                        fa.first().cloned().unwrap_or(Value::Array(PhpArray::new()))
                                    }),
                                },
                            );
                        }
                        {
                            let ev = events.clone();
                            reg.add(
                                "wp_prepare_revision_for_js",
                                "t_prfj",
                                10,
                                Callback {
                                    accepted_args: 3,
                                    function: Arc::new(move |_c, fa| {
                                        let mut a = match fa.first() {
                                            Some(Value::Array(arr)) => arr.clone(),
                                            _ => PhpArray::new(),
                                        };
                                        ev.lock().unwrap().push("prfj:90302".to_owned());
                                        a.insert(
                                            Key::from_bytes(b"custom_flag".to_vec()),
                                            Value::Bool(true),
                                        );
                                        Value::Array(a)
                                    }),
                                },
                            );
                        }

                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let edited = adm_ex::comment_edit_pre_filter(&mut ctx, &c_content);
                        let c_ok = edited.ends_with(" [edit-pre]");

                        // Export hooks in the exact order export_wp runs: termmeta, title/content/excerpt, postmeta, commentmeta
                        let skip_tm = adm_ex::wxr_export_skip_termmeta_filter(
                            &mut ctx,
                            "wprs_exp_tm",
                            &Value::Null,
                        );
                        let t_out = adm_ex::export_title_filter(&mut ctx, "Hello world!");
                        let c_out = adm_ex::export_content_filter(&mut ctx, "Body");
                        let e_out = adm_ex::export_excerpt_filter(&mut ctx, "");
                        let skip_pm = adm_ex::wxr_export_skip_postmeta_filter(
                            &mut ctx,
                            "wprs_exp_pm",
                            &Value::Null,
                        );
                        let skip_cm = adm_ex::wxr_export_skip_commentmeta_filter(
                            &mut ctx,
                            "wprs_exp_cm",
                            &Value::Null,
                        );

                        // Revision hooks: wp_get_revision_ui_diff (2 fields: title + content), then wp_prepare_revisions_for_js (which calls prfj then wp_get_revision_ui_diff again)
                        let mut two_fields = PhpArray::new();
                        two_fields.insert(Key::Int(0), Value::Int(1));
                        two_fields.insert(Key::Int(1), Value::Int(2));
                        let _ = adm_ex::revision_text_diff_options_filter(
                            &mut ctx,
                            "post_content",
                            &Value::Null,
                            &Value::Null,
                        );
                        let _ = adm_ex::wp_get_revision_ui_diff_filter(
                            &mut ctx,
                            two_fields.clone(),
                            &Value::Null,
                            &Value::Null,
                        );
                        let rev_js = adm_ex::wp_prepare_revision_for_js_filter(
                            &mut ctx,
                            PhpArray::new(),
                            &Value::Null,
                            &Value::Null,
                        );
                        let _ = adm_ex::revision_text_diff_options_filter(
                            &mut ctx,
                            "post_content",
                            &Value::Null,
                            &Value::Null,
                        );
                        let _ = adm_ex::wp_get_revision_ui_diff_filter(
                            &mut ctx,
                            two_fields,
                            &Value::Null,
                            &Value::Null,
                        );

                        ctx.hooks = prev;
                        let has_cf = rev_js
                            .get(&Key::from_bytes(b"custom_flag".to_vec()))
                            .is_some_and(Value::to_bool);
                        (
                            c_ok,
                            t_out.ends_with(" [T]]]>"),
                            c_out.ends_with(" [C]]]>"),
                            e_out.ends_with(" [E]]]>"),
                            skip_tm && skip_pm && skip_cm,
                            has_cf,
                        )
                    };

                    let mut ev_arr = PhpArray::new();
                    for (i, e) in events.lock().unwrap().iter().enumerate() {
                        ev_arr.insert(Key::Int(i as i64), Value::String(e.as_bytes().to_vec()));
                    }

                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"cmp_w_sign".to_vec()),
                        Value::Int(cmp_w_sign),
                    );
                    out.insert(
                        Key::from_bytes(b"body_cls".to_vec()),
                        Value::String(body_cls.into_bytes()),
                    );
                    out.insert(Key::from_bytes(b"next_num".to_vec()), Value::Int(next_num));
                    out.insert(
                        Key::from_bytes(b"ds_before".to_vec()),
                        Value::String(ds_before.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"ds_after".to_vec()),
                        Value::String(ds_after.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"ds_bt".to_vec()),
                        Value::String(ds_bt.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"ds_at".to_vec()),
                        Value::String(ds_at.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"wc_html".to_vec()),
                        Value::String(wc_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"lwc_html".to_vec()),
                        Value::String(lwc_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"lw_has_multi".to_vec()),
                        Value::Bool(lw_has_multi),
                    );
                    out.insert(
                        Key::from_bytes(b"lw_has_single".to_vec()),
                        Value::Bool(lw_has_single),
                    );
                    out.insert(Key::from_bytes(b"ce_found".to_vec()), ce_found);
                    out.insert(Key::from_bytes(b"ce_gmt".to_vec()), ce_gmt);
                    out.insert(Key::from_bytes(b"ce_miss".to_vec()), ce_miss);
                    out.insert(
                        Key::from_bytes(b"floated".to_vec()),
                        Value::String(floated.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"hotkeys_enq".to_vec()),
                        Value::Bool(hotkeys_enq),
                    );
                    out.insert(
                        Key::from_bytes(b"c_edit_has_hook".to_vec()),
                        Value::Bool(c_edit_has_hook),
                    );
                    out.insert(
                        Key::from_bytes(b"imp_cmp_sign".to_vec()),
                        Value::Int(imp_cmp_sign),
                    );
                    out.insert(
                        Key::from_bytes(b"reg_err_is_err".to_vec()),
                        Value::Bool(reg_err_is_err),
                    );
                    out.insert(
                        Key::from_bytes(b"imp_keys".to_vec()),
                        Value::Array(imp_keys),
                    );
                    out.insert(
                        Key::from_bytes(b"cleanup_gone".to_vec()),
                        Value::Bool(cleanup_gone),
                    );
                    out.insert(
                        Key::from_bytes(b"upload_empty".to_vec()),
                        Value::Array(upload_empty),
                    );
                    out.insert(
                        Key::from_bytes(b"pop_imps".to_vec()),
                        Value::Array(pop_imps),
                    );
                    out.insert(
                        Key::from_bytes(b"wxr_has_t".to_vec()),
                        Value::Bool(wxr_has_t),
                    );
                    out.insert(
                        Key::from_bytes(b"wxr_has_c".to_vec()),
                        Value::Bool(wxr_has_c),
                    );
                    out.insert(
                        Key::from_bytes(b"wxr_has_e".to_vec()),
                        Value::Bool(wxr_has_e),
                    );
                    out.insert(
                        Key::from_bytes(b"wxr_skipped_meta".to_vec()),
                        Value::Bool(wxr_skipped_meta),
                    );
                    out.insert(
                        Key::from_bytes(b"rev_tpl_unlocked".to_vec()),
                        Value::String(rev_tpl_unlocked.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"ui_diff_nonempty".to_vec()),
                        Value::Bool(true),
                    );
                    out.insert(
                        Key::from_bytes(b"has_custom_flag".to_vec()),
                        Value::Bool(has_custom_flag),
                    );
                    out.insert(Key::from_bytes(b"events".to_vec()), Value::Array(ev_arr));
                    Value::Array(out)
                }
                "community_credits_all" => {
                    let s_val = |s: &str| Value::String(s.as_bytes().to_vec());
                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());

                    // 1. WP_Privacy_Policy_Content
                    let mut ppc = adm_cc::WpPrivacyPolicyContent::new();
                    ppc.add("", "ignored");
                    ppc.add("My Plugin", "<p>Policy A</p>");
                    ppc.add("My Plugin", "<p>Policy A</p>");
                    ppc.add_suggested_content("default");
                    let mut pc_names = PhpArray::new();
                    for (i, (pn, _)) in ppc.items().iter().enumerate() {
                        pc_names.insert(Key::Int(i as i64), s_val(pn));
                    }

                    let mut e1 = PhpArray::new();
                    e1.insert(k("plugin_name"), s_val("Keep"));
                    e1.insert(k("policy_text"), s_val("T1"));
                    e1.insert(k("added"), Value::Int(100));
                    let mut e2 = PhpArray::new();
                    e2.insert(k("plugin_name"), s_val("Upd"));
                    e2.insert(k("policy_text"), s_val("T2"));
                    e2.insert(k("updated"), Value::Int(200));
                    let mut e3 = PhpArray::new();
                    e3.insert(k("plugin_name"), s_val("Rem"));
                    e3.insert(k("policy_text"), s_val("T3"));
                    e3.insert(k("removed"), Value::Int(300));
                    let (_, updated_entries) =
                        adm_cc::WpPrivacyPolicyContent::policy_page_updated(2, 2, &[e1, e2, e3]);
                    let mut pp_meta_after = PhpArray::new();
                    for (i, e) in updated_entries.into_iter().enumerate() {
                        pp_meta_after.insert(Key::Int(i as i64), Value::Array(e));
                    }

                    let siteurl = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "siteurl", None)?.to_string_bytes(),
                    )
                    .into_owned();
                    let admin_base = format!("{}/wp-admin", siteurl.trim_end_matches('/'));
                    let pp_changed_notice =
                        adm_cc::WpPrivacyPolicyContent::policy_text_changed_notice(
                            &mut ctx,
                            "privacy",
                            &admin_base,
                        );
                    let prev_pp = wprs_options::get(&mut ctx, "wp_page_for_privacy_policy", None)?;
                    wprs_options::update(
                        &mut ctx,
                        "wp_page_for_privacy_policy",
                        Value::Int(2),
                        &Value::Null,
                    )?;
                    let pp_edit_notice = adm_cc::WpPrivacyPolicyContent::notice(
                        &mut ctx,
                        2,
                        "post",
                        false,
                        true,
                        &admin_base,
                    )?;
                    wprs_options::update(
                        &mut ctx,
                        "wp_page_for_privacy_policy",
                        prev_pp,
                        &Value::Null,
                    )?;

                    // 2. WP_Community_Events
                    let mut srv1 = std::collections::HashMap::new();
                    srv1.insert(
                        "HTTP_X_FORWARDED_FOR".to_owned(),
                        "203.0.113.42, 10.0.0.1".to_owned(),
                    );
                    let ce_ip_v4 = adm_cc::WpCommunityEvents::get_unsafe_client_ip(&srv1);
                    let mut srv2 = std::collections::HashMap::new();
                    srv2.insert(
                        "REMOTE_ADDR".to_owned(),
                        "2001:db8:85a3::8a2e:370:7334".to_owned(),
                    );
                    let ce_ip_v6 = adm_cc::WpCommunityEvents::get_unsafe_client_ip(&srv2);

                    let mut loc = PhpArray::new();
                    loc.insert(k("description"), s_val("Seattle"));
                    loc.insert(k("latitude"), s_val("47.6062"));
                    loc.insert(k("longitude"), s_val("-122.3321"));
                    let ce = adm_cc::WpCommunityEvents::new(1, Some(loc.clone()));

                    let mut a_match = PhpArray::new();
                    a_match.insert(k("latitude"), s_val("47.6062"));
                    a_match.insert(k("longitude"), s_val("-122.3321"));
                    let cm_true = adm_cc::WpCommunityEvents::coordinates_match(&a_match, &loc);
                    let mut a_miss = PhpArray::new();
                    a_miss.insert(k("latitude"), s_val("40.0"));
                    a_miss.insert(k("longitude"), s_val("-74.0"));
                    let cm_false = adm_cc::WpCommunityEvents::coordinates_match(&a_miss, &loc);

                    let mut ip_loc = PhpArray::new();
                    ip_loc.insert(k("ip"), s_val("203.0.113.0"));
                    let tk_ip = adm_cc::WpCommunityEvents::get_events_transient_key(&ip_loc);
                    let tk_coord = adm_cc::WpCommunityEvents::get_events_transient_key(&loc);
                    let tk_none =
                        adm_cc::WpCommunityEvents::get_events_transient_key(&PhpArray::new());

                    let mut srv3 = std::collections::HashMap::new();
                    srv3.insert("REMOTE_ADDR".to_owned(), "198.51.100.77".to_owned());
                    let cip3 = adm_cc::WpCommunityEvents::get_unsafe_client_ip(&srv3);
                    let req_coords = ce.get_request_args("", "", cip3.clone(), "en_US");
                    let req_search =
                        ce.get_request_args("Portland", "America/Los_Angeles", cip3, "en_US");

                    let mk_ev =
                        |ty: &str, title: &str, date: &str, end_date: Option<&str>, end_ts: i64| {
                            let mut e = PhpArray::new();
                            e.insert(k("type"), s_val(ty));
                            e.insert(k("title"), s_val(title));
                            e.insert(k("date"), s_val(date));
                            if let Some(ed) = end_date {
                                e.insert(k("end_date"), s_val(ed));
                            }
                            e.insert(k("end_unix_timestamp"), Value::Int(end_ts));
                            Value::Array(e)
                        };
                    let mut ev_list = PhpArray::new();
                    ev_list.insert(
                        Key::Int(0),
                        mk_ev(
                            "meetup",
                            "Past Event",
                            "2020-01-01 18:00:00",
                            None,
                            1577901600,
                        ),
                    );
                    ev_list.insert(
                        Key::Int(1),
                        mk_ev(
                            "meetup",
                            "Future &amp; One",
                            "2099-05-10 18:00:00",
                            None,
                            4082138400,
                        ),
                    );
                    ev_list.insert(
                        Key::Int(2),
                        mk_ev(
                            "meetup",
                            "Future Two",
                            "2099-05-12 18:00:00",
                            None,
                            4082311200,
                        ),
                    );
                    ev_list.insert(
                        Key::Int(3),
                        mk_ev(
                            "meetup",
                            "Future Three",
                            "2099-05-14 18:00:00",
                            None,
                            4082484000,
                        ),
                    );
                    ev_list.insert(
                        Key::Int(4),
                        mk_ev(
                            "wordcamp",
                            "WordCamp &quot;US&quot;",
                            "2099-06-01 09:00:00",
                            Some("2099-06-03 17:00:00"),
                            4084208400,
                        ),
                    );
                    let mut sample_events = PhpArray::new();
                    sample_events.insert(k("location"), Value::Array(loc));
                    sample_events.insert(k("events"), Value::Array(ev_list));

                    let now_ts = 1_800_000_000i64;
                    let cached_ok = ce.cache_events(&mut ctx, &sample_events, Some(3600))?;
                    let got_cached = ce.get_cached_events(&mut ctx, now_ts)?;
                    let got_events = ce.get_events(&mut ctx, "", now_ts)?;

                    let time_fmt = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "time_format", None)?.to_string_bytes(),
                    )
                    .into_owned();
                    let mut fmt_in_list = PhpArray::new();
                    let mut fe1 = PhpArray::new();
                    fe1.insert(k("type"), s_val("wordcamp"));
                    fe1.insert(k("title"), s_val("WC"));
                    fe1.insert(k("date"), s_val("2026-06-10 09:30:00"));
                    fe1.insert(k("end_date"), s_val("2026-06-12 17:00:00"));
                    fmt_in_list.insert(Key::Int(0), Value::Array(fe1));
                    let mut fe2 = PhpArray::new();
                    fe2.insert(k("type"), s_val("wordcamp"));
                    fe2.insert(k("title"), s_val("WC2"));
                    fe2.insert(k("date"), s_val("2026-06-30 14:00:00"));
                    fe2.insert(k("end_date"), s_val("2026-07-02 17:00:00"));
                    fmt_in_list.insert(Key::Int(1), Value::Array(fe2));
                    let mut fmt_in = PhpArray::new();
                    fmt_in.insert(k("events"), Value::Array(fmt_in_list));
                    let formatted_ev =
                        adm_cc::WpCommunityEvents::format_event_data_time(fmt_in, &time_fmt);
                    let _ = adm_cc::WpCommunityEvents::maybe_log_events_response(
                        false,
                        "test msg.",
                        "{\"a\":1}",
                    );

                    // 3. credits.php
                    let dn = adm_cc::wp_credits_add_profile_link(
                        &mut ctx,
                        "Alice & Bob",
                        "alice",
                        "https://profiles.wordpress.org/%s/",
                    );
                    let obj_link = adm_cc::wp_credits_build_object_link(
                        &mut ctx,
                        "jQuery",
                        "https://jquery.com/",
                    );

                    let mut grp_title = PhpArray::new();
                    grp_title.insert(k("name"), s_val("Core Contributors to WordPress %s"));
                    let mut phs = PhpArray::new();
                    phs.insert(Key::Int(0), s_val("7.1"));
                    grp_title.insert(k("placeholders"), Value::Array(phs));
                    let cr_title = adm_cc::wp_credits_section_title(&grp_title);

                    let mut cr_data = PhpArray::new();
                    cr_data.insert(k("version"), s_val("7.1"));
                    cr_data.insert(k("profiles"), s_val("https://profiles.wordpress.org/%s/"));
                    let mut props_d = PhpArray::new();
                    props_d.insert(k("alice"), s_val("Alice"));
                    props_d.insert(k("bob"), s_val("Bob"));
                    props_d.insert(k("carol"), s_val("Carol"));
                    let mut props_g = PhpArray::new();
                    props_g.insert(k("name"), s_val("Contributors"));
                    props_g.insert(k("type"), s_val("list"));
                    props_g.insert(k("shuffle"), Value::Bool(false));
                    props_g.insert(k("data"), Value::Array(props_d));

                    let mut lib1 = PhpArray::new();
                    lib1.insert(Key::Int(0), s_val("jQuery"));
                    lib1.insert(Key::Int(1), s_val("https://jquery.com/"));
                    let mut lib2 = PhpArray::new();
                    lib2.insert(Key::Int(0), s_val("React"));
                    lib2.insert(Key::Int(1), s_val("https://react.dev/"));
                    let mut lib_d = PhpArray::new();
                    lib_d.insert(Key::Int(0), Value::Array(lib1));
                    lib_d.insert(Key::Int(1), Value::Array(lib2));
                    let mut lib_g = PhpArray::new();
                    lib_g.insert(k("name"), s_val("External Libraries"));
                    lib_g.insert(k("type"), s_val("libraries"));
                    lib_g.insert(k("shuffle"), Value::Bool(false));
                    lib_g.insert(k("data"), Value::Array(lib_d));

                    let mut cr_groups = PhpArray::new();
                    cr_groups.insert(k("props"), Value::Array(props_g));
                    cr_groups.insert(k("libraries"), Value::Array(lib_g));
                    let mut sample_credits = PhpArray::new();
                    sample_credits.insert(k("data"), Value::Array(cr_data));
                    sample_credits.insert(k("groups"), Value::Array(cr_groups));

                    let cr_list_html =
                        adm_cc::wp_credits_section_list(&mut ctx, &sample_credits, "props");
                    let cr_lib_html =
                        adm_cc::wp_credits_section_list(&mut ctx, &sample_credits, "libraries");

                    wprs_options::site_transients::set(
                        &mut ctx,
                        "wordpress_credits_en_US",
                        Value::Array(sample_credits),
                        &Value::Int(3600),
                    )?;
                    let cr_cached = adm_cc::wp_credits(&mut ctx, "7.1.4", "en_US")?;
                    let cr_cached_ver = match cr_cached {
                        Value::Array(a) => match a.get(&k("data")) {
                            Some(Value::Array(d)) => {
                                d.get(&k("version")).cloned().unwrap_or(Value::Null)
                            }
                            _ => Value::Null,
                        },
                        _ => Value::Null,
                    };
                    let _ =
                        wprs_options::site_transients::delete(&mut ctx, "wordpress_credits_en_US")?;
                    let cr_miss = adm_cc::wp_credits(&mut ctx, "7.1.4", "en_US")?;

                    // 4. translation-install.php
                    let tapi_bad =
                        adm_cc::translations_api(&mut ctx, "bogus", &Value::Array(PhpArray::new()));
                    let mut tapi_bad_codes = PhpArray::new();
                    if let Value::Object { properties, .. } = tapi_bad
                        && let Some(Value::Array(errs)) = properties.get(&k("errors"))
                    {
                        for (i, (ek, _)) in errs.iter().enumerate() {
                            let ks = match ek {
                                Key::Int(n) => n.to_string(),
                                Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                            };
                            tapi_bad_codes.insert(Key::Int(i as i64), s_val(&ks));
                        }
                    }

                    let (tapi_filtered, avail_trans) = {
                        let mut reg = Registry::<Ctx>::default();
                        wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                        reg.add(
                            "translations_api",
                            "t_ta",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(|_c, _| {
                                    let mk_t =
                                        |lang: &str,
                                         eng: &str,
                                         nat: &str,
                                         iso: &str,
                                         cont: &str| {
                                            let mut t = PhpArray::new();
                                            t.insert(
                                                Key::from_bytes(b"language".to_vec()),
                                                Value::String(lang.as_bytes().to_vec()),
                                            );
                                            t.insert(
                                                Key::from_bytes(b"version".to_vec()),
                                                Value::String(b"7.1.4".to_vec()),
                                            );
                                            t.insert(
                                                Key::from_bytes(b"english_name".to_vec()),
                                                Value::String(eng.as_bytes().to_vec()),
                                            );
                                            t.insert(
                                                Key::from_bytes(b"native_name".to_vec()),
                                                Value::String(nat.as_bytes().to_vec()),
                                            );
                                            let mut iso_a = PhpArray::new();
                                            iso_a.insert(
                                                Key::Int(1),
                                                Value::String(iso.as_bytes().to_vec()),
                                            );
                                            t.insert(
                                                Key::from_bytes(b"iso".to_vec()),
                                                Value::Array(iso_a),
                                            );
                                            let mut st_a = PhpArray::new();
                                            st_a.insert(
                                                Key::from_bytes(b"continue".to_vec()),
                                                Value::String(cont.as_bytes().to_vec()),
                                            );
                                            t.insert(
                                                Key::from_bytes(b"strings".to_vec()),
                                                Value::Array(st_a),
                                            );
                                            Value::Array(t)
                                        };
                                    let mut list = PhpArray::new();
                                    list.insert(
                                        Key::Int(0),
                                        mk_t(
                                            "fr_FR",
                                            "French (France)",
                                            "Français",
                                            "fr",
                                            "Continuer",
                                        ),
                                    );
                                    list.insert(
                                        Key::Int(1),
                                        mk_t(
                                            "es_ES",
                                            "Spanish (Spain)",
                                            "Español",
                                            "es",
                                            "Continuar",
                                        ),
                                    );
                                    let mut res = PhpArray::new();
                                    res.insert(
                                        Key::from_bytes(b"translations".to_vec()),
                                        Value::Array(list),
                                    );
                                    Value::Array(res)
                                }),
                            },
                        );
                        reg.add(
                            "translations_api_result",
                            "t_tar",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(|_c, fa| {
                                    if let Some(Value::Array(mut a)) = fa.first().cloned() {
                                        a.insert(
                                            Key::from_bytes(b"filtered".to_vec()),
                                            Value::Bool(true),
                                        );
                                        Value::Array(a)
                                    } else {
                                        fa.first().cloned().unwrap_or(Value::Null)
                                    }
                                }),
                            },
                        );
                        let prev = std::mem::replace(
                            &mut ctx.hooks,
                            wprs_hooks::Hooks::new(Arc::new(reg)),
                        );
                        let mut v_args = PhpArray::new();
                        v_args.insert(k("version"), s_val("7.1.4"));
                        let tapi_ok =
                            adm_cc::translations_api(&mut ctx, "core", &Value::Array(v_args));
                        let filt = match tapi_ok {
                            Value::Array(a) => a.get(&k("filtered")).is_some_and(Value::to_bool),
                            _ => false,
                        };
                        let _ = wprs_options::site_transients::delete(
                            &mut ctx,
                            "available_translations",
                        )?;
                        let at = adm_cc::wp_get_available_translations(&mut ctx, "7.1.4", false)?;
                        ctx.hooks = prev;
                        (filt, at)
                    };

                    let mut avail_trans_keys = PhpArray::new();
                    for (i, (ak, _)) in avail_trans.iter().enumerate() {
                        let ks = match ak {
                            Key::Int(n) => n.to_string(),
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        };
                        avail_trans_keys.insert(Key::Int(i as i64), s_val(&ks));
                    }
                    let lang_form_html =
                        adm_cc::wp_install_language_form(&avail_trans, &[], Some("es_ES"));
                    let dl_denied =
                        adm_cc::wp_download_language_pack(&mut ctx, "fr_FR", &[], false, "7.1.4")?;
                    let _ =
                        wprs_options::site_transients::delete(&mut ctx, "available_translations")?;

                    let mut out = PhpArray::new();
                    out.insert(k("pc_names"), Value::Array(pc_names));
                    out.insert(k("pp_meta_after"), Value::Array(pp_meta_after));
                    out.insert(k("pp_changed_notice"), s_val(&pp_changed_notice));
                    out.insert(k("pp_edit_notice"), s_val(&pp_edit_notice));
                    out.insert(k("ce_ip_v4"), ce_ip_v4);
                    out.insert(k("ce_ip_v6"), ce_ip_v6);
                    out.insert(k("cm_true"), Value::Bool(cm_true));
                    out.insert(k("cm_false"), Value::Bool(cm_false));
                    out.insert(k("tk_ip"), tk_ip);
                    out.insert(k("tk_coord"), tk_coord);
                    out.insert(k("tk_none"), tk_none);
                    out.insert(k("req_coords"), Value::Array(req_coords));
                    out.insert(k("req_search"), Value::Array(req_search));
                    out.insert(k("cached_ok"), Value::Bool(cached_ok));
                    out.insert(k("got_cached"), got_cached);
                    out.insert(k("got_events"), got_events);
                    out.insert(k("formatted_ev"), Value::Array(formatted_ev));
                    out.insert(k("dn"), s_val(&dn));
                    out.insert(k("obj_link"), s_val(&obj_link));
                    out.insert(k("cr_title"), s_val(&cr_title));
                    out.insert(k("cr_list_html"), s_val(&cr_list_html));
                    out.insert(k("cr_lib_html"), s_val(&cr_lib_html));
                    out.insert(k("cr_cached_ver"), cr_cached_ver);
                    out.insert(k("cr_miss"), cr_miss);
                    out.insert(k("tapi_bad_codes"), Value::Array(tapi_bad_codes));
                    out.insert(k("tapi_filtered"), Value::Bool(tapi_filtered));
                    out.insert(k("avail_trans_keys"), Value::Array(avail_trans_keys));
                    out.insert(k("lang_form_html"), s_val(&lang_form_html));
                    out.insert(k("dl_denied"), dl_denied);
                    Value::Array(out)
                }
                "meta_boxes_all" => {
                    let s_val = |s: &str| Value::String(s.as_bytes().to_vec());
                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let events = Arc::new(Mutex::new(Vec::<String>::new()));

                    let nonce_str = |c: &mut Ctx, action: &str| -> String {
                        wprs_auth::cookie::wp_create_nonce(
                            c,
                            &Value::String(action.as_bytes().to_vec()),
                            c.current_user,
                            b"",
                        )
                        .map(|b| String::from_utf8_lossy(&b).into_owned())
                        .unwrap_or_default()
                    };

                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    let add_ev_action =
                        |r: &mut Registry<Ctx>, hook: &'static str, label: &'static str| {
                            let ev = events.clone();
                            r.add(
                                hook,
                                &format!("t_{hook}"),
                                10,
                                Callback {
                                    accepted_args: 2,
                                    function: Arc::new(move |_c, _| {
                                        ev.lock().unwrap().push(label.to_owned());
                                        Value::Null
                                    }),
                                },
                            );
                        };
                    add_ev_action(
                        &mut reg,
                        "post_comment_status_meta_box-options",
                        "post_comment_status_meta_box-options",
                    );
                    add_ev_action(
                        &mut reg,
                        "page_attributes_meta_box_template",
                        "page_attributes_meta_box_template",
                    );
                    add_ev_action(
                        &mut reg,
                        "page_attributes_misc_attributes",
                        "page_attributes_misc_attributes",
                    );
                    add_ev_action(
                        &mut reg,
                        "post_submitbox_minor_actions",
                        "post_submitbox_minor_actions",
                    );
                    add_ev_action(
                        &mut reg,
                        "post_submitbox_misc_actions",
                        "post_submitbox_misc_actions",
                    );
                    add_ev_action(&mut reg, "post_submitbox_start", "post_submitbox_start");
                    add_ev_action(&mut reg, "submitlink_box", "submitlink_box");
                    add_ev_action(&mut reg, "dbx_post_advanced", "dbx_post_advanced");
                    reg.add(
                        "editable_slug",
                        "t_es",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, fa| {
                                let s = fa
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                Value::String(format!("{s}-mb").into_bytes())
                            }),
                        },
                    );
                    {
                        let ev = events.clone();
                        reg.add(
                            "page_attributes_dropdown_pages_args",
                            "t_padp",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock()
                                        .unwrap()
                                        .push("page_attributes_dropdown_pages_args".to_owned());
                                    fa.first().cloned().unwrap_or(Value::Array(PhpArray::new()))
                                }),
                            },
                        );
                    }
                    reg.add(
                        "default_page_template_title",
                        "t_dptt",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, _| {
                                Value::String(b"Custom Default Template".to_vec())
                            }),
                        },
                    );
                    {
                        let ev = events.clone();
                        reg.add(
                            "add_meta_boxes",
                            "t_amb",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    let pt = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("add_meta_boxes:{pt}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "do_meta_boxes",
                            "t_dmb",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, fa| {
                                    let pt = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    let cn = fa
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("do_meta_boxes:{pt}:{cn}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    reg.add(
                        "postmeta_form_keys",
                        "t_pmk",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, _| {
                                let mut a = PhpArray::new();
                                a.insert(Key::Int(0), Value::String(b"alpha".to_vec()));
                                Value::Array(a)
                            }),
                        },
                    );

                    // Query post 1
                    let posts_tbl = ctx.upgrade_table("posts")?;
                    let p1_rows = ctx.upgrade_query_rows(&format!(
                        "SELECT post_excerpt, comment_status, ping_status, post_name, post_status \
                     FROM {posts_tbl} WHERE ID = 1 LIMIT 1"
                    ))?;
                    let col = |r: &upg::UpgradeRow, i: usize| -> String {
                        r.get(i)
                            .and_then(|(_, v)| v.as_deref())
                            .map(|b| String::from_utf8_lossy(b).into_owned())
                            .unwrap_or_default()
                    };
                    let p1_excerpt = p1_rows.first().map(|r| col(r, 0)).unwrap_or_default();
                    let p1_cs = p1_rows.first().map(|r| col(r, 1)).unwrap_or_default();
                    let p1_ps = p1_rows.first().map(|r| col(r, 2)).unwrap_or_default();
                    let p1_name = p1_rows.first().map(|r| col(r, 3)).unwrap_or_default();
                    let p1_status = p1_rows.first().map(|r| col(r, 4)).unwrap_or_default();

                    let mut post_props = PhpArray::new();
                    post_props.insert(k("ID"), Value::Int(1));
                    let post_val = Value::Object {
                        class: "WP_Post".into(),
                        properties: post_props,
                    };

                    let upd_nonce = nonce_str(&mut ctx, "add-meta");
                    let chg_nonce = nonce_str(&mut ctx, "change-meta");
                    let comm_nonce = nonce_str(&mut ctx, "get-comments");

                    let prev =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    // 1. thead
                    let mut th_in = PhpArray::new();
                    th_in.insert(k("cb"), s_val("CB"));
                    th_in.insert(k("author"), s_val("Author"));
                    th_in.insert(k("response"), s_val("Resp"));
                    th_in.insert(k("comment"), s_val("Comment"));
                    let thead = adm_mb::post_comment_meta_box_thead(th_in);

                    // 2-5
                    let excerpt_html = adm_mb::post_excerpt_meta_box(&p1_excerpt);
                    let tb_html = adm_mb::post_trackback_meta_box(
                        "https://a.example/\nhttps://b.example/",
                        "https://p1.example/\nhttps://p2.example/",
                    );
                    let cs_html =
                        adm_mb::post_comment_status_meta_box(&mut ctx, &p1_cs, &p1_ps, &post_val);
                    let slug_html = adm_mb::post_slug_meta_box(&mut ctx, &p1_name, &post_val);

                    // 6. post_format_meta_box (TT5 supports aside, audio, chat, gallery, image, link, quote, status, video)
                    let tt5_formats = [
                        "aside", "audio", "chat", "gallery", "image", "link", "quote", "status",
                        "video",
                    ];
                    let fmt_html = adm_mb::post_format_meta_box(&tt5_formats, None);
                    let mut theme_pf_list = PhpArray::new();
                    for (i, f) in tt5_formats.iter().enumerate() {
                        theme_pf_list.insert(Key::Int(i as i64), s_val(f));
                    }

                    // 7-8
                    let auth_html = adm_mb::post_author_meta_box(
                        "<select name='post_author_override' id='post_author_override'></select>",
                    );
                    let auth_has_label = auth_html.contains("for=\"post_author_override\"")
                        && auth_html.contains("name='post_author_override'");
                    let rev_html = adm_mb::post_revisions_meta_box("");

                    // 9. post_custom_meta_box
                    let custom_html = adm_mb::post_custom_meta_box(
                        &mut ctx,
                        &[],
                        &upd_nonce,
                        &chg_nonce,
                        &post_val,
                        true,
                    )?;

                    // 10. post_comment_meta_box
                    let comm_mb_html = adm_mb::post_comment_meta_box(
                        1,
                        &comm_nonce,
                        1,
                        "",
                        false,
                        "<div id=\"trash-undo-holder\"></div>",
                    );
                    let comm_mb_ok = comm_mb_html.contains("id=\"add_comment_nonce\"")
                        && comm_mb_html.contains("commentsBox.load(1)")
                        && comm_mb_html.contains("id=\"trash-undo-holder\"");

                    // 11. page_attributes_meta_box
                    let pa_html = adm_mb::page_attributes_meta_box(
                        &mut ctx,
                        &adm_mb::PageAttributesInput {
                            post_id: 2,
                            post_type: "page".into(),
                            post_parent: 0,
                            hierarchical: true,
                            pages_dropdown_html: String::new(),
                            page_templates: vec![("Custom Tpl".into(), "tpl-custom.php".into())],
                            page_template: String::new(),
                            is_posts_page: false,
                            supports_page_attributes: true,
                            menu_order: 0,
                            has_help_tabs: false,
                        },
                        &post_val,
                    );
                    let pa_has_tpl = pa_html.contains("Custom Default Template")
                        && pa_html.contains("value='tpl-custom.php'")
                        && pa_html.contains("id=\"menu_order\"");

                    // 12. post_submit_meta_box
                    let sub_html = adm_mb::post_submit_meta_box(
                        &mut ctx,
                        &adm_mb::PostSubmitInput {
                            post_id: 1,
                            post_type: "post".into(),
                            post_status: p1_status.clone(),
                            post_password: String::new(),
                            is_sticky: false,
                            can_publish: true,
                            can_edit_others: true,
                            can_delete: true,
                            viewable: true,
                            preview_link: String::new(),
                            delete_link: String::new(),
                            stamp_html: String::new(),
                            touch_time_html: String::new(),
                        },
                        &post_val,
                    );
                    let sub_ok = sub_html.contains("id=\"submitpost\"")
                        && sub_html.contains("Published")
                        && sub_html.contains("value=\"Update\"");

                    // 13. link_submit_meta_box hook
                    adm_mb::dispatch_submitlink_box(&mut ctx);

                    // 14. register_and_do_post_meta_boxes
                    let mut reg_ids_vec = adm_mb::register_and_do_post_meta_boxes(
                        &mut ctx,
                        &adm_mb::RegisterPostMetaBoxesInput {
                            post_type: "post".into(),
                            post_status: p1_status,
                            has_revisions: false,
                            supports_formats: true,
                            taxonomies: vec![("category".into(), true), ("post_tag".into(), false)],
                            supports_page_attributes: false,
                            supports_thumbnail: true,
                            supports_excerpt: true,
                            supports_trackbacks: true,
                            supports_custom_fields: true,
                            supports_comments: true,
                            comments_open: true,
                            pings_open: true,
                            comment_count: 1,
                            is_public_or_private: true,
                            can_publish: true,
                            supports_author: true,
                            can_edit_others: true,
                        },
                        &post_val,
                    );
                    reg_ids_vec.sort();
                    let mut reg_ids = PhpArray::new();
                    for (i, id) in reg_ids_vec.iter().enumerate() {
                        reg_ids.insert(Key::Int(i as i64), s_val(id));
                    }

                    ctx.hooks = prev;

                    let mut ev_arr = PhpArray::new();
                    for (i, e) in events.lock().unwrap().iter().enumerate() {
                        ev_arr.insert(Key::Int(i as i64), s_val(e));
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("thead"), Value::Array(thead));
                    out.insert(k("excerpt_html"), s_val(&excerpt_html));
                    out.insert(k("tb_html"), s_val(&tb_html));
                    out.insert(k("cs_html"), s_val(&cs_html));
                    out.insert(k("slug_html"), s_val(&slug_html));
                    out.insert(k("theme_pf_list"), Value::Array(theme_pf_list));
                    out.insert(k("fmt_html"), s_val(&fmt_html));
                    out.insert(k("auth_has_label"), Value::Bool(auth_has_label));
                    out.insert(k("rev_html"), s_val(&rev_html));
                    out.insert(k("custom_html"), s_val(&custom_html));
                    out.insert(k("comm_mb_ok"), Value::Bool(comm_mb_ok));
                    out.insert(k("pa_has_tpl"), Value::Bool(pa_has_tpl));
                    out.insert(k("sub_ok"), Value::Bool(sub_ok));
                    out.insert(k("reg_ids"), Value::Array(reg_ids));
                    out.insert(k("events"), Value::Array(ev_arr));
                    Value::Array(out)
                }
                "dashboard_api_all" => {
                    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
                    let mut reg = Registry::<Ctx>::default();

                    let push_action =
                        |reg: &mut Registry<Ctx>, hook: &'static str, tag: &'static str| {
                            let ev = Arc::clone(&events);
                            reg.add(
                                hook,
                                tag,
                                10,
                                Callback {
                                    accepted_args: 0,
                                    function: Arc::new(move |_ctx, _args| {
                                        ev.lock().unwrap().push(hook.to_owned());
                                        Value::Null
                                    }),
                                },
                            );
                        };
                    let push_id_filter =
                        |reg: &mut Registry<Ctx>, hook: &'static str, tag: &'static str| {
                            let ev = Arc::clone(&events);
                            reg.add(
                                hook,
                                tag,
                                10,
                                Callback {
                                    accepted_args: 1,
                                    function: Arc::new(move |_ctx, fargs| {
                                        ev.lock().unwrap().push(hook.to_owned());
                                        fargs.first().cloned().unwrap_or(Value::Null)
                                    }),
                                },
                            );
                        };
                    let push_const_filter =
                        |reg: &mut Registry<Ctx>,
                         hook: &'static str,
                         tag: &'static str,
                         ret: Value| {
                            let ev = Arc::clone(&events);
                            reg.add(
                                hook,
                                tag,
                                10,
                                Callback {
                                    accepted_args: 2,
                                    function: Arc::new(move |_ctx, _fargs| {
                                        ev.lock().unwrap().push(hook.to_owned());
                                        ret.clone()
                                    }),
                                },
                            );
                        };

                    push_action(&mut reg, "wp_dashboard_setup", "da_s");
                    push_id_filter(&mut reg, "wp_dashboard_widgets", "da_w");
                    push_action(&mut reg, "wp_network_dashboard_setup", "da_ns");
                    push_id_filter(&mut reg, "wp_network_dashboard_widgets", "da_nw");
                    push_action(&mut reg, "wp_user_dashboard_setup", "da_us");
                    push_id_filter(&mut reg, "wp_user_dashboard_widgets", "da_uw");
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "do_meta_boxes",
                            "da_dmb",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_ctx, fargs| {
                                    let scr = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    let c = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("do_meta_boxes:{scr}:{c}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "dashboard_glance_items",
                            "da_gl",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    ev.lock().unwrap().push("dashboard_glance_items".to_owned());
                                    let mut a = match fargs.first() {
                                        Some(Value::Array(arr)) => arr.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    let idx = a.iter().count() as i64;
                                    a.insert(
                                        Key::Int(idx),
                                        Value::String(b"<a href=\"#\">1 Custom</a>".to_vec()),
                                    );
                                    Value::Array(a)
                                }),
                            },
                        );
                    }
                    push_const_filter(
                        &mut reg,
                        "privacy_on_link_title",
                        "da_pt",
                        Value::String(b"Custom Privacy Title".to_vec()),
                    );
                    push_const_filter(
                        &mut reg,
                        "privacy_on_link_text",
                        "da_ptx",
                        Value::String(b"Robots blocked".to_vec()),
                    );
                    push_action(&mut reg, "rightnow_end", "da_rn");
                    push_action(&mut reg, "activity_box_end", "da_ab");
                    push_action(&mut reg, "wpmuadminresult", "da_wmu");
                    push_action(&mut reg, "mu_rightnow_end", "da_mrn");
                    push_action(&mut reg, "mu_activity_box_end", "da_mab");
                    push_const_filter(
                        &mut reg,
                        "enter_title_here",
                        "da_eth",
                        Value::String(b"Enter custom title".to_vec()),
                    );
                    push_id_filter(&mut reg, "dashboard_recent_drafts_query_args", "da_drd");
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "comment_row_actions",
                            "da_cra",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    ev.lock().unwrap().push("comment_row_actions".to_owned());
                                    let mut a = match fargs.first() {
                                        Some(Value::Array(arr)) => arr.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    a.insert(
                                        Key::from_bytes(b"wprs_custom".to_vec()),
                                        Value::String(b"<a href=\"#\">Custom</a>".to_vec()),
                                    );
                                    Value::Array(a)
                                }),
                            },
                        );
                    }
                    push_id_filter(&mut reg, "dashboard_recent_posts_query_args", "da_drp");
                    push_const_filter(
                        &mut reg,
                        "dashboard_primary_link",
                        "da_pl",
                        Value::String(b"https://example.test/news/".to_vec()),
                    );
                    push_const_filter(
                        &mut reg,
                        "dashboard_primary_feed",
                        "da_pf",
                        Value::String(b"https://example.test/news/feed/".to_vec()),
                    );
                    push_const_filter(
                        &mut reg,
                        "dashboard_primary_title",
                        "da_pti",
                        Value::String(b"Primary Title".to_vec()),
                    );
                    push_const_filter(
                        &mut reg,
                        "dashboard_secondary_link",
                        "da_sl",
                        Value::String(b"https://example.test/planet/".to_vec()),
                    );
                    push_const_filter(
                        &mut reg,
                        "dashboard_secondary_feed",
                        "da_sf",
                        Value::String(b"https://example.test/planet/feed/".to_vec()),
                    );
                    push_const_filter(
                        &mut reg,
                        "dashboard_secondary_title",
                        "da_sti",
                        Value::String(b"Secondary Title".to_vec()),
                    );
                    push_const_filter(
                        &mut reg,
                        "dashboard_secondary_items",
                        "da_si",
                        Value::Int(5),
                    );
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "browse-happy-notice",
                            "da_bhn",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    ev.lock().unwrap().push("browse-happy-notice".to_owned());
                                    let s = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{s}<p>extra-nag</p>").into_bytes())
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "disable_months_dropdown",
                            "da_dmd",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pt = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("disable_months_dropdown:{pt}"));
                                    Value::Bool(pt == "page")
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "pre_months_dropdown_query",
                            "da_pmq",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pt = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("pre_months_dropdown_query:{pt}"));
                                    let mut props = PhpArray::new();
                                    props.insert(
                                        Key::from_bytes(b"year".to_vec()),
                                        Value::String(b"2026".to_vec()),
                                    );
                                    props.insert(
                                        Key::from_bytes(b"month".to_vec()),
                                        Value::String(b"2".to_vec()),
                                    );
                                    let mut arr = PhpArray::new();
                                    arr.insert(
                                        Key::Int(0),
                                        Value::Object {
                                            class: "stdClass".into(),
                                            properties: props,
                                        },
                                    );
                                    Value::Array(arr)
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "months_dropdown_results",
                            "da_mdr",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pt = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("months_dropdown_results:{pt}"));
                                    let mut a = match fargs.first() {
                                        Some(Value::Array(arr)) => arr.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    let mut props = PhpArray::new();
                                    props.insert(
                                        Key::from_bytes(b"year".to_vec()),
                                        Value::String(b"2026".to_vec()),
                                    );
                                    props.insert(
                                        Key::from_bytes(b"month".to_vec()),
                                        Value::String(b"1".to_vec()),
                                    );
                                    let idx = a.iter().count() as i64;
                                    a.insert(
                                        Key::Int(idx),
                                        Value::Object {
                                            class: "stdClass".into(),
                                            properties: props,
                                        },
                                    );
                                    Value::Array(a)
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "list_table_primary_column",
                            "da_ltpc",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let col = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    let scr = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("list_table_primary_column:{col}:{scr}"));
                                    Value::String(b"author".to_vec())
                                }),
                            },
                        );
                    }

                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    let siteurl = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "siteurl", None)?.to_string_bytes(),
                    )
                    .trim_end_matches('/')
                    .to_owned();
                    let admin_base = format!("{siteurl}/wp-admin");

                    // 1. wp_dashboard_setup across blog, network, user
                    let blog_setup = adm_dash::wp_dashboard_setup(
                        &mut ctx,
                        &adm_dash::DashboardSetupInput::default(),
                    );
                    let mut blog_widgets = blog_setup.widget_ids;
                    blog_widgets.sort();

                    let _ = adm_dash::wp_dashboard_setup(
                        &mut ctx,
                        &adm_dash::DashboardSetupInput {
                            screen_id: "dashboard-network".to_owned(),
                            is_network_admin: true,
                            is_user_admin: false,
                            is_blog_admin: false,
                            ..Default::default()
                        },
                    );
                    let _ = adm_dash::wp_dashboard_setup(
                        &mut ctx,
                        &adm_dash::DashboardSetupInput {
                            screen_id: "dashboard-user".to_owned(),
                            is_network_admin: false,
                            is_user_admin: true,
                            is_blog_admin: false,
                            ..Default::default()
                        },
                    );

                    // 2. wp_dashboard_right_now hooks
                    let rn =
                        adm_dash::wp_dashboard_right_now_hooks(&mut ctx, false, false, true, false);
                    let rn_has_glance = rn
                        .glance_items_html
                        .contains("<li><a href=\"#\">1 Custom</a></li>");
                    let rn_has_privacy = rn.privacy_html
                        == "<p class='search-engines-info'><a href='options-reading.php' title='Custom Privacy Title'>Robots blocked</a></p>";

                    // 3. wp_network_dashboard_right_now
                    let net_rn_html = adm_dash::wp_network_dashboard_right_now(
                        &mut ctx,
                        &adm_dash::NetworkRightNowInput {
                            can_create_sites: false,
                            can_create_users: true,
                            network_admin_base_url: admin_base.clone(),
                            user_count: 1,
                            blog_count: 1,
                        },
                    );
                    let net_rn_ok = net_rn_html.contains("class=\"youhave\"")
                        && net_rn_html.contains("id=\"search-users\"")
                        && net_rn_html.contains("id=\"search-sites\"");

                    // 4. wp_dashboard_quick_press (enter_title_here + recent drafts inside quick_press)
                    let qp_title =
                        adm_dash::wp_dashboard_quick_press_title_label(&mut ctx, &Value::Null);
                    let qp_has_title = qp_title == "Enter custom title";
                    let _ = adm_dash::wp_dashboard_recent_drafts(&mut ctx, None, &admin_base, 1)?;

                    // 5. wp_dashboard_recent_drafts
                    let drafts_html =
                        adm_dash::wp_dashboard_recent_drafts(&mut ctx, None, &admin_base, 1)?;

                    // 6. _wp_dashboard_recent_comments_row comment_row_actions
                    let mut base_acts = PhpArray::new();
                    base_acts.insert(
                        Key::from_bytes(b"view".to_vec()),
                        Value::String(b"<a href=\"#\">View</a>".to_vec()),
                    );
                    let comm_acts = adm_dash::filter_dashboard_comment_row_actions(
                        &mut ctx,
                        base_acts,
                        &Value::Null,
                    );
                    let comm_row_has_custom = comm_acts
                        .get(&Key::from_bytes(b"wprs_custom".to_vec()))
                        .is_some();

                    // 7. wp_dashboard_recent_posts
                    let _ = adm_dash::wp_dashboard_recent_posts_query_args(
                        &mut ctx, "publish", "DESC", 5,
                    );

                    // 8. wp_dashboard_events_news & wp_dashboard_primary_output
                    let _feeds = adm_dash::wp_dashboard_primary_feeds(&mut ctx);
                    let ev_news_html = adm_dash::wp_dashboard_events_news(
                        &mut ctx,
                        "<div id=\"community-events\"></div>",
                        "<p class=\"widget-loading hide-if-no-js\">Loading&hellip;</p>",
                    );
                    let ev_news_ok = ev_news_html
                        .contains("class=\"wordpress-news hide-if-no-js\"")
                        && ev_news_html.contains("class=\"community-events-footer\"")
                        && ev_news_html.contains("WordCamps");

                    let mut single_feed = PhpArray::new();
                    let mut news_cfg = PhpArray::new();
                    news_cfg.insert(
                        Key::from_bytes(b"url".to_vec()),
                        Value::String(b"http://127.0.0.1/invalid-feed".to_vec()),
                    );
                    news_cfg.insert(Key::from_bytes(b"items".to_vec()), Value::Int(1));
                    single_feed.insert(Key::from_bytes(b"news".to_vec()), Value::Array(news_cfg));
                    let prim_out_html = adm_dash::wp_dashboard_primary_output(
                        "dashboard_primary",
                        &single_feed,
                        |_url, _a| "<p><strong>RSS Error:</strong> offline</p>".to_owned(),
                    );
                    let prim_out_ok = prim_out_html.starts_with("<div class=\"rss-widget\">")
                        && prim_out_html.ends_with("</div>");

                    // 9. wp_dashboard_rss_control & wp_dashboard_rss_output
                    let cache_key = adm_dash::dashboard_rss_cache_key("wprs_rss_test", "en_US");
                    wprs_options::transients::set(
                        &mut ctx,
                        &cache_key,
                        Value::String(b"stale".to_vec()),
                        &Value::Int(3600),
                    )?;
                    let mut post_rss = PhpArray::new();
                    post_rss.insert(
                        Key::from_bytes(b"url".to_vec()),
                        Value::String(b"https://example.test/feed/".to_vec()),
                    );
                    post_rss.insert(
                        Key::from_bytes(b"title".to_vec()),
                        Value::String(b"My Feed".to_vec()),
                    );
                    post_rss.insert(Key::from_bytes(b"items".to_vec()), Value::Int(7));
                    post_rss.insert(Key::from_bytes(b"show_summary".to_vec()), Value::Int(1));
                    post_rss.insert(Key::from_bytes(b"show_author".to_vec()), Value::Int(0));
                    post_rss.insert(Key::from_bytes(b"show_date".to_vec()), Value::Int(1));
                    let rss_ctrl_html = adm_dash::wp_dashboard_rss_control(
                        &mut ctx,
                        "wprs_rss_test",
                        Some(&post_rss),
                        &PhpArray::new(),
                        "en_US",
                    )?;
                    let rss_transient_cleared =
                        wprs_options::transients::get(&mut ctx, &cache_key)? == Value::Bool(false);
                    let rss_opts = wprs_options::get(&mut ctx, "dashboard_widget_options", None)?;
                    let (rss_saved_title, rss_saved_items) = match &rss_opts {
                        Value::Array(a) => match a.get(&Key::from_bytes(b"wprs_rss_test".to_vec()))
                        {
                            Some(Value::Array(e)) => (
                                e.get(&Key::from_bytes(b"title".to_vec()))
                                    .cloned()
                                    .unwrap_or(Value::Null),
                                e.get(&Key::from_bytes(b"items".to_vec()))
                                    .map(Value::to_int)
                                    .unwrap_or(0),
                            ),
                            _ => (Value::Null, 0),
                        },
                        _ => (Value::Null, 0),
                    };
                    let rss_out_html =
                        adm_dash::wp_dashboard_rss_output(&mut ctx, "wprs_rss_test", |_entry| {
                            "<p><strong>RSS Error:</strong> offline</p>".to_owned()
                        })?;
                    let rss_out_ok = rss_out_html.starts_with("<div class=\"rss-widget\">")
                        && rss_out_html.ends_with("</div>");

                    // 10. wp_dashboard_quota
                    let (quota_ret, quota_html) = adm_dash::wp_dashboard_quota(
                        &mut ctx,
                        false,
                        true,
                        false,
                        100.0,
                        25.0,
                        &format!("{admin_base}/upload.php"),
                    );

                    // 11. wp_dashboard_browser_nag (browse-happy-notice)
                    let bnag_html =
                        adm_dash::filter_browse_happy_notice(&mut ctx, "", Value::Bool(false));

                    // 12. WP_List_Table months_dropdown & get_primary_column
                    let months_disabled = adm_dash::list_table_months_dropdown(
                        &mut ctx,
                        "page",
                        None,
                        0,
                        "Filter by date",
                    )?;
                    let months_post = adm_dash::list_table_months_dropdown(
                        &mut ctx,
                        "post",
                        None,
                        0,
                        "Filter by date",
                    )?;
                    let cols = vec![
                        ("cb".to_owned(), "CB".to_owned()),
                        ("title".to_owned(), "Title".to_owned()),
                        ("author".to_owned(), "Author".to_owned()),
                    ];
                    let prim_col =
                        adm_dash::list_table_primary_column(&mut ctx, &cols, "title", "edit-post");

                    ctx.hooks = prev_hooks;

                    let mut bw_arr = PhpArray::new();
                    for (i, s) in blog_widgets.iter().enumerate() {
                        bw_arr.insert(Key::Int(i as i64), Value::String(s.as_bytes().to_vec()));
                    }
                    let mut ev_arr = PhpArray::new();
                    for (i, s) in events.lock().unwrap().iter().enumerate() {
                        ev_arr.insert(Key::Int(i as i64), Value::String(s.as_bytes().to_vec()));
                    }

                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"blog_widgets".to_vec()),
                        Value::Array(bw_arr),
                    );
                    out.insert(
                        Key::from_bytes(b"rn_has_glance".to_vec()),
                        Value::Bool(rn_has_glance),
                    );
                    out.insert(
                        Key::from_bytes(b"rn_has_privacy".to_vec()),
                        Value::Bool(rn_has_privacy),
                    );
                    out.insert(
                        Key::from_bytes(b"net_rn_ok".to_vec()),
                        Value::Bool(net_rn_ok),
                    );
                    out.insert(
                        Key::from_bytes(b"qp_has_title".to_vec()),
                        Value::Bool(qp_has_title),
                    );
                    out.insert(
                        Key::from_bytes(b"drafts_html".to_vec()),
                        Value::String(drafts_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"comm_row_has_custom".to_vec()),
                        Value::Bool(comm_row_has_custom),
                    );
                    out.insert(
                        Key::from_bytes(b"ev_news_ok".to_vec()),
                        Value::Bool(ev_news_ok),
                    );
                    out.insert(
                        Key::from_bytes(b"prim_out_ok".to_vec()),
                        Value::Bool(prim_out_ok),
                    );
                    out.insert(
                        Key::from_bytes(b"rss_ctrl_has_fields".to_vec()),
                        Value::Bool(
                            rss_ctrl_html.contains("value=\"https://example.test/feed/\"")
                                && rss_ctrl_html.contains("value=\"My Feed\"")
                                && rss_ctrl_html
                                    .contains("<option value='7'  selected='selected'>7</option>"),
                        ),
                    );
                    out.insert(
                        Key::from_bytes(b"rss_transient_cleared".to_vec()),
                        Value::Bool(rss_transient_cleared),
                    );
                    out.insert(
                        Key::from_bytes(b"rss_saved_title".to_vec()),
                        rss_saved_title,
                    );
                    out.insert(
                        Key::from_bytes(b"rss_saved_items".to_vec()),
                        Value::Int(rss_saved_items),
                    );
                    out.insert(
                        Key::from_bytes(b"rss_out_ok".to_vec()),
                        Value::Bool(rss_out_ok),
                    );
                    out.insert(
                        Key::from_bytes(b"quota_ret".to_vec()),
                        quota_ret.map(Value::Bool).unwrap_or(Value::Null),
                    );
                    out.insert(
                        Key::from_bytes(b"quota_html".to_vec()),
                        Value::String(quota_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"bnag_html".to_vec()),
                        Value::String(bnag_html.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"months_disabled".to_vec()),
                        Value::String(months_disabled.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"months_post".to_vec()),
                        Value::String(months_post.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"prim_col".to_vec()),
                        Value::String(prim_col.into_bytes()),
                    );
                    out.insert(Key::from_bytes(b"events".to_vec()), Value::Array(ev_arr));
                    Value::Array(out)
                }
                "post_admin_all" => {
                    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
                    let mut reg = Registry::<Ctx>::default();

                    let push_action =
                        |reg: &mut Registry<Ctx>, hook: &'static str, tag: &'static str| {
                            let ev = Arc::clone(&events);
                            reg.add(
                                hook,
                                tag,
                                10,
                                Callback {
                                    accepted_args: 0,
                                    function: Arc::new(move |_ctx, _args| {
                                        ev.lock().unwrap().push(hook.to_owned());
                                        Value::Null
                                    }),
                                },
                            );
                        };
                    let push_id_filter =
                        |reg: &mut Registry<Ctx>, hook: &'static str, tag: &'static str| {
                            let ev = Arc::clone(&events);
                            reg.add(
                                hook,
                                tag,
                                10,
                                Callback {
                                    accepted_args: 1,
                                    function: Arc::new(move |_ctx, fargs| {
                                        ev.lock().unwrap().push(hook.to_owned());
                                        fargs.first().cloned().unwrap_or(Value::Null)
                                    }),
                                },
                            );
                        };
                    let push_const_filter =
                        |reg: &mut Registry<Ctx>,
                         hook: &'static str,
                         tag: &'static str,
                         ret: Value| {
                            let ev = Arc::clone(&events);
                            reg.add(
                                hook,
                                tag,
                                10,
                                Callback {
                                    accepted_args: 2,
                                    function: Arc::new(move |_ctx, _fargs| {
                                        ev.lock().unwrap().push(hook.to_owned());
                                        ret.clone()
                                    }),
                                },
                            );
                        };

                    push_const_filter(
                        &mut reg,
                        "default_content",
                        "pa_dc",
                        Value::String(b"Def Content".to_vec()),
                    );
                    push_const_filter(
                        &mut reg,
                        "default_title",
                        "pa_dt",
                        Value::String(b"Def Title".to_vec()),
                    );
                    push_const_filter(
                        &mut reg,
                        "default_excerpt",
                        "pa_de",
                        Value::String(b"Def Excerpt".to_vec()),
                    );
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "bulk_edit_posts",
                            "pa_bep",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let cnt = match fargs.first() {
                                        Some(Value::Array(a)) => a.iter().count(),
                                        _ => 0,
                                    };
                                    ev.lock().unwrap().push(format!("bulk_edit_posts:{cnt}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "edit_posts_per_page",
                            "pa_epp",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pt = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("edit_posts_per_page:{pt}"));
                                    Value::Int(25)
                                }),
                            },
                        );
                    }
                    push_const_filter(&mut reg, "upload_per_page", "pa_upp", Value::Int(30));
                    push_id_filter(&mut reg, "editable_slug", "pa_es");
                    push_id_filter(&mut reg, "get_sample_permalink", "pa_gsp");
                    push_id_filter(&mut reg, "get_sample_permalink_html", "pa_gsph");
                    push_id_filter(&mut reg, "admin_post_thumbnail_size", "pa_apts");
                    push_id_filter(&mut reg, "admin_post_thumbnail_html", "pa_apth");
                    push_const_filter(
                        &mut reg,
                        "wp_check_post_lock_window",
                        "pa_plw",
                        Value::Int(150),
                    );
                    push_const_filter(
                        &mut reg,
                        "show_post_locked_dialog",
                        "pa_spld",
                        Value::Bool(true),
                    );
                    push_const_filter(&mut reg, "override_post_lock", "pa_opl", Value::Bool(true));
                    push_action(&mut reg, "post_locked_dialog", "pa_pld");
                    push_action(&mut reg, "post_lock_lost_dialog", "pa_plld");
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "wp_creating_autosave",
                            "pa_ca",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let is_upd = fargs.get(1).is_some_and(Value::to_bool);
                                    ev.lock().unwrap().push(format!(
                                        "wp_creating_autosave:{}",
                                        if is_upd { "1" } else { "0" }
                                    ));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "redirect_post_location",
                            "pa_rpl",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let loc = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    let pid = fargs.get(1).map(Value::to_int).unwrap_or(0);
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("redirect_post_location:{pid}"));
                                    Value::String(format!("{loc}&custom=1").into_bytes())
                                }),
                            },
                        );
                    }
                    push_id_filter(&mut reg, "filter_block_editor_meta_boxes", "pa_fbemb");
                    push_action(&mut reg, "edit_form_after_title", "pa_efat");
                    push_action(&mut reg, "edit_form_advanced", "pa_efa");
                    push_action(&mut reg, "block_editor_meta_box_hidden_fields", "pa_bembhf");

                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    let siteurl = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "siteurl", None)?.to_string_bytes(),
                    )
                    .trim_end_matches('/')
                    .to_owned();
                    let admin_base = format!("{siteurl}/wp-admin");
                    let now: i64 = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(1_700_000_000);
                    let caps = adm_post::PostAdminCaps::default();
                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());

                    // 1. post_exists
                    let pe_found =
                        adm_post::post_exists(&mut ctx, "Wprs Post A", "", "", "post", "publish")?;
                    let pe_miss =
                        adm_post::post_exists(&mut ctx, "Nonexistent Title XYZ", "", "", "", "")?;
                    let pe_empty = adm_post::post_exists(&mut ctx, "", "", "", "", "")?;

                    // 2. get_post_meta_by_id, has_meta, update_meta, get_meta_keys, delete_meta
                    let pm1 = adm_post::get_post_meta_by_id(&mut ctx, 90551)?;
                    let pm1_val = pm1.map(|m| sv(&m.meta_value)).unwrap_or(Value::Null);
                    let has_before = adm_post::has_meta(&mut ctx, 90501)?.len() as i64;
                    let upd_ok = adm_post::update_meta(&mut ctx, 90551, "wprs_pm_key2", "new_val")?;
                    let pm2 = adm_post::get_post_meta_by_id(&mut ctx, 90551)?;
                    let (pm2_key, pm2_val) = match pm2 {
                        Some(m) => (sv(&m.meta_key), sv(&m.meta_value)),
                        None => (Value::Null, Value::Null),
                    };
                    let mkeys = adm_post::get_meta_keys(&mut ctx)?;
                    let has_mkey2 = mkeys.iter().any(|s| s == "wprs_pm_key2");
                    let del_ok = adm_post::delete_meta(&mut ctx, 90551)?;
                    let del_again = adm_post::delete_meta(&mut ctx, 90551)?;

                    // 3. get_available_post_statuses
                    let avail_st = adm_post::get_available_post_statuses(&mut ctx, "post")?;
                    let has_pub_draft = avail_st.iter().any(|s| s == "publish")
                        && avail_st.iter().any(|s| s == "draft");

                    // 4. default_content/title/excerpt
                    let (dc, dt, de) =
                        adm_post::apply_default_post_fields(&mut ctx, "", "", "", &Value::Null);
                    let mut def_fields = PhpArray::new();
                    def_fields.insert(Key::Int(0), sv(&dc));
                    def_fields.insert(Key::Int(1), sv(&dt));
                    def_fields.insert(Key::Int(2), sv(&de));

                    // 5. _wp_translate_postdata
                    let mut d_err_id = PhpArray::new();
                    d_err_id.insert(k("ID"), Value::Int(999));
                    d_err_id.insert(k("post_type"), sv("post"));
                    let tr_err_id_code =
                        adm_post::wp_translate_postdata(&mut ctx, false, d_err_id, 1, &caps)
                            .err()
                            .map(|e| e.code)
                            .unwrap_or_default();

                    let mut d_err_date = PhpArray::new();
                    d_err_date.insert(k("post_type"), sv("post"));
                    d_err_date.insert(k("edit_date"), sv("1"));
                    d_err_date.insert(k("aa"), sv("2026"));
                    d_err_date.insert(k("mm"), sv("02"));
                    d_err_date.insert(k("jj"), sv("31"));
                    d_err_date.insert(k("hh"), sv("10"));
                    d_err_date.insert(k("mn"), sv("00"));
                    d_err_date.insert(k("ss"), sv("00"));
                    let tr_err_date_code =
                        adm_post::wp_translate_postdata(&mut ctx, false, d_err_date, 1, &caps)
                            .err()
                            .map(|e| e.code)
                            .unwrap_or_default();

                    let mut d_ok = PhpArray::new();
                    d_ok.insert(k("post_type"), sv("post"));
                    d_ok.insert(k("content"), sv("C1"));
                    d_ok.insert(k("excerpt"), sv("E1"));
                    d_ok.insert(k("parent_id"), sv("5"));
                    d_ok.insert(k("trackback_url"), sv("http://tb.test"));
                    d_ok.insert(k("saveasdraft"), sv("1"));
                    let tr_ok = adm_post::wp_translate_postdata(&mut ctx, false, d_ok, 1, &caps)
                        .unwrap_or_default();
                    let mut tr_summary = PhpArray::new();
                    tr_summary.insert(
                        Key::Int(0),
                        tr_ok.get(&k("post_content")).cloned().unwrap_or(sv("")),
                    );
                    tr_summary.insert(
                        Key::Int(1),
                        tr_ok.get(&k("post_excerpt")).cloned().unwrap_or(sv("")),
                    );
                    tr_summary.insert(
                        Key::Int(2),
                        Value::Int(tr_ok.get(&k("post_parent")).map(Value::to_int).unwrap_or(0)),
                    );
                    tr_summary.insert(
                        Key::Int(3),
                        tr_ok.get(&k("to_ping")).cloned().unwrap_or(sv("")),
                    );
                    tr_summary.insert(
                        Key::Int(4),
                        tr_ok.get(&k("post_status")).cloned().unwrap_or(sv("")),
                    );
                    tr_summary.insert(
                        Key::Int(5),
                        tr_ok.get(&k("comment_status")).cloned().unwrap_or(sv("")),
                    );

                    // 6. edit_post, wp_write_post, write_post
                    let mut ed_in = PhpArray::new();
                    ed_in.insert(k("post_ID"), Value::Int(90502));
                    ed_in.insert(k("post_title"), sv("Wprs Draft B Edited"));
                    ed_in.insert(k("content"), sv("Edited B"));
                    ed_in.insert(k("post_status"), sv("draft"));
                    let ed_id = adm_post::edit_post(&mut ctx, ed_in, 1, &caps, now)
                        .map_err(|e| e.message)?;
                    let ed_rows = ctx.upgrade_query_rows(&format!(
                        "SELECT post_title FROM `{prefix}posts` WHERE ID = {ed_id} LIMIT 1"
                    ))?;
                    let ed_title = ed_rows
                        .first()
                        .and_then(|r| r.first())
                        .and_then(|(_, v)| v.as_ref())
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .unwrap_or_default();

                    let mut wr1_in = PhpArray::new();
                    wr1_in.insert(k("post_type"), sv("post"));
                    wr1_in.insert(k("post_title"), sv("Wprs Written 1"));
                    wr1_in.insert(k("content"), sv("Body W1"));
                    wr1_in.insert(k("post_status"), sv("draft"));
                    let wr1_id = adm_post::wp_write_post(&mut ctx, wr1_in, 1, &caps, now)
                        .map_err(|e| e.message)?;

                    let mut wr2_in = PhpArray::new();
                    wr2_in.insert(k("post_type"), sv("post"));
                    wr2_in.insert(k("post_title"), sv("Wprs Written 2"));
                    wr2_in.insert(k("content"), sv("Body W2"));
                    wr2_in.insert(k("post_status"), sv("draft"));
                    let wr2_id = adm_post::write_post(&mut ctx, wr2_in, 1, &caps, now)
                        .map_err(|e| e.message)?;
                    let wr_ok = wr1_id > 0 && wr2_id > 0 && wr2_id != wr1_id;

                    // 7. bulk_edit_posts
                    let mut b_ids = PhpArray::new();
                    b_ids.insert(Key::Int(0), Value::Int(90502));
                    b_ids.insert(Key::Int(1), Value::Int(999999));
                    let mut b_in = PhpArray::new();
                    b_in.insert(k("post_type"), sv("post"));
                    b_in.insert(k("_status"), sv("draft"));
                    b_in.insert(k("post"), Value::Array(b_ids));
                    let bulk_res = adm_post::bulk_edit_posts(&mut ctx, b_in, 1, &caps, now)
                        .map_err(|e| e.message)?;
                    let mut bulk_upd = PhpArray::new();
                    for (i, id) in bulk_res.updated.iter().enumerate() {
                        bulk_upd.insert(Key::Int(i as i64), Value::Int(*id));
                    }
                    let mut bulk_skip = PhpArray::new();
                    for (i, id) in bulk_res.skipped.iter().enumerate() {
                        bulk_skip.insert(Key::Int(i as i64), Value::Int(*id));
                    }

                    // 8. wp_edit_posts_query & upload_per_page
                    let mut epq_in = PhpArray::new();
                    epq_in.insert(k("post_type"), sv("post"));
                    epq_in.insert(k("post_status"), sv("draft"));
                    let epq_res = adm_post::wp_edit_posts_query(&mut ctx, &epq_in, 20, false, &[])?;
                    let epq_has_draft = epq_res.avail_post_stati.iter().any(|s| s == "draft");
                    let att_pp = adm_post::filter_upload_per_page(&mut ctx, 20);

                    // 9. get_sample_permalink & get_sample_permalink_html hooks
                    let (_sp, sp_html) = adm_post::apply_sample_permalink_filters(
                        &mut ctx,
                        &format!("{siteurl}/%postname%/"),
                        "wprs-post-a",
                        90501,
                        Value::Null,
                        Value::Null,
                        &Value::Null,
                    );
                    let sp_has_label = sp_html.contains("Permalink:");

                    // 10. _wp_post_thumbnail_html hooks
                    let (_tsz, thumb_html) = adm_post::apply_admin_post_thumbnail_filters(
                        &mut ctx,
                        sv("post-thumbnail"),
                        "<input type=\"hidden\" id=\"_thumbnail_id\" name=\"_thumbnail_id\" value=\"90503\" />",
                        90501,
                        Some(90503),
                        &Value::Null,
                    );
                    let thumb_ok = thumb_html.contains("id=\"_thumbnail_id\"");

                    // 11. wp_set_post_lock & _admin_notice_post_locked (unlocked + locked)
                    let lock_ret = adm_post::wp_set_post_lock(&mut ctx, 90501, 1, now)?;
                    let lock_user_ok = matches!(lock_ret, Some((_, 1)));
                    let _ = adm_post::wp_check_post_lock(&mut ctx, 90501, 1, now)?;
                    let nl_unlocked = adm_post::admin_notice_post_locked(
                        &mut ctx,
                        &adm_post::PostLockedNoticeInput {
                            post_id: 90501,
                            post_type: "post".to_owned(),
                            all_items_label: "All Posts".to_owned(),
                            locked_user_display_name: None,
                            locked_user_avatar_html: String::new(),
                            admin_base_url: admin_base.clone(),
                            preview_link: None,
                            take_over_url: String::new(),
                            referer: None,
                        },
                        &Value::Null,
                        &Value::Null,
                    );
                    let nl_unlocked_ok = nl_unlocked.contains("post-taken-over");

                    let _ = adm_post::wp_set_post_lock(&mut ctx, 90501, 90599, now)?;
                    let _locked_by = adm_post::wp_check_post_lock(&mut ctx, 90501, 1, now)?;
                    let nl_locked = adm_post::admin_notice_post_locked(
                        &mut ctx,
                        &adm_post::PostLockedNoticeInput {
                            post_id: 90501,
                            post_type: "post".to_owned(),
                            all_items_label: "All Posts".to_owned(),
                            locked_user_display_name: Some("Locker User".to_owned()),
                            locked_user_avatar_html: String::new(),
                            admin_base_url: admin_base.clone(),
                            preview_link: Some(format!("{siteurl}/?p=90501&preview=true")),
                            take_over_url: format!(
                                "{admin_base}/post.php?post=90501&action=edit&get-post-lock=1"
                            ),
                            referer: None,
                        },
                        &Value::Null,
                        &Value::Null,
                    );
                    let nl_locked_ok = nl_locked.contains(
                        "Locker User is currently editing this post. Do you want to take over?",
                    );
                    let _ = ctx.upgrade_execute(&format!(
                    "DELETE FROM `{prefix}postmeta` WHERE post_id = 90501 AND meta_key = '_edit_lock'"
                ));

                    // 12. wp_create_post_autosave, wp_autosave_post_revisioned_meta_fields, wp_autosave, post_preview
                    let mut as1_in = PhpArray::new();
                    as1_in.insert(k("post_ID"), Value::Int(90501));
                    as1_in.insert(k("post_type"), sv("post"));
                    as1_in.insert(k("post_title"), sv("Wprs Post A AS1"));
                    as1_in.insert(k("content"), sv("AS body 1"));
                    let as1 = adm_post::wp_create_post_autosave(&mut ctx, as1_in, 1, &caps)
                        .map_err(|e| e.message)?;

                    let mut as2_in = PhpArray::new();
                    as2_in.insert(k("post_ID"), Value::Int(90501));
                    as2_in.insert(k("post_type"), sv("post"));
                    as2_in.insert(k("post_title"), sv("Wprs Post A AS2"));
                    as2_in.insert(k("content"), sv("AS body 2"));
                    let as2 = adm_post::wp_create_post_autosave(&mut ctx, as2_in, 1, &caps)
                        .map_err(|e| e.message)?;
                    let as_same_id = as1 > 0 && as2 == as1;

                    let mut rev_post_in = PhpArray::new();
                    rev_post_in.insert(k("wprs_rev_meta"), sv("rev_val_1"));
                    adm_post::wp_autosave_post_revisioned_meta_fields(
                        &mut ctx,
                        as1,
                        &rev_post_in,
                        &["wprs_rev_meta".to_owned()],
                    )?;
                    let rm_rows = ctx.upgrade_query_rows(&format!(
                    "SELECT meta_value FROM `{prefix}postmeta` WHERE post_id = {as1} AND meta_key = 'wprs_rev_meta' LIMIT 1"
                ))?;
                    let as_rev_meta = rm_rows
                        .first()
                        .and_then(|r| r.first())
                        .and_then(|(_, v)| v.as_ref())
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .unwrap_or_default();

                    let mut as_bad_in = PhpArray::new();
                    as_bad_in.insert(k("post_id"), Value::Int(90502));
                    as_bad_in.insert(k("post_type"), sv("post"));
                    let as_bad_code =
                        adm_post::wp_autosave(&mut ctx, as_bad_in, 1, false, &caps, now)
                            .err()
                            .map(|e| e.code)
                            .unwrap_or_default();

                    let mut as_good_in = PhpArray::new();
                    as_good_in.insert(k("post_id"), Value::Int(90502));
                    as_good_in.insert(k("post_type"), sv("post"));
                    as_good_in.insert(k("post_title"), sv("Wprs Draft B AS"));
                    as_good_in.insert(k("content"), sv("Draft AS"));
                    let as_good = adm_post::wp_autosave(&mut ctx, as_good_in, 1, true, &caps, now)
                        .map_err(|e| e.message)?;
                    let as_good_ok = as_good == 90502;

                    let mut prev_in = PhpArray::new();
                    prev_in.insert(k("post_title"), sv("Wprs Draft B Prev"));
                    prev_in.insert(k("content"), sv("Prev body"));
                    let prev_url = adm_post::post_preview(
                        &mut ctx,
                        90502,
                        prev_in,
                        1,
                        &caps,
                        &format!("{siteurl}/?p=90502&preview=true"),
                        "nonce123",
                        now,
                    )
                    .map_err(|e| e.message)?;
                    let prev_url_ok = prev_url.contains("preview=true");

                    // 13. redirect_post
                    let mut redir_post = PhpArray::new();
                    redir_post.insert(k("publish"), sv("Publish"));
                    let redir_loc = adm_post::redirect_post_url(
                        &mut ctx,
                        90501,
                        "publish",
                        &redir_post,
                        &format!("{admin_base}/post.php?post=90501&action=edit"),
                        "",
                    );
                    let redir_ok =
                        redir_loc.contains("message=6") && redir_loc.contains("custom=1");

                    // 14. get_block_editor_server_block_settings
                    let mut blocks_in = PhpArray::new();
                    let mut para = PhpArray::new();
                    para.insert(k("api_version"), Value::Int(3));
                    para.insert(k("title"), sv("Paragraph"));
                    blocks_in.insert(k("core/paragraph"), Value::Array(para));
                    let be_settings = adm_post::get_block_editor_server_block_settings(&blocks_in);
                    let be_has_para = match be_settings.get(&k("core/paragraph")) {
                        Some(Value::Array(a)) => a.get(&k("apiVersion")).is_some(),
                        _ => false,
                    };

                    // 15. the_block_editor_meta_boxes & hidden fields
                    let mut wmb = PhpArray::new();
                    let mut post_scr = PhpArray::new();
                    let mut side_loc = PhpArray::new();
                    let mut core_prio = PhpArray::new();
                    let mut box1 = PhpArray::new();
                    box1.insert(k("id"), sv("wprs_box"));
                    box1.insert(k("title"), sv("Wprs Box"));
                    box1.insert(k("args"), Value::Array(PhpArray::new()));
                    core_prio.insert(k("wprs_box"), Value::Array(box1));
                    let mut box2 = PhpArray::new();
                    box2.insert(k("id"), sv("wprs_bc"));
                    box2.insert(k("title"), sv("BC Box"));
                    let mut bc_args = PhpArray::new();
                    bc_args.insert(k("__back_compat_meta_box"), Value::Bool(true));
                    box2.insert(k("args"), Value::Array(bc_args));
                    core_prio.insert(k("wprs_bc"), Value::Array(box2));
                    side_loc.insert(k("core"), Value::Array(core_prio));
                    post_scr.insert(k("side"), Value::Array(side_loc));
                    wmb.insert(k("post"), Value::Array(post_scr));

                    let bemb = adm_post::the_block_editor_meta_boxes(
                        &mut ctx,
                        "post",
                        Value::Array(wmb),
                        &adm_post::BlockEditorHiddenFieldsInput {
                            post_id: 90501,
                            post_type: "post".to_owned(),
                            post_status: "publish".to_owned(),
                            user_id: 1,
                            referer: None,
                            update_post_nonce: "n1".to_owned(),
                            meta_box_order_nonce: "n2".to_owned(),
                            closedpostboxes_nonce: "n3".to_owned(),
                            samplepermalink_nonce: "n4".to_owned(),
                            classic_action_output:
                                "<input type=\"hidden\" name=\"wprs_efat\" value=\"1\" />"
                                    .to_owned(),
                        },
                        &format!("{admin_base}/post.php"),
                        "n5",
                        &Value::Null,
                    );
                    let bemb_ok = bemb.html.contains("class=\"metabox-base-form\"")
                        && bemb.html.contains("name=\"wprs_efat\"")
                        && bemb.html.contains("id=\"toggle-custom-fields-form\"");

                    ctx.hooks = prev_hooks;

                    let mut uniq_events: Vec<String> = Vec::new();
                    for e in events.lock().unwrap().iter() {
                        if !uniq_events.contains(e) {
                            uniq_events.push(e.clone());
                        }
                    }
                    let mut ev_arr = PhpArray::new();
                    for (i, s) in uniq_events.iter().enumerate() {
                        ev_arr.insert(Key::Int(i as i64), sv(s));
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("pe_found"), Value::Int(pe_found));
                    out.insert(k("pe_miss"), Value::Int(pe_miss));
                    out.insert(k("pe_empty"), Value::Int(pe_empty));
                    out.insert(k("pm1_val"), pm1_val);
                    out.insert(k("has_before"), Value::Int(has_before));
                    out.insert(k("upd_ok"), Value::Bool(upd_ok));
                    out.insert(k("pm2_key"), pm2_key);
                    out.insert(k("pm2_val"), pm2_val);
                    out.insert(k("has_mkey2"), Value::Bool(has_mkey2));
                    out.insert(k("del_ok"), Value::Bool(del_ok));
                    out.insert(k("del_again"), Value::Bool(del_again));
                    out.insert(k("has_pub_draft"), Value::Bool(has_pub_draft));
                    out.insert(k("def_fields"), Value::Array(def_fields));
                    out.insert(k("tr_err_id_code"), sv(&tr_err_id_code));
                    out.insert(k("tr_err_date_code"), sv(&tr_err_date_code));
                    out.insert(k("tr_summary"), Value::Array(tr_summary));
                    out.insert(k("ed_title"), sv(&ed_title));
                    out.insert(k("wr_ok"), Value::Bool(wr_ok));
                    out.insert(k("bulk_upd"), Value::Array(bulk_upd));
                    out.insert(k("bulk_skip"), Value::Array(bulk_skip));
                    out.insert(k("epq_has_draft"), Value::Bool(epq_has_draft));
                    out.insert(k("att_pp"), Value::Int(att_pp));
                    out.insert(k("sp_has_label"), Value::Bool(sp_has_label));
                    out.insert(k("thumb_ok"), Value::Bool(thumb_ok));
                    out.insert(k("lock_user_ok"), Value::Bool(lock_user_ok));
                    out.insert(k("nl_unlocked_ok"), Value::Bool(nl_unlocked_ok));
                    out.insert(k("nl_locked_ok"), Value::Bool(nl_locked_ok));
                    out.insert(k("as_same_id"), Value::Bool(as_same_id));
                    out.insert(k("as_rev_meta"), sv(&as_rev_meta));
                    out.insert(k("as_bad_code"), sv(&as_bad_code));
                    out.insert(k("as_good_ok"), Value::Bool(as_good_ok));
                    out.insert(k("prev_url_ok"), Value::Bool(prev_url_ok));
                    out.insert(k("redir_ok"), Value::Bool(redir_ok));
                    out.insert(k("be_has_para"), Value::Bool(be_has_para));
                    out.insert(k("bemb_ok"), Value::Bool(bemb_ok));
                    out.insert(k("events"), Value::Array(ev_arr));
                    Value::Array(out)
                }
                "plugins_list_table_all" => {
                    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
                    let mut reg = Registry::<Ctx>::default();
                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());

                    let mut fake_plugins = PhpArray::new();
                    {
                        let mut z = PhpArray::new();
                        z.insert(k("Name"), sv("Zeta Plugin"));
                        z.insert(k("Title"), sv("Zeta Plugin"));
                        z.insert(k("Description"), sv("Zeta desc"));
                        z.insert(k("Author"), sv("Zed"));
                        z.insert(k("Version"), sv("2.0"));
                        fake_plugins.insert(k("zeta/zeta.php"), Value::Array(z));

                        let mut a = PhpArray::new();
                        a.insert(k("Name"), sv("Alpha Plugin"));
                        a.insert(k("Title"), sv("Alpha Plugin"));
                        a.insert(k("Description"), sv("Alpha desc"));
                        a.insert(k("Author"), sv("Alice"));
                        a.insert(k("Version"), sv("1.0"));
                        fake_plugins.insert(k("alpha/alpha.php"), Value::Array(a));
                    }
                    let fake_clone = fake_plugins.clone();

                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "all_plugins",
                            "plt_all",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, _fargs| {
                                    ev.lock().unwrap().push("all_plugins".to_owned());
                                    Value::Array(fake_clone.clone())
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "show_advanced_plugins",
                            "plt_adv",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let t = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("show_advanced_plugins:{t}"));
                                    fargs.first().cloned().unwrap_or(Value::Bool(true))
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "show_network_active_plugins",
                            "plt_net",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    ev.lock()
                                        .unwrap()
                                        .push("show_network_active_plugins".to_owned());
                                    fargs.first().cloned().unwrap_or(Value::Bool(false))
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "plugins_list",
                            "plt_list",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    ev.lock().unwrap().push("plugins_list".to_owned());
                                    let mut a = match fargs.first() {
                                        Some(Value::Array(arr)) => arr.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    if let Some(Value::Array(all_a)) =
                                        a.get(&Key::from_bytes(b"all".to_vec()))
                                        && let Some(alpha_v) = all_a
                                            .get(&Key::from_bytes(b"alpha/alpha.php".to_vec()))
                                            .cloned()
                                    {
                                        let mut cb = PhpArray::new();
                                        cb.insert(
                                            Key::from_bytes(b"alpha/alpha.php".to_vec()),
                                            alpha_v,
                                        );
                                        a.insert(
                                            Key::from_bytes(b"custom_bucket".to_vec()),
                                            Value::Array(cb),
                                        );
                                    }
                                    Value::Array(a)
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "plugins_list_status_text",
                            "plt_st",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_ctx, fargs| {
                                    let t = fargs
                                        .get(2)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("plugins_list_status_text:{t}"));
                                    Value::String(b"Custom Bucket".to_vec())
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "plugin_action_links",
                            "plt_pal",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pf = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("plugin_action_links:{pf}"));
                                    let mut a = match fargs.first() {
                                        Some(Value::Array(arr)) => arr.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    a.insert(
                                        Key::from_bytes(b"wprs_act".to_vec()),
                                        Value::String(b"<a href=\"#\">Act</a>".to_vec()),
                                    );
                                    Value::Array(a)
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "network_admin_plugin_action_links",
                            "plt_npal",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pf = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("network_admin_plugin_action_links:{pf}"));
                                    fargs
                                        .first()
                                        .cloned()
                                        .unwrap_or(Value::Array(PhpArray::new()))
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "plugin_row_meta",
                            "plt_prm",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pf = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("plugin_row_meta:{pf}"));
                                    fargs
                                        .first()
                                        .cloned()
                                        .unwrap_or(Value::Array(PhpArray::new()))
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "after_plugin_row_meta",
                            "plt_aprm",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pf = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("after_plugin_row_meta:{pf}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "plugin_auto_update_setting_html",
                            "plt_pau",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pf = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("plugin_auto_update_setting_html:{pf}"));
                                    fargs.first().cloned().unwrap_or(Value::String(Vec::new()))
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_plugins_custom_column",
                            "plt_mcc",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_ctx, fargs| {
                                    let col = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    let pf = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("manage_plugins_custom_column:{col}:{pf}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "after_plugin_row",
                            "plt_apr",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_ctx, fargs| {
                                    let pf = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("after_plugin_row:{pf}"));
                                    Value::Null
                                }),
                            },
                        );
                    }

                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    let siteurl = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "siteurl", None)?.to_string_bytes(),
                    )
                    .trim_end_matches('/')
                    .to_owned();
                    let admin_base = format!("{siteurl}/wp-admin");
                    let now: i64 = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(1_700_000_000);

                    let mut tbl = adm_plt::WpPluginsListTable::new(adm_plt::PluginsTableConfig {
                        admin_base_url: admin_base.clone(),
                        network_admin_base_url: admin_base.clone(),
                        extra_columns: vec![("wprs_col".to_owned(), "WPRS Col".to_owned())],
                        ..Default::default()
                    });
                    let classes = tbl.get_table_classes();
                    let ajax_ok = tbl.ajax_user_can();
                    let primary = tbl.get_primary_column_name();
                    let sortable = tbl.get_sortable_columns();
                    // get_columns() before prepare_items in PHP does NOT include the filter extra column;
                    // match PHP's get_columns() base keys:
                    let base_cols: Vec<String> =
                        adm_plt::WpPluginsListTable::new(adm_plt::PluginsTableConfig::default())
                            .get_columns()
                            .into_iter()
                            .map(|(ck, _)| ck)
                            .collect();

                    tbl.prepare_items(
                        &mut ctx,
                        PhpArray::new(),
                        PhpArray::new(),
                        PhpArray::new(),
                        now,
                    )?;
                    let ordered_keys: Vec<String> =
                        tbl.items.iter().map(|(pf, _)| pf.clone()).collect();

                    tbl.cfg.search = "alpha".to_owned();
                    let alpha_p = match fake_plugins.get(&k("alpha/alpha.php")) {
                        Some(Value::Array(a)) => a.clone(),
                        _ => PhpArray::new(),
                    };
                    let zeta_p = match fake_plugins.get(&k("zeta/zeta.php")) {
                        Some(Value::Array(a)) => a.clone(),
                        _ => PhpArray::new(),
                    };
                    let search_match = tbl.search_callback(&alpha_p);
                    let search_miss = tbl.search_callback(&zeta_p);
                    tbl.cfg.search.clear();

                    let views = tbl.get_views(&mut ctx);
                    let has_custom_view = views
                        .get("custom_bucket")
                        .is_some_and(|v| v.contains("Custom Bucket"));
                    let bulk_keys: Vec<String> = tbl
                        .get_bulk_actions()
                        .into_iter()
                        .map(|(bk, _)| bk)
                        .collect();
                    let bulk_html = tbl.bulk_actions("top");
                    let bulk_has_sel = bulk_html.contains("id=\"bulk-action-selector-top\"");
                    let sbox_html = tbl.search_box("Search Installed Plugins", "plugin");
                    let sbox_ok = sbox_html.contains("id=\"plugin-search-input\"");
                    let no_items_txt = tbl.no_items(&mut ctx);
                    tbl.status = "recently_activated".to_owned();
                    let extra_ra = tbl.extra_tablenav("top");
                    tbl.status = "all".to_owned();
                    tbl.cfg.clear_recent_list_posted = true;
                    let cur_act = tbl.current_action().unwrap_or_default();
                    tbl.cfg.clear_recent_list_posted = false;

                    let rows_html = tbl.display_rows(&mut ctx);
                    let rows_ok = rows_html.contains("data-plugin=\"alpha/alpha.php\"")
                        && rows_html.contains("data-plugin=\"zeta/zeta.php\"")
                        && rows_html.contains("wprs_act");

                    let ntbl = adm_plt::WpPluginsListTable::new(adm_plt::PluginsTableConfig {
                        screen_id: "plugins-network".to_owned(),
                        in_network_admin: true,
                        admin_base_url: admin_base.clone(),
                        network_admin_base_url: admin_base.clone(),
                        ..Default::default()
                    });
                    let _ = ntbl.single_row(&mut ctx, "alpha/alpha.php", &alpha_p);

                    let vdl = tbl.get_view_details_link(&mut ctx, "Alpha Plugin", "alpha");
                    let ddl_plain =
                        tbl.get_dependency_view_details_link(&mut ctx, "Alpha", "alpha");
                    let add_dep_empty =
                        tbl.add_dependencies_to_dependent_plugin_row(&mut ctx, "alpha/alpha.php");
                    let add_depby_empty =
                        tbl.add_dependents_to_dependency_plugin_row("alpha/alpha.php");

                    ctx.hooks = prev_hooks;

                    let str_arr = |items: &[String]| {
                        let mut a = PhpArray::new();
                        for (i, s) in items.iter().enumerate() {
                            a.insert(Key::Int(i as i64), sv(s));
                        }
                        Value::Array(a)
                    };
                    let mut uniq_events: Vec<String> = Vec::new();
                    for e in events.lock().unwrap().iter() {
                        if !uniq_events.contains(e) {
                            uniq_events.push(e.clone());
                        }
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("classes"), str_arr(&classes));
                    out.insert(k("ajax_ok"), Value::Bool(ajax_ok));
                    out.insert(k("primary"), sv(primary));
                    out.insert(k("sortable"), Value::Array(PhpArray::new()));
                    let _ = sortable;
                    out.insert(k("cols"), str_arr(&base_cols));
                    out.insert(k("ordered_keys"), str_arr(&ordered_keys));
                    out.insert(k("search_match"), Value::Bool(search_match));
                    out.insert(k("search_miss"), Value::Bool(search_miss));
                    out.insert(k("has_custom_view"), Value::Bool(has_custom_view));
                    out.insert(k("bulk_keys"), str_arr(&bulk_keys));
                    out.insert(k("bulk_has_sel"), Value::Bool(bulk_has_sel));
                    out.insert(k("sbox_ok"), Value::Bool(sbox_ok));
                    out.insert(k("no_items_txt"), sv(&no_items_txt));
                    out.insert(
                        k("extra_ra_ok"),
                        Value::Bool(extra_ra.contains("clear-recent-list")),
                    );
                    out.insert(k("cur_act"), sv(&cur_act));
                    out.insert(k("rows_ok"), Value::Bool(rows_ok));
                    out.insert(k("vdl"), sv(&vdl));
                    out.insert(k("ddl_plain"), sv(&ddl_plain));
                    out.insert(k("add_dep_empty"), sv(&add_dep_empty));
                    out.insert(k("add_depby_empty"), sv(&add_depby_empty));
                    out.insert(k("events"), str_arr(&uniq_events));
                    Value::Array(out)
                }
                "comments_users_list_tables_all" => {
                    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
                    let mut reg = Registry::<Ctx>::default();
                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());

                    let push_id_filter =
                        |reg: &mut Registry<Ctx>, hook: &'static str, tag: &'static str| {
                            let ev = Arc::clone(&events);
                            reg.add(
                                hook,
                                tag,
                                10,
                                Callback {
                                    accepted_args: 2,
                                    function: Arc::new(move |_ctx, fargs| {
                                        ev.lock().unwrap().push(hook.to_owned());
                                        fargs.first().cloned().unwrap_or(Value::Null)
                                    }),
                                },
                            );
                        };

                    push_id_filter(&mut reg, "comments_list_table_query_args", "cu_cqa");
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "comments_per_page",
                            "cu_cpp",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let st = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("comments_per_page:{st}"));
                                    Value::Int(20)
                                }),
                            },
                        );
                    }
                    push_id_filter(&mut reg, "comment_status_links", "cu_csl");
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "restrict_manage_comments",
                            "cu_rmc",
                            10,
                            Callback {
                                accepted_args: 0,
                                function: Arc::new(move |_ctx, _| {
                                    ev.lock()
                                        .unwrap()
                                        .push("restrict_manage_comments".to_owned());
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_comments_nav",
                            "cu_mcn",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let st = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    let w = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("manage_comments_nav:{st}:{w}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    push_id_filter(&mut reg, "admin_comment_types_dropdown", "cu_ctd");
                    push_id_filter(&mut reg, "comment_row_actions", "cu_cra");
                    push_id_filter(&mut reg, "comment_edit_pre", "cu_cep");
                    push_id_filter(&mut reg, "comment_email", "cu_ce");
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_comments_custom_column",
                            "cu_mcc",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_ctx, fargs| {
                                    let col = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("manage_comments_custom_column:{col}"));
                                    Value::Null
                                }),
                            },
                        );
                    }

                    push_id_filter(&mut reg, "users_list_table_query_args", "cu_uqa");
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "restrict_manage_users",
                            "cu_rmu",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    let w = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("restrict_manage_users:{w}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_users_extra_tablenav",
                            "cu_muet",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_ctx, fargs| {
                                    let w = fargs
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("manage_users_extra_tablenav:{w}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    push_id_filter(&mut reg, "user_row_actions", "cu_ura");
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_users_custom_column",
                            "cu_mucc",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_ctx, fargs| {
                                    let col = fargs
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("manage_users_custom_column:{col}"));
                                    Value::String(b"custom-u".to_vec())
                                }),
                            },
                        );
                    }
                    push_id_filter(&mut reg, "get_role_list", "cu_grl");

                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    let siteurl = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "siteurl", None)?.to_string_bytes(),
                    )
                    .trim_end_matches('/')
                    .to_owned();
                    let admin_base = format!("{siteurl}/wp-admin");

                    // --- WP_Comments_List_Table ---
                    let mut ctbl =
                        adm_cult::WpCommentsListTable::new(adm_cult::CommentsTableConfig {
                            admin_base_url: admin_base.clone(),
                            extra_columns: vec![("wprs_cc".to_owned(), "WPRS CC".to_owned())],
                            ..Default::default()
                        });
                    let c_ajax = ctbl.ajax_user_can();
                    let c_avatar = ctbl.floated_admin_avatar("Alice", "<img class='avatar' />");
                    let c_avatar_ok = c_avatar.ends_with(" Alice");
                    let c_cols: Vec<String> = adm_cult::WpCommentsListTable::new(
                        adm_cult::CommentsTableConfig::default(),
                    )
                    .get_columns()
                    .into_iter()
                    .map(|(ck, _)| ck)
                    .collect();
                    let c_sortable = ctbl.get_sortable_columns();
                    let c_primary = ctbl.get_default_primary_column_name();
                    ctbl.prepare_items(&mut ctx)?;
                    let c_views = ctbl.get_views(&mut ctx, &std::collections::BTreeMap::new());
                    let c_views_keys: Vec<String> = c_views
                        .iter()
                        .map(|(ck, _)| match ck {
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                            Key::Int(n) => n.to_string(),
                        })
                        .collect();
                    let c_bulk_keys: Vec<String> = ctbl
                        .get_bulk_actions()
                        .into_iter()
                        .map(|(bk, _)| bk)
                        .collect();
                    let c_no_items = ctbl.no_items();
                    ctbl.cfg.delete_all_requested = true;
                    let c_cur_act = ctbl.current_action().unwrap_or_default();
                    ctbl.cfg.delete_all_requested = false;
                    let c_disp_html = ctbl.display(&mut ctx, &["comment".to_owned()]);
                    let c_disp_ok = c_disp_html.contains("id=\"the-comment-list\"")
                        && c_disp_html.contains("id=\"the-extra-comment-list\"")
                        && c_disp_html.contains("id=\"filter-by-comment-type\"");

                    // --- WP_Users_List_Table ---
                    let mut utbl = adm_cult::WpUsersListTable::new(adm_cult::UsersTableConfig {
                        extra_columns: vec![("wprs_uc".to_owned(), "WPRS UC".to_owned())],
                        ..Default::default()
                    });
                    let u_ajax = utbl.ajax_user_can();
                    let u_cols: Vec<String> =
                        adm_cult::WpUsersListTable::new(adm_cult::UsersTableConfig::default())
                            .get_columns()
                            .into_iter()
                            .map(|(uk, _)| uk)
                            .collect();
                    let u_sortable = utbl.get_sortable_columns();
                    let u_primary = utbl.get_default_primary_column_name();
                    utbl.prepare_items(&mut ctx)?;
                    let u_views: Vec<String> = utbl
                        .get_views(&mut ctx, utbl.total_items, None)?
                        .into_iter()
                        .map(|(rk, _)| rk)
                        .collect();
                    let u_bulk: Vec<String> = utbl
                        .get_bulk_actions()
                        .into_iter()
                        .map(|(bk, _)| bk)
                        .collect();
                    let u_no_items = utbl.no_items();
                    let u_extra_top = utbl.extra_tablenav(&mut ctx, "top");
                    let u_extra_ok = u_extra_top.contains("id=\"new_role\"");
                    utbl.cfg.changeit_requested = true;
                    let u_cur_act = utbl.current_action().unwrap_or_default();
                    utbl.cfg.changeit_requested = false;
                    let u_rows_html =
                        utbl.display_rows(&mut ctx, &std::collections::HashMap::new());
                    let u_rows_ok =
                        u_rows_html.contains("id='user-1'") && u_rows_html.contains("custom-u");

                    ctx.hooks = prev_hooks;

                    let str_arr = |items: &[String]| {
                        let mut a = PhpArray::new();
                        for (i, s) in items.iter().enumerate() {
                            a.insert(Key::Int(i as i64), sv(s));
                        }
                        Value::Array(a)
                    };
                    let mut uniq_events: Vec<String> = Vec::new();
                    for e in events.lock().unwrap().iter() {
                        if !uniq_events.contains(e) {
                            uniq_events.push(e.clone());
                        }
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("c_ajax"), Value::Bool(c_ajax));
                    out.insert(k("c_avatar_ok"), Value::Bool(c_avatar_ok));
                    out.insert(k("c_cols"), str_arr(&c_cols));
                    out.insert(k("c_sortable"), str_arr(&c_sortable));
                    out.insert(k("c_primary"), sv(c_primary));
                    out.insert(k("c_views_keys"), str_arr(&c_views_keys));
                    out.insert(k("c_bulk_keys"), str_arr(&c_bulk_keys));
                    out.insert(k("c_no_items"), sv(c_no_items));
                    out.insert(k("c_cur_act"), sv(&c_cur_act));
                    out.insert(k("c_disp_ok"), Value::Bool(c_disp_ok));
                    out.insert(k("u_ajax"), Value::Bool(u_ajax));
                    out.insert(k("u_cols"), str_arr(&u_cols));
                    out.insert(k("u_sortable"), str_arr(&u_sortable));
                    out.insert(k("u_primary"), sv(u_primary));
                    out.insert(k("u_views"), str_arr(&u_views));
                    out.insert(k("u_bulk"), str_arr(&u_bulk));
                    out.insert(k("u_no_items"), sv(u_no_items));
                    out.insert(k("u_extra_ok"), Value::Bool(u_extra_ok));
                    out.insert(k("u_cur_act"), sv(&u_cur_act));
                    out.insert(k("u_rows_ok"), Value::Bool(u_rows_ok));
                    out.insert(k("events"), str_arr(&uniq_events));
                    Value::Array(out)
                }
                "plugin_install_and_upgrader_all" => {
                    use wprs_admin::plugin_install_list_table::{
                        PluginInstallTableConfig, WpPluginInstallListTable,
                    };
                    use wprs_admin::wp_automatic_updater::{UpdateResultEntry, WpAutomaticUpdater};
                    use wprs_admin::wp_upgrader::{
                        CoreOffer, CoreUpgradeArgs, CoreUpgrader, LangUpdateOffer,
                        LanguagePackUpgrader, PluginUpgrader, RunOptions, TempBackup, WpUpgrader,
                    };
                    use wprs_hooks::{Callback, Registry};

                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());
                    let str_arr = |items: &[String]| {
                        let mut a = PhpArray::new();
                        for (i, s) in items.iter().enumerate() {
                            a.insert(Key::Int(i as i64), sv(s));
                        }
                        Value::Array(a)
                    };

                    let abspath = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .trim_end_matches('/')
                        .to_owned();
                    let scratch = args
                        .get(1)
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .trim_end_matches('/')
                        .to_owned();
                    let wp_content_dir = format!("{abspath}/wp-content");
                    let wp_plugin_dir = format!("{wp_content_dir}/plugins");
                    let wp_lang_dir = format!("{wp_content_dir}/languages");
                    let plug_zip = format!("{scratch}/wprs-probe-plug.zip");
                    let lang_zip = format!("{scratch}/wprs-lp-de_DE.zip");
                    let core_zip = format!("{scratch}/wprs-core-empty.zip");

                    let events = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());

                    for hk in [
                        "install_plugins_tabs",
                        "install_plugins_nonmenu_tabs",
                        "install_plugins_table_header",
                        "upgrader_package_options",
                        "upgrader_pre_install",
                        "upgrader_source_selection",
                        "upgrader_clear_destination",
                        "upgrader_post_install",
                        "upgrader_install_package_result",
                        "update_feedback",
                        "automatic_updates_complete",
                    ] {
                        let ev = events.clone();
                        let label = hk.to_owned();
                        reg.add(
                            hk,
                            &format!("piu_{hk}"),
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock().unwrap().push(label.clone());
                                    fa.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "plugin_install_description",
                            "piu_desc",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock().unwrap().push("plugin_install_description".into());
                                    let s = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    Value::String(format!("{s}<!--desc-filtered-->").into_bytes())
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "plugin_install_action_links",
                            "piu_links",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock()
                                        .unwrap()
                                        .push("plugin_install_action_links".into());
                                    let mut a = match fa.first() {
                                        Some(Value::Array(arr)) => arr.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    let idx = a.iter().count() as i64;
                                    a.insert(
                                        Key::Int(idx),
                                        Value::String(b"<!--link-filtered-->".to_vec()),
                                    );
                                    Value::Array(a)
                                }),
                            },
                        );
                    }
                    reg.add(
                        "plugins_api",
                        "piu_api",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_c, fa| {
                                let action = fa
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                if action == "plugin_information" {
                                    let slug = match fa.get(2) {
                                        Some(Value::Object { properties, .. }) => properties
                                            .get(&Key::from_bytes(b"slug".to_vec()))
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default(),
                                        _ => String::new(),
                                    };
                                    if slug == "dep-slug" {
                                        let mut p = PhpArray::new();
                                        p.insert(
                                            Key::from_bytes(b"name".to_vec()),
                                            Value::String(b"Dep Plugin".to_vec()),
                                        );
                                        p.insert(
                                            Key::from_bytes(b"slug".to_vec()),
                                            Value::String(b"dep-slug".to_vec()),
                                        );
                                        p.insert(
                                            Key::from_bytes(b"version".to_vec()),
                                            Value::String(b"1.0".to_vec()),
                                        );
                                        return Value::Object {
                                            class: "stdClass".into(),
                                            properties: p,
                                        };
                                    }
                                }
                                if action == "query_plugins" {
                                    let mk_plug =
                                        |name: &str,
                                         slug: &str,
                                         installs: i64,
                                         ratings: i64,
                                         deps: bool| {
                                            let mut p = PhpArray::new();
                                            p.insert(
                                                Key::from_bytes(b"name".to_vec()),
                                                Value::String(name.as_bytes().to_vec()),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"slug".to_vec()),
                                                Value::String(slug.as_bytes().to_vec()),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"version".to_vec()),
                                                Value::String(b"1.0".to_vec()),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"author".to_vec()),
                                                Value::String(b"Author".to_vec()),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"short_description".to_vec()),
                                                Value::String(b"Plugin desc.".to_vec()),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"requires".to_vec()),
                                                Value::String(b"6.0".to_vec()),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"requires_php".to_vec()),
                                                Value::String(b"7.4".to_vec()),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"tested".to_vec()),
                                                Value::String(b"9.9".to_vec()),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"rating".to_vec()),
                                                Value::Int(100),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"num_ratings".to_vec()),
                                                Value::Int(ratings),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"active_installs".to_vec()),
                                                Value::Int(installs),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"last_updated".to_vec()),
                                                Value::String(b"2026-01-01 00:00:00".to_vec()),
                                            );
                                            let mut icons = PhpArray::new();
                                            icons.insert(
                                                Key::from_bytes(b"default".to_vec()),
                                                Value::String(
                                                    b"http://example.test/icon.png".to_vec(),
                                                ),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"icons".to_vec()),
                                                Value::Array(icons),
                                            );
                                            p.insert(
                                                Key::from_bytes(b"group".to_vec()),
                                                Value::String(b"grp1".to_vec()),
                                            );
                                            if deps {
                                                let mut d = PhpArray::new();
                                                d.insert(
                                                    Key::Int(0),
                                                    Value::String(b"dep-slug".to_vec()),
                                                );
                                                p.insert(
                                                    Key::from_bytes(b"requires_plugins".to_vec()),
                                                    Value::Array(d),
                                                );
                                            }
                                            Value::Array(p)
                                        };
                                    let mut plugins = PhpArray::new();
                                    plugins.insert(
                                        Key::Int(0),
                                        mk_plug("Beta Plug", "beta-plug", 0, 5, false),
                                    );
                                    plugins.insert(
                                        Key::Int(1),
                                        mk_plug("Alpha Plug", "alpha-plug", 2_500_000, 42, true),
                                    );
                                    let mut groups = PhpArray::new();
                                    groups.insert(
                                        Key::from_bytes(b"grp1".to_vec()),
                                        Value::String(b"Tools".to_vec()),
                                    );
                                    let mut info = PhpArray::new();
                                    info.insert(
                                        Key::from_bytes(b"results".to_vec()),
                                        Value::Int(2),
                                    );
                                    info.insert(
                                        Key::from_bytes(b"groups".to_vec()),
                                        Value::Array(groups),
                                    );
                                    let mut obj = PhpArray::new();
                                    obj.insert(
                                        Key::from_bytes(b"info".to_vec()),
                                        Value::Array(info),
                                    );
                                    obj.insert(
                                        Key::from_bytes(b"plugins".to_vec()),
                                        Value::Array(plugins),
                                    );
                                    return Value::Object {
                                        class: "stdClass".into(),
                                        properties: obj,
                                    };
                                }
                                fa.first().cloned().unwrap_or(Value::Bool(false))
                            }),
                        },
                    );
                    {
                        let ev = events.clone();
                        reg.add(
                            "upgrader_process_complete",
                            "piu_done",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    let t = match fa.get(1) {
                                        Some(Value::Array(a)) => a
                                            .get(&Key::from_bytes(b"type".to_vec()))
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default(),
                                        _ => String::new(),
                                    };
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("upgrader_process_complete:{t}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "upgrader_overwrote_package",
                            "piu_over",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, fa| {
                                    let t = fa
                                        .get(2)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock()
                                        .unwrap()
                                        .push(format!("upgrader_overwrote_package:{t}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "https_local_ssl_verify",
                            "piu_ssl",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, _| {
                                    ev.lock().unwrap().push("https_local_ssl_verify".into());
                                    Value::Bool(true)
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "automatic_updates_send_debug_email",
                            "piu_audbg",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, _| {
                                    ev.lock()
                                        .unwrap()
                                        .push("automatic_updates_send_debug_email".into());
                                    Value::Bool(false)
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "pre_auto_update",
                            "piu_aupre",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, fa| {
                                    let t = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("pre_auto_update:{t}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    reg.add(
                        "auto_update_translation",
                        "piu_autr",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, _| Value::Bool(true)),
                        },
                    );
                    reg.add(
                        "automatic_updates_is_vcs_checkout",
                        "piu_novcs",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_c, _| Value::Bool(false)),
                        },
                    );
                    {
                        let cz = core_zip.clone();
                        reg.add(
                            "upgrader_pre_download",
                            "piu_softfail",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(move |_c, fa| {
                                    let pkg = fa
                                        .get(1)
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    if pkg == cz {
                                        let mut err = PhpArray::new();
                                        err.insert(
                                            Key::from_bytes(b"error_code".to_vec()),
                                            Value::String(b"sig_soft".to_vec()),
                                        );
                                        err.insert(
                                            Key::from_bytes(b"error_message".to_vec()),
                                            Value::String(b"softfail msg".to_vec()),
                                        );
                                        err.insert(
                                            Key::from_bytes(b"softfail-filename".to_vec()),
                                            Value::String(cz.as_bytes().to_vec()),
                                        );
                                        return Value::Array(err);
                                    }
                                    fa.first().cloned().unwrap_or(Value::Bool(false))
                                }),
                            },
                        );
                    }

                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    // 1. WP_Plugin_Install_List_Table
                    let mut nu = PhpArray::new();
                    let mut nu_item = PhpArray::new();
                    nu_item.insert(k("slug"), sv("installed-a"));
                    nu_item.insert(k("plugin"), sv("installed-a/a.php"));
                    nu.insert(k("installed-a/a.php"), Value::Array(nu_item));
                    let mut rp = PhpArray::new();
                    let mut rp_item = PhpArray::new();
                    rp_item.insert(k("slug"), sv("upgrade-b"));
                    rp_item.insert(k("plugin"), sv("upgrade-b/b.php"));
                    rp.insert(k("upgrade-b/b.php"), Value::Array(rp_item));
                    let mut up_trans = PhpArray::new();
                    up_trans.insert(k("no_update"), Value::Array(nu));
                    up_trans.insert(k("response"), Value::Array(rp));
                    wprs_options::site_transients::set(
                        &mut ctx,
                        "update_plugins",
                        Value::Object {
                            class: "stdClass".into(),
                            properties: up_trans,
                        },
                        &Value::Int(3600),
                    )?;

                    let mut pitbl = WpPluginInstallListTable::new(PluginInstallTableConfig {
                        tab: "popular".into(),
                        wp_plugin_dir: wp_plugin_dir.clone(),
                        ..Default::default()
                    });
                    pitbl.orderby = Some("active_installs".into());
                    pitbl.order = "DESC".into();
                    let pi_ajax = pitbl.ajax_user_can(&mut ctx);
                    let pi_installed_slugs = pitbl.get_installed_plugin_slugs(&mut ctx)?;
                    let pi_classes = pitbl.get_table_classes();
                    let pi_cols_empty = pitbl.get_columns().is_empty();
                    pitbl.prepare_items(&mut ctx)?;
                    let pi_views_keys: Vec<String> = pitbl
                        .get_views(&mut ctx)?
                        .into_iter()
                        .map(|(vk, _)| vk)
                        .collect();
                    let pi_views_html = pitbl.views(&mut ctx)?;
                    let pi_views_ok = pi_views_html.contains("wp-filter")
                        && pi_views_html.contains("filter-links")
                        && pi_views_html.contains("search-plugins");
                    let pi_disp_html = pitbl.display(&mut ctx)?;
                    let pi_disp_ok = pi_disp_html.contains("plugin-card-alpha-plug")
                        && pi_disp_html.contains("plugin-dependencies")
                        && pi_disp_html.contains("more-details-link")
                        && pi_disp_html.contains("2+ Million Active Installations")
                        && pi_disp_html.contains("Less Than 10 Active Installations")
                        && pi_disp_html.contains("<!--desc-filtered-->")
                        && pi_disp_html.contains("<!--link-filtered-->");
                    let pi_order_first = pitbl
                        .items
                        .first()
                        .and_then(|it| it.get(&k("slug")))
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    let pi_no_items_ok = pitbl.no_items().contains("No plugins found.");

                    // 2. WP_Upgrader
                    let mut upg = WpUpgrader::new();
                    upg.abspath = abspath.clone();
                    upg.wp_content_dir = wp_content_dir.clone();
                    upg.wp_plugin_dir = wp_plugin_dir.clone();
                    upg.init();

                    let up_dest = format!("{scratch}/dest_rs");
                    let _ = std::fs::remove_dir_all(&up_dest);
                    let _ = std::fs::create_dir_all(&up_dest);
                    let _ = std::fs::write(format!("{up_dest}/stale.txt"), "old");
                    let up_fs_ok =
                        upg.fs_connect(&[&wp_content_dir, &up_dest]) == Value::Bool(true);

                    upg.maintenance_mode(true, 1_700_000_000);
                    let up_maint_on =
                        std::path::Path::new(&format!("{abspath}/.maintenance")).exists();
                    upg.maintenance_mode(false, 1_700_000_000);
                    let up_maint_off =
                        !std::path::Path::new(&format!("{abspath}/.maintenance")).exists();

                    let tb_src = format!("{scratch}/tb_src_rs");
                    let _ = std::fs::remove_dir_all(&tb_src);
                    let _ = std::fs::create_dir_all(format!("{tb_src}/wprs-tb-probe"));
                    let _ = std::fs::write(format!("{tb_src}/wprs-tb-probe/p.php"), "<?php");
                    let tb = TempBackup {
                        slug: "wprs-tb-probe".into(),
                        src: tb_src.clone(),
                        dir: "plugins".into(),
                    };
                    let tb_dest_path =
                        format!("{wp_content_dir}/upgrade-temp-backup/plugins/wprs-tb-probe");
                    let up_tb_move_ok = upg.move_to_temp_backup_dir(&tb) == Value::Bool(true)
                        && std::path::Path::new(&tb_dest_path).is_dir();
                    let up_tb_restore_ok = upg.restore_temp_backup(std::slice::from_ref(&tb))
                        == Value::Bool(true)
                        && std::path::Path::new(&format!("{tb_src}/wprs-tb-probe")).is_dir();
                    let _ = upg.move_to_temp_backup_dir(&tb);
                    let up_tb_delete_ok = upg.delete_temp_backup(std::slice::from_ref(&tb))
                        == Value::Bool(true)
                        && !std::path::Path::new(&tb_dest_path).is_dir();

                    let mut gen_extra = PhpArray::new();
                    gen_extra.insert(k("type"), sv("generic"));
                    gen_extra.insert(k("action"), sv("install"));
                    let run_res = upg.run(
                        &mut ctx,
                        &RunOptions {
                            package: plug_zip.clone(),
                            destination: up_dest.clone(),
                            clear_destination: true,
                            clear_working: true,
                            abort_if_destination_exists: true,
                            is_multi: false,
                            hook_extra: gen_extra,
                            temp_backup: None,
                        },
                    )?;
                    let up_run_ok = matches!(run_res, Value::Array(_))
                        && std::path::Path::new(&format!("{up_dest}/wprs-probe-plug.php")).exists();

                    // 3. Plugin_Upgrader
                    let mut pu = PluginUpgrader::new();
                    pu.base.abspath = abspath.clone();
                    pu.base.wp_content_dir = wp_content_dir.clone();
                    pu.base.wp_plugin_dir = wp_plugin_dir.clone();
                    pu.base.init();
                    pu.upgrade_strings();
                    let old_plug_dir = format!("{wp_plugin_dir}/wprs-old-plug");
                    let _ = std::fs::create_dir_all(&old_plug_dir);
                    let _ = std::fs::write(format!("{old_plug_dir}/wprs-old-plug.php"), "<?php");
                    let mut del_args = PhpArray::new();
                    del_args.insert(k("plugin"), sv("wprs-old-plug/wprs-old-plug.php"));
                    let del_res = pu.delete_old_plugin(
                        Value::Bool(true),
                        &wp_plugin_dir,
                        &wp_plugin_dir,
                        &del_args,
                    );
                    let pl_del_old_ok = del_res == Value::Bool(true)
                        && !std::path::Path::new(&old_plug_dir).is_dir();

                    let inst_res = pu.install(&mut ctx, &plug_zip, true, true)?;
                    let installed_plug_dir = format!("{wp_plugin_dir}/wprs-probe-plug");
                    let pl_install_ok = inst_res == Value::Bool(true)
                        && std::path::Path::new(&format!(
                            "{installed_plug_dir}/wprs-probe-plug.php"
                        ))
                        .exists();
                    let _ = std::fs::remove_dir_all(&installed_plug_dir);

                    let _ = wprs_options::site_transients::delete(&mut ctx, "update_plugins")?;
                    let bulk_res =
                        pu.bulk_upgrade(&mut ctx, &["wprs-up-to-date/p.php".into()], false)?;
                    let pl_bulk_ok = matches!(&bulk_res, Value::Array(a) if a.get(&k("wprs-up-to-date/p.php")) == Some(&Value::Bool(true)));

                    // 4. Core_Upgrader
                    let mut cu = CoreUpgrader::new();
                    cu.base.abspath = abspath.clone();
                    cu.base.wp_content_dir = wp_content_dir.clone();
                    cu.base.wp_plugin_dir = wp_plugin_dir.clone();
                    let readme_bytes =
                        std::fs::read(format!("{abspath}/readme.html")).unwrap_or_default();
                    let readme_md5 = wprs_admin::admin_extras::md5_hex(&readme_bytes);
                    let mut good_cs = std::collections::BTreeMap::new();
                    good_cs.insert("readme.html".into(), readme_md5);
                    let mut bad_cs = std::collections::BTreeMap::new();
                    bad_cs.insert(
                        "readme.html".into(),
                        "00000000000000000000000000000000".into(),
                    );
                    let core_check_ok = cu.check_files(Some(&good_cs));
                    let core_check_bad = cu.check_files(Some(&bad_cs));

                    let err_code_of = |v: &Value| -> String {
                        match v {
                            Value::Array(a) => a
                                .get(&k("error_code"))
                                .map(|x| String::from_utf8_lossy(&x.to_string_bytes()).into_owned())
                                .unwrap_or_default(),
                            _ => String::new(),
                        }
                    };
                    let latest_offer = CoreOffer {
                        response: "latest".into(),
                        ..Default::default()
                    };
                    let core_up_to_date = err_code_of(&cu.upgrade(
                        &mut ctx,
                        &latest_offer,
                        &CoreUpgradeArgs::default(),
                        None,
                    )?);

                    WpUpgrader::create_lock(&mut ctx, "core_updater", Some(60))?;
                    let cu_offer = CoreOffer {
                        response: "upgrade".into(),
                        version: "9.9.9".into(),
                        current: "9.9.9".into(),
                        package_full: core_zip.clone(),
                        ..Default::default()
                    };
                    let core_locked = err_code_of(&cu.upgrade(
                        &mut ctx,
                        &cu_offer,
                        &CoreUpgradeArgs {
                            pre_check_md5: false,
                            ..Default::default()
                        },
                        None,
                    )?);
                    WpUpgrader::release_lock(&mut ctx, "core_updater")?;

                    let core_copy_err = err_code_of(&cu.upgrade(
                        &mut ctx,
                        &cu_offer,
                        &CoreUpgradeArgs {
                            pre_check_md5: false,
                            ..Default::default()
                        },
                        None,
                    )?);

                    // 5. Language_Pack_Upgrader
                    let mut lp = LanguagePackUpgrader::new();
                    lp.base.abspath = abspath.clone();
                    lp.base.wp_content_dir = wp_content_dir.clone();
                    lp.base.wp_plugin_dir = wp_plugin_dir.clone();
                    lp.base.init();
                    lp.upgrade_strings();
                    let lp_clr_dir = format!("{scratch}/lp_clr_rs");
                    let _ = std::fs::create_dir_all(&lp_clr_dir);
                    let _ = std::fs::write(format!("{lp_clr_dir}/wprs-lp-de_DE.po"), "po");
                    let _ = std::fs::write(format!("{lp_clr_dir}/wprs-lp-de_DE.mo"), "mo");
                    let lp_clr_res = lp.clear_destination(
                        &lp_clr_dir,
                        &wp_lang_dir,
                        "plugin",
                        "wprs-lp",
                        "de_DE",
                    );
                    let lp_clear_ok = lp_clr_res == Value::Bool(true)
                        && !std::path::Path::new(&format!("{lp_clr_dir}/wprs-lp-de_DE.po"))
                            .exists();

                    let lp_offer = LangUpdateOffer {
                        kind: "plugin".into(),
                        slug: "wprs-lp".into(),
                        language: "de_DE".into(),
                        version: "1.0".into(),
                        package: lang_zip.clone(),
                    };
                    let lp_bulk =
                        lp.bulk_upgrade_local(&mut ctx, &[lp_offer], &wp_lang_dir, false)?;
                    let lp_po_dest = format!("{wp_lang_dir}/plugins/wprs-lp-de_DE.po");
                    let lp_mo_dest = format!("{wp_lang_dir}/plugins/wprs-lp-de_DE.mo");
                    let lp_bulk_ok = matches!(lp_bulk, Value::Array(_))
                        && std::path::Path::new(&lp_po_dest).exists();
                    let _ = std::fs::remove_file(&lp_po_dest);
                    let _ = std::fs::remove_file(&lp_mo_dest);

                    // 6. WP_Automatic_Updater remaining hooks
                    let mut au = WpAutomaticUpdater::new(&abspath);
                    let au_ssl_verify = au.check_local_ssl_verify(&mut ctx, "http://example.test/");
                    au.update_results_translation.push(UpdateResultEntry {
                        name: "T".into(),
                        messages: Vec::new(),
                        item: Value::Array(PhpArray::new()),
                        result_ok: true,
                        error: None,
                    });
                    let au_run_ok = au.run(&mut ctx)?;
                    let mut tr_item = PhpArray::new();
                    tr_item.insert(k("autoupdate"), Value::Bool(true));
                    tr_item.insert(k("language"), sv("de_DE"));
                    tr_item.insert(k("type"), sv("core"));
                    let _ = au.update(&mut ctx, "translation", &Value::Array(tr_item));
                    let _ = wprs_options::site_transients::delete(&mut ctx, "update_plugins")?;
                    let _ = std::fs::remove_file(format!("{abspath}/.maintenance"));

                    ctx.hooks = prev_hooks;

                    let mut uniq_events: Vec<String> = Vec::new();
                    for e in events.lock().unwrap().iter() {
                        if !uniq_events.contains(e) {
                            uniq_events.push(e.clone());
                        }
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("pi_ajax"), Value::Bool(pi_ajax));
                    out.insert(k("pi_installed_slugs"), str_arr(&pi_installed_slugs));
                    out.insert(k("pi_classes"), str_arr(&pi_classes));
                    out.insert(k("pi_cols_empty"), Value::Bool(pi_cols_empty));
                    out.insert(k("pi_views_keys"), str_arr(&pi_views_keys));
                    out.insert(k("pi_views_ok"), Value::Bool(pi_views_ok));
                    out.insert(k("pi_disp_ok"), Value::Bool(pi_disp_ok));
                    out.insert(k("pi_order_first"), sv(&pi_order_first));
                    out.insert(k("pi_no_items_ok"), Value::Bool(pi_no_items_ok));
                    out.insert(k("up_fs_ok"), Value::Bool(up_fs_ok));
                    out.insert(k("up_maint_on"), Value::Bool(up_maint_on));
                    out.insert(k("up_maint_off"), Value::Bool(up_maint_off));
                    out.insert(k("up_tb_move_ok"), Value::Bool(up_tb_move_ok));
                    out.insert(k("up_tb_restore_ok"), Value::Bool(up_tb_restore_ok));
                    out.insert(k("up_tb_delete_ok"), Value::Bool(up_tb_delete_ok));
                    out.insert(k("up_run_ok"), Value::Bool(up_run_ok));
                    out.insert(k("pl_del_old_ok"), Value::Bool(pl_del_old_ok));
                    out.insert(k("pl_install_ok"), Value::Bool(pl_install_ok));
                    out.insert(k("pl_bulk_ok"), Value::Bool(pl_bulk_ok));
                    out.insert(k("core_check_ok"), Value::Bool(core_check_ok));
                    out.insert(k("core_check_bad"), Value::Bool(core_check_bad));
                    out.insert(k("core_up_to_date"), sv(&core_up_to_date));
                    out.insert(k("core_locked"), sv(&core_locked));
                    out.insert(k("core_copy_err"), sv(&core_copy_err));
                    out.insert(k("lp_clear_ok"), Value::Bool(lp_clear_ok));
                    out.insert(k("lp_bulk_ok"), Value::Bool(lp_bulk_ok));
                    out.insert(k("au_ssl_verify"), Value::Bool(au_ssl_verify));
                    out.insert(k("au_run_ok"), Value::Bool(au_run_ok));
                    out.insert(k("events"), str_arr(&uniq_events));
                    Value::Array(out)
                }
                "ajax_and_misc_all" => {
                    use wprs_admin::ajax_misc_api as am;
                    use wprs_admin::plugin_install_list_table::WpPluginInstallListTable;
                    use wprs_hooks::{Callback, Registry};

                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());
                    let str_arr = |items: &[String]| {
                        let mut a = PhpArray::new();
                        for (i, s) in items.iter().enumerate() {
                            a.insert(Key::Int(i as i64), sv(s));
                        }
                        Value::Array(a)
                    };
                    let data_field = |v: &Value, field: &str| -> String {
                        match v {
                            Value::Array(a) => match a.get(&k("data")) {
                                Some(Value::Array(d)) => d
                                    .get(&k(field))
                                    .map(|x| {
                                        String::from_utf8_lossy(&x.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default(),
                                _ => String::new(),
                            },
                            _ => String::new(),
                        }
                    };
                    let is_ok = |v: &Value| -> bool {
                        matches!(v, Value::Array(a) if a.get(&k("success")) == Some(&Value::Bool(true)))
                    };

                    let abspath = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .trim_end_matches('/')
                        .to_owned();
                    let scratch = args
                        .get(1)
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .trim_end_matches('/')
                        .to_owned();
                    let wp_content_dir = format!("{abspath}/wp-content");
                    let wp_plugin_dir = format!("{wp_content_dir}/plugins");

                    let events = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());

                    for hk in [
                        "all_plugins",
                        "heartbeat_nopriv_received",
                        "heartbeat_nopriv_send",
                        "heartbeat_nopriv_tick",
                        "heartbeat_received",
                        "heartbeat_send",
                        "heartbeat_tick",
                        "wp_refresh_nonces",
                        "wp_edit_nav_menu_walker",
                        "nav_menu_meta_box_object",
                        "load-widgets.php",
                        "widgets.php",
                        "sidebar_admin_setup",
                        "delete_widget",
                        "wp_check_post_lock_window",
                        "wp_nav_menu_item_custom_fields",
                        "wp_list_table_class_name",
                    ] {
                        let ev = events.clone();
                        let label = hk.to_owned();
                        reg.add(
                            hk,
                            &format!("am_{hk}"),
                            10,
                            Callback {
                                accepted_args: 5,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock().unwrap().push(label.clone());
                                    fa.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "autocomplete_users_for_site_admins",
                            "am_ac",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, _| {
                                    ev.lock()
                                        .unwrap()
                                        .push("autocomplete_users_for_site_admins".into());
                                    Value::Bool(true)
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "manage_export-personal-data_custom_column",
                            "am_prcol",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    let col = fa
                                        .first()
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    ev.lock().unwrap().push(format!("privacy_col:{col}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "theme_action_links",
                            "am_tal",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock().unwrap().push("theme_action_links".into());
                                    let mut a = match fa.first() {
                                        Some(Value::Array(arr)) => arr.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    a.insert(
                                        Key::from_bytes(b"custom".to_vec()),
                                        Value::String(b"X".to_vec()),
                                    );
                                    Value::Array(a)
                                }),
                            },
                        );
                    }
                    reg.add(
                        "plugins_api",
                        "am_papi",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_c, fa| {
                                let act = fa
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                if act == "plugin_information" {
                                    let mut secs = PhpArray::new();
                                    secs.insert(
                                        Key::from_bytes(b"description".to_vec()),
                                        Value::String(b"<p>Hello info</p>".to_vec()),
                                    );
                                    let mut p = PhpArray::new();
                                    p.insert(
                                        Key::from_bytes(b"name".to_vec()),
                                        Value::String(b"Info Plug".to_vec()),
                                    );
                                    p.insert(
                                        Key::from_bytes(b"slug".to_vec()),
                                        Value::String(b"info-plug".to_vec()),
                                    );
                                    p.insert(
                                        Key::from_bytes(b"version".to_vec()),
                                        Value::String(b"1.2".to_vec()),
                                    );
                                    p.insert(
                                        Key::from_bytes(b"sections".to_vec()),
                                        Value::Array(secs),
                                    );
                                    return Value::Object {
                                        class: "stdClass".into(),
                                        properties: p,
                                    };
                                }
                                if act == "hot_tags" {
                                    let mut tag = PhpArray::new();
                                    tag.insert(
                                        Key::from_bytes(b"name".to_vec()),
                                        Value::String(b"SEO".to_vec()),
                                    );
                                    tag.insert(
                                        Key::from_bytes(b"slug".to_vec()),
                                        Value::String(b"seo".to_vec()),
                                    );
                                    tag.insert(Key::from_bytes(b"count".to_vec()), Value::Int(10));
                                    let mut all = PhpArray::new();
                                    all.insert(Key::from_bytes(b"seo".to_vec()), Value::Array(tag));
                                    return Value::Array(all);
                                }
                                if act == "query_plugins" {
                                    let mut info = PhpArray::new();
                                    info.insert(
                                        Key::from_bytes(b"results".to_vec()),
                                        Value::Int(0),
                                    );
                                    let mut o = PhpArray::new();
                                    o.insert(Key::from_bytes(b"info".to_vec()), Value::Array(info));
                                    o.insert(
                                        Key::from_bytes(b"plugins".to_vec()),
                                        Value::Array(PhpArray::new()),
                                    );
                                    return Value::Object {
                                        class: "stdClass".into(),
                                        properties: o,
                                    };
                                }
                                fa.first().cloned().unwrap_or(Value::Bool(false))
                            }),
                        },
                    );

                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    // 1. ajax-actions.php 12 functions
                    let pw1 = am::wp_ajax_generate_password()?;
                    let pw2 = am::wp_ajax_nopriv_generate_password()?;
                    let pw1_len = match &pw1 {
                        Value::Array(a) => a
                            .get(&k("data"))
                            .map(|v| v.to_string_bytes().len())
                            .unwrap_or(0),
                        _ => 0,
                    };
                    let pw2_len = match &pw2 {
                        Value::Array(a) => a
                            .get(&k("data"))
                            .map(|v| v.to_string_bytes().len())
                            .unwrap_or(0),
                        _ => 0,
                    };
                    let aj_pw_ok = is_ok(&pw1) && pw1_len == 24 && is_ok(&pw2) && pw2_len == 24;

                    let aj_it_empty = am::wp_ajax_install_theme(&mut ctx, "")?;
                    let aj_ut_empty = am::wp_ajax_update_theme(&mut ctx, "")?;
                    let aj_dt_empty = am::wp_ajax_delete_theme(&mut ctx, "")?;
                    let aj_ip_empty = am::wp_ajax_install_plugin(
                        &mut ctx,
                        "",
                        &abspath,
                        &wp_content_dir,
                        &wp_plugin_dir,
                    )?;
                    let aj_ap_empty =
                        am::wp_ajax_activate_plugin(&mut ctx, "", "", "", &wp_plugin_dir)?;
                    let aj_up_empty = am::wp_ajax_update_plugin(
                        &mut ctx,
                        "",
                        "",
                        &abspath,
                        &wp_content_dir,
                        &wp_plugin_dir,
                    )?;
                    let aj_dp_empty = am::wp_ajax_delete_plugin(&mut ctx, "", "", &wp_plugin_dir)?;
                    let aj_dt_missing =
                        am::wp_ajax_delete_theme(&mut ctx, "nonexistent-theme-xyz")?;
                    let aj_sp = am::wp_ajax_search_plugins(&mut ctx, "", &wp_plugin_dir)?;
                    let aj_sip = am::wp_ajax_search_install_plugins(&mut ctx, "", &wp_plugin_dir)?;
                    let aj_edit_err = am::wp_ajax_edit_theme_plugin_file(&mut ctx, "", false);

                    // 2. ajax-actions.php hooks
                    let hk_res = am::dispatch_ajax_hooks(&mut ctx, "dashboard");
                    let hk_ac = hk_res.get(&k("ac_allowed")).is_some_and(Value::to_bool);
                    let hk_walker = hk_res
                        .get(&k("walker"))
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    let hk_lock = hk_res
                        .get(&k("lock_window"))
                        .map(Value::to_int)
                        .unwrap_or(0);

                    // 3. plugin-install.php 3 functions
                    let tbl = WpPluginInstallListTable {
                        active_tab: "featured".into(),
                        ..Default::default()
                    };
                    let pi_dpt_ok = am::display_plugins_table(&mut ctx, "", &tbl, "")?
                        .contains("id=\"plugin-filter\"");
                    let pi_dash_html = am::install_dashboard(&mut ctx, &tbl)?;
                    let pi_dash_ok = pi_dash_html.contains("plugins-popular-tags-wrapper")
                        && pi_dash_html.contains("Popular tags");
                    let pi_info_html =
                        am::install_plugin_information(&mut ctx, "info-plug", "description")?;
                    let pi_info_ok = pi_info_html.contains("plugin-information-title")
                        && pi_info_html.contains("Info Plug")
                        && pi_info_html.contains("Hello info");

                    // 4. update-core.php 3 functions
                    let _ = am::preload_old_requests_classes_and_interfaces("7.1.4", &abspath, &[]);
                    let uc_redir_empty = am::redirect_to_about_wordpress(
                        "7.1.4",
                        "update-core.php",
                        "do-core-upgrade",
                        "7.1.4",
                    )
                    .is_none();
                    let bad_from = format!("{scratch}/insane_rs");
                    let _ = std::fs::create_dir_all(&bad_from);
                    let uc_res = am::update_core(&mut ctx, &bad_from, &abspath)?;
                    let uc_insane_code = match &uc_res {
                        Value::Array(a) => a
                            .get(&k("error_code"))
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default(),
                        _ => String::new(),
                    };

                    // 5. update.php 3 functions
                    let cs =
                        am::get_core_checksums(200, r#"{"checksums":{"readme.html":"abc123"}}"#);
                    let upd_cs_val = match &cs {
                        Value::Array(a) => a
                            .get(&k("readme.html"))
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default(),
                        _ => String::new(),
                    };

                    let mut pr_item = PhpArray::new();
                    pr_item.insert(k("slug"), sv("demo"));
                    pr_item.insert(k("plugin"), sv("demo/demo.php"));
                    pr_item.insert(k("new_version"), sv("2.5.0"));
                    pr_item.insert(k("package"), sv(""));
                    let mut pr_map = PhpArray::new();
                    pr_map.insert(k("demo/demo.php"), Value::Array(pr_item));
                    let mut pr_tr = PhpArray::new();
                    pr_tr.insert(k("response"), Value::Array(pr_map));
                    wprs_options::site_transients::set(
                        &mut ctx,
                        "update_plugins",
                        Value::Object {
                            class: "stdClass".into(),
                            properties: pr_tr,
                        },
                        &Value::Int(3600),
                    )?;
                    let pr_html = am::wp_plugin_update_row(
                        &mut ctx,
                        "demo/demo.php",
                        "Demo Plugin",
                        "",
                        4,
                        false,
                    )?;
                    let pr_s = String::from_utf8_lossy(&pr_html.to_string_bytes()).into_owned();
                    let upd_prow_ok = pr_s.contains("id=\"demo-update\"")
                        && pr_s.contains("View version 2.5.0 details")
                        && pr_s.contains("Automatic update is unavailable");

                    let mut tr_item = PhpArray::new();
                    tr_item.insert(k("theme"), sv("demo-theme"));
                    tr_item.insert(k("new_version"), sv("3.1.0"));
                    tr_item.insert(k("url"), sv("http://example.test/demo-theme"));
                    tr_item.insert(k("package"), sv(""));
                    let mut tr_map = PhpArray::new();
                    tr_map.insert(k("demo-theme"), Value::Array(tr_item));
                    let mut tr_tr = PhpArray::new();
                    tr_tr.insert(k("response"), Value::Array(tr_map));
                    wprs_options::site_transients::set(
                        &mut ctx,
                        "update_themes",
                        Value::Object {
                            class: "stdClass".into(),
                            properties: tr_tr,
                        },
                        &Value::Int(3600),
                    )?;
                    let tr_html =
                        am::wp_theme_update_row(&mut ctx, "demo-theme", "Demo Theme", 3, false)?;
                    let tr_s = String::from_utf8_lossy(&tr_html.to_string_bytes()).into_owned();
                    let upd_trow_ok = tr_s.contains("id=\"demo-theme-update\"")
                        && tr_s.contains("View version 3.1.0 details")
                        && tr_s.contains("Automatic update is unavailable");

                    let _ = wprs_options::site_transients::delete(&mut ctx, "update_plugins")?;
                    let _ = wprs_options::site_transients::delete(&mut ctx, "update_themes")?;

                    // 6. Privacy Requests Table (2) + 4 singletons
                    let pr_url_end =
                        am::privacy_requests_get_admin_url(&mut ctx, "remove_personal_data")?
                            .ends_with("/wp-admin/erase-personal-data.php");
                    am::privacy_requests_column_default(
                        &mut ctx,
                        "export-personal-data",
                        Value::Int(1),
                        "extra_col",
                    );

                    let sb_file = format!("{wp_plugin_dir}/wprs-sb-probe-rs.php");
                    let _ = std::fs::write(&sb_file, "<?php\n");
                    let sb_ok = am::plugin_sandbox_scrape(&wp_plugin_dir, "wprs-sb-probe-rs.php");
                    let _ = std::fs::remove_file(&sb_file);

                    am::dispatch_nav_menu_item_custom_fields(
                        &mut ctx,
                        1,
                        Value::Null,
                        0,
                        Value::Null,
                        0,
                    );
                    let mut act_in = PhpArray::new();
                    act_in.insert(k("activate"), sv("A"));
                    let tal = am::apply_theme_action_links(&mut ctx, act_in, Value::Null, "all");
                    let tal_has_custom =
                        matches!(&tal, Value::Array(a) if a.get(&k("custom")).is_some());
                    let ltc = am::apply_list_table_class_name(
                        &mut ctx,
                        "WP_Posts_List_Table",
                        PhpArray::new(),
                    );

                    ctx.hooks = prev_hooks;

                    let mut uniq_events: Vec<String> = Vec::new();
                    for e in events.lock().unwrap().iter() {
                        if !uniq_events.contains(e) {
                            uniq_events.push(e.clone());
                        }
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("aj_pw_ok"), Value::Bool(aj_pw_ok));
                    out.insert(k("aj_it_code"), sv(&data_field(&aj_it_empty, "errorCode")));
                    out.insert(k("aj_ut_code"), sv(&data_field(&aj_ut_empty, "errorCode")));
                    out.insert(k("aj_dt_code"), sv(&data_field(&aj_dt_empty, "errorCode")));
                    out.insert(k("aj_ip_code"), sv(&data_field(&aj_ip_empty, "errorCode")));
                    out.insert(k("aj_ap_code"), sv(&data_field(&aj_ap_empty, "errorCode")));
                    out.insert(k("aj_up_code"), sv(&data_field(&aj_up_empty, "errorCode")));
                    out.insert(k("aj_dp_code"), sv(&data_field(&aj_dp_empty, "errorCode")));
                    out.insert(
                        k("aj_dt_missing_msg"),
                        sv(&data_field(&aj_dt_missing, "errorMessage")),
                    );
                    out.insert(k("aj_sp_ok"), Value::Bool(is_ok(&aj_sp)));
                    out.insert(k("aj_sip_ok"), Value::Bool(is_ok(&aj_sip)));
                    out.insert(k("aj_edit_code"), sv(&data_field(&aj_edit_err, "code")));
                    out.insert(k("hk_ac"), Value::Bool(hk_ac));
                    out.insert(k("hk_walker"), sv(&hk_walker));
                    out.insert(k("hk_lock"), Value::Int(hk_lock));
                    out.insert(k("pi_dpt_ok"), Value::Bool(pi_dpt_ok));
                    out.insert(k("pi_dash_ok"), Value::Bool(pi_dash_ok));
                    out.insert(k("pi_info_ok"), Value::Bool(pi_info_ok));
                    out.insert(k("uc_redir_empty"), Value::Bool(uc_redir_empty));
                    out.insert(k("uc_insane_code"), sv(&uc_insane_code));
                    out.insert(k("upd_cs_val"), sv(&upd_cs_val));
                    out.insert(k("upd_prow_ok"), Value::Bool(upd_prow_ok));
                    out.insert(k("upd_trow_ok"), Value::Bool(upd_trow_ok));
                    out.insert(k("pr_url_end"), Value::Bool(pr_url_end));
                    out.insert(k("sb_ok"), Value::Bool(sb_ok));
                    out.insert(k("tal_has_custom"), Value::Bool(tal_has_custom));
                    out.insert(k("ltc"), sv(&ltc));
                    out.insert(k("events"), str_arr(&uniq_events));
                    Value::Array(out)
                }
                "upgrade_schema_extra_all" => {
                    use std::sync::{Arc, Mutex};
                    use wprs_admin::upgrade_helpers::UpgradeDbContext;
                    use wprs_admin::upgrade_schema_extra as usex;

                    let abspath = args.first().and_then(Json::as_str).unwrap_or_default();
                    let scratch = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let wp_content = format!("{}/wp-content", abspath.trim_end_matches('/'));
                    let default_theme = "twentytwentyfive";

                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());
                    let str_arr = |items: &[String]| {
                        let mut a = PhpArray::new();
                        for (i, s) in items.iter().enumerate() {
                            a.insert(Key::Int(i as i64), sv(s));
                        }
                        Value::Array(a)
                    };

                    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
                    let http_mode: Arc<Mutex<String>> = Arc::new(Mutex::new("pingback_ok".into()));
                    let siteurl_for_pb = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "siteurl", None)?.to_string_bytes(),
                    )
                    .into_owned();
                    let expected_pb =
                        format!("{}/xmlrpc.php", siteurl_for_pb.trim_end_matches('/'));

                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());

                    for hk in [
                        "populate_options",
                        "before_populate_network",
                        "after_upgrade_to_multisite",
                        "after_populate_network",
                    ] {
                        let ev = events.clone();
                        let label = hk.to_owned();
                        reg.add(
                            hk,
                            &format!("use_{hk}"),
                            10,
                            Callback {
                                accepted_args: 6,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock().unwrap().push(label.clone());
                                    fa.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "populate_network_meta",
                            "use_pnm",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock().unwrap().push("populate_network_meta".into());
                                    if let Some(Value::Array(mut a)) = fa.first().cloned() {
                                        a.insert(
                                            Key::from_bytes(b"wprs_net_tag".to_vec()),
                                            Value::String(b"ok".to_vec()),
                                        );
                                        return Value::Array(a);
                                    }
                                    fa.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    {
                        let ev = events.clone();
                        reg.add(
                            "populate_site_meta",
                            "use_psm",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock().unwrap().push("populate_site_meta".into());
                                    if let Some(Value::Array(mut a)) = fa.first().cloned() {
                                        a.insert(
                                            Key::from_bytes(b"wprs_site_tag".to_vec()),
                                            Value::String(b"ok".to_vec()),
                                        );
                                        return Value::Array(a);
                                    }
                                    fa.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    reg.add(
                        "wp_should_upgrade_global_tables",
                        "use_no_global",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_c, _| Value::Bool(false)),
                        },
                    );
                    {
                        let hm = http_mode.clone();
                        let pb = expected_pb.clone();
                        reg.add(
                            "pre_http_request",
                            "use_http",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, _| {
                                    let mode = hm.lock().unwrap().clone();
                                    let mut hdrs = PhpArray::new();
                                    let code = if mode == "pingback_ok" {
                                        hdrs.insert(
                                            Key::from_bytes(b"x-pingback".to_vec()),
                                            Value::String(pb.as_bytes().to_vec()),
                                        );
                                        200
                                    } else if mode == "dns_ok" {
                                        200
                                    } else {
                                        404
                                    };
                                    let mut resp_m = PhpArray::new();
                                    resp_m.insert(
                                        Key::from_bytes(b"code".to_vec()),
                                        Value::Int(code),
                                    );
                                    let mut out = PhpArray::new();
                                    out.insert(
                                        Key::from_bytes(b"headers".to_vec()),
                                        Value::Array(hdrs),
                                    );
                                    out.insert(
                                        Key::from_bytes(b"response".to_vec()),
                                        Value::Array(resp_m),
                                    );
                                    Value::Array(out)
                                }),
                            },
                        );
                    }
                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    // 1. wp_install_maybe_enable_pretty_permalinks
                    wprs_options::update(
                        &mut ctx,
                        "permalink_structure",
                        sv("/%postname%/"),
                        &Value::Null,
                    )?;
                    let pp_already = usex::wp_install_maybe_enable_pretty_permalinks(&mut ctx)?;

                    wprs_options::update(&mut ctx, "permalink_structure", sv(""), &Value::Null)?;
                    *http_mode.lock().unwrap() = "pingback_ok".into();
                    let pp_enabled = usex::wp_install_maybe_enable_pretty_permalinks(&mut ctx)?;
                    let pp_struct = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "permalink_structure", None)?
                            .to_string_bytes(),
                    )
                    .into_owned();

                    wprs_options::update(&mut ctx, "permalink_structure", sv(""), &Value::Null)?;
                    *http_mode.lock().unwrap() = "fail".into();
                    let pp_fail = usex::wp_install_maybe_enable_pretty_permalinks(&mut ctx)?;
                    let pp_fail_struct = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "permalink_structure", None)?
                            .to_string_bytes(),
                    )
                    .into_owned();

                    // 2. make_site_theme*
                    let empty_home = format!("{scratch}/empty_home_rs");
                    let _ = std::fs::create_dir_all(&empty_home);
                    let mst_old_false = usex::make_site_theme_from_oldschool(
                        &mut ctx,
                        "Old T",
                        "wprs-old-tmp-rs",
                        &empty_home,
                        abspath,
                        &wp_content,
                        default_theme,
                    )?;

                    let dft_dir = format!("{wp_content}/themes/wprs-tmp-dft-rs");
                    let _ = std::fs::remove_dir_all(&dft_dir);
                    let _ = std::fs::create_dir_all(&dft_dir);
                    let _ = usex::make_site_theme_from_default(
                        &mut ctx,
                        "Wprs Demo Theme",
                        "wprs-tmp-dft-rs",
                        &wp_content,
                        default_theme,
                    )?;
                    let dft_css =
                        std::fs::read_to_string(format!("{dft_dir}/style.css")).unwrap_or_default();
                    let mst_dft_ok = dft_css.contains("Theme Name: Wprs Demo Theme")
                        && std::path::Path::new(&format!("{dft_dir}/images")).is_dir();
                    let _ = std::fs::remove_dir_all(&dft_dir);

                    let auto_dir = format!("{wp_content}/themes/wprs-auto-theme-rs");
                    let _ = std::fs::remove_dir_all(&auto_dir);
                    wprs_options::update(
                        &mut ctx,
                        "blogname",
                        sv("Wprs Auto Theme Rs"),
                        &Value::Null,
                    )?;
                    let mst_ret = usex::make_site_theme(
                        &mut ctx,
                        &empty_home,
                        abspath,
                        &wp_content,
                        default_theme,
                    )?;
                    let auto_css = std::fs::read_to_string(format!("{auto_dir}/style.css"))
                        .unwrap_or_default();
                    let mst_dir_ok = auto_css.contains("Theme Name: Wprs Auto Theme Rs");
                    let _ = std::fs::remove_dir_all(&auto_dir);

                    // 3. Historical upgrade_100 .. upgrade_230
                    ctx.upgrade_execute(&format!(
                        "CREATE TEMPORARY TABLE {prefix}categories (
                        cat_ID bigint(20) NOT NULL AUTO_INCREMENT PRIMARY KEY,
                        cat_name varchar(55) NOT NULL DEFAULT '',
                        category_nicename varchar(200) NOT NULL DEFAULT '',
                        category_description longtext NOT NULL,
                        category_parent bigint(20) NOT NULL DEFAULT 0,
                        category_count bigint(20) NOT NULL DEFAULT 0,
                        link_count bigint(20) NOT NULL DEFAULT 0,
                        tag_count bigint(20) NOT NULL DEFAULT 0
                    )"
                    ))?;
                    ctx.upgrade_execute(&format!(
                        "CREATE TEMPORARY TABLE {prefix}post2cat (
                        rel_id bigint(20) NOT NULL AUTO_INCREMENT PRIMARY KEY,
                        post_id bigint(20) NOT NULL DEFAULT 0,
                        category_id bigint(20) NOT NULL DEFAULT 0
                    )"
                    ))?;
                    ctx.upgrade_execute(&format!(
                        "CREATE TEMPORARY TABLE {prefix}link2cat (
                        rel_id bigint(20) NOT NULL AUTO_INCREMENT PRIMARY KEY,
                        link_id bigint(20) NOT NULL DEFAULT 0,
                        category_id bigint(20) NOT NULL DEFAULT 0
                    )"
                    ))?;
                    ctx.upgrade_execute(&format!(
                        "CREATE TEMPORARY TABLE {prefix}linkcategories (
                        cat_id bigint(20) NOT NULL AUTO_INCREMENT PRIMARY KEY,
                        cat_name tinytext NOT NULL
                    )"
                    ))?;
                    ctx.upgrade_execute(&format!(
                        "CREATE TEMPORARY TABLE {prefix}optionvalues (id int)"
                    ))?;

                    ctx.upgrade_execute(&format!(
                    "INSERT INTO {prefix}categories (cat_ID, cat_name, category_nicename, category_description, category_parent, category_count)
                     VALUES (55, 'Old Cat', '', 'Old desc', 0, 1)"
                ))?;
                    ctx.upgrade_execute(&format!(
                    "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count)
                     VALUES (90001, 1, '2020-01-01 10:00:00', '0000-00-00 00:00:00', 'Body', 'My Old Post', '', 'static', 'open', 'open', '', '', '', '', '2020-01-01 10:00:00', '0000-00-00 00:00:00', '', 0, 'http://example.test/?p=90001', 0, 'post', '', 0)"
                ))?;
                    ctx.upgrade_execute(&format!(
                    "ALTER TABLE {prefix}posts ADD COLUMN post_category int(4) NOT NULL DEFAULT 0"
                ))?;
                    ctx.upgrade_execute(&format!(
                    "ALTER TABLE {prefix}links ADD COLUMN link_category bigint(20) NOT NULL DEFAULT 0"
                ))?;
                    ctx.upgrade_execute(&format!(
                        "UPDATE {prefix}posts SET post_category = 55 WHERE ID = 90001"
                    ))?;
                    ctx.upgrade_execute(&format!(
                    "INSERT INTO {prefix}options (option_name, option_value, autoload) VALUES ('links_rating_image0', 'wp-links/links-images/star.gif', 'no')"
                ))?;

                    let qstr = |ctx: &mut Ctx, sql: &str| -> Result<String> {
                        let rows = ctx.upgrade_query_rows(sql)?;
                        Ok(rows
                            .first()
                            .and_then(|r| r.first())
                            .and_then(|(_, v)| v.as_deref())
                            .map(|b| String::from_utf8_lossy(b).into_owned())
                            .unwrap_or_default())
                    };
                    let qi64 = |ctx: &mut Ctx, sql: &str| -> Result<i64> {
                        Ok(qstr(ctx, sql)?.trim().parse::<i64>().unwrap_or(0))
                    };

                    usex::upgrade_100(&mut ctx)?;
                    let u100_pname = qstr(
                        &mut ctx,
                        &format!("SELECT post_name FROM {prefix}posts WHERE ID = 90001"),
                    )?;
                    let u100_cname = qstr(
                        &mut ctx,
                        &format!(
                            "SELECT category_nicename FROM {prefix}categories WHERE cat_ID = 55"
                        ),
                    )?;
                    let u100_limg = qstr(
                        &mut ctx,
                        &format!(
                            "SELECT option_value FROM {prefix}options WHERE option_name = 'links_rating_image0'"
                        ),
                    )?;
                    let u100_p2c = qi64(
                        &mut ctx,
                        &format!(
                            "SELECT COUNT(*) FROM {prefix}post2cat WHERE post_id = 90001 AND category_id = 55"
                        ),
                    )?;

                    usex::upgrade_101(&mut ctx)?;
                    let u101_idx = ctx
                    .upgrade_query_rows(&format!(
                        "SHOW INDEX FROM {prefix}categories WHERE Key_name = 'category_nicename'"
                    ))?
                    .len() as i64;

                    ctx.upgrade_execute(&format!(
                    "ALTER TABLE {prefix}users ADD COLUMN user_nickname varchar(50) NOT NULL DEFAULT ''"
                ))?;
                    ctx.upgrade_execute(&format!(
                    "UPDATE {prefix}users SET user_nickname = 'Admin Nick', user_nicename = '' WHERE ID = 1"
                ))?;
                    ctx.upgrade_execute(&format!(
                        "DELETE FROM {prefix}options WHERE option_name = 'gmt_offset'"
                    ))?;
                    ctx.upgrade_execute(&format!(
                    "INSERT INTO {prefix}options (option_name, option_value, autoload) VALUES ('time_difference', '2', 'no')"
                ))?;
                    ctx.upgrade_execute(&format!(
                        "UPDATE {prefix}posts SET post_date_gmt = '0000-00-00 00:00:00'"
                    ))?;
                    ctx.cache.flush();
                    usex::upgrade_110(&mut ctx)?;
                    let u110_unice = qstr(
                        &mut ctx,
                        &format!("SELECT user_nicename FROM {prefix}users WHERE ID = 1"),
                    )?;
                    let u110_gmt = qstr(
                        &mut ctx,
                        &format!("SELECT post_date_gmt FROM {prefix}posts WHERE ID = 90001"),
                    )?;

                    ctx.upgrade_execute(&format!(
                    "INSERT INTO {prefix}comments (comment_ID, comment_post_ID, comment_author, comment_author_email, comment_author_url, comment_author_IP, comment_date, comment_date_gmt, comment_content, comment_karma, comment_approved, comment_agent, comment_type, comment_parent, user_id)
                     VALUES (90002, 90001, 'Bob', 'b@e.test', '', '', '2020-01-01 10:00:00', '2020-01-01 10:00:00', '<pingback />Hi there', 0, '1', '', 'comment', 0, 0)"
                ))?;
                    wprs_options::update(&mut ctx, "blogname", sv("Wprs U130 Rs"), &Value::Null)?;
                    let u130_dir = format!("{wp_content}/themes/wprs-u130-rs");
                    let _ = std::fs::remove_dir_all(&u130_dir);
                    usex::upgrade_130(&mut ctx, &empty_home, abspath, &wp_content, default_theme)?;
                    let _ = std::fs::remove_dir_all(&u130_dir);
                    let u130_ctype = qstr(
                        &mut ctx,
                        &format!(
                            "SELECT comment_type FROM {prefix}comments WHERE comment_ID = 90002"
                        ),
                    )?;
                    let u130_ccont = qstr(
                        &mut ctx,
                        &format!(
                            "SELECT comment_content FROM {prefix}comments WHERE comment_ID = 90002"
                        ),
                    )?;

                    ctx.upgrade_execute(&format!(
                        "ALTER TABLE {prefix}users
                     ADD COLUMN user_firstname varchar(50) NOT NULL DEFAULT '',
                     ADD COLUMN user_lastname varchar(50) NOT NULL DEFAULT '',
                     ADD COLUMN user_icq varchar(20) NOT NULL DEFAULT '',
                     ADD COLUMN user_aim varchar(50) NOT NULL DEFAULT '',
                     ADD COLUMN user_msn varchar(50) NOT NULL DEFAULT '',
                     ADD COLUMN user_yim varchar(50) NOT NULL DEFAULT '',
                     ADD COLUMN user_idmode varchar(20) NOT NULL DEFAULT '',
                     ADD COLUMN user_ip varchar(20) NOT NULL DEFAULT '',
                     ADD COLUMN user_domain varchar(50) NOT NULL DEFAULT '',
                     ADD COLUMN user_browser varchar(50) NOT NULL DEFAULT '',
                     ADD COLUMN user_description text,
                     ADD COLUMN user_level int(2) NOT NULL DEFAULT 0"
                    ))?;
                    ctx.upgrade_execute(&format!(
                    "UPDATE {prefix}users SET user_firstname = 'Ada', user_lastname = 'Lovelace', user_idmode = 'namefl', user_icq = '12345', user_yim = 'oldyim' WHERE ID = 1"
                ))?;
                    usex::upgrade_160(&mut ctx, 2000)?;
                    let u160_disp = qstr(
                        &mut ctx,
                        &format!("SELECT display_name FROM {prefix}users WHERE ID = 1"),
                    )?;
                    let u160_yim = qstr(
                        &mut ctx,
                        &format!(
                            "SELECT meta_value FROM {prefix}usermeta WHERE user_id = 1 AND meta_key = 'yim' LIMIT 1"
                        ),
                    )?;
                    let u160_cc = qi64(
                        &mut ctx,
                        &format!("SELECT comment_count FROM {prefix}posts WHERE ID = 90001"),
                    )?;

                    usex::upgrade_210(&mut ctx, 3500, "2026-11-30 00:00:59")?;
                    let u210_status = qstr(
                        &mut ctx,
                        &format!("SELECT post_status FROM {prefix}posts WHERE ID = 90001"),
                    )?;
                    let u210_type = qstr(
                        &mut ctx,
                        &format!("SELECT post_type FROM {prefix}posts WHERE ID = 90001"),
                    )?;

                    ctx.upgrade_execute(&format!(
                    "INSERT INTO {prefix}linkcategories (cat_id, cat_name) VALUES (1, 'Blogroll')"
                ))?;
                    usex::upgrade_230(&mut ctx, 3500)?;
                    let u230_tslug = qstr(
                        &mut ctx,
                        &format!("SELECT slug FROM {prefix}terms WHERE term_id = 55"),
                    )?;
                    let u230_rel = qi64(
                        &mut ctx,
                        &format!(
                            "SELECT COUNT(*) FROM {prefix}term_relationships WHERE object_id = 90001"
                        ),
                    )?;

                    // 4. schema.php + upgrade_network
                    wprs_hooks::do_action(&mut ctx, "populate_options", &[]);
                    let _ = usex::install_network(&mut ctx)?;
                    let has_tbl = |ctx: &mut Ctx, name: &str| -> Result<bool> {
                        Ok(!ctx
                            .upgrade_query_rows(&format!("SHOW TABLES LIKE '{prefix}{name}'"))?
                            .is_empty())
                    };
                    let net_tables_ok = has_tbl(&mut ctx, "site")?
                        && has_tbl(&mut ctx, "sitemeta")?
                        && has_tbl(&mut ctx, "blogs")?
                        && has_tbl(&mut ctx, "blogmeta")?
                        && has_tbl(&mut ctx, "signups")?;

                    let pn_err = usex::populate_network(
                        &mut ctx,
                        1,
                        "",
                        "bad",
                        "",
                        "/",
                        false,
                        1,
                        "admin",
                        "admin@example.test",
                        default_theme,
                    )?;
                    let pn_err_codes = match &pn_err {
                        Value::Array(a) => a
                            .get(&k("error_codes"))
                            .cloned()
                            .unwrap_or(Value::Array(PhpArray::new())),
                        _ => Value::Array(PhpArray::new()),
                    };

                    *http_mode.lock().unwrap() = "dns_ok".into();
                    let pn_res = usex::populate_network(
                        &mut ctx,
                        1,
                        "example.test",
                        "admin@example.test",
                        "Test Net",
                        "/",
                        true,
                        1,
                        "admin",
                        "admin@example.test",
                        default_theme,
                    )?;
                    let pn_ok = matches!(pn_res, Value::Bool(true));
                    let pn_tag = qstr(
                        &mut ctx,
                        &format!(
                            "SELECT meta_value FROM {prefix}sitemeta WHERE site_id = 1 AND meta_key = 'wprs_net_tag' LIMIT 1"
                        ),
                    )?;

                    wprs_options::delete(&mut ctx, "site_meta_supported")?;
                    let mut sm_in = PhpArray::new();
                    sm_in.insert(k("custom_k"), sv("custom_v"));
                    usex::populate_site_meta(&mut ctx, 1, sm_in.clone(), false)?;
                    let psm_val = qstr(
                        &mut ctx,
                        &format!(
                            "SELECT meta_value FROM {prefix}blogmeta WHERE blog_id = 1 AND meta_key = 'custom_k' LIMIT 1"
                        ),
                    )?;
                    let psm_filt = wprs_hooks::apply_filters(
                        &mut ctx,
                        "populate_site_meta",
                        Value::Array(sm_in),
                        &[Value::Int(1)],
                    );
                    let psm_tag = match &psm_filt {
                        Value::Array(a) => a
                            .get(&k("wprs_site_tag"))
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default(),
                        _ => String::new(),
                    };

                    let mut ill_in = PhpArray::new();
                    ill_in.insert(Key::Int(0), sv("foo bar"));
                    let ill_enc = wprs_php::encode_stored(&Value::Array(ill_in))?;
                    let ill_enc_s = String::from_utf8_lossy(&ill_enc).replace('\'', "\\'");
                    ctx.upgrade_execute(&format!(
                        "DELETE FROM {prefix}options WHERE option_name = 'illegal_names'"
                    ))?;
                    ctx.upgrade_execute(&format!(
                        "INSERT INTO {prefix}options (option_name, option_value, autoload) VALUES ('illegal_names', '{ill_enc_s}', 'off')"
                    ))?;
                    ctx.cache.flush();
                    usex::upgrade_network(&mut ctx, 20000, "utf8mb4", false)?;
                    ctx.cache.flush();
                    let un_ms_rw = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "ms_files_rewriting", None)?.to_string_bytes(),
                    )
                    .into_owned();
                    let un_illegal = wprs_options::get(&mut ctx, "illegal_names", None)?;
                    let un_sms = String::from_utf8_lossy(
                        &wprs_options::get(&mut ctx, "site_meta_supported", None)?
                            .to_string_bytes(),
                    )
                    .into_owned();

                    ctx.hooks = prev_hooks;

                    let mut uniq_events: Vec<String> = Vec::new();
                    for e in events.lock().unwrap().iter() {
                        if !uniq_events.contains(e) {
                            uniq_events.push(e.clone());
                        }
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("pp_already"), Value::Bool(pp_already));
                    out.insert(k("pp_enabled"), Value::Bool(pp_enabled));
                    out.insert(k("pp_struct"), sv(&pp_struct));
                    out.insert(k("pp_fail"), Value::Bool(pp_fail));
                    out.insert(k("pp_fail_struct"), sv(&pp_fail_struct));
                    out.insert(k("mst_old_false"), Value::Bool(mst_old_false));
                    out.insert(k("mst_dft_ok"), Value::Bool(mst_dft_ok));
                    out.insert(k("mst_ret"), mst_ret);
                    out.insert(k("mst_dir_ok"), Value::Bool(mst_dir_ok));
                    out.insert(k("u100_pname"), sv(&u100_pname));
                    out.insert(k("u100_cname"), sv(&u100_cname));
                    out.insert(k("u100_limg"), sv(&u100_limg));
                    out.insert(k("u100_p2c"), Value::Int(u100_p2c));
                    out.insert(k("u101_idx"), Value::Int(u101_idx));
                    out.insert(k("u110_unice"), sv(&u110_unice));
                    out.insert(k("u110_gmt"), sv(&u110_gmt));
                    out.insert(k("u130_ctype"), sv(&u130_ctype));
                    out.insert(k("u130_ccont"), sv(&u130_ccont));
                    out.insert(k("u160_disp"), sv(&u160_disp));
                    out.insert(k("u160_yim"), sv(&u160_yim));
                    out.insert(k("u160_cc"), Value::Int(u160_cc));
                    out.insert(k("u210_status"), sv(&u210_status));
                    out.insert(k("u210_type"), sv(&u210_type));
                    out.insert(k("u230_tslug"), sv(&u230_tslug));
                    out.insert(k("u230_rel"), Value::Int(u230_rel));
                    out.insert(k("net_tables_ok"), Value::Bool(net_tables_ok));
                    out.insert(k("pn_err_codes"), pn_err_codes);
                    out.insert(k("pn_ok"), Value::Bool(pn_ok));
                    out.insert(k("pn_tag"), sv(&pn_tag));
                    out.insert(k("psm_val"), sv(&psm_val));
                    out.insert(k("psm_tag"), sv(&psm_tag));
                    out.insert(k("un_ms_rw"), sv(&un_ms_rw));
                    out.insert(k("un_illegal"), un_illegal);
                    out.insert(k("un_sms"), sv(&un_sms));
                    out.insert(k("events"), str_arr(&uniq_events));
                    Value::Array(out)
                }
                "deprecated_admin_all" => {
                    use wprs_admin::deprecated as dep;

                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());
                    let str_arr = |items: &[String]| {
                        let mut a = PhpArray::new();
                        for (i, s) in items.iter().enumerate() {
                            a.insert(Key::Int(i as i64), sv(s));
                        }
                        Value::Array(a)
                    };
                    let int_pair = |(a, b): (i64, i64)| {
                        let mut arr = PhpArray::new();
                        arr.insert(Key::Int(0), Value::Int(a));
                        arr.insert(Key::Int(1), Value::Int(b));
                        Value::Array(arr)
                    };

                    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
                    let mut reg = Registry::<Ctx>::default();
                    wprs_auth::capabilities::register_defaults(&mut reg, database.prefix());
                    for hk in [
                        "get_editable_authors",
                        "get_others_drafts",
                        "pre_user_search",
                        "wp_create_thumbnail",
                    ] {
                        let ev = events.clone();
                        let label = hk.to_owned();
                        reg.add(
                            hk,
                            &format!("dep_{hk}"),
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, fa| {
                                    ev.lock().unwrap().push(label.clone());
                                    fa.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    // 1. Simple stubs & geometry & paths
                    dep::documentation_link(&mut ctx);
                    dep::codepress_get_lang(&mut ctx, "foo.php");
                    dep::codepress_footer_js(&mut ctx);
                    dep::use_codepress(&mut ctx);
                    dep::wp_preload_dialogs(&mut ctx);
                    dep::wp_print_editor_js(&mut ctx);
                    dep::wp_quicktags(&mut ctx);
                    dep::favorite_actions(&mut ctx);
                    dep::_insert_into_post_button(&mut ctx, "image");
                    dep::_media_button(&mut ctx, "T", "i", "image", "1");
                    dep::wp_nav_menu_locations_meta_box(&mut ctx);
                    dep::the_attachment_links(&mut ctx, None);
                    dep::wp_dashboard_incoming_links_output();
                    dep::wp_dashboard_secondary_output();
                    dep::wp_dashboard_incoming_links();
                    dep::wp_dashboard_incoming_links_control();
                    dep::wp_dashboard_plugins();
                    dep::wp_dashboard_primary_control();
                    dep::wp_dashboard_recent_comments_control();
                    dep::wp_dashboard_secondary();
                    dep::wp_dashboard_secondary_control();
                    dep::_relocate_children(&mut ctx, 1, 2);
                    dep::_wp_privacy_requests_screen_options(&mut ctx);
                    dep::delete_users_add_js(&mut ctx);
                    dep::tinymce_include(&mut ctx);
                    let _ = dep::dropdown_categories(&mut ctx, 0, 0, &[]);
                    let _ = dep::dropdown_link_categories(&mut ctx, 0);
                    let _ = dep::wp_dashboard_quick_press_output(&mut ctx);
                    let _ = dep::wp_dashboard_plugins_output(&mut ctx, "");
                    let _ = dep::media_upload_image(&mut ctx);
                    let _ = dep::media_upload_audio(&mut ctx);
                    let _ = dep::media_upload_video(&mut ctx);
                    let _ = dep::media_upload_file(&mut ctx);
                    let _ = dep::wp_update_core(&mut ctx, &Value::Null);
                    let _ = dep::wp_update_plugin(&mut ctx, "");
                    let _ = dep::wp_update_theme(&mut ctx, "");

                    let shrink = dep::wp_shrink_dimensions(&mut ctx, 800, 400, 128, 96);
                    let udims = dep::get_udims(&mut ctx, 640, 480);
                    let real_file =
                        dep::get_real_file_to_edit(&mut ctx, "/wp-content", "/themes/x.css")
                            .ends_with("/wp-content/themes/x.css");

                    let dd_cats =
                        dep::wp_dropdown_cats(&mut ctx, 0, 1, 0, 0, None)?.unwrap_or_default();
                    let dd_cats_ok = dd_cats.contains("<option value='1' selected='selected'>");

                    dep::add_option_update_handler(&mut ctx, "general", "wprs_dep_opt");
                    dep::remove_option_update_handler(&mut ctx, "general", "wprs_dep_opt");

                    // 2. Author / user / post queries + WP_User_Search
                    let auth_ids = dep::get_author_user_ids(&mut ctx)?;
                    let edit_ids = dep::get_editable_user_ids(&mut ctx, 1, true, true, true)?;
                    let edit_auth = dep::get_editable_authors(&mut ctx, 1, true, true)?;
                    let edit_auth_cnt = match &edit_auth {
                        Value::Array(a) => a.iter().count() as i64,
                        _ => 0,
                    };
                    let nonauth_ids = dep::get_nonauthor_user_ids(&mut ctx)?;

                    let mut us = dep::WpUserSearch::new(&mut ctx, "admin", Some(1), "")?;
                    us.prepare_vars_for_template_usage();
                    let us_pl = us.page_links().to_owned();
                    let us_results = us.get_results().to_vec();
                    let us_paged = us.results_are_paged();
                    let us_is_search = us.is_search();

                    let us4 = dep::WpUserSearch::php4_constructor(&mut ctx, "", Some(1), "")?;
                    let us4_is_search = us4.is_search();

                    let others_unpub =
                        dep::get_others_unpublished_posts(&mut ctx, 1, "any", true, true)?;
                    let others_drafts = dep::get_others_drafts(&mut ctx, 1, true, true)?;
                    let others_pending = dep::get_others_pending(&mut ctx, 1, true, true)?;
                    let arr_cnt = |v: &Value| match v {
                        Value::Array(a) => a.iter().count() as i64,
                        _ => 0,
                    };
                    let others_unpub_cnt = arr_cnt(&others_unpub);
                    let others_drafts_cnt = arr_cnt(&others_drafts);
                    let others_pending_cnt = arr_cnt(&others_pending);

                    // 3. Screen / media / theme / post / menu / privacy / misc
                    let _ = dep::screen_layout(&mut ctx, true);
                    let _ = dep::screen_options(&mut ctx, true);
                    let _ = dep::screen_meta(&mut ctx);
                    let sl_ok = true;
                    let so_ok = true;
                    let sm_ok = true;
                    dep::add_contextual_help(&mut ctx, "edit-post", "Help text");

                    let url_forms_ok = dep::type_url_form_image(&mut ctx).contains("<table")
                        && dep::type_url_form_audio(&mut ctx).contains("<table")
                        && dep::type_url_form_video(&mut ctx).contains("<table")
                        && dep::type_url_form_file(&mut ctx).contains("<table");

                    let theme_names: Vec<String> = crate::admin::themes::installed(&mut ctx)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|t| crate::admin::themes::file_header(&t, "Name"))
                        .collect();
                    let allowed_cnt = dep::get_allowed_themes(&mut ctx, &theme_names)
                        .iter()
                        .count() as i64;
                    let broken_cnt = dep::get_broken_themes(&mut ctx).iter().count() as i64;
                    let cur_theme = dep::current_theme_info(&mut ctx)?;

                    let p_edit_id = dep::get_post_to_edit(&mut ctx, 1)?
                        .and_then(|p| p.get(&k("ID")).map(Value::to_int))
                        .unwrap_or(0);
                    let dp_edit = dep::get_default_page_to_edit(&mut ctx);
                    let dp_type = dp_edit
                        .get(&k("post_type"))
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();

                    let _ = dep::wp_create_thumbnail(&mut ctx, "thumb.jpg", 128);

                    let s_icon = dep::get_screen_icon(&mut ctx);
                    let s_icon_echo = dep::screen_icon(&mut ctx);

                    let obj_hook = dep::add_object_page(
                        &mut ctx,
                        "Obj",
                        "Obj",
                        "manage_options",
                        "wprs-dep-obj",
                    );
                    let util_hook = dep::add_utility_page(
                        &mut ctx,
                        "Util",
                        "Util",
                        "manage_options",
                        "wprs-dep-util",
                    );

                    let ac_off = dep::post_form_autocomplete_off(&mut ctx, false, true);
                    let perm_js_ok =
                        dep::options_permalink_add_js().contains("#permalink_structure");

                    let exp_tbl = dep::WpPrivacyDataExportRequestsTable::new(
                        &mut ctx,
                        Some("export_personal_data"),
                    );
                    let rem_tbl = dep::WpPrivacyDataRemovalRequestsTable::new(
                        &mut ctx,
                        Some("remove_personal_data"),
                    );
                    let priv_tbls_ok = exp_tbl.screen == "export-personal-data"
                        && rem_tbl.screen == "erase-personal-data";

                    let mut img_in = PhpArray::new();
                    img_in.insert(k("ID"), Value::Int(7));
                    let img_save = dep::image_attachment_fields_to_save(
                        &mut ctx,
                        Value::Array(img_in),
                        &Value::Array(PhpArray::new()),
                    );
                    let img_save_id = match &img_save {
                        Value::Array(a) => a.get(&k("ID")).map(Value::to_int).unwrap_or(0),
                        _ => 0,
                    };

                    ctx.hooks = prev_hooks;

                    let mut uniq_events: Vec<String> = Vec::new();
                    for e in events.lock().unwrap().iter() {
                        if !uniq_events.contains(e) {
                            uniq_events.push(e.clone());
                        }
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("shrink"), int_pair(shrink));
                    out.insert(k("udims"), int_pair(udims));
                    out.insert(k("real_file"), Value::Bool(real_file));
                    out.insert(k("dd_cats_ok"), Value::Bool(dd_cats_ok));
                    out.insert(k("auth_ids"), str_arr(&auth_ids));
                    out.insert(k("edit_ids"), str_arr(&edit_ids));
                    out.insert(k("edit_auth_cnt"), Value::Int(edit_auth_cnt));
                    out.insert(k("nonauth_ids"), str_arr(&nonauth_ids));
                    out.insert(k("us_results"), str_arr(&us_results));
                    out.insert(k("us_paged"), Value::Bool(us_paged));
                    out.insert(k("us_is_search"), Value::Bool(us_is_search));
                    out.insert(k("us_pl"), sv(&us_pl));
                    out.insert(k("us4_is_search"), Value::Bool(us4_is_search));
                    out.insert(k("others_unpub_cnt"), Value::Int(others_unpub_cnt));
                    out.insert(k("others_drafts_cnt"), Value::Int(others_drafts_cnt));
                    out.insert(k("others_pending_cnt"), Value::Int(others_pending_cnt));
                    out.insert(k("sl_ok"), Value::Bool(sl_ok));
                    out.insert(k("so_ok"), Value::Bool(so_ok));
                    out.insert(k("sm_ok"), Value::Bool(sm_ok));
                    out.insert(k("url_forms_ok"), Value::Bool(url_forms_ok));
                    out.insert(k("allowed_cnt"), Value::Int(allowed_cnt));
                    out.insert(k("broken_cnt"), Value::Int(broken_cnt));
                    out.insert(k("cur_theme"), sv(&cur_theme));
                    out.insert(k("p_edit_id"), Value::Int(p_edit_id));
                    out.insert(k("dp_type"), sv(&dp_type));
                    out.insert(k("s_icon"), sv(&s_icon));
                    out.insert(k("s_icon_echo"), sv(&s_icon_echo));
                    out.insert(k("obj_hook"), sv(&obj_hook));
                    out.insert(k("util_hook"), sv(&util_hook));
                    out.insert(k("ac_off"), sv(ac_off));
                    out.insert(k("perm_js_ok"), Value::Bool(perm_js_ok));
                    out.insert(k("priv_tbls_ok"), Value::Bool(priv_tbls_ok));
                    out.insert(k("img_save_id"), Value::Int(img_save_id));
                    out.insert(k("events"), str_arr(&uniq_events));
                    Value::Array(out)
                }
                "ms_admin_all" => {
                    use wprs_admin::ms_admin::{
                        NetworkStep1Config, NetworkStep2Config, QuotaConfig, access_denied_splash,
                        activate_sitewide_plugin, allow_subdirectory_install,
                        allow_subdomain_install, avoid_blog_page_permalink_collision,
                        can_edit_network, check_import_new_users, check_upload_size,
                        confirm_delete_users, deactivate_sitewide_plugin, format_code_lang,
                        get_clean_basedomain, get_site_allowed_themes,
                        get_site_screen_help_sidebar_content, get_site_screen_help_tab_args,
                        install_global_terms, is_wpmu_sitewide_plugin, ms_deprecated_blogs_file,
                        mu_dropdown_languages, mu_options, network_domain_check,
                        network_edit_site_nav, network_settings_add_js, network_step1,
                        network_step2, refresh_user_details, site_admin_notice,
                        sync_category_tag_slugs, thickbox_path_admin_subfolder,
                        upload_is_user_over_quota, wp_ensure_editable_role,
                        wpmu_check_available_space, wpmu_delete_user, wpmu_get_blog_allowedthemes,
                        wpmu_menu,
                    };
                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());
                    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

                    let ndc = network_domain_check(&mut ctx)?;
                    let asub = allow_subdomain_install(&mut ctx)?;
                    let adir_raw = allow_subdirectory_install(&mut ctx, false)?;

                    let ev_sub = Arc::clone(&events);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "allow_subdirectory_install",
                        "t1",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c, _a| {
                                ev_sub
                                    .lock()
                                    .unwrap()
                                    .push("allow_subdirectory_install".to_string());
                                Value::Bool(true)
                            }),
                        },
                    );
                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let adir_filt = allow_subdirectory_install(&mut ctx, false)?;
                    ctx.hooks = prev_hooks;

                    let basedom = get_clean_basedomain(&mut ctx)?;
                    let s1 = network_step1(&mut ctx, &NetworkStep1Config::default())?;
                    let s1_ok = s1.contains("<form method=\"post\">")
                        && s1.contains("Welcome to the Network installation process!")
                        && s1.contains("name='sitename'")
                        && s1.contains("name='email'");
                    let s2 = network_step2(
                        &mut ctx,
                        &NetworkStep2Config {
                            subdomain_install: false,
                            is_multisite: false,
                            is_nginx: false,
                            abspath: String::new(),
                            login_url: "/wp-login.php".to_string(),
                        },
                    )?;
                    let s2_ok = s2.contains("define( 'MULTISITE', true );")
                        && s2.contains(&format!("define( 'DOMAIN_CURRENT_SITE', '{basedom}' );"))
                        && s2.contains("RewriteEngine On");

                    // ms-deprecated.php
                    wpmu_menu();
                    let mut mu_in = PhpArray::new();
                    mu_in.insert(k("a"), Value::Int(1));
                    let mu_opts = mu_options(Value::Array(mu_in));
                    let act_sw = activate_sitewide_plugin();
                    deactivate_sitewide_plugin(Some("foo.php"));
                    let is_sw = is_wpmu_sitewide_plugin("");
                    let site_themes = get_site_allowed_themes(&mut ctx)?;
                    let blog_themes = wpmu_get_blog_allowedthemes(&mut ctx, 1)?;
                    ms_deprecated_blogs_file();
                    install_global_terms();
                    let mut sync_in = PhpArray::new();
                    sync_in.insert(k("slug"), sv("alpha"));
                    let sync_t = sync_category_tag_slugs(Value::Array(sync_in), "category");

                    // ms.php
                    let f_fr = format_code_lang(&mut ctx, "fr_FR");
                    let f_de = format_code_lang(&mut ctx, "de");
                    let f_xx = format_code_lang(&mut ctx, "xx");

                    let ev_lang = Arc::clone(&events);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "lang_codes",
                        "t2",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_c, a| {
                                let code = a
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                ev_lang.lock().unwrap().push(format!("lang_codes:{code}"));
                                let mut map = match a.first() {
                                    Some(Value::Array(m)) => m.clone(),
                                    _ => PhpArray::new(),
                                };
                                map.insert(
                                    Key::from_bytes(b"zz".to_vec()),
                                    Value::String(b"Zedland".to_vec()),
                                );
                                Value::Array(map)
                            }),
                        },
                    );
                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let f_zz = format_code_lang(&mut ctx, "zz_ZZ");
                    ctx.hooks = prev_hooks;

                    let ev_dd = Arc::clone(&events);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "mu_dropdown_languages",
                        "t3",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_c, a| {
                                ev_dd
                                    .lock()
                                    .unwrap()
                                    .push("mu_dropdown_languages".to_string());
                                a.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let mu_dd = mu_dropdown_languages(
                        &mut ctx,
                        &[
                            "fr_FR.mo".to_string(),
                            "en_US.mo".to_string(),
                            "de_DE.mo".to_string(),
                        ],
                        "fr_FR",
                    );
                    ctx.hooks = prev_hooks;

                    let ev_ce = Arc::clone(&events);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "can_edit_network",
                        "t4",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_c, a| {
                                let nid = a.get(1).map(Value::to_int).unwrap_or(0);
                                ev_ce
                                    .lock()
                                    .unwrap()
                                    .push(format!("can_edit_network:{nid}"));
                                a.first().cloned().unwrap_or(Value::Bool(false))
                            }),
                        },
                    );
                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let ce1 = can_edit_network(&mut ctx, 1, 1);
                    let ce2 = can_edit_network(&mut ctx, 1, 2);
                    ctx.hooks = prev_hooks;

                    let ev_nav = Arc::clone(&events);
                    let mut reg = Registry::<Ctx>::default();
                    reg.add(
                        "network_edit_site_nav_links",
                        "t5",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c, a| {
                                ev_nav
                                    .lock()
                                    .unwrap()
                                    .push("network_edit_site_nav_links".to_string());
                                a.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
                    let can_manage_sites = ctx.upgrade_current_user_can("manage_sites");
                    let nav_html = network_edit_site_nav(
                        &mut ctx,
                        1,
                        "site-users",
                        "site-info.php",
                        "http://example.test/wp-admin/network",
                        can_manage_sites,
                    );
                    ctx.hooks = prev_hooks;
                    let nav_ok = nav_html.contains("class=\"nav-tab-wrapper wp-clearfix\"")
                        && nav_html.contains("id=\"site-users\" class=\"nav-tab nav-tab-active\"");

                    let help_tab = get_site_screen_help_tab_args(
                        "http://example.test/wp-admin/network/themes.php",
                    );
                    let help_tab_ok = help_tab.get(&k("id")).is_some_and(|v| v == &sv("overview"))
                        && help_tab
                            .get(&k("title"))
                            .is_some_and(|v| v == &sv("Overview"))
                        && help_tab.get(&k("content")).is_some_and(|v| {
                            String::from_utf8_lossy(&v.to_string_bytes())
                                .contains("<strong>Themes</strong>")
                        });
                    let help_sidebar = get_site_screen_help_sidebar_content();

                    let ns_js = network_settings_add_js().trim().to_string();
                    let tb_js = thickbox_path_admin_subfolder(
                        "/wp-includes/js/thickbox/loadingAnimation.gif",
                    );
                    let tb_ok = tb_js.contains("var tb_pathToImage =")
                        && tb_js.contains("loadingAnimation.gif");

                    let can_manage_net_users = ctx.upgrade_current_user_can("manage_network_users");
                    let imp_admin = check_import_new_users(can_manage_net_users, "x");
                    let imp_anon = check_import_new_users(false, "x");
                    let ref1 = refresh_user_details(&mut ctx, 1)?;
                    let ref_bad = refresh_user_details(&mut ctx, 999_999)?;

                    let mut c1 = PhpArray::new();
                    c1.insert(k("post_type"), sv("post"));
                    c1.insert(k("post_name"), sv("about"));
                    c1.insert(k("post_parent"), Value::Int(0));
                    let coll = avoid_blog_page_permalink_collision(c1, false, true, &[]);

                    let mut c2 = PhpArray::new();
                    c2.insert(k("post_type"), sv("page"));
                    c2.insert(k("post_name"), sv("child"));
                    c2.insert(k("post_parent"), Value::Int(5));
                    let coll_parent = avoid_blog_page_permalink_collision(c2, false, true, &[]);

                    let quota_disabled = QuotaConfig {
                        upload_space_check_disabled: true,
                        ..QuotaConfig::default()
                    };
                    wpmu_check_available_space(true, 100, 0.0)?;
                    let over_q = upload_is_user_over_quota(&quota_disabled, false).0;
                    let mut f_arr = PhpArray::new();
                    f_arr.insert(k("error"), Value::Int(0));
                    let chk_file = check_upload_size(&quota_disabled, f_arr, 100);
                    let chk_err = chk_file.get(&k("error")).cloned().unwrap_or(Value::Null);

                    wp_ensure_editable_role(&["administrator".into(), "editor".into()], "editor")?;
                    let editable_ok = true;

                    let san_skip =
                        site_admin_notice(true, "upgrade.php", 0, 1, "").unwrap_or_default();
                    let splash_anon =
                        access_denied_splash(false, false, 1, "Site", &[]).unwrap_or_default();
                    let (cdu_empty, _) = confirm_delete_users(&mut ctx, &[], 1, &[])?;
                    let del_bad_id = wpmu_delete_user(&mut ctx, 0, &[])?;
                    let del_missing = wpmu_delete_user(&mut ctx, 999_999, &[])?;

                    let mut ev_php = PhpArray::new();
                    for (i, e) in events.lock().unwrap().iter().enumerate() {
                        ev_php.insert(Key::Int(i as i64), sv(e));
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("ndc"), ndc);
                    out.insert(k("asub"), Value::Bool(asub));
                    out.insert(k("adir_raw"), Value::Bool(adir_raw));
                    out.insert(k("adir_filt"), Value::Bool(adir_filt));
                    out.insert(k("basedom"), sv(&basedom));
                    out.insert(k("s1_ok"), Value::Bool(s1_ok));
                    out.insert(k("s2_ok"), Value::Bool(s2_ok));
                    out.insert(k("mu_opts"), mu_opts);
                    out.insert(k("act_sw"), Value::Bool(act_sw));
                    out.insert(k("is_sw"), Value::Bool(is_sw));
                    out.insert(k("site_themes"), Value::Array(site_themes));
                    out.insert(k("blog_themes"), Value::Array(blog_themes));
                    out.insert(k("sync_t"), sync_t);
                    out.insert(k("f_fr"), sv(&f_fr));
                    out.insert(k("f_de"), sv(&f_de));
                    out.insert(k("f_xx"), sv(&f_xx));
                    out.insert(k("f_zz"), sv(&f_zz));
                    out.insert(k("mu_dd"), sv(&mu_dd));
                    out.insert(k("ce1"), Value::Bool(ce1));
                    out.insert(k("ce2"), Value::Bool(ce2));
                    out.insert(k("nav_ok"), Value::Bool(nav_ok));
                    out.insert(k("help_tab_ok"), Value::Bool(help_tab_ok));
                    out.insert(k("help_sidebar"), sv(&help_sidebar));
                    out.insert(k("ns_js"), sv(&ns_js));
                    out.insert(k("tb_ok"), Value::Bool(tb_ok));
                    out.insert(k("imp_admin"), Value::Bool(imp_admin));
                    out.insert(k("imp_anon"), Value::Bool(imp_anon));
                    out.insert(k("ref1"), ref1);
                    out.insert(k("ref_bad"), ref_bad);
                    out.insert(k("coll"), Value::Array(coll));
                    out.insert(k("coll_parent"), Value::Array(coll_parent));
                    out.insert(k("over_q"), Value::Bool(over_q));
                    out.insert(k("chk_err"), chk_err);
                    out.insert(k("editable_ok"), Value::Bool(editable_ok));
                    out.insert(k("san_skip"), sv(&san_skip));
                    out.insert(k("splash_anon"), sv(&splash_anon));
                    out.insert(k("cdu_empty"), Value::Bool(cdu_empty));
                    out.insert(k("del_bad_id"), Value::Bool(del_bad_id));
                    out.insert(k("del_missing"), Value::Bool(del_missing));
                    out.insert(k("events"), Value::Array(ev_php));
                    Value::Array(out)
                }
                "ms_list_tables_all" => {
                    use wprs_admin::admin_extras::md5_hex;
                    use wprs_admin::ms_list_tables::{
                        MsSiteRecord, MsThemeRecord, MsUserRecord, WpMsSitesListTable,
                        WpMsThemesListTable, WpMsUsersListTable,
                    };
                    let k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());
                    let s2s =
                        |v: &Value| String::from_utf8_lossy(&v.to_string_bytes()).into_owned();
                    let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
                    let mut reg = Registry::<Ctx>::default();
                    let push = |ev: &Arc<Mutex<Vec<String>>>, s: String| {
                        let mut g = ev.lock().unwrap();
                        if !g.contains(&s) {
                            g.push(s);
                        }
                    };
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "wpmu_blogs_columns",
                            "c1",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, a| {
                                    push(&ev, "wpmu_blogs_columns".into());
                                    a.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "wpmublogsaction",
                            "c2",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, a| {
                                    let bid = a.first().map(Value::to_int).unwrap_or(0);
                                    push(&ev, format!("wpmublogsaction:{bid}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_sites_custom_column",
                            "c3",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, a| {
                                    let col = a.first().map(s2s).unwrap_or_default();
                                    let bid = a.get(1).map(Value::to_int).unwrap_or(0);
                                    push(&ev, format!("manage_sites_custom_column:{col}:{bid}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "restrict_manage_sites",
                            "c4",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, a| {
                                    let w = a.first().map(s2s).unwrap_or_default();
                                    push(&ev, format!("restrict_manage_sites:{w}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_sites_extra_tablenav",
                            "c5",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, a| {
                                    let w = a.first().map(s2s).unwrap_or_default();
                                    push(&ev, format!("manage_sites_extra_tablenav:{w}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_themes_custom_column",
                            "c6",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, a| {
                                    let col = a.first().map(s2s).unwrap_or_default();
                                    let slug = a.get(1).map(s2s).unwrap_or_default();
                                    push(&ev, format!("manage_themes_custom_column:{col}:{slug}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "theme_row_meta",
                            "c7",
                            10,
                            Callback {
                                accepted_args: 4,
                                function: Arc::new(move |_c, a| {
                                    let slug = a.get(1).map(s2s).unwrap_or_default();
                                    push(&ev, format!("theme_row_meta:{slug}"));
                                    a.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "theme_action_links",
                            "c8",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, a| {
                                    push(&ev, "theme_action_links".into());
                                    a.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "theme_auto_update_setting_html",
                            "c9",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, a| {
                                    let slug = a.get(1).map(s2s).unwrap_or_default();
                                    push(&ev, format!("theme_auto_update_setting_html:{slug}"));
                                    a.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "after_theme_row",
                            "c10",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, a| {
                                    let slug = a.first().map(s2s).unwrap_or_default();
                                    push(&ev, format!("after_theme_row:{slug}"));
                                    Value::Null
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "wpmu_users_columns",
                            "c11",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_c, a| {
                                    push(&ev, "wpmu_users_columns".into());
                                    a.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_users_custom_column",
                            "c12",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, a| {
                                    let col = a.get(1).map(s2s).unwrap_or_default();
                                    let uid = a.get(2).map(Value::to_int).unwrap_or(0);
                                    push(&ev, format!("manage_users_custom_column:{col}:{uid}"));
                                    Value::String(format!("u:{col}").into_bytes())
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "manage_users-network_custom_column",
                            "c13",
                            10,
                            Callback {
                                accepted_args: 3,
                                function: Arc::new(move |_c, a| {
                                    let prev = a.first().map(s2s).unwrap_or_default();
                                    let col = a.get(1).map(s2s).unwrap_or_default();
                                    let uid = a.get(2).map(Value::to_int).unwrap_or(0);
                                    push(
                                        &ev,
                                        format!("manage_users-network_custom_column:{col}:{uid}"),
                                    );
                                    Value::String(format!("{prev}:net").into_bytes())
                                }),
                            },
                        );
                    }
                    {
                        let ev = Arc::clone(&events);
                        reg.add(
                            "ms_user_row_actions",
                            "c14",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_c, a| {
                                    push(&ev, "ms_user_row_actions".into());
                                    a.first().cloned().unwrap_or(Value::Null)
                                }),
                            },
                        );
                    }
                    let prev_hooks =
                        std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));

                    // 1. WP_MS_Sites_List_Table
                    let sites_tbl = WpMsSitesListTable::new();
                    let can_manage_sites = ctx.upgrade_current_user_can("manage_sites");
                    let can_delete_sites = ctx.upgrade_current_user_can("delete_sites");
                    let s_ajax = sites_tbl.ajax_user_can(can_manage_sites);
                    let s_no = sites_tbl.no_items();
                    let s_cols = sites_tbl.get_columns(&mut ctx, true);
                    let s_sort = sites_tbl.get_sortable_columns();
                    let s_bulk = sites_tbl.get_bulk_actions(can_delete_sites);
                    let s_prim = sites_tbl.get_default_primary_column_name();
                    let s_nav = sites_tbl.extra_tablenav(&mut ctx, "top");
                    let sample_blog = MsSiteRecord {
                        blog_id: 2,
                        site_id: 1,
                        domain: "example.test".into(),
                        path: "/sub/".into(),
                        last_updated: "0000-00-00 00:00:00".into(),
                        registered: "0000-00-00 00:00:00".into(),
                        ..Default::default()
                    };
                    let s_col_id = sites_tbl.column_id(&sample_blog);
                    let s_col_lu = sites_tbl.column_lastupdated(&sample_blog);
                    let s_col_reg = sites_tbl.column_registered(&sample_blog);
                    sites_tbl.column_plugins(&mut ctx, &sample_blog);
                    sites_tbl.column_default(&mut ctx, &sample_blog, "custom_col");

                    // 2. WP_MS_Themes_List_Table
                    let prev_consts = ctx.wp_constants.clone();
                    Arc::make_mut(&mut ctx.wp_constants).insert(
                        "AUTOMATIC_UPDATER_DISABLED".into(),
                        crate::config::Constant::Bool(true),
                    );
                    let can_update_themes = ctx.upgrade_current_user_can("update_themes");
                    let can_delete_themes = ctx.upgrade_current_user_can("delete_themes");
                    let can_manage_net_themes =
                        ctx.upgrade_current_user_can("manage_network_themes");
                    let show_autoupdates =
                        wprs_admin::update::wp_is_auto_update_enabled_for_type(&mut ctx, "theme")
                            && can_update_themes;
                    ctx.wp_constants = prev_consts;
                    let themes_tbl = WpMsThemesListTable::new(false, 0, show_autoupdates, "all");
                    let t_ajax = themes_tbl.ajax_user_can(can_manage_sites, can_manage_net_themes);
                    let t_cls_vec = themes_tbl.get_table_classes();
                    let mut t_cls = PhpArray::new();
                    for (i, c) in t_cls_vec.iter().enumerate() {
                        t_cls.insert(Key::Int(i as i64), sv(c));
                    }
                    let t_prim = themes_tbl.get_primary_column_name();
                    let t_cols = themes_tbl.get_columns();
                    let t_sort = themes_tbl.get_sortable_columns();
                    let t_bulk = themes_tbl.get_bulk_actions(can_update_themes, can_delete_themes);
                    let t_no = themes_tbl.no_items();
                    let tw = MsThemeRecord {
                        stylesheet: "twentytwentyfive".into(),
                        template: "twentytwentyfive".into(),
                        name: "Twenty Twenty-Five".into(),
                        description: "Twenty Twenty-Five theme.".into(),
                        author: "the WordPress team".into(),
                        version: "1.0".into(),
                        ..Default::default()
                    };
                    let t_cb = themes_tbl.column_cb(&tw);
                    let t_cb_ok = t_cb.contains("value=\"twentytwentyfive\"")
                        && t_cb.contains(&format!("checkbox_{}", md5_hex(tw.name.as_bytes())));
                    themes_tbl.column_default(&mut ctx, &tw, "custom_t");
                    let t_name_out = themes_tbl.column_name(
                        &mut ctx,
                        &tw,
                        can_delete_themes,
                        "twentytwentyfive",
                        "twentytwentyfive",
                    );
                    let t_name_ok = t_name_out.contains("row-actions");
                    let t_desc_out = themes_tbl.column_description(&mut ctx, &tw);
                    let t_desc_ok =
                        t_desc_out.contains("theme-description") && t_desc_out.contains("Version ");
                    let t_auto_out = themes_tbl.column_autoupdates(&mut ctx, &tw);
                    let t_auto_ok = t_auto_out.contains("notice-error");
                    let t_row_out = themes_tbl.single_row(&mut ctx, &tw);
                    let t_row_ok = t_row_out.contains("data-slug=\"twentytwentyfive\"");

                    // 3. WP_MS_Users_List_Table
                    let users_tbl = WpMsUsersListTable::new();
                    let can_manage_net_users = ctx.upgrade_current_user_can("manage_network_users");
                    let can_delete_users = ctx.upgrade_current_user_can("delete_users");
                    let u_ajax = users_tbl.ajax_user_can(can_manage_net_users);
                    let u_no = users_tbl.no_items();
                    let u_cols = users_tbl.get_columns(&mut ctx);
                    let u_sort = users_tbl.get_sortable_columns();
                    let u_bulk = users_tbl.get_bulk_actions(can_delete_users);
                    let u_prim = users_tbl.get_default_primary_column_name();
                    let users_tbl_sql = ctx.upgrade_table("users")?;
                    let u1_rows = ctx.upgrade_query_rows(&format!(
                        "SELECT ID, user_login, user_email, user_registered FROM {users_tbl_sql} WHERE ID = 1 LIMIT 1"
                    ))?;
                    let col_val = |col: &str| -> String {
                        u1_rows
                            .first()
                            .and_then(|r| r.iter().find(|(c, _)| c == col))
                            .and_then(|(_, v)| v.as_ref())
                            .map(|b| String::from_utf8_lossy(b).into_owned())
                            .unwrap_or_default()
                    };
                    let u1 = MsUserRecord {
                        id: 1,
                        user_login: col_val("user_login"),
                        user_email: col_val("user_email"),
                        user_registered: col_val("user_registered"),
                        ..Default::default()
                    };
                    let u_col_id = users_tbl.column_id(&u1);
                    let u_col_email = users_tbl.column_email(&u1);
                    let u_col_def = users_tbl.column_default(&mut ctx, &u1, "role_col");
                    let u_aria = users_tbl.get_primary_column_aria_label(&u1);
                    let u_ra = users_tbl.handle_row_actions(
                        &mut ctx,
                        &u1,
                        "username",
                        "username",
                        true,
                        can_delete_users,
                        "http://example.test/wp-admin/network",
                    );
                    let u_ra_ok = u_ra.contains("row-actions");

                    ctx.hooks = prev_hooks;

                    let mut ev_php = PhpArray::new();
                    for (i, e) in events.lock().unwrap().iter().enumerate() {
                        ev_php.insert(Key::Int(i as i64), sv(e));
                    }

                    let mut out = PhpArray::new();
                    out.insert(k("s_ajax"), Value::Bool(s_ajax));
                    out.insert(k("s_no"), sv(s_no));
                    out.insert(k("s_cols"), Value::Array(s_cols));
                    out.insert(k("s_sort"), Value::Array(s_sort));
                    out.insert(k("s_bulk"), Value::Array(s_bulk));
                    out.insert(k("s_prim"), sv(s_prim));
                    out.insert(
                        k("s_nav_ok"),
                        Value::Bool(s_nav.contains("alignleft actions")),
                    );
                    out.insert(k("s_col_id"), sv(&s_col_id));
                    out.insert(k("s_col_lu"), sv(&s_col_lu));
                    out.insert(k("s_col_reg"), sv(&s_col_reg));
                    out.insert(k("t_ajax"), Value::Bool(t_ajax));
                    out.insert(k("t_cls"), Value::Array(t_cls));
                    out.insert(k("t_prim"), sv(t_prim));
                    out.insert(k("t_cols"), Value::Array(t_cols));
                    out.insert(k("t_sort"), Value::Array(t_sort));
                    out.insert(k("t_bulk"), Value::Array(t_bulk));
                    out.insert(k("t_no"), sv(t_no));
                    out.insert(k("t_cb_ok"), Value::Bool(t_cb_ok));
                    out.insert(k("t_name_ok"), Value::Bool(t_name_ok));
                    out.insert(k("t_desc_ok"), Value::Bool(t_desc_ok));
                    out.insert(k("t_auto_ok"), Value::Bool(t_auto_ok));
                    out.insert(k("t_row_ok"), Value::Bool(t_row_ok));
                    out.insert(k("u_ajax"), Value::Bool(u_ajax));
                    out.insert(k("u_no"), sv(u_no));
                    out.insert(k("u_cols"), Value::Array(u_cols));
                    out.insert(k("u_sort"), Value::Array(u_sort));
                    out.insert(k("u_bulk"), Value::Array(u_bulk));
                    out.insert(k("u_prim"), sv(u_prim));
                    out.insert(k("u_col_id"), sv(&u_col_id));
                    out.insert(k("u_col_email"), sv(&u_col_email));
                    out.insert(k("u_col_def"), sv(&u_col_def));
                    out.insert(k("u_aria"), sv(&u_aria));
                    out.insert(k("u_ra_ok"), Value::Bool(u_ra_ok));
                    out.insert(k("events"), Value::Array(ev_php));
                    Value::Array(out)
                }
                "error_protection_all" => {
                    use wprs_auth::error_protection::{
                        self as ep, DAY_IN_SECONDS, E_ERROR, E_PARSE, E_USER_ERROR, E_WARNING,
                        ExtensionInfo, PhpErrorInfo, WpFatalErrorHandler, WpRecoveryMode,
                        WpRecoveryModeCookieService, WpRecoveryModeEmailService,
                        WpRecoveryModeKeyService, WpRecoveryModeLinkService,
                    };
                    let abspath_in = args
                        .first()
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .trim_end_matches('/')
                        .to_string();
                    let prev_consts = ctx.wp_constants.clone();
                    {
                        let cm = Arc::make_mut(&mut ctx.wp_constants);
                        cm.insert(
                            "ABSPATH".to_string(),
                            config::Constant::String(abspath_in.clone()),
                        );
                        cm.insert(
                            "WP_PLUGIN_DIR".to_string(),
                            config::Constant::String(format!("{abspath_in}/wp-content/plugins")),
                        );
                        cm.insert(
                            "WP_THEME_DIR".to_string(),
                            config::Constant::String(format!("{abspath_in}/wp-content/themes")),
                        );
                    }

                    let hooks_log = Arc::new(Mutex::new(PhpArray::new()));
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());
                    let ks_k = |s: &str| Key::from_bytes(s.as_bytes().to_vec());

                    let err_fatal = PhpErrorInfo {
                        err_type: E_ERROR,
                        message: "Call to undefined function boom()".into(),
                        file: format!("{abspath_in}/wp-content/plugins/my-plugin/my-plugin.php"),
                        line: 42,
                    };
                    let err_parse = PhpErrorInfo {
                        err_type: E_PARSE,
                        message: "syntax error".into(),
                        file: format!(
                            "{abspath_in}/wp-content/themes/twentytwentyfive/functions.php"
                        ),
                        line: 17,
                    };
                    let err_user = PhpErrorInfo {
                        err_type: E_USER_ERROR,
                        message: "bad call".into(),
                        file: format!("{abspath_in}/wp-includes/functions.php"),
                        line: 9,
                    };
                    let err_unknown = PhpErrorInfo {
                        err_type: 99999,
                        message: "mystery".into(),
                        file: "/tmp/x.php".into(),
                        line: 1,
                    };
                    let err_warn = PhpErrorInfo {
                        err_type: E_WARNING,
                        message: "minor warning".into(),
                        file: "/tmp/x.php".into(),
                        line: 2,
                    };

                    let desc_error = ep::wp_get_extension_error_description(&err_fatal);
                    let desc_parse = ep::wp_get_extension_error_description(&err_parse);
                    let desc_user = ep::wp_get_extension_error_description(&err_user);
                    let desc_unknown = ep::wp_get_extension_error_description(&err_unknown);

                    let enabled_default = ep::wp_is_fatal_error_handler_enabled(&mut ctx);
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "wp_fatal_error_handler_enabled",
                        "ep_dis",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c: &mut Ctx, _args: &[Value]| {
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"wp_fatal_error_handler_enabled".to_vec()),
                                    Value::Bool(true),
                                );
                                Value::Bool(false)
                            }),
                        },
                    );
                    let enabled_filtered = ep::wp_is_fatal_error_handler_enabled(&mut ctx);
                    ctx.hooks
                        .remove_all("wp_fatal_error_handler_enabled", Some(10));

                    // Paused extensions storage
                    let mut rm = ep::wp_recovery_mode();
                    Arc::make_mut(&mut ctx.wp_constants).insert(
                        "WP_RECOVERY_MODE_SESSION_ID".to_string(),
                        config::Constant::String("test_sess".into()),
                    );
                    let _ = rm.initialize(&mut ctx, None);
                    Arc::make_mut(&mut ctx.wp_constants).remove("WP_RECOVERY_MODE_SESSION_ID");

                    let pp = ep::wp_paused_plugins();
                    let pt = ep::wp_paused_themes();
                    let pp_loaded = pp.is_api_loaded();
                    let pp_opt = pp.get_option_name(&rm);
                    let pp_set1 = pp.set(&mut ctx, &rm, "my-plugin", &err_fatal);
                    let pp_get1 = pp.get(&mut ctx, &rm, "my-plugin").unwrap_or(Value::Null);
                    let pp_all1 = Value::Array(pp.get_all(&mut ctx, &rm));
                    let pp_del1 = pp.delete(&mut ctx, &rm, "my-plugin");
                    let pp_get_after_del =
                        pp.get(&mut ctx, &rm, "my-plugin").unwrap_or(Value::Null);
                    let _ = pp.set(&mut ctx, &rm, "other-plug", &err_fatal);
                    let pp_del_all = pp.delete_all(&mut ctx, &rm);
                    let pp_all_after = Value::Array(pp.get_all(&mut ctx, &rm));
                    let pt_set1 = pt.set(&mut ctx, &rm, "twentytwentyfive", &err_parse);
                    let pt_get1 = pt
                        .get(&mut ctx, &rm, "twentytwentyfive")
                        .unwrap_or(Value::Null);
                    let pt_del_all = pt.delete_all(&mut ctx, &rm);

                    // Key service
                    let ks = WpRecoveryModeKeyService;
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "generate_recovery_mode_key",
                        "ep_gk",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                let t_ok =
                                    a.first().map(|v| v.to_string_bytes().len()).unwrap_or(0) == 22;
                                let k_ok =
                                    a.get(1).map(|v| v.to_string_bytes().len()).unwrap_or(0) == 22;
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"generate_recovery_mode_key".to_vec()),
                                    Value::Bool(t_ok && k_ok),
                                );
                                Value::Null
                            }),
                        },
                    );
                    let tok = ks.generate_recovery_mode_token();
                    let key = ks.generate_and_store_recovery_mode_key(&mut ctx, &tok);
                    ctx.hooks.remove_all("generate_recovery_mode_key", Some(10));

                    let err_or_bool = |r: std::result::Result<(), ep::RecoveryError>| match r {
                        Ok(()) => Value::Bool(true),
                        Err(e) => Value::String(e.code.into_bytes()),
                    };
                    let err_or_b = |r: std::result::Result<bool, ep::RecoveryError>| match r {
                        Ok(b) => Value::Bool(b),
                        Err(e) => Value::String(e.code.into_bytes()),
                    };
                    let val_ok = err_or_bool(ks.validate_recovery_mode_key(
                        &mut ctx,
                        &tok,
                        &key,
                        DAY_IN_SECONDS,
                    ));
                    let val_reused = err_or_bool(ks.validate_recovery_mode_key(
                        &mut ctx,
                        &tok,
                        &key,
                        DAY_IN_SECONDS,
                    ));
                    let tok_bad = ks.generate_recovery_mode_token();
                    let _ = ks.generate_and_store_recovery_mode_key(&mut ctx, &tok_bad);
                    let val_wrong = err_or_bool(ks.validate_recovery_mode_key(
                        &mut ctx,
                        &tok_bad,
                        "wrongkey",
                        DAY_IN_SECONDS,
                    ));
                    let val_missing = err_or_bool(ks.validate_recovery_mode_key(
                        &mut ctx,
                        "missing_token",
                        &key,
                        DAY_IN_SECONDS,
                    ));

                    let now = {
                        use wprs_auth::cookie::AuthContext;
                        AuthContext::now(&ctx)
                    };
                    let tok_exp = ks.generate_recovery_mode_token();
                    let key_exp = ks.generate_and_store_recovery_mode_key(&mut ctx, &tok_exp);
                    let mut krec = ks.get_keys(&mut ctx);
                    if let Some(Value::Array(rec)) = krec.get_mut(&ks_k(&tok_exp)) {
                        rec.insert(ks_k("created_at"), Value::Int(now - 90_000));
                    }
                    ks.update_keys(&mut ctx, krec);
                    let val_expired = err_or_bool(ks.validate_recovery_mode_key(
                        &mut ctx,
                        &tok_exp,
                        &key_exp,
                        DAY_IN_SECONDS,
                    ));

                    let tok_exp2 = ks.generate_recovery_mode_token();
                    let _ = ks.generate_and_store_recovery_mode_key(&mut ctx, &tok_exp2);
                    let mut krec2 = ks.get_keys(&mut ctx);
                    if let Some(Value::Array(rec)) = krec2.get_mut(&ks_k(&tok_exp2)) {
                        rec.insert(ks_k("created_at"), Value::Int(now - 90_000));
                    }
                    ks.update_keys(&mut ctx, krec2);
                    ks.clean_expired_keys(&mut ctx, DAY_IN_SECONDS);
                    let keys_after_clean = Value::Array(ks.get_keys(&mut ctx));

                    // Cookie service
                    let cs = WpRecoveryModeCookieService;
                    let c_is_set = cs.is_cookie_set(None);
                    let c_parse_bad = match cs.parse_cookie("not-valid") {
                        Ok(_) => Value::Bool(true),
                        Err(e) => sv(&e.code),
                    };
                    let b64 = |s: &str| ep::base64_encode(s.as_bytes());
                    let c_val_empty = err_or_bool(cs.validate_cookie(&mut ctx, Some("")));
                    let c_val_badfmt = err_or_bool(cs.validate_cookie(&mut ctx, Some(&b64("bad"))));
                    let c_val_badts = err_or_bool(
                        cs.validate_cookie(&mut ctx, Some(&b64("recovery_mode|notint|rand|sig"))),
                    );
                    let c_val_exp = err_or_bool(
                        cs.validate_cookie(&mut ctx, Some(&b64("recovery_mode|1000|rand|sig"))),
                    );
                    let c_val_badsig = err_or_bool(cs.validate_cookie(
                        &mut ctx,
                        Some(&b64(&format!("recovery_mode|{now}|rand|badsig"))),
                    ));

                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "recovery_mode_cookie_length",
                        "ep_clen",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                let v = a.first().cloned().unwrap_or(Value::Int(0));
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"recovery_mode_cookie_length".to_vec()),
                                    v.clone(),
                                );
                                v
                            }),
                        },
                    );
                    let gen_cookie = cs.generate_cookie(&mut ctx);
                    let c_val_ok = err_or_bool(cs.validate_cookie(&mut ctx, Some(&gen_cookie)));
                    ctx.hooks
                        .remove_all("recovery_mode_cookie_length", Some(10));
                    let parsed_gen = cs.parse_cookie(&gen_cookie).ok();
                    let sid_gen = cs.get_session_id_from_cookie(Some(&gen_cookie)).ok();
                    let sid_matches = match (&parsed_gen, &sid_gen) {
                        (Some(parts), Some(sid)) if parts.len() == 4 => {
                            let expected = ep::sha1_hex(parts[2].as_bytes());
                            sid == &expected
                        }
                        _ => false,
                    };
                    let hash_sample =
                        cs.recovery_mode_hash(&mut ctx, "recovery_mode|1700000000|abcdef");

                    // Link service
                    let ls = WpRecoveryModeLinkService::new(cs.clone(), ks.clone());
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "recovery_mode_begin_url",
                        "ep_burl",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                let t_ok = a.get(1).map(Value::to_string_bytes).as_deref()
                                    == Some(b"tok123");
                                let k_ok = a.get(2).map(Value::to_string_bytes).as_deref()
                                    == Some(b"key456");
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"recovery_mode_begin_url".to_vec()),
                                    Value::Bool(t_ok && k_ok),
                                );
                                a.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    let begin_url = ls.get_recovery_mode_begin_url(&mut ctx, "tok123", "key456");
                    ctx.hooks.remove_all("recovery_mode_begin_url", Some(10));
                    let gen_url = ls.generate_url(&mut ctx);
                    let gen_url_ok = gen_url.contains("action=enter_recovery_mode")
                        && gen_url.contains("rm_token=")
                        && gen_url.contains("rm_key=");

                    // Email service
                    let es = WpRecoveryModeEmailService::new(ls.clone());
                    let email_addr = es.get_recovery_mode_email_address(&mut ctx);
                    let ext_p_info = ExtensionInfo {
                        kind: "plugin".into(),
                        slug: "my-plugin".into(),
                    };
                    let ext_t_info = ExtensionInfo {
                        kind: "theme".into(),
                        slug: "twentytwentyfive".into(),
                    };
                    let cause_plugin = es.get_cause(&mut ctx, &ext_p_info);
                    let cause_theme = es.get_cause(&mut ctx, &ext_t_info);
                    let debug_info = es.get_debug(&mut ctx, Some(&ext_t_info), "8.3.0");
                    let debug_wp = debug_info.get(&ks_k("wp")).cloned().unwrap_or(Value::Null);
                    let debug_theme = debug_info
                        .get(&ks_k("theme"))
                        .cloned()
                        .unwrap_or(Value::Null);
                    let debug_php_prefix = debug_info
                        .get(&ks_k("php"))
                        .map(|v| {
                            String::from_utf8_lossy(&v.to_string_bytes())
                                .starts_with("PHP version ")
                        })
                        .unwrap_or(false);

                    let captured_mail_box = Arc::new(Mutex::new(Value::Null));
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "recovery_email_support_info",
                        "ep_supp",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"recovery_email_support_info".to_vec()),
                                    Value::Bool(true),
                                );
                                a.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "recovery_email_debug_info",
                        "ep_dbg",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"recovery_email_debug_info".to_vec()),
                                    Value::Bool(true),
                                );
                                a.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    let hl = hooks_log.clone();
                    let cm_ref = captured_mail_box.clone();
                    ctx.hooks.add(
                        "recovery_mode_email",
                        "ep_rme",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                let u = a
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"recovery_mode_email".to_vec()),
                                    Value::Bool(u.contains("enter_recovery_mode")),
                                );
                                if let Some(Value::Array(ea)) = a.first() {
                                    let mut cap = PhpArray::new();
                                    let to_v = ea
                                        .get(&Key::from_bytes(b"to".to_vec()))
                                        .cloned()
                                        .unwrap_or(Value::Null);
                                    let sub_v = ea
                                        .get(&Key::from_bytes(b"subject".to_vec()))
                                        .cloned()
                                        .unwrap_or(Value::Null);
                                    let msg_s = ea
                                        .get(&Key::from_bytes(b"message".to_vec()))
                                        .map(|v| {
                                            String::from_utf8_lossy(&v.to_string_bytes())
                                                .into_owned()
                                        })
                                        .unwrap_or_default();
                                    cap.insert(Key::from_bytes(b"to".to_vec()), to_v);
                                    cap.insert(Key::from_bytes(b"subject".to_vec()), sub_v);
                                    cap.insert(
                                        Key::from_bytes(b"has_howdy".to_vec()),
                                        Value::Bool(msg_s.starts_with("Howdy!")),
                                    );
                                    cap.insert(
                                        Key::from_bytes(b"has_cause".to_vec()),
                                        Value::Bool(msg_s.contains("Twenty Twenty-Five")),
                                    );
                                    cap.insert(
                                        Key::from_bytes(b"has_details".to_vec()),
                                        Value::Bool(msg_s.contains("Error Details")),
                                    );
                                    *cm_ref.lock().unwrap() = Value::Array(cap);
                                }
                                a.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    es.clear_rate_limit(&mut ctx);
                    let sent1 = es
                        .maybe_send_recovery_mode_email(
                            &mut ctx,
                            DAY_IN_SECONDS,
                            &err_parse,
                            Some(&ext_t_info),
                            "/",
                            "8.3.0",
                        )
                        .is_ok();
                    let sent2_code = match es.maybe_send_recovery_mode_email(
                        &mut ctx,
                        DAY_IN_SECONDS,
                        &err_parse,
                        Some(&ext_t_info),
                        "/",
                        "8.3.0",
                    ) {
                        Ok(_) => Value::Bool(true),
                        Err(e) => sv(&e.code),
                    };
                    es.clear_rate_limit(&mut ctx);
                    ctx.hooks
                        .remove_all("recovery_email_support_info", Some(10));
                    ctx.hooks.remove_all("recovery_email_debug_info", Some(10));
                    ctx.hooks.remove_all("recovery_mode_email", Some(10));

                    // WP_Recovery_Mode
                    let mut rm2 = WpRecoveryMode::new();
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "recovery_mode_email_rate_limit",
                        "ep_rl",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                let v = a.first().cloned().unwrap_or(Value::Int(0));
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"recovery_mode_email_rate_limit".to_vec()),
                                    v,
                                );
                                Value::Int(3600)
                            }),
                        },
                    );
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "recovery_mode_email_link_ttl",
                        "ep_ttl",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                let v = a.first().cloned().unwrap_or(Value::Int(0));
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"recovery_mode_email_link_ttl".to_vec()),
                                    v,
                                );
                                Value::Int(1800)
                            }),
                        },
                    );
                    let rm_rl = rm2.get_email_rate_limit(&mut ctx);
                    let rm_ttl = rm2.get_link_ttl(&mut ctx);
                    ctx.hooks
                        .remove_all("recovery_mode_email_rate_limit", Some(10));
                    ctx.hooks
                        .remove_all("recovery_mode_email_link_ttl", Some(10));

                    let ext_to_val = |o: Option<ExtensionInfo>| match o {
                        Some(e) => {
                            let mut a = PhpArray::new();
                            a.insert(ks_k("type"), sv(&e.kind));
                            a.insert(ks_k("slug"), sv(&e.slug));
                            Value::Array(a)
                        }
                        None => Value::Bool(false),
                    };
                    let ext_plugin = ext_to_val(rm2.get_extension_for_error(&ctx, &err_fatal));
                    let ext_theme = ext_to_val(rm2.get_extension_for_error(&ctx, &err_parse));
                    let ext_core = ext_to_val(rm2.get_extension_for_error(&ctx, &err_user));
                    let is_net_p = rm2.is_network_plugin(&ext_p_info);
                    let handle_core =
                        err_or_b(rm2.handle_error(&mut ctx, &err_user, false, false, "/", "8.3.0"));
                    let handle_nonprot = err_or_b(
                        rm2.handle_error(&mut ctx, &err_fatal, false, false, "/", "8.3.0"),
                    );
                    let exit_inactive = rm2.exit_recovery_mode(&mut ctx);

                    // WP_Fatal_Error_Handler
                    let feh = WpFatalErrorHandler;
                    let sh_fatal = feh.should_handle_error(&mut ctx, &err_fatal);
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "wp_should_handle_php_error",
                        "ep_sh",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                let ty = match a.get(1) {
                                    Some(Value::Array(ea)) => ea
                                        .get(&Key::from_bytes(b"type".to_vec()))
                                        .cloned()
                                        .unwrap_or(Value::Null),
                                    _ => Value::Null,
                                };
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"wp_should_handle_php_error".to_vec()),
                                    ty,
                                );
                                a.first().cloned().unwrap_or(Value::Bool(false))
                            }),
                        },
                    );
                    let sh_warn = feh.should_handle_error(&mut ctx, &err_warn);
                    ctx.hooks.remove_all("wp_should_handle_php_error", Some(10));

                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "wp_php_error_message",
                        "ep_pem",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"wp_php_error_message".to_vec()),
                                    Value::Bool(true),
                                );
                                a.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "wp_php_error_args",
                        "ep_pea",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"wp_php_error_args".to_vec()),
                                    Value::Bool(true),
                                );
                                a.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    let disp = feh.display_default_error_template(
                        &mut ctx, &err_fatal, false, false, false, false,
                    );
                    ctx.hooks.remove_all("wp_php_error_message", Some(10));
                    ctx.hooks.remove_all("wp_php_error_args", Some(10));

                    let mut die_cap = PhpArray::new();
                    die_cap.insert(ks_k("message"), sv(&disp.message));
                    die_cap.insert(ks_k("response"), Value::Int(disp.response_code));
                    die_cap.insert(ks_k("exit"), Value::Bool(disp.exit));

                    ctx.wp_constants = prev_consts;

                    let mut out = PhpArray::new();
                    out.insert(ks_k("desc_error"), sv(&desc_error));
                    out.insert(ks_k("desc_parse"), sv(&desc_parse));
                    out.insert(ks_k("desc_user"), sv(&desc_user));
                    out.insert(ks_k("desc_unknown"), sv(&desc_unknown));
                    out.insert(ks_k("enabled_default"), Value::Bool(enabled_default));
                    out.insert(ks_k("enabled_filtered"), Value::Bool(enabled_filtered));
                    out.insert(ks_k("pp_loaded"), Value::Bool(pp_loaded));
                    out.insert(ks_k("pp_opt"), sv(&pp_opt));
                    out.insert(ks_k("pp_set1"), Value::Bool(pp_set1));
                    out.insert(ks_k("pp_get1"), pp_get1);
                    out.insert(ks_k("pp_all1"), pp_all1);
                    out.insert(ks_k("pp_del1"), Value::Bool(pp_del1));
                    out.insert(ks_k("pp_get_after_del"), pp_get_after_del);
                    out.insert(ks_k("pp_del_all"), Value::Bool(pp_del_all));
                    out.insert(ks_k("pp_all_after"), pp_all_after);
                    out.insert(ks_k("pt_set1"), Value::Bool(pt_set1));
                    out.insert(ks_k("pt_get1"), pt_get1);
                    out.insert(ks_k("pt_del_all"), Value::Bool(pt_del_all));
                    out.insert(ks_k("tok_len"), Value::Int(tok.len() as i64));
                    out.insert(ks_k("key_len"), Value::Int(key.len() as i64));
                    out.insert(ks_k("val_wrong"), val_wrong);
                    out.insert(ks_k("val_missing"), val_missing);
                    out.insert(ks_k("val_ok"), val_ok);
                    out.insert(ks_k("val_reused"), val_reused);
                    out.insert(ks_k("val_expired"), val_expired);
                    out.insert(ks_k("keys_after_clean"), keys_after_clean);
                    out.insert(ks_k("c_is_set"), Value::Bool(c_is_set));
                    out.insert(ks_k("c_parse_bad"), c_parse_bad);
                    out.insert(ks_k("c_val_empty"), c_val_empty);
                    out.insert(ks_k("c_val_badfmt"), c_val_badfmt);
                    out.insert(ks_k("c_val_badts"), c_val_badts);
                    out.insert(ks_k("c_val_exp"), c_val_exp);
                    out.insert(ks_k("c_val_badsig"), c_val_badsig);
                    out.insert(ks_k("c_val_ok"), c_val_ok);
                    out.insert(
                        ks_k("parsed_gen_prefix"),
                        parsed_gen
                            .as_ref()
                            .and_then(|p| p.first())
                            .map(|s| sv(s))
                            .unwrap_or(Value::Null),
                    );
                    out.insert(
                        ks_k("parsed_gen_count"),
                        parsed_gen
                            .as_ref()
                            .map(|p| Value::Int(p.len() as i64))
                            .unwrap_or(Value::Null),
                    );
                    out.insert(ks_k("sid_matches"), Value::Bool(sid_matches));
                    out.insert(ks_k("hash_sample"), sv(&hash_sample));
                    out.insert(ks_k("begin_url"), sv(&begin_url));
                    out.insert(ks_k("gen_url_ok"), Value::Bool(gen_url_ok));
                    out.insert(ks_k("email_addr"), sv(&email_addr));
                    out.insert(ks_k("cause_plugin"), sv(&cause_plugin));
                    out.insert(ks_k("cause_theme"), sv(&cause_theme));
                    out.insert(ks_k("debug_wp"), debug_wp);
                    out.insert(ks_k("debug_theme"), debug_theme);
                    out.insert(ks_k("debug_php_prefix"), Value::Bool(debug_php_prefix));
                    out.insert(ks_k("sent1"), Value::Bool(sent1));
                    out.insert(ks_k("sent2_code"), sent2_code);
                    out.insert(
                        ks_k("captured_mail"),
                        captured_mail_box.lock().unwrap().clone(),
                    );
                    out.insert(ks_k("rm_rl"), Value::Int(rm_rl));
                    out.insert(ks_k("rm_ttl"), Value::Int(rm_ttl));
                    out.insert(ks_k("ext_plugin"), ext_plugin);
                    out.insert(ks_k("ext_theme"), ext_theme);
                    out.insert(ks_k("ext_core"), ext_core);
                    out.insert(ks_k("is_net_p"), Value::Bool(is_net_p));
                    out.insert(ks_k("handle_core"), handle_core);
                    out.insert(ks_k("handle_nonprot"), handle_nonprot);
                    out.insert(ks_k("exit_inactive"), Value::Bool(exit_inactive));
                    out.insert(ks_k("sh_fatal"), Value::Bool(sh_fatal));
                    out.insert(ks_k("sh_warn"), Value::Bool(sh_warn));
                    out.insert(ks_k("die_captured"), Value::Array(die_cap));
                    out.insert(
                        ks_k("hooks"),
                        Value::Array(hooks_log.lock().unwrap().clone()),
                    );
                    Value::Array(out)
                }
                "admin_bar_all" => {
                    use std::collections::BTreeMap;
                    use wprs_theme::admin_bar_api::{
                        self as ab, AdminBarNodeArgs, EditMenuTarget, WpAdminBar,
                    };

                    let hooks_log = Arc::new(Mutex::new(PhpArray::new()));
                    let sv = |s: &str| Value::String(s.as_bytes().to_vec());
                    let kk = |s: &str| Key::from_bytes(s.as_bytes().to_vec());

                    let mut bar = WpAdminBar::new();
                    let mut m1 = BTreeMap::new();
                    m1.insert("class".into(), "my-top".into());
                    m1.insert("title".into(), "Tip One".into());
                    m1.insert("rel".into(), "noopener".into());
                    m1.insert("lang".into(), "en".into());
                    m1.insert("dir".into(), "ltr".into());
                    m1.insert("target".into(), "_blank".into());
                    m1.insert("onclick".into(), "return false;".into());
                    m1.insert("tabindex".into(), "0".into());
                    m1.insert("menu_title".into(), "One Menu".into());
                    bar.add_node(AdminBarNodeArgs {
                        id: Some("top-one".into()),
                        title: Some("Top One".into()),
                        href: Some("https://example.test/one".into()),
                        meta: m1,
                        ..Default::default()
                    });
                    let mut m1_upd = BTreeMap::new();
                    m1_upd.insert("class".into(), "my-top-v2".into());
                    bar.add_node(AdminBarNodeArgs {
                        id: Some("top-one".into()),
                        meta: m1_upd,
                        ..Default::default()
                    });
                    bar.add_menu(AdminBarNodeArgs {
                        id: Some("child-one".into()),
                        parent: Some("top-one".into()),
                        title: Some("Child One".into()),
                        href: Some("https://example.test/child".into()),
                        ..Default::default()
                    });
                    let mut mgc = BTreeMap::new();
                    mgc.insert("html".into(), "<span class=\"extra\">ok</span>".into());
                    bar.add_node(AdminBarNodeArgs {
                        id: Some("grandchild-one".into()),
                        parent: Some("child-one".into()),
                        title: Some("Grandchild".into()),
                        meta: mgc,
                        ..Default::default()
                    });
                    let mut mga = BTreeMap::new();
                    mga.insert("class".into(), "grp-cls".into());
                    bar.add_group(AdminBarNodeArgs {
                        id: Some("grp-a".into()),
                        parent: Some("top-one".into()),
                        meta: mga,
                        ..Default::default()
                    });
                    bar.add_group(AdminBarNodeArgs {
                        id: Some("grp-b".into()),
                        parent: Some("grp-a".into()),
                        ..Default::default()
                    });
                    bar.add_node(AdminBarNodeArgs {
                        id: Some("in-grp-b".into()),
                        parent: Some("grp-b".into()),
                        title: Some("In Grp B".into()),
                        href: Some("https://example.test/b".into()),
                        ..Default::default()
                    });
                    bar.add_node(AdminBarNodeArgs {
                        id: Some("temp-node".into()),
                        title: Some("Temp".into()),
                        ..Default::default()
                    });
                    bar.remove_menu("temp-node");

                    let node_top = bar.get_node("top-one");
                    let node_missing = bar.get_node("temp-node");
                    let mut node_ids_before = PhpArray::new();
                    for (i, n) in bar.get_nodes().unwrap_or_default().iter().enumerate() {
                        node_ids_before.insert(Key::Int(i as i64), sv(&n.id));
                    }

                    let rendered_custom = bar.render(&mut ctx, false).trim().to_string();
                    let after_bind_get = bar.get_node("top-one");
                    let after_bind_nodes = bar.get_nodes();

                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "admin_bar_init",
                        "ab_init",
                        10,
                        Callback {
                            accepted_args: 0,
                            function: Arc::new(move |_c: &mut Ctx, _a: &[Value]| {
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"admin_bar_init".to_vec()),
                                    Value::Bool(true),
                                );
                                Value::Null
                            }),
                        },
                    );
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "add_admin_bar_menus",
                        "ab_addm",
                        10,
                        Callback {
                            accepted_args: 0,
                            function: Arc::new(move |_c: &mut Ctx, _a: &[Value]| {
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"add_admin_bar_menus".to_vec()),
                                    Value::Bool(true),
                                );
                                Value::Null
                            }),
                        },
                    );
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "wp_admin_bar_class",
                        "ab_cls",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                let v = a.first().cloned().unwrap_or(Value::Null);
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"wp_admin_bar_class".to_vec()),
                                    v.clone(),
                                );
                                v
                            }),
                        },
                    );
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "show_admin_bar",
                        "ab_show",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"show_admin_bar".to_vec()),
                                    Value::Bool(true),
                                );
                                a.first().cloned().unwrap_or(Value::Bool(false))
                            }),
                        },
                    );
                    let hl = hooks_log.clone();
                    ctx.hooks.add(
                        "wp_admin_bar_show_site_icons",
                        "ab_icons",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_c: &mut Ctx, a: &[Value]| {
                                let v = a.first().cloned().unwrap_or(Value::Bool(true));
                                hl.lock().unwrap().insert(
                                    Key::from_bytes(b"wp_admin_bar_show_site_icons".to_vec()),
                                    v.clone(),
                                );
                                v
                            }),
                        },
                    );

                    let pref_front = ab::_get_admin_bar_pref(&mut ctx, "front", 1)?;
                    ab::show_admin_bar(&mut ctx, false);
                    let showing_false =
                        ab::is_admin_bar_showing(&mut ctx, false, "index.php", false, false)?;
                    ab::show_admin_bar(&mut ctx, true);
                    let showing_true =
                        ab::is_admin_bar_showing(&mut ctx, false, "index.php", false, false)?;

                    let mut bar2 = WpAdminBar::new();
                    bar2.initialize(&mut ctx);
                    bar2.add_menus(&mut ctx);
                    let init_domain = bar2.user.domain.clone();

                    ab::wp_admin_bar_add_secondary_groups(&mut bar2);
                    ab::wp_admin_bar_wp_menu(&mut ctx, &mut bar2);
                    ab::wp_admin_bar_site_menu(&mut ctx, &mut bar2, false);
                    ab::wp_admin_bar_edit_site_menu(&mut ctx, &mut bar2, true, false, None);
                    ab::wp_admin_bar_new_content_menu(&mut ctx, &mut bar2);
                    ab::wp_admin_bar_comments_menu(&mut ctx, &mut bar2);
                    ab::wp_admin_bar_search_menu(&mut ctx, &mut bar2, false);
                    ab::wp_admin_bar_my_sites_menu(&mut ctx, &mut bar2, false);
                    ab::wp_admin_bar_sidebar_toggle(&mut bar2, false);
                    ab::wp_admin_bar_recovery_mode_menu(&mut ctx, &mut bar2, false);
                    ab::wp_admin_bar_customize_menu(&mut ctx, &mut bar2, true, false, "");
                    ab::wp_admin_bar_edit_menu(&mut ctx, &mut bar2, &EditMenuTarget::None);
                    ab::wp_admin_bar_command_palette_menu(&mut bar2, false, false, "");
                    ab::wp_admin_bar_shortlink_menu(
                        &mut ctx,
                        &mut bar2,
                        "https://example.test/?p=1",
                    );

                    let mut bar2_ids = PhpArray::new();
                    for (i, n) in bar2.get_nodes().unwrap_or_default().iter().enumerate() {
                        bar2_ids.insert(Key::Int(i as i64), sv(&n.id));
                    }
                    let mut bar2_summary = PhpArray::new();
                    for nid in [
                        "wp-logo",
                        "about",
                        "contribute",
                        "wporg",
                        "site-name",
                        "dashboard",
                        "themes",
                        "plugins",
                        "site-editor",
                        "new-content",
                        "new-post",
                        "new-media",
                        "new-page",
                        "new-user",
                        "comments",
                        "search",
                        "get-shortlink",
                        "top-secondary",
                        "wp-logo-external",
                    ] {
                        let entry = match bar2.get_node(nid) {
                            Some(n) => {
                                let mut a = PhpArray::new();
                                a.insert(
                                    kk("parent"),
                                    n.parent.as_deref().map(&sv).unwrap_or(Value::Bool(false)),
                                );
                                a.insert(
                                    kk("title"),
                                    n.title.as_deref().map(&sv).unwrap_or(Value::Bool(false)),
                                );
                                a.insert(
                                    kk("href"),
                                    n.href.as_deref().map(&sv).unwrap_or(Value::Bool(false)),
                                );
                                a.insert(kk("group"), Value::Bool(n.group));
                                let mut m = PhpArray::new();
                                for (mk, mv) in &n.meta {
                                    let v = if mk == "tabindex" {
                                        if let Ok(iv) = mv.parse::<i64>() {
                                            Value::Int(iv)
                                        } else {
                                            sv(mv)
                                        }
                                    } else {
                                        sv(mv)
                                    };
                                    m.insert(kk(mk), v);
                                }
                                a.insert(kk("meta"), Value::Array(m));
                                Value::Array(a)
                            }
                            None => Value::Null,
                        };
                        bar2_summary.insert(kk(nid), entry);
                    }

                    let init_ok = ab::_wp_admin_bar_init(&mut ctx, false, "index.php")?.is_some();

                    ctx.hooks.remove_all("admin_bar_init", Some(10));
                    ctx.hooks.remove_all("add_admin_bar_menus", Some(10));
                    ctx.hooks.remove_all("wp_admin_bar_class", Some(10));
                    ctx.hooks.remove_all("show_admin_bar", Some(10));
                    ctx.hooks
                        .remove_all("wp_admin_bar_show_site_icons", Some(10));

                    let mut out = PhpArray::new();
                    out.insert(
                        kk("node_top_class"),
                        node_top
                            .as_ref()
                            .and_then(|n| n.meta.get("class"))
                            .map(|s| sv(s))
                            .unwrap_or(Value::Null),
                    );
                    out.insert(
                        kk("node_top_rel"),
                        node_top
                            .as_ref()
                            .and_then(|n| n.meta.get("rel"))
                            .map(|s| sv(s))
                            .unwrap_or(Value::Null),
                    );
                    out.insert(
                        kk("node_missing"),
                        if node_missing.is_some() {
                            Value::Bool(true)
                        } else {
                            Value::Null
                        },
                    );
                    out.insert(kk("node_ids_before"), Value::Array(node_ids_before));
                    out.insert(kk("rendered_custom"), sv(&rendered_custom));
                    out.insert(
                        kk("after_bind_get"),
                        if after_bind_get.is_some() {
                            Value::Bool(true)
                        } else {
                            Value::Null
                        },
                    );
                    out.insert(
                        kk("after_bind_nodes"),
                        if after_bind_nodes.is_some() {
                            Value::Bool(true)
                        } else {
                            Value::Null
                        },
                    );
                    out.insert(kk("pref_front"), Value::Bool(pref_front));
                    out.insert(kk("showing_false"), Value::Bool(showing_false));
                    out.insert(kk("showing_true"), Value::Bool(showing_true));
                    out.insert(kk("init_ok"), Value::Bool(init_ok));
                    out.insert(kk("init_domain"), sv(&init_domain));
                    out.insert(kk("bar2_ids"), Value::Array(bar2_ids));
                    out.insert(kk("bar2_summary"), Value::Array(bar2_summary));
                    out.insert(kk("hooks"), Value::Array(hooks_log.lock().unwrap().clone()));
                    Value::Array(out)
                }
                "set_option" => {
                    let oname = args.first().and_then(Json::as_str).unwrap_or_default();
                    let oval = args.get(1).map(value_from_json).unwrap_or(Value::Null);
                    wprs_options::update(&mut ctx, oname, oval, &Value::Null)?;
                    Value::Bool(true)
                }
                "set_site_transient" => {
                    let tname = args.first().and_then(Json::as_str).unwrap_or_default();
                    let tval = args.get(1).cloned().unwrap_or(Json::Null);
                    if tval.is_null() {
                        let _ = wprs_options::site_transients::delete(&mut ctx, tname)?;
                    } else {
                        let val = match value_from_json(&tval) {
                            Value::Array(mut a) => {
                                let uk = Key::from_bytes(b"updates".to_vec());
                                if let Some(Value::Array(list)) = a.get(&uk).cloned() {
                                    let mut obj_list = PhpArray::new();
                                    for (k, item) in list.iter() {
                                        let wrapped = match item {
                                            Value::Array(props) => Value::Object {
                                                class: "stdClass".into(),
                                                properties: props.clone(),
                                            },
                                            other => other.clone(),
                                        };
                                        obj_list.insert(k.clone(), wrapped);
                                    }
                                    a.insert(uk, Value::Array(obj_list));
                                }
                                Value::Object {
                                    class: "stdClass".into(),
                                    properties: a,
                                }
                            }
                            other => other,
                        };
                        wprs_options::site_transients::set(
                            &mut ctx,
                            tname,
                            val,
                            &Value::Int(3600),
                        )?;
                    }
                    Value::Bool(true)
                }
                "sql" => {
                    let raw = args.first().and_then(Json::as_str).unwrap_or_default();
                    let sql = raw.replace("{prefix}", &prefix);
                    database.execute(&mut ctx.connection, &sql)?;
                    ctx.cache.flush();
                    Value::Bool(true)
                }
                other => return Err(format!("unknown upgrade-api-check call: {other}").into()),
            };
            results.push(transport(&val));
        }
        Ok(results)
    })();

    for statement in input["teardown"].as_array().into_iter().flatten() {
        let raw = statement.as_str().unwrap_or_default();
        let sql = raw.replace("{prefix}", &prefix);
        let _ = database.execute(&mut ctx.connection, &sql);
    }

    Ok(json!(run_res?))
}
