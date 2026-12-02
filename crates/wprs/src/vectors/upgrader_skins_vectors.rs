//! Development-only transport for 6 Upgrader Skin classes (34 methods):
//! WP_Upgrader_Skin (15), Automatic_Upgrader_Skin (5), WP_Ajax_Upgrader_Skin (5),
//! Plugin_Upgrader_Skin (2), Theme_Upgrader_Skin (2), Language_Pack_Upgrader_Skin (5).

use std::collections::BTreeMap;

use serde_json::Value as Json;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{HookContext, Hooks};
use wprs_php::{PhpArray, Value};

use crate::admin::plugin_api::php_push;
use crate::admin::upgrader_skins_api::{
    AutomaticUpgraderSkin, LanguagePackUpgraderSkin, PluginUpgraderSkin, SkinMessage, SkinResult,
    SkinWpError, ThemeUpgraderSkin, WpAjaxUpgraderSkin, WpUpgraderSkin,
};
use crate::block_objects_vectors::bo_out;

#[derive(Default)]
struct UsCtx {
    hooks: Hooks<Self>,
    protocols: ProtocolState,
    tables: EntityTables,
    utf8: Option<bool>,
}

impl HookContext for UsCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl ProtocolContext for UsCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for UsCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl Utf8Context for UsCtx {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for UsCtx {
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

pub(crate) fn evaluate(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = UsCtx::default();
    let mut skin = WpUpgraderSkin::construct(&PhpArray::new());
    let mut auto_skin = AutomaticUpgraderSkin::default();
    let mut ajax_skin = WpAjaxUpgraderSkin::construct(&PhpArray::new());
    let mut plugin_skin = PluginUpgraderSkin::construct(&PhpArray::new(), false, false);
    let mut theme_skin = ThemeUpgraderSkin::construct(&PhpArray::new());
    let mut lp_skin = LanguagePackUpgraderSkin::construct(&PhpArray::new());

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
            "skin_construct" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                skin = WpUpgraderSkin::construct(&a);
                Value::String(skin.opt_str("title").into_bytes())
            }
            "skin_set_upgrader" => {
                let strings = arr.get(1).map(json_to_string_map).unwrap_or_default();
                skin.set_upgrader(strings);
                Value::Null
            }
            "skin_add_strings" => {
                skin.add_strings();
                Value::Null
            }
            "skin_set_result" => {
                let r = arr.get(1).map(json_to_result).unwrap_or(SkinResult::False);
                skin.set_result(r);
                Value::Null
            }
            "skin_req_fs" => {
                let ok = arr.get(1).and_then(Json::as_bool).unwrap_or(true);
                Value::Bool(skin.request_filesystem_credentials(ok))
            }
            "skin_header" => Value::String(skin.header().into_bytes()),
            "skin_footer" => Value::String(skin.footer().into_bytes()),
            "skin_feedback" => {
                let fb = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let args = json_to_strings(arr.get(2));
                Value::String(skin.feedback(&mut ctx, fb, &args).into_bytes())
            }
            "skin_error" => {
                let msg = arr
                    .get(1)
                    .map(json_to_msg)
                    .unwrap_or(SkinMessage::Text(String::new()));
                Value::String(skin.error(&mut ctx, &msg).into_bytes())
            }
            "skin_before" => Value::String(skin.before().into_bytes()),
            "skin_after" => Value::String(skin.after().into_bytes()),
            "skin_bulk_header" => Value::String(skin.bulk_header().into_bytes()),
            "skin_bulk_footer" => Value::String(skin.bulk_footer().into_bytes()),
            "skin_decrement" => {
                let t = arr.get(1).and_then(Json::as_str).unwrap_or("plugin");
                Value::String(skin.decrement_update_count(t, false).into_bytes())
            }
            "skin_hide_process_failed" => {
                let err = arr.get(1).map(json_to_wp_error).unwrap_or_default();
                Value::Bool(skin.hide_process_failed(&err))
            }
            "auto_reset" => {
                let strings = arr.get(1).map(json_to_string_map).unwrap_or_default();
                auto_skin = AutomaticUpgraderSkin::default();
                auto_skin.base.set_upgrader(strings);
                Value::Null
            }
            "auto_req_fs" => {
                let c = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let ok = arr.get(2).and_then(Json::as_bool).unwrap_or(true);
                Value::Bool(auto_skin.request_filesystem_credentials(c, ok))
            }
            "auto_feedback" => {
                let msg = arr
                    .get(1)
                    .map(json_to_msg)
                    .unwrap_or(SkinMessage::Text(String::new()));
                let args = json_to_strings(arr.get(2));
                auto_skin.feedback(&msg, &args);
                Value::Null
            }
            "auto_header_footer" => {
                let body = arr.get(1).and_then(Json::as_str).unwrap_or("");
                auto_skin.header();
                auto_skin.footer(body);
                Value::Null
            }
            "auto_get_messages" => Value::Array(auto_skin.get_upgrade_messages()),
            "ajax_construct" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let strings = arr.get(2).map(json_to_string_map).unwrap_or_default();
                ajax_skin = WpAjaxUpgraderSkin::construct(&a);
                ajax_skin.auto.base.set_upgrader(strings);
                Value::Null
            }
            "ajax_error" => {
                let msg = arr
                    .get(1)
                    .map(json_to_msg)
                    .unwrap_or(SkinMessage::Text(String::new()));
                let args = json_to_strings(arr.get(2));
                ajax_skin.error(&msg, &args);
                Value::Null
            }
            "ajax_feedback" => {
                let msg = arr
                    .get(1)
                    .map(json_to_msg)
                    .unwrap_or(SkinMessage::Text(String::new()));
                let args = json_to_strings(arr.get(2));
                ajax_skin.feedback(&msg, &args);
                Value::Null
            }
            "ajax_get_error_codes" => {
                let mut res = PhpArray::new();
                for c in ajax_skin.get_errors().get_error_codes() {
                    php_push(&mut res, Value::String(c.into_bytes()));
                }
                Value::Array(res)
            }
            "ajax_get_error_messages" => {
                Value::String(ajax_skin.get_error_messages(&mut ctx).into_bytes())
            }
            "plugin_skin_construct" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let act = arr.get(2).and_then(Json::as_bool).unwrap_or(false);
                let net = arr.get(3).and_then(Json::as_bool).unwrap_or(false);
                plugin_skin = PluginUpgraderSkin::construct(&a, act, net);
                Value::String(plugin_skin.base.opt_str("title").into_bytes())
            }
            "plugin_skin_after" => {
                let res_val = arr
                    .get(1)
                    .map(json_to_result)
                    .unwrap_or(SkinResult::Bool(true));
                let pinfo = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let can_act = arr.get(3).and_then(Json::as_bool).unwrap_or(true);
                plugin_skin.base.set_result(res_val);
                Value::String(
                    plugin_skin
                        .after(
                            &mut ctx,
                            pinfo,
                            "http://127.0.0.1:8889/wp-admin/",
                            can_act,
                            "NONCE",
                        )
                        .into_bytes(),
                )
            }
            "theme_skin_construct" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                theme_skin = ThemeUpgraderSkin::construct(&a);
                Value::String(theme_skin.base.opt_str("title").into_bytes())
            }
            "theme_skin_after" => {
                let res_val = arr
                    .get(1)
                    .map(json_to_result)
                    .unwrap_or(SkinResult::Bool(true));
                let tname = arr.get(2).and_then(Json::as_str);
                let ss = arr.get(3).and_then(Json::as_str).unwrap_or("");
                let tmpl = arr.get(4).and_then(Json::as_str).unwrap_or("");
                let active_ss = arr.get(5).and_then(Json::as_str).unwrap_or("");
                let can_sw = arr.get(6).and_then(Json::as_bool).unwrap_or(true);
                let can_cust = arr.get(7).and_then(Json::as_bool).unwrap_or(true);
                theme_skin.base.set_result(res_val);
                Value::String(
                    theme_skin
                        .after(
                            &mut ctx,
                            tname,
                            ss,
                            tmpl,
                            active_ss,
                            "http://127.0.0.1:8889/wp-admin/",
                            can_sw,
                            can_cust,
                            false,
                            "NONCE",
                        )
                        .into_bytes(),
                )
            }
            "lp_skin_construct" => {
                let a = arr.get(1).map(json_to_php_array).unwrap_or_default();
                lp_skin = LanguagePackUpgraderSkin::construct(&a);
                Value::Bool(lp_skin.display_footer_actions)
            }
            "lp_skin_before" => {
                let n = arr.get(1).and_then(Json::as_str).unwrap_or("");
                let lang = arr.get(2).and_then(Json::as_str).unwrap_or("");
                Value::String(lp_skin.before(n, lang).into_bytes())
            }
            "lp_skin_error" => {
                let msg = arr
                    .get(1)
                    .map(json_to_msg)
                    .unwrap_or(SkinMessage::Text(String::new()));
                Value::String(lp_skin.error(&mut ctx, &msg).into_bytes())
            }
            "lp_skin_after" => Value::String(lp_skin.after().into_bytes()),
            "lp_skin_bulk_footer" => {
                let res_val = arr
                    .get(1)
                    .map(json_to_result)
                    .unwrap_or(SkinResult::Bool(true));
                lp_skin.base.set_result(res_val);
                Value::String(
                    lp_skin
                        .bulk_footer(&mut ctx, "http://127.0.0.1:8889/wp-admin/")
                        .into_bytes(),
                )
            }
            other => return Err(format!("unknown upgrader_skins op: {other}").into()),
        };
        out.push(bo_out(&val));
    }

    Ok(Json::Array(out))
}
