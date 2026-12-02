//! `wprs theme-api-check`: replays theme.php programs (test tooling). Counterpart
//! of `harness/php/theme-api-check.php`.
use crate::Ctx;
use crate::theme_functions as t;
use serde_json::{Value as Json, json};
use wprs_php::Value;
use wprs_theme::ThemeContext;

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

pub(crate) fn json_of_value(value: &Value) -> Json {
    json_of(value)
}

fn json_of(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(n) => json!(n),
        Value::Float(f) => json!(f),
        Value::String(s) => text(s.clone()),
        Value::Array(array) => {
            let is_list = array
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, wprs_php::Key::Int(n) if *n == i as i64));
            if is_list {
                Json::Array(array.iter().map(|(_, v)| json_of(v)).collect())
            } else {
                let mut map = serde_json::Map::new();
                for (k, v) in array.iter() {
                    let key = match k {
                        wprs_php::Key::Int(n) => n.to_string(),
                        wprs_php::Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    };
                    map.insert(key, json_of(v));
                }
                Json::Object(map)
            }
        }
        _ => Json::Null,
    }
}

fn supports_op(ctx: &mut Ctx, op: &Json) -> Json {
    use wprs_theme::classic::supports as s;
    let feature = op["feature"].as_str().unwrap_or("").to_string();
    let args: Vec<Value> = op["args"]
        .as_array()
        .map(|a| a.iter().cloned().map(Value::from_json).collect())
        .unwrap_or_default();
    match op["op"].as_str() {
        // void is null; only an explicit false is compared.
        Some("add") => match s::add_theme_support(ctx, &feature, args) {
            Ok(false) => json!(false),
            Ok(true) => Json::Null,
            Err(e) => json!({"error": e.to_string()}),
        },
        Some("remove") => match s::remove_theme_support(ctx, &feature) {
            Ok(b) => json!(b),
            Err(e) => json!({"error": e.to_string()}),
        },
        Some("current") => match s::current_theme_supports(ctx, &feature, &args) {
            Ok(b) => json!(b),
            Err(e) => json!({"error": e.to_string()}),
        },
        Some("get") => json_of(&s::get_theme_support(ctx, &feature, &args)),
        Some("dump") => {
            let mut map = serde_json::Map::new();
            for (name, value) in ctx.theme_state().classic.supports.clone() {
                map.insert(name, json_of(&value));
            }
            if map.is_empty() {
                json!([])
            } else {
                Json::Object(map)
            }
        }
        other => json!({"error": format!("unknown op {other:?}")}),
    }
}

fn features_op(ctx: &mut Ctx, op: &Json) -> Json {
    use wprs_theme::theme_features as f;
    let feature = op["feature"].as_str().unwrap_or("").to_string();
    match op["op"].as_str() {
        Some("initial") => match f::create_initial_theme_features(ctx) {
            Ok(()) => Json::Null,
            Err(e) => json!({"error": e.to_string()}),
        },
        Some("register") => {
            match f::register_theme_feature(ctx, &feature, &Value::from_json(op["args"].clone())) {
                Ok(f::Registered::Ok) => json!(true),
                Ok(f::Registered::Error { code, message }) => json!(["error", code, message]),
                Err(e) => json!({"error": e.to_string()}),
            }
        }
        Some("get") => {
            f::get_registered_theme_feature(ctx, &feature).map_or(Json::Null, |v| json_of(&v))
        }
        Some("all") => {
            let all = f::get_registered_theme_features(ctx);
            if all.is_empty() {
                json!([])
            } else {
                json_of(&Value::Array(all))
            }
        }
        other => json!({"error": format!("unknown op {other:?}")}),
    }
}

