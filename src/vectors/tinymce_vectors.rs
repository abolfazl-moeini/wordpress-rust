//! Development-only JSON transport for `tinymce_scripts.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::editor::EditorState;
use crate::tinymce_scripts::{
    PrintEnv, PrintState, TinymceEnv, print_default_editor_scripts, print_tinymce_scripts,
    wp_fullscreen_html, wp_link_dialog, wp_register_development_scripts,
    wp_register_tinymce_scripts, wp_tinymce_inline_scripts,
};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};
use wprs_scripts::deps::{DepsKind, WpDeps};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn includes_url(path: &str) -> String {
    format!(
        "https://example.test/wp-includes/{}",
        path.trim_start_matches('/')
    )
}

fn hex_out(bytes: &[u8]) -> Json {
    bo_out(&Value::String(bytes.to_vec()))
}

fn dump(deps: &WpDeps) -> Json {
    Json::Array(
        deps.registered
            .iter()
            .map(|d| {
                let mut list = PhpArray::new();
                for (i, dep) in d.deps.iter().enumerate() {
                    list.insert(Key::Int(i as i64), Value::String(dep.as_bytes().to_vec()));
                }
                json!([
                    hex_out(d.handle.as_bytes()),
                    bo_out(&d.src),
                    bo_out(&Value::Array(list)),
                    bo_out(&d.ver)
                ])
            })
            .collect(),
    )
}

fn hook(
    ctx: &mut CommentVecCtx,
    name: &str,
    id: &str,
    f: impl Fn(&[Value]) -> Value + Send + Sync + 'static,
) {
    ctx.hooks().add(
        name,
        id,
        10,
        Callback {
            accepted_args: 2,
            function: Arc::new(move |_, args| f(args)),
        },
    );
}

fn arr_with(v: &Value, extra: &[&str]) -> Value {
    let Value::Array(a) = v else {
        return v.clone();
    };
    let mut a = a.clone();
    for (next, e) in (a.iter().count() as i64..).zip(extra.iter()) {
        a.insert(Key::Int(next), Value::String(e.as_bytes().to_vec()));
    }
    Value::Array(a)
}

