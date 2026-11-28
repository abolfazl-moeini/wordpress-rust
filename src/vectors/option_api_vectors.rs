//! Differential vector replay for wp-includes/option.php functions ported in `wprs_options`.

use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::{collections::HashMap, sync::Arc};
use wprs_cache::ObjectCache;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_options::{
    Flags, OptionError, OptionsContext, OptionsWriteContext, Rows,
    settings::{SettingsContext, SettingsRegistry},
    user_settings::{SetCookieCall, UserSettingsContext},
};
use wprs_php::{Key, PhpArray, Value, encode_stored};

fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn hex_str(v: &Json) -> Result<String, String> {
    let s = v.as_str().ok_or("expected hex string")?;
    let bytes = decode_hex(s)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn value_in(v: &Json) -> Result<Value, String> {
    match v {
        Json::Null => Ok(Value::Null),
        Json::Bool(b) => Ok(Value::Bool(*b)),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Value::Int(i))
            } else if let Some(f) = n.as_f64() {
                Ok(Value::Float(f))
            } else {
                Err("invalid number".into())
            }
        }
        Json::String(s) => Ok(Value::String(s.as_bytes().to_vec())),
        Json::Object(map) => {
            if let Some(h) = map.get("hex").and_then(Json::as_str) {
                return Ok(Value::String(decode_hex(h)?));
            }
            if let Some(entries) = map.get("array").and_then(Json::as_array) {
                let mut arr = PhpArray::new();
                for pair in entries {
                    let pair = pair.as_array().ok_or("array entry must be pair")?;
                    let k = match value_in(&pair[0])? {
                        Value::Int(i) => Key::Int(i),
                        Value::String(b) => Key::from_bytes(b),
                        _ => return Err("invalid array key".into()),
                    };
                    let val = value_in(&pair[1])?;
                    arr.insert(k, val);
                }
                return Ok(Value::Array(arr));
            }
            Err("unknown object transport".into())
        }
        Json::Array(_) => Err("unexpected raw json array".into()),
    }
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[derive(Default)]
struct OptCtx {
    hooks: Hooks<Self>,
    cache: ObjectCache,
    settings: SettingsRegistry,
    flags: Flags,
    rows: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)>,
    utf8: Option<bool>,
    protocols: wprs_formatting::protocols::ProtocolState,
    kses: wprs_formatting::kses::KsesState<OptionError>,
    entities: wprs_formatting::entities::EntityTables,
    calls: Vec<Json>,
}

impl HookContext for OptCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl SettingsContext for OptCtx {
    fn settings(&mut self) -> &mut SettingsRegistry {
        &mut self.settings
    }
}

impl wprs_formatting::utf8::Utf8Context for OptCtx {
    type Error = OptionError;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl wprs_formatting::protocols::ProtocolContext for OptCtx {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}

impl wprs_formatting::url::UrlContext for OptCtx {
    fn url_entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}

impl wprs_formatting::escaping::EscapeContext for OptCtx {
    fn entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}

impl wprs_formatting::OptionSanitizeContext for OptCtx {}

impl wprs_formatting::kses::KsesContext for OptCtx {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
    }
}

impl OptionsContext for OptCtx {
    fn cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> Flags {
        self.flags
    }
    fn option_rows(&mut self, autoload: Option<&[Vec<u8>]>) -> Result<Rows, OptionError> {
        Ok(self
            .rows
            .iter()
            .filter(|(_, _, a)| autoload.is_none_or(|list| list.contains(a)))
            .map(|(n, v, _)| (n.clone(), v.clone()))
            .collect())
    }
    fn option_rows_named(&mut self, names: &[Vec<u8>]) -> Result<Rows, OptionError> {
        Ok(self
            .rows
            .iter()
            .filter(|(n, _, _)| names.contains(n))
            .map(|(n, v, _)| (n.clone(), v.clone()))
            .collect())
    }
    fn option_value(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        Ok(self
            .rows
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, v, _)| v.clone()))
    }
}

