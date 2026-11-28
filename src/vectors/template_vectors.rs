//! Development-only JSON transport for `wprs_theme::template_api`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use serde_json::{Value as Json, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::classic::hierarchy::sanitize_type;
use wprs_theme::template_api::{
    TemplateEnv, get_404_template, get_archive_template, get_attachment_template,
    get_author_template, get_category_template, get_date_template, get_embed_template,
    get_front_page_template, get_home_template, get_index_template, get_page_template,
    get_post_type_archive_template, get_privacy_policy_template, get_query_template,
    get_search_template, get_single_template, get_singular_template, get_tag_template,
    get_taxonomy_template, locate_template, wp_finalize_template_enhancement_output_buffer,
    wp_is_template_path_allowed, wp_set_template_globals,
    wp_should_output_buffer_template_for_enhancement, wp_start_template_enhancement_output_buffer,
};

struct TempFixture {
    root: PathBuf,
    child: String,
    parent: String,
}

impl TempFixture {
    fn create(files: &[String], subdir: bool) -> std::io::Result<Self> {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("wprs_tpl_rs_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let child = if subdir {
            root.join("themes/group/child")
        } else {
            root.join("child")
        };
        let parent = root.join("parent");
        std::fs::create_dir_all(&child)?;
        std::fs::create_dir_all(&parent)?;
        for rel in files {
            let full = root.join(rel);
            if let Some(p) = full.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&full, b"<?php // fixture\n")?;
        }
        Ok(Self {
            root,
            child: child.to_string_lossy().into_owned(),
            parent: parent.to_string_lossy().into_owned(),
        })
    }

    fn norm(&self, path: &str) -> String {
        let root_str = self.root.to_string_lossy();
        let real_str = std::fs::canonicalize(&self.root)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| root_str.to_string());
        path.replace(&real_str, "<ROOT>")
            .replace(root_str.as_ref(), "<ROOT>")
    }
}

impl Drop for TempFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn str_list_json(v: &Json) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

fn json_map_to_php_array(v: &Json) -> Value {
    let mut a = PhpArray::new();
    if let Some(obj) = v.as_object() {
        for (k, val) in obj {
            let pv = match val {
                Json::String(s) => Value::String(s.as_bytes().to_vec()),
                Json::Bool(b) => Value::Bool(*b),
                Json::Number(n) => Value::Int(n.as_i64().unwrap_or(0)),
                _ => Value::Null,
            };
            a.insert(Key::from_bytes(k.as_bytes().to_vec()), pv);
        }
    }
    Value::Array(a)
}

fn php_array_to_json_map(v: &Value) -> Json {
    let mut map = serde_json::Map::new();
    if let Value::Array(a) = v {
        for (k, val) in a.iter() {
            let ks = match k {
                Key::Int(i) => i.to_string(),
                Key::String(b) => String::from_utf8_lossy(b).into_owned(),
            };
            let jv = match val {
                Value::String(b) => Json::String(String::from_utf8_lossy(b).into_owned()),
                Value::Bool(b) => Json::Bool(*b),
                Value::Int(i) => Json::Number((*i).into()),
                _ => Json::Null,
            };
            map.insert(ks, jv);
        }
    }
    Json::Object(map)
}

