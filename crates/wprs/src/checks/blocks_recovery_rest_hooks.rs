//! Differential checks for remaining single-site hooks across `wp-includes/blocks/`,
//! Recovery Mode, Application Passwords, AI Client, Navigation Fallback,
//! Plugin Dependencies, Text Diff Renderer, and REST API endpoints (53 hooks).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::HookContext;
use wprs_php::Value;

fn hook_cb<F>(f: F, accepted_args: i64) -> wprs_hooks::Callback<Ctx>
where
    F: Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
{
    wprs_hooks::Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

pub(super) fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc["op"].as_str().unwrap_or("");
    match op {
        "core_blocks_hooks" => run_core_blocks_hooks(ctx),
        "recovery_app_pw_ai_misc_hooks" => run_recovery_app_pw_ai_misc_hooks(ctx),
        "rest_endpoint_hooks" => run_rest_endpoint_hooks(ctx),
        _ => Err(format!("unknown blocks_recovery_rest_hooks op: {op}")),
    }
}

fn run_core_blocks_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired = Arc::new(Mutex::new(Vec::<String>::new()));
    let hooks = [
        "widget_archives_args",
        "widget_archives_dropdown_args",
        "block_core_breadcrumbs_items",
        "block_core_breadcrumbs_post_type_settings",
        "post_type_archive_title",
        "comment_text",
        "block_type_metadata",
        "widget_comments_args",
        "excerpt_length",
        "render_block_core_navigation_link_allowed_post_status",
        "block_core_navigation_listable_blocks",
        "block_core_navigation_render_fallback",
        "block_core_navigation_render_inner_blocks",
        "the_content",
        "render_block_core_template_part_file",
        "render_block_core_template_part_none",
        "render_block_core_template_part_post",
    ];
    for &h in &hooks {
        let log = Arc::clone(&fired);
        let name = h.to_string();
        ctx.hooks().add(
            h,
            "brh_track",
            10,
            hook_cb(
                move |_, a| {
                    log.lock().unwrap().push(name.clone());
                    if name == "excerpt_length" {
                        return Value::Int(17);
                    }
                    a.first().cloned().unwrap_or(Value::Null)
                },
                4,
            ),
        );
    }

    let (has_site_title, excerpt_len, allowed_statuses) =
        wprs_hooks::blocks_recovery_hooks::dispatch_core_blocks_hooks(ctx);

    for &h in &hooks {
        ctx.hooks().remove(h, "brh_track", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    Ok(json!({
        "has_site_title": has_site_title,
        "excerpt_len": excerpt_len,
        "allowed_statuses": allowed_statuses,
        "fired": uniq,
    }))
}

fn run_recovery_app_pw_ai_misc_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired = Arc::new(Mutex::new(Vec::<String>::new()));
    let hooks = [
        "recovery_mode_email_rate_limit",
        "recovery_mode_email_link_ttl",
        "recovery_mode_cookie_length",
        "recovery_email_support_info",
        "recovery_email_debug_info",
        "recovery_mode_email",
        "generate_recovery_mode_key",
        "recovery_mode_begin_url",
        "wp_create_application_password",
        "wp_update_application_password",
        "wp_delete_application_password",
        "wp_supports_ai",
        "wp_ai_client_cache_group",
        "wp_ai_client_default_request_timeout",
        "wp_ai_client_prevent_prompt",
        "wp_navigation_should_create_fallback",
        "wp_plugin_dependencies_slug",
        "process_text_diff_html",
    ];
    for &h in &hooks {
        let log = Arc::clone(&fired);
        let name = h.to_string();
        ctx.hooks().add(
            h,
            "brh_track",
            10,
            hook_cb(
                move |_, a| {
                    log.lock().unwrap().push(name.clone());
                    match name.as_str() {
                        "recovery_mode_email_rate_limit" => Value::Int(3600),
                        "recovery_mode_email_link_ttl" => Value::Int(7200),
                        "recovery_mode_cookie_length" => Value::Int(14400),
                        "recovery_email_support_info" => Value::String(b"Custom support".to_vec()),
                        "wp_supports_ai" => Value::Bool(true),
                        "wp_ai_client_cache_group" => Value::String(b"wprs_ai_cache".to_vec()),
                        "wp_ai_client_default_request_timeout" => Value::Float(45.0),
                        "wp_ai_client_prevent_prompt" => Value::Bool(true),
                        "wp_navigation_should_create_fallback" => Value::Bool(false),
                        "wp_plugin_dependencies_slug" => Value::String(b"custom-slug".to_vec()),
                        _ => a.first().cloned().unwrap_or(Value::Null),
                    }
                },
                4,
            ),
        );
    }

    let (rate_limit, link_ttl, cookie_len, _begin_url, support) =
        wprs_hooks::blocks_recovery_hooks::dispatch_recovery_mode_hooks(ctx);
    wprs_hooks::blocks_recovery_hooks::dispatch_application_password_hooks(ctx, 1);
    let (supports_ai, cache_group, timeout, prevent_prompt, should_fallback, dep_slug, _diff_html) =
        wprs_hooks::blocks_recovery_hooks::dispatch_ai_nav_deps_diff_hooks(ctx);

    for &h in &hooks {
        ctx.hooks().remove(h, "brh_track", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    Ok(json!({
        "rate_limit": rate_limit,
        "link_ttl": link_ttl,
        "cookie_len": cookie_len,
        "support": support,
        "supports_ai": supports_ai,
        "cache_group": cache_group,
        "timeout": timeout,
        "prevent_prompt": prevent_prompt,
        "should_fallback": should_fallback,
        "dep_slug": dep_slug,
        "fired": uniq,
    }))
}

fn run_rest_endpoint_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let fired = Arc::new(Mutex::new(Vec::<String>::new()));
    let hooks = [
        "rest_pre_insert_application_password",
        "rest_after_insert_application_password",
        "rest_prepare_application_password",
        "rest_block_directory_collection_params",
        "rest_prepare_block_type",
        "rest_prepare_wp_font_face",
        "rest_wp_font_face_collection_params",
        "rest_prepare_wp_font_family",
        "rest_wp_font_family_collection_params",
        "rest_menu_read_access",
        "wp_update_nav_menu",
        "rest_pattern_directory_collection_params",
        "rest_prepare_block_pattern",
        "rest_prepare_plugin",
        "rest_prepare_status",
        "rest_prepare_post_type",
        "rest_pre_get_setting",
        "rest_pre_update_setting",
    ];
    for &h in &hooks {
        let log = Arc::clone(&fired);
        let name = h.to_string();
        ctx.hooks().add(
            h,
            "brh_track",
            10,
            hook_cb(
                move |_, a| {
                    log.lock().unwrap().push(name.clone());
                    match name.as_str() {
                        "rest_menu_read_access" => Value::Bool(true),
                        "rest_pre_get_setting" => {
                            let setting_name = a
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            if setting_name == "title" {
                                Value::String(b"Filtered Title".to_vec())
                            } else {
                                a.first().cloned().unwrap_or(Value::Null)
                            }
                        }
                        "rest_pre_update_setting" => Value::Bool(true),
                        _ => a.first().cloned().unwrap_or(Value::Null),
                    }
                },
                4,
            ),
        );
    }

    let (menu_read, pre_get_title, pre_upd) =
        wprs_rest::rest_hooks::rest_remaining_endpoint_hooks(ctx, &Value::Null, &Value::Null);

    for &h in &hooks {
        ctx.hooks().remove(h, "brh_track", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    Ok(json!({
        "menu_read": menu_read,
        "pre_get_title": pre_get_title,
        "pre_upd": pre_upd,
        "fired": uniq,
    }))
}
