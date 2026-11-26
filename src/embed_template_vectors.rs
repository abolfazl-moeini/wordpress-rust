//! Development-only JSON transport for `embed_template.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::embed_template::{
    EmbedPage, EmbedPost, enqueue_embed_scripts, print_embed_comments_button,
    print_embed_sharing_button, the_embed_site_title, the_excerpt_embed, wp_embed_excerpt_more,
    wp_maybe_enqueue_oembed_host_js,
};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};

fn text(v: &Json) -> Vec<u8> {
    bo_in(v).to_string_bytes()
}

fn field(arr: &Value, name: &str) -> Value {
    match arr {
        Value::Array(a) => a
            .get(&Key::from_bytes(name.as_bytes().to_vec()))
            .cloned()
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn suffix(ctx: &mut CommentVecCtx, hook: &str) {
    let tail = format!("<!--{hook}-->");
    ctx.hooks().add(
        hook,
        "hook",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(move |_, args| {
                let mut out = args.first().map_or_else(Vec::new, Value::to_string_bytes);
                out.extend_from_slice(tail.as_bytes());
                Value::String(out)
            }),
        },
    );
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != "print_embed_sharing_button" {
        return Err(format!("unknown embed template vector {function}").into());
    }
    let mut ctx = CommentVecCtx::default();
    if input["hook"].as_bool().unwrap_or(false) {
        suffix(&mut ctx, "the_excerpt_embed");
        suffix(&mut ctx, "embed_site_title_html");
    }
    let page = EmbedPage {
        is_404: input["is_404"].as_bool().unwrap_or(false),
        is_embed: input["is_embed"].as_bool().unwrap_or(false),
    };
    let p = bo_in(&input["post"]);
    let permalink = text(&input["permalink"]);
    let comments_number = field(&p, "comment_count").to_string_bytes();
    let comments_number = String::from_utf8_lossy(&comments_number)
        .parse::<i64>()
        .unwrap_or(0);
    let comments_open = match input["open_filter"].as_str() {
        Some(f) => f == "yes",
        None => field(&p, "comment_status").to_string_bytes() == b"open",
    };
    let post = EmbedPost {
        permalink: permalink.clone(),
        title: field(&p, "title").to_string_bytes(),
        comments_number,
        comments_open,
    };
    let icons = match bo_in(&input["icons"]) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let fallback = b"https://example.test/wp-includes/images/w-logo-gray-white-bg.svg".to_vec();
    let icon = |size: i64| {
        icons
            .get(&Key::Int(size))
            .map_or_else(|| fallback.clone(), Value::to_string_bytes)
    };
    let mut out: Vec<u8> = Vec::new();
    let mut ret = Json::Null;
    match input["fn"].as_str().unwrap_or_default() {
        "excerpt_more" => {
            let r = wp_embed_excerpt_more(&mut ctx, page, &post, bo_in(&input["text"]));
            ret = bo_out(&r);
        }
        "sharing" => out = print_embed_sharing_button(page),
        "comments" => {
            let hash: &[u8] = if comments_number != 0 {
                b"#comments"
            } else {
                b"#respond"
            };
            let link = [permalink.as_slice(), hash].concat();
            out = print_embed_comments_button(&mut ctx, page, &post, &link);
        }
        "excerpt" => out = the_excerpt_embed(&mut ctx, bo_in(&input["excerpt"])),
        "site_title" => {
            let home = b"https://example.test/".to_vec();
            out =
                the_embed_site_title(&mut ctx, &icon(32), &icon(64), &home, &text(&input["name"]));
        }
        "host_js" => {
            let (html, enqueued) = wp_maybe_enqueue_oembed_host_js(
                &text(&input["text"]),
                input["host_js"].as_bool().unwrap_or(false),
            );
            let mut a = PhpArray::new();
            a.insert(Key::Int(0), Value::String(html));
            a.insert(Key::Int(1), Value::Bool(enqueued));
            ret = bo_out(&Value::Array(a));
        }
        "enqueue" => {
            let fired = Arc::new(AtomicI64::new(0));
            let seen = fired.clone();
            ctx.hooks().add(
                "enqueue_embed_scripts",
                "hook",
                10,
                Callback {
                    accepted_args: 0,
                    function: Arc::new(move |_, _| {
                        seen.fetch_add(1, Ordering::SeqCst);
                        Value::Null
                    }),
                },
            );
            enqueue_embed_scripts(&mut ctx);
            ret = json!(fired.load(Ordering::SeqCst));
        }
        _ => {}
    }
    Ok(json!({ "ret": ret, "out": bo_out(&Value::String(out)) }))
}
