//! `wprs query-check --tags`: replay general-template.php template-tag calls
//! against a simulated main query, for comparison with
//! `harness/php/theme-tags-check.php`. Test tooling only.
//!
//! To cover another function, add one arm to `call`.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::path::Path;
use std::sync::Arc;
use wprs_theme::classic::{self, datetime, general};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn text_json(bytes: Vec<u8>) -> Json {
    json!(String::from_utf8_lossy(&bytes))
}

fn value_json(value: wprs_php::Value) -> Json {
    match value {
        wprs_php::Value::Bool(b) => json!(b),
        wprs_php::Value::Int(n) => json!(n),
        wprs_php::Value::Null => Json::Null,
        other => text_json(other.to_string_bytes()),
    }
}

fn post_arg(args: &[Json], index: usize) -> Option<i64> {
    args.get(index).and_then(Json::as_i64)
}

fn optional(value: Option<Vec<u8>>) -> Json {
    value.map_or(Json::Null, text_json)
}

fn arg_str(args: &[Json], index: usize, default: &str) -> String {
    args.get(index)
        .and_then(Json::as_str)
        .unwrap_or(default)
        .to_owned()
}

fn arg_bool(args: &[Json], index: usize, default: bool) -> bool {
    args.get(index).map_or(default, |v| match v {
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Json::String(s) => !s.is_empty() && s != "0",
        Json::Null => false,
        _ => true,
    })
}

