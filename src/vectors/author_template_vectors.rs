//! Development-only JSON transport for `wprs_theme::author_template`
//! and `wprs_theme::template_api::{get_header, get_footer, get_sidebar}`.

use crate::block_objects_vectors::bo_out;
use crate::comment_api_vectors::CommentVecCtx;
use serde_json::{Value as Json, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::author_template::{
    AuthorEnv, AuthorPost, AuthorUser, clear_multi_author_cache, get_the_author,
    get_the_author_link, get_the_author_posts, get_the_author_posts_link, get_the_modified_author,
    is_multi_author, the_author, the_author_link, the_author_meta, the_author_posts,
    the_author_posts_link, the_modified_author, wp_list_authors,
};
use wprs_theme::template_api::{TemplateEnv, get_footer, get_header, get_sidebar};

fn fixture_users_and_posts(has_edit_last: bool) -> (Vec<AuthorUser>, Vec<AuthorPost>) {
    let names = [
        (1, "wprs_admin"),
        (2, "wprs_administrator"),
        (3, "wprs_editor"),
        (4, "wprs_author"),
        (5, "wprs_contributor"),
        (6, "wprs_subscriber"),
        (7, "wprs_cap_custom"),
        (8, "wprs_cap_multi"),
        (9, "wprs_cap_norole"),
        (10, "wprs_cap_ghost"),
    ];
    let users = names
        .iter()
        .map(|&(id, name)| AuthorUser {
            id,
            user_login: name.into(),
            user_nicename: name.into(),
            user_email: format!("{name}@example.test"),
            user_url: String::new(),
            display_name: name.into(),
            first_name: String::new(),
            last_name: String::new(),
            description: String::new(),
        })
        .collect();
    let mut posts = Vec::new();
    for i in 1..=5 {
        posts.push(AuthorPost {
            id: i,
            post_author: 1,
            post_type: "post".into(),
            post_status: "publish".into(),
            edit_last: if i == 1 && has_edit_last {
                Some(1)
            } else {
                None
            },
        });
    }
    posts.push(AuthorPost {
        id: 6,
        post_author: 4,
        post_type: "post".into(),
        post_status: "publish".into(),
        edit_last: None,
    });
    (users, posts)
}

fn eval_author_tags(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    let deprecations = Arc::new(Mutex::new(Vec::<Json>::new()));
    let dep_cb = Arc::clone(&deprecations);
    ctx.hooks().add(
        "deprecated_argument_run",
        "at_dep",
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
                dep_cb
                    .lock()
                    .unwrap()
                    .push(json!([bo_out(&f), bo_out(&m), bo_out(&ver)]));
                Value::Null
            }),
        },
    );

    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    for hk in input["hooks"].as_array().into_iter().flatten() {
        let ev = Arc::clone(&events);
        match hk.as_str().unwrap_or_default() {
            "the_author" => {
                ctx.hooks().add(
                    "the_author",
                    "at_h",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(move |_, args| {
                            ev.lock().unwrap().push("the_author".into());
                            let s = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            if s.is_empty() {
                                Value::String(Vec::new())
                            } else {
                                let mut out = s;
                                out.extend_from_slice(b" (filtered)");
                                Value::String(out)
                            }
                        }),
                    },
                );
            }
            "the_author_link" => {
                ctx.hooks().add(
                    "the_author_link",
                    "at_h",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, args| {
                            let link = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            let url = args
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            ev.lock().unwrap().push(format!("the_author_link:{url}"));
                            let mut out = b"[".to_vec();
                            out.extend_from_slice(&link);
                            out.push(b']');
                            Value::String(out)
                        }),
                    },
                );
            }
            "the_author_posts_link" => {
                ctx.hooks().add(
                    "the_author_posts_link",
                    "at_h",
                    10,
                    Callback {
                        accepted_args: 3,
                        function: Arc::new(move |_, args| {
                            let link = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            let title = args
                                .get(2)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            ev.lock()
                                .unwrap()
                                .push(format!("the_author_posts_link:{title}"));
                            let mut out = b"{".to_vec();
                            out.extend_from_slice(&link);
                            out.push(b'}');
                            Value::String(out)
                        }),
                    },
                );
            }
            "the_modified_author" => {
                ctx.hooks().add(
                    "the_modified_author",
                    "at_h",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(move |_, args| {
                            ev.lock().unwrap().push("the_modified_author".into());
                            let mut s = args.first().map_or(Vec::new(), Value::to_string_bytes);
                            s.push(b'!');
                            Value::String(s)
                        }),
                    },
                );
            }
            "is_multi_author" => {
                ctx.hooks().add(
                    "is_multi_author",
                    "at_h",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(move |_, args| {
                            let b = matches!(args.first(), Some(Value::Bool(true)));
                            ev.lock()
                                .unwrap()
                                .push(format!("is_multi_author:{}", if b { "1" } else { "0" }));
                            Value::Bool(!b)
                        }),
                    },
                );
            }
            _ => {}
        }
    }

    let has_post = input["has_post"].as_bool().unwrap_or(false);
    let has_edit_last = input["has_edit_last"].as_bool().unwrap_or(false);
    let (users, posts) = fixture_users_and_posts(has_edit_last);
    let authordata = if input["has_author"].as_bool().unwrap_or(false) {
        Some(AuthorUser {
            id: 1,
            user_login: "alice".into(),
            user_nicename: "alice".into(),
            user_email: "alice@example.test".into(),
            user_url: if input["has_url"].as_bool().unwrap_or(false) {
                "https://alice.example.test".into()
            } else {
                String::new()
            },
            display_name: "Alice Writer".into(),
            first_name: String::new(),
            last_name: String::new(),
            description: String::new(),
        })
    } else {
        None
    };

    let mut env = AuthorEnv {
        home_url: "https://example.test".into(),
        author_permastruct: String::new(),
        authordata,
        current_post: if has_post {
            Some(posts[0].clone())
        } else {
            None
        },
        users,
        posts,
        multi_author_transient: None,
        out: String::new(),
    };

    let clear_cache = input["clear_cache"].as_bool().unwrap_or(false);
    if clear_cache {
        clear_multi_author_cache(&mut env);
    }
    let dep = input["deprecated"].as_str().unwrap_or("");
    let dep_echo = input["deprecated_echo"].as_bool().unwrap_or(true);
    let a1 = get_the_author(&mut ctx, &env, dep);
    env.out.clear();
    let a2 = the_author(&mut ctx, &mut env, dep, dep_echo);
    let out_author = std::mem::take(&mut env.out);

    let mod_a = get_the_modified_author(&mut ctx, &env, None);
    the_modified_author(&mut ctx, &mut env);
    let out_mod = std::mem::take(&mut env.out);

    let field = input["meta_field"].as_str().unwrap_or("");
    the_author_meta(&mut ctx, &mut env, field, None);
    let out_meta = std::mem::take(&mut env.out);

    let use_title = input["use_title_attr"].as_bool().unwrap_or(true);
    let lnk = get_the_author_link(&mut ctx, &env, use_title);
    the_author_link(&mut ctx, &mut env, use_title);
    let out_lnk = std::mem::take(&mut env.out);

    let cnt = get_the_author_posts(&env);
    the_author_posts(&mut env);
    let out_cnt = std::mem::take(&mut env.out);

    let plnk = get_the_author_posts_link(&mut ctx, &env);
    the_author_posts_link(&mut ctx, &mut env, dep);
    let out_plnk = std::mem::take(&mut env.out);

    let multi = is_multi_author(&mut ctx, &mut env);
    if clear_cache {
        clear_multi_author_cache(&mut env);
    }

    json!({
        "get_the_author": bo_out(&Value::String(a1.into_bytes())),
        "the_author_ret": bo_out(&Value::String(a2.into_bytes())),
        "the_author_out": bo_out(&Value::String(out_author.into_bytes())),
        "get_the_modified_author": mod_a.map(|s| bo_out(&Value::String(s.into_bytes()))),
        "the_modified_author_out": bo_out(&Value::String(out_mod.into_bytes())),
        "the_author_meta_out": bo_out(&Value::String(out_meta.into_bytes())),
        "get_the_author_link": bo_out(&Value::String(lnk.into_bytes())),
        "the_author_link_out": bo_out(&Value::String(out_lnk.into_bytes())),
        "get_the_author_posts": cnt,
        "the_author_posts_out": bo_out(&Value::String(out_cnt.into_bytes())),
        "get_the_author_posts_link": bo_out(&Value::String(plnk.into_bytes())),
        "the_author_posts_link_out": bo_out(&Value::String(out_plnk.into_bytes())),
        "is_multi_author": multi,
        "transient_cleared": env.multi_author_transient.is_none(),
        "events": *events.lock().unwrap(),
        "deprecations": *deprecations.lock().unwrap(),
        "db_user1_display": "wprs_admin",
        "db_user1_post_count": 5,
    })
}

