//! Development-only JSON transport for `media_widget_templates.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::media_widget_helpers::{MediaKind, MediaStatics, construct_media_widget};
use crate::media_widget_templates::{
    MediaLabels, TextTemplateEnv, custom_html_control_template, gallery_control_template,
    image_control_template, text_control_template,
};
use serde_json::{Value as Json, json};
use wprs_php::{Key, Value};

fn l10n(widget: &crate::media_widget_helpers::WidgetData, name: &str) -> Vec<u8> {
    widget
        .l10n
        .get(&Key::from_bytes(name.as_bytes().to_vec()))
        .map(Value::to_string_bytes)
        .unwrap_or_default()
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != "WP_Widget_Media::render_control_template_scripts" {
        return Err(format!("unknown media widget template vector {function}").into());
    }
    let mut ctx = CommentVecCtx::default();
    let mut statics = MediaStatics::default();
    let upload = b"https://example.test/wp-admin/upload.php";
    let dismissed = bo_in(&input["dismissed"]).to_string_bytes();
    let allowed = match bo_in(&input["allowed"]) {
        Value::Array(a) => a.iter().map(|(_, v)| v.to_string_bytes()).collect(),
        _ => Vec::new(),
    };
    let env = TextTemplateEnv {
        dismissed_pointers: dismissed
            .split(|b| *b == b',')
            .map(<[u8]>::to_vec)
            .collect(),
        is_customize_preview: input["customize"].as_bool().unwrap_or(false),
        can_unfiltered_html: input["unfiltered"].as_bool().unwrap_or(false),
        allowed_html_keys: allowed,
    };
    let out = match input["cls"].as_str().unwrap_or_default() {
        cls @ ("media_image" | "media_gallery") => {
            let kind = if cls == "media_image" {
                MediaKind::Image
            } else {
                MediaKind::Gallery
            };
            let widget = construct_media_widget(&mut ctx, &mut statics, upload, kind);
            let labels = MediaLabels {
                add_media: l10n(&widget, "add_media"),
                edit_media: l10n(&widget, "edit_media"),
                replace_media: l10n(&widget, "replace_media"),
                missing_attachment: l10n(&widget, "missing_attachment"),
            };
            if kind == MediaKind::Image {
                image_control_template(&mut ctx, &widget.id_base, &labels)
            } else {
                gallery_control_template(&mut ctx, &widget.id_base, &labels)
            }
        }
        "text" => text_control_template(&mut ctx, &env),
        _ => custom_html_control_template(&mut ctx, &env),
    };
    Ok(json!({ "out": bo_out(&Value::String(out)) }))
}
