//! Development-only transport for wp-admin/includes/plugin.php differential cases.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value as Json;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::kses::{KsesContext, KsesState};
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::texturize::{CORE_SHORTCODES, TexturizeContext, TexturizeState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};

use crate::admin::plugin_api::{
    AdminPluginState, add_allowed_options, add_comments_page, add_dashboard_page, add_links_page,
    add_management_page, add_media_page, add_menu_page, add_options_page, add_pages_page,
    add_plugins_page, add_posts_page, add_submenu_page, add_theme_page, add_users_page,
    get_admin_page_parent, get_admin_page_title, get_dropins_list, get_plugin_data,
    get_plugin_data_markup_translate, get_plugin_page_hook, get_plugin_page_hookname,
    is_network_only_plugin, is_plugin_active, is_plugin_active_for_network, is_plugin_inactive,
    is_plugin_paused, menu_page_url, option_update_filter, php_push, remove_allowed_options,
    remove_menu_page, remove_submenu_page, sort_uname_callback, user_can_access_admin_page,
    wp_get_plugin_error,
};
use crate::block_objects_vectors::bo_out;

#[derive(Default)]
struct PluginVecCtx {
    hooks: Hooks<Self>,
    texturize: TexturizeState,
    protocols: ProtocolState,
    tables: EntityTables,
    utf8: Option<bool>,
    kses: KsesState<std::convert::Infallible>,
}

impl HookContext for PluginVecCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl TexturizeContext for PluginVecCtx {
    fn texturize_state(&mut self) -> &mut TexturizeState {
        &mut self.texturize
    }
    fn shortcode_tags(&self) -> Vec<Vec<u8>> {
        CORE_SHORTCODES
            .iter()
            .map(|s| s.as_bytes().to_vec())
            .collect()
    }
}

impl ProtocolContext for PluginVecCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for PluginVecCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl Utf8Context for PluginVecCtx {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for PluginVecCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl KsesContext for PluginVecCtx {
    fn kses_state(&mut self) -> &mut KsesState<Self::Error> {
        &mut self.kses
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
    let mut ctx = PluginVecCtx::default();
    let mut state = AdminPluginState::default();

    let tmp_dir: Option<PathBuf> = if let Some(files) = input.get("files").and_then(Json::as_object)
    {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("wprs-plugin-api-rust-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        for (rel, content) in files {
            let full = dir.join(rel);
            if let Some(parent) = full.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&full, content.as_str().unwrap_or_default().as_bytes())?;
        }
        state.plugin_dir = dir.to_string_lossy().as_bytes().to_vec();
        Some(dir)
    } else {
        state.plugin_dir = b"/wp-content/plugins".to_vec();
        None
    };
    state.mu_plugin_dir = b"/wp-content/mu-plugins".to_vec();
    state.admin_url_base = input
        .get("admin_url")
        .and_then(Json::as_str)
        .unwrap_or("http://127.0.0.1:8889/wp-admin/")
        .to_owned();

    if let Some(caps) = input.get("caps").and_then(Json::as_array) {
        for c in caps {
            if let Some(s) = c.as_str() {
                state.user_caps.insert(s.to_owned());
            }
        }
    }
    if let Some(active) = input.get("active_plugins").and_then(Json::as_array) {
        for p in active {
            if let Some(s) = p.as_str() {
                state.active_plugins.push(s.to_owned());
            }
        }
    }
    if let Some(paused) = input.get("paused_plugins")
        && !paused.is_null()
    {
        state.paused_plugins = Some(json_to_php_array(paused));
    }
    if let Some(real_parent) = input.get("wp_real_parent_file") {
        state.wp_real_parent_file = json_to_php_array(real_parent);
    }
    if let Some(hooks) = input.get("admin_page_hooks") {
        state.admin_page_hooks = json_to_php_array(hooks);
    }

    let operations = input["ops"].as_array().ok_or("missing plugin_api ops")?;
    let mut output = Vec::with_capacity(operations.len());