fn header_op(ctx: &mut Ctx, op: &Json) -> Json {
    use crate::custom_header as h;
    use crate::theme_functions as t;
    let attr = || match Value::from_json(op["attr"].clone()) {
        Value::Array(a) => a,
        _ => wprs_php::PhpArray::new(),
    };
    let echoed = |r: Result<Vec<u8>, String>| match r {
        Ok(v) => text(v),
        Err(e) => json!({"error": e}),
    };
    let optional = |r: Result<Option<Vec<u8>>, String>| match r {
        Ok(Some(v)) => text(v),
        Ok(None) => json!(false),
        Err(e) => json!({"error": e}),
    };
    let flag = |r: Result<bool, String>| match r {
        Ok(v) => json!(v),
        Err(e) => json!({"error": e}),
    };
    let value = |r: Result<Value, String>| match r {
        Ok(v) => json_of(&v),
        Err(e) => json!({"error": e}),
    };
    match op["op"].as_str() {
        Some("register_default_headers") => {
            h::register_default_headers(ctx, &Value::from_json(op["headers"].clone()));
            Json::Null
        }
        Some("unregister_default_headers") => {
            match h::unregister_default_headers(ctx, &Value::from_json(op["header"].clone())) {
                Some(b) => json!(b),
                None => Json::Null,
            }
        }
        Some("get_custom_header") => match h::get_custom_header(ctx) {
            Ok(header) => json_of(&Value::Array(header)),
            Err(e) => json!({"error": e}),
        },
        Some("has_custom_header") => flag(h::has_custom_header(ctx)),
        Some("has_header_video") => flag(h::has_header_video(ctx)),
        Some("get_header_video_url") => optional(h::get_header_video_url(ctx)),
        Some("the_header_video_url") => echoed(h::the_header_video_url(ctx)),
        Some("is_header_video_active") => value(h::is_header_video_active(ctx)),
        Some("get_header_video_settings") => value(h::get_header_video_settings(ctx)),
        Some("get_header_image_tag" | "the_header_image_tag") => {
            echoed(h::get_header_image_tag(ctx, &attr()))
        }
        Some("get_custom_header_markup") => echoed(h::get_custom_header_markup(ctx)),
        Some("get_uploaded_header_images") => value(h::get_uploaded_header_images(ctx)),
        Some("get_header_image") => optional(t::get_header_image(ctx)),
        Some("add_editor_style") => {
            let sheets: Vec<Vec<u8>> = match &op["sheet"] {
                Json::Array(list) => list
                    .iter()
                    .filter_map(|s| s.as_str())
                    .map(|s| s.as_bytes().to_vec())
                    .collect(),
                other => vec![other.as_str().unwrap_or("").as_bytes().to_vec()],
            };
            match t::add_editor_style(ctx, &sheets) {
                Ok(()) => Json::Null,
                Err(e) => json!({"error": e}),
            }
        }
        Some("remove_editor_styles") => flag(t::remove_editor_styles(ctx)),
        Some("get_editor_stylesheets") => value(t::get_editor_stylesheets(ctx)),
        Some("the_custom_header_markup") => echoed(t::the_custom_header_markup(ctx)),
        Some("require_if_theme_supports") => {
            flag(t::require_if_theme_supports(ctx, "x-never-supported"))
        }
        Some("get_theme_starter_content") => {
            value(crate::starter_content::get_theme_starter_content(ctx))
        }
        Some("wp_get_custom_css" | "wp_get_custom_css_post" | "wp_custom_css_cb") => {
            let requested = op["stylesheet"].as_str().unwrap_or("").to_string();
            let active = match t::get_stylesheet(ctx) {
                Ok(s) => String::from_utf8_lossy(&s).into_owned(),
                Err(e) => return json!({"error": e}),
            };
            let stylesheet = if requested.is_empty() {
                active.clone()
            } else {
                requested
            };
            let current = stylesheet == active;
            let theme_error = |e: wprs_theme::ThemeError| json!({"error": e.to_string()});
            match op["op"].as_str() {
                Some("wp_get_custom_css") => {
                    match wprs_theme::classic::head::wp_get_custom_css(ctx, &stylesheet, current) {
                        Ok(css) => text(css),
                        Err(e) => theme_error(e),
                    }
                }
                Some("wp_get_custom_css_post") => {
                    match wprs_theme::classic::head::wp_get_custom_css_post(
                        ctx,
                        &stylesheet,
                        current,
                    ) {
                        Ok(Some(post)) => json!([
                            wprs_query::wp_query::post_id(&post),
                            String::from_utf8_lossy(&wprs_feeds::content::field(
                                &post,
                                "post_status"
                            ))
                        ]),
                        Ok(None) => Json::Null,
                        Err(e) => theme_error(e),
                    }
                }
                // wp_custom_css_cb() always reads the active stylesheet.
                _ => match wprs_theme::classic::head::wp_custom_css_cb_markup(ctx, &active) {
                    Ok(markup) => text(markup.unwrap_or_default()),
                    Err(e) => theme_error(e),
                },
            }
        }
        Some("_custom_background_cb") => echoed(t::custom_background_cb(ctx)),
        Some("_custom_logo_header_styles") => echoed(t::custom_logo_header_styles(ctx)),
        _ => mods_op(ctx, op),
    }
}

