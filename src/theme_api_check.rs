//! `wprs theme-api-check`: replays theme.php programs (test tooling). Counterpart
//! of `harness/php/theme-api-check.php`.
use crate::Ctx;
use crate::theme_functions as t;
use serde_json::{Value as Json, json};
use wprs_php::Value;

fn text(bytes: Vec<u8>) -> Json {
    json!(String::from_utf8_lossy(&bytes))
}

fn finish(r: Result<Vec<u8>, String>) -> Json {
    match r {
        Ok(b) => text(b),
        Err(e) => json!({"error": e}),
    }
}

fn call(ctx: &mut Ctx, call: &Json) -> Json {
    let s = |key: &str| call[key].as_str().unwrap_or("").as_bytes().to_vec();
    match call["fn"].as_str() {
        Some("get_stylesheet") => finish(t::get_stylesheet(ctx)),
        Some("get_template") => finish(t::get_template(ctx)),
        Some("get_stylesheet_directory") => finish(t::get_stylesheet_directory(ctx)),
        Some("get_template_directory") => finish(t::get_template_directory(ctx)),
        Some("get_stylesheet_directory_uri") => finish(t::get_stylesheet_directory_uri(ctx)),
        Some("get_template_directory_uri") => finish(t::get_template_directory_uri(ctx)),
        Some("get_stylesheet_uri") => finish(t::get_stylesheet_uri(ctx)),
        Some("get_locale_stylesheet_uri") => finish(t::get_locale_stylesheet_uri(ctx)),
        Some("locale_stylesheet") => finish(t::locale_stylesheet(ctx)),
        Some("get_theme_roots") => finish(t::get_theme_roots(ctx)),
        Some("get_theme_root") => finish(t::get_theme_root(ctx, &s("name"))),
        Some("get_theme_root_uri") => finish(t::get_theme_root_uri(ctx, &s("name"), &s("root"))),
        Some("get_raw_theme_root") => finish(t::get_raw_theme_root(
            ctx,
            &s("name"),
            call["skip"].as_bool().unwrap_or(false),
        )),
        Some("is_child_theme") => match t::is_child_theme(ctx) {
            Ok(b) => json!(b),
            Err(e) => json!({"error": e}),
        },
        other => json!({"error": format!("unknown fn {other:?}")}),
    }
}

/// Run each program: apply its `setup` options, replay the calls, then restore
/// the stored options.
pub fn run(ctx: &mut Ctx, programs: &[Json]) -> Json {
    let names = ["template", "stylesheet", "siteurl", "home"];
    let saved: Vec<(&str, Value)> = names
        .iter()
        .map(|n| (*n, wprs_options::get(ctx, n, None).unwrap_or(Value::Null)))
        .collect();
    let mut out = Vec::new();
    for program in programs {
        if let Some(setup) = program["setup"].as_object() {
            for (name, value) in setup {
                let value = Value::String(value.as_str().unwrap_or("").as_bytes().to_vec());
                let _ = wprs_options::update(ctx, name, value, &Value::Null);
            }
        }
        let calls = program["calls"].as_array().cloned().unwrap_or_default();
        out.push(Json::Array(calls.iter().map(|c| call(ctx, c)).collect()));
    }
    for (name, value) in saved {
        let _ = wprs_options::update(ctx, name, value, &Value::Null);
    }
    Json::Array(out)
}