fn list_of(items: &[&str]) -> Value {
    let mut a = PhpArray::new();
    for (i, v) in items.iter().enumerate() {
        a.insert(Key::Int(i as i64), Value::String(v.as_bytes().to_vec()));
    }
    Value::Array(a)
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = CommentVecCtx::default();
    let debug = input["debug"].as_bool().unwrap_or(false);
    Ok(match function {
        "wp_register_tinymce_scripts" => {
            let mut deps = WpDeps::new(DepsKind::Scripts);
            let suffix = if debug { "" } else { ".min" };
            let env = TinymceEnv {
                tinymce_version: "49110-20250317",
                suffix,
                dev_suffix: ".min",
                compress_scripts: input["compress"].as_bool().unwrap_or(false),
                concatenate_scripts: input["concat"].as_bool().unwrap_or(false),
            };
            wp_register_tinymce_scripts(
                &mut deps,
                input["force"].as_bool().unwrap_or(false),
                &env,
                includes_url,
            );
            json!({ "registered": dump(&deps), "version": hex_out(b"49110-20250317") })
        }
        "wp_register_development_scripts" => {
            let mut deps = WpDeps::new(DepsKind::Scripts);
            if input["react"].as_bool().unwrap_or(false) {
                deps.add(
                    "react",
                    Value::String(b"/react.js".to_vec()),
                    list_of(&["wp-polyfill"]),
                    Value::String(b"18".to_vec()),
                    Value::Null,
                );
            }
            wp_register_development_scripts(&mut deps, debug, false);
            json!({ "registered": dump(&deps) })
        }
        "wp_tinymce_inline_scripts" => {
            let mut deps = WpDeps::new(DepsKind::Scripts);
            if input["library"].as_bool().unwrap_or(false) {
                deps.add(
                    "wp-block-library",
                    Value::String(b"/lib.js".to_vec()),
                    Value::Array(PhpArray::new()),
                    Value::String(b"1".to_vec()),
                    Value::Null,
                );
            }
            for h in input["hooks"].as_array().cloned().unwrap_or_default() {
                match h.as_str().unwrap_or_default() {
                    "plugins" => hook(&mut ctx, "tiny_mce_plugins", "plugins", |a| {
                        arr_with(&a[0], &["extra", "charmap"])
                    }),
                    "captions" => hook(&mut ctx, "disable_captions", "captions", |_| {
                        Value::Bool(true)
                    }),
                    "buttons" => {
                        hook(&mut ctx, "mce_buttons", "b1", |a| {
                            arr_with(&a[0], &["mybtn"])
                        });
                        hook(&mut ctx, "mce_buttons_2", "b2", |a| match &a[0] {
                            Value::Array(items) => {
                                let mut out = PhpArray::new();
                                for (i, (_, v)) in items.iter().skip(1).enumerate() {
                                    out.insert(Key::Int(i as i64), v.clone());
                                }
                                Value::Array(out)
                            }
                            other => other.clone(),
                        });
                        hook(&mut ctx, "mce_buttons_3", "b3", |_| list_of(&["x", "y"]));
                        hook(&mut ctx, "mce_buttons_4", "b4", |_| list_of(&["z"]));
                    }
                    "external" => hook(&mut ctx, "mce_external_plugins", "ext", |_| {
                        let mut a = PhpArray::new();
                        a.insert(key("p"), Value::String(b"https://x.test/p.js".to_vec()));
                        Value::Array(a)
                    }),
                    "settings" => hook(&mut ctx, "wp_editor_settings", "set", |_| {
                        let mut t = PhpArray::new();
                        t.insert(key("toolbar1"), Value::String(b"a,b".to_vec()));
                        t.insert(key("custom"), Value::String(b"{x:1}".to_vec()));
                        t.insert(key("flag"), Value::Bool(true));
                        t.insert(key("empty"), Value::String(Vec::new()));
                        let mut s = PhpArray::new();
                        s.insert(key("tinymce"), Value::Array(t));
                        Value::Array(s)
                    }),
                    "before_init" => hook(&mut ctx, "tiny_mce_before_init", "bi", |a| {
                        let Value::Array(mut s) = a[0].clone() else {
                            return a[0].clone();
                        };
                        s.remove(&key("classic_block_editor"));
                        s.insert(key("init_cb"), Value::String(b"function(){}".to_vec()));
                        s.insert(key("num"), Value::Int(5));
                        Value::Array(s)
                    }),
                    _ => {}
                }
            }
            wp_tinymce_inline_scripts(&mut ctx, &mut deps, debug, includes_url);
            json!({ "before": bo_out(&deps.get_data("wp-block-library", "before")) })
        }
        "_WP_Editors::wp_fullscreen_html" => {
            let (name, version) = wp_fullscreen_html();
            json!([[
                hex_out(name.as_bytes()),
                hex_out(b""),
                hex_out(version.as_bytes())
            ]])
        }
        "_WP_Editors::print_default_editor_scripts" => {
            let loc =
                String::from_utf8_lossy(&bo_in(&input["locale"]).to_string_bytes()).into_owned();
            let env = PrintEnv {
                user_locale: &loc,
                is_rtl: input["rtl"].as_bool().unwrap_or(false),
                user_can_richedit: input["richedit"].as_bool().unwrap_or(false),
                script_debug: debug,
                nonce: "{NONCE}",
                tinymce_version: "49110-20250317",
                bloginfo_language: &loc.replace('_', "-"),
                wp_version: "7.1.4",
            };
            let mut editor = EditorState::default();
            let mut state = PrintState::default();
            let mut results = Vec::new();
            for call in input["calls"].as_array().cloned().unwrap_or_default() {
                let out = match call.as_str().unwrap_or_default() {
                    "link" => wp_link_dialog(&mut state.link_dialog_printed, "{NONCE}"),
                    "tinymce" => print_tinymce_scripts(
                        &mut ctx,
                        &mut editor,
                        &mut state,
                        &env,
                        &includes_url,
                        Vec::new,
                    ),
                    _ => print_default_editor_scripts(
                        &mut ctx,
                        &mut editor,
                        &mut state,
                        &env,
                        includes_url,
                        Vec::new,
                    ),
                };
                results.push(hex_out(&out));
            }
            Json::Array(results)
        }
        other => return Err(format!("unknown tinymce vector {other}").into()),
    })
}
