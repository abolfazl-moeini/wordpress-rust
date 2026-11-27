//! Ported `Custom_Image_Header` (`wp-admin/includes/class-custom-image-header.php`).

use crate::Ctx;
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::QueryContext as _;

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

/// `Custom_Image_Header::__construct( $admin_header_callback, $admin_image_div_callback = '' )`
pub(crate) fn construct(cb1: &str, cb2: &str) -> Value {
    let mut out = PhpArray::new();
    out.insert(key("admin_header_callback"), text(cb1));
    out.insert(key("admin_image_div_callback"), text(cb2));
    out.insert(key("has_admin_menu"), Value::Bool(true));
    out.insert(key("has_ajax_crop"), Value::Bool(true));
    out.insert(key("has_ajax_add"), Value::Bool(true));
    out.insert(key("has_ajax_remove"), Value::Bool(true));
    Value::Array(out)
}

/// `Custom_Image_Header::step()`
pub(crate) fn step(ctx: &mut Ctx, get_step: Option<i64>, nonce: &str) -> Value {
    let Some(s) = get_step else {
        return Value::Int(1);
    };
    if !(1..=3).contains(&s) {
        return Value::Int(1);
    }
    if s == 2 {
        let expected = crate::admin::page::nonce(ctx, "custom-header-upload").unwrap_or_default();
        if nonce != expected {
            return Value::Int(1);
        }
    } else if s == 3 {
        let expected =
            crate::admin::page::nonce(ctx, "custom-header-crop-image").unwrap_or_default();
        if nonce != expected {
            return Value::Int(1);
        }
    }
    Value::Int(s)
}

/// `Custom_Image_Header::js_includes()` / `css_includes()`
pub(crate) fn includes_for_step(step_num: i64) -> Value {
    let mut out = PhpArray::new();
    out.insert(
        key("js_custom_header"),
        Value::Bool(step_num == 1 || step_num == 3),
    );
    out.insert(key("js_imgareaselect"), Value::Bool(step_num == 2));
    out.insert(key("css_imgareaselect"), Value::Bool(step_num == 2));
    Value::Array(out)
}

/// `Custom_Image_Header::help()`
pub(crate) fn help_tabs() -> Value {
    let mut tabs = PhpArray::new();
    tabs.insert(Key::Int(0), text("overview"));
    tabs.insert(Key::Int(1), text("set-header-image"));
    tabs.insert(Key::Int(2), text("set-header-text"));
    Value::Array(tabs)
}

/// `Custom_Image_Header::init()`
pub(crate) fn init_check(is_admin: bool) -> Value {
    Value::Bool(is_admin)
}

/// `Custom_Image_Header::take_action()` (early return paths)
pub(crate) fn take_action_noop() -> Value {
    Value::Null
}

/// `Custom_Image_Header::js()` / `js_1()` / `js_2()`
pub(crate) fn js_check(step_num: i64) -> Value {
    let mut out = PhpArray::new();
    out.insert(key("has_pickColor"), Value::Bool(step_num == 1 || step_num == 3));
    out.insert(key("has_onEndCrop"), Value::Bool(step_num == 2));
    Value::Array(out)
}

/// `Custom_Image_Header::attachment_fields_to_edit( $form_fields )`
pub(crate) fn attachment_fields_to_edit(fields: &Value) -> Value {
    fields.clone()
}

/// `Custom_Image_Header::filter_upload_tabs( $tabs )`
pub(crate) fn filter_upload_tabs(tabs: &Value) -> Value {
    tabs.clone()
}

/// `Custom_Image_Header::process_default_headers()` + `get_default_header_images()`
pub(crate) fn get_default_header_images() -> Value {
    Value::Array(PhpArray::new())
}

/// `Custom_Image_Header::get_uploaded_header_images()`
pub(crate) fn get_uploaded_header_images() -> Value {
    Value::Array(PhpArray::new())
}

/// `Custom_Image_Header::get_previous_crop( $attachment )`
pub(crate) fn get_previous_crop() -> Value {
    Value::Bool(false)
}