fn mods_op(ctx: &mut Ctx, op: &Json) -> Json {
    use crate::theme_functions as t;
    let name = op["name"].as_str().unwrap_or("").to_string();
    let value = |r: Result<Value, String>| match r {
        Ok(v) => json_of(&v),
        Err(e) => json!({"error": e}),
    };
    let echoed = |r: Result<Vec<u8>, String>| match r {
        Ok(v) => text(v),
        Err(e) => json!({"error": e}),
    };
    let flag = |r: Result<bool, String>| match r {
        Ok(v) => json!(v),
        Err(e) => json!({"error": e}),
    };
    let unit = |r: Result<(), String>| match r {
        Ok(()) => Json::Null,
        Err(e) => json!({"error": e}),
    };
    match op["op"].as_str() {
        Some("add_support") => {
            let args: Vec<Value> = op["args"]
                .as_array()
                .map(|a| a.iter().cloned().map(Value::from_json).collect())
                .unwrap_or_default();
            let feature = op["feature"].as_str().unwrap_or("");
            match wprs_theme::classic::supports::add_theme_support(ctx, feature, args) {
                Ok(_) => Json::Null,
                Err(e) => json!({"error": e.to_string()}),
            }
        }
        Some("set") => {
            let v = Value::from_json(op["value"].clone());
            // set_theme_mod() returns update_option()'s result.
            match t::set_theme_mod(ctx, &name, v) {
                Ok(changed) => json!(changed),
                Err(e) => json!({"error": e}),
            }
        }
        Some("remove") => unit(t::remove_theme_mod(ctx, &name)),
        Some("remove_all") => unit(t::remove_theme_mods(ctx)),
        Some("get") => value(t::get_theme_mod(
            ctx,
            &name,
            Value::from_json(op["default"].clone()),
        )),
        Some("mods") => match t::get_theme_mods(ctx) {
            Ok(m) if m.is_empty() => json!([]),
            Ok(m) => json_of(&Value::Array(m)),
            Err(e) => json!({"error": e}),
        },
        Some("get_header_textcolor") => value(t::get_header_textcolor(ctx)),
        Some("display_header_text") => flag(t::display_header_text(ctx)),
        Some("has_header_image") => flag(t::has_header_image(ctx)),
        Some("get_header_image") => match t::get_header_image(ctx) {
            Ok(Some(url)) => text(url),
            Ok(None) => json!(false),
            Err(e) => json!({"error": e}),
        },
        Some("is_random_header_image") => flag(t::is_random_header_image(
            ctx,
            op["type"].as_str().unwrap_or("any"),
        )),
        Some("get_background_image") => value(t::get_background_image(ctx)),
        Some("get_background_color") => value(t::get_background_color(ctx)),
        Some("get_random_header_image") => echoed(t::get_random_header_image(ctx)),
        Some("header_textcolor") => {
            echoed(t::get_header_textcolor(ctx).and_then(|v| t::echo_value(&v)))
        }
        Some("header_image") => echoed(t::header_image(ctx)),
        Some("background_image") => {
            echoed(t::get_background_image(ctx).and_then(|v| t::echo_value(&v)))
        }
        Some("background_color") => {
            echoed(t::get_background_color(ctx).and_then(|v| t::echo_value(&v)))
        }
        other => json!({"error": format!("unknown op {other:?}")}),
    }
}

