//! Direct ports of:
//! - `wp-includes/customize/class-wp-customize-date-time-control.php` (`WP_Customize_Date_Time_Control`)
//! - `wp-includes/customize/class-wp-widget-form-customize-control.php` (`WP_Widget_Form_Customize_Control`)
//! - `wp-includes/customize/class-wp-widget-area-customize-control.php` (`WP_Widget_Area_Customize_Control`)
//! - `wp-includes/customize/class-wp-customize-sidebar-section.php` (`WP_Customize_Sidebar_Section`)
//! - `wp-includes/customize/class-wp-sidebar-block-editor-control.php` (`WP_Sidebar_Block_Editor_Control`)

#![allow(dead_code)]

use crate::Ctx;
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn put(arr: &mut PhpArray, k: &str, v: Value) {
    arr.insert(key(k), v);
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn esc_attr_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            _ => out.push(ch),
        }
    }
    out
}

// ============================================================================
// 1. WP_Customize_Date_Time_Control
// ============================================================================

/// `wp-includes/customize/class-wp-customize-date-time-control.php`.
#[derive(Clone, Debug)]
pub struct WpCustomizeDateTimeControl {
    pub id: String,
    pub control_type: String,
    pub min_year: i64,
    pub max_year: i64,
    pub allow_past_date: bool,
    pub include_time: bool,
    pub twelve_hour_format: bool,
}

impl WpCustomizeDateTimeControl {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            control_type: "date_time".to_string(),
            min_year: 1000,
            max_year: 9999,
            allow_past_date: true,
            include_time: true,
            twelve_hour_format: true,
        }
    }

    /// `WP_Customize_Date_Time_Control::json()`.
    pub fn json(&self) -> PhpArray {
        let mut out = PhpArray::new();
        put(&mut out, "type", text(&self.control_type));
        put(&mut out, "maxYear", Value::Int(self.max_year));
        put(&mut out, "minYear", Value::Int(self.min_year));
        put(&mut out, "allowPastDate", Value::Bool(self.allow_past_date));
        put(
            &mut out,
            "twelveHourFormat",
            Value::Bool(self.twelve_hour_format),
        );
        put(&mut out, "includeTime", Value::Bool(self.include_time));
        out
    }

    /// `WP_Customize_Date_Time_Control::get_month_choices()`.
    pub fn get_month_choices(&self) -> PhpArray {
        const ABBREVS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let mut months = PhpArray::new();
        for (idx, abbr) in ABBREVS.iter().enumerate() {
            let i = (idx + 1) as i64;
            let mut m = PhpArray::new();
            put(&mut m, "text", text(&format!("{i}-{abbr}")));
            put(&mut m, "value", Value::Int(i));
            months.insert(Key::Int(i), Value::Array(m));
        }
        let mut out = PhpArray::new();
        put(&mut out, "month_choices", Value::Array(months));
        out
    }

    /// `WP_Customize_Date_Time_Control::format_gmt_offset( $offset )`.
    pub fn format_gmt_offset(offset: f64) -> String {
        let num_str = if offset.fract() == 0.0 {
            format!("{}", offset as i64)
        } else {
            format!("{offset}")
        };
        let formatted = if offset >= 0.0 {
            format!("+{num_str}")
        } else {
            num_str
        };
        formatted
            .replace(".25", ":15")
            .replace(".5", ":30")
            .replace(".75", ":45")
    }

    /// `WP_Customize_Date_Time_Control::get_timezone_info()`.
    pub fn get_timezone_info(&self, ctx: &mut Ctx) -> PhpArray {
        let tz_string = wprs_options::get(ctx, "timezone_string", None)
            .map(|v| lossy(&v.to_string_bytes()))
            .unwrap_or_default();
        let mut out = PhpArray::new();
        if !tz_string.is_empty() {
            let tz_name = tz_string.replace('_', " ");
            let abbr = if tz_string == "UTC" { "UTC" } else { &tz_name };
            let formatted = Self::format_gmt_offset(0.0);
            put(&mut out, "abbr", text(abbr));
            put(
                &mut out,
                "description",
                text(&format!(
                    "Your timezone is set to {tz_name} (<abbr>{abbr}</abbr>), currently <abbr>UTC</abbr>{formatted} (Coordinated Universal Time {formatted})."
                )),
            );
        } else {
            let gmt_offset = wprs_options::get(ctx, "gmt_offset", None)
                .map(|v| v.to_int())
                .unwrap_or(0) as f64;
            let formatted = Self::format_gmt_offset(gmt_offset);
            put(
                &mut out,
                "description",
                text(&format!(
                    "Your timezone is set to <abbr>UTC</abbr>{formatted} (Coordinated Universal Time {formatted})."
                )),
            );
        }
        out
    }
}

// ============================================================================
// 2. WP_Widget_Form_Customize_Control
// ============================================================================

/// `wp-includes/customize/class-wp-widget-form-customize-control.php`.
#[derive(Clone, Debug)]
pub struct WpWidgetFormCustomizeControl {
    pub id: String,
    pub control_type: String,
    pub widget_id: String,
    pub widget_id_base: String,
    pub sidebar_id: String,
    pub is_new: bool,
    pub width: i64,
    pub height: i64,
    pub is_wide: bool,
    pub json: PhpArray,
}