/// One tag call: the return value (null for void functions).
fn call(
    ctx: &mut Ctx,
    name: &str,
    args: &[Json],
) -> std::result::Result<Json, wprs_theme::ThemeError> {
    Ok(match name {
        "get_bloginfo" => text_json(general::get_bloginfo_filtered(
            ctx,
            &arg_str(args, 0, ""),
            &arg_str(args, 1, "raw"),
        )?),
        "bloginfo" => {
            general::bloginfo(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "get_language_attributes" => text_json(general::get_language_attributes_doctype(
            ctx,
            &arg_str(args, 0, "html"),
        )?),
        "language_attributes" => {
            general::language_attributes_doctype(ctx, &arg_str(args, 0, "html"))?;
            Json::Null
        }
        "get_search_query" => text_json(general::get_search_query(ctx, arg_bool(args, 0, true))?),
        "the_search_query" => {
            general::the_search_query(ctx)?;
            Json::Null
        }
        "wp_title" => optional(general::wp_title(
            ctx,
            arg_str(args, 0, "&raquo;").as_bytes(),
            arg_bool(args, 1, true),
            arg_str(args, 2, "").as_bytes(),
        )?),
        "post_type_archive_title" => optional(general::post_type_archive_title(ctx)?),
        "get_the_post_type_description" => text_json(general::get_the_post_type_description(ctx)?),
        "get_the_archive_title" => text_json(general::get_the_archive_title(ctx)?),
        "get_the_archive_description" => text_json(general::get_the_archive_description(ctx)?),
        "the_archive_title" => {
            general::the_archive_title(
                ctx,
                arg_str(args, 0, "").as_bytes(),
                arg_str(args, 1, "").as_bytes(),
            )?;
            Json::Null
        }
        "the_archive_description" => {
            general::the_archive_description(
                ctx,
                arg_str(args, 0, "").as_bytes(),
                arg_str(args, 1, "").as_bytes(),
            )?;
            Json::Null
        }
        "single_post_title" => optional(general::single_post_title_with(
            ctx,
            arg_str(args, 0, "").as_bytes(),
            arg_bool(args, 1, true),
        )?),
        "single_term_title" | "single_cat_title" | "single_tag_title" => {
            optional(general::single_term_title_with(
                ctx,
                arg_str(args, 0, "").as_bytes(),
                arg_bool(args, 1, true),
            )?)
        }
        "single_month_title" => match general::single_month_title_with(
            ctx,
            arg_str(args, 0, "").as_bytes(),
            arg_bool(args, 1, true),
        )? {
            None => json!(false),
            Some(None) => Json::Null,
            Some(Some(text)) => text_json(text),
        },
        "get_the_date" | "get_the_time" | "get_the_modified_date" | "get_the_modified_time" => {
            let (format, post) = (arg_str(args, 0, ""), post_arg(args, 1));
            value_json(match name {
                "get_the_date" => datetime::get_the_date(ctx, &format, post)?,
                "get_the_time" => datetime::get_the_time(ctx, &format, post)?,
                "get_the_modified_date" => datetime::get_the_modified_date(ctx, &format, post)?,
                _ => datetime::get_the_modified_time(ctx, &format, post)?,
            })
        }
        "get_post_time" | "get_post_modified_time" => value_json(datetime::get_post_time(
            ctx,
            name == "get_post_modified_time",
            &arg_str(args, 0, "U"),
            arg_bool(args, 1, false),
            post_arg(args, 2),
            arg_bool(args, 3, false),
        )?),
        "get_post_timestamp" => datetime::get_post_timestamp(
            ctx,
            post_arg(args, 0),
            arg_str(args, 1, "date") == "modified",
        )?
        .map_or(json!(false), |t| json!(t)),
        "get_post_datetime" => datetime::get_post_datetime(
            ctx,
            post_arg(args, 0),
            arg_str(args, 1, "date") == "modified",
            arg_str(args, 2, "local") == "gmt",
        )?
        .map_or(json!(false), |d| {
            json!(d.format("%Y-%m-%d %H:%M:%S %:z").to_string())
        }),
        "the_time" => {
            datetime::the_time(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "the_modified_time" => {
            datetime::the_modified_time(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "the_modified_date" => optional(datetime::the_modified_date(
            ctx,
            &arg_str(args, 0, ""),
            arg_str(args, 1, "").as_bytes(),
            arg_str(args, 2, "").as_bytes(),
            arg_bool(args, 3, true),
        )?),
        "the_date_xml" => {
            datetime::the_date_xml(ctx)?;
            Json::Null
        }
        "the_weekday" => {
            datetime::the_weekday(ctx)?;
            Json::Null
        }
        "the_date" => {
            let text = datetime::the_date(
                ctx,
                &arg_str(args, 0, ""),
                arg_str(args, 1, "").as_bytes(),
                arg_str(args, 2, "").as_bytes(),
                arg_bool(args, 3, true),
            )?;
            optional(text)
        }
        "the_weekday_date" => {
            datetime::the_weekday_date(
                ctx,
                arg_str(args, 0, "").as_bytes(),
                arg_str(args, 1, "").as_bytes(),
            )?;
            Json::Null
        }
        "has_custom_logo" => json!(classic::mods::has_custom_logo(ctx)?),
        "get_custom_logo" => text_json(classic::mods::get_custom_logo(ctx)?),
        "the_custom_logo" => {
            classic::mods::the_custom_logo(ctx)?;
            Json::Null
        }
        "set_theme_mod" => json!(classic::mods::set_theme_mod(
            ctx,
            &arg_str(args, 0, ""),
            wprs_php::Value::from_json(args.get(1).cloned().unwrap_or(Json::Null)),
        )?),
        "remove_theme_mod" => {
            classic::mods::remove_theme_mod(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "add_theme_support" => {
            let rest: Vec<wprs_php::Value> = args
                .iter()
                .skip(1)
                .map(|v| wprs_php::Value::from_json(v.clone()))
                .collect();
            // void, or false where PHP refuses.
            if classic::supports::add_theme_support(ctx, &arg_str(args, 0, ""), rest)? {
                Json::Null
            } else {
                json!(false)
            }
        }
        "remove_theme_support" => json!(classic::supports::remove_theme_support(
            ctx,
            &arg_str(args, 0, "")
        )?),
        "force_theme_support" => {
            // $_wp_theme_features[ $feature ] = true, as add_theme_support() would
            // set it before wp_loaded.
            use wprs_theme::ThemeContext;
            let name = arg_str(args, 0, "");
            ctx.theme_state()
                .classic
                .supports
                .push((name, wprs_php::Value::Bool(true)));
            Json::Null
        }
        "_wp_render_title_tag" => {
            classic::head::render_title_tag(ctx)?;
            Json::Null
        }
        "wp_admin_css_uri" => text_json(
            crate::general_template::wp_admin_css_uri(ctx, &arg_str(args, 0, "wp-admin"))
                .map_err(|e| wprs_theme::ThemeError::Unsupported(e.to_string()))?,
        ),
        "wp_heartbeat_settings" => {
            let settings = wprs_php::Value::from_json(args.first().cloned().unwrap_or(Json::Null));
            let out = crate::general_template::wp_heartbeat_settings(ctx, settings)
                .map_err(|e| wprs_theme::ThemeError::Unsupported(e.to_string()))?;
            crate::theme_api_check::json_of_value(&out)
        }
        "wp_registration_url" => text_json(classic::site::wp_registration_url(ctx)?),
        "wp_register" => optional(classic::site::wp_register(
            ctx,
            arg_str(args, 0, "<li>").as_bytes(),
            arg_str(args, 1, "</li>").as_bytes(),
            arg_bool(args, 2, true),
        )?),
        "get_the_generator" => classic::site::get_the_generator(ctx, &arg_str(args, 0, ""))?
            .map_or(Json::Null, text_json),
        "the_generator" => {
            classic::site::the_generator(ctx, &arg_str(args, 0, ""))?;
            Json::Null
        }
        "has_site_icon" => json!(classic::site::has_site_icon(ctx)?),
        "site_icon_url" => {
            classic::site::site_icon_url(ctx, args.first().and_then(Json::as_i64).unwrap_or(512))?;
            Json::Null
        }
        "get_search_form" => {
            let mut array = wprs_php::PhpArray::new();
            if let Some(Json::Object(map)) = args.first() {
                for (key, value) in map {
                    let value = match value {
                        Json::Bool(b) => wprs_php::Value::Bool(*b),
                        Json::String(s) => wprs_php::Value::String(s.as_bytes().to_vec()),
                        _ => continue,
                    };
                    array.insert(wprs_php::Key::from_bytes(key.as_bytes().to_vec()), value);
                }
            }
            optional(general::get_search_form_value(ctx, array)?)
        }
        "get_calendar" => text_json(wprs_theme::calendar::get_calendar_default(ctx)?),
        "wp_get_archives" => {
            let opt = |name: &str| args.first().and_then(|a| a.get(name));
            let kind = opt("type").and_then(Json::as_str).unwrap_or("monthly");
            let format = opt("format").and_then(Json::as_str).unwrap_or("html");
            let count = opt("show_post_count").is_some_and(|v| v.as_i64() == Some(1));
            text_json(wprs_theme::archives::wp_get_archives(
                ctx,
                kind.as_bytes(),
                format,
                count,
            )?)
        }
        other => return Err(wprs_theme::ThemeError::Unsupported(format!("tag {other}"))),
    })
}

fn probe(ctx: &mut Ctx, item: &Json) -> Json {
    let path = item["path"].as_str().unwrap_or("/");
    let query = path.split_once('?').map_or("", |(_, q)| q);
    let get = wprs_php::functions::parse_str(query.as_bytes()).unwrap_or_default();
    let post = wprs_php::PhpArray::new();
    let s_nonempty = get
        .get(&wprs_php::Key::from_bytes(b"s".to_vec()))
        .is_some_and(|v| !matches!(v, wprs_php::Value::String(s) if s.is_empty() || s == b"0"));
    let mut wp = wprs_query::wp::Wp::default();
    let mut main = wprs_query::wp_query::WpQuery::new_main(s_nonempty);
    ctx.request_uri = path.as_bytes().to_vec();
    let setup = (|| {
        wp.parse_request(
            ctx,
            &wprs_query::wp::Request {
                get: &get,
                post: &post,
                path: path.split_once('?').map_or(path, |(p, _)| p),
                script: "index.php",
            },
        )?;
        wp.query_posts(ctx, &mut main)?;
        wp.handle_404(ctx, &mut main)
    })();
    if let Err(error) = setup {
        return json!({"path": path, "error": error.to_string()});
    }
    ctx.theme.main = Some(main.clone());
    // WP::register_globals() leaves the first post as the global $post.
    ctx.feed.post = main.posts.first().cloned();
    // the_post(): setup_postdata() of the first post.
    if item["the_post"].as_bool().unwrap_or(false)
        && let Some(first) = main.posts.first()
    {
        wprs_feeds::content::setup_postdata(ctx, &main, first);
    }
    // A served request is past wp_loaded when templates render.
    wprs_hooks::do_action(ctx, "wp_loaded", &[]);
    let mut rows = Vec::new();
    for op in item["ops"].as_array().map_or(&[][..], Vec::as_slice) {
        let name = op["fn"].as_str().unwrap_or_default();
        let args = op["args"].as_array().cloned().unwrap_or_default();
        classic::ob_start(ctx);
        let result = call(ctx, name, &args);
        let out = classic::ob_get_clean(ctx).unwrap_or_default();
        let mut row = match result {
            Ok(ret) => json!({"ret": ret}),
            Err(error) => json!({"error": error.to_string()}),
        };
        row["out"] = text_json(out);
        rows.push(row);
    }
    json!({"path": path, "rows": rows})
}

pub fn check(config: &Path, input: &Path, user: u64) -> Result<()> {
    let config = crate::config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let secrets = Arc::new(config.secrets());
    let items: Vec<Json> = serde_json::from_str(&std::fs::read_to_string(input)?)?;
    let mut out = Vec::new();
    for item in items {
        let mut ctx = Ctx {
            secrets: Arc::clone(&secrets),
            current_user: user,
            ..Ctx::new("GET", Arc::clone(&database), database.connection()?)
        };
        if let Ok(wprs_php::Value::String(site)) = wprs_options::get(&mut ctx, "siteurl", None)
            && let Some(rest) = site
                .strip_prefix(b"http://")
                .or_else(|| site.strip_prefix(b"https://"))
        {
            ctx.request_host = rest.split(|&b| b == b'/').next().unwrap_or(rest).to_vec();
        }
        let mut hooks = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut hooks);
        wprs_blocks::render::register_defaults(&mut hooks);
        wprs_feeds::content::register_defaults(&mut hooks);
        ctx.hooks = wprs_hooks::Hooks::new(Arc::new(hooks));
        out.push(probe(&mut ctx, &item));
    }
    println!("{}", Json::Array(out));
    Ok(())
}
