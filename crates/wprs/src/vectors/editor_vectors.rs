//! Development-only JSON transport for `editor.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::editor::{
    EditorState, ParseSettingsEnv, default_settings, get_baseurl, get_mce_locale, get_translation,
    parse_init, parse_settings, wp_mce_translation,
};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_blocks::registries::DoingItWrong;
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn includes_url(path: &str) -> String {
    format!(
        "https://example.test/wp-includes/{}",
        path.trim_start_matches('/')
    )
}

fn locale(input: &Json) -> String {
    if input.get("locale").is_none() {
        return "en_US".into();
    }
    String::from_utf8_lossy(&bo_in(&input["locale"]).to_string_bytes()).into_owned()
}

fn hex_out(bytes: &[u8]) -> Json {
    bo_out(&Value::String(bytes.to_vec()))
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = CommentVecCtx::default();
    let mut state = EditorState::default();
    Ok(match function {
        "_WP_Editors::get_translation" => bo_out(&Value::Array(get_translation())),
        "_WP_Editors::wp_mce_translation" => {
            if input["extra"].as_bool().unwrap_or(false) {
                ctx.hooks().add(
                    "wp_mce_translation",
                    "extra",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(|_, args| {
                            let Some(Value::Array(mut t)) = args.first().cloned() else {
                                return Value::Null;
                            };
                            let put = |t: &mut PhpArray, k: &str, v: &str| {
                                t.insert(key(k), Value::String(v.as_bytes().to_vec()));
                            };
                            put(&mut t, "Bold", "Fett &amp; <b>");
                            put(&mut t, "Italic", "Italic");
                            put(&mut t, "new key", "it's &quot;q&quot;");
                            put(&mut t, "same", "same");
                            Value::Array(t)
                        }),
                    },
                );
            }
            let arg = String::from_utf8_lossy(&bo_in(&input["arg"]).to_string_bytes()).into_owned();
            let out = wp_mce_translation(
                &mut ctx,
                &mut state,
                &arg,
                input["json_only"].as_bool().unwrap_or(false),
                &locale(input),
                input["rtl"].as_bool().unwrap_or(false),
                || includes_url("js/tinymce"),
            );
            hex_out(&out)
        }
        "_WP_Editors::parse_settings" => {
            if input["hook"].as_bool().unwrap_or(false) {
                ctx.hooks().add(
                    "wp_editor_settings",
                    "hook",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(|_, args| {
                            let Some(Value::Array(mut t)) = args.first().cloned() else {
                                return Value::Null;
                            };
                            t.insert(key("quicktags"), Value::Bool(false));
                            t.insert(key("textarea_rows"), Value::Int(9));
                            Value::Array(t)
                        }),
                    },
                );
            }
            let env = ParseSettingsEnv {
                user_can_richedit: input["richedit"].as_bool().unwrap_or(false),
                ed_size: input["ed_size"].as_i64().unwrap_or(0),
            };
            let mut notices: Vec<DoingItWrong> = Vec::new();
            let set = parse_settings(
                &mut ctx,
                &mut state,
                &bo_in(&input["id"]).to_string_bytes(),
                &bo_in(&input["settings"]),
                &env,
                &mut notices,
            );
            json!({
                "set": bo_out(&set),
                "notices": notices
                    .iter()
                    .map(|n| json!([
                        hex_out(n.function.as_bytes()),
                        hex_out(n.message.as_bytes()),
                        hex_out(n.version.as_bytes())
                    ]))
                    .collect::<Vec<_>>(),
            })
        }
        "_WP_Editors::_parse_init" => {
            let init = match bo_in(&input["init"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            hex_out(&parse_init(&init))
        }
        "_WP_Editors::default_settings" => {
            let loc = locale(input);
            let mce = get_mce_locale(&mut state, &loc);
            bo_out(&Value::Array(default_settings(
                "49110-20250317",
                &mce,
                &loc.replace('_', "-"),
                "7.1.4",
                false,
                includes_url,
            )))
        }
        "_WP_Editors::get_mce_locale" => {
            hex_out(get_mce_locale(&mut state, &locale(input)).as_bytes())
        }
        "_WP_Editors::get_baseurl" => {
            hex_out(get_baseurl(&mut state, || includes_url("js/tinymce")).as_bytes())
        }
        other => return Err(format!("unknown editor vector {other}").into()),
    })
}