fn theme_op(ctx: &mut Ctx, theme: &mut crate::wp_theme::WpTheme, op: &Json) -> Json {
    use crate::wp_theme::WpTheme;
    let str_of = |key: &str| op[key].as_str().unwrap_or("").to_string();
    let value = |r: Result<Value, String>| match r {
        Ok(v) => json_of(&v),
        Err(e) => json!({"error": e}),
    };
    let bytes = |b: Vec<u8>| text(b);
    match op["op"].as_str() {
        Some("errors") => theme
            .errors()
            .map_or(json!(false), |e| json!(["error", e.code, e.message])),
        Some("exists") => json!(theme.exists()),
        Some("parent") => json!(theme.parent().is_some()),
        Some("get_stylesheet") => bytes(theme.get_stylesheet().to_vec()),
        Some("get_template") => bytes(theme.get_template().to_vec()),
        Some("get_theme_root") => bytes(theme.get_theme_root().to_vec()),
        Some("get_theme_root_uri") => finish(theme.get_theme_root_uri(ctx)),
        Some("get_stylesheet_directory") => bytes(theme.get_stylesheet_directory()),
        Some("get_template_directory") => bytes(theme.get_template_directory()),
        Some("get_stylesheet_directory_uri") => finish(theme.get_stylesheet_directory_uri(ctx)),
        Some("get_template_directory_uri") => finish(theme.get_template_directory_uri(ctx)),
        Some("is_block_theme") => json!(theme.is_block_theme()),
        Some("get_block_template_folders") => {
            let mut map = serde_json::Map::new();
            for (k, v) in theme.get_block_template_folders() {
                map.insert(k.to_string(), json!(v));
            }
            Json::Object(map)
        }
        Some("is_allowed") => json!(theme.is_allowed()),
        Some("cache_delete") => match theme.cache_delete(ctx) {
            Ok(()) => Json::Null,
            Err(e) => json!({"error": e}),
        },
        Some("offset_set" | "offset_unset") => {
            theme.offset_set();
            theme.offset_unset();
            Json::Null
        }
        Some("network_disable_theme") => {
            WpTheme::network_enable_theme();
            Json::Null
        }
        Some("load_textdomain") => json!(theme.load_textdomain()),
        Some("network_enable_theme") => {
            WpTheme::network_enable_theme();
            Json::Null
        }
        Some("get_allowed_on_network") => match WpTheme::get_allowed_on_network(ctx) {
            Ok(a) => json_of(&Value::Array(a)),
            Err(e) => json!({"error": e}),
        },
        Some("get_allowed_on_site") => match WpTheme::get_allowed_on_site(ctx) {
            Ok(a) => json_of(&Value::Array(a)),
            Err(e) => json!({"error": e}),
        },
        Some("get_allowed") => match WpTheme::get_allowed(ctx) {
            Ok(a) => json_of(&Value::Array(a)),
            Err(e) => json!({"error": e}),
        },
        Some("to_string") => finish(theme.to_string(ctx)),
        Some("core_default_theme") => match WpTheme::get_core_default_theme(ctx) {
            Ok(Some(t)) => json!(["theme", String::from_utf8_lossy(t.get_stylesheet())]),
            Ok(None) => json!(false),
            Err(e) => json!({"error": e}),
        },
        Some("get") => value(theme.get(ctx, &str_of("header"))),
        Some("display") => value(theme.display(
            ctx,
            &str_of("header"),
            op["markup"].as_bool().unwrap_or(true),
        )),
        Some("offset_get") => value(theme.offset_get(ctx, &str_of("key"))),
        Some("offset_exists") => json!(WpTheme::offset_exists(&str_of("key"))),
        Some("magic_get") => value(theme.magic_get(ctx, &str_of("key"))),
        Some("isset") => json!(WpTheme::isset(&str_of("key"))),
        Some("get_screenshot") => {
            match theme.get_screenshot(ctx, op["uri"].as_str() == Some("relative")) {
                Ok(Some(s)) => text(s),
                Ok(None) => json!(false),
                Err(e) => json!({"error": e}),
            }
        }
        Some("get_file_path") => finish(theme.get_file_path(ctx, str_of("file").as_bytes())),
        other => json!({"error": format!("unknown op {other:?}")}),
    }
}

fn active_op(ctx: &mut Ctx, op: &Json) -> Json {
    use crate::wp_theme as w;
    let slugs = |themes: Result<Vec<w::WpTheme>, String>| match themes {
        Ok(themes) => json!(
            themes
                .iter()
                .map(|t| t.stylesheet_name())
                .collect::<Vec<_>>()
        ),
        Err(e) => json!({"error": e}),
    };
    let errors = match &op["errors"] {
        Json::Bool(b) => Some(*b),
        _ => None,
    };
    match op["op"].as_str() {
        Some("validate_current_theme") => {
            // An invalid theme makes PHP switch themes: only the valid ones run.
            if crate::theme_functions::get_template(ctx)
                .is_ok_and(|t| w::wp_get_theme(ctx, &t).is_ok_and(|theme| !theme.exists()))
            {
                return json!("__skip__");
            }
            match crate::theme_functions::validate_current_theme(ctx) {
                Ok(b) => json!(b),
                Err(e) => json!({"error": e}),
            }
        }
        Some("wp_is_block_theme") => match w::wp_is_block_theme(ctx) {
            Ok(b) => json!(b),
            Err(e) => json!({"error": e}),
        },
        Some("validate_theme_requirements") => {
            let slug = op["slug"].as_str().unwrap_or("");
            match w::validate_theme_requirements(ctx, slug.as_bytes()) {
                Ok(None) => json!(true),
                Ok(Some(e)) => json!(["error", e.code, e.message]),
                Err(e) => json!({"error": e}),
            }
        }
        Some("wp_get_themes") => slugs(w::wp_get_themes(ctx, errors)),
        Some("wp_get_themes_sorted") => slugs(w::wp_get_themes(ctx, errors).map(|mut themes| {
            w::sort_by_name(&mut themes);
            themes
        })),
        Some("register_theme_directory") => {
            match w::register_theme_directory(op["dir"].as_str().unwrap_or("").as_bytes()) {
                Ok(b) => json!(b),
                Err(e) => json!({"error": e}),
            }
        }
        Some("wp_theme_get_element_class_name") => {
            json!(wprs_theme::stylesheet::get_element_class_name(
                op["element"].as_str().unwrap_or("")
            ))
        }
        Some("wp_clean_themes_cache") => {
            let _ = wprs_options::site_transients::set(
                ctx,
                "update_themes",
                Value::String(b"x".to_vec()),
                &Value::Int(100),
            );
            match crate::theme_functions::wp_clean_themes_cache(
                ctx,
                op["clear"].as_bool().unwrap_or(true),
            ) {
                Ok(()) => json_of(
                    &wprs_options::site_transients::get(ctx, "update_themes")
                        .unwrap_or(Value::Null),
                ),
                Err(e) => json!({"error": e}),
            }
        }
        other => json!({"error": format!("unknown op {other:?}")}),
    }
}