    for op in operations {
        let name = op[0].as_str().ok_or("missing op name")?;
        let s = |idx: usize| -> &str { op.get(idx).and_then(Json::as_str).unwrap_or("") };
        let opt_val = |idx: usize| -> Option<Value> {
            op.get(idx).and_then(|v| {
                if v.is_null() {
                    None
                } else {
                    Some(Value::from_json(v.clone()))
                }
            })
        };

        let result: Value = match name {
            "set_ctx" => {
                if let Some(obj) = op.get(1).and_then(Json::as_object) {
                    if let Some(v) = obj.get("pagenow").and_then(Json::as_str) {
                        state.pagenow = v.to_owned();
                    }
                    if let Some(v) = obj.get("typenow").and_then(Json::as_str) {
                        state.typenow = v.to_owned();
                    }
                    if let Some(v) = obj.get("plugin_page") {
                        state.plugin_page = v.as_str().map(ToOwned::to_owned);
                    }
                    if let Some(v) = obj.get("parent_file").and_then(Json::as_str) {
                        state.parent_file = v.to_owned();
                    }
                    if let Some(v) = obj.get("title").and_then(Json::as_str) {
                        state.title = v.to_owned();
                    }
                    if let Some(v) = obj.get("get_page") {
                        state.get_page = v.as_str().map(ToOwned::to_owned);
                    }
                    if let Some(v) = obj.get("caps").and_then(Json::as_array) {
                        state.user_caps.clear();
                        for c in v {
                            if let Some(cs) = c.as_str() {
                                state.user_caps.insert(cs.to_owned());
                            }
                        }
                    }
                    if let Some(v) = obj.get("wp_menu_nopriv") {
                        state.wp_menu_nopriv = json_to_php_array(v);
                    }
                    if let Some(v) = obj.get("wp_submenu_nopriv") {
                        state.wp_submenu_nopriv = json_to_php_array(v);
                    }
                    if let Some(v) = obj.get("new_allowed_options") {
                        state.new_allowed_options = if v.is_null() {
                            None
                        } else {
                            Some(json_to_php_array(v))
                        };
                    }
                }
                Value::Null
            }
            "add_menu_page" => {
                let pos = opt_val(7);
                let hook = add_menu_page(
                    &mut ctx,
                    &mut state,
                    s(1),
                    s(2),
                    s(3),
                    s(4),
                    s(5),
                    s(6),
                    pos.as_ref(),
                );
                Value::String(hook.into_bytes())
            }
            "add_submenu_page" => {
                let pos = opt_val(7);
                add_submenu_page(&mut state, s(1), s(2), s(3), s(4), s(5), s(6), pos.as_ref())
            }
            "add_management_page" => {
                let pos = opt_val(6);
                add_management_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_options_page" => {
                let pos = opt_val(6);
                add_options_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_theme_page" => {
                let pos = opt_val(6);
                add_theme_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_plugins_page" => {
                let pos = opt_val(6);
                add_plugins_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_users_page" => {
                let pos = opt_val(6);
                add_users_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_dashboard_page" => {
                let pos = opt_val(6);
                add_dashboard_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_posts_page" => {
                let pos = opt_val(6);
                add_posts_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_media_page" => {
                let pos = opt_val(6);
                add_media_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_links_page" => {
                let pos = opt_val(6);
                add_links_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_pages_page" => {
                let pos = opt_val(6);
                add_pages_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "add_comments_page" => {
                let pos = opt_val(6);
                add_comments_page(&mut state, s(1), s(2), s(3), s(4), s(5), pos.as_ref())
            }
            "remove_menu_page" => remove_menu_page(&mut state, s(1)),
            "remove_submenu_page" => remove_submenu_page(&mut state, s(1), s(2)),
            "menu_page_url" => {
                let display = op.get(2).and_then(Json::as_bool).unwrap_or(true);
                let (url, out) = menu_page_url(&mut ctx, &state, s(1), display);
                let mut pair = PhpArray::new();
                php_push(&mut pair, Value::String(url.into_bytes()));
                php_push(&mut pair, Value::String(out.into_bytes()));
                Value::Array(pair)
            }
            "get_admin_page_parent" => {
                let res = get_admin_page_parent(&mut state, s(1));
                let mut pair = PhpArray::new();
                php_push(&mut pair, Value::String(res.into_bytes()));
                php_push(
                    &mut pair,
                    Value::String(state.parent_file.as_bytes().to_vec()),
                );
                Value::Array(pair)
            }
            "get_admin_page_title" => {
                let res = get_admin_page_title(&mut state);
                Value::String(res.into_bytes())
            }
            "get_plugin_page_hook" => match get_plugin_page_hook(&mut state, s(1), s(2)) {
                Some(h) => Value::String(h.into_bytes()),
                None => Value::Null,
            },
            "get_plugin_page_hookname" => {
                let h = get_plugin_page_hookname(&mut state, s(1), s(2));
                Value::String(h.into_bytes())
            }
            "user_can_access_admin_page" => Value::Bool(user_can_access_admin_page(&mut state)),
            "dump_menu" => {
                let mut snap = PhpArray::new();
                snap.insert(
                    Key::from_bytes(b"menu".to_vec()),
                    Value::Array(state.menu.clone()),
                );
                snap.insert(
                    Key::from_bytes(b"submenu".to_vec()),
                    Value::Array(state.submenu.clone()),
                );
                snap.insert(
                    Key::from_bytes(b"admin_page_hooks".to_vec()),
                    Value::Array(state.admin_page_hooks.clone()),
                );
                snap.insert(
                    Key::from_bytes(b"registered_pages".to_vec()),
                    Value::Array(state.registered_pages.clone()),
                );
                snap.insert(
                    Key::from_bytes(b"parent_pages".to_vec()),
                    Value::Array(state.parent_pages.clone()),
                );
                Value::Array(snap)
            }
            "add_allowed_options" => {
                let new_opts = json_to_php_array(op.get(1).unwrap_or(&Json::Null));
                let explicit = op.get(2).and_then(|v| {
                    if v.is_null() || v.as_str() == Some("") {
                        None
                    } else {
                        Some(json_to_php_array(v))
                    }
                });
                Value::Array(add_allowed_options(&mut state, &new_opts, explicit))
            }
            "remove_allowed_options" => {
                let del_opts = json_to_php_array(op.get(1).unwrap_or(&Json::Null));
                let explicit = op.get(2).and_then(|v| {
                    if v.is_null() || v.as_str() == Some("") {
                        None
                    } else {
                        Some(json_to_php_array(v))
                    }
                });
                Value::Array(remove_allowed_options(&mut state, &del_opts, explicit))
            }
            "option_update_filter" => {
                let opts = json_to_php_array(op.get(1).unwrap_or(&Json::Null));
                Value::Array(option_update_filter(&mut state, opts))
            }
            "dump_allowed_options" => Value::Array(state.allowed_options.clone()),
            "_get_dropins" => Value::Array(get_dropins_list(state.is_multisite)),
            "_sort_uname_callback" => {
                let a = json_to_php_array(op.get(1).unwrap_or(&Json::Null));
                let b = json_to_php_array(op.get(2).unwrap_or(&Json::Null));
                Value::Int(sort_uname_callback(&a, &b))
            }
            "is_plugin_active_for_network" => {
                Value::Bool(is_plugin_active_for_network(&state, s(1)))
            }
            "is_plugin_active" => Value::Bool(is_plugin_active(&state, s(1))),
            "is_plugin_inactive" => Value::Bool(is_plugin_inactive(&state, s(1))),
            "is_plugin_paused" => Value::Bool(is_plugin_paused(&state, s(1))),
            "wp_get_plugin_error" => wp_get_plugin_error(&state, s(1)),
            "_get_plugin_data_markup_translate" => {
                let data = json_to_php_array(op.get(2).unwrap_or(&Json::Null));
                let markup = op.get(3).and_then(Json::as_bool).unwrap_or(true);
                let translate = op.get(4).and_then(Json::as_bool).unwrap_or(false);
                Value::Array(get_plugin_data_markup_translate(
                    &mut ctx,
                    &state,
                    s(1),
                    data,
                    markup,
                    translate,
                ))
            }
            "get_plugin_data" => {
                let rel = s(1);
                let full = match tmp_dir.as_ref() {
                    Some(dir) => dir.join(rel).to_string_lossy().into_owned(),
                    None => rel.to_owned(),
                };
                let markup = op.get(2).and_then(Json::as_bool).unwrap_or(true);
                let translate = op.get(3).and_then(Json::as_bool).unwrap_or(false);
                Value::Array(get_plugin_data(&mut ctx, &state, &full, markup, translate))
            }
            "is_network_only_plugin" => Value::Bool(is_network_only_plugin(&mut ctx, &state, s(1))),
            other => return Err(format!("unknown plugin_api op: {other}").into()),
        };
        output.push(bo_out(&result));
    }

    if let Some(dir) = tmp_dir {
        let _ = std::fs::remove_dir_all(&dir);
    }

    Ok(Json::Array(output))
}
