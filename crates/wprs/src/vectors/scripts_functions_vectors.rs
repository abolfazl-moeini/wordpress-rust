//! Development-only JSON transport for `wprs_scripts::functions`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::{Callback, HookContext, do_action};
use wprs_php::{Key, PhpArray, Value};
use wprs_scripts::deps::WpDeps;
use wprs_scripts::functions::{
    AssetsGlobals, wp_add_inline_script, wp_add_inline_style, wp_dequeue_script, wp_dequeue_style,
    wp_deregister_script, wp_deregister_style, wp_enqueue_script, wp_enqueue_style,
    wp_localize_script, wp_print_scripts, wp_print_styles, wp_register_script, wp_register_style,
    wp_script_add_data, wp_script_is, wp_scripts, wp_set_script_translations, wp_style_add_data,
    wp_style_is, wp_styles,
};

fn str_list(items: &[String]) -> Value {
    let mut a = PhpArray::new();
    for (i, s) in items.iter().enumerate() {
        a.insert(Key::Int(i as i64), Value::String(s.as_bytes().to_vec()));
    }
    Value::Array(a)
}

fn dump_deps(deps: Option<&WpDeps>) -> Json {
    let Some(deps) = deps else {
        return Json::Null;
    };
    let reg: Vec<Json> = deps
        .registered
        .iter()
        .map(|d| {
            json!([
                bo_out(&Value::String(d.handle.as_bytes().to_vec())),
                bo_out(&d.src),
                bo_out(&str_list(&d.deps)),
                bo_out(&d.ver),
                bo_out(&d.args),
                bo_out(&Value::Array(d.extra.clone())),
                d.textdomain.as_ref().map_or(Json::Null, bo_out),
                bo_out(&d.translations_path),
            ])
        })
        .collect();
    json!({
        "registered": reg,
        "queue": bo_out(&str_list(&deps.queue)),
        "done": bo_out(&str_list(&deps.done)),
    })
}

struct TestEnv {
    ctx: CommentVecCtx,
    globals: AssetsGlobals,
    notices: Arc<Mutex<Vec<Json>>>,
    events: Arc<Mutex<Vec<String>>>,
}

fn setup_env(input: &Json) -> TestEnv {
    let mut ctx = CommentVecCtx::default();
    for act in input["did_actions"].as_array().into_iter().flatten() {
        if let Some(name) = act.as_str() {
            do_action(&mut ctx, name, &[]);
        }
    }
    let notices = Arc::new(Mutex::new(Vec::new()));
    let n_cb = Arc::clone(&notices);
    ctx.hooks().add(
        "doing_it_wrong_run",
        "sf_capture_notice",
        10,
        Callback {
            accepted_args: 3,
            function: Arc::new(move |_, args| {
                let f = args.first().map_or(Value::String(Vec::new()), |v| {
                    Value::String(v.to_string_bytes())
                });
                let m = args.get(1).map_or(Value::String(Vec::new()), |v| {
                    Value::String(v.to_string_bytes())
                });
                let ver = args.get(2).map_or(Value::String(Vec::new()), |v| {
                    Value::String(v.to_string_bytes())
                });
                n_cb.lock()
                    .unwrap()
                    .push(json!([bo_out(&f), bo_out(&m), bo_out(&ver)]));
                Value::Null
            }),
        },
    );

    let events = Arc::new(Mutex::new(Vec::new()));
    for ev_name in ["wp_default_scripts", "wp_default_styles"] {
        let e_cb = Arc::clone(&events);
        ctx.hooks().add(
            ev_name,
            &format!("sf_capture_{ev_name}"),
            10,
            Callback {
                accepted_args: 0,
                function: Arc::new(move |_, _| {
                    e_cb.lock().unwrap().push(ev_name.to_string());
                    Value::Null
                }),
            },
        );
    }

    let globals = AssetsGlobals {
        wp_scripts: None,
        wp_styles: None,
        is_admin: input["is_admin"].as_bool().unwrap_or(false),
        pagenow: input["pagenow"].as_str().unwrap_or("index.php").to_string(),
    };
    TestEnv {
        ctx,
        globals,
        notices,
        events,
    }
}