impl OptionsWriteContext for OptCtx {
    fn autoload_candidates(
        &mut self,
        on: &[Vec<u8>],
        off: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, OptionError> {
        Ok(self
            .rows
            .iter()
            .filter(|(name, _, mode)| {
                (on.iter().any(|v| v.eq_ignore_ascii_case(name))
                    && !mode.eq_ignore_ascii_case(b"on"))
                    || (off.iter().any(|v| v.eq_ignore_ascii_case(name))
                        && !mode.eq_ignore_ascii_case(b"off"))
            })
            .map(|(name, _, _)| name.clone())
            .collect())
    }
    fn set_autoload_rows(&mut self, names: &[Vec<u8>], mode: &[u8]) -> Result<bool, OptionError> {
        let mut changed = false;
        for (name, _, old) in &mut self.rows {
            if names.contains(name) {
                changed |= old != mode;
                *old = mode.to_vec();
            }
        }
        Ok(changed)
    }
    fn insert_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        autoload: &[u8],
    ) -> Result<bool, OptionError> {
        if self.rows.iter().any(|(n, _, _)| n == name) {
            return Ok(false);
        }
        self.rows
            .push((name.to_vec(), value.to_vec(), autoload.to_vec()));
        Ok(true)
    }
    fn update_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        autoload: Option<&[u8]>,
    ) -> Result<bool, OptionError> {
        let Some((_, v, a)) = self.rows.iter_mut().find(|(n, _, _)| n == name) else {
            return Ok(false);
        };
        let mut changed = *v != value;
        *v = value.to_vec();
        if let Some(new_a) = autoload {
            if *a != new_a {
                changed = true;
            }
            *a = new_a.to_vec();
        }
        Ok(changed)
    }
    fn option_autoload(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        Ok(self
            .rows
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, _, a)| a.clone()))
    }
    fn delete_option_row(&mut self, name: &[u8]) -> Result<bool, OptionError> {
        let before = self.rows.len();
        self.rows.retain(|(n, _, _)| n != name);
        Ok(self.rows.len() != before)
    }
}

fn seed_rows(ctx: &mut OptCtx, rows: &Json) -> Result<(), String> {
    let Some(list) = rows.as_array() else {
        return Ok(());
    };
    for row in list {
        let name = row["name"].as_str().ok_or("row name")?.as_bytes().to_vec();
        let val = Value::from_json(row["value"].clone());
        let stored = encode_stored(&val).map_err(|e| e.to_string())?;
        let autoload = row["autoload"]
            .as_str()
            .ok_or("row autoload")?
            .as_bytes()
            .to_vec();
        ctx.rows.push((name, stored, autoload));
    }
    Ok(())
}

fn observe_hook(ctx: &mut OptCtx, hook: &str) {
    let hook_owned = hook.to_string();
    ctx.hooks.add(
        hook,
        &format!("obs_{hook}"),
        9,
        Callback {
            function: Arc::new(move |ctx: &mut OptCtx, args: &[Value]| {
                let transported: Vec<Json> = args.iter().map(transport).collect();
                ctx.calls
                    .push(json!({"hook": hook_owned, "args": transported}));
                args.first().cloned().unwrap_or(Value::Null)
            }),
            accepted_args: 10,
        },
    );
}

#[derive(Default)]
struct UserCtx {
    is_admin: bool,
    doing_ajax: bool,
    headers_sent: bool,
    user_id: i64,
    is_member: bool,
    admin_url: String,
    sitecookiepath: String,
    now: i64,
    cookies: HashMap<String, String>,
    setcookies: Vec<SetCookieCall>,
    user_options: HashMap<(i64, String), Value>,
    updated: Option<PhpArray>,
}

