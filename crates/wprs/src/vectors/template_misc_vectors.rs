//! Development-only transport for wp-admin/includes/template.php and misc.php vectors.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value as Json;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};

use crate::admin::plugin_api::php_push;
use crate::admin::template_misc_api::{
    AdminTemplateMiscState, add_meta_box, add_settings_error, add_settings_field,
    add_settings_section, admin_search_query, convert_to_screen, extract_from_markers,
    get_settings_errors, get_submit_button, got_mod_rewrite, got_url_rewrite, insert_with_markers,
    local_storage_notice, remove_meta_box, settings_errors, show_message, submit_button,
    the_post_password, wp_admin_viewport_meta, wp_comment_trashnotice, wp_doc_link_parse,
    wp_heartbeat_set_suspension, wp_make_plugin_file_tree, wp_make_theme_file_tree,
    wp_page_reload_on_back_button_js, wp_posts_page_notice, wp_print_plugin_file_tree,
    wp_privacy_settings_filter_draft_page_titles, wp_reset_vars, wp_star_rating,
};
use crate::block_objects_vectors::bo_out;

#[derive(Default)]
struct TplMiscCtx {
    hooks: Hooks<Self>,
    protocols: ProtocolState,
    tables: EntityTables,
    utf8: Option<bool>,
}

