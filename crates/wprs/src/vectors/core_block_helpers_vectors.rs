//! Development-only JSON transport for `core_block_helpers.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::core_block_helpers as cbh;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use wprs_php::{PhpArray, Value};

fn parse_nav_entities(v: &Json) -> Vec<cbh::NavEntity> {
    let mut out = Vec::new();
    if let Some(arr) = v.as_array() {
        for item in arr {
            out.push(cbh::NavEntity {
                entity_type: item["entity_type"].as_str().unwrap_or("other").to_string(),
                name: item["name"].as_str().unwrap_or_default().to_string(),
                label: item["label"].as_str().unwrap_or_default().to_string(),
                builtin: item["builtin"].as_bool().unwrap_or(false),
                singular_name: item["singular_name"].as_str().map(String::from),
                item_link: item["item_link"].as_str().map(String::from),
                item_link_description: item["item_link_description"].as_str().map(String::from),
            });
        }
    }
    out
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != "styles_for_block_core_search" {
        return Err(format!("unknown core-block-helpers vector {function}").into());
    }
    let name = input["fn"].as_str().unwrap_or_default();
    let args: Vec<Value> = match bo_in(&input["args"]) {
        Value::Array(a) => a.iter().map(|(_, v)| v.clone()).collect(),
        _ => Vec::new(),
    };
    let mut ctx = CommentVecCtx::default();

    match name {
        "wp_add_block_state_style_rule" => {
            let mut css_rules = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let state = args.get(1).cloned().unwrap_or(Value::Null);
            let selector = args.get(2).cloned().unwrap_or(Value::Null);
            let style = args.get(3).cloned().unwrap_or(Value::Null);
            let rules_group = args.get(4);
            cbh::wp_add_block_state_style_rule(
                &mut ctx,
                &mut css_rules,
                &state,
                &selector,
                &style,
                rules_group,
            );
            Ok(json!({ "rules": bo_out(&Value::Array(css_rules)) }))
        }
        "wp_enqueue_block_style_variation_styles" => {
            let mut q = Vec::new();
            cbh::wp_enqueue_block_style_variation_styles(&mut q);
            Ok(json!({ "enqueued": q.contains(&"block-style-variation-styles".to_string()) }))
        }
        "wp_enqueue_block_custom_css" => {
            let mut q = Vec::new();
            cbh::wp_enqueue_block_custom_css(&mut q);
            Ok(json!({ "enqueued": q.contains(&"wp-block-custom-css".to_string()) }))
        }
        "get_typography_styles_for_block_core_search" => {
            let attrs = args
                .first()
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let global = input
                .get("global_settings")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let res = cbh::get_typography_styles_for_block_core_search(&attrs, &global);
            Ok(json!({ "ret": bo_out(&Value::String(res.into_bytes())) }))
        }
        "styles_for_block_core_search" => {
            let attrs = args
                .first()
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let global = input
                .get("global_settings")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let res = cbh::styles_for_block_core_search(&mut ctx, &attrs, &global);
            Ok(json!({ "ret": bo_out(&Value::Array(res)) }))
        }
        "get_block_core_avatar_border_attributes" => {
            let attrs = args
                .first()
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let res = cbh::get_block_core_avatar_border_attributes(&mut ctx, &attrs);
            Ok(json!({ "ret": bo_out(&Value::Array(res)) }))
        }
        "get_block_core_post_featured_image_border_attributes" => {
            let attrs = args
                .first()
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let res = cbh::get_block_core_post_featured_image_border_attributes(&mut ctx, &attrs);
            Ok(json!({ "ret": bo_out(&Value::Array(res)) }))
        }
        "get_block_core_post_featured_image_overlay_element_markup" => {
            let attrs = args
                .first()
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let res =
                cbh::get_block_core_post_featured_image_overlay_element_markup(&mut ctx, &attrs);
            Ok(json!({ "ret": bo_out(&Value::String(res.into_bytes())) }))
        }
        "block_core_home_link_build_li_wrapper_attributes" => {
            let context = args
                .first()
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let is_front = input["is_front_page"].as_bool().unwrap_or(false);
            let is_home = input["is_home"].as_bool().unwrap_or(false);
            let page_for_posts = input["page_for_posts"].as_i64().unwrap_or(0);
            let queried_id = input["queried_object_id"].as_i64().unwrap_or(0);
            let res = cbh::block_core_home_link_build_li_wrapper_attributes(
                &mut ctx,
                &context,
                is_front,
                is_home,
                page_for_posts,
                queried_id,
            );
            Ok(json!({ "ret": bo_out(&Value::String(res.into_bytes())) }))
        }
        "build_variation_for_navigation_link" => {
            let entities = parse_nav_entities(&input["entities"]);
            let entity = entities.first().expect("entity");
            let kind = input["kind"].as_str().unwrap_or("post-type");
            let res = cbh::build_variation_for_navigation_link(entity, kind);
            Ok(json!({ "ret": bo_out(&Value::Array(res)) }))
        }
        "block_core_navigation_link_build_variations" => {
            let pts = parse_nav_entities(&input["post_types"]);
            let taxs = parse_nav_entities(&input["taxonomies"]);
            let res = cbh::block_core_navigation_link_build_variations(&pts, &taxs);
            Ok(json!({ "ret": bo_out(&Value::Array(res)) }))
        }
        "block_core_navigation_link_filter_variations" => {
            let existing = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let block_name = input["block_name"].as_str().unwrap_or_default();
            let pts = parse_nav_entities(&input["post_types"]);
            let taxs = parse_nav_entities(&input["taxonomies"]);
            let res = cbh::block_core_navigation_link_filter_variations(
                &existing, block_name, &pts, &taxs,
            );
            Ok(json!({ "ret": bo_out(&Value::Array(res)) }))
        }
        "block_core_post_terms_build_variations" => {
            let taxs = parse_nav_entities(&input["taxonomies"]);
            let res = cbh::block_core_post_terms_build_variations(&taxs);
            Ok(json!({ "ret": bo_out(&Value::Array(res)) }))
        }
        "block_core_navigation_sort_menu_items_by_parent_id" => {
            let items = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let res = cbh::block_core_navigation_sort_menu_items_by_parent_id(&items);
            Ok(json!({ "ret": bo_out(&Value::Array(res)) }))
        }
        "block_core_page_list_render_nested_page_list" => {
            let sub_vis = input["submenu_visibility"].as_str().unwrap_or("hover");
            let show_icons = input["show_submenu_icons"].as_bool().unwrap_or(false);
            let is_nav = input["is_navigation_child"].as_bool().unwrap_or(false);
            let nested_pages = args
                .first()
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let is_nested = input["is_nested"].as_bool().unwrap_or(false);
            let ancestors: Vec<i64> = input["active_page_ancestor_ids"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_i64).collect())
                .unwrap_or_default();
            let colors = args
                .get(1)
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let depth = input["depth"].as_i64().unwrap_or(0);
            let front_page_id = input["front_page_id"].as_i64().unwrap_or(0);
            let res = cbh::block_core_page_list_render_nested_page_list(
                &mut ctx,
                sub_vis,
                show_icons,
                is_nav,
                &nested_pages,
                is_nested,
                &ancestors,
                &colors,
                depth,
                front_page_id,
            );
            let val = match res {
                Some(s) => Value::String(s.into_bytes()),
                None => Value::Null,
            };
            Ok(json!({ "ret": bo_out(&val) }))
        }
        "register_block_core_footnotes_post_meta" => {
            let mut pts = Vec::new();
            if let Some(arr) = input["post_types"].as_array() {
                for p in arr {
                    pts.push(cbh::PostTypeSupportInfo {
                        name: p["name"].as_str().unwrap_or_default().to_string(),
                        show_in_rest: p["show_in_rest"].as_bool().unwrap_or(false),
                        editor: p["editor"].as_bool().unwrap_or(false),
                        custom_fields: p["custom_fields"].as_bool().unwrap_or(false),
                        revisions: p["revisions"].as_bool().unwrap_or(false),
                    });
                }
            }
            let reg = cbh::register_block_core_footnotes_post_meta(&pts);
            Ok(json!({ "registered": reg }))
        }
        "wp_add_footnotes_to_revision" => {
            let fields = match args.first() {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let res = cbh::wp_add_footnotes_to_revision(fields);
            Ok(json!({ "ret": bo_out(&Value::Array(res)) }))
        }
        "wp_get_footnotes_from_revision" => {
            let mut meta = BTreeMap::new();
            let rev_id = input["revision_id"].as_i64().unwrap_or(0);
            let field = input["field"].as_str().unwrap_or("footnotes");
            if let Some(v) = input.get("meta_value")
                && !v.is_null()
            {
                meta.insert((rev_id, field.to_string()), bo_in(v));
            }
            let res = cbh::wp_get_footnotes_from_revision(&meta, rev_id, field);
            Ok(json!({ "ret": bo_out(&res) }))
        }
        "register_block_core_site_logo_setting" => {
            let mut env = cbh::SiteLogoEnv::default();
            cbh::register_block_core_site_logo_setting(&mut env);
            let s = env
                .registered_settings
                .remove("site_logo")
                .unwrap_or_default();
            Ok(json!({ "setting": bo_out(&Value::Array(s)) }))
        }
        "register_block_core_site_icon_setting" => {
            let mut env = cbh::SiteLogoEnv::default();
            cbh::register_block_core_site_icon_setting(&mut env);
            let s = env
                .registered_settings
                .remove("site_icon")
                .unwrap_or_default();
            Ok(json!({ "setting": bo_out(&Value::Array(s)) }))
        }
        "_override_custom_logo_theme_mod" => {
            let mut env = cbh::SiteLogoEnv::default();
            if let Some(sl) = input.get("site_logo")
                && !sl.is_null()
            {
                env.options.insert("site_logo".to_string(), bo_in(sl));
            }
            let custom = args.first().cloned().unwrap_or(Value::Bool(false));
            let res = cbh::_override_custom_logo_theme_mod(&env, custom);
            Ok(json!({ "ret": bo_out(&res) }))
        }
        "_sync_custom_logo_to_site_logo" => {
            let mut env = cbh::SiteLogoEnv::default();
            if let Some(sl) = input.get("initial_site_logo")
                && !sl.is_null()
            {
                env.options.insert("site_logo".to_string(), bo_in(sl));
            }
            let val = args.first().cloned().unwrap_or(Value::Null);
            let ret = cbh::_sync_custom_logo_to_site_logo(&mut env, val);
            let opt = env
                .options
                .get("site_logo")
                .cloned()
                .unwrap_or(Value::Bool(false));
            Ok(json!({ "ret": bo_out(&ret), "site_logo": bo_out(&opt) }))
        }
        "_delete_site_logo_on_remove_custom_logo" => {
            let mut env = cbh::SiteLogoEnv {
                ignore_site_logo_changes: input["ignore"].as_bool().unwrap_or(false),
                ..Default::default()
            };
            if let Some(sl) = input.get("initial_site_logo")
                && !sl.is_null()
            {
                env.options.insert("site_logo".to_string(), bo_in(sl));
            }
            let old_val = args
                .first()
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            let new_val = args
                .get(1)
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            cbh::_delete_site_logo_on_remove_custom_logo(&mut env, &old_val, &new_val);
            let opt = env
                .options
                .get("site_logo")
                .cloned()
                .unwrap_or(Value::Bool(false));
            Ok(json!({ "site_logo": bo_out(&opt) }))
        }
        "_delete_site_logo_on_remove_theme_mods" => {
            let mut env = cbh::SiteLogoEnv {
                ignore_site_logo_changes: input["ignore"].as_bool().unwrap_or(false),
                supports_custom_logo: input["supports_custom_logo"].as_bool().unwrap_or(false),
                ..Default::default()
            };
            if let Some(sl) = input.get("initial_site_logo")
                && !sl.is_null()
            {
                env.options.insert("site_logo".to_string(), bo_in(sl));
            }
            cbh::_delete_site_logo_on_remove_theme_mods(&mut env);
            let opt = env
                .options
                .get("site_logo")
                .cloned()
                .unwrap_or(Value::Bool(false));
            Ok(json!({ "site_logo": bo_out(&opt) }))
        }
        "_delete_site_logo_on_remove_custom_logo_on_setup_theme" => {
            let mut env = cbh::SiteLogoEnv {
                stylesheet: input["stylesheet"]
                    .as_str()
                    .unwrap_or("twentytwentyfive")
                    .to_string(),
                ..Default::default()
            };
            cbh::_delete_site_logo_on_remove_custom_logo_on_setup_theme(&mut env);
            let hooks: Vec<Json> = env
                .actions
                .into_iter()
                .map(|(h, cb, p, a)| json!([h, cb, p, a]))
                .collect();
            Ok(json!({ "hooks": hooks }))
        }
        "_delete_custom_logo_on_remove_site_logo" => {
            let mut env = cbh::SiteLogoEnv::default();
            if let Some(cl) = input.get("initial_custom_logo")
                && !cl.is_null()
            {
                env.theme_mods.insert("custom_logo".to_string(), bo_in(cl));
            }
            cbh::_delete_custom_logo_on_remove_site_logo(&mut env);
            let has_mod = env.theme_mods.contains_key("custom_logo");
            Ok(json!({ "has_custom_logo": has_mod, "ignore_after": env.ignore_site_logo_changes }))
        }
        "wp_get_theme_preview_path" => {
            let current = args.first().cloned();
            let can_switch = input["can_switch"].as_bool().unwrap_or(false);
            let get_param = input["get_param"].as_str();
            let filter = input["current_filter"].as_str().unwrap_or("stylesheet");
            let mut themes = BTreeMap::new();
            if let Some(obj) = input["themes"].as_object() {
                for (k, v) in obj {
                    themes.insert(
                        k.clone(),
                        cbh::ThemePreviewInfo {
                            stylesheet: v["stylesheet"].as_str().unwrap_or(k).to_string(),
                            template: v["template"].as_str().unwrap_or(k).to_string(),
                            has_error: v["has_error"].as_bool().unwrap_or(false),
                        },
                    );
                }
            }
            let res = cbh::wp_get_theme_preview_path(
                &mut ctx, current, can_switch, get_param, filter, &themes,
            );
            Ok(json!({ "ret": bo_out(&res) }))
        }
        "wp_attach_theme_preview_middleware" => {
            let can_switch = input["can_switch"].as_bool().unwrap_or(false);
            let get_param = input["get_param"].as_str().unwrap_or_default();
            let res = cbh::wp_attach_theme_preview_middleware(&mut ctx, can_switch, get_param);
            let val = match res {
                Some(s) => Value::String(s.into_bytes()),
                None => Value::Null,
            };
            Ok(json!({ "script": bo_out(&val) }))
        }
        "wp_block_theme_activate_nonce" => {
            let nonce = input["nonce"].as_str().unwrap_or_default();
            let res = cbh::wp_block_theme_activate_nonce(nonce);
            Ok(json!({ "html": bo_out(&Value::String(res.into_bytes())) }))
        }
        "wp_initialize_theme_preview_hooks" => {
            let get_param = input["get_param"].as_str();
            let hooks = cbh::wp_initialize_theme_preview_hooks(get_param);
            let out: Vec<Json> = hooks.into_iter().map(|(h, cb)| json!([h, cb])).collect();
            Ok(json!({ "hooks": out }))
        }
        "wp_enqueue_block_template_skip_link" => {
            let mut has_footer = input["has_footer_action"].as_bool().unwrap_or(false);
            let supports = input["supports_block_templates"].as_bool().unwrap_or(false);
            let content = input["template_content"].as_str().unwrap_or_default();
            let mut enqueued = Vec::new();
            cbh::wp_enqueue_block_template_skip_link(
                &mut has_footer,
                supports,
                content,
                &mut enqueued,
            );
            Ok(json!({
                "has_footer_after": has_footer,
                "enqueued": enqueued.contains(&"wp-block-template-skip-link".to_string()),
            }))
        }
        "wp_enable_block_templates" => {
            let is_block = input["is_block_theme"].as_bool().unwrap_or(false);
            let has_tj = input["has_theme_json"].as_bool().unwrap_or(false);
            let mut supports = input["initial_supports"].as_bool().unwrap_or(false);
            cbh::wp_enable_block_templates(is_block, has_tj, &mut supports);
            Ok(json!({ "supports": supports }))
        }
        "block_core_calendar_has_published_posts" => {
            let mut env = cbh::CalendarEnv {
                is_multisite: input["is_multisite"].as_bool().unwrap_or(false),
                post_count: input["post_count"].as_i64().unwrap_or(0),
                cached_option: input
                    .get("cached_option")
                    .filter(|v| !v.is_null())
                    .map(bo_in),
                db_has_published_post: input["db_has_published_post"].as_bool().unwrap_or(false),
                update_calls: 0,
            };
            let ret = cbh::block_core_calendar_has_published_posts(&mut env);
            Ok(json!({ "ret": ret, "updated": env.update_calls > 0 }))
        }
        "block_core_calendar_update_has_published_posts" => {
            let mut env = cbh::CalendarEnv {
                db_has_published_post: input["db_has_published_post"].as_bool().unwrap_or(false),
                ..Default::default()
            };
            let ret = cbh::block_core_calendar_update_has_published_posts(&mut env);
            Ok(json!({
                "ret": ret,
                "option": bo_out(env.cached_option.as_ref().unwrap_or(&Value::Null)),
            }))
        }
        "block_core_calendar_update_has_published_post_on_delete" => {
            let mut env = cbh::CalendarEnv {
                db_has_published_post: input["db_has_published_post"].as_bool().unwrap_or(false),
                ..Default::default()
            };
            let post = input["post"].as_object().map(|o| {
                (
                    o["post_status"].as_str().unwrap_or_default(),
                    o["post_type"].as_str().unwrap_or_default(),
                )
            });
            cbh::block_core_calendar_update_has_published_post_on_delete(&mut env, post);
            Ok(json!({ "updated": env.update_calls > 0 }))
        }
        "block_core_calendar_update_has_published_post_on_transition_post_status" => {
            let mut env = cbh::CalendarEnv {
                db_has_published_post: input["db_has_published_post"].as_bool().unwrap_or(false),
                ..Default::default()
            };
            let new_st = input["new_status"].as_str().unwrap_or_default();
            let old_st = input["old_status"].as_str().unwrap_or_default();
            let pt = input["post_type"].as_str().unwrap_or_default();
            cbh::block_core_calendar_update_has_published_post_on_transition_post_status(
                &mut env, new_st, old_st, pt,
            );
            Ok(json!({ "updated": env.update_calls > 0 }))
        }
        _ => Err(format!("unknown core-block-helpers fn {name}").into()),
    }
}
