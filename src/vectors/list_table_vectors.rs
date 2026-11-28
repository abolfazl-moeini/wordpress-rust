//! Development-only transport for wp-admin/includes/class-wp-list-table.php vectors.

use serde_json::Value as Json;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};

use crate::admin::list_table_api::{ListTableEnv, WpListTable};
use crate::block_objects_vectors::bo_out;

#[derive(Default)]
struct LtCtx {
    hooks: Hooks<Self>,
    protocols: ProtocolState,
    tables: EntityTables,
    utf8: Option<bool>,
}

impl HookContext for LtCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl ProtocolContext for LtCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for LtCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl Utf8Context for LtCtx {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for LtCtx {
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
    let mut ctx = LtCtx::default();
    let mut env = ListTableEnv {
        http_host: input
            .get("http_host")
            .and_then(Json::as_str)
            .unwrap_or("127.0.0.1:8889")
            .to_owned(),
        request_uri: input
            .get("request_uri")
            .and_then(Json::as_str)
            .unwrap_or("/wp-admin/edit.php")
            .to_owned(),
        posts_list_mode: input
            .get("posts_list_mode")
            .and_then(Json::as_str)
            .unwrap_or("list")
            .to_owned(),
        cb_counter: 1,
        ..Default::default()
    };

    let init_args = input
        .get("construct_args")
        .map(json_to_php_array)
        .unwrap_or_default();
    let mut table = WpListTable::construct("Wprs_Test_List_Table", &init_args);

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
            "set_env" => {
                if let Some(obj) = arr.get(1).and_then(Json::as_object) {
                    if let Some(v) = obj.get("request") {
                        env.request = json_to_php_array(v);
                    }
                    if let Some(v) = obj.get("get") {
                        env.get = json_to_php_array(v);
                    }
                    if let Some(v) = obj.get("user_options") {
                        env.user_options = json_to_php_array(v);
                    }
                    if let Some(v) = obj.get("posts_list_mode").and_then(Json::as_str) {
                        env.posts_list_mode = v.to_owned();
                    }
                    if let Some(v) = obj.get("request_uri").and_then(Json::as_str) {
                        env.request_uri = v.to_owned();
                    }
                }
                Value::Null
            }
            "set_table" => {
                if let Some(obj) = arr.get(1).and_then(Json::as_object) {
                    if let Some(v) = obj.get("items") {
                        table.items = json_to_php_array(v);
                    }
                    if let Some(v) = obj.get("columns") {
                        table.columns = json_to_php_array(v);
                        table.column_headers = None;
                    }
                    if let Some(v) = obj.get("hidden_columns") {
                        table.hidden_columns = json_to_php_array(v);
                        table.column_headers = None;
                    }
                    if let Some(v) = obj.get("sortable_columns") {
                        table.sortable_columns = json_to_php_array(v);
                        table.column_headers = None;
                    }
                    if let Some(v) = obj.get("views") {
                        table.views_data = json_to_php_array(v);
                    }
                    if let Some(v) = obj.get("bulk_actions") {
                        table.bulk_actions_data = json_to_php_array(v);
                        table.actions = None;
                    }
                    if let Some(v) = obj.get("default_primary") {
                        table.default_primary_override = v.as_str().map(str::to_owned);
                        table.column_headers = None;
                    }
                    if let Some(v) = obj.get("primary_aria_label_key") {
                        table.primary_aria_label_key = v.as_str().map(str::to_owned);
                    }
                    if let Some(v) = obj.get("column_headers") {
                        table.column_headers = if v.is_null() {
                            None
                        } else {
                            Some(json_to_php_array(v))
                        };
                    }
                }
                Value::Null
            }
            "reconstruct" => {
                let args = arr.get(1).map(json_to_php_array).unwrap_or_default();
                table = WpListTable::construct("Wprs_Test_List_Table", &args);
                let mut snap = PhpArray::new();
                snap.insert(
                    Key::String(b"args".to_vec()),
                    Value::Array(table.args.clone()),
                );
                snap.insert(
                    Key::String(b"screen_id".to_vec()),
                    Value::String(table.screen_id.as_bytes().to_vec()),
                );
                snap.insert(
                    Key::String(b"screen_base".to_vec()),
                    Value::String(table.screen_base.as_bytes().to_vec()),
                );
                snap.insert(
                    Key::String(b"modes".to_vec()),
                    Value::Array(table.modes.clone()),
                );
                Value::Array(snap)
            }
            "__get" => {
                let prop = arr.get(1).and_then(Json::as_str).unwrap_or("");
                table.magic_get(prop)
            }
            "__set" => {
                let prop = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let v = arr
                    .get(2)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                table.magic_set(prop, v);
                Value::Null
            }
            "__isset" => {
                let prop = arr.get(1).and_then(Json::as_str).unwrap_or("");
                Value::Bool(table.magic_isset(prop))
            }
            "__unset" => {
                let prop = arr.get(1).and_then(Json::as_str).unwrap_or("");
                table.magic_unset(prop);
                Value::Null
            }
            "__call" => {
                let m = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let call_args: Vec<Value> = arr
                    .get(2)
                    .and_then(Json::as_array)
                    .map(|a| a.iter().cloned().map(Value::from_json).collect())
                    .unwrap_or_default();
                table.magic_call(&mut ctx, &env, m, &call_args)
            }
            "set_pagination_args" => {
                let args = arr.get(1).map(json_to_php_array).unwrap_or_default();
                table.set_pagination_args(&args);
                Value::Array(table.pagination_args.clone())
            }
            "get_pagination_arg" => {
                let key = arr.get(1).and_then(Json::as_str).unwrap_or("");
                table.get_pagination_arg(&env, key)
            }
            "get_pagenum" => Value::Int(table.get_pagenum(&env)),
            "get_items_per_page" => {
                let opt = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let def = arr.get(2).and_then(Json::as_i64).unwrap_or(20);
                Value::Int(table.get_items_per_page(&env, opt, def))
            }
            "has_items" => Value::Bool(table.has_items()),
            "no_items" => Value::String(table.no_items().into_bytes()),
            "current_action" => table.current_action(&env),
            "get_table_classes" => Value::Array(table.get_table_classes(&mut ctx, &env)),
            "_js_vars" => Value::String(table.js_vars().into_bytes()),
            "get_views_links" => {
                let data = arr.get(1).map(json_to_php_array).unwrap_or_default();
                Value::Array(table.get_views_links(&mut ctx, &data))
            }
            "get_views" => Value::Array(table.get_views()),
            "views" => Value::String(table.views().into_bytes()),
            "get_bulk_actions" => Value::Array(table.get_bulk_actions()),
            "bulk_actions" => {
                let which = arr.get(1).and_then(Json::as_str).unwrap_or("");
                Value::String(table.bulk_actions(&mut ctx, which).into_bytes())
            }
            "row_actions" => {
                let acts = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let always = arr.get(2).and_then(Json::as_bool).unwrap_or(false);
                Value::String(table.row_actions(&env, &acts, always).into_bytes())
            }
            "view_switcher" => {
                let mode = arr.get(1).and_then(Json::as_str).unwrap_or("list");
                Value::String(table.view_switcher(&mut ctx, &env, mode).into_bytes())
            }
            "get_sortable_columns" => Value::Array(table.get_sortable_columns()),
            "get_default_primary_column_name" => {
                Value::String(table.get_default_primary_column_name().into_bytes())
            }
            "get_primary_column" => Value::String(table.get_primary_column().into_bytes()),
            "get_primary_column_name" => {
                Value::String(table.get_primary_column_name().into_bytes())
            }
            "get_column_info" => Value::Array(table.get_column_info()),
            "get_column_count" => Value::Int(table.get_column_count()),
            "print_column_headers" => {
                let with_id = arr.get(1).and_then(Json::as_bool).unwrap_or(true);
                Value::String(
                    table
                        .print_column_headers(&mut ctx, &mut env, with_id)
                        .into_bytes(),
                )
            }
            "print_table_description" => {
                Value::String(table.print_table_description(&env).into_bytes())
            }
            "display_tablenav" => {
                let which = arr.get(1).and_then(Json::as_str).unwrap_or("bottom");
                Value::String(table.display_tablenav(&mut ctx, &env, which).into_bytes())
            }
            "extra_tablenav" => {
                let which = arr.get(1).and_then(Json::as_str).unwrap_or("bottom");
                Value::String(table.extra_tablenav(which).into_bytes())
            }
            "display_rows_or_placeholder" => {
                Value::String(table.display_rows_or_placeholder(&mut ctx).into_bytes())
            }
            "display_rows" => Value::String(table.display_rows(&mut ctx).into_bytes()),
            "single_row" => {
                let item = arr
                    .get(1)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                Value::String(table.single_row(&mut ctx, &item).into_bytes())
            }
            "column_default" => {
                let item = arr
                    .get(1)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                let col = arr.get(2).and_then(Json::as_str).unwrap_or("");
                Value::String(table.column_default(&item, col).into_bytes())
            }
            "column_cb" => {
                let item = arr
                    .get(1)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                Value::String(table.column_cb(&item).into_bytes())
            }
            "get_primary_column_aria_label" => {
                let item = arr
                    .get(1)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                Value::String(table.get_primary_column_aria_label(&item).into_bytes())
            }
            "single_row_columns" => {
                let item = arr
                    .get(1)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                Value::String(table.single_row_columns(&mut ctx, &item).into_bytes())
            }
            "handle_row_actions" => {
                let item = arr
                    .get(1)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                let col = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let prim = arr.get(3).and_then(Json::as_str).unwrap_or("");
                Value::String(table.handle_row_actions(&item, col, prim).into_bytes())
            }
            other => return Err(format!("unknown list_table op: {other}").into()),
        };
        out.push(bo_out(&val));
    }

    Ok(Json::Array(out))
}