impl HookContext for TplMiscCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl ProtocolContext for TplMiscCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for TplMiscCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl Utf8Context for TplMiscCtx {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for TplMiscCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn json_to_php_array(val: &Json) -> PhpArray {
    match Value::from_json(val.clone()) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

pub(crate) fn evaluate(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = TplMiscCtx::default();
    let mut state = AdminTemplateMiscState {
        admin_url_base: input
            .get("admin_url")
            .and_then(Json::as_str)
            .unwrap_or("http://127.0.0.1:8889/wp-admin/")
            .to_owned(),
        apache_mod_rewrite: false,
        ..Default::default()
    };

    let tmp_dir: Option<PathBuf> = if input
        .get("use_tmp")
        .and_then(Json::as_bool)
        .unwrap_or(false)
    {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("wprs-tpl-misc-rust-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        if let Some(files) = input.get("files").and_then(Json::as_object) {
            for (rel, content) in files {
                let full = dir.join(rel);
                std::fs::write(&full, content.as_str().unwrap_or_default().as_bytes())?;
            }
        }
        Some(dir)
    } else {
        None
    };

    let ops = input["ops"].as_array().ok_or("missing ops")?;
    let mut output = Vec::with_capacity(ops.len());

    for op in ops {
        let name = op[0].as_str().ok_or("missing op name")?;
        let s = |idx: usize| -> &str { op.get(idx).and_then(Json::as_str).unwrap_or("") };
        let val = |idx: usize| -> Value {
            op.get(idx)
                .map(|v| Value::from_json(v.clone()))
                .unwrap_or(Value::Null)
        };

        let result: Value = match name {
            "set_ctx" => {
                if let Some(obj) = op.get(1).and_then(Json::as_object) {
                    if let Some(v) = obj.get("current_screen_id") {
                        state.current_screen_id = v.as_str().map(ToOwned::to_owned);
                    }
                    if let Some(v) = obj.get("settings_updated").and_then(Json::as_bool) {
                        state.settings_updated = v;
                    }
                    if let Some(v) = obj.get("request_s") {
                        state.request_s = v.as_str().map(ToOwned::to_owned);
                    }
                    if let Some(v) = obj.get("post_password") {
                        state.post_password = v.as_str().map(ToOwned::to_owned);
                    }
                    if let Some(v) = obj.get("pagenow").and_then(Json::as_str) {
                        state.pagenow = v.to_owned();
                    }
                    if let Some(v) = obj.get("plugin_editor_file").and_then(Json::as_str) {
                        state.plugin_editor_file = v.to_owned();
                    }
                    if let Some(v) = obj.get("plugin_editor_plugin").and_then(Json::as_str) {
                        state.plugin_editor_plugin = v.to_owned();
                    }
                    if let Some(v) = obj.get("is_nginx").and_then(Json::as_bool) {
                        state.is_nginx = v;
                    }
                    if let Some(v) = obj.get("is_caddy").and_then(Json::as_bool) {
                        state.is_caddy = v;
                    }
                    if let Some(v) = obj.get("get_vars") {
                        state.get_vars = json_to_php_array(v);
                    }
                    if let Some(v) = obj.get("post_vars") {
                        state.post_vars = json_to_php_array(v);
                    }
                }
                Value::Null
            }
            "convert_to_screen" => {
                let (id, base) = convert_to_screen(s(1));
                let mut pair = PhpArray::new();
                php_push(&mut pair, Value::String(id.into_bytes()));
                php_push(&mut pair, Value::String(base.into_bytes()));
                Value::Array(pair)
            }
            "add_meta_box" => {
                add_meta_box(
                    &mut state,
                    s(1),
                    s(2),
                    s(3),
                    &val(4),
                    op.get(5).and_then(Json::as_str).unwrap_or("advanced"),
                    op.get(6).and_then(Json::as_str).unwrap_or("default"),
                    val(7),
                );
                Value::Null
            }
            "remove_meta_box" => {
                remove_meta_box(&mut state, s(1), &val(2), s(3));
                Value::Null
            }
            "dump_meta_boxes" => Value::Array(state.wp_meta_boxes.clone()),
            "add_settings_section" => {
                let args = op.get(5).map(json_to_php_array).unwrap_or_default();
                add_settings_section(&mut state, s(1), s(2), s(3), s(4), &args);
                Value::Null
            }
            "add_settings_field" => {
                let section = op.get(5).and_then(Json::as_str).unwrap_or("default");
                let args = op
                    .get(6)
                    .map(|v| Value::from_json(v.clone()))
                    .unwrap_or_else(|| Value::Array(PhpArray::new()));
                add_settings_field(&mut state, s(1), s(2), s(3), s(4), section, args);
                Value::Null
            }
            "dump_settings_reg" => {
                let mut snap = PhpArray::new();
                snap.insert(
                    Key::from_bytes(b"sections".to_vec()),
                    Value::Array(state.wp_settings_sections.clone()),
                );
                snap.insert(
                    Key::from_bytes(b"fields".to_vec()),
                    Value::Array(state.wp_settings_fields.clone()),
                );
                Value::Array(snap)
            }
            "add_settings_error" => {
                let t = op.get(4).and_then(Json::as_str).unwrap_or("error");
                add_settings_error(&mut state, s(1), s(2), s(3), t);
                Value::Null
            }
            "get_settings_errors" => Value::Array(get_settings_errors(&state, s(1))),
            "settings_errors" => {
                let hide = op.get(3).and_then(Json::as_bool).unwrap_or(false);
                Value::String(settings_errors(&mut ctx, &state, s(1), hide).into_bytes())
            }
            "get_submit_button" => {
                let btn_type = op
                    .get(2)
                    .map(|v| Value::from_json(v.clone()))
                    .unwrap_or_else(|| Value::String(b"primary large".to_vec()));
                let btn_name = op.get(3).and_then(Json::as_str).unwrap_or("submit");
                let wrap = op.get(4).and_then(Json::as_bool).unwrap_or(true);
                let other = op
                    .get(5)
                    .map(|v| Value::from_json(v.clone()))
                    .unwrap_or_else(|| Value::String(Vec::new()));
                Value::String(
                    get_submit_button(&mut ctx, s(1), &btn_type, btn_name, wrap, &other)
                        .into_bytes(),
                )
            }
            "submit_button" => {
                let btn_type = op
                    .get(2)
                    .map(|v| Value::from_json(v.clone()))
                    .unwrap_or_else(|| Value::String(b"primary".to_vec()));
                let btn_name = op.get(3).and_then(Json::as_str).unwrap_or("submit");
                let wrap = op.get(4).and_then(Json::as_bool).unwrap_or(true);
                let other = op
                    .get(5)
                    .map(|v| Value::from_json(v.clone()))
                    .unwrap_or_else(|| Value::String(Vec::new()));
                Value::String(
                    submit_button(&mut ctx, s(1), &btn_type, btn_name, wrap, &other).into_bytes(),
                )
            }
            "wp_star_rating" => {
                let args = op.get(1).map(json_to_php_array).unwrap_or_default();
                let (ret, echoed) = wp_star_rating(&args);
                let mut pair = PhpArray::new();
                php_push(&mut pair, Value::String(ret.into_bytes()));
                php_push(&mut pair, Value::String(echoed.into_bytes()));
                Value::Array(pair)
            }
            "_local_storage_notice" => Value::String(local_storage_notice().into_bytes()),
            "_wp_posts_page_notice" => Value::String(wp_posts_page_notice().into_bytes()),
            "_admin_search_query" => {
                Value::String(admin_search_query(&mut ctx, &state).into_bytes())
            }
            "wp_comment_trashnotice" => Value::String(wp_comment_trashnotice().into_bytes()),
            "the_post_password" => Value::String(the_post_password(&mut ctx, &state).into_bytes()),
            "extract_from_markers" => {
                let full = match tmp_dir.as_ref() {
                    Some(d) => d.join(s(1)).to_string_lossy().into_owned(),
                    None => s(1).to_owned(),
                };
                Value::Array(extract_from_markers(&full, s(2)))
            }
            "insert_with_markers" => {
                let full = match tmp_dir.as_ref() {
                    Some(d) => d.join(s(1)).to_string_lossy().into_owned(),
                    None => s(1).to_owned(),
                };
                Value::Bool(insert_with_markers(&full, s(2), &val(3)))
            }
            "read_file" => {
                let full = match tmp_dir.as_ref() {
                    Some(d) => d.join(s(1)),
                    None => PathBuf::from(s(1)),
                };
                let bytes = std::fs::read(&full).unwrap_or_default();
                Value::String(bytes)
            }
            "wp_make_theme_file_tree" => {
                let files = json_to_php_array(op.get(1).unwrap_or(&Json::Null));
                Value::Array(wp_make_theme_file_tree(&files))
            }
            "wp_make_plugin_file_tree" => {
                let files = json_to_php_array(op.get(1).unwrap_or(&Json::Null));
                Value::Array(wp_make_plugin_file_tree(&files))
            }
            "wp_print_plugin_file_tree" => {
                let tree = val(1);
                let mut html = String::new();
                wp_print_plugin_file_tree(&mut ctx, &state, &tree, "", 2, 1, 1, &mut html);
                Value::String(html.into_bytes())
            }
            "wp_reset_vars" => {
                let vars = json_to_php_array(op.get(1).unwrap_or(&Json::Null));
                wp_reset_vars(&mut state, &vars);
                Value::Array(state.globals.clone())
            }
            "show_message" => {
                let data = op.get(2).and_then(Json::as_str);
                Value::String(show_message(s(1), data).into_bytes())
            }
            "wp_admin_viewport_meta" => {
                let meta = op
                    .get(1)
                    .and_then(Json::as_str)
                    .unwrap_or("width=device-width,initial-scale=1.0");
                Value::String(wp_admin_viewport_meta(&mut ctx, meta).into_bytes())
            }
            "wp_page_reload_on_back_button_js" => {
                Value::String(wp_page_reload_on_back_button_js().into_bytes())
            }
            "wp_heartbeat_set_suspension" => {
                let settings = json_to_php_array(op.get(1).unwrap_or(&Json::Null));
                Value::Array(wp_heartbeat_set_suspension(&state, settings))
            }
            "_wp_privacy_settings_filter_draft_page_titles" => Value::String(
                wp_privacy_settings_filter_draft_page_titles(&state, s(1), s(2)).into_bytes(),
            ),
            "got_mod_rewrite" => Value::Bool(got_mod_rewrite(&state)),
            "got_url_rewrite" => Value::Bool(got_url_rewrite(&state)),
            "wp_doc_link_parse" => Value::Array(wp_doc_link_parse(s(1))),
            other => return Err(format!("unknown template_misc op: {other}").into()),
        };
        output.push(bo_out(&result));
    }

    if let Some(dir) = tmp_dir {
        let _ = std::fs::remove_dir_all(&dir);
    }

    Ok(Json::Array(output))
}
