//! Development-only transport for 6 WP_List_Table subclasses (30 methods):
//! WP_Application_Passwords_List_Table (12), WP_Themes_List_Table (11),
//! WP_Post_Comments_List_Table (4), WP_Links_List_Table::column_default (1),
//! and WP_Privacy_Data_{Export,Removal}_Requests_List_Table::get_primary_column_aria_label (2).

use serde_json::Value as Json;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{HookContext, Hooks};
use wprs_php::{PhpArray, Value};

use crate::admin::list_table_subclasses_api::{
    ThemeEntry, WpApplicationPasswordsListTable, WpThemesListTable,
    links_list_table_column_default, post_comments_display, post_comments_get_column_info,
    post_comments_get_per_page, post_comments_get_table_classes,
    privacy_export_primary_column_aria_label, privacy_removal_primary_column_aria_label,
};
use crate::admin::plugin_api::php_push;
use crate::block_objects_vectors::bo_out;

#[derive(Default)]
struct LtsCtx {
    hooks: Hooks<Self>,
    protocols: ProtocolState,
    tables: EntityTables,
    utf8: Option<bool>,
}

impl HookContext for LtsCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl ProtocolContext for LtsCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for LtsCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl Utf8Context for LtsCtx {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for LtsCtx {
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

fn json_to_theme(val: &Json) -> ThemeEntry {
    let get = |k: &str| val.get(k).and_then(Json::as_str).unwrap_or("").to_owned();
    let tags = val
        .get("tags")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let parent_name = val
        .get("parent_name")
        .and_then(Json::as_str)
        .map(str::to_owned);
    ThemeEntry {
        stylesheet: get("stylesheet"),
        template: get("template"),
        name: get("name"),
        version: get("version"),
        author: get("author"),
        author_uri: get("author_uri"),
        description: get("description"),
        tags,
        screenshot: get("screenshot"),
        parent_name,
    }
}

pub(crate) fn evaluate(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = LtsCtx::default();
    let mut app_pw = WpApplicationPasswordsListTable {
        screen_id: "profile".to_owned(),
        ..WpApplicationPasswordsListTable::default()
    };
    let mut themes_tbl = WpThemesListTable::construct("themes", "themes");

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
            "app_pw_get_columns" => Value::Array(app_pw.get_columns()),
            "app_pw_default_primary" => {
                Value::String(app_pw.get_default_primary_column_name().as_bytes().to_vec())
            }
            "app_pw_prepare_items" => {
                let items: Vec<PhpArray> = arr
                    .get(1)
                    .and_then(Json::as_array)
                    .map(|a| a.iter().map(json_to_php_array).collect())
                    .unwrap_or_default();
                app_pw.prepare_items(items);
                let mut res = PhpArray::new();
                for it in &app_pw.items {
                    php_push(&mut res, Value::Array(it.clone()));
                }
                Value::Array(res)
            }
            "app_pw_column_name" => {
                let item = arr.get(1).map(json_to_php_array).unwrap_or_default();
                Value::String(app_pw.column_name(&mut ctx, &item).into_bytes())
            }
            "app_pw_column_created" => {
                let item = arr.get(1).map(json_to_php_array).unwrap_or_default();
                Value::String(app_pw.column_created(&item).into_bytes())
            }
            "app_pw_column_last_used" => {
                let item = arr.get(1).map(json_to_php_array).unwrap_or_default();
                Value::String(app_pw.column_last_used(&item).into_bytes())
            }
            "app_pw_column_last_ip" => {
                let item = arr.get(1).map(json_to_php_array).unwrap_or_default();
                Value::String(app_pw.column_last_ip(&item).into_bytes())
            }
            "app_pw_column_revoke" => {
                let item = arr.get(1).map(json_to_php_array).unwrap_or_default();
                Value::String(app_pw.column_revoke(&mut ctx, &item).into_bytes())
            }
            "app_pw_column_default" => {
                let item = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let col = arr.get(2).and_then(Json::as_str).unwrap_or("");
                Value::String(app_pw.column_default(&item, col).into_bytes())
            }
            "app_pw_display_tablenav" => {
                let which = arr.get(1).and_then(Json::as_str).unwrap_or("top");
                Value::String(app_pw.display_tablenav(&mut ctx, which).into_bytes())
            }
            "app_pw_single_row" => {
                let item = arr.get(1).map(json_to_php_array).unwrap_or_default();
                Value::String(app_pw.single_row(&mut ctx, &item).into_bytes())
            }
            "app_pw_print_js_template_row" => {
                Value::String(app_pw.print_js_template_row(&mut ctx).into_bytes())
            }
            "themes_construct" => {
                let sid = arr.get(1).and_then(Json::as_str).unwrap_or("themes");
                let base = arr.get(2).and_then(Json::as_str).unwrap_or("themes");
                themes_tbl = WpThemesListTable::construct(sid, base);
                Value::Bool(themes_tbl.ajax)
            }
            "themes_ajax_user_can" => {
                let can = arr.get(1).and_then(Json::as_bool).unwrap_or(false);
                Value::Bool(themes_tbl.ajax_user_can(can))
            }
            "themes_get_columns" => Value::Array(themes_tbl.get_columns()),
            "themes_prepare_items" => {
                let all: Vec<ThemeEntry> = arr
                    .get(1)
                    .and_then(Json::as_array)
                    .map(|a| a.iter().map(json_to_theme).collect())
                    .unwrap_or_default();
                let active = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let search = arr.get(3).and_then(Json::as_str);
                let features: Vec<String> = arr
                    .get(4)
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Json::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let paged = arr.get(5).and_then(Json::as_i64).unwrap_or(1);
                themes_tbl.prepare_items(all, active, search, features, paged);
                let mut res = PhpArray::new();
                for it in &themes_tbl.items {
                    php_push(&mut res, Value::String(it.stylesheet.as_bytes().to_vec()));
                }
                Value::Array(res)
            }
            "themes_search_theme" => {
                let th = arr.get(1).map(json_to_theme).unwrap_or_default();
                Value::Bool(themes_tbl.search_theme(&th))
            }
            "themes_no_items" => {
                let ms = arr.get(1).and_then(Json::as_bool).unwrap_or(false);
                let can_inst = arr.get(2).and_then(Json::as_bool).unwrap_or(true);
                let can_net = arr.get(3).and_then(Json::as_bool).unwrap_or(false);
                let blog_id = arr.get(4).and_then(Json::as_i64).unwrap_or(1);
                let admin_url = arr
                    .get(5)
                    .and_then(Json::as_str)
                    .unwrap_or("http://127.0.0.1:8889/wp-admin/");
                let net_url = arr
                    .get(6)
                    .and_then(Json::as_str)
                    .unwrap_or("http://127.0.0.1:8889/wp-admin/network/");
                let site_name = arr.get(7).and_then(Json::as_str).unwrap_or("Test Site");
                Value::String(
                    themes_tbl
                        .no_items(
                            ms, can_inst, can_net, blog_id, admin_url, net_url, site_name,
                        )
                        .into_bytes(),
                )
            }
            "themes_tablenav" => {
                let which = arr.get(1).and_then(Json::as_str).unwrap_or("top");
                Value::String(themes_tbl.tablenav(which, "").into_bytes())
            }
            "themes_display" => {
                let ms = arr.get(1).and_then(Json::as_bool).unwrap_or(false);
                let can_inst = arr.get(2).and_then(Json::as_bool).unwrap_or(true);
                let can_net = arr.get(3).and_then(Json::as_bool).unwrap_or(false);
                let can_del = arr.get(4).and_then(Json::as_bool).unwrap_or(false);
                let admin_url = arr
                    .get(5)
                    .and_then(Json::as_str)
                    .unwrap_or("http://127.0.0.1:8889/wp-admin/");
                let cust_url = arr
                    .get(6)
                    .and_then(Json::as_str)
                    .unwrap_or("http://127.0.0.1:8889/wp-admin/customize.php");
                Value::String(
                    themes_tbl
                        .display(
                            &mut ctx,
                            ms,
                            can_inst,
                            can_net,
                            can_del,
                            1,
                            admin_url,
                            "http://127.0.0.1:8889/wp-admin/network/",
                            "Test Site",
                            cust_url,
                            "NONCE",
                        )
                        .into_bytes(),
                )
            }
            "themes_js_vars" => {
                let s = arr.get(1).and_then(Json::as_str);
                let extra = arr.get(2).and_then(Json::as_object);
                Value::String(themes_tbl.js_vars(&mut ctx, s, extra).into_bytes())
            }
            "post_comments_get_column_info" => Value::Array(post_comments_get_column_info()),
            "post_comments_get_table_classes" => Value::Array(post_comments_get_table_classes(&[
                "widefat",
                "fixed",
                "striped",
                "table-view-list",
                "comments",
            ])),
            "post_comments_get_per_page" => Value::Int(post_comments_get_per_page()),
            "post_comments_display" => {
                let output_empty = arr.get(1).and_then(Json::as_bool).unwrap_or(true);
                let rows_html = if output_empty {
                    ""
                } else {
                    "<tr class=\"no-items\"><td class=\"colspanchange\" colspan=\"2\">No comments found.</td></tr>"
                };
                Value::String(
                    post_comments_display(
                        "comment",
                        &[
                            "widefat",
                            "fixed",
                            "striped",
                            "table-view-list",
                            "comments",
                            "wp-list-table",
                            "comments-box",
                        ],
                        output_empty,
                        rows_html,
                    )
                    .into_bytes(),
                )
            }
            "links_column_default" => {
                let col = arr.get(1).and_then(Json::as_str).unwrap_or("custom");
                let lid = arr.get(2).and_then(Json::as_i64).unwrap_or(1);
                Value::String(links_list_table_column_default(col, lid).into_bytes())
            }
            "privacy_export_aria_label" => {
                let email = arr.get(1).and_then(Json::as_str).unwrap_or("");
                Value::String(privacy_export_primary_column_aria_label(email).into_bytes())
            }
            "privacy_removal_aria_label" => {
                let email = arr.get(1).and_then(Json::as_str).unwrap_or("");
                Value::String(privacy_removal_primary_column_aria_label(email).into_bytes())
            }
            other => return Err(format!("unknown list_table_subclasses op: {other}").into()),
        };
        out.push(bo_out(&val));
    }

    Ok(Json::Array(out))
}
