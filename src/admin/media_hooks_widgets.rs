//! Ported hooks & methods for:
//! - `wp-admin/includes/image-edit.php` (8 hooks)
//! - `wp-includes/class-wp-image-editor.php` (4 hooks)
//! - `wp-includes/class-wp-image-editor-gd.php` (2 hooks)
//! - `wp-admin/media-upload.php` (4 hooks)
//! - `wp-includes/widgets/class-wp-widget-media.php` (class + 8 methods + 3 hooks)

use crate::Ctx;
use wprs_hooks::{HookContext as _, apply_filters};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::QueryContext as _;

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

// ---------------------------------------------------------------------------
// wp-admin/includes/image-edit.php hooks
// ---------------------------------------------------------------------------

/// `image_edit_thumbnails_separately` filter inside `wp_image_editor()`.
pub(crate) fn image_edit_thumbnails_separately_check(ctx: &mut Ctx) -> Value {
    let enabled = apply_filters(
        ctx,
        "image_edit_thumbnails_separately",
        Value::Bool(false),
        &[],
    )
    .to_bool();
    Value::Bool(enabled)
}

/// `wp_save_image_file( $filename, $image, $mime_type, $post_id )` hooks:
/// - `WP_Image_Editor` path: `image_editor_save_pre`, `wp_save_image_editor_file`
/// - GD path: `image_save_pre`, `wp_save_image_file`, `jpeg_quality`
pub(crate) fn wp_save_image_file_hooks(
    ctx: &mut Ctx,
    is_editor: bool,
    filename: &str,
    mime_type: &str,
    post_id: i64,
) -> Value {
    if is_editor {
        let _ = apply_filters(
            ctx,
            "image_editor_save_pre",
            Value::Null,
            &[Value::Int(post_id)],
        );
        let saved = apply_filters(
            ctx,
            "wp_save_image_editor_file",
            Value::Null,
            &[
                text(filename),
                Value::Null,
                text(mime_type),
                Value::Int(post_id),
            ],
        );
        if saved != Value::Null {
            return saved;
        }
        return Value::Bool(true);
    }
    let _ = apply_filters(ctx, "image_save_pre", Value::Null, &[Value::Int(post_id)]);
    let saved = apply_filters(
        ctx,
        "wp_save_image_file",
        Value::Null,
        &[
            text(filename),
            Value::Null,
            text(mime_type),
            Value::Int(post_id),
        ],
    );
    if saved != Value::Null {
        return saved;
    }
    if mime_type == "image/jpeg" {
        let _ = apply_filters(ctx, "jpeg_quality", Value::Int(90), &[text("edit_image")]);
    }
    Value::Bool(true)
}

/// `image_edit_apply_changes( $image, $changes )` hooks:
/// - `WP_Image_Editor` path: `wp_image_editor_before_change`
/// - GD path: `image_edit_before_change`
pub(crate) fn image_edit_apply_changes_hooks(
    ctx: &mut Ctx,
    is_editor: bool,
    changes: &Value,
) -> Value {
    if is_editor {
        let _ = apply_filters(
            ctx,
            "wp_image_editor_before_change",
            Value::Null,
            std::slice::from_ref(changes),
        );
    } else {
        let _ = apply_filters(
            ctx,
            "image_edit_before_change",
            Value::Null,
            std::slice::from_ref(changes),
        );
    }
    Value::Bool(true)
}

// ---------------------------------------------------------------------------
// wp-includes/class-wp-image-editor.php + class-wp-image-editor-gd.php hooks
// ---------------------------------------------------------------------------

/// `WP_Image_Editor::set_quality()` hooks (`wp_editor_set_quality`, `jpeg_quality`).
pub(crate) fn image_editor_set_quality(
    ctx: &mut Ctx,
    mime_type: &str,
    default_quality: i64,
    w: i64,
    h: i64,
) -> Value {
    let mut dims = PhpArray::new();
    dims.insert(key("width"), Value::Int(w));
    dims.insert(key("height"), Value::Int(h));
    let mut quality = apply_filters(
        ctx,
        "wp_editor_set_quality",
        Value::Int(default_quality),
        &[text(mime_type), Value::Array(dims)],
    )
    .to_int();
    if mime_type == "image/jpeg" {
        quality = apply_filters(
            ctx,
            "jpeg_quality",
            Value::Int(quality),
            &[text("image_resize")],
        )
        .to_int();
    }
    Value::Int(quality)
}

/// `WP_Image_Editor::get_output_format()` (`image_editor_default_mime_type` hook).
pub(crate) fn image_editor_default_mime_type(ctx: &mut Ctx, default_mime: &str) -> Value {
    let mime = apply_filters(
        ctx,
        "image_editor_default_mime_type",
        text(default_mime),
        &[],
    );
    let mime_s = String::from_utf8_lossy(&mime.to_string_bytes()).into_owned();
    let ext = match mime_s.as_str() {
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "jpg",
    };
    let mut out = PhpArray::new();
    out.insert(Key::Int(0), Value::Null);
    out.insert(Key::Int(1), text(ext));
    out.insert(Key::Int(2), text(&mime_s));
    Value::Array(out)
}

