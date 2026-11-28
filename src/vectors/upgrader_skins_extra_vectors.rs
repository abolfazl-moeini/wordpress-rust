//! Development-only transport for the remaining 6 Upgrader/Installer Skin classes:
//! Bulk_Upgrader_Skin (12), Bulk_Plugin_Upgrader_Skin (4), Bulk_Theme_Upgrader_Skin (4),
//! File_Upload_Upgrader (2), Plugin_Installer_Skin (5), Theme_Installer_Skin (5).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value as Json;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::kses::{KsesContext, KsesState};
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};

use crate::admin::upgrader_skins_api::{SkinMessage, SkinResult, SkinWpError};
use crate::admin::upgrader_skins_extra_api::{
    BulkPluginUpgraderSkin, BulkThemeUpgraderSkin, BulkUpgraderSkin, FileUploadInput,
    FileUploadUpgrader, InstallerApiInfo, PluginAfterEnv, PluginInstallerSkin, ThemeAfterEnv,
    ThemeInfoInput, ThemeInstallerSkin,
};
use crate::block_objects_vectors::bo_out;

#[derive(Default)]
struct UsxCtx {
    hooks: Hooks<Self>,
    protocols: ProtocolState,
    tables: EntityTables,
    utf8: Option<bool>,
    kses: KsesState<std::convert::Infallible>,
}

impl HookContext for UsxCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl ProtocolContext for UsxCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for UsxCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl Utf8Context for UsxCtx {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for UsxCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl KsesContext for UsxCtx {
    fn kses_state(&mut self) -> &mut KsesState<Self::Error> {
        &mut self.kses
    }
}

fn json_to_php_array(val: &Json) -> PhpArray {
    match Value::from_json(val.clone()) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

fn json_to_string_map(val: &Json) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(obj) = val.as_object() {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                map.insert(k.clone(), s.to_owned());
            }
        }
    }
    map
}

fn json_to_strings(val: Option<&Json>) -> Vec<String> {
    val.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn json_to_wp_error(val: &Json) -> SkinWpError {
    let mut err = SkinWpError::default();
    if let Some(arr) = val.as_array() {
        for item in arr {
            if let Some(t) = item.as_array() {
                let code = t.first().and_then(Json::as_str).unwrap_or("");
                let msg = t.get(1).and_then(Json::as_str).unwrap_or("");
                let data = t.get(2).and_then(Json::as_str).map(str::to_owned);
                err.add(code, msg, data);
            }
        }
    }
    err
}

fn json_to_msg(val: &Json) -> SkinMessage {
    if let Some(s) = val.as_str() {
        SkinMessage::Text(s.to_owned())
    } else if let Some(obj) = val.as_object()
        && let Some(errs) = obj.get("wp_error")
    {
        SkinMessage::Error(json_to_wp_error(errs))
    } else {
        SkinMessage::Array
    }
}

fn json_to_result(val: &Json) -> SkinResult {
    match val {
        Json::Bool(b) => SkinResult::Bool(*b),
        Json::String(s) => SkinResult::String(s.clone()),
        Json::Object(obj) if obj.contains_key("wp_error") => {
            SkinResult::Error(json_to_wp_error(&obj["wp_error"]))
        }
        _ => SkinResult::False,
    }
}

fn json_to_api(val: Option<&Json>) -> Option<InstallerApiInfo> {
    let obj = val?.as_object()?;
    let name = obj.get("name").and_then(Json::as_str)?.to_owned();
    let version = obj
        .get("version")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_owned();
    Some(InstallerApiInfo { name, version })
}

fn add_action_append_filter(ctx: &mut UsxCtx, hook: &str, key: String, html: String) {
    ctx.hooks().add(
        hook,
        "wprs_usx_action_append",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(move |_ctx, args| {
                let mut arr = match args.first() {
                    Some(Value::Array(a)) => a.clone(),
                    _ => PhpArray::new(),
                };
                arr.insert(
                    Key::String(key.as_bytes().to_vec()),
                    Value::String(html.as_bytes().to_vec()),
                );
                Value::Array(arr)
            }),
        },
    );
}

fn add_string_append_filter(ctx: &mut UsxCtx, hook: &str, suffix: String) {
    ctx.hooks().add(
        hook,
        "wprs_usx_string_append",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(move |_ctx, args| {
                let mut s = args
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                s.push_str(&suffix);
                Value::String(s.into_bytes())
            }),
        },
    );
}

