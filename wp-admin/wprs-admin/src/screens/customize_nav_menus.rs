//! Direct ports of:
//! - `wp-includes/customize/class-wp-customize-nav-menu-setting.php` (`WP_Customize_Nav_Menu_Setting`)
//! - `wp-includes/customize/class-wp-customize-nav-menu-item-setting.php` (`WP_Customize_Nav_Menu_Item_Setting`)

#![allow(dead_code)]

use super::nav_menu_api::{wp_delete_nav_menu, wp_get_nav_menu_object, wp_update_nav_menu_object};
use crate::Ctx;
use wprs_hooks::apply_filters;
use wprs_model::taxonomy_api::TaxonomyRegistry;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::QueryContext as _;

type Result<T> = std::result::Result<T, String>;

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn bytes(b: &[u8]) -> Value {
    Value::String(b.to_vec())
}

fn put(arr: &mut PhpArray, k: &str, v: Value) {
    arr.insert(key(k), v);
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn prop_str(v: &Value, name: &str) -> String {
    match v {
        Value::Object { properties, .. } | Value::Array(properties) => properties
            .get_bytes(name.as_bytes())
            .map(|x| lossy(&x.to_string_bytes()))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn prop_i64(v: &Value, name: &str) -> i64 {
    match v {
        Value::Object { properties, .. } | Value::Array(properties) => properties
            .get_bytes(name.as_bytes())
            .map_or(0, Value::to_int),
        _ => 0,
    }
}

fn wp_error(code: &str, message: &str) -> Value {
    let mut errors = PhpArray::new();
    let mut msgs = PhpArray::new();
    msgs.insert(Key::Int(0), text(message));
    put(&mut errors, code, Value::Array(msgs));
    let mut props = PhpArray::new();
    put(&mut props, "errors", Value::Array(errors));
    put(&mut props, "error_data", Value::Array(PhpArray::new()));
    Value::Object {
        class: "WP_Error".into(),
        properties: props,
    }
}

fn is_wp_error(v: &Value) -> bool {
    matches!(v, Value::Object { class, .. } if class == "WP_Error")
}

fn wp_error_code(v: &Value) -> Option<String> {
    if let Value::Object { class, properties } = v
        && class == "WP_Error"
        && let Some(Value::Array(errs)) = properties.get_bytes(b"errors")
        && let Some((k, _)) = errs.iter().next()
    {
        return Some(match k {
            Key::String(b) => lossy(b),
            Key::Int(n) => n.to_string(),
        });
    }
    None
}

fn parse_bracket_id(id: &str, prefix: &str) -> Option<i64> {
    let rest = id
        .strip_prefix(prefix)?
        .strip_prefix('[')?
        .strip_suffix(']')?;
    if rest.is_empty() {
        return None;
    }
    let bytes = rest.as_bytes();
    let digits = if bytes[0] == b'-' { &bytes[1..] } else { bytes };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    rest.parse::<i64>().ok()
}

fn sanitize_slug(ctx: &mut Ctx, name: &str) -> String {
    let s = wprs_formatting::slug::sanitize_title::<_, std::convert::Infallible>(
        ctx,
        name.as_bytes(),
        b"",
    )
    .unwrap_or_default();
    lossy(&s)
}

// ============================================================================
// 1. WP_Customize_Nav_Menu_Setting
// ============================================================================

/// `wp-includes/customize/class-wp-customize-nav-menu-setting.php`.
#[derive(Clone, Debug)]
pub struct WpCustomizeNavMenuSetting {
    pub id: String,
    pub term_id: i64,
    pub previous_term_id: Option<i64>,
    pub is_previewed: bool,
    pub original_value: Option<Value>,
    pub post_value: Option<Value>,
    pub is_updated: bool,
    pub update_status: Option<String>,
    pub update_error: Option<Value>,
    pub current_menus_sort_orderby: String,
    pub widget_nav_menu_updates: PhpArray,
}

impl WpCustomizeNavMenuSetting {
    pub const TAXONOMY: &'static str = "nav_menu";
    pub const TYPE: &'static str = "nav_menu";

    /// `WP_Customize_Nav_Menu_Setting::__construct( $manager, $id, $args )`.
    pub fn new(id: &str) -> Result<Self> {
        let Some(term_id) = parse_bracket_id(id, "nav_menu") else {
            return Err(format!("Illegal widget setting ID: {id}"));
        };
        Ok(Self {
            id: id.to_string(),
            term_id,
            previous_term_id: None,
            is_previewed: false,
            original_value: None,
            post_value: None,
            is_updated: false,
            update_status: None,
            update_error: None,
            current_menus_sort_orderby: "name".to_string(),
            widget_nav_menu_updates: PhpArray::new(),
        })
    }

    pub fn default_value() -> PhpArray {
        let mut d = PhpArray::new();
        put(&mut d, "name", text(""));
        put(&mut d, "description", text(""));
        put(&mut d, "parent", Value::Int(0));
        put(&mut d, "auto_add", Value::Bool(false));
        d
    }

    /// `WP_Customize_Nav_Menu_Setting::value()`.
    pub fn value(&self, ctx: &mut Ctx) -> Result<Value> {
        if self.is_previewed {
            if let Some(pv) = &self.post_value {
                return Ok(pv.clone());
            }
            return Ok(self
                .original_value
                .clone()
                .unwrap_or_else(|| Value::Array(Self::default_value())));
        }
        if self.term_id > 0 {
            let term = wp_get_nav_menu_object(ctx, &Value::Int(self.term_id))?;
            if term.to_bool() {
                let mut val = PhpArray::new();
                put(&mut val, "name", text(&prop_str(&term, "name")));
                put(
                    &mut val,
                    "description",
                    text(&prop_str(&term, "description")),
                );
                put(&mut val, "parent", Value::Int(prop_i64(&term, "parent")));
                let opt =
                    wprs_options::get(ctx, "nav_menu_options", Some(Value::Array(PhpArray::new())))
                        .map_err(|e| format!("{e:?}"))?;
                let auto_add = match opt {
                    Value::Array(a) => match a.get_bytes(b"auto_add") {
                        Some(Value::Array(ids)) => {
                            ids.iter().any(|(_, v)| *v == Value::Int(self.term_id))
                        }
                        _ => false,
                    },
                    _ => false,
                };
                put(&mut val, "auto_add", Value::Bool(auto_add));
                return Ok(Value::Array(val));
            }
        }
        Ok(Value::Array(Self::default_value()))
    }

    /// `WP_Customize_Nav_Menu_Setting::preview()`.
    pub fn preview(&mut self, ctx: &mut Ctx) -> Result<bool> {
        if self.is_previewed {
            return Ok(false);
        }
        let is_placeholder = self.term_id < 0;
        let is_dirty = self.post_value.is_some();
        if !is_placeholder && !is_dirty {
            return Ok(false);
        }
        self.original_value = Some(self.value(ctx)?);
        self.is_previewed = true;
        Ok(true)
    }

    /// `WP_Customize_Nav_Menu_Setting::filter_wp_get_nav_menus( $menus, $args )`.
    pub fn filter_wp_get_nav_menus(
        &self,
        ctx: &mut Ctx,
        menus: &PhpArray,
        args: &PhpArray,
    ) -> Result<PhpArray> {
        let setting_val = self.value(ctx)?;
        let is_delete = setting_val == Value::Bool(false);
        let mut list: Vec<Value> = menus.iter().map(|(_, v)| v.clone()).collect();
        let idx = list.iter().position(|m| {
            let tid = prop_i64(m, "term_id");
            tid == self.term_id || self.previous_term_id.is_some_and(|p| p == tid)
        });

        if is_delete {
            if let Some(i) = idx {
                list.remove(i);
            }
        } else if let Value::Array(sv) = &setting_val {
            let menu_obj = self.build_preview_menu_object(ctx, sv);
            if let Some(i) = idx {
                list[i] = menu_obj;
            } else {
                list.push(menu_obj);
            }
        }

        if !is_delete && let Some(ob_val) = args.get_bytes(b"orderby") {
            let ob = lossy(&ob_val.to_string_bytes());
            if !ob.is_empty() {
                list.sort_by_key(|a| prop_str(a, &ob));
            }
        }

        let mut out = PhpArray::new();
        for (i, m) in list.into_iter().enumerate() {
            out.insert(Key::Int(i as i64), m);
        }
        Ok(out)
    }

    /// `WP_Customize_Nav_Menu_Setting::_sort_menus_by_orderby( $menu1, $menu2 )`.
    pub fn sort_menus_by_orderby(&self, menu1: &Value, menu2: &Value) -> i64 {
        let k = &self.current_menus_sort_orderby;
        match prop_str(menu1, k).cmp(&prop_str(menu2, k)) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        }
    }

    fn build_preview_menu_object(&self, ctx: &mut Ctx, sv: &PhpArray) -> Value {
        let name = sv
            .get_bytes(b"name")
            .map(|v| lossy(&v.to_string_bytes()))
            .unwrap_or_default();
        let mut props = PhpArray::new();
        put(&mut props, "term_id", Value::Int(self.term_id));
        put(&mut props, "term_taxonomy_id", Value::Int(self.term_id));
        put(&mut props, "slug", text(&sanitize_slug(ctx, &name)));
        put(&mut props, "count", Value::Int(0));
        put(&mut props, "term_group", Value::Int(0));
        put(&mut props, "taxonomy", text(Self::TAXONOMY));
        put(&mut props, "filter", text("raw"));
        for (k, v) in sv.iter() {
            props.insert(k.clone(), v.clone());
        }
        Value::Object {
            class: "stdClass".into(),
            properties: props,
        }
    }

    /// `WP_Customize_Nav_Menu_Setting::filter_wp_get_nav_menu_object( $menu_obj, $menu_id )`.
    pub fn filter_wp_get_nav_menu_object(
        &self,
        ctx: &mut Ctx,
        menu_obj: Value,
        menu_id: &Value,
    ) -> Result<Value> {
        let Value::Int(mid) = menu_id else {
            return Ok(menu_obj);
        };
        if *mid != self.term_id {
            return Ok(menu_obj);
        }
        let setting_val = self.value(ctx)?;
        if setting_val == Value::Bool(false) {
            return Ok(Value::Bool(false));
        }
        if setting_val == Value::Null {
            return Ok(menu_obj);
        }
        if let Value::Array(sv) = &setting_val {
            return Ok(self.build_preview_menu_object(ctx, sv));
        }
        Ok(menu_obj)
    }

    /// `WP_Customize_Nav_Menu_Setting::filter_nav_menu_options( $nav_menu_options )`.
    pub fn filter_nav_menu_options(
        &self,
        ctx: &mut Ctx,
        nav_menu_options: &PhpArray,
    ) -> Result<PhpArray> {
        let menu = self.value(ctx)?;
        let auto_add = match &menu {
            Value::Bool(false) => false,
            Value::Array(a) => a.get_bytes(b"auto_add").is_some_and(Value::to_bool),
            _ => false,
        };
        Ok(self.filter_nav_menu_options_value(nav_menu_options, self.term_id, auto_add))
    }

    /// `WP_Customize_Nav_Menu_Setting::filter_nav_menu_options_value( $nav_menu_options, $menu_id, $auto_add )`.
    pub fn filter_nav_menu_options_value(
        &self,
        nav_menu_options: &PhpArray,
        menu_id: i64,
        auto_add: bool,
    ) -> PhpArray {
        let mut opts = nav_menu_options.clone();
        let mut ids: Vec<Value> = match opts.get_bytes(b"auto_add") {
            Some(Value::Array(a)) => a.iter().map(|(_, v)| v.clone()).collect(),
            _ => Vec::new(),
        };
        let pos = ids.iter().position(|v| *v == Value::Int(menu_id));
        if auto_add && pos.is_none() {
            ids.push(Value::Int(self.term_id));
        } else if !auto_add && let Some(i) = pos {
            ids.remove(i);
        }
        let mut new_ids = PhpArray::new();
        for (i, v) in ids.into_iter().enumerate() {
            new_ids.insert(Key::Int(i as i64), v);
        }
        put(&mut opts, "auto_add", Value::Array(new_ids));
        opts
    }

    /// `WP_Customize_Nav_Menu_Setting::sanitize( $value )`.
    pub fn sanitize(&self, ctx: &mut Ctx, value: &Value) -> Result<Value> {
        if *value == Value::Bool(false) {
            return Ok(Value::Bool(false));
        }
        let Value::Array(arr) = value else {
            return Ok(Value::Null);
        };
        let mut merged = Self::default_value();
        for k_name in ["name", "description", "parent", "auto_add"] {
            if let Some(v) = arr.get_bytes(k_name.as_bytes()) {
                put(&mut merged, k_name, v.clone());
            }
        }
        let raw_name = merged
            .get_bytes(b"name")
            .cloned()
            .unwrap_or_else(|| text(""));
        let esc_name = crate::login::esc_html(ctx, &raw_name.to_string_bytes())?;
        let mut name_str = lossy(&esc_name).trim().to_string();
        if name_str.is_empty() {
            name_str = "(unnamed)".to_string();
        }
        put(&mut merged, "name", text(&name_str));

        let raw_desc = merged
            .get_bytes(b"description")
            .cloned()
            .unwrap_or_else(|| text(""));
        let desc = wprs_formatting::text::sanitize_text_field(ctx, raw_desc)
            .map_err(|e| format!("{e:?}"))?;
        put(&mut merged, "description", desc);

        let parent = merged.get_bytes(b"parent").map_or(0, Value::to_int).max(0);
        put(&mut merged, "parent", Value::Int(parent));

        let auto_add = merged.get_bytes(b"auto_add").is_some_and(Value::to_bool);
        put(&mut merged, "auto_add", Value::Bool(auto_add));

        let self_obj = Value::Object {
            class: "WP_Customize_Nav_Menu_Setting".into(),
            properties: PhpArray::new(),
        };
        Ok(apply_filters(
            ctx,
            &format!("customize_sanitize_{}", self.id),
            Value::Array(merged),
            &[self_obj],
        ))
    }

    /// `WP_Customize_Nav_Menu_Setting::update( $value )`.
    pub fn update(&mut self, ctx: &mut Ctx, value: &Value) -> Result<bool> {
        if self.is_updated {
            return Ok(self.update_status.as_deref() != Some("error"));
        }
        self.is_updated = true;
        let is_placeholder = self.term_id < 0;
        let is_delete = *value == Value::Bool(false);
        let mut auto_add_opt: Option<bool> = None;

        if is_delete {
            if is_placeholder {
                self.update_status = Some("deleted".to_string());
            } else {
                let r = wp_delete_nav_menu(ctx, &Value::Int(self.term_id))?;
                if is_wp_error(&r) {
                    self.update_status = Some("error".to_string());
                    self.update_error = Some(r);
                } else {
                    self.update_status = Some("deleted".to_string());
                    auto_add_opt = Some(false);
                }
            }
        } else if let Value::Array(val) = value {
            let mut menu_data = PhpArray::new();
            if let Some(d) = val.get_bytes(b"description") {
                put(&mut menu_data, "description", d.clone());
            }
            if let Some(p) = val.get_bytes(b"parent") {
                put(&mut menu_data, "parent", p.clone());
            }
            let original_name = val
                .get_bytes(b"name")
                .map(|v| lossy(&v.to_string_bytes()))
                .unwrap_or_default();
            put(&mut menu_data, "menu-name", text(&original_name));

            let menu_id = if is_placeholder { 0 } else { self.term_id };
            let mut r = wp_update_nav_menu_object(ctx, menu_id, &menu_data)?;
            let mut suffix = 1i64;
            while wp_error_code(&r).as_deref() == Some("menu_exists") {
                suffix += 1;
                put(
                    &mut menu_data,
                    "menu-name",
                    text(&format!("{original_name} ({suffix})")),
                );
                r = wp_update_nav_menu_object(ctx, menu_id, &menu_data)?;
            }
            if is_wp_error(&r) {
                self.update_status = Some("error".to_string());
                self.update_error = Some(r);
            } else {
                if is_placeholder {
                    self.previous_term_id = Some(self.term_id);
                    self.term_id = r.to_int();
                    self.update_status = Some("inserted".to_string());
                } else {
                    self.update_status = Some("updated".to_string());
                }
                auto_add_opt = Some(val.get_bytes(b"auto_add").is_some_and(Value::to_bool));
            }
        }

        if let Some(aa) = auto_add_opt {
            let cur = match wprs_options::get(
                ctx,
                "nav_menu_options",
                Some(Value::Array(PhpArray::new())),
            )
            .map_err(|e| format!("{e:?}"))?
            {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let updated_opts = self.filter_nav_menu_options_value(&cur, self.term_id, aa);
            wprs_options::update(
                ctx,
                "nav_menu_options",
                Value::Array(updated_opts),
                &Value::Null,
            )
            .map_err(|e| format!("{e:?}"))?;
        }
        Ok(self.update_status.as_deref() != Some("error"))
    }

    /// `WP_Customize_Nav_Menu_Setting::amend_customize_save_response( $data )`.
    pub fn amend_customize_save_response(
        &mut self,
        ctx: &mut Ctx,
        data: &PhpArray,
    ) -> Result<PhpArray> {
        let mut out = data.clone();
        let mut updates = match out.get_bytes(b"nav_menu_updates") {
            Some(Value::Array(a)) => a.clone(),
            _ => PhpArray::new(),
        };
        let next_idx = updates.iter().count() as i64;
        let saved_value = if self.update_status.as_deref() == Some("deleted") {
            Value::Null
        } else {
            self.value(ctx)?
        };
        let mut entry = PhpArray::new();
        put(&mut entry, "term_id", Value::Int(self.term_id));
        put(
            &mut entry,
            "previous_term_id",
            self.previous_term_id.map_or(Value::Null, Value::Int),
        );
        put(
            &mut entry,
            "error",
            self.update_error
                .as_ref()
                .and_then(wp_error_code)
                .map_or(Value::Null, |c| text(&c)),
        );
        put(
            &mut entry,
            "status",
            self.update_status.as_deref().map_or(Value::Null, text),
        );
        put(&mut entry, "saved_value", saved_value);
        updates.insert(Key::Int(next_idx), Value::Array(entry));
        put(&mut out, "nav_menu_updates", Value::Array(updates));

        let mut wupdates = match out.get_bytes(b"widget_nav_menu_updates") {
            Some(Value::Array(a)) => a.clone(),
            _ => PhpArray::new(),
        };
        for (k, v) in self.widget_nav_menu_updates.iter() {
            wupdates.insert(k.clone(), v.clone());
        }
        self.widget_nav_menu_updates = PhpArray::new();
        put(&mut out, "widget_nav_menu_updates", Value::Array(wupdates));
        Ok(out)
    }
}

// ============================================================================
// 2. WP_Customize_Nav_Menu_Item_Setting
// ============================================================================

/// `wp-includes/customize/class-wp-customize-nav-menu-item-setting.php`.
#[derive(Clone, Debug)]
pub struct WpCustomizeNavMenuItemSetting {
    pub id: String,
    pub post_id: i64,
    pub previous_post_id: Option<i64>,
    pub original_nav_menu_term_id: i64,
    pub cached_value: Option<Value>,
    pub is_previewed: bool,
    pub original_value: Option<Value>,
    pub post_value: Option<Value>,
    pub is_updated: bool,
    pub update_status: Option<String>,
    pub update_error: Option<Value>,
}

impl WpCustomizeNavMenuItemSetting {
    pub const POST_TYPE: &'static str = "nav_menu_item";
    pub const TYPE: &'static str = "nav_menu_item";

    /// `WP_Customize_Nav_Menu_Item_Setting::__construct( $manager, $id, $args )`.
    pub fn new(id: &str, initial_value: Option<PhpArray>) -> Result<Self> {
        let Some(post_id) = parse_bracket_id(id, "nav_menu_item") else {
            return Err(format!("Illegal widget setting ID: {id}"));
        };
        let mut s = Self {
            id: id.to_string(),
            post_id,
            previous_post_id: None,
            original_nav_menu_term_id: 0,
            cached_value: initial_value.map(Value::Array),
            is_previewed: false,
            original_value: None,
            post_value: None,
            is_updated: false,
            update_status: None,
            update_error: None,
        };
        if s.cached_value.is_some() {
            s.populate_value();
        }
        Ok(s)
    }

    pub fn default_value() -> PhpArray {
        let mut d = PhpArray::new();
        put(&mut d, "object_id", Value::Int(0));
        put(&mut d, "object", text(""));
        put(&mut d, "menu_item_parent", Value::Int(0));
        put(&mut d, "position", Value::Int(0));
        put(&mut d, "type", text("custom"));
        put(&mut d, "title", text(""));
        put(&mut d, "url", text(""));
        put(&mut d, "target", text(""));
        put(&mut d, "attr_title", text(""));
        put(&mut d, "description", text(""));
        put(&mut d, "classes", text(""));
        put(&mut d, "xfn", text(""));
        put(&mut d, "status", text("publish"));
        put(&mut d, "nav_menu_term_id", Value::Int(0));
        put(&mut d, "_invalid", Value::Bool(false));
        d
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::flush_cached_value( $menu_id, $menu_item_id )`.
    pub fn flush_cached_value(&mut self, _menu_id: i64, menu_item_id: i64) {
        if menu_item_id == self.post_id {
            self.cached_value = None;
        }
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::populate_value()`.
    pub fn populate_value(&mut self) {
        let Some(Value::Array(ref mut val)) = self.cached_value else {
            return;
        };
        if let Some(mo) = val.remove(&key("menu_order")) {
            put(val, "position", mo);
        }
        if let Some(ps) = val.remove(&key("post_status")) {
            put(val, "status", ps);
        }
        for k_name in ["object_id", "menu_item_parent", "nav_menu_term_id"] {
            if let Some(v) = val.get_bytes(k_name.as_bytes()).cloned() {
                put(val, k_name, Value::Int(v.to_int()));
            }
        }
        for k_name in ["classes", "xfn"] {
            if let Some(Value::Array(arr)) = val.get_bytes(k_name.as_bytes()).cloned() {
                let joined: Vec<String> = arr
                    .iter()
                    .map(|(_, v)| lossy(&v.to_string_bytes()))
                    .collect();
                put(val, k_name, text(&joined.join(" ")));
            }
        }
        if val.get_bytes(b"title").is_none() {
            put(val, "title", text(""));
        }
        if val.get_bytes(b"_invalid").is_none() {
            let item_type = val
                .get_bytes(b"type")
                .map(|v| lossy(&v.to_string_bytes()))
                .unwrap_or_default();
            let obj = val
                .get_bytes(b"object")
                .map(|v| lossy(&v.to_string_bytes()))
                .unwrap_or_default();
            let known_invalid = ((item_type == "post_type" || item_type == "post_type_archive")
                && !wprs_model::registry::POST_TYPES
                    .iter()
                    .any(|p| p.name == obj))
                || (item_type == "taxonomy"
                    && !matches!(
                        obj.as_str(),
                        "category" | "post_tag" | "nav_menu" | "link_category"
                    ));
            put(val, "_invalid", Value::Bool(known_invalid));
        }
        for irrelevant in [
            "ID",
            "comment_count",
            "comment_status",
            "db_id",
            "filter",
            "guid",
            "ping_status",
            "pinged",
            "post_author",
            "post_content",
            "post_content_filtered",
            "post_date",
            "post_date_gmt",
            "post_excerpt",
            "post_mime_type",
            "post_modified",
            "post_modified_gmt",
            "post_name",
            "post_parent",
            "post_password",
            "post_title",
            "post_type",
            "to_ping",
        ] {
            val.remove(&key(irrelevant));
        }
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::get_type_label( $item )`.
    pub fn get_type_label(&self, reg: &TaxonomyRegistry, item: &Value) -> String {
        let ty = prop_str(item, "type");
        let obj = prop_str(item, "object");
        match ty.as_str() {
            "post_type" => match obj.as_str() {
                "post" => "Post".to_string(),
                "page" => "Page".to_string(),
                "attachment" => "Media".to_string(),
                _ => obj,
            },
            "taxonomy" => {
                if let Some(tax) = reg.get(obj.as_bytes())
                    && let Some(sn) = tax.labels.get_bytes(b"singular_name")
                {
                    return lossy(&sn.to_string_bytes());
                }
                obj
            }
            "post_type_archive" => "Post Type Archive".to_string(),
            _ => "Custom Link".to_string(),
        }
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::get_original_title( $item )`.
    pub fn get_original_title(
        &self,
        ctx: &mut Ctx,
        reg: &TaxonomyRegistry,
        item: &Value,
    ) -> Result<String> {
        let ty = prop_str(item, "type");
        let obj = prop_str(item, "object");
        let obj_id = prop_i64(item, "object_id");
        if ty == "post_type" && obj_id != 0 {
            let p = ctx.table_prefix();
            let rows = ctx
                .query_rows(&format!(
                    "SELECT ID, post_title FROM {p}posts WHERE ID = {obj_id} LIMIT 1"
                ))
                .map_err(|e| e.to_string())?;
            if let Some(row) = rows.first() {
                let raw_title = wprs_feeds::content::field(row, "post_title");
                let filtered =
                    apply_filters(ctx, "the_title", bytes(&raw_title), &[Value::Int(obj_id)]);
                let t = lossy(&filtered.to_string_bytes());
                if t.is_empty() {
                    return Ok(format!("#{obj_id} (no title)"));
                }
                return Ok(t);
            }
        } else if ty == "taxonomy" && obj_id != 0 {
            let term = wprs_query::taxonomy_functions::get_term(
                ctx,
                reg,
                &Value::Int(obj_id),
                obj.as_bytes(),
                wprs_query::taxonomy_functions::Output::Object,
                b"raw",
            )
            .map_err(|e| format!("{e:?}"))?;
            if !is_wp_error(&term) && term.to_bool() {
                return Ok(prop_str(&term, "name"));
            }
        } else if ty == "post_type_archive" && obj == "post" {
            return Ok("Post Archives".to_string());
        }
        Ok(String::new())
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::value()`.
    pub fn value(&mut self, ctx: &mut Ctx, reg: &TaxonomyRegistry) -> Result<Value> {
        let mut val = if self.is_previewed {
            if let Some(pv) = &self.post_value {
                pv.clone()
            } else {
                self.original_value
                    .clone()
                    .unwrap_or_else(|| Value::Array(Self::default_value()))
            }
        } else if let Some(cv) = &self.cached_value {
            cv.clone()
        } else {
            self.cached_value = Some(Value::Array(Self::default_value()));
            self.populate_value();
            self.cached_value.clone().unwrap_or(Value::Null)
        };

        if let Value::Array(ref mut arr) = val {
            let snapshot = Value::Array(arr.clone());
            let type_label = self.get_type_label(reg, &snapshot);
            let orig_title = self.get_original_title(ctx, reg, &snapshot)?;
            put(arr, "type_label", text(&type_label));
            put(arr, "original_title", text(&orig_title));
        }
        Ok(val)
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::js_value()`.
    pub fn js_value(&mut self, ctx: &mut Ctx, reg: &TaxonomyRegistry) -> Result<Value> {
        let mut val = self.value(ctx, reg)?;
        if let Value::Array(ref mut arr) = val
            && let Some(orig) = arr.get_bytes(b"original_title").cloned()
        {
            let decoded =
                wprs_formatting::html401::html_entity_decode_quotes(&orig.to_string_bytes());
            put(arr, "original_title", bytes(&decoded));
        }
        Ok(val)
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::preview()`.
    pub fn preview(&mut self, ctx: &mut Ctx, reg: &TaxonomyRegistry) -> Result<bool> {
        if self.is_previewed {
            return Ok(false);
        }
        let is_placeholder = self.post_id < 0;
        let is_dirty = self.post_value.is_some();
        if !is_placeholder && !is_dirty {
            return Ok(false);
        }
        let orig = self.value(ctx, reg)?;
        self.original_nav_menu_term_id = prop_i64(&orig, "nav_menu_term_id");
        self.original_value = Some(orig);
        self.is_previewed = true;
        Ok(true)
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::value_as_wp_post_nav_menu_item()`.
    pub fn value_as_wp_post_nav_menu_item(
        &mut self,
        ctx: &mut Ctx,
        reg: &TaxonomyRegistry,
    ) -> Result<Value> {
        let val = self.value(ctx, reg)?;
        let Value::Array(mut item) = val else {
            return Ok(Value::Null);
        };
        item.remove(&key("nav_menu_term_id"));
        let status = item
            .remove(&key("status"))
            .unwrap_or_else(|| text("publish"));
        put(&mut item, "post_status", status);
        put(&mut item, "post_type", text("nav_menu_item"));
        let pos = item.remove(&key("position")).unwrap_or(Value::Int(0));
        put(&mut item, "menu_order", pos);

        let title_str = item
            .get_bytes(b"title")
            .map(|v| lossy(&v.to_string_bytes()))
            .unwrap_or_default();
        let orig_str = item
            .get_bytes(b"original_title")
            .map(|v| lossy(&v.to_string_bytes()))
            .unwrap_or_default();
        let effective_title = if title_str.is_empty() && !orig_str.is_empty() {
            put(&mut item, "title", text(&orig_str));
            orig_str
        } else {
            title_str
        };
        if !effective_title.is_empty() {
            put(&mut item, "post_title", text(&effective_title));
        }

        if let Some(cls) = item.get_bytes(b"classes").cloned()
            && !matches!(cls, Value::Array(_))
        {
            let cls_str = lossy(&cls.to_string_bytes());
            let mut cls_arr = PhpArray::new();
            for (i, part) in cls_str.split(' ').enumerate() {
                cls_arr.insert(Key::Int(i as i64), text(part));
            }
            put(&mut item, "classes", Value::Array(cls_arr));
        }

        put(&mut item, "ID", Value::Int(self.post_id));
        put(&mut item, "db_id", Value::Int(self.post_id));

        let attr_title = item
            .get_bytes(b"attr_title")
            .cloned()
            .unwrap_or_else(|| text(""));
        let attr_title = apply_filters(ctx, "nav_menu_attr_title", attr_title, &[]);
        put(&mut item, "attr_title", attr_title);

        let desc = item
            .get_bytes(b"description")
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        let trimmed = wprs_formatting::chars::wp_trim_words(ctx, &desc, 200, None)
            .map_err(|e| format!("{e:?}"))?;
        let desc_f = apply_filters(ctx, "nav_menu_description", bytes(&trimmed), &[]);
        put(&mut item, "description", desc_f);

        let post_obj = Value::Object {
            class: "WP_Post".into(),
            properties: item,
        };
        Ok(apply_filters(ctx, "wp_setup_nav_menu_item", post_obj, &[]))
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::filter_wp_get_nav_menu_items( $items, $menu, $args )`.
    pub fn filter_wp_get_nav_menu_items(
        &mut self,
        ctx: &mut Ctx,
        reg: &TaxonomyRegistry,
        items: &PhpArray,
        menu_term_id: i64,
    ) -> Result<PhpArray> {
        let this_item = self.value(ctx, reg)?;
        let current_menu_id = match &this_item {
            Value::Array(a) => a.get_bytes(b"nav_menu_term_id").map(Value::to_int),
            _ => None,
        };
        let should_filter =
            menu_term_id == self.original_nav_menu_term_id || current_menu_id == Some(menu_term_id);
        if !should_filter {
            return Ok(items.clone());
        }

        let is_invalid = match &this_item {
            Value::Array(a) => a.get_bytes(b"_invalid") == Some(&Value::Bool(true)),
            _ => false,
        };
        let should_remove = this_item == Value::Bool(false)
            || is_invalid
            || (self.original_nav_menu_term_id == menu_term_id
                && current_menu_id != Some(self.original_nav_menu_term_id));
        if should_remove {
            let mut out = PhpArray::new();
            let mut idx = 0i64;
            for (_, it) in items.iter() {
                if prop_i64(it, "db_id") != self.post_id {
                    out.insert(Key::Int(idx), it.clone());
                    idx += 1;
                }
            }
            return Ok(out);
        }

        let mut list: Vec<Value> = items.iter().map(|(_, v)| v.clone()).collect();
        if matches!(this_item, Value::Array(_)) && current_menu_id == Some(menu_term_id) {
            let post_item = self.value_as_wp_post_nav_menu_item(ctx, reg)?;
            let mut mutated = false;
            for slot in &mut list {
                if prop_i64(slot, "db_id") == self.post_id {
                    *slot = post_item.clone();
                    mutated = true;
                }
            }
            if !mutated {
                list.push(post_item);
            }
        }
        let mut out = PhpArray::new();
        for (i, it) in list.into_iter().enumerate() {
            out.insert(Key::Int(i as i64), it);
        }
        Ok(out)
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::sort_wp_get_nav_menu_items( $items, $menu, $args )`.
    pub fn sort_wp_get_nav_menu_items(
        items: &PhpArray,
        output: &str,
        output_key: &str,
        is_admin: bool,
    ) -> PhpArray {
        let mut list: Vec<Value> = items
            .iter()
            .map(|(_, v)| v.clone())
            .filter(|it| is_admin || prop_i64(it, "_invalid") == 0)
            .collect();
        if output == "ARRAY_A" {
            list.sort_by_key(|it| prop_i64(it, output_key));
            for (idx, it) in list.iter_mut().enumerate() {
                if let Value::Object { properties, .. } | Value::Array(properties) = it {
                    put(properties, output_key, Value::Int(idx as i64 + 1));
                }
            }
        }
        let mut out = PhpArray::new();
        for (i, it) in list.into_iter().enumerate() {
            out.insert(Key::Int(i as i64), it);
        }
        out
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::sanitize( $value )`.
    pub fn sanitize(&self, ctx: &mut Ctx, value: &Value) -> Result<Value> {
        if *value == Value::Bool(false) {
            return Ok(Value::Bool(false));
        }
        let Value::Array(arr) = value else {
            return Ok(Value::Null);
        };
        let mut merged = Self::default_value();
        put(&mut merged, "original_title", text(""));
        for k_name in [
            "object_id",
            "object",
            "menu_item_parent",
            "position",
            "type",
            "title",
            "url",
            "target",
            "attr_title",
            "description",
            "classes",
            "xfn",
            "status",
            "original_title",
            "nav_menu_term_id",
            "_invalid",
        ] {
            if let Some(v) = arr.get_bytes(k_name.as_bytes()) {
                put(&mut merged, k_name, v.clone());
            }
        }

        for k_name in [
            "position",
            "object_id",
            "menu_item_parent",
            "nav_menu_term_id",
        ] {
            let n = merged.get_bytes(k_name.as_bytes()).map_or(0, Value::to_int);
            put(&mut merged, k_name, Value::Int(n));
        }
        for k_name in ["type", "object", "target"] {
            let raw = merged
                .get_bytes(k_name.as_bytes())
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            let sk = wprs_formatting::strings::sanitize_key(ctx, &raw);
            put(&mut merged, k_name, sk);
        }
        for k_name in ["xfn", "classes"] {
            let parts: Vec<Vec<u8>> = match merged.get_bytes(k_name.as_bytes()) {
                Some(Value::Array(a)) => a.iter().map(|(_, v)| v.to_string_bytes()).collect(),
                Some(other) => lossy(&other.to_string_bytes())
                    .split(' ')
                    .map(|p| p.as_bytes().to_vec())
                    .collect(),
                None => vec![Vec::new()],
            };
            let mut sanitized = Vec::with_capacity(parts.len());
            for p in parts {
                sanitized.push(super::page::sanitize_html_class(ctx, &p, "")?);
            }
            put(&mut merged, k_name, text(&sanitized.join(" ")));
        }

        for (field, hook) in [
            ("title", "title_save_pre"),
            ("attr_title", "excerpt_save_pre"),
            ("description", "content_save_pre"),
        ] {
            let cur = merged
                .get_bytes(field.as_bytes())
                .cloned()
                .unwrap_or_else(|| text(""));
            let filtered = apply_filters(ctx, hook, cur, &[]);
            put(&mut merged, field, filtered);
        }

        let url_raw = merged
            .get_bytes(b"url")
            .map(|v| lossy(&v.to_string_bytes()))
            .unwrap_or_default();
        if !url_raw.is_empty() {
            let clean = wprs_formatting::url::sanitize_url(ctx, text(&url_raw), Value::Null)
                .map_err(|e| format!("{e:?}"))?;
            let clean_str = lossy(&clean.to_string_bytes());
            if clean_str.is_empty() {
                return Ok(wp_error("invalid_url", "Invalid URL."));
            }
            put(&mut merged, "url", text(&clean_str));
        }

        let status = merged
            .get_bytes(b"status")
            .map(|v| lossy(&v.to_string_bytes()))
            .unwrap_or_default();
        if status != "publish" {
            put(&mut merged, "status", text("draft"));
        }

        let inv = merged.get_bytes(b"_invalid").is_some_and(Value::to_bool);
        put(&mut merged, "_invalid", Value::Bool(inv));

        let self_obj = Value::Object {
            class: "WP_Customize_Nav_Menu_Item_Setting".into(),
            properties: PhpArray::new(),
        };
        Ok(apply_filters(
            ctx,
            &format!("customize_sanitize_{}", self.id),
            Value::Array(merged),
            &[self_obj],
        ))
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::update( $value )`.
    pub fn update(&mut self, value: &Value, created_post_id: Option<i64>) -> bool {
        if self.is_updated {
            return self.update_status.as_deref() != Some("error");
        }
        self.is_updated = true;
        let is_placeholder = self.post_id < 0;
        let is_delete = *value == Value::Bool(false);
        self.cached_value = Some(value.clone());

        if is_delete {
            self.update_status = Some("deleted".to_string());
        } else if is_placeholder {
            self.previous_post_id = Some(self.post_id);
            if let Some(new_id) = created_post_id {
                self.post_id = new_id;
            }
            self.update_status = Some("inserted".to_string());
        } else {
            self.update_status = Some("updated".to_string());
        }
        self.update_status.as_deref() != Some("error")
    }

    /// `WP_Customize_Nav_Menu_Item_Setting::amend_customize_save_response( $data )`.
    pub fn amend_customize_save_response(&self, data: &PhpArray) -> PhpArray {
        let mut out = data.clone();
        let mut updates = match out.get_bytes(b"nav_menu_item_updates") {
            Some(Value::Array(a)) => a.clone(),
            _ => PhpArray::new(),
        };
        let next_idx = updates.iter().count() as i64;
        let mut entry = PhpArray::new();
        put(&mut entry, "post_id", Value::Int(self.post_id));
        put(
            &mut entry,
            "previous_post_id",
            self.previous_post_id.map_or(Value::Null, Value::Int),
        );
        put(
            &mut entry,
            "error",
            self.update_error
                .as_ref()
                .and_then(wp_error_code)
                .map_or(Value::Null, |c| text(&c)),
        );
        put(
            &mut entry,
            "status",
            self.update_status.as_deref().map_or(Value::Null, text),
        );
        updates.insert(Key::Int(next_idx), Value::Array(entry));
        put(&mut out, "nav_menu_item_updates", Value::Array(updates));
        out
    }
}
