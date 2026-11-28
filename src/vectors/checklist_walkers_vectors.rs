//! Development-only JSON transport for `checklist_walkers.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::checklist_walkers::{
    NavChecklistGlobals, WalkerCategoryChecklist, WalkerNavMenuChecklist,
    walker_nav_menu_edit_end_lvl, walker_nav_menu_edit_start_lvl, wp_theme_name_sort_i18n,
};
use crate::comment_api_vectors::CommentVecCtx;
use serde_json::{Value as Json, json};
use std::collections::HashMap;
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn callback(
    accepted_args: i64,
    f: impl Fn(&[Value]) -> Value + Send + Sync + 'static,
) -> Callback<CommentVecCtx> {
    Callback {
        function: Arc::new(move |_, args| f(args)),
        accepted_args,
    }
}

fn bracket(args: &[Value], with_id: bool) -> Value {
    let mut out = b"[".to_vec();
    out.extend(args.first().map_or_else(Vec::new, Value::to_string_bytes));
    if with_id {
        out.push(b'#');
        out.extend(args.get(1).map_or_else(Vec::new, Value::to_string_bytes));
    }
    out.push(b']');
    Value::String(out)
}

fn category(input: &Json) -> Json {
    let depth = input["depth"].as_i64().unwrap_or(0);
    let args = bo_in(&input["args"]);
    let mut out = Vec::new();
    if input["mode"].as_str() == Some("lvl") {
        WalkerCategoryChecklist::start_lvl(&mut out, depth, &args);
        WalkerCategoryChecklist::end_lvl(&mut out, depth, &args);
        return bo_out(&Value::String(out));
    }
    let mut ctx = CommentVecCtx::default();
    if input["hook"].as_bool().unwrap_or(false) {
        ctx.hooks().add(
            "the_category",
            "hook",
            10,
            callback(1, |a| bracket(a, false)),
        );
    }
    let mut counters = HashMap::new();
    WalkerCategoryChecklist::start_el(
        &mut ctx,
        &mut out,
        &bo_in(&input["category"]),
        &args,
        &mut counters,
    );
    WalkerCategoryChecklist::end_el(&mut out);
    bo_out(&Value::String(out))
}

fn nav_checklist(input: &Json) -> Json {
    let walker = WalkerNavMenuChecklist::new(&bo_in(&input["fields"]));
    let depth = input["depth"].as_i64().unwrap_or(0);
    let mut out = Vec::new();
    match input["mode"].as_str() {
        Some("construct") => return bo_out(&walker.db_fields),
        Some("lvl") => {
            walker.start_lvl(&mut out, depth);
            walker.end_lvl(&mut out, depth);
            return bo_out(&Value::String(out));
        }
        _ => {}
    }
    let mut ctx = CommentVecCtx::default();
    if input["hook"].as_bool().unwrap_or(false) {
        ctx.hooks()
            .add("the_title", "hook", 10, callback(2, |a| bracket(a, true)));
    }
    let mut placeholder = bo_in(&input["placeholder"]);
    let mut globals = NavChecklistGlobals {
        nav_menu_placeholder: &mut placeholder,
        nav_menu_selected_id: bo_in(&input["selected"]),
        one_theme_location_no_menus: input["no_menus"].as_bool().unwrap_or(false),
    };
    let states = match bo_in(&input["states"]) {
        Value::Array(a) => a
            .iter()
            .map(|(_, v)| v.to_string_bytes())
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    walker.start_el(
        &mut ctx,
        &mut out,
        &bo_in(&input["item"]),
        depth,
        &mut globals,
        |_, _| {
            // _post_states( $post, false ) with the display_post_states filter returning `states`.
            let mut html = Vec::new();
            if !states.is_empty() {
                html.extend_from_slice(b" &mdash; ");
                for (i, state) in states.iter().enumerate() {
                    html.extend_from_slice(b"<span class='post-state'>");
                    html.extend_from_slice(state);
                    if i + 1 < states.len() {
                        html.extend_from_slice(b", ");
                    }
                    html.extend_from_slice(b"</span>");
                }
            }
            html
        },
    );
    let mut result = PhpArray::new();
    result.insert(key("out"), Value::String(out));
    result.insert(key("placeholder"), placeholder);
    bo_out(&Value::Array(result))
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    Ok(match function {
        "Walker_Category_Checklist::start_el" => category(input),
        "Walker_Nav_Menu_Checklist::start_el" => nav_checklist(input),
        "Walker_Nav_Menu_Edit::start_lvl" => {
            let mut out = bo_in(&input["out"]).to_string_bytes();
            let depth = input["depth"].as_i64().unwrap_or(0);
            walker_nav_menu_edit_start_lvl(&mut out, depth);
            walker_nav_menu_edit_end_lvl(&mut out, depth);
            bo_out(&Value::String(out))
        }
        "WP_Theme::_name_sort_i18n" => {
            let theme = |name: &Json| {
                let mut object = PhpArray::new();
                object.insert(key("name_translated"), bo_in(name));
                Value::Array(object)
            };
            json!(wp_theme_name_sort_i18n(
                &theme(&input["a"]),
                &theme(&input["b"])
            ))
        }
        other => return Err(format!("unknown checklist walkers vector {other}").into()),
    })
}
