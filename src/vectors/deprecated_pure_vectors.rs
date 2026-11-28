//! Development-only JSON transport for `deprecated_pure.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::deprecated_pure as d;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::{Callback, HookContext};
use wprs_php::Value;

fn suffix(ctx: &mut CommentVecCtx, hook: &'static str) {
    ctx.hooks().add(
        hook,
        "hook",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(move |_, args| {
                let mut out = args.first().map_or_else(Vec::new, Value::to_string_bytes);
                out.push(b'|');
                out.extend_from_slice(hook.as_bytes());
                Value::String(out)
            }),
        },
    );
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != "_search_terms_tidy" {
        return Err(format!("unknown deprecated vector {function}").into());
    }
    let mut ctx = CommentVecCtx::default();
    let notices: Arc<Mutex<Vec<Json>>> = Arc::new(Mutex::new(Vec::new()));
    let seen = notices.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "hook",
        10,
        Callback {
            accepted_args: 3,
            function: Arc::new(move |_, args| {
                let row: Vec<Json> = args.iter().map(bo_out).collect();
                seen.lock().expect("notices").push(Json::Array(row));
                Value::Null
            }),
        },
    );
    if input["filter"].as_bool().unwrap_or(false) {
        suffix(&mut ctx, "gettext");
        suffix(&mut ctx, "ngettext");
    }
    let args: Vec<Value> = match bo_in(&input["args"]) {
        Value::Array(a) => a.iter().map(|(_, v)| v.clone()).collect(),
        _ => Vec::new(),
    };
    let text = |at: usize| args.get(at).map_or_else(Vec::new, Value::to_string_bytes);
    let name = input["fn"].as_str().unwrap_or_default();
    let ret = match name {
        "_c" => bo_out(&d::_c(&mut ctx, &args)),
        "translate_with_context" => bo_out(&d::translate_with_context(&mut ctx, &args)),
        "_nc" => bo_out(&d::_nc(&mut ctx, &args)),
        "__ngettext" => bo_out(&d::__ngettext(&mut ctx, &args)),
        "__ngettext_noop" => bo_out(&d::__ngettext_noop(&mut ctx, &args)),
        "_search_terms_tidy" => bo_out(&Value::String(d::_search_terms_tidy(&mut ctx, &text(0)))),
        "_usort_terms_by_name" => json!(d::_usort_terms_by_name(&mut ctx, &text(0), &text(1))),
        "wp_explain_nonce" => bo_out(&Value::String(d::wp_explain_nonce(&mut ctx))),
        "wp_render_elements_support" => bo_out(&d::wp_render_elements_support(
            &mut ctx,
            args.first().cloned().unwrap_or(Value::Null),
        )),
        "_wp_multiple_block_styles" => bo_out(&d::_wp_multiple_block_styles(
            &mut ctx,
            args.first().cloned().unwrap_or(Value::Null),
        )),
        "wp_create_block_style_variation_instance_name" => {
            let block = args.first().cloned().unwrap_or(Value::Null);
            let variation = args.get(1).cloned().unwrap_or(Value::Null);
            d::wp_create_block_style_variation_instance_name(&mut ctx, &block, &variation)
                .map_or(Json::Null, |v| bo_out(&Value::String(v)))
        }
        "get_autotoggle" => json!(d::get_autotoggle(&mut ctx)),
        "_preview_theme_stylesheet_filter" | "_preview_theme_template_filter" => bo_out(
            &Value::String(d::preview_theme_empty_filter(&mut ctx, name)),
        ),
        "preview_theme_ob_filter" => bo_out(&d::preview_theme_ob_filter(
            &mut ctx,
            args.first().cloned().unwrap_or(Value::Null),
        )),
        "preview_theme_ob_filter_callback" => bo_out(&Value::String(
            d::preview_theme_ob_filter_callback(&mut ctx),
        )),
        other => {
            if d::notice_only(&mut ctx, other) {
                Json::Null
            } else {
                return Err(format!("unknown deprecated function {other}").into());
            }
        }
    };
    let notices = notices.lock().expect("notices").clone();
    Ok(json!({ "ret": ret, "notices": notices }))
}