impl UserSettingsContext for UserCtx {
    fn is_admin(&self) -> bool {
        self.is_admin
    }
    fn wp_doing_ajax(&self) -> bool {
        self.doing_ajax
    }
    fn headers_sent(&self) -> bool {
        self.headers_sent
    }
    fn current_user_id(&self) -> i64 {
        self.user_id
    }
    fn is_user_member_of_blog(&self) -> bool {
        self.is_member
    }
    fn admin_url(&self) -> &str {
        &self.admin_url
    }
    fn sitecookiepath(&self) -> &str {
        &self.sitecookiepath
    }
    fn now(&self) -> i64 {
        self.now
    }
    fn get_cookie(&self, name: &str) -> Option<String> {
        self.cookies.get(name).cloned()
    }
    fn set_cookie_var(&mut self, name: &str, value: String) {
        self.cookies.insert(name.to_string(), value);
    }
    fn emit_setcookie(&mut self, cookie: SetCookieCall) {
        self.setcookies.push(cookie);
    }
    fn get_user_option(&mut self, option: &str, user_id: i64) -> Value {
        self.user_options
            .get(&(user_id, option.to_string()))
            .cloned()
            .unwrap_or(Value::Bool(false))
    }
    fn update_user_option(
        &mut self,
        user_id: i64,
        option: &str,
        value: Value,
        _is_global: bool,
    ) -> bool {
        self.user_options
            .insert((user_id, option.to_string()), value);
        true
    }
    fn updated_user_settings(&self) -> Option<&PhpArray> {
        self.updated.as_ref()
    }
    fn set_updated_user_settings(&mut self, settings: PhpArray) {
        self.updated = Some(settings);
    }
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    match function {
        "wp_protect_special_option" => {
            let opt = hex_str(&input["option"])?;
            match wprs_options::wp_protect_special_option_message(&opt) {
                Some(msg) => Ok(json!({"died": true, "message": to_hex(msg.as_bytes())})),
                None => Ok(json!({"died": false, "message": ""})),
            }
        }
        "form_option" => {
            let mut ctx = OptCtx::default();
            let opt = hex_str(&input["option"])?;
            if input["has_row"].as_bool().unwrap_or(false) {
                let raw = decode_hex(input["value"].as_str().ok_or("value hex")?)?;
                ctx.rows
                    .push((opt.as_bytes().to_vec(), raw, b"off".to_vec()));
            }
            let out = wprs_options::form_option(&mut ctx, &opt).map_err(|e| e.to_string())?;
            let bytes = match out {
                Value::String(b) => b,
                _ => Vec::new(),
            };
            Ok(json!(to_hex(&bytes)))
        }
        "register_setting" => {
            let mut ctx = OptCtx::default();
            for h in [
                "register_setting_args",
                "register_setting",
                "deprecated_argument_run",
                "doing_it_wrong_run",
            ] {
                observe_hook(&mut ctx, h);
            }
            if input["filter_args"].as_bool().unwrap_or(false) {
                ctx.hooks.add(
                    "register_setting_args",
                    "mod_desc",
                    10,
                    Callback {
                        function: Arc::new(|_, args| {
                            let mut first = args.first().cloned().unwrap_or(Value::Null);
                            if let Value::Array(ref mut arr) = first {
                                arr.insert(
                                    Key::from_bytes(b"description".to_vec()),
                                    Value::String(b"filtered_desc".to_vec()),
                                );
                            }
                            first
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let group = hex_str(&input["group"])?;
            let name = hex_str(&input["name"])?;
            let args = value_in(&input["args"])?;
            let is_callable = matches!(&args, Value::String(b) if b == b"trim" || b == b"intval");
            wprs_options::settings::register_setting(&mut ctx, &group, &name, args, is_callable);
            let has_sanitize = ctx
                .hooks
                .has(&format!("sanitize_option_{name}"), None, None)
                != Value::Bool(false);
            let has_default = ctx.hooks.has(
                &format!("default_option_{name}"),
                Some("filter_default_option"),
                None,
            ) != Value::Bool(false);
            Ok(json!({
                "registered": transport(&Value::Array(ctx.settings.wp_registered_settings)),
                "allowed": transport(&Value::Array(ctx.settings.new_allowed_options)),
                "has_sanitize": has_sanitize,
                "has_default": has_default,
                "hooks": ctx.calls,
            }))
        }
        "unregister_setting" => {
            let mut ctx = OptCtx::default();
            if input["setup"].as_bool().unwrap_or(false) {
                let mut sargs = PhpArray::new();
                sargs.insert(
                    Key::from_bytes(b"type".to_vec()),
                    Value::String(b"string".to_vec()),
                );
                if input["with_sanitize"].as_bool().unwrap_or(false) {
                    sargs.insert(
                        Key::from_bytes(b"sanitize_callback".to_vec()),
                        Value::String(b"trim".to_vec()),
                    );
                }
                if input["with_default"].as_bool().unwrap_or(false) {
                    sargs.insert(
                        Key::from_bytes(b"default".to_vec()),
                        Value::String(b"def".to_vec()),
                    );
                }
                let s_group = hex_str(&input["setup_group"])?;
                let s_name = hex_str(&input["setup_name"])?;
                wprs_options::settings::register_setting(
                    &mut ctx,
                    &s_group,
                    &s_name,
                    Value::Array(sargs),
                    false,
                );
            }
            for h in ["unregister_setting", "deprecated_argument_run"] {
                observe_hook(&mut ctx, h);
            }
            let u_group = hex_str(&input["unreg_group"])?;
            let u_name = hex_str(&input["unreg_name"])?;
            let dep = Value::String(decode_hex(input["deprecated"].as_str().ok_or("dep")?)?);
            wprs_options::settings::unregister_setting(&mut ctx, &u_group, &u_name, &dep);
            let has_sanitize = ctx
                .hooks
                .has(&format!("sanitize_option_{u_name}"), None, None)
                != Value::Bool(false);
            let has_default = ctx.hooks.has(
                &format!("default_option_{u_name}"),
                Some("filter_default_option"),
                None,
            ) != Value::Bool(false);
            Ok(json!({
                "registered": transport(&Value::Array(ctx.settings.wp_registered_settings)),
                "allowed": transport(&Value::Array(ctx.settings.new_allowed_options)),
                "has_sanitize": has_sanitize,
                "has_default": has_default,
                "hooks": ctx.calls,
            }))
        }
        "get_registered_settings" => {
            let mut ctx = OptCtx::default();
            if let Some(items) = input["items"].as_array() {
                for it in items {
                    let group = hex_str(&it["group"])?;
                    let name = hex_str(&it["name"])?;
                    let ty = hex_str(&it["type"])?;
                    let mut args = PhpArray::new();
                    args.insert(
                        Key::from_bytes(b"type".to_vec()),
                        Value::String(ty.into_bytes()),
                    );
                    wprs_options::settings::register_setting(
                        &mut ctx,
                        &group,
                        &name,
                        Value::Array(args),
                        false,
                    );
                }
            }
            let res = wprs_options::settings::get_registered_settings(&mut ctx);
            Ok(transport(&Value::Array(res)))
        }
        "filter_default_option" => {
            let mut ctx = OptCtx::default();
            if input["register"].as_bool().unwrap_or(false) {
                let mut args = PhpArray::new();
                args.insert(
                    Key::from_bytes(b"default".to_vec()),
                    value_in(&input["reg_default"])?,
                );
                let reg_name = hex_str(&input["reg_name"])?;
                wprs_options::settings::register_setting(
                    &mut ctx,
                    "general",
                    &reg_name,
                    Value::Array(args),
                    false,
                );
            }
            let res = wprs_options::settings::filter_default_option(
                &mut ctx,
                value_in(&input["default_value"])?,
                &hex_str(&input["option"])?,
                input["passed_default"].as_bool().unwrap_or(false),
            );
            Ok(transport(&res))
        }
        "register_initial_settings" => {
            let mut ctx = OptCtx::default();
            wprs_options::settings::register_initial_settings(&mut ctx);
            Ok(json!({
                "registered": transport(&Value::Array(ctx.settings.wp_registered_settings)),
                "allowed": transport(&Value::Array(ctx.settings.new_allowed_options)),
            }))
        }
        "wp_prime_option_caches_by_group" => {
            let mut ctx = OptCtx::default();
            ctx.flags.installing = input["installing"].as_bool().unwrap_or(false);
            seed_rows(&mut ctx, &input["rows"])?;
            if let Some(groups) = input["groups"].as_object() {
                for (g, list) in groups {
                    let mut arr = PhpArray::new();
                    if let Some(items) = list.as_array() {
                        for (i, item) in items.iter().enumerate() {
                            if let Some(s) = item.as_str() {
                                arr.insert(
                                    Key::Int(i as i64),
                                    Value::String(s.as_bytes().to_vec()),
                                );
                            }
                        }
                    }
                    ctx.settings
                        .new_allowed_options
                        .insert(Key::from_bytes(g.as_bytes().to_vec()), Value::Array(arr));
                }
            }
            let target = hex_str(&input["target_group"])?;
            wprs_options::settings::wp_prime_option_caches_by_group(&mut ctx, &target)
                .map_err(|e| e.to_string())?;
            let mut cached = serde_json::Map::new();
            for k in ["opt_a", "opt_b", "opt_c", "opt_missing"] {
                let r = ctx
                    .cache
                    .get(&Value::String(k.as_bytes().to_vec()), b"options", false)
                    .map_err(|e| format!("{e:?}"))?;
                cached.insert(
                    k.to_string(),
                    json!({"found": r.found, "value": transport(&r.value)}),
                );
            }
            let not = ctx
                .cache
                .get(&Value::String(b"notoptions".to_vec()), b"options", false)
                .map_err(|e| format!("{e:?}"))?
                .value;
            Ok(json!({"cached": cached, "notoptions": transport(&not)}))
        }
        "get_network_option"
        | "add_network_option"
        | "update_network_option"
        | "delete_network_option" => {
            let mut ctx = OptCtx::default();
            seed_rows(&mut ctx, &input["rows"])?;
            ctx.hooks.add(
                "all",
                "obs_all",
                10,
                Callback {
                    function: Arc::new(|ctx: &mut OptCtx, args: &[Value]| {
                        if let Some(Value::String(hook_bytes)) = args.first() {
                            let hook = String::from_utf8_lossy(hook_bytes);
                            if hook.contains("site_option") {
                                let rest: Vec<Json> = args[1..].iter().map(transport).collect();
                                ctx.calls.push(json!({"hook": hook, "args": rest}));
                            }
                        }
                        Value::Null
                    }),
                    accepted_args: 10,
                },
            );
            let net_id = value_in(&input["network_id"])?;
            let opt = hex_str(&input["option"])?;
            let res = match function {
                "get_network_option" => wprs_options::site::get_network(
                    &mut ctx,
                    &net_id,
                    &opt,
                    value_in(&input["default"])?,
                )
                .map_err(|e| e.to_string())?,
                "add_network_option" => Value::Bool(
                    wprs_options::site::add_network(
                        &mut ctx,
                        &net_id,
                        &opt,
                        value_in(&input["value"])?,
                    )
                    .map_err(|e| e.to_string())?,
                ),
                "update_network_option" => Value::Bool(
                    wprs_options::site::update_network(
                        &mut ctx,
                        &net_id,
                        &opt,
                        value_in(&input["value"])?,
                    )
                    .map_err(|e| e.to_string())?,
                ),
                "delete_network_option" => Value::Bool(
                    wprs_options::site::delete_network(&mut ctx, &net_id, &opt)
                        .map_err(|e| e.to_string())?,
                ),
                _ => unreachable!(),
            };
            let stored = wprs_options::get(&mut ctx, &opt, None).map_err(|e| e.to_string())?;
            Ok(json!({
                "result": transport(&res),
                "stored": transport(&stored),
                "calls": ctx.calls,
            }))
        }
        "wp_prime_network_option_caches" => {
            let mut ctx = OptCtx::default();
            ctx.flags.installing = input["installing"].as_bool().unwrap_or(false);
            seed_rows(&mut ctx, &input["rows"])?;
            let net_id = value_in(&input["network_id"])?;
            let opts: Vec<String> = input["options"]
                .as_array()
                .ok_or("options")?
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect();
            let refs: Vec<&str> = opts.iter().map(String::as_str).collect();
            wprs_options::site::prime_network(&mut ctx, &net_id, &refs)
                .map_err(|e| e.to_string())?;
            let mut cached = serde_json::Map::new();
            for k in ["n1", "n2", "n3"] {
                let r = ctx
                    .cache
                    .get(&Value::String(k.as_bytes().to_vec()), b"options", false)
                    .map_err(|e| format!("{e:?}"))?;
                cached.insert(
                    k.to_string(),
                    json!({"found": r.found, "value": transport(&r.value)}),
                );
            }
            let not = ctx
                .cache
                .get(&Value::String(b"notoptions".to_vec()), b"options", false)
                .map_err(|e| format!("{e:?}"))?
                .value;
            Ok(json!({"cached": cached, "notoptions": transport(&not)}))
        }
        "wp_load_core_site_options" => {
            let mut ctx = OptCtx::default();
            ctx.flags.installing = input["installing"].as_bool().unwrap_or(false);
            let net_id = value_in(&input["network_id"])?;
            wprs_options::site::load_core_site_options(&mut ctx, &net_id)
                .map_err(|e| e.to_string())?;
            Ok(Json::Null)
        }
        "get_all_user_settings" => {
            let mut ctx = UserCtx {
                user_id: input["user_id"].as_i64().unwrap_or(0),
                is_member: true,
                now: 1_700_000_000,
                ..Default::default()
            };
            if !input["cached"].is_null()
                && let Value::Array(arr) = value_in(&input["cached"])?
            {
                ctx.updated = Some(arr);
            }
            if let Some(c) = input["cookie"].as_str() {
                ctx.cookies.insert("wp-settings-1".into(), c.to_string());
            }
            if let Some(o) = input["option"].as_str() {
                ctx.user_options.insert(
                    (1, "user-settings".into()),
                    Value::String(o.as_bytes().to_vec()),
                );
            }
            let res = wprs_options::user_settings::get_all_user_settings(&mut ctx);
            Ok(transport(&Value::Array(res)))
        }
        "get_user_setting" => {
            let mut ctx = UserCtx {
                user_id: input["user_id"].as_i64().unwrap_or(0),
                is_member: true,
                now: 1_700_000_000,
                ..Default::default()
            };
            if let Some(c) = input["cookie"].as_str() {
                ctx.cookies.insert("wp-settings-1".into(), c.to_string());
            }
            if let Some(o) = input["option"].as_str() {
                ctx.user_options.insert(
                    (1, "user-settings".into()),
                    Value::String(o.as_bytes().to_vec()),
                );
            }
            let res = wprs_options::user_settings::get_user_setting(
                &mut ctx,
                &hex_str(&input["name"])?,
                value_in(&input["default"])?,
            );
            Ok(transport(&res))
        }
        "wp_set_all_user_settings" => {
            let mut ctx = UserCtx {
                user_id: input["user_id"].as_i64().unwrap_or(0),
                is_member: true,
                now: 1_700_000_000,
                ..Default::default()
            };
            ctx.user_options.insert(
                (1, "user-settings".into()),
                Value::String(b"init=1".to_vec()),
            );
            ctx.user_options
                .insert((1, "user-settings-time".into()), Value::Int(123));
            let Value::Array(settings) = value_in(&input["settings"])? else {
                return Err("settings must be array".into());
            };
            let ret = wprs_options::user_settings::wp_set_all_user_settings(&mut ctx, &settings);
            let opt = ctx.get_user_option("user-settings", 1);
            let time_updated = ctx.get_user_option("user-settings-time", 1) != Value::Int(123);
            let updated = match ctx.updated {
                Some(a) => Value::Array(a),
                None => Value::Null,
            };
            Ok(json!({
                "return": transport(&ret),
                "option": transport(&opt),
                "updated": transport(&updated),
                "time_updated": time_updated,
            }))
        }
        "set_user_setting" => {
            let mut ctx = UserCtx {
                user_id: input["user_id"].as_i64().unwrap_or(0),
                is_member: true,
                now: 1_700_000_000,
                ..Default::default()
            };
            if let Some(o) = input["option"].as_str() {
                ctx.user_options.insert(
                    (1, "user-settings".into()),
                    Value::String(o.as_bytes().to_vec()),
                );
            }
            let ret = wprs_options::user_settings::set_user_setting(
                &mut ctx,
                &hex_str(&input["name"])?,
                Value::String(decode_hex(input["value"].as_str().ok_or("val")?)?),
            );
            let opt = ctx.get_user_option("user-settings", 1);
            let updated = match ctx.updated {
                Some(a) => Value::Array(a),
                None => Value::Null,
            };
            Ok(json!({
                "return": transport(&ret),
                "option": transport(&opt),
                "updated": transport(&updated),
            }))
        }
        "delete_user_setting" => {
            let mut ctx = UserCtx {
                user_id: input["user_id"].as_i64().unwrap_or(0),
                is_member: true,
                now: 1_700_000_000,
                ..Default::default()
            };
            if let Some(o) = input["option"].as_str() {
                ctx.user_options.insert(
                    (1, "user-settings".into()),
                    Value::String(o.as_bytes().to_vec()),
                );
            }
            let names: Vec<String> = match value_in(&input["names"])? {
                Value::String(b) => vec![String::from_utf8_lossy(&b).into_owned()],
                Value::Array(arr) => arr
                    .iter()
                    .filter_map(|(_, v)| match v {
                        Value::String(b) => Some(String::from_utf8_lossy(b).into_owned()),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let ret = wprs_options::user_settings::delete_user_setting(&mut ctx, &names);
            let opt = ctx.get_user_option("user-settings", 1);
            let updated = match ctx.updated {
                Some(a) => Value::Array(a),
                None => Value::Null,
            };
            Ok(json!({
                "return": transport(&ret),
                "option": transport(&opt),
                "updated": transport(&updated),
            }))
        }
        "delete_all_user_settings" => {
            let mut ctx = UserCtx {
                user_id: input["user_id"].as_i64().unwrap_or(0),
                is_member: true,
                now: 1_700_000_000,
                sitecookiepath: "/".into(),
                ..Default::default()
            };
            ctx.user_options.insert(
                (1, "user-settings".into()),
                Value::String(decode_hex(input["option"].as_str().ok_or("opt")?)?),
            );
            wprs_options::user_settings::delete_all_user_settings(&mut ctx);
            let opt = ctx.get_user_option("user-settings", 1);
            Ok(json!({"option": transport(&opt)}))
        }
        "wp_user_settings" => {
            let init_time = input["option_time"].as_i64().unwrap_or(0);
            let mut ctx = UserCtx {
                is_admin: input["is_admin"].as_bool().unwrap_or(false),
                doing_ajax: input["doing_ajax"].as_bool().unwrap_or(false),
                user_id: input["user_id"].as_i64().unwrap_or(0),
                is_member: true,
                admin_url: "http://example.com/wp-admin/".into(),
                sitecookiepath: "/".into(),
                now: 1_700_000_000,
                ..Default::default()
            };
            if let Some(c) = input["cookie"].as_str() {
                ctx.cookies.insert("wp-settings-1".into(), c.to_string());
            }
            if let Some(ct) = input["cookie_time"].as_str() {
                ctx.cookies
                    .insert("wp-settings-time-1".into(), ct.to_string());
            }
            ctx.user_options.insert(
                (1, "user-settings".into()),
                Value::String(decode_hex(input["option"].as_str().ok_or("opt")?)?),
            );
            ctx.user_options
                .insert((1, "user-settings-time".into()), Value::Int(init_time));
            wprs_options::user_settings::wp_user_settings(&mut ctx);
            let opt = ctx.get_user_option("user-settings", 1);
            let cookie = ctx
                .cookies
                .get("wp-settings-1")
                .map_or(Value::Null, |s| Value::String(s.as_bytes().to_vec()));
            let time_updated =
                ctx.get_user_option("user-settings-time", 1) != Value::Int(init_time);
            Ok(json!({
                "option": transport(&opt),
                "cookie": transport(&cookie),
                "time_updated": time_updated,
            }))
        }
        "_delete_option_fresh_site" => {
            let mut ctx = OptCtx::default();
            if let Some(init) = input["initial"].as_str() {
                let bytes = decode_hex(init)?;
                let autoload = input["initial_autoload"]
                    .as_str()
                    .unwrap_or("on")
                    .as_bytes()
                    .to_vec();
                ctx.rows.push((b"fresh_site".to_vec(), bytes, autoload));
            }
            let _ = wprs_options::delete_option_fresh_site(&mut ctx);
            let val = wprs_options::get(&mut ctx, "fresh_site", Some(Value::Bool(false)))
                .unwrap_or(Value::Bool(false));
            let autoload = ctx
                .rows
                .iter()
                .find(|(k, _, _)| k == b"fresh_site")
                .map(|(_, _, a)| String::from_utf8_lossy(a).into_owned());
            Ok(json!({
                "value": transport(&val),
                "autoload": autoload,
            }))
        }
        "is_blog_installed" => {
            let mut ctx = OptCtx::default();
            if input["cached"].as_bool().unwrap_or(false) {
                let _ = ctx.cache.set(
                    &Value::String(b"is_blog_installed".to_vec()),
                    Value::Bool(true),
                    b"default",
                    0,
                );
            }
            if input["has_siteurl"].as_bool().unwrap_or(true) {
                let autoload = if input["siteurl_autoload"].as_bool().unwrap_or(true) {
                    b"on".to_vec()
                } else {
                    b"off".to_vec()
                };
                ctx.rows.push((
                    b"siteurl".to_vec(),
                    b"http://example.com".to_vec(),
                    autoload,
                ));
            }
            let res = wprs_options::is_blog_installed(&mut ctx, false, true)
                .unwrap_or(None)
                .unwrap_or(false);
            let cached_after = ctx
                .cache
                .get(
                    &Value::String(b"is_blog_installed".to_vec()),
                    b"default",
                    false,
                )
                .map(|r| r.value)
                .unwrap_or(Value::Bool(false));
            Ok(json!({
                "result": res,
                "cached_after": transport(&cached_after),
            }))
        }
        _ => Err(format!("unknown option_api vector: {function}")),
    }
}