fn eval_script_api(input: &Json) -> Json {
    let TestEnv {
        mut ctx,
        mut globals,
        notices,
        events,
    } = setup_env(input);
    let mut results = Vec::new();
    for op in input["ops"].as_array().into_iter().flatten() {
        let kind = op["op"].as_str().unwrap_or_default();
        let handle = op["handle"].as_str().unwrap_or_default();
        match kind {
            "wp_scripts" => {
                let _ = wp_scripts(&mut ctx, &mut globals);
                results.push(Json::Bool(true));
            }
            "fire_init" => {
                do_action(&mut ctx, "init", &[]);
                results.push(Json::Bool(true));
            }
            "register" => {
                let r = wp_register_script(
                    &mut ctx,
                    &mut globals,
                    handle,
                    bo_in(&op["src"]),
                    bo_in(&op["deps"]),
                    bo_in(&op["ver"]),
                    bo_in(&op["args"]),
                );
                results.push(Json::Bool(r));
            }
            "enqueue" => {
                wp_enqueue_script(
                    &mut ctx,
                    &mut globals,
                    handle,
                    bo_in(&op["src"]),
                    bo_in(&op["deps"]),
                    bo_in(&op["ver"]),
                    bo_in(&op["args"]),
                );
                results.push(Json::Null);
            }
            "dequeue" => {
                wp_dequeue_script(&mut ctx, &mut globals, handle);
                results.push(Json::Null);
            }
            "deregister" => {
                let in_hook = op["in_hook"].as_str().unwrap_or_default();
                if !in_hook.is_empty() {
                    let g_cell = Arc::new(Mutex::new(std::mem::take(&mut globals)));
                    let g_cb = Arc::clone(&g_cell);
                    let h = handle.to_string();
                    ctx.hooks().add(
                        in_hook,
                        "sf_dereg_in_hook",
                        10,
                        Callback {
                            accepted_args: 0,
                            function: Arc::new(move |ctx, _| {
                                let mut g = g_cb.lock().unwrap();
                                wp_deregister_script(ctx, &mut g, &h);
                                Value::Null
                            }),
                        },
                    );
                    do_action(&mut ctx, in_hook, &[]);
                    ctx.hooks().remove(in_hook, "sf_dereg_in_hook", 10);
                    globals = std::mem::take(&mut *g_cell.lock().unwrap());
                } else {
                    wp_deregister_script(&mut ctx, &mut globals, handle);
                }
                results.push(Json::Null);
            }
            "add_inline" => {
                let data = bo_in(&op["data"]).to_string_bytes();
                let pos = op["position"].as_str().unwrap_or("after");
                let r = wp_add_inline_script(&mut ctx, &mut globals, handle, &data, pos);
                results.push(Json::Bool(r));
            }
            "localize" => {
                let obj = op["object"].as_str().unwrap_or_default();
                let r = wp_localize_script(&mut ctx, &mut globals, handle, obj, bo_in(&op["l10n"]));
                results.push(Json::Bool(r));
            }
            "add_data" => {
                let r = wp_script_add_data(
                    &mut ctx,
                    &mut globals,
                    handle,
                    &bo_in(&op["key"]),
                    bo_in(&op["val"]),
                );
                results.push(Json::Bool(r));
            }
            "set_translations" => {
                let dom = Value::String(
                    op["domain"]
                        .as_str()
                        .unwrap_or("default")
                        .as_bytes()
                        .to_vec(),
                );
                let path = Value::String(op["path"].as_str().unwrap_or("").as_bytes().to_vec());
                let r = wp_set_script_translations(&mut ctx, &mut globals, handle, dom, path);
                results.push(Json::Bool(r));
            }
            "is" => {
                let status = op["status"].as_str().unwrap_or("enqueued");
                let r = wp_script_is(&mut ctx, &mut globals, handle, status);
                results.push(Json::Bool(r));
            }
            _ => {}
        }
    }
    json!({
        "results": results,
        "events": *events.lock().unwrap(),
        "notices": *notices.lock().unwrap(),
        "state": dump_deps(globals.wp_scripts.as_ref()),
    })
}