fn general_op(ctx: &mut Ctx, op: &Json) -> Json {
    use crate::general_template as g;
    let value = |key: &str| Value::from_json(op[key].clone());
    match op["op"].as_str() {
        Some("helper") => {
            let kind = match op["fn"].as_str() {
                Some("checked") => "checked",
                Some("selected") => "selected",
                Some("disabled") => "disabled",
                Some("wp_readonly") => "readonly",
                _ => op["type"].as_str().unwrap_or("checked"),
            };
            match g::checked_selected_helper(&value("helper"), &value("current"), kind) {
                Ok(result) => {
                    let echoed = if op["display"].as_bool().unwrap_or(false) {
                        result.clone()
                    } else {
                        String::new()
                    };
                    json!([result, echoed])
                }
                Err(e) => json!({"error": e}),
            }
        }
        Some("deps") => crate::deps_check::run(ctx, op),
        Some("modules") => crate::deps_check::run_modules(ctx, op),
        Some("cron") => crate::cron_check::run(ctx, op),
        Some("wpdb") => crate::wpdb_check::run(ctx, op),
        Some("cattpl") => crate::category_template_check::run(ctx, op),
        Some("vars") => crate::vars_check::run(ctx, op),
        Some("loader") => crate::vars_check::loader(ctx, op),
        Some("theme_files") => crate::vars_check::theme_files(ctx, op),
        Some("default_supports") => crate::vars_check::default_supports(ctx),
        Some("jit") => {
            let result = wprs_theme::classic::head::custom_header_background_just_in_time(ctx);
            if let Err(e) = result {
                return json!({"error": e.to_string()});
            }
            use wprs_theme::classic::supports as s;
            let header = s::get_theme_support(ctx, "custom-header", &[]);
            let background = s::get_theme_support(ctx, "custom-background", &[]);
            use wprs_hooks::HookContext;
            let hooked = ctx
                .hooks()
                .has("wp_head", Some("_custom_background_cb"), None);
            ctx.hooks().remove("wp_head", "_custom_background_cb", 10);
            json!([json_of(&header), json_of(&background), json_of(&hooked)])
        }
        Some("code_editor") => {
            let args = match value("args") {
                Value::Array(a) => a,
                _ => wprs_php::PhpArray::new(),
            };
            match crate::code_editor::wp_get_code_editor_settings(ctx, &args) {
                Ok(settings) => json_of(&settings),
                Err(e) => json!({"error": e}),
            }
        }
        Some("script_tag") => {
            let attrs: Vec<(String, Value)> = match &op["attrs"] {
                Json::Object(map) => map
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::from_json(v.clone())))
                    .collect(),
                _ => Vec::new(),
            };
            let inline = op["fn"].as_str().is_some_and(|f| f.contains("inline"));
            let result = if inline {
                wprs_scripts::wp_get_inline_script_tag(
                    ctx,
                    op["data"].as_str().unwrap_or(""),
                    attrs,
                )
            } else {
                wprs_scripts::wp_get_script_tag(ctx, attrs)
            };
            match result {
                Ok(html) => text(html),
                Err(e) => json!({"error": e.to_string()}),
            }
        }
        Some("polyfill") => {
            let tests: Vec<(String, String)> = match &op["tests"] {
                Json::Object(map) => map
                    .iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                    .collect(),
                _ => Vec::new(),
            };
            match g::wp_get_script_polyfill(ctx, &tests) {
                Ok(out) => text(out),
                Err(e) => json!({"error": e}),
            }
        }
        Some("admin_colors") => match op["step"].as_str() {
            Some("reset") => {
                g::reset_admin_css_colors(ctx);
                Json::Null
            }
            Some("add") => match g::wp_admin_css_color(
                ctx,
                &value("key"),
                value("name"),
                value("url"),
                value("colors"),
                value("icons"),
            ) {
                Ok(()) => Json::Null,
                Err(e) => json!({"error": e}),
            },
            Some("register") => match g::register_admin_color_schemes(ctx) {
                Ok(()) => Json::Null,
                Err(e) => json!({"error": e}),
            },
            _ => json_of(&g::admin_css_colors_value(ctx)),
        },
        Some("style_loader_src") => {
            let src = value("src").to_string_bytes();
            let handle = value("handle").to_string_bytes();
            match g::wp_style_loader_src(ctx, &src, &handle) {
                Ok(result) => json_of(&result),
                Err(e) => json!({"error": e}),
            }
        }
        Some("tooltip") => {
            let args = match value("args") {
                Value::Array(a) => a,
                _ => wprs_php::PhpArray::new(),
            };
            let content = value("content");
            let result = match op["fn"].as_str() {
                Some("wp_get_tooltip") => g::wp_get_tooltip(ctx, &content, args, "tooltip"),
                Some("wp_get_toggletip") => g::wp_get_tooltip(ctx, &content, args, "toggletip"),
                _ => g::wp_get_tooltip_helper(ctx, &content, args),
            };
            match result {
                Ok(html) => text(html),
                Err(e) => json!({"error": e}),
            }
        }
        Some("week_mod") => {
            let num = op["num"].as_f64().unwrap_or(0.0);
            json!(g::calendar_week_mod(num))
        }
        Some("allowed_tags") => json!(g::allowed_tags()),
        Some("strict_referrer") => json!(g::wp_strict_cross_origin_referrer()),
        Some("calendar_cache") => {
            use wprs_options::OptionsContext;
            let key = Value::String(b"get_calendar".to_vec());
            let _ = ctx
                .cache()
                .set(&key, Value::String(b"cached".to_vec()), b"calendar", 0);
            let hit = |ctx: &mut Ctx| match ctx.cache().get(&key, b"calendar", false) {
                Ok(lookup) => lookup.found,
                Err(_) => false,
            };
            let before = hit(ctx);
            match g::delete_get_calendar_cache(ctx) {
                Ok(()) => {
                    let after = hit(ctx);
                    json!([
                        if before {
                            json!("cached")
                        } else {
                            json!(false)
                        },
                        after
                    ])
                }
                Err(e) => json!({"error": e}),
            }
        }
        Some("preload") | Some("hints") => resource_op(ctx, op),
        Some("part") => part_op(ctx, op),
        other => json!({"error": format!("unknown op {other:?}")}),
    }
}

