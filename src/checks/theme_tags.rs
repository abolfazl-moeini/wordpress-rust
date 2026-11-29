//! `wprs query-check --tags`: replay general-template.php template-tag calls
//! against a simulated main query, for comparison with
//! `harness/php/theme-tags-check.php`. Test tooling only.
//!
//! To cover another function, add one arm to `call`.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::path::Path;
use std::sync::Arc;
use wprs_theme::classic::{self, datetime, general};

#[path = "block_hooks.rs"]
mod block_hooks;
#[path = "blocks_recovery_rest_hooks.rs"]
mod blocks_recovery_rest_hooks;
#[path = "comment_php_hooks.rs"]
mod comment_php_hooks;
#[path = "comment_template_hooks.rs"]
mod comment_template_hooks;
#[path = "core_classes_batch1.rs"]
mod core_classes_batch1;
#[path = "core_classes_batch10.rs"]
mod core_classes_batch10;
#[path = "core_classes_batch11.rs"]
mod core_classes_batch11;
#[path = "core_classes_batch12.rs"]
mod core_classes_batch12;
#[path = "core_classes_batch13.rs"]
mod core_classes_batch13;
#[path = "core_classes_batch14.rs"]
mod core_classes_batch14;
#[path = "core_classes_batch15.rs"]
mod core_classes_batch15;
#[path = "core_classes_batch16.rs"]
mod core_classes_batch16;
#[path = "core_classes_batch17.rs"]
mod core_classes_batch17;
#[path = "core_classes_batch2.rs"]
mod core_classes_batch2;
#[path = "core_classes_batch3.rs"]
mod core_classes_batch3;
#[path = "core_classes_batch4.rs"]
mod core_classes_batch4;
#[path = "core_classes_batch5.rs"]
mod core_classes_batch5;
#[path = "core_classes_batch6.rs"]
mod core_classes_batch6;
#[path = "core_classes_batch7.rs"]
mod core_classes_batch7;
#[path = "core_classes_batch8.rs"]
mod core_classes_batch8;
#[path = "core_classes_batch9.rs"]
mod core_classes_batch9;
#[path = "core_misc_hooks.rs"]
mod core_misc_hooks;
#[path = "cron_hooks.rs"]
mod cron_hooks;
#[path = "customize_api.rs"]
mod customize_api;
#[path = "editor_hooks.rs"]
mod editor_hooks;
#[path = "feed_hooks.rs"]
mod feed_hooks;
#[path = "feed_tpl_http_loader_hooks.rs"]
mod feed_tpl_http_loader_hooks;
#[path = "formatting_hooks.rs"]
mod formatting_hooks;
#[path = "functions_hooks.rs"]
mod functions_hooks;
#[path = "general_template_hooks.rs"]
mod general_template_hooks;
#[path = "http_ability_hooks.rs"]
mod http_ability_hooks;
#[path = "link_template_hooks.rs"]
mod link_template_hooks;
#[path = "load_adminbar_theme_hooks.rs"]
mod load_adminbar_theme_hooks;
#[path = "pluggable_comment_query_hooks.rs"]
mod pluggable_comment_query_hooks;
#[path = "post_template_hooks.rs"]
mod post_template_hooks;
#[path = "rest_api_hooks.rs"]
mod rest_api_hooks;
#[path = "script_loader_hooks.rs"]
mod script_loader_hooks;
#[path = "theme_hooks.rs"]
mod theme_hooks;
#[path = "widget_wp_hooks.rs"]
mod widget_wp_hooks;
#[path = "xmlrpc_server_hooks.rs"]
mod xmlrpc_server_hooks;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn text_json(bytes: Vec<u8>) -> Json {
    json!(String::from_utf8_lossy(&bytes))
}

fn value_json(value: wprs_php::Value) -> Json {
    match value {
        wprs_php::Value::Bool(b) => json!(b),
        wprs_php::Value::Int(n) => json!(n),
        wprs_php::Value::Null => Json::Null,
        other => text_json(other.to_string_bytes()),
    }
}

fn post_arg(args: &[Json], index: usize) -> Option<i64> {
    args.get(index).and_then(Json::as_i64)
}

fn optional(value: Option<Vec<u8>>) -> Json {
    value.map_or(Json::Null, text_json)
}

fn arg_str(args: &[Json], index: usize, default: &str) -> String {
    args.get(index)
        .and_then(Json::as_str)
        .unwrap_or(default)
        .to_owned()
}

fn arg_bool(args: &[Json], index: usize, default: bool) -> bool {
    args.get(index).map_or(default, |v| match v {
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Json::String(s) => !s.is_empty() && s != "0",
        Json::Null => false,
        _ => true,
    })
}

/// One tag call: the return value (null for void functions).
/// post-template.php tags in src/post_template.rs.
const POST_TEMPLATE_TAGS: &[&str] = &[
    "get_the_ID",
    "the_ID",
    "the_title",
    "the_title_attribute",
    "get_the_guid",
    "has_excerpt",
    "has_post_parent",
    "get_page_template_slug",
    "is_page_template",
    "post_custom",
    "wp_link_pages",
];

