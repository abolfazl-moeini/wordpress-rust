//! Development-only JSON transport for `block_template_helpers.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::block_template_helpers::*;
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

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = CommentVecCtx::default();
    let mut traces: Vec<Json> = Vec::new();
    if input["hook"].as_bool().unwrap_or(false) {
        for n in [
            "index",
            "page",
            "frontpage",
            "404",
            "archive",
            "attachment",
            "author",
            "category",
            "date",
            "embed",
            "home",
            "paged",
            "privacypolicy",
            "search",
            "single",
            "singular",
            "tag",
            "taxonomy",
        ] {
            let item = format!("hooked-{n}");
            ctx.hooks().add(
                &format!("{n}_template_hierarchy"),
                "hook",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(move |_, args| {
                        let Some(Value::Array(a)) = args.first().cloned() else {
                            return Value::Null;
                        };
                        let mut out = a.clone();
                        let next = a.iter().count() as i64;
                        out.insert(Key::Int(next), Value::String(item.as_bytes().to_vec()));
                        Value::Array(out)
                    }),
                },
            );
        }
        ctx.hooks().add(
            "default_wp_template_part_areas",
            "hook",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|_, args| {
                    let Some(Value::Array(a)) = args.first().cloned() else {
                        return Value::Null;
                    };
                    let mut def = PhpArray::new();
                    def.insert(key("area"), Value::String(b"sidebar".to_vec()));
                    def.insert(key("label"), Value::String(b"Sidebar".to_vec()));
                    let mut out = a.clone();
                    let next = a.iter().count() as i64;
                    out.insert(Key::Int(next), Value::Array(def));
                    Value::Array(out)
                }),
            },
        );
    }
    let bytes = |name: &str| bo_in(&input[name]).to_string_bytes();
    let result = match function {
        "get_template_hierarchy" => bo_out(&get_template_hierarchy(
            &mut ctx,
            &bytes("slug"),
            input["custom"].as_bool().unwrap_or(false),
            &bytes("prefix"),
        )),
        "wp_is_theme_directory_ignored" => json!(wp_is_theme_directory_ignored(&bytes("path"))),
        "_flatten_blocks" => {
            let blocks = match bo_in(&input["blocks"]) {
                Value::Array(a) => a.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            let mut out = PhpArray::new();
            for (i, b) in flatten_blocks(&blocks).into_iter().enumerate() {
                out.insert(Key::Int(i as i64), b);
            }
            bo_out(&Value::Array(out))
        }
        "_inject_theme_attribute_in_template_part_block" => bo_out(
            &inject_theme_attribute_in_template_part_block(&bo_in(&input["block"]), b"my-theme"),
        ),
        "_remove_theme_attribute_from_template_part_block" => bo_out(
            &remove_theme_attribute_from_template_part_block(&bo_in(&input["block"])),
        ),
        "_filter_block_template_part_area" => {
            let (area, trace) = filter_block_template_part_area(&mut ctx, &bytes("area"));
            if let Some(message) = trace {
                traces.push(json!([
                    hex(b"_filter_block_template_part_area"),
                    hex(message.as_bytes()),
                    1024
                ]));
            }
            hex(&area)
        }
        other => return Err(format!("unknown block template helper vector {other}").into()),
    };
    Ok(json!({ "result": result, "traces": traces }))
}