fn eval_print_scripts(input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let TestEnv {
        mut ctx,
        mut globals,
        notices,
        events,
    } = setup_env(input);
    if input["init_scripts"].as_bool().unwrap_or(false) {
        let s = wp_scripts(&mut ctx, &mut globals);
        for r in input["register"].as_array().into_iter().flatten() {
            let mut deps_arr = PhpArray::new();
            for (i, d) in r["deps"].as_array().into_iter().flatten().enumerate() {
                deps_arr.insert(
                    Key::Int(i as i64),
                    Value::String(d.as_str().unwrap_or_default().as_bytes().to_vec()),
                );
            }
            s.add(
                r["handle"].as_str().unwrap_or_default(),
                Value::String(r["src"].as_str().unwrap_or_default().as_bytes().to_vec()),
                Value::Array(deps_arr),
                Value::String(r["ver"].as_str().unwrap_or_default().as_bytes().to_vec()),
                Value::Null,
            );
        }
        for h in input["enqueue"].as_array().into_iter().flatten() {
            if let Some(name) = h.as_str() {
                s.enqueue(&[name.to_string()]);
            }
        }
    }
    for hk in input["hooks"].as_array().into_iter().flatten() {
        let name = hk.as_str().unwrap_or_default();
        let ev = Arc::clone(&events);
        match name {
            "wp_print_scripts" => {
                ctx.hooks().add(
                    "wp_print_scripts",
                    "sf_hook",
                    10,
                    Callback {
                        accepted_args: 0,
                        function: Arc::new(move |_, _| {
                            ev.lock().unwrap().push("wp_print_scripts".to_string());
                            Value::Null
                        }),
                    },
                );
            }
            "print_scripts_array" => {
                ctx.hooks().add(
                    "print_scripts_array",
                    "sf_hook",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(move |_, args| {
                            let val = args.first().cloned().unwrap_or(Value::Null);
                            let mut names = Vec::new();
                            if let Value::Array(ref a) = val {
                                for (_, item) in a.iter() {
                                    names.push(
                                        String::from_utf8_lossy(&item.to_string_bytes())
                                            .into_owned(),
                                    );
                                }
                            }
                            ev.lock()
                                .unwrap()
                                .push(format!("print_scripts_array:{}", names.join(",")));
                            val
                        }),
                    },
                );
            }
            "script_loader_src" => {
                ctx.hooks().add(
                    "script_loader_src",
                    "sf_hook",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, args| {
                            let mut src = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            let h = args
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            ev.lock().unwrap().push(format!("script_loader_src:{h}"));
                            src.extend_from_slice(b"&filtered=1");
                            Value::String(src)
                        }),
                    },
                );
            }
            "script_loader_tag" => {
                ctx.hooks().add(
                    "script_loader_tag",
                    "sf_hook",
                    10,
                    Callback {
                        accepted_args: 3,
                        function: Arc::new(move |_, args| {
                            let tag = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            let h = args
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            ev.lock().unwrap().push(format!("script_loader_tag:{h}"));
                            let mut out = format!("<!--tag:{h}-->").into_bytes();
                            out.extend_from_slice(&tag);
                            Value::String(out)
                        }),
                    },
                );
            }
            _ => {}
        }
    }
    let ret = wp_print_scripts(&mut ctx, &mut globals, bo_in(&input["handles"]))
        .map_err(|e| e.to_string())?;
    let out = globals
        .wp_scripts
        .as_ref()
        .map_or(Vec::new(), |s| s.out.clone());
    Ok(json!({
        "ret": bo_out(&str_list(&ret)),
        "out": bo_out(&Value::String(out)),
        "events": *events.lock().unwrap(),
        "notices": *notices.lock().unwrap(),
        "instantiated": globals.wp_scripts.is_some(),
    }))
}

fn eval_style_api(input: &Json) -> Json {
    let TestEnv {
        mut ctx,
        mut globals,
        notices,
        events,
    } = setup_env(input);
    let mut results = Vec::new();
    for op in input["ops"].as_array().into_iter().flatten() {
        let kind = op["op"].as_str().unwrap_or_default();
        let handle = op["handle"].as_str().unwrap_or_default();
        match kind {
            "wp_styles" => {
                let _ = wp_styles(&mut ctx, &mut globals);
                results.push(Json::Bool(true));
            }
            "register" => {
                let r = wp_register_style(
                    &mut ctx,
                    &mut globals,
                    handle,
                    bo_in(&op["src"]),
                    bo_in(&op["deps"]),
                    bo_in(&op["ver"]),
                    bo_in(&op["media"]),
                );
                results.push(Json::Bool(r));
            }
            "enqueue" => {
                wp_enqueue_style(
                    &mut ctx,
                    &mut globals,
                    handle,
                    bo_in(&op["src"]),
                    bo_in(&op["deps"]),
                    bo_in(&op["ver"]),
                    bo_in(&op["media"]),
                );
                results.push(Json::Null);
            }
            "dequeue" => {
                wp_dequeue_style(&mut ctx, &mut globals, handle);
                results.push(Json::Null);
            }
            "deregister" => {
                wp_deregister_style(&mut ctx, &mut globals, handle);
                results.push(Json::Null);
            }
            "add_inline" => {
                let data = bo_in(&op["data"]).to_string_bytes();
                let r = wp_add_inline_style(&mut ctx, &mut globals, handle, &data);
                results.push(Json::Bool(r));
            }
            "add_data" => {
                let r = wp_style_add_data(
                    &mut ctx,
                    &mut globals,
                    handle,
                    &bo_in(&op["key"]),
                    bo_in(&op["val"]),
                );
                results.push(Json::Bool(r));
            }
            "is" => {
                let status = op["status"].as_str().unwrap_or("enqueued");
                let r = wp_style_is(&mut ctx, &mut globals, handle, status);
                results.push(Json::Bool(r));
            }
            _ => {}
        }
    }
    json!({
        "results": results,
        "events": *events.lock().unwrap(),
        "notices": *notices.lock().unwrap(),
        "state": dump_deps(globals.wp_styles.as_ref()),
    })
}