impl WpWidgetFormCustomizeControl {
    pub fn new(id: &str, widget_id: &str, widget_id_base: &str, sidebar_id: &str) -> Self {
        Self {
            id: id.to_string(),
            control_type: "widget_form".to_string(),
            widget_id: widget_id.to_string(),
            widget_id_base: widget_id_base.to_string(),
            sidebar_id: sidebar_id.to_string(),
            is_new: false,
            width: 250,
            height: 200,
            is_wide: false,
            json: PhpArray::new(),
        }
    }

    /// `WP_Widget_Form_Customize_Control::to_json()`.
    #[allow(clippy::wrong_self_convention)]
    pub fn to_json(&mut self, widget_control: &str, widget_content: &str) {
        put(&mut self.json, "type", text(&self.control_type));
        put(&mut self.json, "widget_id", text(&self.widget_id));
        put(&mut self.json, "widget_id_base", text(&self.widget_id_base));
        put(&mut self.json, "sidebar_id", text(&self.sidebar_id));
        put(&mut self.json, "width", Value::Int(self.width));
        put(&mut self.json, "height", Value::Int(self.height));
        put(&mut self.json, "is_wide", Value::Bool(self.is_wide));
        put(&mut self.json, "widget_control", text(widget_control));
        put(&mut self.json, "widget_content", text(widget_content));
    }

    /// `WP_Widget_Form_Customize_Control::render_content()`.
    pub fn render_content(&self) -> &'static str {
        ""
    }

    /// `WP_Widget_Form_Customize_Control::active_callback()`.
    pub fn active_callback<F: Fn(&str) -> bool>(&self, is_widget_rendered: F) -> bool {
        is_widget_rendered(&self.widget_id)
    }
}

// ============================================================================
// 3. WP_Widget_Area_Customize_Control
// ============================================================================

/// `wp-includes/customize/class-wp-widget-area-customize-control.php`.
#[derive(Clone, Debug)]
pub struct WpWidgetAreaCustomizeControl {
    pub id: String,
    pub control_type: String,
    pub sidebar_id: String,
    pub json: PhpArray,
}

impl WpWidgetAreaCustomizeControl {
    pub fn new(id: &str, sidebar_id: &str) -> Self {
        Self {
            id: id.to_string(),
            control_type: "sidebar_widgets".to_string(),
            sidebar_id: sidebar_id.to_string(),
            json: PhpArray::new(),
        }
    }

    /// `WP_Widget_Area_Customize_Control::to_json()`.
    #[allow(clippy::wrong_self_convention)]
    pub fn to_json(&mut self) {
        put(&mut self.json, "type", text(&self.control_type));
        put(&mut self.json, "sidebar_id", text(&self.sidebar_id));
    }

    /// `WP_Widget_Area_Customize_Control::render_content()`.
    pub fn render_content(&self) -> String {
        let dom_id = format!(
            "reorder-widgets-desc-{}",
            self.id.replace('[', "-").replace(']', "")
        );
        let esc_id = esc_attr_str(&dom_id);
        format!(
            "\t\t<button type=\"button\" class=\"button add-new-widget\" aria-expanded=\"false\" aria-controls=\"available-widgets\">\n\t\t\tAdd a Widget\t\t</button>\n\t\t<button type=\"button\" class=\"button-link reorder-toggle\" aria-label=\"Reorder widgets\" aria-describedby=\"{esc_id}\">\n\t\t\t<span class=\"reorder\">Reorder</span>\n\t\t\t<span class=\"reorder-done\">Done</span>\n\t\t</button>\n\t\t<p class=\"screen-reader-text\" id=\"{esc_id}\">\n\t\t\tWhen in reorder mode, additional controls to reorder widgets will be available in the widgets list above.\t\t</p>\n"
        )
    }
}

// ============================================================================
// 4. WP_Customize_Sidebar_Section
// ============================================================================

/// `wp-includes/customize/class-wp-customize-sidebar-section.php`.
#[derive(Clone, Debug)]
pub struct WpCustomizeSidebarSection {
    pub id: String,
    pub section_type: String,
    pub sidebar_id: String,
}

impl WpCustomizeSidebarSection {
    pub fn new(id: &str, sidebar_id: &str) -> Self {
        Self {
            id: id.to_string(),
            section_type: "sidebar".to_string(),
            sidebar_id: sidebar_id.to_string(),
        }
    }

    /// `WP_Customize_Sidebar_Section::json()`.
    pub fn json(&self) -> PhpArray {
        let mut out = PhpArray::new();
        put(&mut out, "type", text(&self.section_type));
        put(&mut out, "sidebarId", text(&self.sidebar_id));
        out
    }

    /// `WP_Customize_Sidebar_Section::active_callback()`.
    pub fn active_callback<F: Fn(&str) -> bool>(&self, is_sidebar_rendered: F) -> bool {
        is_sidebar_rendered(&self.sidebar_id)
    }
}

// ============================================================================
// 5. WP_Sidebar_Block_Editor_Control
// ============================================================================

/// `wp-includes/customize/class-wp-sidebar-block-editor-control.php`.
#[derive(Clone, Debug)]
pub struct WpSidebarBlockEditorControl {
    pub id: String,
    pub control_type: String,
}

impl WpSidebarBlockEditorControl {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            control_type: "sidebar_block_editor".to_string(),
        }
    }

    /// `WP_Sidebar_Block_Editor_Control::render_content()`.
    pub fn render_content(&self) -> &'static str {
        ""
    }
}