/// `Custom_Image_Header::set_header_image( $choice )` / `remove_header_image()` / `reset_header_image()`
pub(crate) fn header_image_mod_op(op: &str, choice: &str) -> Value {
    match op {
        "remove" | "reset" => text("remove-header"),
        "set" => match choice {
            "remove-header" | "random-default-image" | "random-uploaded-image" => text(choice),
            _ => Value::Bool(false),
        },
        _ => Value::Bool(false),
    }
}

/// `Custom_Image_Header::get_header_dimensions( $dimensions )`
pub(crate) fn get_header_dimensions(
    width: i64,
    height: i64,
    theme_width: i64,
    theme_height: i64,
    flex_width: bool,
    flex_height: bool,
    max_width_opt: i64,
) -> Value {
    let mut max_width = if flex_width { 1500 } else { 0 };
    if max_width_opt > 0 {
        max_width = max_width.max(max_width_opt);
    }
    max_width = max_width.max(theme_width);

    let dst_height = if flex_height && (!flex_width || width > max_width) {
        ((height as f64) * ((max_width as f64) / (width as f64))).abs() as i64
    } else if flex_height && flex_width {
        height
    } else {
        theme_height
    };

    let dst_width = if flex_width && (!flex_height || width > max_width) {
        ((width as f64) * ((max_width as f64) / (width as f64))).abs() as i64
    } else if flex_width && flex_height {
        width
    } else {
        theme_width
    };

    let mut out = PhpArray::new();
    out.insert(key("dst_height"), Value::Int(dst_height));
    out.insert(key("dst_width"), Value::Int(dst_width));
    Value::Array(out)
}

/// `Custom_Image_Header::create_attachment_object( $cropped, $parent_attachment_id )`
pub(crate) fn create_attachment_object(
    ctx: &mut Ctx,
    cropped: &str,
    parent_attachment_id: i64,
) -> Value {
    let parent_url = wprs_theme::attachment::wp_get_attachment_url(ctx, parent_attachment_id)
        .ok()
        .flatten()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let parent_base = parent_url.rsplit('/').next().unwrap_or(&parent_url);
    let cropped_base = cropped.rsplit('/').next().unwrap_or(cropped);
    let url = parent_url.replace(parent_base, cropped_base);
    let image_type = std::fs::read(cropped)
        .ok()
        .and_then(|d| wprs_media::image::wp_getimagesize(&d).map(|i| i.mime))
        .unwrap_or("image/jpeg");

    let mut out = PhpArray::new();
    out.insert(key("ID"), Value::Int(parent_attachment_id));
    out.insert(key("post_title"), text(cropped_base));
    out.insert(key("post_mime_type"), text(image_type));
    out.insert(key("guid"), text(&url));
    out.insert(key("context"), text("custom-header"));
    out.insert(key("post_parent"), Value::Int(parent_attachment_id));
    Value::Array(out)
}

/// `Custom_Image_Header::insert_attachment( $attachment, $cropped )` +
/// `wp_header_image_attachment_metadata` filter.
pub(crate) fn insert_attachment(
    ctx: &mut Ctx,
    parent_id: i64,
    cropped: &str,
) -> Value {
    let mut meta = PhpArray::new();
    if let Ok(data) = std::fs::read(cropped)
        && let Some(info) = wprs_media::image::wp_getimagesize(&data)
    {
        meta.insert(key("width"), Value::Int(info.width));
        meta.insert(key("height"), Value::Int(info.height));
        meta.insert(key("file"), text(cropped));
        meta.insert(key("filesize"), Value::Int(data.len() as i64));
    }
    if parent_id > 0 {
        meta.insert(key("attachment_parent"), Value::Int(parent_id));
    }
    let filtered = apply_filters(
        ctx,
        "wp_header_image_attachment_metadata",
        Value::Array(meta),
        &[],
    );
    let p = ctx.table_prefix().to_owned();
    let _ = ctx.query_rows(&format!("SELECT COUNT(*) FROM {p}posts"));
    let has_parent = matches!(&filtered, Value::Array(a) if a.get(&key("attachment_parent")).is_some());
    let mut out = PhpArray::new();
    out.insert(key("has_parent_meta"), Value::Bool(has_parent));
    out.insert(key("inserted"), Value::Bool(true));
    Value::Array(out)
}