fn eval_query(input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let files = str_list_json(&input["files"]);
    let fx = TempFixture::create(&files, false)?;
    let mut ctx = CommentVecCtx::default();
    let mut env = TemplateEnv {
        stylesheet: "child".into(),
        template: "parent".into(),
        stylesheet_dir: fx.child.clone(),
        template_dir: fx.parent.clone(),
        compat_dir: String::new(),
        wp_stylesheet_path: Some(fx.child.clone()),
        wp_template_path: Some(fx.parent.clone()),
        query_post_types: str_list_json(&input["post_types"])
            .into_iter()
            .map(String::into_bytes)
            .collect(),
        post_type_has_archive: input["has_archive"].as_bool().unwrap_or(false),
        queried_author: input["author"].as_object().map(|a| {
            (
                a.get("nicename")
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .as_bytes()
                    .to_vec(),
                a.get("id").and_then(Json::as_i64).unwrap_or(0),
            )
        }),
        queried_term: input["term"].as_object().map(|t| {
            (
                t.get("taxonomy")
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .as_bytes()
                    .to_vec(),
                t.get("slug")
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .as_bytes()
                    .to_vec(),
                t.get("id")
                    .and_then(Json::as_i64)
                    .unwrap_or(0)
                    .to_string()
                    .into_bytes(),
            )
        }),
        queried_page_id: input["page_id"].as_i64().unwrap_or(0),
        queried_page_template: if input["fn"].as_str() == Some("get_page_template")
            && input["page_id"].as_i64().unwrap_or(0) == 0
        {
            Vec::new()
        } else {
            input["page_tpl"]
                .as_str()
                .unwrap_or_default()
                .as_bytes()
                .to_vec()
        },
        queried_pagename: input["pagename"]
            .as_str()
            .unwrap_or_default()
            .as_bytes()
            .to_vec(),
        queried_post_type: input["post_type"]
            .as_str()
            .unwrap_or_default()
            .as_bytes()
            .to_vec(),
        queried_post_name: input["post_name"]
            .as_str()
            .unwrap_or_default()
            .as_bytes()
            .to_vec(),
        queried_post_format: input["post_format"]
            .as_str()
            .unwrap_or_default()
            .as_bytes()
            .to_vec(),
        queried_attachment_mime: input["mime"].as_str().map(|s| s.as_bytes().to_vec()),
        ..TemplateEnv::default()
    };

    let fn_name = input["fn"].as_str().unwrap_or_default();
    let tname = match fn_name {
        "get_query_template" => sanitize_type(input["type"].as_str().unwrap_or_default()),
        "get_index_template" => "index".into(),
        "get_404_template" => "404".into(),
        "get_archive_template" | "get_post_type_archive_template" => "archive".into(),
        "get_author_template" => "author".into(),
        "get_category_template" => "category".into(),
        "get_tag_template" => "tag".into(),
        "get_taxonomy_template" => "taxonomy".into(),
        "get_date_template" => "date".into(),
        "get_home_template" => "home".into(),
        "get_front_page_template" => "frontpage".into(),
        "get_privacy_policy_template" => "privacypolicy".into(),
        "get_page_template" => "page".into(),
        "get_search_template" => "search".into(),
        "get_single_template" => "single".into(),
        "get_embed_template" => "embed".into(),
        "get_singular_template" => "singular".into(),
        "get_attachment_template" => "attachment".into(),
        _ => String::new(),
    };

    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    for hk in str_list_json(&input["hooks"]) {
        let ev = Arc::clone(&events);
        if hk == "hierarchy" {
            ctx.hooks().add(
                &format!("{tname}_template_hierarchy"),
                "tpl_h",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(move |_, args| {
                        let val = args.first().cloned().unwrap_or(Value::Null);
                        let mut parts = Vec::new();
                        if let Value::Array(ref a) = val {
                            for (_, item) in a.iter() {
                                parts.push(
                                    String::from_utf8_lossy(&item.to_string_bytes()).into_owned(),
                                );
                            }
                        }
                        ev.lock()
                            .unwrap()
                            .push(format!("hierarchy:{}", parts.join(",")));
                        val
                    }),
                },
            );
        } else if hk == "template" {
            ctx.hooks().add(
                &format!("{tname}_template"),
                "tpl_t",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, args| {
                        let tpl = args.first().map_or(Vec::new(), Value::to_string_bytes);
                        let ty = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let count = match args.get(2) {
                            Some(Value::Array(a)) => a.iter().count(),
                            _ => 0,
                        };
                        ev.lock().unwrap().push(format!("template:{ty}:{count}"));
                        if tpl.is_empty() {
                            Value::String(Vec::new())
                        } else {
                            let mut out = tpl;
                            out.extend_from_slice(b"#filtered");
                            Value::String(out)
                        }
                    }),
                },
            );
        }
    }

    let res = match fn_name {
        "get_query_template" => {
            let tpls: Vec<Vec<u8>> = str_list_json(&input["templates"])
                .into_iter()
                .map(String::into_bytes)
                .collect();
            get_query_template(
                &mut ctx,
                &mut env,
                input["type"].as_str().unwrap_or(""),
                tpls,
            )
        }
        "get_index_template" => get_index_template(&mut ctx, &mut env),
        "get_404_template" => get_404_template(&mut ctx, &mut env),
        "get_archive_template" => get_archive_template(&mut ctx, &mut env),
        "get_post_type_archive_template" => get_post_type_archive_template(&mut ctx, &mut env),
        "get_author_template" => get_author_template(&mut ctx, &mut env),
        "get_category_template" => get_category_template(&mut ctx, &mut env),
        "get_tag_template" => get_tag_template(&mut ctx, &mut env),
        "get_taxonomy_template" => get_taxonomy_template(&mut ctx, &mut env),
        "get_date_template" => get_date_template(&mut ctx, &mut env),
        "get_home_template" => get_home_template(&mut ctx, &mut env),
        "get_front_page_template" => get_front_page_template(&mut ctx, &mut env),
        "get_privacy_policy_template" => get_privacy_policy_template(&mut ctx, &mut env),
        "get_page_template" => get_page_template(&mut ctx, &mut env),
        "get_search_template" => get_search_template(&mut ctx, &mut env),
        "get_single_template" => get_single_template(&mut ctx, &mut env),
        "get_embed_template" => get_embed_template(&mut ctx, &mut env),
        "get_singular_template" => get_singular_template(&mut ctx, &mut env),
        "get_attachment_template" => get_attachment_template(&mut ctx, &mut env),
        other => return Err(format!("unknown template fn {other}").into()),
    };

    Ok(json!({
        "template": bo_out(&Value::String(fx.norm(&res).into_bytes())),
        "events": *events.lock().unwrap(),
    }))
}

