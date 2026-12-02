//! Development-only JSON transport for `theme_patterns.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::theme_patterns::{
    PatternEnv, PatternTheme, cache_add, cache_get, delete_pattern_cache, get_block_patterns,
    get_pattern_cache,
};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_blocks::registries::DoingItWrong;
use wprs_cache::ObjectCache;
use wprs_hooks::{Callback, HookContext};
use wprs_php::{PhpArray, Value};

fn hex_out(bytes: &[u8]) -> Json {
    bo_out(&Value::String(bytes.to_vec()))
}

#[derive(Default)]
struct Env {
    stored: Option<Value>,
    sets: Vec<(Value, i64)>,
}

impl PatternEnv for Env {
    fn get_site_transient(&mut self, _key: &str) -> Option<Value> {
        self.stored.clone()
    }
    fn set_site_transient(&mut self, _key: &str, value: &Value, expiration: i64) {
        self.sets.push((value.clone(), expiration));
        self.stored = Some(value.clone());
    }
    fn delete_site_transient(&mut self, _key: &str) {
        self.stored = None;
    }
}

fn evaluate_case(function: &str, input: &Json, n: usize) -> Json {
    let root =
        std::env::temp_dir().join(format!("wprs-theme-patterns-rust-{}", std::process::id()));
    let root_str = root.to_string_lossy().into_owned();
    let dir = root.join(format!("wprs-pat-{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let style =
        (!input["style_css"].is_null()).then(|| bo_in(&input["style_css"]).to_string_bytes());
    if let Some(style) = &style {
        let _ = std::fs::write(dir.join("style.css"), style);
    }
    for file in input["files"].as_array().cloned().unwrap_or_default() {
        let rel = String::from_utf8_lossy(&bo_in(&file[0]).to_string_bytes()).into_owned();
        let path = dir.join(&rel);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, bo_in(&file[1]).to_string_bytes());
    }
    let mut ctx = CommentVecCtx::default();
    // Version header of style.css: `false` without a stylesheet, '' without the header.
    let version = match &style {
        None => Value::Bool(false),
        Some(bytes) => {
            let text = String::from_utf8_lossy(bytes);
            let value = text
                .lines()
                .find_map(|l| {
                    l.trim()
                        .strip_prefix("Version:")
                        .map(|v| v.trim().to_string())
                })
                .unwrap_or_default();
            Value::String(value.into_bytes())
        }
    };
    let theme = PatternTheme {
        stylesheet_directory: dir.to_string_lossy().into_owned(),
        // The theme directory exists, so WP_Theme::exists() holds even without a style.css.
        exists: true,
        version,
        cache_hash: format!("hash{n}"),
        development_mode: input["dev"].as_bool().unwrap_or(false),
    };
    if let Some(ttl) = input["ttl"].as_i64() {
        ctx.hooks().add(
            "wp_theme_files_cache_ttl",
            "ttl",
            10,
            Callback {
                accepted_args: 2,
                function: Arc::new(move |_, _| Value::Int(ttl)),
            },
        );
    }
    let mut env = Env::default();
    let mut notices: Vec<DoingItWrong> = Vec::new();
    let mut results = Vec::new();
    if function == "WP_Theme::get_block_patterns" {
        for op in input["ops"].as_array().cloned().unwrap_or_default() {
            match op.as_str().unwrap_or_default() {
                "get" => results.push(bo_out(&Value::Array(get_block_patterns(
                    &mut ctx,
                    &theme,
                    &mut env,
                    &mut notices,
                )))),
                "delete" => {
                    delete_pattern_cache(&theme, &mut env);
                    results.push(Json::Null);
                }
                "read" => results.push(match get_pattern_cache(&theme, &mut env) {
                    Some(p) => bo_out(&Value::Array(p)),
                    None => Json::Bool(false),
                }),
                _ => {}
            }
        }
    } else {
        let mut cache = ObjectCache::default();
        for op in input["ops"].as_array().cloned().unwrap_or_default() {
            let name = String::from_utf8_lossy(&bo_in(&op["key"]).to_string_bytes()).into_owned();
            if op["op"].as_str() == Some("add") {
                results.push(json!(cache_add(
                    &mut cache,
                    &theme,
                    &name,
                    bo_in(&op["data"])
                )));
            } else {
                results.push(bo_out(&cache_get(&mut cache, &theme, &name)));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    let scrub = |s: &str| {
        s.replace(&root_str, "__TMP__")
            .replace(&format!("wprs-pat-{n}"), "wprs-pat")
    };
    json!({
        "results": results,
        "sets": env.sets.iter().map(|(v, ttl)| json!([bo_out(v), ttl])).collect::<Vec<_>>(),
        "notices": notices
            .iter()
            .map(|n| json!([
                hex_out(n.function.as_bytes()),
                hex_out(scrub(&n.message).as_bytes()),
                hex_out(n.version.as_bytes())
            ]))
            .collect::<Vec<_>>(),
    })
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    // The case number only keeps theme directories apart; the vector runner replays in order.
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let _ = PhpArray::new();
    Ok(evaluate_case(function, input, n))
}
