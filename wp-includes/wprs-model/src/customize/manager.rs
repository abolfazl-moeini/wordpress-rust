//! Port of `WP_Customize_Manager` registry, post-value, URL/state, and validation
//! methods (`wp-includes/class-wp-customize-manager.php`) plus
//! `WP_Customize_Filter_Setting::update()`
//! (`wp-includes/customize/class-wp-customize-filter-setting.php`).

use std::collections::BTreeMap;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::url::{UrlContext, sanitize_url};
use wprs_formatting::url_parse::wp_parse_url;
use wprs_hooks::{HookContext, apply_filters, deprecated_function, do_action};
use wprs_php::{Key, PhpArray, Value};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn php_str(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

/// `WP_Customize_Filter_Setting::update( $value )`: always returns `true`.
pub fn filter_setting_update(_value: &Value) -> bool {
    true
}

/// Registered setting descriptor inside `WP_Customize_Manager::$settings`.
#[derive(Debug, Clone)]
pub struct CustomizeSettingEntry {
    pub id: String,
    pub kind: String,
    pub capability: String,
    pub default: Value,
    pub transport: String,
    pub args: PhpArray,
}

impl CustomizeSettingEntry {
    pub fn new(id: &str, args: &PhpArray) -> Self {
        let get_str = |name: &str, default: &str| {
            args.get(&key(name))
                .filter(|v| !matches!(v, Value::Null))
                .map(php_str)
                .unwrap_or_else(|| default.to_owned())
        };
        Self {
            id: id.to_owned(),
            kind: get_str("type", "theme_mod"),
            capability: get_str("capability", "edit_theme_options"),
            default: args
                .get(&key("default"))
                .cloned()
                .unwrap_or_else(|| text("")),
            transport: get_str("transport", "refresh"),
            args: args.clone(),
        }
    }
}

/// Registered panel / section / control descriptor inside `WP_Customize_Manager`.
#[derive(Debug, Clone)]
pub struct CustomizeComponentEntry {
    pub id: String,
    pub kind: String,
    pub priority: i64,
    pub title: String,
    pub section: String,
    pub panel: String,
    pub args: PhpArray,
}

impl CustomizeComponentEntry {
    pub fn new(id: &str, default_kind: &str, default_priority: i64, args: &PhpArray) -> Self {
        let get_str = |name: &str, default: &str| {
            args.get(&key(name))
                .filter(|v| !matches!(v, Value::Null))
                .map(php_str)
                .unwrap_or_else(|| default.to_owned())
        };
        let priority = args
            .get(&key("priority"))
            .map(Value::to_int)
            .unwrap_or(default_priority);
        Self {
            id: id.to_owned(),
            kind: get_str("type", default_kind),
            priority,
            title: get_str("title", ""),
            section: get_str("section", ""),
            panel: get_str("panel", ""),
            args: args.clone(),
        }
    }
}

/// `WP_Customize_Manager` state & registries (`wp-includes/class-wp-customize-manager.php`).
#[derive(Debug, Clone, Default)]
pub struct CustomizeManager {
    pub stylesheet: String,
    pub original_stylesheet: String,
    pub template: String,
    pub theme_name: String,
    pub template_root: String,
    pub stylesheet_root: String,
    pub changeset_uuid: String,
    pub messenger_channel: Option<String>,
    pub preview_url: String,
    pub return_url: String,
    pub store_changeset_revision: bool,
    pub components: Vec<String>,
    pub settings: BTreeMap<String, CustomizeSettingEntry>,
    pub setting_order: Vec<String>,
    pub panels: BTreeMap<String, CustomizeComponentEntry>,
    pub panel_order: Vec<String>,
    pub sections: BTreeMap<String, CustomizeComponentEntry>,
    pub section_order: Vec<String>,
    pub controls: BTreeMap<String, CustomizeComponentEntry>,
    pub control_order: Vec<String>,
    pub containers: BTreeMap<String, CustomizeComponentEntry>,
    pub container_order: Vec<String>,
    pub registered_panel_types: Vec<String>,
    pub registered_section_types: Vec<String>,
    pub registered_control_types: Vec<String>,
    pub post_values: Option<PhpArray>,
    pub changeset_data: PhpArray,
}

impl CustomizeManager {
    pub fn new(stylesheet: &str, template: &str, theme_name: &str) -> Self {
        Self {
            stylesheet: stylesheet.to_owned(),
            original_stylesheet: stylesheet.to_owned(),
            template: template.to_owned(),
            theme_name: theme_name.to_owned(),
            template_root: "/themes".to_owned(),
            stylesheet_root: "/themes".to_owned(),
            components: vec!["widgets".to_owned(), "nav_menus".to_owned()],
            ..Default::default()
        }
    }

    pub fn is_theme_active(&self) -> bool {
        self.stylesheet == self.original_stylesheet
    }

    /// `WP_Customize_Manager::theme()`.
    pub fn theme_name(&self) -> &str {
        &self.theme_name
    }

    /// `WP_Customize_Manager::current_theme( $current_theme )`.
    pub fn current_theme(&self, _current_theme: &Value) -> Value {
        text(&self.theme_name)
    }

    /// `WP_Customize_Manager::get_template_root()`.
    pub fn get_template_root(&self) -> &str {
        &self.template_root
    }

    /// `WP_Customize_Manager::get_stylesheet_root()`.
    pub fn get_stylesheet_root(&self) -> &str {
        &self.stylesheet_root
    }

    /// `WP_Customize_Manager::settings()`.
    pub fn settings(&self) -> Vec<&CustomizeSettingEntry> {
        self.setting_order
            .iter()
            .filter_map(|id| self.settings.get(id))
            .collect()
    }

    /// `WP_Customize_Manager::panels()`.
    pub fn panels(&self) -> Vec<&CustomizeComponentEntry> {
        self.panel_order
            .iter()
            .filter_map(|id| self.panels.get(id))
            .collect()
    }

    /// `WP_Customize_Manager::sections()`.
    pub fn sections(&self) -> Vec<&CustomizeComponentEntry> {
        self.section_order
            .iter()
            .filter_map(|id| self.sections.get(id))
            .collect()
    }

    /// `WP_Customize_Manager::controls()`.
    pub fn controls(&self) -> Vec<&CustomizeComponentEntry> {
        self.control_order
            .iter()
            .filter_map(|id| self.controls.get(id))
            .collect()
    }

    /// `WP_Customize_Manager::containers()`.
    pub fn containers(&self) -> Vec<&CustomizeComponentEntry> {
        self.container_order
            .iter()
            .filter_map(|id| self.containers.get(id))
            .collect()
    }

    /// `WP_Customize_Manager::add_setting( $id, $args = array() )`.
    pub fn add_setting<C: HookContext>(
        &mut self,
        ctx: &mut C,
        id: &str,
        args: &PhpArray,
    ) -> CustomizeSettingEntry {
        let filtered_args = apply_filters(
            ctx,
            "customize_dynamic_setting_args",
            Value::Array(args.clone()),
            &[text(id)],
        );
        let resolved = match filtered_args {
            Value::Array(a) => a,
            _ => PhpArray::new(),
        };
        let _class = apply_filters(
            ctx,
            "customize_dynamic_setting_class",
            text("WP_Customize_Setting"),
            &[text(id), Value::Array(resolved.clone())],
        );
        let entry = CustomizeSettingEntry::new(id, &resolved);
        if !self.settings.contains_key(&entry.id) {
            self.setting_order.push(entry.id.clone());
        }
        self.settings.insert(entry.id.clone(), entry.clone());
        entry
    }

    /// `WP_Customize_Manager::add_dynamic_settings( $setting_ids )`.
    pub fn add_dynamic_settings<C: HookContext>(
        &mut self,
        ctx: &mut C,
        setting_ids: &[String],
    ) -> Vec<CustomizeSettingEntry> {
        let mut added = Vec::new();
        for id in setting_ids {
            if self.get_setting(id).is_some() {
                continue;
            }
            let setting_args = apply_filters(
                ctx,
                "customize_dynamic_setting_args",
                Value::Bool(false),
                &[text(id)],
            );
            if setting_args == Value::Bool(false) {
                continue;
            }
            let resolved = match setting_args {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let _class = apply_filters(
                ctx,
                "customize_dynamic_setting_class",
                text("WP_Customize_Setting"),
                &[text(id), Value::Array(resolved.clone())],
            );
            let entry = CustomizeSettingEntry::new(id, &resolved);
            if !self.settings.contains_key(&entry.id) {
                self.setting_order.push(entry.id.clone());
            }
            self.settings.insert(entry.id.clone(), entry.clone());
            added.push(entry);
        }
        added
    }

    /// `WP_Customize_Manager::get_setting( $id )`.
    pub fn get_setting(&self, id: &str) -> Option<&CustomizeSettingEntry> {
        self.settings.get(id)
    }

    /// `WP_Customize_Manager::remove_setting( $id )`.
    pub fn remove_setting(&mut self, id: &str) {
        self.settings.remove(id);
        self.setting_order.retain(|x| x != id);
    }

    /// `WP_Customize_Manager::add_panel( $id, $args = array() )`.
    pub fn add_panel(&mut self, id: &str, args: &PhpArray) -> CustomizeComponentEntry {
        let entry = CustomizeComponentEntry::new(id, "default", 160, args);
        if !self.panels.contains_key(&entry.id) {
            self.panel_order.push(entry.id.clone());
        }
        self.panels.insert(entry.id.clone(), entry.clone());
        entry
    }

    /// `WP_Customize_Manager::get_panel( $id )`.
    pub fn get_panel(&self, id: &str) -> Option<&CustomizeComponentEntry> {
        self.panels.get(id)
    }

    /// `WP_Customize_Manager::remove_panel( $id )`.
    pub fn remove_panel(&mut self, id: &str) {
        self.panels.remove(id);
        self.panel_order.retain(|x| x != id);
    }

    /// `WP_Customize_Manager::register_panel_type( $panel )`.
    pub fn register_panel_type(&mut self, panel: &str) {
        self.registered_panel_types.push(panel.to_owned());
    }

    /// `WP_Customize_Manager::add_section( $id, $args = array() )`.
    pub fn add_section(&mut self, id: &str, args: &PhpArray) -> CustomizeComponentEntry {
        let entry = CustomizeComponentEntry::new(id, "default", 160, args);
        if !self.sections.contains_key(&entry.id) {
            self.section_order.push(entry.id.clone());
        }
        self.sections.insert(entry.id.clone(), entry.clone());
        entry
    }

    /// `WP_Customize_Manager::get_section( $id )`.
    pub fn get_section(&self, id: &str) -> Option<&CustomizeComponentEntry> {
        self.sections.get(id)
    }

    /// `WP_Customize_Manager::remove_section( $id )`.
    pub fn remove_section(&mut self, id: &str) {
        self.sections.remove(id);
        self.section_order.retain(|x| x != id);
    }

    /// `WP_Customize_Manager::register_section_type( $section )`.
    pub fn register_section_type(&mut self, section: &str) {
        self.registered_section_types.push(section.to_owned());
    }

    /// `WP_Customize_Manager::add_control( $id, $args = array() )`.
    pub fn add_control(&mut self, id: &str, args: &PhpArray) -> CustomizeComponentEntry {
        let entry = CustomizeComponentEntry::new(id, "text", 10, args);
        if !self.controls.contains_key(&entry.id) {
            self.control_order.push(entry.id.clone());
        }
        self.controls.insert(entry.id.clone(), entry.clone());
        entry
    }

    /// `WP_Customize_Manager::get_control( $id )`.
    pub fn get_control(&self, id: &str) -> Option<&CustomizeComponentEntry> {
        self.controls.get(id)
    }

    /// `WP_Customize_Manager::remove_control( $id )`.
    pub fn remove_control(&mut self, id: &str) {
        self.controls.remove(id);
        self.control_order.retain(|x| x != id);
    }

    /// `WP_Customize_Manager::register_control_type( $control )`.
    pub fn register_control_type(&mut self, control: &str) {
        self.registered_control_types.push(control.to_owned());
    }

    /// `WP_Customize_Manager::unsanitized_post_values( $args = array() )`.
    pub fn unsanitized_post_values(
        &mut self,
        exclude_changeset: bool,
        exclude_post_data: bool,
    ) -> PhpArray {
        let mut values = PhpArray::new();
        if !exclude_changeset {
            for (k, param) in self.changeset_data.iter() {
                let Value::Array(setting_params) = param else {
                    continue;
                };
                let Some(val) = setting_params.get(&key("value")) else {
                    continue;
                };
                let setting_id = match k {
                    Key::Int(i) => i.to_string(),
                    Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                };
                let is_theme_mod = setting_params
                    .get(&key("type"))
                    .is_some_and(|v| v.to_string_bytes() == b"theme_mod");
                if is_theme_mod {
                    if let Some((sheet, inner)) = setting_id.split_once("::")
                        && sheet == self.stylesheet
                    {
                        values.insert(key(inner), val.clone());
                    }
                } else {
                    values.insert(key(&setting_id), val.clone());
                }
            }
        }
        if !exclude_post_data {
            if self.post_values.is_none() {
                self.post_values = Some(PhpArray::new());
            }
            if let Some(pv) = &self.post_values {
                for (k, v) in pv.iter() {
                    values.insert(k.clone(), v.clone());
                }
            }
        }
        values
    }

    /// `WP_Customize_Manager::set_post_value( $setting_id, $value )`.
    pub fn set_post_value<C: HookContext>(&mut self, ctx: &mut C, setting_id: &str, value: Value) {
        let _ = self.unsanitized_post_values(false, false);
        if let Some(pv) = &mut self.post_values {
            pv.insert(key(setting_id), value.clone());
        }
        let dyn_hook = format!("customize_post_value_set_{setting_id}");
        do_action(ctx, &dyn_hook, &[value.clone(), Value::Null]);
        do_action(
            ctx,
            "customize_post_value_set",
            &[text(setting_id), value, Value::Null],
        );
    }

    /// `WP_Customize_Manager::post_value( $setting, $default_value = null )`.
    pub fn post_value(
        &mut self,
        setting_id: &str,
        default_value: Value,
        can_customize: bool,
    ) -> Value {
        let post_values = self.unsanitized_post_values(false, !can_customize);
        let Some(val) = post_values.get(&key(setting_id)).cloned() else {
            return default_value;
        };
        if matches!(val, Value::Null) {
            return default_value;
        }
        val
    }

    /// `WP_Customize_Manager::prepare_setting_validity_for_js( $validity )`.
    pub fn prepare_setting_validity_for_js(validity: &Value) -> Value {
        let Value::Object { class, properties } = validity else {
            return Value::Bool(true);
        };
        if class != "WP_Error" {
            return Value::Bool(true);
        }
        let mut notification = PhpArray::new();
        let errors = match properties.get(&key("errors")) {
            Some(Value::Array(e)) => e,
            _ => return Value::Array(notification),
        };
        let error_data = match properties.get(&key("error_data")) {
            Some(Value::Array(d)) => Some(d),
            _ => None,
        };
        for (code, msgs) in errors.iter() {
            let joined = match msgs {
                Value::Array(list) => list
                    .iter()
                    .map(|(_, m)| php_str(m))
                    .collect::<Vec<_>>()
                    .join(" "),
                other => php_str(other),
            };
            let data = error_data
                .and_then(|d| d.get(code).cloned())
                .unwrap_or(Value::Null);
            let mut item = PhpArray::new();
            item.insert(key("message"), text(&joined));
            item.insert(key("data"), data);
            notification.insert(code.clone(), Value::Array(item));
        }
        Value::Array(notification)
    }

    /// `WP_Customize_Manager::is_ios()`.
    pub fn is_ios(user_agent: &str) -> bool {
        let is_mobile = user_agent.contains("Mobile")
            || user_agent.contains("Android")
            || user_agent.contains("Silk/")
            || user_agent.contains("Kindle")
            || user_agent.contains("BlackBerry")
            || user_agent.contains("Opera Mini")
            || user_agent.contains("Opera Mobi");
        is_mobile
            && (user_agent.contains("iPad")
                || user_agent.contains("iPod")
                || user_agent.contains("iPhone"))
    }

    /// `WP_Customize_Manager::set_preview_url( $preview_url )`.
    pub fn set_preview_url<C: UrlContext>(
        &mut self,
        ctx: &mut C,
        preview_url: &str,
        home_slash: &str,
        allowed_hosts: &[String],
    ) {
        let sanitized = sanitize_url(ctx, text(preview_url), Value::Null)
            .map(|v| php_str(&v))
            .unwrap_or_default();
        self.preview_url = validate_redirect_simple(&sanitized, home_slash, allowed_hosts);
    }

    /// `WP_Customize_Manager::set_return_url( $return_url )`.
    pub fn set_return_url<C: UrlContext>(
        &mut self,
        ctx: &mut C,
        return_url: &str,
        fallback: &str,
        allowed_hosts: &[String],
    ) {
        let sanitized = sanitize_url(ctx, text(return_url), Value::Null)
            .map(|v| php_str(&v))
            .unwrap_or_default();
        self.return_url = validate_redirect_simple(&sanitized, fallback, allowed_hosts);
    }

    /// `WP_Customize_Manager::add_state_query_params( $url )`.
    pub fn add_state_query_params<C: HookContext>(
        &self,
        ctx: &mut C,
        url: &str,
        allowed_urls: &[String],
    ) -> String {
        let orig = wp_parse_url(url.as_bytes(), -1);
        let part = |v: &Value, name: &str| match v {
            Value::Array(a) => a.get(&key(name)).map(php_str),
            _ => None,
        };
        let (Some(orig_scheme), Some(orig_host), Some(orig_path)) = (
            part(&orig, "scheme"),
            part(&orig, "host"),
            part(&orig, "path"),
        ) else {
            return url.to_owned();
        };
        let mut is_allowed = false;
        for allowed_url in allowed_urls {
            let parsed = wp_parse_url(allowed_url.as_bytes(), -1);
            if let (Some(a_scheme), Some(a_host), Some(a_path)) = (
                part(&parsed, "scheme"),
                part(&parsed, "host"),
                part(&parsed, "path"),
            ) && a_scheme == orig_scheme
                && a_host == orig_host
                && orig_path.starts_with(&a_path)
            {
                is_allowed = true;
                break;
            }
        }
        if !is_allowed {
            return url.to_owned();
        }
        let mut params: Vec<(Vec<u8>, Value)> = vec![(
            b"customize_changeset_uuid".to_vec(),
            text(&self.changeset_uuid),
        )];
        if !self.is_theme_active() {
            params.push((b"customize_theme".to_vec(), text(&self.stylesheet)));
        }
        if let Some(ch) = &self.messenger_channel
            && !ch.is_empty()
        {
            params.push((b"customize_messenger_channel".to_vec(), text(ch)));
        }
        match wprs_formatting::query_arg::add_query_arg(ctx, &params, url.as_bytes()) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(_) => url.to_owned(),
        }
    }

    /// `WP_Customize_Manager::customize_preview_override_404_status()`.
    pub fn customize_preview_override_404_status<C: EscapeContext>(ctx: &mut C) {
        deprecated_function(
            ctx,
            b"WP_Customize_Manager::customize_preview_override_404_status",
            b"4.7.0",
            b"",
            false,
        );
    }

    /// `WP_Customize_Manager::add_customize_screen_to_heartbeat_settings( $settings )`.
    pub fn add_customize_screen_to_heartbeat_settings(
        mut settings: PhpArray,
        pagenow: &str,
    ) -> PhpArray {
        if pagenow == "customize.php" {
            settings.insert(key("screenId"), text("customize"));
        }
        settings
    }

    /// `WP_Customize_Manager::_filter_revision_post_has_changed( $post_has_changed, $latest_revision, $post )`.
    pub fn filter_revision_post_has_changed(
        &self,
        post_has_changed: bool,
        post_type: &str,
    ) -> bool {
        if post_type == "customize_changeset" {
            self.store_changeset_revision
        } else {
            post_has_changed
        }
    }

    /// `WP_Customize_Manager::grant_edit_post_capability_for_changeset( $caps, $cap, $user_id, $args )`.
    pub fn grant_edit_post_capability_for_changeset(
        caps: Vec<String>,
        cap: &str,
        post_type: Option<&str>,
    ) -> Vec<String> {
        if cap == "edit_post" && post_type == Some("customize_changeset") {
            // map_meta_cap( $post_type_obj->cap->edit_post ('customize'), $user_id ) -> ['edit_theme_options'].
            return vec!["edit_theme_options".to_owned()];
        }
        caps
    }
}

fn validate_redirect_simple(location: &str, fallback: &str, allowed_hosts: &[String]) -> String {
    let trimmed = location.trim();
    if trimmed.is_empty() {
        return fallback.to_owned();
    }
    if trimmed.starts_with('/') && !trimmed.starts_with("//") {
        return trimmed.to_owned();
    }
    let parsed = wp_parse_url(trimmed.as_bytes(), -1);
    let Value::Array(map) = parsed else {
        return fallback.to_owned();
    };
    let scheme = map.get(&key("scheme")).map(php_str).unwrap_or_default();
    let host = map.get(&key("host")).map(php_str).unwrap_or_default();
    if !scheme.is_empty() && scheme != "http" && scheme != "https" {
        return fallback.to_owned();
    }
    if !host.is_empty() && !allowed_hosts.iter().any(|h| h.eq_ignore_ascii_case(&host)) {
        return fallback.to_owned();
    }
    trimmed.to_owned()
}