pub(crate) fn evaluate(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = UsxCtx::default();
    let mut bulk = BulkUpgraderSkin::construct(&PhpArray::new());
    let mut bulk_plugin = BulkPluginUpgraderSkin::construct(&PhpArray::new());
    let mut bulk_theme = BulkThemeUpgraderSkin::construct(&PhpArray::new());
    let mut plugin_inst = PluginInstallerSkin::construct(&PhpArray::new(), None);
    let mut theme_inst = ThemeInstallerSkin::construct(&PhpArray::new(), None);

    let temp_base: PathBuf = std::env::temp_dir().join(format!("wprs-fuu-{}", std::process::id()));
    let _ = fs::create_dir_all(&temp_base);

    let admin_base = "http://127.0.0.1:8889/wp-admin/";
    let wp_version = "7.1.4";
    let php_version = "8.3.0";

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
            // --- Bulk_Upgrader_Skin ---
            "bulk_construct" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                bulk = BulkUpgraderSkin::construct(&a);
                bulk.update_current = arr.get(2).and_then(Json::as_i64).unwrap_or(1);
                bulk.update_count = arr.get(3).and_then(Json::as_i64).unwrap_or(2);
                bulk.add_strings();
                bulk.base.upgrader_strings.insert(
                    "skin_before_update_header".to_owned(),
                    "Updating Item %1$s (%2$d/%3$d)".to_owned(),
                );
                Value::String(bulk.base.opt_str("url").into_bytes())
            }
            "bulk_header_footer" => {
                let h = bulk.header();
                let f = bulk.footer();
                Value::String(format!("{h}{f}").into_bytes())
            }
            "bulk_bulk_header" => Value::String(bulk.bulk_header(&mut ctx).into_bytes()),
            "bulk_bulk_footer" => Value::String(bulk.bulk_footer(&mut ctx).into_bytes()),
            "bulk_before" => {
                let t = arr.get(1).and_then(Json::as_str).unwrap_or("");
                Value::String(bulk.before(&mut ctx, t).into_bytes())
            }
            "bulk_feedback" => {
                let fb = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let args = json_to_strings(arr.get(2));
                Value::String(bulk.feedback(&mut ctx, fb, &args).into_bytes())
            }
            "bulk_error" => {
                let msg = arr
                    .get(1)
                    .map(json_to_msg)
                    .unwrap_or(SkinMessage::Text(String::new()));
                Value::String(bulk.error(&mut ctx, &msg).into_bytes())
            }
            "bulk_after" => {
                let t = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let r = arr
                    .get(2)
                    .map(json_to_result)
                    .unwrap_or(SkinResult::Bool(true));
                bulk.base.set_result(r);
                Value::String(bulk.after(&mut ctx, t).into_bytes())
            }
            "bulk_reset" => {
                bulk.reset();
                Value::Bool(!bulk.in_loop && bulk.error.is_none())
            }
            "bulk_flush" => {
                bulk.flush_output();
                Value::Null
            }

            // --- Bulk_Plugin_Upgrader_Skin ---
            "bp_init" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let title = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let cur = arr.get(3).and_then(Json::as_i64).unwrap_or(1);
                let cnt = arr.get(4).and_then(Json::as_i64).unwrap_or(1);
                bulk_plugin = BulkPluginUpgraderSkin::construct(&a);
                bulk_plugin.bulk.update_current = cur;
                bulk_plugin.bulk.update_count = cnt;
                bulk_plugin.add_strings();
                bulk_plugin
                    .plugin_info
                    .insert("Title".to_owned(), title.to_owned());
                Value::String(
                    bulk_plugin
                        .bulk
                        .base
                        .upgrader_strings
                        .get("skin_before_update_header")
                        .cloned()
                        .unwrap_or_default()
                        .into_bytes(),
                )
            }
            "bp_before" => Value::String(bulk_plugin.before(&mut ctx, "").into_bytes()),
            "bp_after" => {
                let r = arr
                    .get(1)
                    .map(json_to_result)
                    .unwrap_or(SkinResult::Bool(true));
                bulk_plugin.bulk.base.set_result(r);
                Value::String(bulk_plugin.after(&mut ctx, "").into_bytes())
            }
            "bp_bulk_footer" => {
                let can_act = arr.get(1).and_then(Json::as_bool).unwrap_or(true);
                let with_filter = arr.get(2).and_then(Json::as_bool).unwrap_or(false);
                if with_filter {
                    add_action_append_filter(
                        &mut ctx,
                        "update_bulk_plugins_complete_actions",
                        "extra".to_owned(),
                        "<a href=\"#extra\">Extra</a>".to_owned(),
                    );
                }
                let html = bulk_plugin.bulk_footer(&mut ctx, admin_base, can_act);
                ctx.hooks = Hooks::default();
                Value::String(html.into_bytes())
            }

            // --- Bulk_Theme_Upgrader_Skin ---
            "bt_init" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let tname = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let cur = arr.get(3).and_then(Json::as_i64).unwrap_or(1);
                let cnt = arr.get(4).and_then(Json::as_i64).unwrap_or(1);
                bulk_theme = BulkThemeUpgraderSkin::construct(&a);
                bulk_theme.bulk.update_current = cur;
                bulk_theme.bulk.update_count = cnt;
                bulk_theme.add_strings();
                bulk_theme.theme_name = tname.to_owned();
                Value::String(
                    bulk_theme
                        .bulk
                        .base
                        .upgrader_strings
                        .get("skin_before_update_header")
                        .cloned()
                        .unwrap_or_default()
                        .into_bytes(),
                )
            }
            "bt_before" => Value::String(bulk_theme.before(&mut ctx, "").into_bytes()),
            "bt_after" => {
                let r = arr
                    .get(1)
                    .map(json_to_result)
                    .unwrap_or(SkinResult::Bool(true));
                bulk_theme.bulk.base.set_result(r);
                Value::String(bulk_theme.after(&mut ctx, "").into_bytes())
            }
            "bt_bulk_footer" => {
                let can_sw = arr.get(1).and_then(Json::as_bool).unwrap_or(true);
                let can_edit = arr.get(2).and_then(Json::as_bool).unwrap_or(true);
                let with_filter = arr.get(3).and_then(Json::as_bool).unwrap_or(false);
                if with_filter {
                    add_action_append_filter(
                        &mut ctx,
                        "update_bulk_theme_complete_actions",
                        "extra".to_owned(),
                        "<a href=\"#extra-theme\">Extra Theme</a>".to_owned(),
                    );
                }
                let html = bulk_theme.bulk_footer(&mut ctx, admin_base, can_sw, can_edit);
                ctx.hooks = Hooks::default();
                Value::String(html.into_bytes())
            }

            // --- File_Upload_Upgrader ---
            "fuu_empty" => {
                let inp = FileUploadInput {
                    form: "pluginzip".to_owned(),
                    self_admin_url_base: admin_base.to_owned(),
                    ..FileUploadInput::default()
                };
                match FileUploadUpgrader::construct(&mut ctx, &inp) {
                    Ok(_) => Value::String(b"OK".to_vec()),
                    Err(e) => Value::String(format!("DIE:{e}").into_bytes()),
                }
            }
            "fuu_missing_id" => {
                let inp = FileUploadInput {
                    form: "pluginzip".to_owned(),
                    get_value: Some("99999999".to_owned()),
                    attachment_lookup: None,
                    self_admin_url_base: admin_base.to_owned(),
                    ..FileUploadInput::default()
                };
                match FileUploadUpgrader::construct(&mut ctx, &inp) {
                    Ok(_) => Value::String(b"OK".to_vec()),
                    Err(e) => Value::String(format!("DIE:{e}").into_bytes()),
                }
            }
            "fuu_existing_id" => {
                let title = arr.get(1).and_then(Json::as_str).unwrap_or("pkg.zip");
                let rel_path = arr
                    .get(2)
                    .and_then(Json::as_str)
                    .unwrap_or("wprs-test-pkg.zip");
                let full_path = format!("{}/{rel_path}", temp_base.display());
                let inp = FileUploadInput {
                    form: "pluginzip".to_owned(),
                    get_value: Some("42".to_owned()),
                    attachment_lookup: Some((title.to_owned(), full_path)),
                    self_admin_url_base: admin_base.to_owned(),
                    ..FileUploadInput::default()
                };
                match FileUploadUpgrader::construct(&mut ctx, &inp) {
                    Ok(u) => {
                        let norm_pkg = u
                            .package
                            .replace(&temp_base.display().to_string(), "<UPLOADS>");
                        let mut deleted = false;
                        let cleaned = u.cleanup(|_| deleted = true);
                        Value::String(
                            format!("OK|{}|{norm_pkg}|{}|{}", u.filename, cleaned, deleted)
                                .into_bytes(),
                        )
                    }
                    Err(e) => Value::String(format!("DIE:{e}").into_bytes()),
                }
            }
            "fuu_backcompat_missing" => {
                let raw = arr
                    .get(1)
                    .and_then(Json::as_str)
                    .unwrap_or("does-not-exist.zip");
                let inp = FileUploadInput {
                    form: "pluginzip".to_owned(),
                    get_value: Some(raw.to_owned()),
                    uploads_basedir: Ok(temp_base.display().to_string()),
                    self_admin_url_base: admin_base.to_owned(),
                    ..FileUploadInput::default()
                };
                match FileUploadUpgrader::construct(&mut ctx, &inp) {
                    Ok(_) => Value::String(b"OK".to_vec()),
                    Err(e) => Value::String(format!("DIE:{e}").into_bytes()),
                }
            }
            "fuu_backcompat_file" => {
                let raw = arr
                    .get(1)
                    .and_then(Json::as_str)
                    .unwrap_or("sample upload.zip");
                let sanitized_name = arr
                    .get(2)
                    .and_then(Json::as_str)
                    .unwrap_or("sample-upload.zip");
                let target = temp_base.join(sanitized_name);
                let _ = fs::write(&target, b"zip-placeholder");
                let inp = FileUploadInput {
                    form: "pluginzip".to_owned(),
                    get_value: Some(raw.to_owned()),
                    uploads_basedir: Ok(temp_base.display().to_string()),
                    self_admin_url_base: admin_base.to_owned(),
                    ..FileUploadInput::default()
                };
                match FileUploadUpgrader::construct(&mut ctx, &inp) {
                    Ok(u) => {
                        let norm_pkg = u
                            .package
                            .replace(&temp_base.display().to_string(), "<UPLOADS>");
                        let cleaned = u.cleanup(|_| {});
                        let exists_after = target.exists();
                        let _ = fs::remove_file(&target);
                        Value::String(
                            format!(
                                "OK|{}|{}|{norm_pkg}|{cleaned}|{exists_after}",
                                u.id, u.filename
                            )
                            .into_bytes(),
                        )
                    }
                    Err(e) => {
                        let _ = fs::remove_file(&target);
                        Value::String(format!("DIE:{e}").into_bytes())
                    }
                }
            }
            "fuu_upload_error" => {
                let err_msg = arr
                    .get(1)
                    .and_then(Json::as_str)
                    .unwrap_or("Specified file failed upload test.");
                let inp = FileUploadInput {
                    form: "pluginzip".to_owned(),
                    has_files: true,
                    files_name: Some("bad.zip".to_owned()),
                    upload_error: Some(err_msg.to_owned()),
                    self_admin_url_base: admin_base.to_owned(),
                    ..FileUploadInput::default()
                };
                match FileUploadUpgrader::construct(&mut ctx, &inp) {
                    Ok(_) => Value::String(b"OK".to_vec()),
                    Err(e) => Value::String(format!("DIE:{e}").into_bytes()),
                }
            }

            // --- Plugin_Installer_Skin ---
            "pi_construct" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let api = json_to_api(arr.get(2));
                plugin_inst = PluginInstallerSkin::construct(&a, api);
                plugin_inst.base.upgrader_strings.insert(
                    "process_success_specific".to_owned(),
                    "Successfully installed the plugin <strong>%1$s %2$s</strong>.".to_owned(),
                );
                Value::String(
                    format!(
                        "{}|{}|{}",
                        plugin_inst.install_type, plugin_inst.url, plugin_inst.overwrite
                    )
                    .into_bytes(),
                )
            }
            "pi_before" => {
                plugin_inst.before();
                Value::String(
                    plugin_inst
                        .base
                        .upgrader_strings
                        .get("process_success")
                        .cloned()
                        .unwrap_or_default()
                        .into_bytes(),
                )
            }
            "pi_hide" => {
                let err = arr.get(1).map(json_to_wp_error).unwrap_or_default();
                Value::Bool(plugin_inst.hide_process_failed(&err))
            }
            "pi_after" => {
                let res_val = arr
                    .get(1)
                    .map(json_to_result)
                    .unwrap_or(SkinResult::Bool(true));
                let plugin_file = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let from = arr.get(3).and_then(Json::as_str).unwrap_or("plugins");
                let with_filter = arr.get(4).and_then(Json::as_bool).unwrap_or(false);
                plugin_inst.base.set_result(res_val);
                if with_filter {
                    add_action_append_filter(
                        &mut ctx,
                        "install_plugin_complete_actions",
                        "extra".to_owned(),
                        "<a href=\"#pi\">Extra PI</a>".to_owned(),
                    );
                }
                let env = PluginAfterEnv {
                    plugin_file: plugin_file.to_owned(),
                    from: from.to_owned(),
                    is_multisite: false,
                    can_manage_network_plugins: false,
                    can_activate_plugin: true,
                    is_plugin_active: false,
                    admin_url_base: admin_base.to_owned(),
                    self_admin_url_base: admin_base.to_owned(),
                    nonce_token: "NONCE".to_owned(),
                    wp_plugin_dir: "/wp-plugins".to_owned(),
                    all_plugins: Vec::new(),
                    new_plugin_data: BTreeMap::new(),
                    php_version: php_version.to_owned(),
                    wp_version: wp_version.to_owned(),
                };
                let html = plugin_inst.after(&mut ctx, &env);
                ctx.hooks = Hooks::default();
                Value::String(html.into_bytes())
            }
            "pi_overwrite" => {
                let folder = arr.get(1).and_then(Json::as_str).unwrap_or("demo/");
                let current = arr.get(2).map(json_to_string_map).unwrap_or_default();
                let uploaded = arr.get(3).map(json_to_string_map).unwrap_or_default();
                let with_filters = arr.get(4).and_then(Json::as_bool).unwrap_or(false);
                let mut err = SkinWpError::default();
                err.add(
                    "folder_exists",
                    "Destination folder already exists.",
                    Some(format!("/wp-plugins/{folder}")),
                );
                plugin_inst.base.set_result(SkinResult::Error(err));
                if with_filters {
                    add_string_append_filter(
                        &mut ctx,
                        "install_plugin_overwrite_comparison",
                        "<!-- cmp -->".to_owned(),
                    );
                    add_action_append_filter(
                        &mut ctx,
                        "install_plugin_overwrite_actions",
                        "extra".to_owned(),
                        "<a href=\"#ow\">Extra OW</a>".to_owned(),
                    );
                }
                let env = PluginAfterEnv {
                    plugin_file: format!("{folder}demo.php"),
                    from: "plugins".to_owned(),
                    is_multisite: false,
                    can_manage_network_plugins: false,
                    can_activate_plugin: true,
                    is_plugin_active: false,
                    admin_url_base: admin_base.to_owned(),
                    self_admin_url_base: admin_base.to_owned(),
                    nonce_token: "NONCE".to_owned(),
                    wp_plugin_dir: "/wp-plugins".to_owned(),
                    all_plugins: vec![(format!("{folder}demo.php"), current)],
                    new_plugin_data: uploaded,
                    php_version: php_version.to_owned(),
                    wp_version: wp_version.to_owned(),
                };
                let html = plugin_inst.after(&mut ctx, &env);
                ctx.hooks = Hooks::default();
                Value::String(html.into_bytes())
            }

            // --- Theme_Installer_Skin ---
            "ti_construct" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let api = json_to_api(arr.get(2));
                theme_inst = ThemeInstallerSkin::construct(&a, api);
                theme_inst.base.upgrader_strings.insert(
                    "process_success_specific".to_owned(),
                    "Successfully installed the theme <strong>%1$s %2$s</strong>.".to_owned(),
                );
                theme_inst.base.upgrader_strings.insert(
                    "current_theme_has_errors".to_owned(),
                    "The installed theme has the following error: %s.".to_owned(),
                );
                Value::String(
                    format!(
                        "{}|{}|{}",
                        theme_inst.install_type, theme_inst.url, theme_inst.overwrite
                    )
                    .into_bytes(),
                )
            }
            "ti_before" => {
                theme_inst.before();
                Value::String(
                    theme_inst
                        .base
                        .upgrader_strings
                        .get("process_success")
                        .cloned()
                        .unwrap_or_default()
                        .into_bytes(),
                )
            }
            "ti_hide" => {
                let err = arr.get(1).map(json_to_wp_error).unwrap_or_default();
                Value::Bool(theme_inst.hide_process_failed(&err))
            }
            "ti_after" => {
                let res_val = arr
                    .get(1)
                    .map(json_to_result)
                    .unwrap_or(SkinResult::Bool(true));
                let dest = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let tname = arr.get(3).and_then(Json::as_str);
                let tpl = arr.get(4).and_then(Json::as_str).unwrap_or("");
                let is_block = arr.get(5).and_then(Json::as_bool).unwrap_or(false);
                let active_tpl = arr
                    .get(6)
                    .and_then(Json::as_str)
                    .unwrap_or("twentytwentyfive");
                let with_filter = arr.get(7).and_then(Json::as_bool).unwrap_or(false);
                theme_inst.base.set_result(res_val);
                if with_filter {
                    add_action_append_filter(
                        &mut ctx,
                        "install_theme_complete_actions",
                        "extra".to_owned(),
                        "<a href=\"#ti\">Extra TI</a>".to_owned(),
                    );
                }
                let theme_info = tname.map(|n| {
                    let mut headers = BTreeMap::new();
                    headers.insert("Name".to_owned(), n.to_owned());
                    ThemeInfoInput {
                        stylesheet_dir: format!("/wp-themes/{dest}"),
                        template: tpl.to_owned(),
                        is_block_theme: is_block,
                        headers,
                        error_message: None,
                    }
                });
                let env = ThemeAfterEnv {
                    destination_name: dest.to_owned(),
                    theme_info,
                    active_template: active_tpl.to_owned(),
                    is_network_admin: false,
                    can_edit_theme_options: true,
                    can_customize: true,
                    can_switch_themes: true,
                    can_manage_network_themes: false,
                    admin_url_base: admin_base.to_owned(),
                    self_admin_url_base: admin_base.to_owned(),
                    nonce_token: "NONCE".to_owned(),
                    all_themes: Vec::new(),
                    new_theme_data: BTreeMap::new(),
                    php_version: php_version.to_owned(),
                    wp_version: wp_version.to_owned(),
                };
                let html = theme_inst.after(&mut ctx, &env);
                ctx.hooks = Hooks::default();
                Value::String(html.into_bytes())
            }
            "ti_overwrite" => {
                let slug = arr
                    .get(1)
                    .and_then(Json::as_str)
                    .unwrap_or("twentytwentyfive");
                let current_headers = arr.get(2).map(json_to_string_map).unwrap_or_default();
                let uploaded = arr.get(3).map(json_to_string_map).unwrap_or_default();
                let with_filters = arr.get(4).and_then(Json::as_bool).unwrap_or(false);
                let mut err = SkinWpError::default();
                err.add(
                    "folder_exists",
                    "Destination folder already exists.",
                    Some(format!("/wp-themes/{slug}/")),
                );
                theme_inst.base.set_result(SkinResult::Error(err));
                if with_filters {
                    add_string_append_filter(
                        &mut ctx,
                        "install_theme_overwrite_comparison",
                        "<!-- tcmp -->".to_owned(),
                    );
                    add_action_append_filter(
                        &mut ctx,
                        "install_theme_overwrite_actions",
                        "extra".to_owned(),
                        "<a href=\"#tow\">Extra TOW</a>".to_owned(),
                    );
                }
                let cur_theme = ThemeInfoInput {
                    stylesheet_dir: format!("/wp-themes/{slug}"),
                    template: slug.to_owned(),
                    is_block_theme: true,
                    headers: current_headers,
                    error_message: None,
                };
                let env = ThemeAfterEnv {
                    destination_name: slug.to_owned(),
                    theme_info: Some(cur_theme.clone()),
                    active_template: slug.to_owned(),
                    is_network_admin: false,
                    can_edit_theme_options: true,
                    can_customize: true,
                    can_switch_themes: true,
                    can_manage_network_themes: false,
                    admin_url_base: admin_base.to_owned(),
                    self_admin_url_base: admin_base.to_owned(),
                    nonce_token: "NONCE".to_owned(),
                    all_themes: vec![(slug.to_owned(), cur_theme)],
                    new_theme_data: uploaded,
                    php_version: php_version.to_owned(),
                    wp_version: wp_version.to_owned(),
                };
                let html = theme_inst.after(&mut ctx, &env);
                ctx.hooks = Hooks::default();
                Value::String(html.into_bytes())
            }
            other => return Err(format!("unknown upgrader_skins_extra op: {other}").into()),
        };
        out.push(bo_out(&val));
    }

    let _ = fs::remove_dir_all(&temp_base);
    Ok(Json::Array(out))
}
