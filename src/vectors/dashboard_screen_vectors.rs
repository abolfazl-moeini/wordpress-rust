//! Development-only transport for screen.php (5), list-table.php (2),
//! _WP_List_Table_Compat (3), remaining WP_List_Table (5), dashboard.php (12),
//! and wp_check_php_version (1) differential vectors.

use serde_json::Value as Json;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};

use crate::admin::dashboard_screen_api::{
    AdminScreenEnv, WpListTableCompat, dashboard_browser_nag_class, dashboard_php_nag_class,
    get_list_table, wp_add_dashboard_widget, wp_check_browser_version, wp_check_php_version,
    wp_dashboard, wp_dashboard_browser_nag, wp_dashboard_control_callback, wp_dashboard_empty,
    wp_dashboard_php_nag, wp_dashboard_trigger_widget_control, wp_list_table_ajax_response,
    wp_list_table_ajax_user_can, wp_list_table_get_columns, wp_list_table_months_dropdown,
    wp_list_table_prepare_items, wp_print_community_events_markup,
    wp_print_community_events_templates,
};
use crate::admin::template_misc_api::add_meta_box;
use crate::block_objects_vectors::bo_out;

#[derive(Default)]
struct DsCtx {
    hooks: Hooks<Self>,
    protocols: ProtocolState,
    tables: EntityTables,
    utf8: Option<bool>,
}