fn resource_op(ctx: &mut Ctx, op: &Json) -> Json {
    use crate::general_template as g;
    use std::sync::Arc;
    use wprs_hooks::{Callback, HookContext};
    let resources = Value::from_json(op["resources"].clone());
    let hints = op["hints"].clone();
    let preload = op["op"].as_str() == Some("preload");
    let function: FilterFn = if preload {
        Arc::new(move |_, _| resources.clone())
    } else {
        Arc::new(move |_, args| {
            let relation = match args.get(1) {
                Some(Value::String(s)) => String::from_utf8_lossy(s).into_owned(),
                _ => String::new(),
            };
            let Value::Array(mut urls) = args.first().cloned().unwrap_or(Value::Null) else {
                return Value::Null;
            };
            if let Some(extra) = hints.get(&relation).and_then(Json::as_array) {
                let start = urls.iter().count() as i64;
                for (next, item) in (start..).zip(extra) {
                    urls.insert(wprs_php::Key::Int(next), Value::from_json(item.clone()));
                }
            }
            Value::Array(urls)
        })
    };
    let (hook, accepted) = if preload {
        ("wp_preload_resources", 1)
    } else {
        ("wp_resource_hints", 2)
    };
    ctx.hooks().add(
        hook,
        "resource-test",
        10,
        Callback {
            accepted_args: accepted,
            function,
        },
    );
    let result = if preload {
        g::wp_preload_resources(ctx)
    } else {
        g::wp_resource_hints(ctx)
    };
    ctx.hooks().remove(hook, "resource-test", 10);
    match result {
        Ok(out) => text(out),
        Err(e) => json!({"error": e}),
    }
}

pub(crate) type FilterFn = std::sync::Arc<dyn Fn(&mut Ctx, &[Value]) -> Value + Send + Sync>;