fn eval_print_styles(input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let TestEnv {
        mut ctx,
        mut globals,
        notices,
        events,
    } = setup_env(input);
    if input["init_styles"].as_bool().unwrap_or(false) {
        let s = wp_styles(&mut ctx, &mut globals);
        for r in input["register"].as_array().into_iter().flatten() {
            let mut deps_arr = PhpArray::new();
            for (i, d) in r["deps"].as_array().into_iter().flatten().enumerate() {
                deps_arr.insert(
                    Key::Int(i as i64),
                    Value::String(d.as_str().unwrap_or_default().as_bytes().to_vec()),
                );
            }
            s.add(
                r["handle"].as_str().unwrap_or_default(),
                Value::String(r["src"].as_str().unwrap_or_default().as_bytes().to_vec()),
                Value::Array(deps_arr),
                Value::String(r["ver"].as_str().unwrap_or_default().as_bytes().to_vec()),
                Value::String(r["media"].as_str().unwrap_or("all").as_bytes().to_vec()),
            );
        }
        for h in input["enqueue"].as_array().into_iter().flatten() {
            if let Some(name) = h.as_str() {
                s.enqueue(&[name.to_string()]);
            }
        }
    }
    for hk in input["hooks"].as_array().into_iter().flatten() {
        let name = hk.as_str().unwrap_or_default();
        let ev = Arc::clone(&events);
        match name {
            "wp_print_styles" => {
                ctx.hooks().add(
                    "wp_print_styles",
                    "sf_hook",
                    10,
                    Callback {
                        accepted_args: 0,
                        function: Arc::new(move |_, _| {
                            ev.lock().unwrap().push("wp_print_styles".to_string());
                            Value::Null
                        }),
                    },
                );
            }
            "print_styles_array" => {
                ctx.hooks().add(
                    "print_styles_array",
                    "sf_hook",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(move |_, args| {
                            let val = args.first().cloned().unwrap_or(Value::Null);
                            let mut names = Vec::new();
                            if let Value::Array(ref a) = val {
                                for (_, item) in a.iter() {
                                    names.push(
                                        String::from_utf8_lossy(&item.to_string_bytes())
                                            .into_owned(),
                                    );
                                }
                            }
                            ev.lock()
                                .unwrap()
                                .push(format!("print_styles_array:{}", names.join(",")));
                            val
                        }),
                    },
                );
            }
            "style_loader_src" => {
                ctx.hooks().add(
                    "style_loader_src",
                    "sf_hook",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, args| {
                            let mut src = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            let h = args
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            ev.lock().unwrap().push(format!("style_loader_src:{h}"));
                            src.extend_from_slice(b"&filtered=1");
                            Value::String(src)
                        }),
                    },
                );
            }
            "style_loader_tag" => {
                ctx.hooks().add(
                    "style_loader_tag",
                    "sf_hook",
                    10,
                    Callback {
                        accepted_args: 4,
                        function: Arc::new(move |_, args| {
                            let tag = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            let h = args
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            ev.lock().unwrap().push(format!("style_loader_tag:{h}"));
                            let mut out = format!("<!--tag:{h}-->").into_bytes();
                            out.extend_from_slice(&tag);
                            Value::String(out)
                        }),
                    },
                );
            }
            _ => {}
        }
    }
    let ret = wp_print_styles(&mut ctx, &mut globals, bo_in(&input["handles"]))
        .map_err(|e| e.to_string())?;
    let out = globals
        .wp_styles
        .as_ref()
        .map_or(Vec::new(), |s| s.out.clone());
    Ok(json!({
        "ret": bo_out(&str_list(&ret)),
        "out": bo_out(&Value::String(out)),
        "events": *events.lock().unwrap(),
        "notices": *notices.lock().unwrap(),
        "instantiated": globals.wp_styles.is_some(),
    }))
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    match function {
        "wp_register_script" => Ok(eval_script_api(input)),
        "wp_print_scripts" => eval_print_scripts(input),
        "wp_register_style" => Ok(eval_style_api(input)),
        "wp_print_styles" => eval_print_styles(input),
        other => Err(format!("unknown scripts functions vector {other}").into()),
    }
}
