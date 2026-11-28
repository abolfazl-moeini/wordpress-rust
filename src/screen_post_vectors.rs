//! Development-only transport for WP_Screen (remaining 11), post.php (8),
//! template.php (6), and misc.php (2) differential vectors.

use serde_json::Value as Json;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};

use crate::admin::screen_post_api::{
    WpScreenExt, disable_block_editor_for_navigation_post_type,
    disable_content_editor_for_navigation_post_type, do_block_editor_incompatible_meta_box,
    enable_content_editor_for_navigation_post_type, get_media_states, media_states_html,
    post_states_html, postbox_classes, taxonomy_meta_box_sanitize_cb_checkboxes,
    taxonomy_meta_box_sanitize_cb_input, wp_admin_canonical_url, wp_admin_html_begin,
    wp_block_editor_posts_page_notice, wp_edit_attachments_query_vars, wp_get_allowed_postdata,
    wp_print_theme_file_tree,
};
use crate::block_objects_vectors::bo_out;

#[derive(Default)]
struct SpCtx {
    hooks: Hooks<Self>,
    protocols: ProtocolState,
    tables: EntityTables,
    utf8: Option<bool>,
}

impl HookContext for SpCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl ProtocolContext for SpCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for SpCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl Utf8Context for SpCtx {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for SpCtx {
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
    let mut ctx = SpCtx::default();
    let mut screen = WpScreenExt::construct();
    let mut nav_editor_supported = true;
    let admin_url_base = input
        .get("admin_url")
        .and_then(Json::as_str)
        .unwrap_or("http://127.0.0.1:8889/wp-admin/")
        .to_owned();
    let mut relative_file = String::new();
    let mut stylesheet = String::new();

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
            "set_screen" => {
                if let Some(obj) = arr.get(1).and_then(Json::as_object) {
                    if let Some(s) = obj.get("id").and_then(Json::as_str) {
                        screen.id = s.to_owned();
                    }
                    if let Some(s) = obj.get("base").and_then(Json::as_str) {
                        screen.base = s.to_owned();
                    }
                    if let Some(s) = obj.get("post_type").and_then(Json::as_str) {
                        screen.post_type = s.to_owned();
                    }
                    if let Some(s) = obj.get("taxonomy").and_then(Json::as_str) {
                        screen.taxonomy = s.to_owned();
                    }
                    if let Some(n) = obj.get("columns").and_then(Json::as_i64) {
                        screen.columns = n;
                    }
                    if let Some(v) = obj.get("options") {
                        screen.options = json_to_php_array(v);
                        screen.show_screen_options_cache = None;
                    }
                    if let Some(v) = obj.get("column_headers") {
                        screen.column_headers = json_to_php_array(v);
                        screen.show_screen_options_cache = None;
                    }
                    if let Some(v) = obj.get("hidden_columns") {
                        screen.hidden_columns = json_to_php_array(v);
                    }
                    if let Some(b) = obj.get("has_meta_boxes").and_then(Json::as_bool) {
                        screen.has_meta_boxes = b;
                        screen.show_screen_options_cache = None;
                    }
                    if let Some(v) = obj.get("user_options") {
                        screen.user_options = json_to_php_array(v);
                    }
                    if let Some(s) = obj.get("posts_list_mode").and_then(Json::as_str) {
                        screen.posts_list_mode = s.to_owned();
                    }
                }
                Value::Null
            }
            "set_current_screen" => {
                screen.set_current_screen();
                let mut snap = PhpArray::new();
                snap.insert(
                    Key::String(b"typenow".to_vec()),
                    Value::String(screen.typenow.as_bytes().to_vec()),
                );
                snap.insert(
                    Key::String(b"taxnow".to_vec()),
                    Value::String(screen.taxnow.as_bytes().to_vec()),
                );
                Value::Array(snap)
            }
            "add_old_compat_help" => {
                let help = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let sid = screen.id.clone();
                screen.add_old_compat_help(&sid, help);
                Value::Null
            }
            "get_columns" => Value::Int(screen.get_columns()),
            "show_screen_options" => Value::Bool(screen.show_screen_options()),
            "render_meta_boxes_preferences" => {
                Value::String(screen.render_meta_boxes_preferences().into_bytes())
            }
            "render_list_table_columns_preferences" => {
                Value::String(screen.render_list_table_columns_preferences().into_bytes())
            }
            "render_screen_layout" => {
                Value::String(screen.render_screen_layout(&mut ctx).into_bytes())
            }
            "render_per_page_options" => {
                Value::String(screen.render_per_page_options(&mut ctx).into_bytes())
            }
            "render_view_mode" => Value::String(screen.render_view_mode().into_bytes()),
            "render_screen_options" => {
                let wrap = arr.get(1).and_then(Json::as_bool).unwrap_or(true);
                Value::String(screen.render_screen_options(&mut ctx, wrap).into_bytes())
            }
            "_wp_get_allowed_postdata" => {
                let pd = arr.get(1).map(json_to_php_array).unwrap_or_default();
                Value::Array(wp_get_allowed_postdata(&pd))
            }
            "postbox_classes" => {
                let box_id = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let scr_id = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let get_edit = arr.get(3).and_then(Json::as_str);
                let closed: Option<Vec<String>> = arr.get(4).and_then(Json::as_array).map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_owned)
                        .collect()
                });
                Value::String(
                    postbox_classes(box_id, scr_id, get_edit, closed.as_deref()).into_bytes(),
                )
            }
            "taxonomy_meta_box_sanitize_cb_checkboxes" => {
                let tax = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let terms = arr.get(2).map(json_to_php_array).unwrap_or_default();
                Value::Array(taxonomy_meta_box_sanitize_cb_checkboxes(tax, &terms))
            }
            "taxonomy_meta_box_sanitize_cb_input" => {
                let tax = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let terms = arr
                    .get(2)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                Value::Array(taxonomy_meta_box_sanitize_cb_input(tax, &terms, &[]))
            }
            "_disable_block_editor_for_navigation_post_type" => {
                let v = arr.get(1).and_then(Json::as_bool).unwrap_or(true);
                let pt = arr.get(2).and_then(Json::as_str).unwrap_or("");
                Value::Bool(disable_block_editor_for_navigation_post_type(v, pt))
            }
            "_disable_content_editor_for_navigation_post_type" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("");
                disable_content_editor_for_navigation_post_type(pt, &mut nav_editor_supported);
                Value::Bool(nav_editor_supported)
            }
            "_enable_content_editor_for_navigation_post_type" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("");
                enable_content_editor_for_navigation_post_type(pt, &mut nav_editor_supported);
                Value::Bool(nav_editor_supported)
            }
            "wp_edit_attachments_query_vars" => {
                let q = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let can_read = arr.get(2).and_then(Json::as_bool).unwrap_or(true);
                let per_page = arr.get(3).and_then(Json::as_i64).unwrap_or(20);
                let uid = arr.get(4).and_then(Json::as_i64).unwrap_or(1);
                Value::Array(wp_edit_attachments_query_vars(&q, can_read, per_page, uid))
            }
            "_wp_admin_html_begin" => {
                let bar = arr.get(1).and_then(Json::as_bool).unwrap_or(false);
                Value::String(
                    wp_admin_html_begin(bar, "lang=\"en-US\"", "text/html", "UTF-8").into_bytes(),
                )
            }
            "_wp_block_editor_posts_page_notice" => {
                Value::String(wp_block_editor_posts_page_notice().into_bytes())
            }
            "do_block_editor_incompatible_meta_box" => {
                let pname = arr.get(1).and_then(Json::as_str);
                Value::String(do_block_editor_incompatible_meta_box(pname).into_bytes())
            }
            "_post_states" => {
                let states = arr.get(1).map(json_to_php_array).unwrap_or_default();
                Value::String(post_states_html(&states).into_bytes())
            }
            "get_media_states" => {
                let pid = arr.get(1).and_then(Json::as_i64).unwrap_or(0);
                let icon = arr.get(2).and_then(Json::as_i64).unwrap_or(0);
                let logo = arr.get(3).and_then(Json::as_i64).unwrap_or(0);
                Value::Array(get_media_states(pid, icon, logo))
            }
            "_media_states" => {
                let pid = arr.get(1).and_then(Json::as_i64).unwrap_or(0);
                let icon = arr.get(2).and_then(Json::as_i64).unwrap_or(0);
                let logo = arr.get(3).and_then(Json::as_i64).unwrap_or(0);
                Value::String(media_states_html(pid, icon, logo).into_bytes())
            }
            "wp_admin_canonical_url" => {
                let host = arr
                    .get(1)
                    .and_then(Json::as_str)
                    .unwrap_or("127.0.0.1:8889");
                let uri = arr
                    .get(2)
                    .and_then(Json::as_str)
                    .unwrap_or("/wp-admin/edit.php");
                Value::String(wp_admin_canonical_url(&mut ctx, host, uri).into_bytes())
            }
            "set_theme_ctx" => {
                relative_file = arr.get(1).and_then(Json::as_str).unwrap_or("").to_owned();
                stylesheet = arr.get(2).and_then(Json::as_str).unwrap_or("").to_owned();
                Value::Null
            }
            "wp_print_theme_file_tree" => {
                let tree = arr
                    .get(1)
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Null);
                let mut html = String::new();
                wp_print_theme_file_tree(
                    &mut ctx,
                    &admin_url_base,
                    &relative_file,
                    &stylesheet,
                    &tree,
                    2,
                    1,
                    1,
                    &mut html,
                );
                Value::String(html.into_bytes())
            }
            other => return Err(format!("unknown screen_post op: {other}").into()),
        };
        out.push(bo_out(&val));
    }

    Ok(Json::Array(out))
}