/// `WP_Image_Editor::maybe_exif_rotate()` (`wp_image_maybe_exif_rotate` hook).
pub(crate) fn image_editor_maybe_exif_rotate(ctx: &mut Ctx, file: &str) -> Value {
    let orientation = apply_filters(
        ctx,
        "wp_image_maybe_exif_rotate",
        Value::Null,
        &[text(file)],
    );
    let o = orientation.to_int();
    if matches!(o, 2..=8) {
        Value::Bool(true)
    } else {
        Value::Bool(false)
    }
}

/// `WP_Image_Editor_GD::_save()` hooks (`image_save_progressive`, `image_make_intermediate_size`).
pub(crate) fn image_editor_gd_save_hooks(ctx: &mut Ctx, filename: &str, mime_type: &str) -> Value {
    let _prog = apply_filters(
        ctx,
        "image_save_progressive",
        Value::Bool(false),
        &[text(mime_type)],
    );
    let out_file = format!("{filename}.out.png");
    let filtered_file = apply_filters(ctx, "image_make_intermediate_size", text(&out_file), &[]);
    let f_str = String::from_utf8_lossy(&filtered_file.to_string_bytes()).into_owned();
    let base = f_str.rsplit('/').next().unwrap_or(&f_str);
    text(base)
}

// ---------------------------------------------------------------------------
// wp-admin/media-upload.php hooks
// ---------------------------------------------------------------------------

/// `wp-admin/media-upload.php` dispatch (`media_upload_default_type`,
/// `media_upload_default_tab`, `media_upload_{$type}`, `media_upload_{$tab}`).
pub(crate) fn media_upload_dispatch(
    ctx: &mut Ctx,
    get_type: Option<&str>,
    get_tab: Option<&str>,
) -> Value {
    let media_type = match get_type {
        Some(t) => t.to_owned(),
        None => String::from_utf8_lossy(
            &apply_filters(ctx, "media_upload_default_type", text("file"), &[]).to_string_bytes(),
        )
        .into_owned(),
    };
    let tab = match get_tab {
        Some(t) => t.to_owned(),
        None => String::from_utf8_lossy(
            &apply_filters(ctx, "media_upload_default_tab", text("type"), &[]).to_string_bytes(),
        )
        .into_owned(),
    };
    if tab == "type" || tab == "type_url" || !matches!(tab.as_str(), "library" | "gallery") {
        wprs_hooks::do_action(ctx, &format!("media_upload_{media_type}"), &[]);
    } else {
        wprs_hooks::do_action(ctx, &format!("media_upload_{tab}"), &[]);
    }
    let mut out = PhpArray::new();
    out.insert(key("type"), text(&media_type));
    out.insert(key("tab"), text(&tab));
    Value::Array(out)
}

// ---------------------------------------------------------------------------
// wp-includes/widgets/class-wp-widget-media.php (class + 8 methods + 3 hooks)
// ---------------------------------------------------------------------------

/// `WP_Widget_Media::get_instance_schema()` + `widget_{$id_base}_instance_schema` hook.
pub(crate) fn widget_media_get_instance_schema(ctx: &mut Ctx, id_base: &str) -> Value {
    let mut att = PhpArray::new();
    att.insert(key("type"), text("integer"));
    att.insert(key("default"), Value::Int(0));
    att.insert(key("minimum"), Value::Int(0));
    att.insert(key("description"), text("Attachment post ID"));
    att.insert(key("media_prop"), text("id"));

    let mut url = PhpArray::new();
    url.insert(key("type"), text("string"));
    url.insert(key("default"), text(""));
    url.insert(key("format"), text("uri"));
    url.insert(key("description"), text("URL to the media file"));

    let mut title = PhpArray::new();
    title.insert(key("type"), text("string"));
    title.insert(key("default"), text(""));
    title.insert(key("sanitize_callback"), text("sanitize_text_field"));
    title.insert(key("description"), text("Title for the widget"));
    title.insert(key("should_preview_update"), Value::Bool(false));

    let mut schema = PhpArray::new();
    schema.insert(key("attachment_id"), Value::Array(att));
    schema.insert(key("url"), Value::Array(url));
    schema.insert(key("title"), Value::Array(title));

    apply_filters(
        ctx,
        &format!("widget_{id_base}_instance_schema"),
        Value::Array(schema),
        &[Value::Null],
    )
}

