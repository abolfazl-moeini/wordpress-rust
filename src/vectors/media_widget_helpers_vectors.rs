//! Development-only JSON transport for `media_widget_helpers.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::media_widget_helpers::{
    MediaKind, MediaStatics, WidgetData, construct_media_widget, filter_gallery_shortcode_attrs,
    get_dynamic_classname, inject_video_max_width_style, sanitize_token_list,
    set_is_wide_widget_in_customizer,
};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn widget_value(w: &WidgetData) -> Value {
    let mut out = PhpArray::new();
    out.insert(key("id_base"), Value::String(w.id_base.clone()));
    out.insert(key("name"), Value::String(w.name.clone()));
    out.insert(
        key("widget_options"),
        Value::Array(w.widget_options.clone()),
    );
    out.insert(
        key("control_options"),
        Value::Array(w.control_options.clone()),
    );
    out.insert(key("l10n"), Value::Array(w.l10n.clone()));
    Value::Array(out)
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != "WP_Widget_Media::__construct" {
        return Err(format!("unknown media widget vector {function}").into());
    }
    let mut ctx = CommentVecCtx::default();
    let mut statics = MediaStatics::default();
    let mut admin_base = b"https://example.test/wp-admin/".to_vec();
    let mut results = Vec::new();
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let ret = match op["op"].as_str().unwrap_or_default() {
            "admin" => {
                admin_base = bo_in(&op["base"]).to_string_bytes();
                Json::Null
            }
            "video_ext" => {
                ctx.hooks().remove("wp_video_extensions", "hook", 10);
                if let Value::Array(list) = bo_in(&op["list"]) {
                    ctx.hooks().add(
                        "wp_video_extensions",
                        "hook",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_, _| Value::Array(list.clone())),
                        },
                    );
                }
                Json::Null
            }
            "reset" => {
                statics.reset_default_labels();
                Json::Null
            }
            "ctor" => {
                let kind = match op["cls"].as_str().unwrap_or_default() {
                    "audio" => MediaKind::Audio,
                    "image" => MediaKind::Image,
                    "video" => MediaKind::Video,
                    _ => MediaKind::Gallery,
                };
                let upload = [admin_base.as_slice(), b"upload.php"].concat();
                let w = construct_media_widget(&mut ctx, &mut statics, &upload, kind);
                bo_out(&widget_value(&w))
            }
            "desc" => bo_out(&Value::String(statics.get_default_description())),
            "l10n_defaults" => {
                let upload = [admin_base.as_slice(), b"upload.php"].concat();
                bo_out(&Value::Array(statics.get_l10n_defaults(&mut ctx, &upload)))
            }
            "token_list" => bo_out(&Value::String(sanitize_token_list(
                &mut ctx,
                &bo_in(&op["value"]),
            ))),
            "inject" => bo_out(&Value::String(inject_video_max_width_style(
                &bo_in(&op["html"]).to_string_bytes(),
            ))),
            "gallery" => {
                let attrs = match bo_in(&op["attrs"]) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                bo_out(&Value::Array(filter_gallery_shortcode_attrs(
                    &attrs,
                    op["singular"].as_bool().unwrap_or(false),
                )))
            }
            "classname" => {
                ctx.hooks()
                    .remove("widget_block_dynamic_classname", "hook", 10);
                if op["filter"].as_bool().unwrap_or(false) {
                    ctx.hooks().add(
                        "widget_block_dynamic_classname",
                        "hook",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_, args| {
                                let mut out =
                                    args.first().map_or_else(Vec::new, Value::to_string_bytes);
                                out.extend_from_slice(b" [");
                                match args.get(1) {
                                    Some(Value::String(name)) => {
                                        out.push(b'\'');
                                        out.extend_from_slice(name);
                                        out.push(b'\'');
                                    }
                                    _ => out.extend_from_slice(b"NULL"),
                                }
                                out.push(b']');
                                Value::String(out)
                            }),
                        },
                    );
                }
                let r = get_dynamic_classname(&mut ctx, &bo_in(&op["content"]).to_string_bytes());
                ctx.hooks()
                    .remove("widget_block_dynamic_classname", "hook", 10);
                bo_out(&r)
            }
            "wide" => bo_out(&set_is_wide_widget_in_customizer(
                bo_in(&op["is_wide"]),
                &bo_in(&op["id"]).to_string_bytes(),
            )),
            _ => Json::Null,
        };
        results.push(ret);
    }
    Ok(json!({ "results": results }))
}