fn eval_locate(input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let subdir = input["subdir"].as_bool().unwrap_or(false);
    let is_child = input["child_theme"].as_bool().unwrap_or(false);
    let files = str_list_json(&input["files"]);
    let fx = TempFixture::create(&files, subdir)?;
    let mut ctx = CommentVecCtx::default();

    let ss_dir = fx.child.clone();
    let tp_dir = if is_child {
        fx.parent.clone()
    } else {
        fx.child.clone()
    };
    let mut env = TemplateEnv {
        stylesheet: if subdir { "group/child" } else { "child" }.into(),
        template: if is_child {
            "parent"
        } else if subdir {
            "group/child"
        } else {
            "child"
        }
        .into(),
        stylesheet_dir: ss_dir,
        template_dir: tp_dir,
        compat_dir: String::new(),
        ..TemplateEnv::default()
    };

    if input["check_allowed"].as_bool().unwrap_or(false) {
        wp_set_template_globals(&mut env);
        let allowed: Vec<bool> = str_list_json(&input["paths"])
            .iter()
            .map(|rel| {
                let full = format!("{}/{rel}", fx.root.to_string_lossy());
                wp_is_template_path_allowed(&env, &full)
            })
            .collect();
        return Ok(json!({ "allowed": allowed }));
    }

    let events = Arc::new(Mutex::new(Vec::<Json>::new()));
    let root_str = fx.root.to_string_lossy().into_owned();
    let real_str = std::fs::canonicalize(&fx.root)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| root_str.clone());
    for (hook, tag) in [
        ("wp_before_load_template", "before"),
        ("wp_after_load_template", "after"),
    ] {
        let ev = Arc::clone(&events);
        let r1 = root_str.clone();
        let r2 = real_str.clone();
        ctx.hooks().add(
            hook,
            "tpl_ev",
            10,
            Callback {
                accepted_args: 3,
                function: Arc::new(move |_, args| {
                    let file = args
                        .first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default()
                        .replace(&r2, "<ROOT>")
                        .replace(&r1, "<ROOT>");
                    let once = matches!(args.get(1), Some(Value::Bool(true)));
                    let a = args
                        .get(2)
                        .map_or(Json::Object(Default::default()), php_array_to_json_map);
                    ev.lock().unwrap().push(json!([tag, file, once, a]));
                    Value::Null
                }),
            },
        );
    }

    let names: Vec<Vec<u8>> = str_list_json(&input["names"])
        .into_iter()
        .map(String::into_bytes)
        .collect();
    let load = input["load"].as_bool().unwrap_or(false);
    let load_once = input["load_once"].as_bool().unwrap_or(true);
    let repeat = input["repeat"].as_u64().unwrap_or(1);
    let args = json_map_to_php_array(&input["args"]);

    let mut located = String::new();
    for _ in 0..repeat {
        located = locate_template(&mut ctx, &mut env, &names, load, load_once, args.clone());
    }

    let mut loaded = String::new();
    for (path, _, _) in &env.loaded_log {
        let base = std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        loaded.push_str(&format!("LOADED:{base};"));
    }

    Ok(json!({
        "located": bo_out(&Value::String(fx.norm(&located).into_bytes())),
        "loaded": bo_out(&Value::String(loaded.into_bytes())),
        "events": *events.lock().unwrap(),
    }))
}