fn post_template_tag(
    ctx: &mut Ctx,
    name: &str,
    args: &[Json],
) -> std::result::Result<Json, wprs_theme::ThemeError> {
    use crate::post_template as pt;
    let fail = |e: String| wprs_theme::ThemeError::Unsupported(e);
    let arg = |i: usize| {
        args.get(i).map_or(wprs_php::Value::Null, |a| {
            wprs_php::Value::from_json(a.clone())
        })
    };
    let present = |i: usize| args.get(i).is_some();
    let echo_ret = |ctx: &mut Ctx, (ret, out): (wprs_php::Value, Vec<u8>)| {
        classic::echo(ctx, out);
        value_json(ret)
    };
    Ok(match name {
        "get_the_ID" => value_json(pt::get_the_id(ctx)),
        "the_ID" => {
            let id = pt::get_the_id(ctx);
            classic::echo(ctx, id.to_string_bytes());
            Json::Null
        }
        "the_title" => {
            let before = if present(0) {
                arg(0).to_string_bytes()
            } else {
                Vec::new()
            };
            let after = if present(1) {
                arg(1).to_string_bytes()
            } else {
                Vec::new()
            };
            let display = if present(2) { arg(2).to_bool() } else { true };
            let r = pt::the_title(ctx, &before, &after, display).map_err(fail)?;
            echo_ret(ctx, r)
        }
        "the_title_attribute" => {
            let r = pt::the_title_attribute(ctx, &arg(0)).map_err(fail)?;
            echo_ret(ctx, r)
        }
        "get_the_guid" => value_json(pt::get_the_guid(ctx, &arg(0)).map_err(fail)?),
        "has_excerpt" => json!(pt::has_excerpt(ctx, &arg(0)).map_err(fail)?),
        "has_post_parent" => json!(pt::has_post_parent(ctx, &arg(0)).map_err(fail)?),
        "get_page_template_slug" => {
            value_json(pt::get_page_template_slug(ctx, &arg(0)).map_err(fail)?)
        }
        "is_page_template" => json!(pt::is_page_template(ctx, &arg(0)).map_err(fail)?),
        "post_custom" => {
            let v = pt::post_custom(ctx, &arg(0)).map_err(fail)?;
            match v {
                wprs_php::Value::Array(a) => {
                    Json::Array(a.iter().map(|(_, x)| value_json(x.clone())).collect())
                }
                other => value_json(other),
            }
        }
        _ => {
            let r = pt::wp_link_pages(ctx, &arg(0)).map_err(fail)?;
            echo_ret(ctx, r)
        }
    })
}

