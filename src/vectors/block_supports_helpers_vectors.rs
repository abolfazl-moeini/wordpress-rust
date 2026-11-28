//! Development-only JSON transport for `block_supports_helpers.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::block_supports_helpers as bsh;
use crate::comment_api_vectors::CommentVecCtx;
use serde_json::{Value as Json, json};
use std::collections::HashMap;
use wprs_hooks::HookContext;
use wprs_php::{PhpArray, Value};

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != "wp_register_alignment_support" {
        return Err(format!("unknown block-supports-helpers vector {function}").into());
    }
    let name = input["fn"].as_str().unwrap_or_default();
    let args: Vec<Value> = match bo_in(&input["args"]) {
        Value::Array(a) => a.iter().map(|(_, v)| v.clone()).collect(),
        _ => Vec::new(),
    };

    match name {
        "wp_register_alignment_support"
        | "wp_register_anchor_support"
        | "wp_register_aria_label_support"
        | "wp_register_background_support"
        | "wp_register_border_support"
        | "wp_register_colors_support"
        | "wp_register_custom_classname_support"
        | "wp_register_custom_css_support"
        | "wp_register_dimensions_support"
        | "wp_register_layout_support"
        | "wp_register_position_support"
        | "wp_register_shadow_support"
        | "wp_register_spacing_support"
        | "wp_register_typography_support" => {
            let mut bt = bsh::BlockTypeState {
                supports: bo_in(&input["supports"]),
                attributes: bo_in(&input["attributes"]),
            };
            match name {
                "wp_register_alignment_support" => bsh::wp_register_alignment_support(&mut bt),
                "wp_register_anchor_support" => bsh::wp_register_anchor_support(&mut bt),
                "wp_register_aria_label_support" => bsh::wp_register_aria_label_support(&mut bt),
                "wp_register_background_support" => bsh::wp_register_background_support(&mut bt),
                "wp_register_border_support" => bsh::wp_register_border_support(&mut bt),
                "wp_register_colors_support" => bsh::wp_register_colors_support(&mut bt),
                "wp_register_custom_classname_support" => {
                    bsh::wp_register_custom_classname_support(&mut bt)
                }
                "wp_register_custom_css_support" => bsh::wp_register_custom_css_support(&mut bt),
                "wp_register_dimensions_support" => bsh::wp_register_dimensions_support(&mut bt),
                "wp_register_layout_support" => bsh::wp_register_layout_support(&mut bt),
                "wp_register_position_support" => bsh::wp_register_position_support(&mut bt),
                "wp_register_shadow_support" => bsh::wp_register_shadow_support(&mut bt),
                "wp_register_spacing_support" => bsh::wp_register_spacing_support(&mut bt),
                "wp_register_typography_support" => bsh::wp_register_typography_support(&mut bt),
                _ => unreachable!(),
            }
            Ok(json!({ "attributes": bo_out(&bt.attributes) }))
        }
        "wp_mark_auto_generate_control_attributes" => {
            let arr = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let out = bsh::wp_mark_auto_generate_control_attributes(arr);
            Ok(json!({ "ret": bo_out(&Value::Array(out)) }))
        }
        "wp_strip_custom_css_from_blocks" => {
            let content = args.first().map_or_else(Vec::new, Value::to_string_bytes);
            let out = bsh::wp_strip_custom_css_from_blocks(&content);
            Ok(json!({ "ret": bo_out(&Value::String(out)) }))
        }
        "wp_custom_css_kses_init_filters"
        | "wp_custom_css_remove_filters"
        | "wp_custom_css_kses_init"
        | "wp_custom_css_force_filtered_html_on_import_filter" => {
            let mut ctx = CommentVecCtx::default();
            if input["pre_init"].as_bool().unwrap_or(false) {
                bsh::wp_custom_css_kses_init_filters(&mut ctx);
            }
            let ret = match name {
                "wp_custom_css_kses_init_filters" => {
                    bsh::wp_custom_css_kses_init_filters(&mut ctx);
                    Value::Null
                }
                "wp_custom_css_remove_filters" => {
                    bsh::wp_custom_css_remove_filters(&mut ctx);
                    Value::Null
                }
                "wp_custom_css_kses_init" => {
                    let can_edit = input["can_edit_css"].as_bool().unwrap_or(false);
                    bsh::wp_custom_css_kses_init(&mut ctx, can_edit);
                    Value::Null
                }
                "wp_custom_css_force_filtered_html_on_import_filter" => {
                    let arg = args.first().cloned().unwrap_or(Value::Null);
                    bsh::wp_custom_css_force_filtered_html_on_import_filter(&mut ctx, arg)
                }
                _ => unreachable!(),
            };
            let has_save = ctx.hooks().has(
                "content_save_pre",
                Some("wp_strip_custom_css_from_blocks"),
                None,
            );
            let has_filtered = ctx.hooks().has(
                "content_filtered_save_pre",
                Some("wp_strip_custom_css_from_blocks"),
                None,
            );
            Ok(json!({
                "ret": bo_out(&ret),
                "has_save": bo_out(&has_save),
                "has_filtered": bo_out(&has_filtered),
            }))
        }
        "wp_get_elements_class_name" => {
            let count = input["count"].as_u64().unwrap_or(1) as usize;
            let mut counters: HashMap<Vec<u8>, i64> = HashMap::new();
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                items.push(bo_out(&Value::String(bsh::wp_get_elements_class_name(
                    &mut counters,
                ))));
            }
            Ok(json!({ "ids": items }))
        }
        "wp_get_layout_definitions" => {
            Ok(json!({ "ret": bo_out(&bsh::wp_get_layout_definitions()) }))
        }
        "wp_sanitize_block_gap_value" => {
            let val = args.first().cloned().unwrap_or(Value::Null);
            Ok(json!({ "ret": bo_out(&bsh::wp_sanitize_block_gap_value(val)) }))
        }
        "wp_get_block_style_variation_name_from_registered_style" => {
            let class_name = args.first().map_or_else(Vec::new, Value::to_string_bytes);
            let reg = args
                .get(1)
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let out =
                bsh::wp_get_block_style_variation_name_from_registered_style(&class_name, &reg)
                    .map_or(Value::Null, Value::String);
            Ok(json!({ "ret": bo_out(&out) }))
        }
        "wp_get_layout_container_values" => {
            let layout = args.first().cloned().unwrap_or(Value::Null);
            Ok(
                json!({ "ret": bo_out(&Value::Array(bsh::wp_get_layout_container_values(&layout))) }),
            )
        }
        "wp_restore_group_inner_container" => {
            let content = args.first().map_or_else(Vec::new, Value::to_string_bytes);
            let block = args
                .get(1)
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let has_tj = input["has_theme_json"].as_bool().unwrap_or(false);
            let out = bsh::wp_restore_group_inner_container(&content, &block, has_tj);
            Ok(json!({ "ret": bo_out(&Value::String(out)) }))
        }
        "wp_restore_image_outer_container" => {
            let content = args.first().map_or_else(Vec::new, Value::to_string_bytes);
            let block = args
                .get(1)
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let has_tj = input["has_theme_json"].as_bool().unwrap_or(false);
            let out = bsh::wp_restore_image_outer_container(&content, &block, has_tj);
            Ok(json!({ "ret": bo_out(&Value::String(out)) }))
        }
        "wp_apply_shadow_support" => {
            let mut ctx = CommentVecCtx::default();
            let bt = bsh::BlockTypeState {
                supports: bo_in(&input["supports"]),
                attributes: Value::Array(PhpArray::new()),
            };
            let block_attrs = bo_in(&input["block_attributes"]);
            let out = bsh::wp_apply_shadow_support(&mut ctx, &bt, &block_attrs);
            Ok(json!({ "ret": bo_out(&Value::Array(out)) }))
        }
        other => Err(format!("unknown block-supports-helpers fn {other}").into()),
    }
}