fn eval_enhancement(input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = CommentVecCtx::default();
    let env = TemplateEnv {
        default_mimetype: input["mimetype"]
            .as_str()
            .unwrap_or("text/html")
            .to_string(),
        ..TemplateEnv::default()
    };

    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    for hk in str_list_json(&input["hooks"]) {
        let ev = Arc::clone(&events);
        match hk.as_str() {
            "buffer" => {
                ctx.hooks().add(
                    "wp_template_enhancement_output_buffer",
                    "eb_buf",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, args| {
                            let out = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            let orig = args.get(1).map_or(Vec::new(), Value::to_string_bytes);
                            ev.lock().unwrap().push(format!("buffer:{}", orig.len()));
                            let mut res = b"<!--enhanced-->".to_vec();
                            res.extend_from_slice(&out);
                            Value::String(res)
                        }),
                    },
                );
            }
            "finalized" => {
                ctx.hooks().add(
                    "wp_finalized_template_enhancement_output_buffer",
                    "eb_fin",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(move |_, args| {
                            let out = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            ev.lock().unwrap().push(format!("finalized:{}", out.len()));
                            Value::Null
                        }),
                    },
                );
            }
            "started" => {
                ctx.hooks().add(
                    "wp_template_enhancement_output_buffer_started",
                    "eb_start",
                    10,
                    Callback {
                        accepted_args: 0,
                        function: Arc::new(move |_, _| {
                            ev.lock().unwrap().push("started".into());
                            Value::Null
                        }),
                    },
                );
            }
            _ => {}
        }
    }

    if let Some(ov) = input["should_override"].as_bool() {
        ctx.hooks().add(
            "wp_should_output_buffer_template_for_enhancement",
            "eb_ov",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(move |_, _| Value::Bool(ov)),
            },
        );
    }

    let body = bo_in(&input["output"]).to_string_bytes();
    if input["mode"].as_str() == Some("start") {
        let should = wp_should_output_buffer_template_for_enhancement(&mut ctx);
        let started = wp_start_template_enhancement_output_buffer(&mut ctx);
        let captured = if started {
            wp_finalize_template_enhancement_output_buffer(&mut ctx, &env, &body, 0)
        } else {
            body
        };
        Ok(json!({
            "should": should,
            "started": started,
            "out": bo_out(&Value::String(captured)),
            "events": *events.lock().unwrap(),
        }))
    } else {
        let phase = input["phase"].as_i64().unwrap_or(0);
        let res = wp_finalize_template_enhancement_output_buffer(&mut ctx, &env, &body, phase);
        Ok(json!({
            "out": bo_out(&Value::String(res)),
            "events": *events.lock().unwrap(),
        }))
    }
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    match function {
        "get_query_template" => eval_query(input),
        "locate_template" => eval_locate(input),
        "wp_finalize_template_enhancement_output_buffer" => eval_enhancement(input),
        other => Err(format!("unknown template vector {other}").into()),
    }
}