fn call(
    ctx: &mut Ctx,
    name: &str,
    args: &[Json],
    current: Option<&wprs_query::Row>,
) -> std::result::Result<Json, wprs_theme::ThemeError> {
    Ok(match name {
        "wprs_list_comments" => list_comments(ctx, args)?,
        _ if POST_TEMPLATE_TAGS.contains(&name) => post_template_tag(ctx, name, args)?,
        // add_filter( $hook, '__return_*', $priority ) / remove_filter with
        // core's constant callbacks.
        "add_filter" | "remove_filter" => {
            use wprs_hooks::HookContext;
            let hook = arg_str(args, 0, "");
            let callback = arg_str(args, 1, "");
            let priority = args.get(2).and_then(Json::as_i64).unwrap_or(10);
            let constant = match callback.as_str() {
                "__return_true" => wprs_php::Value::Bool(true),
                "__return_false" => wprs_php::Value::Bool(false),
                "__return_zero" => wprs_php::Value::Int(0),
                "__return_empty_array" => wprs_php::Value::Array(wprs_php::PhpArray::new()),
                "__return_null" => wprs_php::Value::Null,
                "__return_empty_string" => wprs_php::Value::String(Vec::new()),
                _ => {
                    return Err(wprs_theme::ThemeError::Unsupported(format!(
                        "callback {callback}"
                    )));
                }
            };
            let done = if name == "add_filter" {
                ctx.hooks().add(
                    &hook,
                    &callback,
                    priority,
                    wprs_hooks::Callback {
                        function: std::sync::Arc::new(move |_, _: &[wprs_php::Value]| {
                            constant.clone()
                        }),
                        accepted_args: 1,
                    },
                )
            } else {
                ctx.hooks().remove(&hook, &callback, priority)
            };
            Json::Bool(done)
        }
        "wprs_ping_setup" => {
            crate::comment_pings::allow_loopback_port(
                ctx,
                args.first().and_then(Json::as_i64).unwrap_or(0),
            );
            Json::Null
        }
        "wprs_discover_pingback" => {
            let url = arg_str(args, 0, "");
            match crate::comment_pings::discover_pingback_server_uri(ctx, &url)
                .map_err(wprs_theme::ThemeError::Unsupported)?
            {
                Some(found) => json!(found),
                None => json!(false),
            }
        }
        "wprs_trackback" => crate::comment_pings::scenario_trackback(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_do_all_trackbacks" => crate::comment_pings::scenario_do_all_trackbacks(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_weblog_ping" => crate::comment_pings::scenario_weblog_ping(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_pingback" => crate::comment_pings::scenario_pingback(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_ixr_client" => crate::comment_pings::scenario_ixr_client(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_ixr_introspection" => crate::comment_pings::scenario_ixr_introspection(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_xmlrpc_hooks" => {
            crate::xmlrpc::scenario_hooks(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_customize_api" => {
            customize_api::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_feed_hooks" => {
            feed_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_formatting_hooks" => {
            formatting_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_cron_hooks" => {
            cron_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_post_template_hooks" => {
            post_template_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_general_template_hooks" => {
            general_template_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_link_template_hooks" => {
            link_template_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_comment_template_hooks" => {
            comment_template_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_theme_hooks" => {
            theme_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_functions_hooks" => {
            functions_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_script_loader_hooks" => {
            script_loader_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_xmlrpc_server_hooks" => {
            xmlrpc_server_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_load_adminbar_theme_hooks" => load_adminbar_theme_hooks::run(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_http_ability_hooks" => {
            http_ability_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_block_hooks" => {
            block_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_editor_hooks" => {
            editor_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_pluggable_cq_hooks" => pluggable_comment_query_hooks::run(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_feed_tpl_http_loader_hooks" => feed_tpl_http_loader_hooks::run(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_comment_php_hooks" => {
            comment_php_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_rest_api_hooks" => {
            rest_api_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_widget_wp_hooks" => {
            widget_wp_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_misc_hooks" => {
            core_misc_hooks::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_blocks_recovery_rest_hooks" => blocks_recovery_rest_hooks::run(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_core_classes_batch1" => {
            core_classes_batch1::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch2" => {
            core_classes_batch2::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch3" => {
            core_classes_batch3::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch4" => {
            core_classes_batch4::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch5" => {
            core_classes_batch5::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch6" => {
            core_classes_batch6::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch7" => {
            core_classes_batch7::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch8" => {
            core_classes_batch8::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch9" => {
            core_classes_batch9::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch10" => {
            core_classes_batch10::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch11" => {
            core_classes_batch11::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch12" => {
            core_classes_batch12::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch13" => {
            core_classes_batch13::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch14" => {
            core_classes_batch14::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch15" => {
            core_classes_batch15::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch16" => {
            core_classes_batch16::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_core_classes_batch17" => {
            core_classes_batch17::run(ctx, args).map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_do_trackbacks" => crate::comment_pings::scenario_do_trackbacks(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_wp_comment_magic" => crate::comment_maintenance::wp_comment_magic(ctx, args)
            .map_err(wprs_theme::ThemeError::Unsupported)?,
        "wprs_comment_type_batch" => {
            crate::comment_maintenance::scenario(ctx, args.first().unwrap_or(&Json::Null))
                .map_err(wprs_theme::ThemeError::Unsupported)?
        }
        "wprs_the_widget" | "wprs_widget_form" | "wprs_widget_update" => {
            core_widget(ctx, name, args)?
        }
        _ if matches!(
            name,
            "get_comment_count" | "get_approved_comments" | "get_lastcommentmodified"
        ) =>
        {
            comment_db_tag(ctx, name, args)?
        }
        _ if name.contains("comment")
            || name.contains("trackback")
            || name.ends_with("reply_link")
            || name == "pings_open" =>
        {
            comment_tag(ctx, name, args, current)?
        }
        "get_bloginfo" => text_json(general::get_bloginfo_filtered(
            ctx,
            &arg_str(args, 0, ""),
            &arg_str(args, 1, "raw"),
        )?),
        "bloginfo" => {
            general::bloginfo(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "get_language_attributes" => text_json(general::get_language_attributes_doctype(
            ctx,
            &arg_str(args, 0, "html"),
        )?),
        "language_attributes" => {
            general::language_attributes_doctype(ctx, &arg_str(args, 0, "html"))?;
            Json::Null
        }
        "get_search_query" => text_json(general::get_search_query(ctx, arg_bool(args, 0, true))?),
        "body_class" => {
            general::body_class(ctx)?;
            Json::Null
        }
        "post_class" => {
            classic::post::post_class(ctx)?;
            Json::Null
        }
        "the_content" => {
            classic::post::the_content(ctx, None)?;
            Json::Null
        }
        "get_the_content" => text_json(classic::post::get_the_content(ctx, None)?),
        "the_excerpt" => {
            classic::post::the_excerpt(ctx)?;
            Json::Null
        }
        "wp_link_pages" => text_json(classic::post_template::wp_link_pages(ctx)?),
        "wp_page_menu" => optional(classic::page_list::wp_page_menu(
            ctx,
            &wprs_php::Value::from_json(args.first().cloned().unwrap_or(Json::Array(Vec::new()))),
        )?),
        "wp_dropdown_pages" => text_json(classic::page_list::wp_dropdown_pages(
            ctx,
            &wprs_php::Value::from_json(
                args.first().cloned().unwrap_or(Json::String(String::new())),
            ),
        )?),
        "wp_list_pages" => optional(classic::page_list::wp_list_pages(
            ctx,
            &wprs_php::Value::from_json(
                args.first().cloned().unwrap_or(Json::String(String::new())),
            ),
        )?),
        "get_the_guid" => text_json(classic::post_template::get_the_guid(
            ctx,
            &json_php(args.first().unwrap_or(&Json::Null)),
        )?),
        "wp_post_revision_title_expanded" => {
            value_json(classic::post_template::wp_post_revision_title_expanded(
                ctx,
                &json_php(args.first().unwrap_or(&Json::Null)),
                arg_bool(args, 1, true),
            )?)
        }
        "wp_list_post_revisions" => {
            classic::post_template::wp_list_post_revisions(
                ctx,
                &json_php(args.first().unwrap_or(&Json::Null)),
                arg_str(args, 1, "all").as_bytes(),
            )?;
            Json::Null
        }
        "wp_post_revision_title" => value_json(classic::post_template::wp_post_revision_title(
            ctx,
            &wprs_php::Value::from_json(args.first().cloned().unwrap_or(Json::Null)),
            arg_bool(args, 1, true),
        )?),
        "_wp_link_page" => {
            let post = wprs_feeds::FeedContext::feed_state(ctx).post.clone();
            match post {
                Some(post) => text_json(
                    wprs_feeds::content::wp_link_page(
                        ctx,
                        &post,
                        args.first().and_then(Json::as_i64).unwrap_or(1),
                    )
                    .map_err(|e| wprs_theme::ThemeError::Unsupported(format!("{e:?}")))?,
                ),
                None => {
                    return Err(wprs_theme::ThemeError::Unsupported(
                        "_wp_link_page without a post".into(),
                    ));
                }
            }
        }
        "wp_get_attachment_link" => text_json(classic::post_template::wp_get_attachment_link(
            ctx,
            &wprs_php::Value::from_json(args.first().cloned().unwrap_or(Json::Null)),
            arg_str(args, 1, "thumbnail").as_bytes(),
            arg_bool(args, 2, false),
            &wprs_php::Value::from_json(args.get(4).cloned().unwrap_or(Json::Bool(false))),
        )?),
        "the_attachment_link" => {
            classic::post_template::the_attachment_link(
                ctx,
                &wprs_php::Value::from_json(args.first().cloned().unwrap_or(Json::Null)),
                arg_bool(args, 1, false),
                arg_bool(args, 3, false),
            )?;
            Json::Null
        }
        "the_meta" => {
            classic::post_template::the_meta(ctx)?;
            Json::Null
        }
        "the_ID" => {
            classic::post_template::the_id(ctx)?;
            Json::Null
        }
        "get_the_ID" => {
            let post = wprs_feeds::FeedContext::feed_state(ctx).post.clone();
            value_json(wprs_query::post_template::get_the_id(post.as_ref()))
        }
        "the_title" => optional(classic::post_template::the_title(
            ctx,
            arg_str(args, 0, "").as_bytes(),
            arg_str(args, 1, "").as_bytes(),
            arg_bool(args, 2, true),
        )?),
        "the_title_attribute" => optional(classic::post_template::the_title_attribute(
            ctx,
            &wprs_php::Value::from_json(
                args.first().cloned().unwrap_or(Json::String(String::new())),
            ),
        )?),
        "has_excerpt" => json!(classic::post_template::has_excerpt(
            ctx,
            &wprs_php::Value::from_json(args.first().cloned().unwrap_or(Json::Null)),
        )?),
        "has_post_parent" => json!(classic::post_template::has_post_parent(
            ctx,
            &wprs_php::Value::from_json(args.first().cloned().unwrap_or(Json::Null)),
        )?),
        "get_page_template_slug" => value_json(classic::post_template::get_page_template_slug(
            ctx,
            &wprs_php::Value::from_json(args.first().cloned().unwrap_or(Json::Null)),
        )?),
        "post_custom" => value_json(classic::post_template::post_custom(
            ctx,
            arg_str(args, 0, "").as_bytes(),
        )?),
        "the_search_query" => {
            general::the_search_query(ctx)?;
            Json::Null
        }
        "wp_title" => optional(general::wp_title(
            ctx,
            arg_str(args, 0, "&raquo;").as_bytes(),
            arg_bool(args, 1, true),
            arg_str(args, 2, "").as_bytes(),
        )?),
        "post_type_archive_title" => optional(general::post_type_archive_title(ctx)?),
        "get_the_post_type_description" => text_json(general::get_the_post_type_description(ctx)?),
        "get_the_archive_title" => text_json(general::get_the_archive_title(ctx)?),
        "get_the_archive_description" => text_json(general::get_the_archive_description(ctx)?),
        "the_archive_title" => {
            general::the_archive_title(
                ctx,
                arg_str(args, 0, "").as_bytes(),
                arg_str(args, 1, "").as_bytes(),
            )?;
            Json::Null
        }
        "the_archive_description" => {
            general::the_archive_description(
                ctx,
                arg_str(args, 0, "").as_bytes(),
                arg_str(args, 1, "").as_bytes(),
            )?;
            Json::Null
        }
        "single_post_title" => optional(general::single_post_title_with(
            ctx,
            arg_str(args, 0, "").as_bytes(),
            arg_bool(args, 1, true),
        )?),
        "single_term_title" | "single_cat_title" | "single_tag_title" => {
            optional(general::single_term_title_with(
                ctx,
                arg_str(args, 0, "").as_bytes(),
                arg_bool(args, 1, true),
            )?)
        }
        "single_month_title" => match general::single_month_title_with(
            ctx,
            arg_str(args, 0, "").as_bytes(),
            arg_bool(args, 1, true),
        )? {
            None => json!(false),
            Some(None) => Json::Null,
            Some(Some(text)) => text_json(text),
        },
        "get_the_date" | "get_the_time" | "get_the_modified_date" | "get_the_modified_time" => {
            let (format, post) = (arg_str(args, 0, ""), post_arg(args, 1));
            value_json(match name {
                "get_the_date" => datetime::get_the_date(ctx, &format, post)?,
                "get_the_time" => datetime::get_the_time(ctx, &format, post)?,
                "get_the_modified_date" => datetime::get_the_modified_date(ctx, &format, post)?,
                _ => datetime::get_the_modified_time(ctx, &format, post)?,
            })
        }
        "get_post_time" | "get_post_modified_time" => value_json(datetime::get_post_time(
            ctx,
            name == "get_post_modified_time",
            &arg_str(args, 0, "U"),
            arg_bool(args, 1, false),
            post_arg(args, 2),
            arg_bool(args, 3, false),
        )?),
        "get_post_timestamp" => datetime::get_post_timestamp(
            ctx,
            post_arg(args, 0),
            arg_str(args, 1, "date") == "modified",
        )?
        .map_or(json!(false), |t| json!(t)),
        "get_post_datetime" => datetime::get_post_datetime(
            ctx,
            post_arg(args, 0),
            arg_str(args, 1, "date") == "modified",
            arg_str(args, 2, "local") == "gmt",
        )?
        .map_or(json!(false), |d| {
            json!(d.format("%Y-%m-%d %H:%M:%S %:z").to_string())
        }),
        "the_time" => {
            datetime::the_time(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "the_modified_time" => {
            datetime::the_modified_time(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "the_modified_date" => optional(datetime::the_modified_date(
            ctx,
            &arg_str(args, 0, ""),
            arg_str(args, 1, "").as_bytes(),
            arg_str(args, 2, "").as_bytes(),
            arg_bool(args, 3, true),
        )?),
        "the_date_xml" => {
            datetime::the_date_xml(ctx)?;
            Json::Null
        }
        "the_weekday" => {
            datetime::the_weekday(ctx)?;
            Json::Null
        }
        "the_date" => {
            let text = datetime::the_date(
                ctx,
                &arg_str(args, 0, ""),
                arg_str(args, 1, "").as_bytes(),
                arg_str(args, 2, "").as_bytes(),
                arg_bool(args, 3, true),
            )?;
            optional(text)
        }
        "the_weekday_date" => {
            datetime::the_weekday_date(
                ctx,
                arg_str(args, 0, "").as_bytes(),
                arg_str(args, 1, "").as_bytes(),
            )?;
            Json::Null
        }
        "has_custom_logo" => json!(classic::mods::has_custom_logo(ctx)?),
        "get_custom_logo" => text_json(classic::mods::get_custom_logo(ctx)?),
        "the_custom_logo" => {
            classic::mods::the_custom_logo(ctx)?;
            Json::Null
        }
        "set_theme_mod" => json!(classic::mods::set_theme_mod(
            ctx,
            &arg_str(args, 0, ""),
            wprs_php::Value::from_json(args.get(1).cloned().unwrap_or(Json::Null)),
        )?),
        "remove_theme_mod" => {
            classic::mods::remove_theme_mod(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "add_theme_support" => {
            let rest: Vec<wprs_php::Value> = args
                .iter()
                .skip(1)
                .map(|v| wprs_php::Value::from_json(v.clone()))
                .collect();
            // void, or false where PHP refuses.
            if classic::supports::add_theme_support(ctx, &arg_str(args, 0, ""), rest)? {
                Json::Null
            } else {
                json!(false)
            }
        }
        "remove_theme_support" => json!(classic::supports::remove_theme_support(
            ctx,
            &arg_str(args, 0, "")
        )?),
        "force_theme_support" => {
            // $_wp_theme_features[ $feature ] = true, as add_theme_support() would
            // set it before wp_loaded.
            use wprs_theme::ThemeContext;
            let name = arg_str(args, 0, "");
            ctx.theme_state()
                .classic
                .supports
                .push((name, wprs_php::Value::Bool(true)));
            Json::Null
        }
        "_wp_render_title_tag" => {
            classic::head::render_title_tag(ctx)?;
            Json::Null
        }
        "wp_admin_css_uri" => text_json(
            crate::general_template::wp_admin_css_uri(ctx, &arg_str(args, 0, "wp-admin"))
                .map_err(|e| wprs_theme::ThemeError::Unsupported(e.to_string()))?,
        ),
        "wp_heartbeat_settings" => {
            let settings = wprs_php::Value::from_json(args.first().cloned().unwrap_or(Json::Null));
            let out = crate::general_template::wp_heartbeat_settings(ctx, settings)
                .map_err(|e| wprs_theme::ThemeError::Unsupported(e.to_string()))?;
            crate::theme_api_check::json_of_value(&out)
        }
        "wp_registration_url" => text_json(classic::site::wp_registration_url(ctx)?),
        "wp_register" => optional(classic::site::wp_register(
            ctx,
            arg_str(args, 0, "<li>").as_bytes(),
            arg_str(args, 1, "</li>").as_bytes(),
            arg_bool(args, 2, true),
        )?),
        "get_the_generator" => classic::site::get_the_generator(ctx, &arg_str(args, 0, ""))?
            .map_or(Json::Null, text_json),
        "the_generator" => {
            classic::site::the_generator(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "has_site_icon" => json!(classic::site::has_site_icon(ctx)?),
        "site_icon_url" => {
            classic::site::site_icon_url(ctx, args.first().and_then(Json::as_i64).unwrap_or(512))?;
            Json::Null
        }
        "get_search_form" => {
            let mut array = wprs_php::PhpArray::new();
            if let Some(Json::Object(map)) = args.first() {
                for (key, value) in map {
                    let value = match value {
                        Json::Bool(b) => wprs_php::Value::Bool(*b),
                        Json::String(s) => wprs_php::Value::String(s.as_bytes().to_vec()),
                        _ => continue,
                    };
                    array.insert(wprs_php::Key::from_bytes(key.as_bytes().to_vec()), value);
                }
            }
            optional(general::get_search_form_value(ctx, array)?)
        }
        "get_calendar" => text_json(wprs_theme::calendar::get_calendar_default(ctx)?),
        "wp_get_archives" => {
            let opt = |name: &str| args.first().and_then(|a| a.get(name));
            let kind = opt("type").and_then(Json::as_str).unwrap_or("monthly");
            let format = opt("format").and_then(Json::as_str).unwrap_or("html");
            let count = opt("show_post_count").is_some_and(|v| v.as_i64() == Some(1));
            text_json(wprs_theme::archives::wp_get_archives(
                ctx,
                kind.as_bytes(),
                format,
                count,
            )?)
        }
        other => return Err(wprs_theme::ThemeError::Unsupported(format!("tag {other}"))),
    })
}

/// comment-template.php tags: the comment is the argument at `index` (an ID) or
/// the global `$comment`.
fn comment_tag(
    ctx: &mut Ctx,
    name: &str,
    args: &[Json],
    current: Option<&wprs_query::Row>,
) -> std::result::Result<Json, wprs_theme::ThemeError> {
    use wprs_theme::comment_tags as t;
    let unsupported = |part: &str| wprs_theme::ThemeError::Unsupported(part.into());
    let index = match name {
        "get_comment_author_email_link"
        | "comment_author_email_link"
        | "get_comment_author_url_link"
        | "comment_author_url_link" => 3,
        "comment_type" => 3,
        "comment_date" | "comment_time" | "comment_reply_link" => 1,
        "comment_text" => 0,
        "get_comment_ID" | "comment_ID" => usize::MAX,
        _ => 0,
    };
    // Post-based tags: the post is the argument at `post_at` (an ID) or the global `$post`.
    let post_at = match name {
        "pings_open" | "get_comments_link" => Some(0),
        "get_comments_number_text" | "comments_number" => Some(3),
        "get_post_reply_link" | "post_reply_link" => Some(1),
        "comments_link"
        | "get_trackback_url"
        | "trackback_url"
        | "comment_id_fields"
        | "cancel_comment_reply_link"
        | "trackback_rdf"
        | "comments_popup_link" => Some(usize::MAX),
        "get_comment_id_fields" => Some(0),
        "get_cancel_comment_reply_link" => Some(1),
        _ => None,
    };
    if let Some(at) = post_at {
        let explicit = args.get(at).and_then(Json::as_i64).filter(|id| *id > 0);
        let post = match explicit {
            Some(id) => wprs_theme::comments::get_post(ctx, id)?,
            None => ctx.feed.post.clone(),
        };
        let need = |post: &Option<wprs_query::Row>| {
            post.clone()
                .ok_or_else(|| unsupported("post tag without a post"))
        };
        let words = |i: usize| match args.get(i) {
            Some(Json::String(s)) => Some(s.clone().into_bytes()),
            _ => None,
        };
        let array = |i: usize| {
            let mut out = wprs_php::PhpArray::new();
            if let Some(Json::Object(map)) = args.get(i) {
                for (key, value) in map {
                    out.insert(
                        wprs_php::Key::from_bytes(key.as_bytes().to_vec()),
                        wprs_php::Value::String(value.as_str().unwrap_or("").as_bytes().to_vec()),
                    );
                }
            }
            out
        };
        return Ok(match name {
            "pings_open" => value_json(t::pings_open(ctx, post.as_ref())?),
            "get_comments_link" => text_json(t::get_comments_link(
                ctx,
                &need(&post)?,
                wprs_php::Value::Int(explicit.unwrap_or(0)),
            )?),
            "comments_link" => {
                t::comments_link(ctx, &need(&post)?)?;
                Json::Null
            }
            "get_comments_number_text" => text_json(t::get_comments_number_text(
                ctx,
                words(0).as_deref(),
                words(1).as_deref(),
                words(2).as_deref(),
                post.as_ref(),
            )?),
            "comments_number" => {
                t::comments_number(
                    ctx,
                    words(0).as_deref(),
                    words(1).as_deref(),
                    words(2).as_deref(),
                    post.as_ref(),
                )?;
                Json::Null
            }
            "get_comment_id_fields" => text_json(t::get_comment_id_fields(ctx, post.as_ref())?),
            "comment_id_fields" => {
                t::comment_id_fields(ctx, post.as_ref())?;
                Json::Null
            }
            "get_cancel_comment_reply_link" => text_json(t::get_cancel_comment_reply_link(
                ctx,
                words(0).unwrap_or_default().as_slice(),
                post.as_ref(),
            )?),
            "cancel_comment_reply_link" => {
                t::cancel_comment_reply_link(
                    ctx,
                    words(0).unwrap_or_default().as_slice(),
                    post.as_ref(),
                )?;
                Json::Null
            }
            "trackback_rdf" => {
                t::trackback_rdf(ctx, &need(&post)?)?;
                Json::Null
            }
            "comments_popup_link" => {
                t::comments_popup_link(
                    ctx,
                    &need(&post)?,
                    words(0).as_deref(),
                    words(1).as_deref(),
                    words(2).as_deref(),
                    words(3).unwrap_or_default().as_slice(),
                    words(4).as_deref(),
                )?;
                Json::Null
            }
            "get_trackback_url" => text_json(t::get_trackback_url(ctx, &need(&post)?)?),
            "trackback_url" => {
                t::trackback_url(ctx, &need(&post)?)?;
                Json::Null
            }
            "get_post_reply_link" => match t::get_post_reply_link(ctx, &array(0), &need(&post)?)? {
                Some(link) => text_json(link),
                None => json!(false),
            },
            _ => {
                t::post_reply_link(ctx, &array(0), &need(&post)?)?;
                Json::Null
            }
        });
    }
    let comment = match args.get(index).and_then(Json::as_i64).filter(|id| *id > 0) {
        Some(id) => wprs_theme::comments::get_comment(ctx, id)?
            .ok_or_else(|| unsupported("comment tag on a missing comment"))?,
        None => current
            .cloned()
            .ok_or_else(|| unsupported("comment tag without a current comment"))?,
    };
    let text = |i: usize| arg_str(args, i, "");
    let optional_text = |i: usize| match args.get(i) {
        Some(Json::String(s)) => Some(s.clone().into_bytes()),
        _ => None,
    };
    Ok(match name {
        "get_comment_ID" => text_json(t::get_comment_id(ctx, &comment)?),
        "comment_ID" => {
            t::comment_id(ctx, &comment)?;
            Json::Null
        }
        "get_comment_author_IP" => text_json(t::get_comment_author_ip(ctx, &comment)?),
        "comment_author_IP" => {
            t::comment_author_ip(ctx, &comment)?;
            Json::Null
        }
        "get_comment_author_email" => text_json(t::get_comment_author_email(ctx, &comment)?),
        "comment_author_email" => {
            t::comment_author_email(ctx, &comment)?;
            Json::Null
        }
        "get_comment_author_email_link" => text_json(t::get_comment_author_email_link(
            ctx,
            text(0).as_bytes(),
            text(1).as_bytes(),
            text(2).as_bytes(),
            &comment,
        )?),
        "comment_author_email_link" => {
            t::comment_author_email_link(
                ctx,
                text(0).as_bytes(),
                text(1).as_bytes(),
                text(2).as_bytes(),
                &comment,
            )?;
            Json::Null
        }
        "get_comment_author_url_link" => text_json(t::get_comment_author_url_link(
            ctx,
            text(0).as_bytes(),
            text(1).as_bytes(),
            text(2).as_bytes(),
            &comment,
        )?),
        "comment_author_url_link" => {
            t::comment_author_url_link(
                ctx,
                text(0).as_bytes(),
                text(1).as_bytes(),
                text(2).as_bytes(),
                &comment,
            )?;
            Json::Null
        }
        "comment_author_url" => {
            t::comment_author_url_echo(ctx, &comment)?;
            Json::Null
        }
        "comment_author" => {
            t::comment_author_echo(ctx, &comment)?;
            Json::Null
        }
        "get_comment_author_link" => text_json(t::get_comment_author_link(ctx, &comment)?),
        "comment_author_link" => {
            t::comment_author_link(ctx, &comment)?;
            Json::Null
        }
        "comment_type" => {
            t::comment_type(
                ctx,
                &comment,
                optional_text(0).as_deref(),
                optional_text(1).as_deref(),
                optional_text(2).as_deref(),
            )?;
            Json::Null
        }
        "comment_date" => {
            t::comment_date(ctx, &text(0), &comment)?;
            Json::Null
        }
        "comment_reply_link" => {
            let mut array = wprs_php::PhpArray::new();
            if let Some(Json::Object(map)) = args.first() {
                for (key, value) in map {
                    let value = match value {
                        Json::Number(n) => wprs_php::Value::Int(n.as_i64().unwrap_or(0)),
                        other => wprs_php::Value::String(
                            other.as_str().unwrap_or("").as_bytes().to_vec(),
                        ),
                    };
                    array.insert(wprs_php::Key::from_bytes(key.as_bytes().to_vec()), value);
                }
            }
            t::comment_reply_link(ctx, &comment, &array)?;
            Json::Null
        }
        "comment_time" => {
            t::comment_time(ctx, text(0).as_bytes(), &comment)?;
            Json::Null
        }
        "comment_text" => {
            let mut array = wprs_php::PhpArray::new();
            if let Some(Json::Object(map)) = args.get(1) {
                for (key, value) in map {
                    array.insert(
                        wprs_php::Key::from_bytes(key.as_bytes().to_vec()),
                        wprs_php::Value::String(value.as_str().unwrap_or("").as_bytes().to_vec()),
                    );
                }
            }
            t::comment_text(ctx, &comment, wprs_php::Value::Array(array))?;
            Json::Null
        }
        other => return Err(unsupported(&format!("tag {other}"))),
    })
}

fn json_php(value: &Json) -> wprs_php::Value {
    use wprs_php::Value;
    match value {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or(Value::Float(n.as_f64().unwrap_or(0.0)), Value::Int),
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Array(items) => {
            let mut out = wprs_php::PhpArray::new();
            for (i, v) in items.iter().enumerate() {
                out.insert(wprs_php::Key::Int(i as i64), json_php(v));
            }
            Value::Array(out)
        }
        Json::Object(map) => {
            let mut out = wprs_php::PhpArray::new();
            for (k, v) in map {
                out.insert(
                    wprs_php::Key::from_bytes(k.as_bytes().to_vec()),
                    json_php(v),
                );
            }
            Value::Array(out)
        }
    }
}

/// The oracle's `wprs_pairs()`: arrays as `{"__pairs": [[key, value], ...]}`.
fn pairs_json(value: &wprs_php::Value) -> Json {
    use wprs_php::{Key, Value};
    match value {
        Value::Array(a) => json!({"__pairs": a
            .iter()
            .map(|(k, v)| {
                let key = match k {
                    Key::Int(n) => json!(n),
                    Key::String(s) => text_json(s.clone()),
                };
                json!([key, pairs_json(v)])
            })
            .collect::<Vec<_>>()}),
        Value::Bool(b) => json!(b),
        Value::Int(n) => json!(n),
        Value::Float(f) => json!(f),
        Value::Null => Json::Null,
        other => text_json(other.to_string_bytes()),
    }
}

/// The oracle's `wprs_the_widget`, `wprs_widget_form` and `wprs_widget_update`.
fn core_widget(
    ctx: &mut Ctx,
    name: &str,
    args: &[Json],
) -> std::result::Result<Json, wprs_theme::ThemeError> {
    use wprs_theme::classic::widgets as w;
    const CLASSES: &[(&str, &str)] = &[
        ("search", "WP_Widget_Search"),
        ("archives", "WP_Widget_Archives"),
        ("meta", "WP_Widget_Meta"),
        ("recent-posts", "WP_Widget_Recent_Posts"),
        ("recent-comments", "WP_Widget_Recent_Comments"),
        ("tag_cloud", "WP_Widget_Tag_Cloud"),
        ("calendar", "WP_Widget_Calendar"),
        ("categories", "WP_Widget_Categories"),
        ("nav_menu", "WP_Nav_Menu_Widget"),
        ("pages", "WP_Widget_Pages"),
        ("text", "WP_Widget_Text"),
        ("custom_html", "WP_Widget_Custom_HTML"),
        ("block", "WP_Widget_Block"),
        ("media_image", "WP_Widget_Media_Image"),
        ("media_audio", "WP_Widget_Media_Audio"),
        ("media_video", "WP_Widget_Media_Video"),
        ("media_gallery", "WP_Widget_Media_Gallery"),
    ];
    let array = |i: usize| match json_php(args.get(i).unwrap_or(&Json::Null)) {
        wprs_php::Value::Array(a) => a,
        _ => wprs_php::PhpArray::new(),
    };
    let unsupported = |what: String| wprs_theme::ThemeError::Unsupported(what);
    Ok(match name {
        "wprs_the_widget" => {
            let class = arg_str(args, 0, "");
            let base = CLASSES
                .iter()
                .find(|(_, c)| *c == class)
                .map(|(b, _)| *b)
                .ok_or_else(|| unsupported(format!("widget class {class}")))?;
            text_json(w::widget_preview(ctx, base, &array(1))?)
        }
        "wprs_widget_form" => {
            let base = arg_str(args, 0, "");
            let number = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let out = w::widget_form_for_instance(ctx, &base, number, &array(2))?;
            json!([text_json(out), Json::Null])
        }
        _ => {
            let base = arg_str(args, 0, "");
            let updated =
                wprs_rest::widget_factory_update(ctx, base.as_bytes(), &array(1), array(2))
                    .map_err(|e| unsupported(format!("{e:?}")))?
                    .ok_or_else(|| unsupported(format!("widget {base}")))?;
            pairs_json(&wprs_php::Value::Array(updated))
        }
    })
}

/// The oracle's `wprs_list_comments( $args, $post_id )`:
/// `wp_list_comments( $args, get_approved_comments( $post_id ) )`.
fn list_comments(
    ctx: &mut Ctx,
    args: &[Json],
) -> std::result::Result<Json, wprs_theme::ThemeError> {
    let list_args = json_php(args.first().unwrap_or(&Json::Null));
    let post = args.get(1).and_then(Json::as_i64).unwrap_or(0);
    let rows =
        wprs_theme::comment_tags::get_approved_comments(ctx, post, &wprs_php::PhpArray::new())?;
    let out =
        wprs_theme::classic::comment_walker::wp_list_comments_args(ctx, &list_args, Some(rows))?;
    Ok(out.map_or(Json::Null, text_json))
}

/// comment.php functions that read the comments table.
fn comment_db_tag(
    ctx: &mut Ctx,
    name: &str,
    args: &[Json],
) -> std::result::Result<Json, wprs_theme::ThemeError> {
    use wprs_theme::comment_tags as t;
    Ok(match name {
        "get_comment_count" => {
            let counts =
                t::get_comment_count(ctx, args.first().and_then(Json::as_i64).unwrap_or(0))?;
            Json::Object(
                counts
                    .into_iter()
                    .map(|(k, v)| (k.to_owned(), json!(v)))
                    .collect(),
            )
        }
        "get_approved_comments" => {
            let mut array = wprs_php::PhpArray::new();
            if let Some(Json::Object(map)) = args.get(1) {
                for (key, value) in map {
                    let value = match value {
                        Json::Number(n) => wprs_php::Value::Int(n.as_i64().unwrap_or(0)),
                        other => wprs_php::Value::String(
                            other.as_str().unwrap_or("").as_bytes().to_vec(),
                        ),
                    };
                    array.insert(wprs_php::Key::from_bytes(key.as_bytes().to_vec()), value);
                }
            }
            let rows = t::get_approved_comments(
                ctx,
                args.first().and_then(Json::as_i64).unwrap_or(0),
                &array,
            )?;
            Json::Array(
                rows.into_iter()
                    .map(|row| {
                        Json::Object(
                            row.into_iter()
                                .map(|(k, v)| (k, v.map_or(Json::Null, text_json)))
                                .collect(),
                        )
                    })
                    .collect(),
            )
        }
        "get_lastcommentmodified" => {
            match t::get_lastcommentmodified(ctx, arg_str(args, 0, "server").as_bytes())? {
                Some(date) => text_json(date),
                None => json!(false),
            }
        }
        other => {
            return Err(wprs_theme::ThemeError::Unsupported(format!("tag {other}")));
        }
    })
}

fn probe(ctx: &mut Ctx, item: &Json) -> Json {
    let path = item["path"].as_str().unwrap_or("/");
    let query = path.split_once('?').map_or("", |(_, q)| q);
    let get = wprs_php::functions::parse_str(query.as_bytes()).unwrap_or_default();
    let post = wprs_php::PhpArray::new();
    let s_nonempty = get
        .get(&wprs_php::Key::from_bytes(b"s".to_vec()))
        .is_some_and(|v| !matches!(v, wprs_php::Value::String(s) if s.is_empty() || s == b"0"));
    let mut wp = wprs_query::wp::Wp::default();
    let mut main = wprs_query::wp_query::WpQuery::new_main(s_nonempty);
    ctx.request_uri = path.as_bytes().to_vec();
    let setup = (|| {
        wp.parse_request(
            ctx,
            &wprs_query::wp::Request {
                get: &get,
                post: &post,
                path: path.split_once('?').map_or(path, |(p, _)| p),
                script: "index.php",
            },
        )?;
        wp.query_posts(ctx, &mut main)?;
        wp.handle_404(ctx, &mut main)
    })();
    if let Err(error) = setup {
        return json!({"path": path, "error": error.to_string()});
    }
    ctx.theme.main = Some(main.clone());
    // WP::register_globals() leaves the first post as the global $post.
    ctx.feed.post = main.posts.first().cloned();
    let current = match item["comment"].as_i64() {
        Some(id) => wprs_theme::comments::get_comment(ctx, id).ok().flatten(),
        None => None,
    };
    // the_post(): setup_postdata() of the first post.
    if item["the_post"].as_bool().unwrap_or(false)
        && let Some(first) = main.posts.first()
    {
        wprs_feeds::content::setup_postdata(ctx, &main, first);
    }
    // A served request is past wp_loaded when templates render.
    wprs_hooks::do_action(ctx, "wp_loaded", &[]);
    let mut rows = Vec::new();
    for op in item["ops"].as_array().map_or(&[][..], Vec::as_slice) {
        let name = op["fn"].as_str().unwrap_or_default();
        let args = op["args"].as_array().cloned().unwrap_or_default();
        classic::ob_start(ctx);
        // The oracle seeds mt_rand() the same way before each call.
        wprs_theme::comment_tags::seed_rng(ctx, 7);
        let result = call(ctx, name, &args, current.as_ref());
        let out = classic::ob_get_clean(ctx).unwrap_or_default();
        let mut row = match result {
            Ok(ret) => json!({"ret": ret}),
            Err(error) => json!({"error": error.to_string()}),
        };
        row["out"] = text_json(out);
        rows.push(row);
    }
    json!({"path": path, "rows": rows})
}

pub fn check(config: &Path, input: &Path, user: u64) -> Result<()> {
    let config = crate::config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let secrets = Arc::new(config.secrets());
    let items: Vec<Json> = serde_json::from_str(&std::fs::read_to_string(input)?)?;
    let mut out = Vec::new();
    for item in items {
        let mut ctx = Ctx {
            secrets: Arc::clone(&secrets),
            current_user: user,
            ..Ctx::new("GET", Arc::clone(&database), database.connection()?)
        };
        if let Ok(wprs_php::Value::String(site)) = wprs_options::get(&mut ctx, "siteurl", None)
            && let Some(rest) = site
                .strip_prefix(b"http://")
                .or_else(|| site.strip_prefix(b"https://"))
        {
            ctx.request_host = rest.split(|&b| b == b'/').next().unwrap_or(rest).to_vec();
        }
        let mut hooks = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut hooks);
        wprs_blocks::render::register_defaults(&mut hooks);
        wprs_feeds::content::register_defaults(&mut hooks);
        wprs_theme::comment_tags::register_defaults(&mut hooks);
        wprs_theme::classic::post_template::register_defaults(&mut hooks);
        ctx.hooks = wprs_hooks::Hooks::new(Arc::new(hooks));
        out.push(probe(&mut ctx, &item));
    }
    println!("{}", Json::Array(out));
    Ok(())
}
