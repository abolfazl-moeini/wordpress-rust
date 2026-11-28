//! `wprs upgrade-api-check`: differential runner for `wp-admin/includes/upgrade.php`
//! helpers against pinned WordPress 7.1.4.

use crate::{Ctx, config, url_vectors::transport};
use serde_json::{Value as Json, json};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use wprs_admin::upgrade_helpers as upg;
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
    let mut ctx = Ctx {
        request_uri: b"/".to_vec(),
        secrets,
        wp_constants,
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
                let prev = std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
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
                let opt = args.first().and_then(Json::as_str).unwrap_or_default();
                let v = args.get(1).map(value_from_json).unwrap_or(Value::Null);
                wprs_options::update(&mut ctx, opt, v, &Value::Null)?;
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
            "wp_check_mysql_version" => Value::Bool(upg::wp_check_mysql_version(&mut ctx).is_ok()),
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
                                obs.lock()
                                    .unwrap()
                                    .insert(Key::from_bytes(b"before".to_vec()), Value::Int(count));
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

                let prev = std::mem::replace(&mut ctx.hooks, wprs_hooks::Hooks::new(Arc::new(reg)));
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
            "sql" => {
                let raw = args.first().and_then(Json::as_str).unwrap_or_default();
                let sql = raw.replace("{prefix}", &prefix);
                database.execute(&mut ctx.connection, &sql)?;
                Value::Bool(true)
            }
            other => return Err(format!("unknown upgrade-api-check call: {other}").into()),
        };
        results.push(transport(&val));
    }

    for statement in input["teardown"].as_array().into_iter().flatten() {
        let raw = statement.as_str().unwrap_or_default();
        let sql = raw.replace("{prefix}", &prefix);
        let _ = database.execute(&mut ctx.connection, &sql);
    }

    Ok(json!(results))
}