impl HookContext for DsCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl ProtocolContext for DsCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for DsCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl Utf8Context for DsCtx {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for DsCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

fn json_to_php_array(val: &Json) -> PhpArray {
    match Value::from_json(val.clone()) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

pub(crate) fn evaluate(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = DsCtx::default();
    let mut env = AdminScreenEnv::default();
    let mut compat: Option<WpListTableCompat> = None;

    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .ok_or("missing ops")?;
    let mut out = Vec::with_capacity(ops.len());

    for op in ops {
        let arr = op.as_array().ok_or("op must be array")?;
        let name = arr
            .first()
            .and_then(Json::as_str)
            .ok_or("missing op name")?;
        let val = match name {
            "get_current_screen" => match env.get_current_screen() {
                None => Value::Null,
                Some(s) => Value::String(s.id.as_bytes().to_vec()),
            },
            "set_current_screen" => {
                let hook = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let s = env.set_current_screen(hook);
                Value::String(s.id.as_bytes().to_vec())
            }
            "add_screen_option" => {
                let opt = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let args = arr
                    .get(2)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or_else(|| Value::Array(PhpArray::new()));
                env.add_screen_option(opt, args);
                let sid = env
                    .current_screen
                    .as_ref()
                    .map(|s| s.id.clone())
                    .unwrap_or_default();
                env.screen_options
                    .get(&sid)
                    .and_then(|m| m.get(&Key::String(opt.as_bytes().to_vec())))
                    .cloned()
                    .unwrap_or(Value::Null)
            }
            "register_column_headers" => {
                let scr = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let cols = arr.get(2).map(json_to_php_array).unwrap_or_default();
                env.register_column_headers(scr, cols);
                Value::Null
            }
            "get_column_headers" => {
                let scr = arr.get(1).and_then(Json::as_str).unwrap_or("");
                Value::Array(env.get_column_headers(scr))
            }
            "add_meta_box" => {
                let id = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let title = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let scr = arr.get(3).and_then(Json::as_str).unwrap_or("");
                let context = arr.get(4).and_then(Json::as_str).unwrap_or("advanced");
                let priority = arr.get(5).and_then(Json::as_str).unwrap_or("default");
                let args = arr
                    .get(6)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                add_meta_box(
                    &mut env.tm_state,
                    id,
                    title,
                    "__return_null",
                    &Value::String(scr.as_bytes().to_vec()),
                    context,
                    priority,
                    args,
                );
                Value::Null
            }
            "set_hidden_meta_boxes" => {
                let scr = arr.get(1).and_then(Json::as_str).unwrap_or("").to_owned();
                let list: Vec<String> = arr
                    .get(2)
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Json::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                env.hidden_meta_boxes.insert(scr, list);
                Value::Null
            }
            "set_hidden_columns" => {
                let scr = arr.get(1).and_then(Json::as_str).unwrap_or("").to_owned();
                let list: Vec<String> = arr
                    .get(2)
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Json::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                env.hidden_columns.insert(scr, list);
                Value::Null
            }
            "meta_box_prefs" => {
                let scr = arr.get(1).and_then(Json::as_str).unwrap_or("");
                Value::String(env.meta_box_prefs(&mut ctx, scr).into_bytes())
            }
            "_get_list_table" => {
                let cls = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let scr = arr.get(2).and_then(Json::as_str);
                match get_list_table(cls, scr, false, env.get_current_screen()) {
                    None => Value::Bool(false),
                    Some((c, _sid)) => Value::String(c.into_bytes()),
                }
            }
            "compat_construct" => {
                let scr = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let cols = arr.get(2).map(json_to_php_array).unwrap_or_default();
                compat = Some(WpListTableCompat::construct(scr, cols, &mut env));
                Value::Null
            }
            "compat_get_columns" => {
                let cols = compat
                    .as_ref()
                    .map(WpListTableCompat::get_columns)
                    .unwrap_or_default();
                Value::Array(cols)
            }
            "compat_get_column_info" => {
                let info = compat
                    .as_ref()
                    .map(|c| c.get_column_info(&mut env))
                    .unwrap_or_default();
                Value::Array(info)
            }
            "list_table_abstract" => {
                let which = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let msg = match which {
                    "ajax_user_can" => wp_list_table_ajax_user_can(),
                    "prepare_items" => wp_list_table_prepare_items(),
                    "get_columns" => wp_list_table_get_columns(),
                    _ => "",
                };
                Value::String(msg.as_bytes().to_vec())
            }
            "months_dropdown" => {
                let months: Vec<(i64, i64)> = arr
                    .get(1)
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|item| {
                                let pair = item.as_array()?;
                                Some((pair.first()?.as_i64()?, pair.get(1)?.as_i64()?))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let selected = arr.get(2).and_then(Json::as_i64).unwrap_or(0);
                let label = arr
                    .get(3)
                    .and_then(Json::as_str)
                    .unwrap_or("Filter by date");
                let disabled = arr.get(4).and_then(Json::as_bool).unwrap_or(false);
                Value::String(
                    wp_list_table_months_dropdown(&mut ctx, &months, selected, label, disabled)
                        .into_bytes(),
                )
            }
            "ajax_response" => {
                let rows = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let ti = arr.get(2).and_then(Json::as_i64);
                let tp = arr.get(3).and_then(Json::as_i64);
                Value::String(wp_list_table_ajax_response(rows, ti, tp).into_bytes())
            }
            "wp_add_dashboard_widget" => {
                let wid = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let wname = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let cb = arr.get(3).and_then(Json::as_str).unwrap_or("__return_null");
                let ctrl = arr.get(4).and_then(Json::as_str);
                let cargs = arr.get(5).and_then(|v| {
                    if v.is_null() {
                        None
                    } else {
                        Some(json_to_php_array(v))
                    }
                });
                let context = arr.get(6).and_then(Json::as_str).unwrap_or("normal");
                let priority = arr.get(7).and_then(Json::as_str).unwrap_or("core");
                let can_edit = arr.get(8).and_then(Json::as_bool).unwrap_or(true);
                let get_edit = arr.get(9).and_then(Json::as_str);
                let cur_url = arr
                    .get(10)
                    .and_then(Json::as_str)
                    .unwrap_or("/wp-admin/index.php");
                wp_add_dashboard_widget(
                    &mut ctx, &mut env, wid, wname, cb, ctrl, cargs, context, priority, can_edit,
                    get_edit, cur_url,
                );
                // Return the registered meta box title + callback + context/priority.
                let sid = env
                    .current_screen
                    .as_ref()
                    .map(|s| s.id.clone())
                    .unwrap_or_default();
                let mut snap = PhpArray::new();
                if let Some(Value::Array(sc)) = env
                    .tm_state
                    .wp_meta_boxes
                    .get(&Key::String(sid.as_bytes().to_vec()))
                {
                    for (ck, cv) in sc.iter() {
                        if let Value::Array(pm) = cv {
                            for (pk, pv) in pm.iter() {
                                if let Value::Array(bm) = pv
                                    && let Some(Value::Array(b)) =
                                        bm.get(&Key::String(wid.as_bytes().to_vec()))
                                {
                                    snap.insert(
                                        Key::String(b"context".to_vec()),
                                        Value::String(match ck {
                                            Key::String(x) => x.clone(),
                                            Key::Int(n) => n.to_string().into_bytes(),
                                        }),
                                    );
                                    snap.insert(
                                        Key::String(b"priority".to_vec()),
                                        Value::String(match pk {
                                            Key::String(x) => x.clone(),
                                            Key::Int(n) => n.to_string().into_bytes(),
                                        }),
                                    );
                                    if let Some(t) = b.get(&Key::String(b"title".to_vec())) {
                                        snap.insert(Key::String(b"title".to_vec()), t.clone());
                                    }
                                    if let Some(c) = b.get(&Key::String(b"callback".to_vec())) {
                                        snap.insert(Key::String(b"callback".to_vec()), c.clone());
                                    }
                                }
                            }
                        }
                    }
                }
                Value::Array(snap)
            }
            "wp_dashboard_trigger_widget_control" => {
                let wid = arr.get(1).and_then(Json::as_str);
                match wp_dashboard_trigger_widget_control(&env, wid) {
                    Some((_cb, id)) => Value::String(format!("ctrl:{id}").into_bytes()),
                    None => Value::String(Vec::new()),
                }
            }
            "_wp_dashboard_control_callback" => {
                let wid = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let ctrl_out = match wp_dashboard_trigger_widget_control(&env, Some(wid)) {
                    Some((_cb, id)) => format!("ctrl:{id}"),
                    None => String::new(),
                };
                Value::String(
                    wp_dashboard_control_callback(&mut ctx, wid, &ctrl_out, "").into_bytes(),
                )
            }
            "wp_dashboard" => {
                let cols = arr.get(1).and_then(Json::as_i64).unwrap_or(0);
                Value::String(wp_dashboard(cols, "", "", "", "", "", "").into_bytes())
            }
            "wp_dashboard_empty" => {
                wp_dashboard_empty();
                Value::String(Vec::new())
            }
            "wp_print_community_events_markup" => {
                let ajax_url = arr
                    .get(1)
                    .and_then(Json::as_str)
                    .unwrap_or("http://127.0.0.1:8889/wp-admin/admin-ajax.php");
                Value::String(wp_print_community_events_markup(&mut ctx, ajax_url).into_bytes())
            }
            "wp_print_community_events_templates" => {
                Value::String(wp_print_community_events_templates().as_bytes().to_vec())
            }
            "wp_check_browser_version" => {
                let ua = arr.get(1).and_then(Json::as_str);
                let cached = arr.get(2).and_then(|v| {
                    if v.is_null() {
                        None
                    } else {
                        Some(json_to_php_array(v))
                    }
                });
                wp_check_browser_version(ua, cached.as_ref())
            }
            "dashboard_browser_nag_class" => {
                let classes = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let resp = arr
                    .get(2)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Bool(false));
                Value::Array(dashboard_browser_nag_class(&classes, &resp))
            }
            "wp_dashboard_browser_nag" => {
                let resp = arr
                    .get(1)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Bool(false));
                let is_ie = arr.get(2).and_then(Json::as_bool).unwrap_or(false);
                let is_ssl = arr.get(3).and_then(Json::as_bool).unwrap_or(false);
                let locale = arr.get(4).and_then(Json::as_str).unwrap_or("en_US");
                Value::String(
                    wp_dashboard_browser_nag(&mut ctx, &resp, is_ie, is_ssl, locale).into_bytes(),
                )
            }
            "wp_check_php_version" => {
                let cached = arr.get(1).and_then(|v| {
                    if v.is_null() {
                        None
                    } else {
                        Some(json_to_php_array(v))
                    }
                });
                let ov = arr.get(2).and_then(Json::as_bool);
                wp_check_php_version(cached.as_ref(), ov, "8.3.20")
            }
            "dashboard_php_nag_class" => {
                let classes = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let resp = arr.get(2).and_then(|v| {
                    if v.is_null() || v.as_bool() == Some(false) {
                        None
                    } else {
                        Some(json_to_php_array(v))
                    }
                });
                let checked = wp_check_php_version(resp.as_ref(), None, "8.3.20");
                Value::Array(dashboard_php_nag_class(&classes, &checked))
            }
            "wp_dashboard_php_nag" => {
                let ver = arr.get(2).and_then(Json::as_str).unwrap_or("8.3.20");
                let resp = arr.get(1).and_then(|v| {
                    if v.is_null() || v.as_bool() == Some(false) {
                        None
                    } else {
                        Some(json_to_php_array(v))
                    }
                });
                let checked = wp_check_php_version(resp.as_ref(), None, ver);
                Value::String(wp_dashboard_php_nag(&mut ctx, &checked, ver).into_bytes())
            }
            other => return Err(format!("unknown dashboard_screen op: {other}").into()),
        };
        out.push(bo_out(&val));
    }

    Ok(Json::Array(out))
}
