//! Development-only JSON transport for `block_helpers.rs`.

use crate::block_helpers::*;
use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn hex(bytes: &[u8]) -> Json {
    bo_out(&Value::String(bytes.to_vec()))
}

fn list_out(items: &[Vec<u8>]) -> Json {
    let mut a = PhpArray::new();
    for (i, v) in items.iter().enumerate() {
        a.insert(Key::Int(i as i64), Value::String(v.clone()));
    }
    bo_out(&Value::Array(a))
}

fn colors_out(c: &CssColors) -> Json {
    let mut a = PhpArray::new();
    let mut classes = PhpArray::new();
    for (i, v) in c.css_classes.iter().enumerate() {
        classes.insert(Key::Int(i as i64), Value::String(v.clone()));
    }
    a.insert(key("css_classes"), Value::Array(classes));
    a.insert(key("inline_styles"), Value::String(c.inline_styles.clone()));
    bo_out(&Value::Array(a))
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = CommentVecCtx::default();
    let attrs = || bo_in(&input["attrs"]);
    let context = || bo_in(&input["context"]);
    let blocks = || match bo_in(&input["blocks"]) {
        Value::Array(a) => a.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let bytes = |name: &str| bo_in(&input[name]).to_string_bytes();
    Ok(match function {
        "get_border_color_classes_for_block_core_search" => hex(
            &get_border_color_classes_for_block_core_search(&mut ctx, &attrs()),
        ),
        "get_color_classes_for_block_core_search" => {
            hex(&get_color_classes_for_block_core_search(&attrs()))
        }
        "get_typography_classes_for_block_core_search" => hex(
            &get_typography_classes_for_block_core_search(&mut ctx, &attrs()),
        ),
        "apply_block_core_search_border_styles" => {
            let mut styles = SearchStyles::default();
            apply_block_core_search_border_styles(
                &mut ctx,
                &attrs(),
                input["property"].as_str().unwrap_or_default(),
                &mut styles,
            );
            json!({
                "wrapper": list_out(&styles.wrapper),
                "button": list_out(&styles.button),
                "input": list_out(&styles.input),
            })
        }
        "block_core_social_link_get_color_classes" => {
            hex(&block_core_social_link_get_color_classes(&context()))
        }
        "block_core_social_link_get_color_styles" => {
            hex(&block_core_social_link_get_color_styles(&context()))
        }
        "block_core_social_link_services" => {
            if input["hook"].as_bool().unwrap_or(false) {
                ctx.hooks().add(
                    "block_core_social_link_get_services",
                    "hook",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(|_, args| {
                            let Some(Value::Array(all)) = args.first().cloned() else {
                                return Value::Null;
                            };
                            let mut only = PhpArray::new();
                            only.insert(key("name"), Value::String(b"Only".to_vec()));
                            only.insert(key("icon"), Value::String(b"<i/>".to_vec()));
                            let mut out = PhpArray::new();
                            out.insert(key("only"), Value::Array(only));
                            for (k, v) in all.iter().take(2) {
                                if *k != key("only") {
                                    out.insert(k.clone(), v.clone());
                                }
                            }
                            Value::Array(out)
                        }),
                    },
                );
            }
            let service = bytes("service");
            let r = match input["op"].as_str() {
                Some("icon") => block_core_social_link_get_icon(&mut ctx, &service),
                Some("name") => block_core_social_link_get_name(&mut ctx, &service),
                _ => block_core_social_link_services(&mut ctx, &service, &bytes("field")),
            };
            bo_out(&r)
        }
        "block_core_home_link_build_css_colors" => {
            colors_out(&block_core_home_link_build_css_colors(&context()))
        }
        "block_core_navigation_link_build_css_colors" => {
            colors_out(&block_core_navigation_link_build_css_colors(
                &context(),
                input["sub"].as_bool().unwrap_or(false),
            ))
        }
        "block_core_gallery_get_column_gap_value" => {
            bo_out(&block_core_gallery_get_column_gap_value(
                &bo_in(&input["gap"]),
                &bo_in(&input["fallback"]),
            ))
        }
        "block_core_gallery_data_id_backcompatibility" => bo_out(
            &block_core_gallery_data_id_backcompatibility(&mut ctx, &bo_in(&input["block"])),
        ),
        "block_core_page_list_get_submenu_visibility" => {
            bo_out(&block_core_page_list_get_submenu_visibility(&context()))
        }
        "block_core_page_list_nest_pages" => bo_out(&block_core_page_list_nest_pages(
            &bo_in(&input["level"]),
            &bo_in(&input["children"]),
        )),
        "block_core_latest_posts_migrate_categories" => bo_out(
            &block_core_latest_posts_migrate_categories(&bo_in(&input["block"])),
        ),
        "block_core_latest_posts_get_excerpt_length" => bo_out(
            &block_core_latest_posts_get_excerpt_length(&bo_in(&input["value"])),
        ),
        "block_core_navigation_link_maybe_urldecode" => hex(
            &block_core_navigation_link_maybe_urldecode(&mut ctx, &bytes("url")),
        ),
        "block_core_navigation_submenu_get_submenu_visibility" => bo_out(
            &block_core_navigation_submenu_get_submenu_visibility(&context()),
        ),
        "block_core_shared_navigation_render_submenu_icon" => {
            let icon = block_core_shared_navigation_render_submenu_icon();
            let notice = |f: &str| {
                let (name, version, replacement) = block_core_submenu_icon_deprecation(f);
                json!([
                    hex(name.as_bytes()),
                    hex(replacement.as_bytes()),
                    hex(version.as_bytes())
                ])
            };
            json!({
                "icon": hex(&icon),
                "same": [true, true],
                "notices": [
                    notice("block_core_navigation_link_render_submenu_icon"),
                    notice("block_core_navigation_submenu_render_submenu_icon"),
                ],
            })
        }
        "wp_latest_comments_draft_or_post_title" => {
            bo_out(&wp_latest_comments_draft_or_post_title(&Value::String(
                bo_in(&input["title"]).to_string_bytes(),
            )))
        }
        "block_core_post_template_uses_featured_image" => {
            json!(block_core_post_template_uses_featured_image(&blocks()))
        }
        "block_core_navigation_get_post_ids" => {
            bo_out(&Value::Array(block_core_navigation_get_post_ids(&blocks())))
        }
        "block_core_post_time_to_read_word_count" => {
            json!(block_core_post_time_to_read_word_count(
                &bytes("text"),
                input["type"].as_str().unwrap_or("").as_bytes()
            ))
        }
        "block_core_heading_render" => hex(&block_core_heading_render(&bytes("content"))),
        "block_core_tabs_generate_tabs_list" => {
            let inner = match bo_in(&input["inner"]) {
                Value::Array(a) => a.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            let list = block_core_tabs_generate_tabs_list(&mut ctx, &inner, &bytes("tabs_id"));
            let mut a = PhpArray::new();
            for (i, v) in list.into_iter().enumerate() {
                a.insert(Key::Int(i as i64), Value::String(v));
            }
            bo_out(&Value::Array(a))
        }
        "block_core_tabs_provide_context" => {
            let out = block_core_tabs_provide_context(
                &mut ctx,
                &bo_in(&input["context"]),
                &bo_in(&input["block"]),
                || b"tabs_N".to_vec(),
            );
            bo_out(&out)
        }
        "block_core_tab_panel_render" => {
            let mut counters = Vec::new();
            let mut outs = Vec::new();
            for _ in 0..input["repeat"].as_i64().unwrap_or(1) {
                outs.push(hex(&block_core_tab_panel_render(
                    &bytes("content"),
                    &bytes("tabs_id"),
                    &mut counters,
                )));
            }
            Json::Array(outs)
        }
        "block_core_navigation_parse_blocks_from_menu_items" => {
            let items = match bo_in(&input["items"]) {
                Value::Array(a) => a.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            let by_parent = classic_menu_group_by_parent_id(&items);
            let mut serialize =
                |b: &Value| -> Vec<u8> { crate::block_helpers_vectors::serialize_value(b) };
            let top: Vec<Value> = match by_parent.get(&Key::Int(0)) {
                Some(Value::Array(a)) => a.iter().map(|(_, v)| v.clone()).collect(),
                _ => Vec::new(),
            };
            let all_by_parent = by_parent.clone();
            // The deprecated function groups every item by parent as well.
            let blocks = classic_menu_to_blocks(&items, &all_by_parent, &mut serialize);
            let converter = classic_menu_to_blocks(&top, &by_parent, &mut serialize);
            let serialized: Vec<u8> = converter.iter().flat_map(|b| serialize(b)).collect();
            let list = |v: &[Value]| {
                let mut a = PhpArray::new();
                for (i, x) in v.iter().enumerate() {
                    a.insert(Key::Int(i as i64), x.clone());
                }
                Value::Array(a)
            };
            let mut keys = PhpArray::new();
            for (i, (k, _)) in by_parent.iter().enumerate() {
                keys.insert(
                    Key::Int(i as i64),
                    match k {
                        Key::Int(n) => Value::Int(*n),
                        Key::String(b) => Value::String(b.clone()),
                    },
                );
            }
            let (name, version, replacement) =
                block_core_navigation_parse_blocks_from_menu_items_deprecation();
            // The deprecated function notices once per (recursive) call.
            fn calls(items: &[Value], by_parent: &PhpArray) -> usize {
                let mut n = 1;
                for item in items {
                    let id = match item {
                        Value::Array(a) => a
                            .get(&Key::from_bytes(b"ID".to_vec()))
                            .cloned()
                            .unwrap_or(Value::Null),
                        _ => Value::Null,
                    };
                    let k = match &id {
                        Value::Int(i) => Key::Int(*i),
                        other => Key::from_bytes(other.to_string_bytes()),
                    };
                    if let Some(Value::Array(kids)) = by_parent.get(&k) {
                        let kids: Vec<Value> = kids.iter().map(|(_, v)| v.clone()).collect();
                        n += calls(&kids, by_parent);
                    }
                }
                n
            }
            let notice = json!([
                hex(name.as_bytes()),
                hex(replacement.as_bytes()),
                hex(version.as_bytes())
            ]);
            json!({
                "blocks": bo_out(&list(&blocks)),
                "grouped_keys": bo_out(&Value::Array(keys)),
                "converter": bo_out(&list(&converter)),
                "serialized": hex(&serialized),
                "notices": vec![notice; calls(&items, &all_by_parent)],
            })
        }
        other => return Err(format!("unknown block helper vector {other}").into()),
    })
}

/// `serialize_block()` of a parsed block array.
pub(crate) fn serialize_value(block: &Value) -> Vec<u8> {
    let Value::Array(a) = block else {
        return Vec::new();
    };
    let mut full = a.clone();
    if full.get(&Key::from_bytes(b"innerHTML".to_vec())).is_none() {
        full.insert(
            Key::from_bytes(b"innerHTML".to_vec()),
            Value::String(Vec::new()),
        );
    }
    wprs_blocks::render::block_from_value(&Value::Array(full))
        .ok()
        .and_then(|b| wprs_blocks::serialize::block(&b).ok())
        .unwrap_or_default()
}