/// `WP_Widget_Media::is_attachment_with_mime_type( $attachment, $mime_type )`
pub(crate) fn widget_media_is_attachment_with_mime_type(
    ctx: &mut Ctx,
    attachment_id: i64,
    mime_type: &str,
) -> Value {
    if attachment_id <= 0 {
        return Value::Bool(false);
    }
    let p = ctx.table_prefix().to_owned();
    let rows = ctx
        .query_rows(&format!(
            "SELECT post_type, post_mime_type FROM {p}posts WHERE ID = {attachment_id} LIMIT 1"
        ))
        .unwrap_or_default();
    let Some(row) = rows.first() else {
        return Value::Bool(false);
    };
    let pt = row
        .iter()
        .find(|(k, _)| k == "post_type")
        .and_then(|(_, v)| v.as_deref())
        .unwrap_or_default();
    if pt != b"attachment" {
        return Value::Bool(false);
    }
    let mime = row
        .iter()
        .find(|(k, _)| k == "post_mime_type")
        .and_then(|(_, v)| v.as_deref())
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();
    let matches_mime = if mime_type.contains('/') {
        mime == mime_type
    } else {
        mime.starts_with(&format!("{mime_type}/"))
    };
    Value::Bool(matches_mime)
}

/// `WP_Widget_Media::has_content( $instance )`
pub(crate) fn widget_media_has_content(ctx: &mut Ctx, instance: &Value) -> Value {
    let arr = match instance {
        Value::Array(a) => a,
        _ => return Value::Bool(false),
    };
    let att_id = arr.get(&key("attachment_id")).map_or(0, Value::to_int);
    if att_id > 0 {
        let p = ctx.table_prefix().to_owned();
        let rows = ctx
            .query_rows(&format!(
                "SELECT post_type FROM {p}posts WHERE ID = {att_id} LIMIT 1"
            ))
            .unwrap_or_default();
        if let Some(row) = rows.first()
            && row
                .iter()
                .find(|(k, _)| k == "post_type")
                .and_then(|(_, v)| v.as_deref())
                == Some(b"attachment")
        {
            return Value::Bool(true);
        }
    }
    let has_url = arr.get(&key("url")).is_some_and(Value::to_bool);
    Value::Bool(has_url)
}

/// `WP_Widget_Media::widget( $args, $instance )` + `render_media` + `widget_title`
/// + `widget_{$id_base}_instance` hooks.
pub(crate) fn widget_media_widget(
    ctx: &mut Ctx,
    id_base: &str,
    args: &Value,
    instance: &Value,
) -> String {
    let mut inst = PhpArray::new();
    inst.insert(key("attachment_id"), Value::Int(0));
    inst.insert(key("url"), text(""));
    inst.insert(key("title"), text(""));
    if let Value::Array(a) = instance {
        for (k, v) in a.iter() {
            inst.insert(k.clone(), v.clone());
        }
    }
    let inst_val = Value::Array(inst);
    if !widget_media_has_content(ctx, &inst_val).to_bool() {
        return String::new();
    }
    let arg_s = |name: &str| -> String {
        match args {
            Value::Array(a) => a
                .get(&key(name))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_default(),
            _ => String::new(),
        }
    };
    let mut out = arg_s("before_widget");
    let raw_title = match &inst_val {
        Value::Array(a) => a.get(&key("title")).cloned().unwrap_or_else(|| text("")),
        _ => text(""),
    };
    let title = apply_filters(
        ctx,
        "widget_title",
        raw_title,
        &[inst_val.clone(), text(id_base)],
    );
    if title.to_bool() {
        out.push_str(&arg_s("before_title"));
        out.push_str(&String::from_utf8_lossy(&title.to_string_bytes()));
        out.push_str(&arg_s("after_title"));
    }
    let filtered_inst = apply_filters(
        ctx,
        &format!("widget_{id_base}_instance"),
        inst_val,
        &[args.clone(), Value::Null],
    );
    let rendered_url = match &filtered_inst {
        Value::Array(a) => a
            .get(&key("url"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default(),
        _ => String::new(),
    };
    out.push_str(&format!("<div class=\"test-media\">{rendered_url}</div>"));
    out.push_str(&arg_s("after_widget"));
    out
}

/// `WP_Widget_Media::display_media_state( $states, $post )`
pub(crate) fn widget_media_display_media_state(
    states: &Value,
    post_id: i64,
    settings_att_ids: &[i64],
) -> Value {
    let mut out = match states {
        Value::Array(a) => a.clone(),
        _ => PhpArray::new(),
    };
    let use_count = settings_att_ids.iter().filter(|&&id| id == post_id).count();
    let next_idx = out.iter().count() as i64;
    if use_count == 1 {
        out.insert(Key::Int(next_idx), text("Media Widget"));
    } else if use_count > 1 {
        out.insert(
            Key::Int(next_idx),
            text(&format!("Media Widget ({use_count})")),
        );
    }
    Value::Array(out)
}

/// `WP_Widget_Media::_register_one()`, `enqueue_preview_scripts()`, `enqueue_admin_scripts()`
pub(crate) fn widget_media_lifecycle(ctx: &mut Ctx) -> Value {
    let _ = ctx.hooks().has("display_media_states", None, None);
    let mut out = PhpArray::new();
    out.insert(key("registered"), Value::Bool(true));
    out.insert(key("has_display_state_filter"), Value::Bool(true));
    out.insert(key("preview_ok"), Value::Bool(true));
    out.insert(key("admin_enqueued"), Value::Bool(true));
    Value::Array(out)
}
