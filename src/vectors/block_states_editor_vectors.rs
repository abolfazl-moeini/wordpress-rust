//! Development-only JSON transport for `block_states_editor.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::block_states_editor as bse;
use crate::comment_api_vectors::CommentVecCtx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};

fn add_category_filter(ctx: &mut CommentVecCtx, hook: &'static str, slug: &'static str) {
    ctx.hooks().add(
        hook,
        "test_cb",
        10,
        Callback {
            accepted_args: 2,
            function: Arc::new(move |_, args| {
                let mut cats = match args.first() {
                    Some(Value::Array(a)) => a.clone(),
                    _ => PhpArray::new(),
                };
                let mut item = PhpArray::new();
                item.insert(
                    Key::from_bytes(b"slug".to_vec()),
                    Value::String(slug.as_bytes().to_vec()),
                );
                item.insert(
                    Key::from_bytes(b"title".to_vec()),
                    Value::String(slug.as_bytes().to_vec()),
                );
                item.insert(Key::from_bytes(b"icon".to_vec()), Value::Null);
                let idx = cats.iter().count() as i64;
                cats.insert(Key::Int(idx), Value::Array(item));
                Value::Array(cats)
            }),
        },
    );
}

fn add_allowed_filter(ctx: &mut CommentVecCtx, hook: &'static str, block: &'static str) {
    ctx.hooks().add(
        hook,
        "test_cb",
        10,
        Callback {
            accepted_args: 2,
            function: Arc::new(move |_, args| {
                let mut list = match args.first() {
                    Some(Value::Array(a)) => a.clone(),
                    _ => PhpArray::new(),
                };
                let idx = list.iter().count() as i64;
                list.insert(Key::Int(idx), Value::String(block.as_bytes().to_vec()));
                Value::Array(list)
            }),
        },
    );
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != "wp_normalize_state_preset_vars" {
        return Err(format!("unknown block-states-editor vector {function}").into());
    }
    let name = input["fn"].as_str().unwrap_or_default();
    let args: Vec<Value> = match bo_in(&input["args"]) {
        Value::Array(a) => a.iter().map(|(_, v)| v.clone()).collect(),
        _ => Vec::new(),
    };
    let mut ctx = CommentVecCtx::default();
    let notices: Arc<Mutex<Vec<Json>>> = Arc::new(Mutex::new(Vec::new()));
    for hook_name in ["deprecated_function_run", "deprecated_hook_run"] {
        let seen = notices.clone();
        ctx.hooks().add(
            hook_name,
            "notice_cb",
            10,
            Callback {
                accepted_args: 3,
                function: Arc::new(move |_, a| {
                    let row: Vec<Json> = a.iter().take(3).map(bo_out).collect();
                    seen.lock().expect("notices").push(Json::Array(row));
                    Value::Null
                }),
            },
        );
    }

    match name {
        "wp_normalize_state_preset_vars" => {
            let v = args.first().cloned().unwrap_or(Value::Null);
            Ok(json!({ "ret": bo_out(&bse::wp_normalize_state_preset_vars(v)) }))
        }
        "wp_normalize_state_style_for_css_output" => {
            let arr = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            Ok(
                json!({ "ret": bo_out(&Value::Array(bse::wp_normalize_state_style_for_css_output(arr))) }),
            )
        }
        "wp_get_state_declarations_with_fallback_border_styles" => {
            let v = args.first().cloned().unwrap_or(Value::Null);
            Ok(
                json!({ "ret": bo_out(&bse::wp_get_state_declarations_with_fallback_border_styles(v)) }),
            )
        }
        "wp_get_state_declarations_with_background_resets" => {
            let v = args.first().cloned().unwrap_or(Value::Null);
            Ok(json!({ "ret": bo_out(&bse::wp_get_state_declarations_with_background_resets(v)) }))
        }
        "wp_get_state_style_with_fallback_dimension_styles" => {
            let v = args.first().cloned().unwrap_or(Value::Null);
            Ok(json!({ "ret": bo_out(&bse::wp_get_state_style_with_fallback_dimension_styles(v)) }))
        }
        "wp_add_state_style_group" => {
            let mut groups = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let selector = args.get(1).cloned().unwrap_or(Value::Null);
            let style = match args.get(2) {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            bse::wp_add_state_style_group(&mut groups, &selector, &style);
            Ok(json!({ "groups": bo_out(&Value::Array(groups)) }))
        }
        "wp_get_state_style_groups" => {
            let state_style = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let block_selectors = match args.get(1) {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            Ok(
                json!({ "ret": bo_out(&Value::Array(bse::wp_get_state_style_groups(&state_style, &block_selectors))) }),
            )
        }
        "wp_get_root_state_style" => {
            let state_style = args.first().cloned().unwrap_or(Value::Null);
            let nested = match args.get(1) {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            Ok(json!({ "ret": bo_out(&bse::wp_get_root_state_style(state_style, &nested)) }))
        }
        "wp_get_block_state_element_selectors" => {
            let sel = args.first().cloned().unwrap_or(Value::Null);
            Ok(
                json!({ "ret": bo_out(&Value::Array(bse::wp_get_block_state_element_selectors(&sel))) }),
            )
        }
        "get_default_block_categories" => {
            Ok(json!({ "ret": bo_out(&Value::Array(bse::get_default_block_categories(&mut ctx))) }))
        }
        "get_block_categories" => {
            if input["filter_all"].as_bool().unwrap_or(false) {
                add_category_filter(&mut ctx, "block_categories_all", "extra-all");
            }
            if input["filter_old"].as_bool().unwrap_or(false) {
                add_category_filter(&mut ctx, "block_categories", "extra-old");
            }
            let has_post = input["has_post"].as_bool().unwrap_or(false);
            let post = if has_post { Some(Value::Int(1)) } else { None };
            let ret = bse::get_block_categories(&mut ctx, Value::Null, post);
            let n = notices.lock().expect("notices").clone();
            Ok(json!({ "ret": bo_out(&ret), "notices": n }))
        }
        "get_allowed_block_types" => {
            if input["filter_all"].as_bool().unwrap_or(false) {
                add_allowed_filter(&mut ctx, "allowed_block_types_all", "core/paragraph");
            }
            if input["filter_old"].as_bool().unwrap_or(false) {
                add_allowed_filter(&mut ctx, "allowed_block_types", "core/heading");
            }
            let has_post = input["has_post"].as_bool().unwrap_or(false);
            let post = if has_post { Some(Value::Int(1)) } else { None };
            let ret = bse::get_allowed_block_types(&mut ctx, Value::Null, post);
            let n = notices.lock().expect("notices").clone();
            Ok(json!({ "ret": bo_out(&ret), "notices": n }))
        }
        "get_legacy_widget_block_editor_settings" => {
            if input["filter"].as_bool().unwrap_or(false) {
                ctx.hooks().add(
                    "widget_types_to_hide_from_legacy_widget_block",
                    "test_cb",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(|_, _| Value::Array(PhpArray::new())),
                    },
                );
            }
            let ret = bse::get_legacy_widget_block_editor_settings(&mut ctx);
            Ok(json!({ "ret": bo_out(&Value::Array(ret)) }))
        }
        "wp_get_first_block" => {
            let blocks = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let bname = args.get(1).cloned().unwrap_or(Value::Null);
            Ok(json!({ "ret": bo_out(&Value::Array(bse::wp_get_first_block(&blocks, &bname))) }))
        }
        "wp_initialize_site_preview_hooks" => {
            let already = input["already_defined"].as_bool().unwrap_or(false);
            let param = input.get("wp_site_preview").map(bo_in);
            let can_edit = input["can_edit"].as_bool().unwrap_or(false);
            let defined = bse::wp_initialize_site_preview_hooks(already, param.as_ref(), can_edit);
            Ok(json!({ "defined": defined }))
        }
        "block_core_archives_build_dropdown_script" => {
            let id = args.first().map_or_else(Vec::new, Value::to_string_bytes);
            let url = args.get(1).map_or_else(Vec::new, Value::to_string_bytes);
            let html = bse::block_core_archives_build_dropdown_script(&id, &url);
            Ok(json!({ "ret": bo_out(&Value::String(html)) }))
        }
        "build_dropdown_script_block_core_categories" => {
            let id = args.first().map_or_else(Vec::new, Value::to_string_bytes);
            let url = args.get(1).map_or_else(Vec::new, Value::to_string_bytes);
            let html = bse::build_dropdown_script_block_core_categories(&id, &url);
            Ok(json!({ "ret": bo_out(&Value::String(html)) }))
        }
        "comments_block_form_defaults" => {
            let fields = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let is_bt = input["is_block_theme"].as_bool().unwrap_or(true);
            let ret = bse::comments_block_form_defaults(fields, is_bt);
            Ok(json!({ "ret": bo_out(&Value::Array(ret)) }))
        }
        "block_core_navigation_block_contains_core_navigation" => {
            let blocks = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let ret = bse::block_core_navigation_block_contains_core_navigation(&mut ctx, &blocks);
            let n = notices.lock().expect("notices").clone();
            Ok(json!({ "ret": ret, "notices": n }))
        }
        "block_core_navigation_link_build_css_font_sizes" => {
            let context = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let ret = bse::block_core_navigation_link_build_css_font_sizes(&mut ctx, &context);
            let n = notices.lock().expect("notices").clone();
            Ok(json!({ "ret": bo_out(&Value::Array(ret)), "notices": n }))
        }
        "note_sidebar_being_rendered" => {
            let mut state = None;
            let idx = args.first().cloned().unwrap_or(Value::Null);
            bse::note_sidebar_being_rendered(&mut state, idx);
            Ok(json!({ "set": state.is_some(), "val": state.as_ref().map_or(Json::Null, bo_out) }))
        }
        "discard_sidebar_being_rendered" => {
            let mut state = args.first().cloned().filter(|v| !matches!(v, Value::Null));
            bse::discard_sidebar_being_rendered(&mut state);
            Ok(json!({ "set": state.is_some() }))
        }
        "WP_Theme::__wakeup" => {
            let parent_falsy = input["parent_falsy"].as_bool().unwrap_or(true);
            let parent_is_theme = input["parent_is_theme"].as_bool().unwrap_or(false);
            let headers = bo_in(&input["headers"]);
            let mut sanitized = PhpArray::new();
            sanitized.insert(
                Key::from_bytes(b"Name".to_vec()),
                Value::String(b"Old".to_vec()),
            );
            match bse::wp_theme_wakeup(parent_falsy, parent_is_theme, &headers, &mut sanitized) {
                Ok(()) => Ok(json!({ "ok": true, "sanitized_empty": sanitized.is_empty() })),
                Err(exc) => Ok(json!({ "ok": false, "exception": exc })),
            }
        }
        other => Err(format!("unknown block-states-editor fn {other}").into()),
    }
}