fn eval_list_authors(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    for hk in input["hooks"].as_array().into_iter().flatten() {
        let ev = Arc::clone(&events);
        match hk.as_str().unwrap_or_default() {
            "wp_list_authors_args" => {
                ctx.hooks().add(
                    "wp_list_authors_args",
                    "at_h",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, args| {
                            let val = args.first().cloned().unwrap_or(Value::Null);
                            let ob = if let Value::Array(ref a) = val {
                                a.get(&Key::from_bytes(b"orderby".to_vec()))
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default()
                            } else {
                                String::new()
                            };
                            ev.lock()
                                .unwrap()
                                .push(format!("wp_list_authors_args:{ob}"));
                            val
                        }),
                    },
                );
            }
            "pre_counts" => {
                ctx.hooks().add(
                    "pre_wp_list_authors_post_counts_query",
                    "at_h",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, _| {
                            ev.lock().unwrap().push("pre_counts".into());
                            let mut a = PhpArray::new();
                            a.insert(Key::Int(1), Value::Int(7));
                            Value::Array(a)
                        }),
                    },
                );
            }
            _ => {}
        }
    }

    let (users, posts) = fixture_users_and_posts(false);
    let mut env = AuthorEnv {
        home_url: "https://example.test".into(),
        author_permastruct: String::new(),
        users,
        posts,
        ..AuthorEnv::default()
    };

    let mut args = PhpArray::new();
    if let Some(obj) = input["args"].as_object() {
        for (k, v) in obj {
            let pv = match v {
                Json::Bool(b) => Value::Bool(*b),
                Json::String(s) => Value::String(s.as_bytes().to_vec()),
                Json::Number(n) => Value::Int(n.as_i64().unwrap_or(0)),
                _ => Value::Null,
            };
            args.insert(Key::from_bytes(k.as_bytes().to_vec()), pv);
        }
    }

    let ret = wp_list_authors(&mut ctx, &mut env, &args);
    json!({
        "ret": ret.map(|s| bo_out(&Value::String(s.into_bytes()))),
        "echoed": bo_out(&Value::String(env.out.into_bytes())),
        "events": *events.lock().unwrap(),
    })
}

