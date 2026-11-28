//! `theme-api:vars` ops: vars.php globals, wp_is_mobile(),
//! user_can_richedit(), wp_default_editor(), wp_meta(),
//! _wp_customize_loader_settings() and _add_default_theme_supports(), for
//! comparison with PHP. Test tooling only.
use crate::Ctx;
use crate::vars::{self, AdminArea, Server};
use serde_json::{Value as Json, json};
use wprs_php::Value;

fn bytes(json: &Json) -> Option<Vec<u8>> {
    json.as_str().map(|s| s.as_bytes().to_vec())
}

pub(crate) fn run(ctx: &mut Ctx, op: &Json) -> Json {
    match run_inner(ctx, op) {
        Ok(v) => v,
        Err(e) => json!({"error": e}),
    }
}

fn run_inner(ctx: &mut Ctx, op: &Json) -> Result<Json, String> {
    let server = Server {
        php_self: bytes(&op["php_self"]),
        user_agent: bytes(&op["ua"]),
        server_software: bytes(&op["software"]),
        sec_ch_ua_mobile: bytes(&op["mobile_hint"]),
    };
    let area = match op["area"].as_str() {
        Some("site") => AdminArea::Site,
        Some("network") => AdminArea::Network,
        Some("user") => AdminArea::User,
        _ => AdminArea::None,
    };
    let user = op["user"].as_u64().unwrap_or(0);
    let cookies: Vec<(Vec<u8>, Vec<u8>)> = op["cookies"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| {
                    (
                        k.as_bytes().to_vec(),
                        v.as_str().unwrap_or("").as_bytes().to_vec(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let g = vars::detect(ctx, &server, area)?;
    let plain = crate::theme_api_check::json_of_value;
    let globals = json!({
        "pagenow": String::from_utf8_lossy(&g.pagenow),
        "is_lynx": g.is_lynx, "is_gecko": g.is_gecko, "is_winIE": g.is_win_ie, "is_macIE": g.is_mac_ie,
        "is_opera": g.is_opera, "is_NS4": g.is_ns4, "is_safari": g.is_safari, "is_chrome": plain(&g.is_chrome),
        "is_iphone": g.is_iphone, "is_IE": g.is_ie, "is_edge": g.is_edge, "is_apache": g.is_apache,
        "is_IIS": g.is_iis, "is_iis7": g.is_iis7, "is_nginx": g.is_nginx, "is_caddy": g.is_caddy,
    });
    let mobile = vars::wp_is_mobile(ctx, &server);
    let rich = vars::user_can_richedit(ctx, &server, &g, user)?;
    let editor = vars::wp_default_editor(ctx, &server, &g, user, &cookies)?;
    vars::wp_meta(ctx);
    let mut scripts = wprs_scripts::deps::WpDeps::new(wprs_scripts::deps::DepsKind::Scripts);
    scripts.add(
        "customize-loader",
        Value::String(b"/wp-includes/js/customize-loader.js".to_vec()),
        Value::Null,
        Value::Bool(false),
        Value::Null,
    );
    if let Some(data) = bytes(&op["loader_data"]) {
        scripts.add_data(
            "customize-loader",
            &Value::String(b"data".to_vec()),
            Value::String(data),
        );
    }
    vars::wp_customize_loader_settings(ctx, &server, &mut scripts)?;
    let loader = scripts.get_data("customize-loader", "data");
    Ok(json!([
        globals,
        mobile,
        plain(&rich),
        plain(&editor),
        "",
        plain(&loader)
    ]))
}

/// The `default_supports` op.
pub(crate) fn default_supports(ctx: &mut Ctx) -> Json {
    for feature in [
        "post-thumbnails",
        "responsive-embeds",
        "editor-styles",
        "html5",
        "automatic-feed-links",
    ] {
        if let Err(e) = wprs_theme::classic::supports::remove_theme_support(ctx, feature) {
            return json!({"error": format!("{e:?}")});
        }
    }
    if let Err(e) = vars::add_default_theme_supports(ctx) {
        return json!({"error": e});
    }
    let mut out = serde_json::Map::new();
    for feature in [
        "post-thumbnails",
        "responsive-embeds",
        "editor-styles",
        "html5",
        "automatic-feed-links",
    ] {
        let v = wprs_theme::classic::supports::get_theme_support(ctx, feature, &[]);
        out.insert(feature.into(), crate::theme_api_check::json_of_value(&v));
    }
    for hook in [
        "should_load_separate_core_block_assets",
        "should_load_block_assets_on_demand",
    ] {
        let v = wprs_hooks::HookContext::hooks(ctx).has(hook, Some("__return_true"), None);
        out.insert(hook.into(), crate::theme_api_check::json_of_value(&v));
    }
    Json::Object(out)
}

/// The `theme_files` op: WP_Theme::get_post_templates() and
/// get_page_templates().
pub(crate) fn theme_files(ctx: &mut Ctx, op: &Json) -> Json {
    match theme_files_inner(ctx, op) {
        Ok(v) => v,
        Err(e) => json!({"error": e}),
    }
}

fn theme_files_inner(ctx: &mut Ctx, op: &Json) -> Result<Json, String> {
    let stylesheet = op["stylesheet"].as_str().unwrap_or("").as_bytes().to_vec();
    let theme = crate::wp_theme::wp_get_theme(ctx, &stylesheet)?;
    let mut post = serde_json::Map::new();
    for (kind, list) in crate::wp_theme_files::get_post_templates(ctx, &theme)? {
        let mut m = serde_json::Map::new();
        for (k, v) in list {
            m.insert(k, crate::theme_api_check::json_of_value(&v));
        }
        post.insert(kind, Json::Object(m));
    }
    let post_type = op["post_type"].as_str().unwrap_or("page");
    let page = crate::wp_theme_files::get_page_templates(ctx, &theme, post_type)?;
    let post = if post.is_empty() {
        json!([])
    } else {
        Json::Object(post)
    };
    Ok(json!([
        post,
        crate::theme_api_check::json_of_value(&wprs_php::Value::Array(page))
    ]))
}

/// The `loader` op: script-loader.php functions on fresh WP_Scripts and
/// WP_Styles registries.
pub(crate) fn loader(ctx: &mut Ctx, op: &Json) -> Json {
    match loader_inner(ctx, op) {
        Ok(v) => v,
        Err(e) => json!({"error": e}),
    }
}

fn loader_inner(ctx: &mut Ctx, op: &Json) -> Result<Json, String> {
    use wprs_scripts::deps::{DepsKind, WpDeps};
    let s = |v: &str| Value::String(v.as_bytes().to_vec());
    let mut scripts = WpDeps::new(DepsKind::Scripts);
    let mut styles = WpDeps::new(DepsKind::Styles);
    for (d, dirs) in [
        (&mut scripts, json!(["/wp-admin/js/", "/wp-includes/js/"])),
        (&mut styles, json!(["/wp-admin/", "/wp-includes/css/"])),
    ] {
        d.base_url = s("http://base.test");
        d.content_url = s("http://base.test/wp-content");
        d.default_version = s("7.1.4");
        d.default_dirs = Value::from_json(dirs);
    }
    for reg in op["register"].as_array().map_or(&[][..], Vec::as_slice) {
        let d = if reg[0].as_str() == Some("script") {
            &mut scripts
        } else {
            &mut styles
        };
        let handle = reg[1].as_str().unwrap_or("").to_string();
        d.add(
            &handle,
            Value::from_json(reg[2].clone()),
            Value::from_json(reg[3].clone()),
            Value::from_json(reg[4].clone()),
            Value::Null,
        );
        if reg[5].as_bool().unwrap_or(false) {
            d.enqueue(&[handle]);
        }
    }
    let mut rows = Vec::new();
    for step in op["steps"].as_array().map_or(&[][..], Vec::as_slice) {
        let mut value = Json::Null;
        let mut echo: Vec<u8> = Vec::new();
        match step[0].as_str().unwrap_or("") {
            "datepicker" => {
                crate::script_loader::wp_localize_jquery_ui_datepicker(ctx, &mut scripts)?
            }
            "jit" => crate::script_loader::wp_just_in_time_script_localization(ctx, &mut scripts),
            "classic" => crate::script_loader::wp_enqueue_classic_theme_styles(ctx, &mut styles)?,
            "format" => crate::script_loader::wp_enqueue_editor_format_library_assets(
                &mut scripts,
                &mut styles,
            ),
            "directory" => crate::script_loader::wp_enqueue_editor_block_directory_assets(
                &mut scripts,
                &mut styles,
            ),
            "should" => {
                value = crate::theme_api_check::json_of_value(
                    &crate::script_loader::wp_should_load_block_editor_scripts_and_styles(
                        ctx, None,
                    ),
                )
            }
            "thickbox" => {
                let network = step[1].as_bool().unwrap_or(false);
                crate::script_loader::add_thickbox(ctx, &mut scripts, &mut styles, network);
                let hooks = wprs_hooks::HookContext::hooks(ctx);
                value = crate::theme_api_check::json_of_value(&hooks.has(
                    "admin_head",
                    Some("_thickbox_path_admin_subfolder"),
                    None,
                ));
                hooks.remove("admin_head", "_thickbox_path_admin_subfolder", 10);
            }
            "admin_css" => {
                echo = crate::script_loader::wp_admin_css(
                    ctx,
                    &mut styles,
                    step[1].as_str().unwrap_or(""),
                    step[2].as_bool().unwrap_or(false),
                    step[3].as_bool().unwrap_or(false),
                )?;
            }
            "code_editor" => {
                let saved = ctx.current_user;
                ctx.current_user = step[2].as_u64().unwrap_or(0);
                let args = match Value::from_json(step[1].clone()) {
                    Value::Array(a) => a,
                    _ => wprs_php::PhpArray::new(),
                };
                let r = crate::script_loader::wp_enqueue_code_editor(
                    ctx,
                    &mut scripts,
                    &mut styles,
                    &args,
                );
                ctx.current_user = saved;
                value = crate::theme_api_check::json_of_value(&r?);
            }
            other => return Err(format!("unknown loader step {other}")),
        }
        rows.push(json!([value, String::from_utf8_lossy(&echo)]));
    }
    let dump = |d: &WpDeps| {
        let registered: Vec<Json> = d
            .registered
            .iter()
            .map(|o| {
                json!([
                    o.handle,
                    crate::theme_api_check::json_of_value(&o.src),
                    o.deps,
                    crate::theme_api_check::json_of_value(&o.ver),
                    crate::theme_api_check::json_of_value(&o.args),
                    crate::theme_api_check::json_of_value(&Value::Array(o.extra.clone()))
                ])
            })
            .collect();
        json!([registered, d.queue, d.done])
    };
    Ok(json!({"rows": rows, "state": {"scripts": dump(&scripts), "styles": dump(&styles)}}))
}