fn part_op(ctx: &mut Ctx, op: &Json) -> Json {
    use std::sync::{Arc, Mutex};
    use wprs_hooks::{Callback, HookContext};
    let seen: Arc<Mutex<Vec<Json>>> = Arc::new(Mutex::new(Vec::new()));
    let slug = op["slug"].as_str().unwrap_or("").to_string();
    let hooks = [
        "get_header".to_string(),
        "get_footer".to_string(),
        "get_sidebar".to_string(),
        "get_template_part".to_string(),
        format!("get_template_part_{slug}"),
    ];
    for hook in &hooks {
        let seen = Arc::clone(&seen);
        let name = hook.clone();
        let function: FilterFn = Arc::new(move |_, args| {
            seen.lock()
                .expect("lock")
                .push(json!([name, args.iter().map(json_of).collect::<Vec<_>>()]));
            Value::Null
        });
        ctx.hooks().add(
            hook,
            "general-test",
            10,
            Callback {
                accepted_args: 4,
                function,
            },
        );
    }
    let name = op["name"].as_str();
    let args = match Value::from_json(op["args"].clone()) {
        Value::Array(a) => a,
        _ => wprs_php::PhpArray::new(),
    };
    use wprs_theme::classic::tags;
    let result = match op["fn"].as_str() {
        Some("get_header") => tags::get_header(ctx, name, &args),
        Some("get_footer") => tags::get_footer(ctx, name, &args),
        Some("get_sidebar") => tags::get_sidebar(ctx, name, &args),
        _ => tags::get_template_part(ctx, &slug, name, &args),
    };
    for hook in &hooks {
        ctx.hooks().remove(hook, "general-test", 10);
    }
    let seen = seen.lock().expect("lock").clone();
    match result {
        Ok(found) => json!([if found { Json::Null } else { json!(false) }, "", seen]),
        Err(e) => json!({"error": e.to_string()}),
    }
}

/// The theme-mod options the header, custom CSS and mods suites rewrite.
const MODS_OPTIONS: &[&str] = &["theme_mods_twentytwentyfive", "mods_Twenty Twenty-Five"];

