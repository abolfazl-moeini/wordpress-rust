//! Development-only JSON transport for `embed_helpers.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::embed_helpers::{HandlerCallback, WpEmbed, wp_embed_defaults};
use serde_json::Value as Json;
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn suffix(ctx: &mut CommentVecCtx, hook: &str, tail: &'static str) {
    ctx.hooks().add(
        hook,
        "hook",
        10,
        Callback {
            accepted_args: 4,
            function: Arc::new(move |_, args| {
                let mut out = args.first().map_or_else(Vec::new, Value::to_string_bytes);
                out.extend_from_slice(tail.as_bytes());
                Value::String(out)
            }),
        },
    );
}

fn callback(c: &Json) -> HandlerCallback {
    match c["kind"].as_str().unwrap_or_default() {
        "audio" => HandlerCallback::Audio,
        "video" => HandlerCallback::Video,
        "false" => HandlerCallback::ReturnFalse,
        "html" => HandlerCallback::ReturnHtml(bo_in(&c["html"]).to_string_bytes()),
        "match" => HandlerCallback::ReturnMatch(c["n"].as_u64().unwrap_or(0) as usize),
        _ => HandlerCallback::NotCallable,
    }
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = CommentVecCtx::default();
    if input["hook"].as_bool().unwrap_or(false) {
        ctx.hooks().add(
            "embed_defaults",
            "hook",
            10,
            Callback {
                accepted_args: 2,
                function: Arc::new(|_, args| {
                    let Some(Value::Array(mut d)) = args.first().cloned() else {
                        return Value::Null;
                    };
                    let w = d.get(&key("width")).map_or(0, Value::to_int);
                    d.insert(key("width"), Value::Int(w + 1));
                    Value::Array(d)
                }),
            },
        );
        suffix(&mut ctx, "wp_embed_handler_audio", "<!--a-->");
        suffix(&mut ctx, "wp_embed_handler_video", "<!--v-->");
        suffix(&mut ctx, "embed_handler_html", "<!--h-->");
        suffix(&mut ctx, "embed_maybe_make_link", "<!--m-->");
    }
    let width = bo_in(&input["content_width"]);
    match function {
        "wp_embed_defaults" => Ok(bo_out(&Value::Array(wp_embed_defaults(
            &mut ctx,
            &bo_in(&input["url"]).to_string_bytes(),
            &width,
        )))),
        "WP_Embed::get_embed_handler_html" => {
            let mut embed = WpEmbed::new();
            let mut out = Vec::new();
            for op in input["ops"].as_array().cloned().unwrap_or_default() {
                let id = bo_in(&op["id"]).to_string_bytes();
                let url = bo_in(&op["url"]).to_string_bytes();
                match op["op"].as_str().unwrap_or_default() {
                    "register" => embed.register_handler(
                        &id,
                        &bo_in(&op["regex"]).to_string_bytes(),
                        callback(&op["callback"]),
                        op["priority"].as_i64().unwrap_or(10),
                    ),
                    "unregister" => {
                        embed.unregister_handler(&id, op["priority"].as_i64().unwrap_or(10))
                    }
                    "get" => {
                        let attr = bo_in(&op["attr"]);
                        out.push(bo_out(
                            &embed
                                .get_embed_handler_html(&mut ctx, &attr, &url, &width)
                                .unwrap_or(Value::Bool(false)),
                        ));
                    }
                    "link" => {
                        embed.linkifunknown = op["linkify"].as_bool().unwrap_or(true);
                        embed.return_false_on_fail = op["rfof"].as_bool().unwrap_or(false);
                        out.push(bo_out(
                            &embed
                                .maybe_make_link(&mut ctx, &url)
                                .unwrap_or(Value::Bool(false)),
                        ));
                    }
                    _ => {}
                }
            }
            Ok(Json::Array(out))
        }
        other => Err(format!("unknown embed vector {other}").into()),
    }
}