fn eval_header_footer_sidebar(input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root: PathBuf =
        std::env::temp_dir().join(format!("wprs_hfs_rs_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let child = root.join("child");
    let parent = root.join("parent");
    let compat = root.join("compat");
    std::fs::create_dir_all(&child)?;
    std::fs::create_dir_all(&parent)?;
    std::fs::create_dir_all(&compat)?;
    for name in ["header.php", "footer.php", "sidebar.php"] {
        std::fs::write(compat.join(name), b"<?php // compat\n")?;
    }
    for rel in input["files"].as_array().into_iter().flatten() {
        if let Some(s) = rel.as_str() {
            let full = root.join(s);
            if let Some(p) = full.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&full, b"<?php // tpl\n")?;
        }
    }

    let mut ctx = CommentVecCtx::default();
    let mut env = TemplateEnv {
        stylesheet: "child".into(),
        template: "parent".into(),
        stylesheet_dir: child.to_string_lossy().into_owned(),
        template_dir: parent.to_string_lossy().into_owned(),
        compat_dir: compat.to_string_lossy().into_owned(),
        ..TemplateEnv::default()
    };

    let fn_name = input["fn"].as_str().unwrap_or("get_header").to_string();
    let events = Arc::new(Mutex::new(Vec::<Json>::new()));
    let ev_cb = Arc::clone(&events);
    let fn_clone = fn_name.clone();
    ctx.hooks().add(
        &fn_name,
        "hfs_ev",
        10,
        Callback {
            accepted_args: 2,
            function: Arc::new(move |_, args| {
                let name_json = match args.first() {
                    Some(Value::String(b)) => Json::String(String::from_utf8_lossy(b).into_owned()),
                    _ => Json::Null,
                };
                let mut map = serde_json::Map::new();
                if let Some(Value::Array(a)) = args.get(1) {
                    for (k, v) in a.iter() {
                        let ks = match k {
                            Key::Int(i) => i.to_string(),
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        };
                        map.insert(
                            ks,
                            Json::String(
                                String::from_utf8_lossy(&v.to_string_bytes()).into_owned(),
                            ),
                        );
                    }
                }
                let args_val = if map.is_empty() {
                    Json::Array(Vec::new())
                } else {
                    Json::Object(map)
                };
                ev_cb
                    .lock()
                    .unwrap()
                    .push(json!([fn_clone, name_json, args_val]));
                Value::Null
            }),
        },
    );

    let root_str = root.to_string_lossy().into_owned();
    let real_str = std::fs::canonicalize(&root)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| root_str.clone());
    let compat_prefix = format!("{}/", compat.to_string_lossy());
    let loaded = Arc::new(Mutex::new(Vec::<String>::new()));
    let ld_cb = Arc::clone(&loaded);
    ctx.hooks().add(
        "wp_before_load_template",
        "hfs_load",
        10,
        Callback {
            accepted_args: 3,
            function: Arc::new(move |_, args| {
                let file = args
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                let norm = if let Some(rest) = file.strip_prefix(&compat_prefix) {
                    format!("<WP_COMPAT>/{rest}")
                } else {
                    file.replace(&real_str, "<ROOT>")
                        .replace(&root_str, "<ROOT>")
                };
                ld_cb.lock().unwrap().push(norm);
                Value::Null
            }),
        },
    );

    let mut php_args = PhpArray::new();
    if let Some(obj) = input["args"].as_object() {
        for (k, v) in obj {
            php_args.insert(
                Key::from_bytes(k.as_bytes().to_vec()),
                Value::String(v.as_str().unwrap_or_default().as_bytes().to_vec()),
            );
        }
    }
    let name_opt = input["name"].as_str();
    let found = match fn_name.as_str() {
        "get_header" => get_header(&mut ctx, &mut env, name_opt, Value::Array(php_args)),
        "get_footer" => get_footer(&mut ctx, &mut env, name_opt, Value::Array(php_args)),
        "get_sidebar" => get_sidebar(&mut ctx, &mut env, name_opt, Value::Array(php_args)),
        _ => false,
    };

    let _ = std::fs::remove_dir_all(&root);

    Ok(json!({
        "found": found,
        "loaded": *loaded.lock().unwrap(),
        "events": *events.lock().unwrap(),
    }))
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    match function {
        "get_the_author" => Ok(eval_author_tags(input)),
        "wp_list_authors" => Ok(eval_list_authors(input)),
        "get_header" => eval_header_footer_sidebar(input),
        other => Err(format!("unknown author template vector {other}").into()),
    }
}