/// The stored value of each option, `false` when it is absent.
fn snapshot_options(ctx: &mut Ctx, names: &[&'static str]) -> Vec<(&'static str, Value)> {
    names
        .iter()
        .map(|name| {
            (
                *name,
                wprs_options::get(ctx, name, None).unwrap_or(Value::Bool(false)),
            )
        })
        .collect()
}

/// Puts the options back as `snapshot_options` read them.
fn restore_options(ctx: &mut Ctx, saved: Vec<(&'static str, Value)>) {
    for (name, value) in saved {
        if value == Value::Bool(false) {
            let _ = wprs_options::delete(ctx, name);
        } else {
            let _ = wprs_options::update(ctx, name, value, &Value::Null);
        }
    }
}

/// Run each program of the suite and return one result list per program.
pub fn run(ctx: &mut Ctx, input: &Json) -> Json {
    let programs = input["programs"].as_array().cloned().unwrap_or_default();
    if matches!(
        input["suite"].as_str(),
        Some(
            "general-template:funcs"
                | "general-template:deps"
                | "general-template:modules"
                | "theme-api:cron"
                | "theme-api:wpdb"
                | "theme-api:category-template"
                | "theme-api:vars"
                | "theme-api:theme-files"
                | "general-template:loader"
        )
    ) {
        return Json::Array(
            programs
                .iter()
                .map(|program| {
                    let ops = program["ops"].as_array().cloned().unwrap_or_default();
                    Json::Array(ops.iter().map(|op| general_op(ctx, op)).collect())
                })
                .collect(),
        );
    }
    if input["suite"].as_str() == Some("theme-api:active") {
        let saved: Vec<(&str, Value)> = ["template", "stylesheet"]
            .iter()
            .map(|n| (*n, wprs_options::get(ctx, n, None).unwrap_or(Value::Null)))
            .collect();
        let out = programs
            .iter()
            .map(|program| {
                if let Some(setup) = program["setup"].as_object() {
                    for (name, value) in setup {
                        let value = Value::String(value.as_str().unwrap_or("").as_bytes().to_vec());
                        let _ = wprs_options::update(ctx, name, value, &Value::Null);
                    }
                }
                let ops = program["ops"].as_array().cloned().unwrap_or_default();
                Json::Array(ops.iter().map(|op| active_op(ctx, op)).collect())
            })
            .collect();
        for (name, value) in saved {
            let _ = wprs_options::update(ctx, name, value, &Value::Null);
        }
        return Json::Array(out);
    }
    if input["suite"]
        .as_str()
        .is_some_and(|s| s.starts_with("theme-api:allowed"))
    {
        use crate::wp_theme::WpTheme;
        let names = ["allowedthemes", "allowed_themes"];
        let saved: Vec<(&str, Value)> = names
            .iter()
            .map(|n| {
                (
                    *n,
                    wprs_options::get(ctx, n, None).unwrap_or(Value::Bool(false)),
                )
            })
            .collect();
        let out = programs
            .iter()
            .map(|program| {
                for name in names {
                    match program["setup"].get(name) {
                        Some(value) => {
                            let _ = wprs_options::update(
                                ctx,
                                name,
                                Value::from_json(value.clone()),
                                &Value::Null,
                            );
                        }
                        None => {
                            let _ = wprs_options::delete(ctx, name);
                        }
                    }
                }
                let ops = program["ops"].as_array().cloned().unwrap_or_default();
                Json::Array(
                    ops.iter()
                        .map(|op| {
                            let result = match op["op"].as_str() {
                                Some("get_allowed_on_network") => {
                                    WpTheme::get_allowed_on_network(ctx)
                                }
                                Some("get_allowed_on_site") => WpTheme::get_allowed_on_site(ctx),
                                _ => WpTheme::get_allowed(ctx),
                            };
                            match result {
                                Ok(a) => json_of(&Value::Array(a)),
                                Err(e) => json!({"error": e}),
                            }
                        })
                        .collect(),
                )
            })
            .collect();
        for (name, value) in saved {
            if value == Value::Bool(false) {
                let _ = wprs_options::delete(ctx, name);
            } else {
                let _ = wprs_options::update(ctx, name, value, &Value::Null);
            }
        }
        return Json::Array(out);
    }
    if input["suite"].as_str() == Some("theme-api:theme") {
        return Json::Array(
            programs
                .iter()
                .map(|program| {
                    let slug = program["slug"].as_str().unwrap_or("").as_bytes().to_vec();
                    let mut theme = match crate::wp_theme::wp_get_theme(ctx, &slug) {
                        Ok(theme) => theme,
                        Err(e) => return json!([{"error": e}]),
                    };
                    let ops = program["ops"].as_array().cloned().unwrap_or_default();
                    Json::Array(ops.iter().map(|op| theme_op(ctx, &mut theme, op)).collect())
                })
                .collect(),
        );
    }
    if matches!(
        input["suite"].as_str(),
        Some("theme-api:header" | "theme-api:custom-css")
    ) {
        wprs_hooks::do_action(ctx, "wp_loaded", &[]);
        let saved_options = snapshot_options(ctx, MODS_OPTIONS);
        let saved = ctx.theme_state().classic.supports.clone();
        let out = programs
            .iter()
            .map(|program| {
                ctx.theme_state().classic.supports.clear();
                ctx.theme_state().classic.editor_styles.clear();
                crate::custom_header::register_default_headers(ctx, &Value::Null);
                crate::custom_header::reset_default_headers(ctx);
                let _ = wprs_theme::classic::mods::remove_theme_mods(ctx);
                let ops = program["ops"].as_array().cloned().unwrap_or_default();
                Json::Array(ops.iter().map(|op| header_op(ctx, op)).collect())
            })
            .collect();
        ctx.theme_state().classic.supports = saved;
        crate::custom_header::reset_default_headers(ctx);
        restore_options(ctx, saved_options);
        return Json::Array(out);
    }
    if input["suite"].as_str() == Some("theme-api:mods") {
        wprs_hooks::do_action(ctx, "wp_loaded", &[]);
        let saved_options = snapshot_options(ctx, MODS_OPTIONS);
        let saved = ctx.theme_state().classic.supports.clone();
        let out = programs
            .iter()
            .map(|program| {
                ctx.theme_state().classic.supports.clear();
                let _ = wprs_theme::classic::mods::remove_theme_mods(ctx);
                let ops = program["ops"].as_array().cloned().unwrap_or_default();
                Json::Array(ops.iter().map(|op| mods_op(ctx, op)).collect())
            })
            .collect();
        ctx.theme_state().classic.supports = saved;
        restore_options(ctx, saved_options);
        return Json::Array(out);
    }
    if input["suite"].as_str() == Some("theme-api:features") {
        let out = programs
            .iter()
            .map(|program| {
                wprs_theme::theme_features::reset_registered_theme_features(ctx);
                let ops = program["ops"].as_array().cloned().unwrap_or_default();
                Json::Array(ops.iter().map(|op| features_op(ctx, op)).collect())
            })
            .collect();
        wprs_theme::theme_features::reset_registered_theme_features(ctx);
        return Json::Array(out);
    }
    if input["suite"].as_str() == Some("theme-api:supports") {
        // The reference runs after wp_loaded.
        wprs_hooks::do_action(ctx, "wp_loaded", &[]);
        let saved = ctx.theme_state().classic.supports.clone();
        let out = programs
            .iter()
            .map(|program| {
                ctx.theme_state().classic.supports.clear();
                let ops = program["ops"].as_array().cloned().unwrap_or_default();
                Json::Array(ops.iter().map(|op| supports_op(ctx, op)).collect())
            })
            .collect();
        ctx.theme_state().classic.supports = saved;
        return Json::Array(out);
    }
    let names = ["template", "stylesheet", "siteurl", "home"];
    let saved: Vec<(&str, Value)> = names
        .iter()
        .map(|n| (*n, wprs_options::get(ctx, n, None).unwrap_or(Value::Null)))
        .collect();
    let mut out = Vec::new();
    for program in &programs {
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
