//! Test tooling subcommands (`wprs install`, `query-check`, `options-check`
//! and the other oracle checks). Each `Command` arm in main.rs is one call
//! into this module; add a new tooling command as a function here.

use crate::{Ctx, config, install, option_vectors, php_json, transient_vectors};
use serde_json::json;
use std::{path::Path, sync::Arc};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn install_schema(config: &Path) -> Result<()> {
    let config = config::Config::read(config)?;
    let count = wprs_db::Database::create_fresh_schema(&config.database)?;
    println!(
        "{}",
        json!({"tables_created": count, "ready_to_serve": false,
        "next": "Default options, roles and first-run content are not implemented; no ownership marker was written"})
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn install(
    config: &Path,
    url: &str,
    title: &str,
    admin_user: &str,
    admin_email: &str,
    admin_password_stdin: bool,
    private: bool,
    multisite: bool,
    subdomains: bool,
    network_title: Option<&str>,
) -> Result<()> {
    let config = config::Config::read(config)?;
    let enable_multisite = multisite || config.is_multisite();
    let use_subdomains = subdomains || config.subdomain_install();
    // Until locale/theme discovery is integrated, refuse non-default
    // choices before creating any schema rather than silently ignoring them.
    for (name, expected) in [
        ("WPLANG", "en_US"),
        ("WP_DEFAULT_THEME", "twentytwentyfive"),
    ] {
        if let Some(value) = config.wordpress.get(name) {
            match value {
                config::Constant::String(value)
                    if value == expected || (name == "WPLANG" && value.is_empty()) => {}
                _ => {
                    return Err(format!("Installer {name} selection is not implemented").into());
                }
            }
        }
    }
    let url = url.trim_end_matches('/').to_string();
    if !(url.starts_with("http://") || url.starts_with("https://"))
        || url.contains(['\'', '"', '<', '>', '\\', ' '])
    {
        return Err("--url must be an absolute http(s) site address".into());
    }
    if admin_user.trim().is_empty() {
        return Err("--admin-user is required".into());
    }
    let password = if admin_password_stdin {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        let line = line.trim_end_matches(['\r', '\n']).to_string();
        if line.trim().is_empty() {
            return Err("The administrator password read from stdin is empty".into());
        }
        line
    } else {
        String::new()
    };
    let force_ssl_admin = matches!(
        config.wordpress.get("FORCE_SSL_ADMIN"),
        Some(config::Constant::Bool(true))
    );
    let (tables, installed) = install::install_site(
        &config.database,
        Arc::new(config.mail.clone()),
        &wprs_admin::upgrade::Install {
            title: title.as_bytes(),
            user_name: admin_user.as_bytes(),
            user_email: admin_email.as_bytes(),
            public: !private,
            password: password.as_bytes(),
            url: &url,
            is_ssl: url.starts_with("https://"),
            force_ssl_admin,
            language: b"",
        },
    )
    .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
    let mut total_tables = tables;
    if enable_multisite {
        let database = Arc::new(wprs_db::Database::connect(&config.database)?);
        let connection = database.connection()?;
        let mut ctx = Ctx {
            is_multisite: true,
            subdomain_install: use_subdomains,
            ..Ctx::new("INSTALL", database, connection)
        };
        let net_title = network_title
            .map(str::to_string)
            .unwrap_or_else(|| format!("{title} Sites"));
        crate::admin::multisite_ops::install_multisite_network(
            &mut ctx,
            &url,
            &net_title,
            admin_email,
            installed.user_id,
            admin_user.trim(),
            use_subdomains,
        )
        .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
        total_tables += wprs_db::schema::MS_GLOBAL_TABLES.len();
    }
    println!(
        "{}",
        json!({"tables_created": total_tables, "url": installed.url, "user_id": installed.user_id,
        "user_created": installed.user_created, "generated_password": installed.generated_password,
        "multisite": enable_multisite,
        "ready_to_serve": true,
        "next": "Run `wprs serve --config <config> --root <site> --listen <addr>` to start the server"})
    );
    Ok(())
}

pub fn db_check(config: &Path) -> Result<()> {
    let config = config::Config::read(config)?;
    let database = wprs_db::Database::connect(&config.database)?;
    println!("{}", serde_json::to_string(&database.probe_pool()?)?);
    Ok(())
}

pub fn block_registry_dump() {
    let mut out = serde_json::Map::new();
    for t in wprs_blocks::registry::all() {
        out.insert(
            t.name.into(),
            json!({"dynamic": t.dynamic,
                "supports": php_json(&wprs_php::Value::Array(t.supports.clone())),
                "style_handles": t.style_handles}),
        );
    }
    println!("{}", serde_json::Value::Object(out));
}

pub fn registry_dump() {
    use wprs_model::registry::{POST_STATUSES, POST_TYPES, TAXONOMIES};
    println!(
        "{}",
        json!({
            "post_types": POST_TYPES.iter().map(|t| json!({"name": t.name, "public": t.public,
                "publicly_queryable": t.publicly_queryable, "exclude_from_search": t.exclude_from_search,
                "hierarchical": t.hierarchical, "query_var": t.query_var, "has_archive": t.has_archive,
                "builtin": t.builtin})).collect::<Vec<_>>(),
            "taxonomies": TAXONOMIES.iter().map(|t| json!({"name": t.name, "public": t.public,
                "publicly_queryable": t.publicly_queryable, "hierarchical": t.hierarchical,
                "query_var": t.query_var, "rewrite_hierarchical": t.rewrite_hierarchical,
                "object_type": t.object_type})).collect::<Vec<_>>(),
            "statuses": POST_STATUSES.iter().map(|s| json!({"name": s.name, "public": s.public,
                "protected": s.protected, "private": s.private, "internal": s.internal,
                "exclude_from_search": s.exclude_from_search,
                "show_in_admin_all_list": s.show_in_admin_all_list})).collect::<Vec<_>>(),
        })
    );
}

pub fn query_check_paths(
    config: &Path,
    paths: &Path,
    templates: bool,
    block: Option<&str>,
    canvas: bool,
    user: u64,
) -> Result<()> {
    let config = config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let secrets = Arc::new(config.secrets());
    let items: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(paths)?)?;
    let mut out = Vec::new();
    for item in items {
        // A {id, args} object is a WP_Query arguments case.
        let (path, args) = match item {
            serde_json::Value::String(path) => (path, None),
            serde_json::Value::Object(mut case) => (
                case.remove("id")
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default(),
                Some(case.remove("args").unwrap_or(serde_json::Value::Null)),
            ),
            _ => continue,
        };
        let mut ctx = Ctx {
            block_external_http: config
                .constant("WP_HTTP_BLOCK_EXTERNAL")
                .is_some_and(config::Constant::to_bool),
            secrets: Arc::clone(&secrets),
            current_user: user,
            ..Ctx::new("GET", Arc::clone(&database), database.connection()?)
        };
        ctx.request_uri = path.as_bytes().to_vec();
        ctx.secrets = Arc::new(config.secrets());
        if block.is_some() || canvas {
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
        }
        if let Some(args) = args {
            out.push(query_args_check(&mut ctx, &path, args));
            continue;
        }
        out.push(query_check(&mut ctx, &path, templates, block, canvas));
    }
    println!("{}", serde_json::Value::Array(out));
    Ok(())
}

pub fn date_query_check_file(config: &Path, input: &Path) -> Result<()> {
    let config = config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let input: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(input)?)?;
    println!("{}", date_query_check(&database, &input)?);
    Ok(())
}

/// `wprs theme-api-check`: see `theme_api_check.rs`.
pub fn theme_api_check(config: &Path, install_root: Option<&Path>, programs: &Path) -> Result<()> {
    if let Some(root) = install_root.or(config.parent()) {
        let _ = crate::login::INSTALL_ROOT.set(root.to_path_buf());
    }
    let config = config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let input: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(programs)?)?;
    let mut ctx = tooling_ctx(&database)?;
    println!("{}", crate::theme_api_check::run(&mut ctx, &input));
    Ok(())
}

/// `wprs link-template-check`: see `link_template_check.rs`.
pub fn link_template_check(config: &Path, programs: &Path) -> Result<()> {
    if let Some(root) = config.parent() {
        let _ = crate::login::INSTALL_ROOT.set(root.to_path_buf());
    }
    let config = config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let programs: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(programs)?)?;
    // The configured keys and salts, as the served site has them (nonces).
    let secrets = Arc::new(config.secrets());
    let mut ctx = tooling_ctx(&database)?;
    ctx.secrets = secrets;
    println!("{}", crate::link_template_check::run(&mut ctx, &programs));
    Ok(())
}

pub fn content_tags_check(config: &Path, programs: &Path) -> Result<()> {
    if let Some(root) = config.parent() {
        let _ = crate::login::INSTALL_ROOT.set(root.to_path_buf());
    }
    let config = config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let programs: Vec<Vec<serde_json::Value>> =
        serde_json::from_str(&std::fs::read_to_string(programs)?)?;
    let mut out = Vec::new();
    for program in programs {
        let mut ctx = tooling_ctx(&database)?;
        let mut hooks = wprs_hooks::Registry::default();
        wprs_formatting::kses::register_defaults(&mut hooks);
        wprs_blocks::render::register_defaults(&mut hooks);
        wprs_feeds::content::register_defaults(&mut hooks);
        ctx.hooks = wprs_hooks::Hooks::new(Arc::new(hooks));
        let results: Vec<serde_json::Value> = program
            .iter()
            .map(|call| content_tags_call(&mut ctx, call))
            .collect();
        out.push(serde_json::Value::Array(results));
    }
    println!("{}", serde_json::Value::Array(out));
    Ok(())
}

pub fn options_check(config: &Path) -> Result<()> {
    let config = config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let mut ctx = Ctx::new(
        "OPTIONS_CHECK",
        Arc::clone(&database),
        database.connection()?,
    );
    let mut results = Vec::new();
    let names = [
        "wprs_db_version",
        "wprs_fixture_ids",
        "posts_per_page",
        "wprs_missing_fixture_option",
        "WPRS_DB_VERSION",
        "wprs_missing_fixture_option' OR 1=1 --",
    ];
    for name in names {
        let first = wprs_options::get(&mut ctx, name, None)?;
        let repeated = wprs_options::get(&mut ctx, name, None)?;
        ctx.cache.flush();
        let fresh = wprs_options::get(&mut ctx, name, None)?;
        results.push(
            json!({"name":name, "value":option_vectors::transport(&first),
            "cached_matches":first == repeated, "fresh_matches":first == fresh}),
        );
    }
    ctx.cache.flush();
    let bulk = wprs_options::get_many(&mut ctx, &names)?;
    let write_sql_probe = ctx.database.probe_option_writes(&mut ctx.connection)?;
    println!(
        "{}",
        serde_json::to_string(&json!({"reads":results,
        "bulk":option_vectors::transport(&wprs_php::Value::Array(bulk)), "write_sql_probe":write_sql_probe}))?
    );
    Ok(())
}

pub fn transients_check(config: &Path, cleanup_now: Option<i64>) -> Result<()> {
    let config = config::Config::read(config)?;
    let original = wprs_db::Database::connect(&config.database)?;
    let mut connection = original.connection()?;
    let database = Arc::new(original.temporary_options_database(&mut connection)?);
    let mut hooks = wprs_hooks::Registry::default();
    wprs_options::register_autoload_filter(&mut hooks);
    wprs_formatting::kses::register_defaults(&mut hooks);
    let mut ctx = Ctx {
        hooks: wprs_hooks::Hooks::new(Arc::new(hooks)),
        ..Ctx::new("TRANSIENTS_CHECK", database, connection)
    };
    let result = transient_vectors::live_probe(&mut ctx);
    let cleanup = ctx.database.drop_temporary_options(&mut ctx.connection);
    let mut result = result?;
    cleanup?;
    let now = match cleanup_now {
        Some(now) => now,
        None => wprs_options::transients::TransientContext::unix_time(&ctx)?,
    };
    let rows = original.probe_expired_transient_cleanup(&mut ctx.connection, now)?;
    result["cleanup"] = json!({"now":now,"rows":rows});
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}

pub fn auth_check_stdin(config: &Path) -> Result<()> {
    let config = config::Config::read(config)?;
    auth_check(Arc::new(config.secrets()))?;
    Ok(())
}

/// A request context for test tooling commands.
fn tooling_ctx(database: &Arc<wprs_db::Database>) -> Result<Ctx> {
    Ok(Ctx {
        request_uri: b"/".to_vec(),
        ..Ctx::new("GET", Arc::clone(database), database.connection()?)
    })
}

/// One content-tags-check call: `filter` (wp_filter_content_tags with an
/// optional context), `the_content` (apply_filters) or `attrs`
/// (wp_get_loading_optimization_attributes). `in_the_loop` sets the main
fn content_tags_seed(ctx: &mut Ctx, call: &serde_json::Value) -> std::result::Result<(), String> {
    let Some(items) = call["attachments"].as_array() else {
        return Ok(());
    };
    for item in items {
        let id = item["id"].as_i64().unwrap_or(0);
        if id <= 0 {
            continue;
        }
        let post_type = item["post_type"].as_str().unwrap_or("attachment");
        let mime = item["mime"]
            .as_str()
            .unwrap_or(if post_type == "attachment" {
                "image/jpeg"
            } else {
                ""
            });
        let file = item["file"].as_str().unwrap_or("");
        let title = item["title"].as_str().unwrap_or("Sized fixture");
        let excerpt = item["excerpt"].as_str().unwrap_or("");
        let slug = item["slug"].as_str().unwrap_or("sized-fixture");
        let guid = match item["guid"].as_str() {
            Some(g) => g.as_bytes().to_vec(),
            None => {
                let mut base = match wprs_options::get(ctx, "siteurl", None) {
                    Ok(wprs_php::Value::String(s)) => s,
                    _ => b"http://127.0.0.1:8081".to_vec(),
                };
                base.extend(b"/wp-content/uploads/");
                base.extend(file.as_bytes());
                base
            }
        };
        let col = |name: &str, val: &[u8]| (name.to_owned(), Some(val.to_vec()));
        let row = vec![
            col("ID", id.to_string().as_bytes()),
            col("post_author", b"1"),
            col("post_date", b"2020-01-15 10:00:00"),
            col("post_date_gmt", b"2020-01-15 10:00:00"),
            col("post_content", b""),
            col("post_title", title.as_bytes()),
            col("post_excerpt", excerpt.as_bytes()),
            col(
                "post_status",
                if post_type == "attachment" {
                    b"inherit"
                } else {
                    b"publish"
                },
            ),
            col("comment_status", b"open"),
            col("ping_status", b"closed"),
            col("post_password", b""),
            col("post_name", slug.as_bytes()),
            col("to_ping", b""),
            col("pinged", b""),
            col("post_modified", b"2020-01-15 10:00:00"),
            col("post_modified_gmt", b"2020-01-15 10:00:00"),
            col("post_content_filtered", b""),
            col("post_parent", b"0"),
            col("guid", &guid),
            col("menu_order", b"0"),
            col("post_type", post_type.as_bytes()),
            col("post_mime_type", mime.as_bytes()),
            col("comment_count", b"0"),
        ];
        ctx.cache.add_post(id, row);
        let mut meta_entries: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        if let Some(f) = item["file"].as_str() {
            meta_entries.push((b"_wp_attached_file".to_vec(), f.as_bytes().to_vec()));
        }
        if !item["meta"].is_null() {
            let val = wprs_php::Value::from_json(item["meta"].clone());
            let encoded = wprs_php::encode_stored(&val).map_err(|e| e.to_string())?;
            meta_entries.push((b"_wp_attachment_metadata".to_vec(), encoded));
        }
        if let Some(alt) = item["alt"].as_str() {
            meta_entries.push((
                b"_wp_attachment_image_alt".to_vec(),
                alt.as_bytes().to_vec(),
            ));
        }
        if let Some(tid) = item["thumbnail_id"].as_i64() {
            meta_entries.push((b"_thumbnail_id".to_vec(), tid.to_string().into_bytes()));
        }
        ctx.cache
            .set_meta(wprs_query::cache::MetaGroup::Post, id, meta_entries);
    }
    Ok(())
}

fn json_to_size_value(v: &serde_json::Value, default: &[u8]) -> wprs_php::Value {
    if v.is_null() {
        wprs_php::Value::String(default.to_vec())
    } else {
        wprs_php::Value::from_json(v.clone())
    }
}

fn json_to_php_array(v: &serde_json::Value) -> Option<wprs_php::PhpArray> {
    match wprs_php::Value::from_json(v.clone()) {
        wprs_php::Value::Array(arr) => Some(arr),
        _ => None,
    }
}

fn json_to_attr_pairs(v: &serde_json::Value) -> Vec<(Vec<u8>, wprs_php::Value)> {
    let Some(obj) = v.as_object() else {
        return Vec::new();
    };
    obj.iter()
        .map(|(k, val)| {
            (
                k.as_bytes().to_vec(),
                wprs_php::Value::from_json(val.clone()),
            )
        })
        .collect()
}

fn decode_hex_arg(call: &serde_json::Value) -> Option<Vec<u8>> {
    if call["missing"].as_bool().unwrap_or(false) {
        return None;
    }
    let hex = call["hex"].as_str()?;
    Some(
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0))
            .collect(),
    )
}

fn content_tags_attachment_url_to_postid(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    use wprs_query::QueryContext;
    let prefix = QueryContext::table_prefix(ctx).to_string();
    let mut inserted_ids = Vec::new();
    for entry in call["rows"].as_array().into_iter().flatten() {
        let pid = entry["post_id"].as_i64().unwrap_or(0);
        let file = entry["file"].as_str().unwrap_or("");
        if pid > 0 {
            let esc =
                String::from_utf8(wprs_db::esc_sql(file.as_bytes())).map_err(|e| e.to_string())?;
            QueryContext::query_rows(
                ctx,
                &format!(
                    "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({pid}, '_wp_attached_file', '{esc}')"
                ),
            )
            .map_err(|e| e.to_string())?;
            inserted_ids.push(pid);
        }
    }
    let mut results = Vec::new();
    let mut first_err = None;
    for url in call["urls"].as_array().into_iter().flatten() {
        let raw = url.as_str().unwrap_or("").as_bytes();
        match crate::admin::post_ajax::attachment_url_to_postid(ctx, raw) {
            Ok(id) => results.push(json!(id)),
            Err(e) => {
                first_err = Some(e.to_string());
                break;
            }
        }
    }
    for pid in inserted_ids {
        let _ = QueryContext::query_rows(
            ctx,
            &format!(
                "DELETE FROM {prefix}postmeta WHERE post_id = {pid} AND meta_key = '_wp_attached_file'"
            ),
        );
    }
    if let Some(err) = first_err {
        return Err(err);
    }
    Ok(serde_json::Value::Array(results))
}

fn content_tags_make_intermediate_size(
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    let width = call["width"].as_i64().unwrap_or(0);
    let height = call["height"].as_i64().unwrap_or(0);
    let crop = match &call["crop"] {
        serde_json::Value::Bool(true) => wprs_media::editor::Crop::Center,
        serde_json::Value::Array(arr) if arr.len() >= 2 => {
            let x = match arr[0].as_str().unwrap_or("center") {
                "left" => wprs_media::editor::XCrop::Left,
                "right" => wprs_media::editor::XCrop::Right,
                _ => wprs_media::editor::XCrop::Center,
            };
            let y = match arr[1].as_str().unwrap_or("center") {
                "top" => wprs_media::editor::YCrop::Top,
                "bottom" => wprs_media::editor::YCrop::Bottom,
                _ => wprs_media::editor::YCrop::Center,
            };
            wprs_media::editor::Crop::Position(x, y)
        }
        _ => wprs_media::editor::Crop::None,
    };
    let dir = std::env::temp_dir().join(format!("wprs-imis-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let filename = call["filename"].as_str().unwrap_or("sample.png");
    let path = dir.join(filename);
    if let Some(hex) = call["png_hex"].as_str().filter(|s| !s.is_empty()) {
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0))
            .collect();
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    }
    let res = wprs_media::editor::image_make_intermediate_size(&path, width, height, crop);
    let out = match res {
        Ok(Some(saved)) => {
            let exists = saved.path.is_file() && saved.filesize > 0;
            if !exists {
                let _ = std::fs::remove_dir_all(&dir);
                return Err("generated intermediate size file missing".into());
            }
            json!({
                "file": String::from_utf8_lossy(&saved.file),
                "width": saved.width,
                "height": saved.height,
                "mime-type": saved.mime,
                "filesize": "<filesize>",
            })
        }
        Ok(None) => json!(false),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(e.to_string());
        }
    };
    let _ = std::fs::remove_dir_all(&dir);
    Ok(out)
}

/// query's loop flag first.
fn content_tags_call(ctx: &mut Ctx, call: &serde_json::Value) -> serde_json::Value {
    use wprs_feeds::FeedContext;
    let text = |name: &str| call[name].as_str().map(|s| s.as_bytes().to_vec());
    ctx.feed_state().media.in_the_loop = call["in_the_loop"].as_bool().unwrap_or(false);
    if let Some(id) = call["post"].as_i64() {
        let prefix = wprs_query::QueryContext::table_prefix(ctx);
        match wprs_query::QueryContext::query_rows(
            ctx,
            &format!("SELECT * FROM {prefix}posts WHERE ID = {id}"),
        ) {
            Ok(rows) => ctx.feed_state().post = rows.into_iter().next(),
            Err(error) => return json!({"error": error.to_string()}),
        }
    }
    let content = text("content").unwrap_or_default();
    let context = text("context");
    let result: std::result::Result<serde_json::Value, String> = match call["fn"].as_str() {
        Some("seed") => content_tags_seed(ctx, call).map(|()| json!(true)),
        Some("filter") => {
            wprs_feeds::media::wp_filter_content_tags(ctx, &content, context.as_deref())
                .map(|out| json!(String::from_utf8_lossy(&out)))
                .map_err(|e| e.to_string())
        }
        Some("the_content") => wprs_feeds::content::the_content(ctx, &content)
            .map(|out| json!(String::from_utf8_lossy(&out)))
            .map_err(|e| e.to_string()),
        Some("attrs") => {
            let attr = match wprs_php::Value::from_json(call["attr"].clone()) {
                wprs_php::Value::Array(attr) => attr,
                _ => wprs_php::PhpArray::new(),
            };
            let context = context.map_or(wprs_php::Value::Bool(false), wprs_php::Value::String);
            let tag = call["tag"].as_str().unwrap_or("img");
            wprs_feeds::media::wp_get_loading_optimization_attributes(ctx, tag, &attr, &context)
                .map(|attrs| {
                    let mut map = serde_json::Map::new();
                    for (key, value) in attrs.iter() {
                        let key = match key {
                            wprs_php::Key::String(k) => String::from_utf8_lossy(k).into_owned(),
                            wprs_php::Key::Int(n) => n.to_string(),
                        };
                        let value = match value {
                            wprs_php::Value::String(v) => json!(String::from_utf8_lossy(v)),
                            other => json!(format!("{other:?}")),
                        };
                        map.insert(key, value);
                    }
                    serde_json::Value::Object(map)
                })
                .map_err(|e| e.to_string())
        }
        Some("attachment_image") => {
            let id = call["id"].as_i64().unwrap_or(0);
            let size = json_to_size_value(&call["size"], b"thumbnail");
            let icon = call["icon"].as_bool().unwrap_or(false);
            let attr = json_to_attr_pairs(&call["attr"]);
            wprs_theme::attachment::wp_get_attachment_image_full(ctx, id, &size, icon, &attr, false)
                .map(|html| json!(String::from_utf8_lossy(&html)))
                .map_err(|e| e.to_string())
        }
        Some("post_thumbnail") => {
            let post_id = call["post_id"].as_i64().unwrap_or(0);
            let size = json_to_size_value(&call["size"], b"post-thumbnail");
            let attr = json_to_attr_pairs(&call["attr"]);
            let thumb_id = match wprs_theme::comments::get_post(ctx, post_id) {
                Ok(Some(_)) => wprs_query::cache::get_meta_single(
                    ctx,
                    wprs_query::cache::MetaGroup::Post,
                    post_id,
                    b"_thumbnail_id",
                )
                .ok()
                .flatten()
                .map_or(0, |v| wprs_php::Value::String(v).to_int()),
                _ => 0,
            };
            if thumb_id == 0 {
                Ok(json!(""))
            } else {
                wprs_theme::attachment::wp_get_attachment_image_full(
                    ctx, thumb_id, &size, false, &attr, true,
                )
                .map(|html| json!(String::from_utf8_lossy(&html)))
                .map_err(|e| e.to_string())
            }
        }
        Some("attachment_image_src") => {
            let id = call["id"].as_i64().unwrap_or(0);
            let size = json_to_size_value(&call["size"], b"thumbnail");
            let icon = call["icon"].as_bool().unwrap_or(false);
            wprs_theme::attachment::wp_get_attachment_image_src_value(ctx, id, &size, icon)
                .map(|res| match res {
                    Some((url, w, h, inter)) => {
                        json!([String::from_utf8_lossy(&url), w, h, inter])
                    }
                    None => json!(false),
                })
                .map_err(|e| e.to_string())
        }
        Some("attachment_image_url") => {
            let id = call["id"].as_i64().unwrap_or(0);
            let size = json_to_size_value(&call["size"], b"thumbnail");
            let icon = call["icon"].as_bool().unwrap_or(false);
            wprs_theme::attachment::wp_get_attachment_image_url_value(ctx, id, &size, icon)
                .map(|res| match res {
                    Some(url) => json!(String::from_utf8_lossy(&url)),
                    None => json!(false),
                })
                .map_err(|e| e.to_string())
        }
        Some("attachment_image_srcset") => {
            let id = call["id"].as_i64().unwrap_or(0);
            let size = json_to_size_value(&call["size"], b"medium");
            let meta = json_to_php_array(&call["meta"]);
            wprs_theme::attachment::wp_get_attachment_image_srcset(ctx, id, &size, meta.as_ref())
                .map(|res| match res {
                    Some(s) => json!(String::from_utf8_lossy(&s)),
                    None => json!(false),
                })
                .map_err(|e| e.to_string())
        }
        Some("attachment_image_sizes") => {
            let id = call["id"].as_i64().unwrap_or(0);
            let size = json_to_size_value(&call["size"], b"medium");
            let meta = json_to_php_array(&call["meta"]);
            wprs_theme::attachment::wp_get_attachment_image_sizes(ctx, id, &size, meta.as_ref())
                .map(|res| match res {
                    Some(s) => json!(String::from_utf8_lossy(&s)),
                    None => json!(false),
                })
                .map_err(|e| e.to_string())
        }
        Some("calculate_srcset") => {
            let w = call["size"][0].as_i64().unwrap_or(0);
            let h = call["size"][1].as_i64().unwrap_or(0);
            let src = call["src"].as_str().unwrap_or("").as_bytes();
            let meta = json_to_php_array(&call["meta"]).unwrap_or_default();
            wprs_theme::attachment::wp_calculate_image_srcset(ctx, (w, h), src, &meta, 0)
                .map(|res| match res {
                    Some(s) => json!(String::from_utf8_lossy(&s)),
                    None => json!(false),
                })
                .map_err(|e| e.to_string())
        }
        Some("calculate_sizes") => {
            let size = wprs_php::Value::from_json(call["size"].clone());
            let src = call["src"].as_str().map(str::as_bytes);
            let meta = json_to_php_array(&call["meta"]);
            let id = call["id"].as_i64().unwrap_or(0);
            wprs_theme::attachment::wp_calculate_image_sizes(ctx, &size, src, meta.as_ref(), id)
                .map(|res| match res {
                    Some(s) => json!(String::from_utf8_lossy(&s)),
                    None => json!(false),
                })
                .map_err(|e| e.to_string())
        }
        Some("add_srcset_and_sizes") => {
            let image = call["image"].as_str().unwrap_or("").as_bytes();
            let meta = json_to_php_array(&call["meta"]).unwrap_or_default();
            let id = call["id"].as_i64().unwrap_or(0);
            wprs_feeds::media::wp_image_add_srcset_and_sizes(ctx, image, &meta, id)
                .map(|res| json!(String::from_utf8_lossy(&res)))
                .map_err(|e| e.to_string())
        }
        Some("src_get_dimensions") => {
            let src = call["src"].as_str().unwrap_or("").as_bytes();
            let meta = json_to_php_array(&call["meta"]).unwrap_or_default();
            let id = call["id"].as_i64().unwrap_or(0);
            wprs_feeds::media::wp_image_src_get_dimensions(ctx, src, &meta, id)
                .map(|res| match res {
                    Some((w, h)) => json!([w, h]),
                    None => json!(false),
                })
                .map_err(|e| e.to_string())
        }
        Some("file_matches_meta") => {
            let loc = call["location"].as_str().unwrap_or("").as_bytes();
            let meta = json_to_php_array(&call["meta"]).unwrap_or_default();
            let id = call["id"].as_i64().unwrap_or(0);
            wprs_feeds::media::wp_image_file_matches_image_meta(ctx, loc, &meta, id)
                .map(|matched| json!(matched))
                .map_err(|e| e.to_string())
        }
        Some("size_from_meta") => {
            let size_name = call["size_name"].as_str().unwrap_or("").as_bytes();
            let meta = json_to_php_array(&call["meta"]).unwrap_or_default();
            Ok(
                match wprs_theme::attachment::get_image_size_from_meta(size_name, &meta) {
                    Some((w, h)) => json!([w, h]),
                    None => json!(false),
                },
            )
        }
        Some("relative_path") => {
            let file = call["file"].as_str().unwrap_or("").as_bytes();
            let rel = wprs_theme::attachment::relative_path(file);
            Ok(json!(String::from_utf8_lossy(&rel)))
        }
        Some("matches_ratio") => {
            let w1 = call["w1"].as_i64().unwrap_or(0);
            let h1 = call["h1"].as_i64().unwrap_or(0);
            let w2 = call["w2"].as_i64().unwrap_or(0);
            let h2 = call["h2"].as_i64().unwrap_or(0);
            Ok(json!(wprs_media::srcset::matches_ratio(w1, h1, w2, h2)))
        }
        Some("hwstring") => {
            let w = call["width"].as_i64().unwrap_or(0);
            let h = call["height"].as_i64().unwrap_or(0);
            let hw = wprs_media::srcset::image_hwstring(w, h);
            Ok(json!(String::from_utf8_lossy(&hw)))
        }
        Some("make_intermediate_size") => content_tags_make_intermediate_size(call),
        Some("add_image_size") => {
            let name = call["name"].as_str().unwrap_or("");
            let width = call["width"].as_i64().unwrap_or(0);
            let height = call["height"].as_i64().unwrap_or(0);
            let crop = call["crop"].as_bool().unwrap_or(false);
            wprs_theme::classic::add_image_size(ctx, name, width, height, crop);
            Ok(serde_json::Value::Null)
        }
        Some("has_image_size") => {
            let name = call["name"].as_str().unwrap_or("");
            Ok(json!(wprs_theme::classic::has_image_size(ctx, name)))
        }
        Some("remove_image_size") => {
            let name = call["name"].as_str().unwrap_or("");
            Ok(json!(wprs_theme::classic::remove_image_size(ctx, name)))
        }
        Some("set_post_thumbnail_size") => {
            let width = call["width"].as_i64().unwrap_or(0);
            let height = call["height"].as_i64().unwrap_or(0);
            let crop = call["crop"].as_bool().unwrap_or(false);
            wprs_theme::classic::set_post_thumbnail_size(ctx, width, height, crop);
            Ok(serde_json::Value::Null)
        }
        Some("get_image_tag") => {
            let id = call["id"].as_i64().unwrap_or(0);
            let alt = call["alt"].as_str().unwrap_or("").as_bytes();
            let title = call["title"].as_str().unwrap_or("").as_bytes();
            let align = call["align"].as_str().unwrap_or("").as_bytes();
            let size = json_to_size_value(&call["size"], b"medium");
            wprs_theme::attachment::get_image_tag(ctx, id, alt, title, align, &size)
                .map(|html| json!(String::from_utf8_lossy(&html)))
                .map_err(|e| e.to_string())
        }
        Some("attachment_url_to_postid_probe") => content_tags_attachment_url_to_postid(ctx, call),
        Some("expand_dimensions") => {
            let ew = call["ew"].as_i64().unwrap_or(0);
            let eh = call["eh"].as_i64().unwrap_or(0);
            let mw = call["mw"].as_i64().unwrap_or(0);
            let mh = call["mh"].as_i64().unwrap_or(0);
            let (w, h) = wprs_media::editor::wp_expand_dimensions(ew, eh, mw, mh);
            Ok(json!([w, h]))
        }
        Some("webp_info") => {
            let info = decode_hex_arg(call)
                .map(|b| wprs_media::image::wp_get_webp_info(&b))
                .unwrap_or_default();
            Ok(json!({
                "width": info.width.map_or(json!(false), |v| json!(v)),
                "height": info.height.map_or(json!(false), |v| json!(v)),
                "type": info.kind.map_or(json!(false), |v| json!(v)),
            }))
        }
        Some("avif_info") => {
            let info = decode_hex_arg(call)
                .map(|b| wprs_media::avif::wp_get_avif_info(&b))
                .unwrap_or_default();
            Ok(json!({
                "width": info.width.map_or(json!(false), |v| json!(v)),
                "height": info.height.map_or(json!(false), |v| json!(v)),
                "bit_depth": info.bit_depth.map_or(json!(false), |v| json!(v)),
                "num_channels": info.num_channels.map_or(json!(false), |v| json!(v)),
            }))
        }
        Some("getimagesize") => {
            let info = decode_hex_arg(call).and_then(|b| wprs_media::image::wp_getimagesize(&b));
            Ok(match info {
                Some(i) => {
                    let mut map = serde_json::Map::new();
                    map.insert("0".into(), json!(i.width));
                    map.insert("1".into(), json!(i.height));
                    map.insert("2".into(), json!(i.image_type));
                    map.insert("3".into(), json!(i.hwstring));
                    if let Some(bits) = i.bits {
                        map.insert("bits".into(), json!(bits));
                    }
                    if let Some(channels) = i.channels {
                        map.insert("channels".into(), json!(channels));
                    }
                    map.insert("mime".into(), json!(i.mime));
                    serde_json::Value::Object(map)
                }
                None => json!(false),
            })
        }
        Some("file_is_valid_image") => {
            Ok(json!(decode_hex_arg(call).is_some_and(|b| {
                wprs_media::image::file_is_valid_image(&b)
            })))
        }
        Some("file_is_displayable_image") => {
            Ok(json!(decode_hex_arg(call).is_some_and(|b| {
                wprs_media::image::file_is_displayable_image(&b)
            })))
        }
        Some("exif_frac2dec") => {
            let val = match &call["value"] {
                serde_json::Value::String(s) => match wprs_media::exif::wp_exif_frac2dec(s) {
                    wprs_media::exif::ExifNumber::Int(n) => json!(n),
                    wprs_media::exif::ExifNumber::Float(f) => json!(f),
                },
                serde_json::Value::Number(n) => serde_json::Value::Number(n.clone()),
                _ => json!(0),
            };
            Ok(val)
        }
        Some("exif_date2ts") => {
            let s = call["value"].as_str().unwrap_or("");
            Ok(match wprs_media::exif::wp_exif_date2ts(s) {
                Some(ts) => json!(ts),
                None => json!(false),
            })
        }
        Some("image_alttext") => {
            let alt = decode_hex_arg(call)
                .map(|b| wprs_media::exif::wp_get_image_alttext(&b, "en_US"))
                .unwrap_or_default();
            Ok(json!(alt))
        }
        Some("read_image_metadata") => match decode_hex_arg(call) {
            None => Ok(json!(false)),
            Some(bytes) => match wprs_media::exif::wp_read_image_metadata(&bytes) {
                Ok(Some(entries)) => {
                    let mut map = serde_json::Map::new();
                    for (k, v) in entries {
                        let jv = match v {
                            wprs_media::image::MetaValue::Text(s) => json!(s),
                            wprs_media::image::MetaValue::List(list) => json!(list),
                        };
                        map.insert(k.to_string(), jv);
                    }
                    Ok(serde_json::Value::Object(map))
                }
                Ok(None) => Ok(json!(false)),
                Err(e) => Err(e.to_string()),
            },
        },
        Some("image_encode_quality") => {
            let mime = call["mime"].as_str().unwrap_or("");
            let dq = call.get("default_quality").and_then(|v| v.as_i64());
            Ok(json!(wprs_media::editor::wp_get_image_encode_quality(
                mime, dq
            )))
        }
        Some("image_editor_output_format") => {
            let filename = call.get("filename").and_then(|v| v.as_str());
            let mime = call.get("mime").and_then(|v| v.as_str());
            let mut map = serde_json::Map::new();
            for (k, v) in wprs_media::editor::wp_get_image_editor_output_format(filename, mime) {
                map.insert((*k).to_string(), json!(v));
            }
            Ok(serde_json::Value::Object(map))
        }
        Some("image_editor_probe") => {
            let ext = call["ext"].as_str().unwrap_or(".png");
            let tag = call["tag"].as_str().unwrap_or("0");
            let dir =
                std::env::temp_dir().join(format!("wprs-rs-img-ed-{}-{tag}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            if let Err(e) = std::fs::create_dir_all(&dir) {
                return json!({"error": e.to_string()});
            }
            let dir_str = dir.to_string_lossy().into_owned();
            let path = dir.join(format!("sample{ext}"));
            let Some(bytes) = decode_hex_arg(call) else {
                let _ = std::fs::remove_dir_all(&dir);
                return json!({"error": "image_no_editor"});
            };
            if std::fs::write(&path, &bytes).is_err() {
                let _ = std::fs::remove_dir_all(&dir);
                return json!({"error": "image_no_editor"});
            }
            let Ok(Some(info)) = wprs_media::image::getimagesize(&bytes) else {
                let _ = std::fs::remove_dir_all(&dir);
                return json!({"error": "image_no_editor"});
            };
            if !wprs_media::editor::supports_mime_type(info.mime) {
                let _ = std::fs::remove_dir_all(&dir);
                return json!({"error": "image_no_editor"});
            }
            let Ok(mut ed) = wprs_media::editor::Editor::load(&path, &bytes, info.mime) else {
                let _ = std::fs::remove_dir_all(&dir);
                return json!({"error": "image_no_editor"});
            };
            let mut op_out = Vec::new();
            for op in call["ops"].as_array().into_iter().flatten() {
                let v = match op["op"].as_str() {
                    Some("test") => json!(wprs_media::editor::Editor::test()),
                    Some("supports_mime_type") => {
                        let m = op["mime"].as_str().unwrap_or("");
                        json!(wprs_media::editor::supports_mime_type(m))
                    }
                    Some("get_default_quality") => {
                        let m = op["mime"].as_str().unwrap_or("");
                        json!(ed.get_default_quality(m))
                    }
                    Some("get_quality") => json!(ed.get_quality()),
                    Some("set_quality") => {
                        let q = op.get("quality").and_then(|v| v.as_i64());
                        match ed.set_quality(q) {
                            Ok(()) => json!(true),
                            Err(_) => json!({"error": "invalid_image_quality"}),
                        }
                    }
                    Some("get_extension") => {
                        let m = op.get("mime").and_then(|v| v.as_str());
                        match wprs_media::editor::Editor::get_extension(m) {
                            Some(e) => json!(e),
                            None => json!(false),
                        }
                    }
                    Some("get_mime_type") => {
                        let e = op.get("ext").and_then(|v| v.as_str());
                        match wprs_media::editor::Editor::get_mime_type(e) {
                            Some(m) => json!(m),
                            None => json!(false),
                        }
                    }
                    Some("get_output_format") => {
                        let f = op.get("filename").and_then(|v| v.as_str());
                        let m = op.get("mime").and_then(|v| v.as_str());
                        let (out_f, out_ext, out_mime) = ed.get_output_format(f, m);
                        json!([out_f, out_ext, out_mime])
                    }
                    Some("get_suffix") => match ed.get_suffix() {
                        Some(s) => json!(s),
                        None => json!(false),
                    },
                    Some("get_size") => json!({"width": ed.width(), "height": ed.height()}),
                    Some("update_size") => {
                        let w = op.get("width").and_then(|v| v.as_i64());
                        let h = op.get("height").and_then(|v| v.as_i64());
                        json!(ed.update_size(w, h))
                    }
                    Some("generate_filename") => {
                        let s = op.get("suffix").and_then(|v| v.as_str());
                        let e = op.get("ext").and_then(|v| v.as_str());
                        let generated = ed.generate_filename_with_options(s, None, e);
                        let base = generated
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        json!(base)
                    }
                    Some("resize") => {
                        let w = op.get("width").and_then(|v| v.as_i64()).unwrap_or(0);
                        let h = op.get("height").and_then(|v| v.as_i64()).unwrap_or(0);
                        let crop = wprs_media::editor::Crop::from_bool(
                            op.get("crop").and_then(|v| v.as_bool()).unwrap_or(false),
                        );
                        match ed.resize(w, h, crop) {
                            Ok(()) => {
                                json!({"ok": true, "width": ed.width(), "height": ed.height()})
                            }
                            Err(_) => json!({"error": true}),
                        }
                    }
                    Some("crop") => {
                        let sx = op["src_x"].as_i64().unwrap_or(0);
                        let sy = op["src_y"].as_i64().unwrap_or(0);
                        let sw = op["src_w"].as_i64().unwrap_or(0);
                        let sh = op["src_h"].as_i64().unwrap_or(0);
                        let dw = op.get("dst_w").and_then(|v| v.as_i64());
                        let dh = op.get("dst_h").and_then(|v| v.as_i64());
                        let abs = op.get("src_abs").and_then(|v| v.as_bool()).unwrap_or(false);
                        match ed.crop(sx, sy, sw, sh, dw, dh, abs) {
                            Ok(()) => {
                                json!({"ok": true, "width": ed.width(), "height": ed.height()})
                            }
                            Err(_) => json!({"error": true}),
                        }
                    }
                    Some("rotate") => {
                        let angle = op["angle"].as_i64().unwrap_or(0);
                        match ed.rotate(angle) {
                            Ok(()) => {
                                json!({"ok": true, "width": ed.width(), "height": ed.height()})
                            }
                            Err(_) => json!({"error": true}),
                        }
                    }
                    Some("flip") => {
                        let horz = op.get("horz").and_then(|v| v.as_bool()).unwrap_or(false);
                        let vert = op.get("vert").and_then(|v| v.as_bool()).unwrap_or(false);
                        ed.flip(horz, vert);
                        json!({"ok": true, "width": ed.width(), "height": ed.height()})
                    }
                    Some("make_subsize") => {
                        let sub = wprs_media::editor::SubSize {
                            name: String::new(),
                            width: op.get("width").and_then(|v| v.as_i64()).unwrap_or(0),
                            height: op.get("height").and_then(|v| v.as_i64()).unwrap_or(0),
                            crop: wprs_media::editor::Crop::from_bool(
                                op.get("crop").and_then(|v| v.as_bool()).unwrap_or(false),
                            ),
                        };
                        match ed.make_subsize(&sub) {
                            Ok(Some(saved)) => json!({
                                "file": String::from_utf8_lossy(&saved.file),
                                "width": saved.width,
                                "height": saved.height,
                                "mime-type": saved.mime,
                                "exists": saved.path.exists(),
                            }),
                            Ok(None) | Err(_) => json!({"error": true}),
                        }
                    }
                    Some("multi_resize") => {
                        let mut subs = Vec::new();
                        for (name, spec) in op["sizes"].as_object().into_iter().flatten() {
                            subs.push(wprs_media::editor::SubSize {
                                name: name.clone(),
                                width: spec.get("width").and_then(|v| v.as_i64()).unwrap_or(0),
                                height: spec.get("height").and_then(|v| v.as_i64()).unwrap_or(0),
                                crop: wprs_media::editor::Crop::from_bool(
                                    spec.get("crop").and_then(|v| v.as_bool()).unwrap_or(false),
                                ),
                            });
                        }
                        let mut map = serde_json::Map::new();
                        if let Ok(generated) = ed.multi_resize(&subs) {
                            for (name, saved) in generated {
                                map.insert(
                                    name,
                                    json!({
                                        "file": String::from_utf8_lossy(&saved.file),
                                        "width": saved.width,
                                        "height": saved.height,
                                        "mime-type": saved.mime,
                                        "exists": saved.path.exists(),
                                    }),
                                );
                            }
                        }
                        serde_json::Value::Object(map)
                    }
                    Some("save") => {
                        let dest = op
                            .get("dest")
                            .and_then(|v| v.as_str())
                            .map(|s| std::path::PathBuf::from(s.replace("<TMP>", &dir_str)));
                        let mime = op.get("mime").and_then(|v| v.as_str());
                        match ed.save_with_format(dest.as_deref(), mime) {
                            Ok(saved) => json!({
                                "path": saved.path.to_string_lossy().replace(&dir_str, "<TMP>"),
                                "file": String::from_utf8_lossy(&saved.file),
                                "width": saved.width,
                                "height": saved.height,
                                "mime-type": saved.mime,
                                "exists": saved.path.exists(),
                            }),
                            Err(_) => json!({"error": true}),
                        }
                    }
                    Some("stream") => {
                        let mime = op.get("mime").and_then(|v| v.as_str());
                        match ed.stream(mime) {
                            Ok((out_mime, streamed)) => {
                                match wprs_media::image::getimagesize(&streamed) {
                                    Ok(Some(sinfo)) => json!({
                                        "width": sinfo.width,
                                        "height": sinfo.height,
                                        "mime": out_mime,
                                    }),
                                    _ => json!({"error": true}),
                                }
                            }
                            Err(_) => json!({"error": true}),
                        }
                    }
                    _ => json!(null),
                };
                op_out.push(v);
            }
            let _ = std::fs::remove_dir_all(&dir);
            Ok(serde_json::Value::Array(op_out))
        }
        Some("image_to_edit_probe") => content_tags_image_to_edit_probe(ctx, call),
        Some("media_helpers_probe") => content_tags_media_helpers_probe(ctx, call),
        Some("adjacent_image_links_probe") => content_tags_adjacent_image_links_probe(ctx, call),
        Some("media_embedded_probe") => content_tags_media_embedded_probe(ctx, call),
        Some("post_galleries_probe") => content_tags_post_galleries_probe(ctx, call),
        Some("media_shortcodes_probe") => content_tags_media_shortcodes_probe(ctx, call),
        Some("playlist_probe") => content_tags_playlist_probe(ctx, call),
        Some("maybe_generate_metadata_probe") => {
            content_tags_maybe_generate_metadata_probe(ctx, call)
        }
        Some("media_misc_probe") => content_tags_media_misc_probe(ctx, call),
        _ => return json!({"error": "unknown call"}),
    };
    match result {
        Ok(value) => value,
        Err(error) => json!({"error": error}),
    }
}

fn content_tags_image_to_edit_probe(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    let dir = std::env::temp_dir().join(format!(
        "wprs-rs-img-edit-{}-{}",
        std::process::id(),
        call["tag"].as_str().unwrap_or("0")
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dir_str = dir.to_string_lossy().into_owned();
    if let Some(files) = call["files"].as_object() {
        for (name, hex_val) in files {
            let hex = hex_val.as_str().unwrap_or("");
            let bytes: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0))
                .collect();
            let dest = dir.join(name);
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
        }
    }
    if let Some(atts) = call.get("attachments") {
        let replaced = atts.to_string().replace("<TMP>", &dir_str);
        let parsed: serde_json::Value =
            serde_json::from_str(&replaced).map_err(|e| e.to_string())?;
        let seed_call = json!({"attachments": parsed});
        content_tags_seed(ctx, &seed_call)?;
    }
    let mut op_out = Vec::new();
    for op in call["ops"].as_array().into_iter().flatten() {
        let id = op["id"].as_i64().unwrap_or(0);
        let size = json_to_size_value(&op["size"], b"full");
        let v = match op["op"].as_str() {
            Some("_load_image_to_edit_path") => {
                match crate::admin::image_edit::_load_image_to_edit_path(ctx, id, &size)? {
                    Some(p) => json!(p.replace(&dir_str, "<TMP>")),
                    None => json!(false),
                }
            }
            Some("load_image_to_edit") => {
                let mime = op["mime"].as_str().unwrap_or("");
                match crate::admin::image_edit::load_image_to_edit(ctx, id, mime, &size)? {
                    Some(ed) => json!({"width": ed.width(), "height": ed.height()}),
                    None => json!(false),
                }
            }
            Some("_copy_image_file") => {
                match crate::admin::image_edit::_copy_image_file(ctx, id)? {
                    Some(p) => {
                        let p_str = p.to_string_lossy().into_owned();
                        let len = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                        json!({"path": p_str.replace(&dir_str, "<TMP>"), "size": len})
                    }
                    None => json!(false),
                }
            }
            _ => json!(null),
        };
        op_out.push(v);
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(serde_json::Value::Array(op_out))
}

fn content_tags_media_helpers_probe(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    if call.get("attachments").is_some() {
        content_tags_seed(ctx, call)?;
    }
    let extra_owned: Vec<(String, Vec<String>)> = call["taxonomies"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let name = t["name"].as_str().unwrap_or("").to_string();
            let objs = t["objects"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            (name, objs)
        })
        .collect();
    let extra_slices: Vec<(&str, Vec<&str>)> = extra_owned
        .iter()
        .map(|(n, objs)| (n.as_str(), objs.iter().map(String::as_str).collect()))
        .collect();
    let extra_taxonomies: Vec<(&str, &[&str])> = extra_slices
        .iter()
        .map(|(n, objs)| (*n, objs.as_slice()))
        .collect();

    let prefix = ctx.database.prefix().to_string();
    let parent_id = call["parent_id"].as_i64().unwrap_or(0);
    let mut db_ids: Vec<i64> = Vec::new();
    if parent_id > 0 {
        db_ids.push(parent_id);
        for ch in call["children"].as_array().into_iter().flatten() {
            if let Some(cid) = ch["id"].as_i64() {
                db_ids.push(cid);
            }
        }
        let id_list = db_ids
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!("DELETE FROM {prefix}posts WHERE ID IN ({id_list})"),
            )
            .map_err(|e| e.to_string())?;
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!(
                    "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({parent_id}, 1, '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', 'Parent post', '', 'publish', 'open', 'open', '', 'parent-post-{parent_id}', '', '', '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', 0, 'http://127.0.0.1/?p={parent_id}', 0, 'post', '', 0)"
                ),
            )
            .map_err(|e| e.to_string())?;
        for ch in call["children"].as_array().into_iter().flatten() {
            let cid = ch["id"].as_i64().unwrap_or(0);
            let ptype = ch["post_type"].as_str().unwrap_or("attachment");
            let status = if ptype == "attachment" {
                "inherit"
            } else {
                "publish"
            };
            let mime = ch["mime"].as_str().unwrap_or("");
            let menu_order = ch["menu_order"].as_i64().unwrap_or(0);
            ctx.database
                .query_rows(
                    &mut ctx.connection,
                    &format!(
                        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({cid}, 1, '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', 'Child {cid}', '', '{status}', 'open', 'closed', '', 'child-{cid}', '', '', '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', {parent_id}, 'http://127.0.0.1/?p={cid}', {menu_order}, '{ptype}', '{mime}', 0)"
                    ),
                )
                .map_err(|e| e.to_string())?;
        }
    }

    let mut op_out = Vec::new();
    for op in call["ops"].as_array().into_iter().flatten() {
        let v = match op["op"].as_str() {
            Some("wp_get_audio_extensions") => {
                let exts = wprs_theme::attachment::wp_get_audio_extensions(ctx)
                    .map_err(|e| e.to_string())?;
                json!(exts)
            }
            Some("wp_get_video_extensions") => {
                let exts = wprs_theme::attachment::wp_get_video_extensions(ctx)
                    .map_err(|e| e.to_string())?;
                json!(exts)
            }
            Some("wp_max_upload_size") => {
                let sz =
                    wprs_theme::attachment::wp_max_upload_size(ctx).map_err(|e| e.to_string())?;
                json!(sz)
            }
            Some("wp_get_attachment_id3_keys") => {
                let context = op["context"].as_str().unwrap_or("display");
                let keys = wprs_theme::attachment::wp_get_attachment_id3_keys(ctx, context)
                    .map_err(|e| e.to_string())?;
                let mut map = serde_json::Map::new();
                for (k, label) in keys {
                    map.insert(k.to_string(), json!(label));
                }
                serde_json::Value::Object(map)
            }
            Some("get_attachment_taxonomies") => {
                let taxes = if let Some(arr) = op.get("array").and_then(|v| v.as_object()) {
                    let id = arr.get("ID").and_then(|v| v.as_i64()).unwrap_or(0);
                    let mime = arr
                        .get("post_mime_type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    wprs_theme::attachment::get_attachment_taxonomies(
                        ctx,
                        id,
                        Some(mime),
                        &extra_taxonomies,
                    )
                    .map_err(|e| e.to_string())?
                } else {
                    let id = op["id"].as_i64().unwrap_or(0);
                    wprs_theme::attachment::get_attachment_taxonomies(
                        ctx,
                        id,
                        None,
                        &extra_taxonomies,
                    )
                    .map_err(|e| e.to_string())?
                };
                json!(taxes)
            }
            Some("get_attached_media") => {
                let media_type = op["type"].as_str().unwrap_or("");
                let post_id = op["post"].as_i64().unwrap_or(0);
                let rows = wprs_theme::attachment::get_attached_media(ctx, media_type, post_id)
                    .map_err(|e| e.to_string())?;
                let mapped: Vec<serde_json::Value> = rows
                    .iter()
                    .map(|row| {
                        let id = wprs_query::wp_query::post_id(row);
                        let mime = String::from_utf8_lossy(
                            wprs_query::wp_query::post_field(row, "post_mime_type").unwrap_or(b""),
                        )
                        .into_owned();
                        let menu_order: i64 = wprs_query::wp_query::post_field(row, "menu_order")
                            .and_then(|b| std::str::from_utf8(b).ok())
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0);
                        json!({
                            "key": id,
                            "id": id,
                            "mime": mime,
                            "menu_order": menu_order,
                        })
                    })
                    .collect();
                serde_json::Value::Array(mapped)
            }
            _ => json!(null),
        };
        op_out.push(v);
    }

    if !db_ids.is_empty() {
        let id_list = db_ids
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let _ = ctx.database.query_rows(
            &mut ctx.connection,
            &format!("DELETE FROM {prefix}posts WHERE ID IN ({id_list})"),
        );
    }
    Ok(serde_json::Value::Array(op_out))
}

fn content_tags_adjacent_image_links_probe(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    let prefix = ctx.database.prefix().to_string();
    let parent_id = call["parent_id"].as_i64().unwrap_or(0);
    let mut db_ids: Vec<i64> = Vec::new();
    if parent_id > 0 {
        db_ids.push(parent_id);
        for ch in call["children"].as_array().into_iter().flatten() {
            if let Some(cid) = ch["id"].as_i64() {
                db_ids.push(cid);
            }
        }
        let id_list = db_ids
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!("DELETE FROM {prefix}postmeta WHERE post_id IN ({id_list})"),
            )
            .map_err(|e| e.to_string())?;
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!("DELETE FROM {prefix}posts WHERE ID IN ({id_list})"),
            )
            .map_err(|e| e.to_string())?;
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!(
                    "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({parent_id}, 1, '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', 'Gallery Parent', '', 'publish', 'open', 'open', '', 'gallery-parent-{parent_id}', '', '', '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', 0, 'http://127.0.0.1/?p={parent_id}', 0, 'post', '', 0)"
                ),
            )
            .map_err(|e| e.to_string())?;
        for ch in call["children"].as_array().into_iter().flatten() {
            let cid = ch["id"].as_i64().unwrap_or(0);
            let ptype = ch["post_type"].as_str().unwrap_or("attachment");
            let status = if ptype == "attachment" {
                "inherit"
            } else {
                "publish"
            };
            let title = ch["title"].as_str().unwrap_or("");
            let mime = ch["mime"].as_str().unwrap_or("");
            let menu_order = ch["menu_order"].as_i64().unwrap_or(0);
            let file = ch["file"].as_str().unwrap_or("");
            let sql_esc = |s: &str| s.replace('\'', "''");
            ctx.database
                .query_rows(
                    &mut ctx.connection,
                    &format!(
                        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({cid}, 1, '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', '{}', '', '{status}', 'open', 'closed', '', 'adj-{cid}', '', '', '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', {parent_id}, 'http://127.0.0.1/wp-content/uploads/{}', {menu_order}, '{ptype}', '{}', 0)",
                        sql_esc(title),
                        sql_esc(file),
                        sql_esc(mime),
                    ),
                )
                .map_err(|e| e.to_string())?;
            if !file.is_empty() {
                ctx.database
                    .query_rows(
                        &mut ctx.connection,
                        &format!(
                            "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({cid}, '_wp_attached_file', '{}')",
                            sql_esc(file),
                        ),
                    )
                    .map_err(|e| e.to_string())?;
            }
            if let Some(meta_val) = ch.get("meta") {
                let encoded =
                    wprs_php::storage::encode_stored(&wprs_php::Value::from_json(meta_val.clone()))
                        .map_err(|e| e.to_string())?;
                let meta_str = String::from_utf8_lossy(&encoded);
                ctx.database
                    .query_rows(
                        &mut ctx.connection,
                        &format!(
                            "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({cid}, '_wp_attachment_metadata', '{}')",
                            sql_esc(&meta_str),
                        ),
                    )
                    .map_err(|e| e.to_string())?;
            }
            let _ = ctx.cache.delete(&wprs_php::Value::Int(cid), b"posts");
            ctx.cache
                .clean_meta_cache(wprs_query::cache::MetaGroup::Post, cid);
        }
        let _ = ctx.cache.delete(&wprs_php::Value::Int(parent_id), b"posts");
        ctx.cache
            .clean_meta_cache(wprs_query::cache::MetaGroup::Post, parent_id);
    }

    let parse_size = |v: Option<&serde_json::Value>| -> wprs_php::Value {
        match v {
            None | Some(serde_json::Value::Null) => wprs_php::Value::String(b"thumbnail".to_vec()),
            Some(serde_json::Value::String(s)) => wprs_php::Value::String(s.as_bytes().to_vec()),
            Some(serde_json::Value::Array(arr)) => {
                let mut php = wprs_php::PhpArray::new();
                for (i, item) in arr.iter().enumerate() {
                    php.insert(
                        wprs_php::Key::Int(i as i64),
                        wprs_php::Value::Int(item.as_i64().unwrap_or(0)),
                    );
                }
                wprs_php::Value::Array(php)
            }
            Some(serde_json::Value::Bool(b)) => wprs_php::Value::Bool(*b),
            _ => wprs_php::Value::String(b"thumbnail".to_vec()),
        }
    };
    let parse_text = |v: Option<&serde_json::Value>| -> wprs_php::Value {
        match v {
            None | Some(serde_json::Value::Null) => wprs_php::Value::Bool(false),
            Some(serde_json::Value::Bool(b)) => wprs_php::Value::Bool(*b),
            Some(serde_json::Value::String(s)) => wprs_php::Value::String(s.as_bytes().to_vec()),
            Some(serde_json::Value::Number(n)) => wprs_php::Value::Int(n.as_i64().unwrap_or(0)),
            _ => wprs_php::Value::Bool(false),
        }
    };

    let mut op_out = Vec::new();
    for op in call["ops"].as_array().into_iter().flatten() {
        let cur_id = op["current"].as_i64().unwrap_or(0);
        ctx.feed.post = if cur_id > 0 {
            wprs_theme::comments::get_post(ctx, cur_id).map_err(|e| e.to_string())?
        } else {
            None
        };
        let size = parse_size(op.get("size"));
        let text = parse_text(op.get("text"));
        let html = match op["op"].as_str() {
            Some("get_adjacent_image_link") => {
                let prev = op["prev"].as_bool().unwrap_or(true);
                wprs_theme::attachment::get_adjacent_image_link(ctx, prev, &size, &text)
                    .map_err(|e| e.to_string())?
            }
            Some("adjacent_image_link") => {
                let prev = op["prev"].as_bool().unwrap_or(true);
                wprs_theme::classic::ob_start(ctx);
                wprs_theme::attachment::adjacent_image_link(ctx, prev, &size, &text)
                    .map_err(|e| e.to_string())?;
                wprs_theme::classic::ob_get_clean(ctx).unwrap_or_default()
            }
            Some("get_previous_image_link") => {
                wprs_theme::attachment::get_previous_image_link(ctx, &size, &text)
                    .map_err(|e| e.to_string())?
            }
            Some("previous_image_link") => {
                wprs_theme::classic::ob_start(ctx);
                wprs_theme::attachment::previous_image_link(ctx, &size, &text)
                    .map_err(|e| e.to_string())?;
                wprs_theme::classic::ob_get_clean(ctx).unwrap_or_default()
            }
            Some("get_next_image_link") => {
                wprs_theme::attachment::get_next_image_link(ctx, &size, &text)
                    .map_err(|e| e.to_string())?
            }
            Some("next_image_link") => {
                wprs_theme::classic::ob_start(ctx);
                wprs_theme::attachment::next_image_link(ctx, &size, &text)
                    .map_err(|e| e.to_string())?;
                wprs_theme::classic::ob_get_clean(ctx).unwrap_or_default()
            }
            _ => Vec::new(),
        };
        op_out.push(json!(String::from_utf8_lossy(&html)));
    }
    ctx.feed.post = None;

    if !db_ids.is_empty() {
        let id_list = db_ids
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let _ = ctx.database.query_rows(
            &mut ctx.connection,
            &format!("DELETE FROM {prefix}postmeta WHERE post_id IN ({id_list})"),
        );
        let _ = ctx.database.query_rows(
            &mut ctx.connection,
            &format!("DELETE FROM {prefix}posts WHERE ID IN ({id_list})"),
        );
        for did in &db_ids {
            let _ = ctx.cache.delete(&wprs_php::Value::Int(*did), b"posts");
            ctx.cache
                .clean_meta_cache(wprs_query::cache::MetaGroup::Post, *did);
        }
    }
    Ok(serde_json::Value::Array(op_out))
}

fn content_tags_media_embedded_probe(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    let mut op_out = Vec::new();
    for op in call["ops"].as_array().into_iter().flatten() {
        let content = op["content"].as_str().unwrap_or("");
        let single_owned: Vec<String>;
        let types_vec: Option<Vec<&str>> = match op.get("types") {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(s)) => {
                if s.is_empty() {
                    None
                } else {
                    single_owned = vec![s.clone()];
                    Some(single_owned.iter().map(String::as_str).collect())
                }
            }
            Some(serde_json::Value::Array(arr)) => {
                let strs: Vec<&str> = arr.iter().filter_map(|v| v.as_str()).collect();
                Some(strs)
            }
            _ => None,
        };
        let found = wprs_theme::attachment::get_media_embedded_in_content(
            ctx,
            content.as_bytes(),
            types_vec.as_deref(),
        )
        .map_err(|e| e.to_string())?;
        let strings: Vec<String> = found
            .into_iter()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .collect();
        op_out.push(json!(strings));
    }
    Ok(serde_json::Value::Array(op_out))
}

fn php_value_to_json(val: &wprs_php::Value) -> serde_json::Value {
    match val {
        wprs_php::Value::Null => serde_json::Value::Null,
        wprs_php::Value::Bool(b) => serde_json::Value::Bool(*b),
        wprs_php::Value::Int(n) => json!(n),
        wprs_php::Value::Float(f) => json!(f),
        wprs_php::Value::String(s) => json!(String::from_utf8_lossy(s).into_owned()),
        wprs_php::Value::Array(arr) => {
            let is_list = arr
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, wprs_php::Key::Int(n) if *n == i as i64));
            if is_list {
                serde_json::Value::Array(arr.iter().map(|(_, v)| php_value_to_json(v)).collect())
            } else {
                let mut map = serde_json::Map::new();
                for (k, v) in arr.iter() {
                    let ks = match k {
                        wprs_php::Key::Int(n) => n.to_string(),
                        wprs_php::Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    };
                    map.insert(ks, php_value_to_json(v));
                }
                serde_json::Value::Object(map)
            }
        }
        wprs_php::Value::Object { .. } => serde_json::Value::Null,
    }
}

fn content_tags_post_galleries_probe(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    let prefix = ctx.database.prefix().to_string();
    let sql_esc = |s: &str| s.replace('\'', "''");
    let mut db_ids: Vec<i64> = Vec::new();
    for att in call["attachments"].as_array().into_iter().flatten() {
        if let Some(id) = att["id"].as_i64() {
            db_ids.push(id);
        }
    }
    for post in call["posts"].as_array().into_iter().flatten() {
        if let Some(id) = post["id"].as_i64() {
            db_ids.push(id);
        }
    }
    let id_list = db_ids
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    if !db_ids.is_empty() {
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!("DELETE FROM {prefix}postmeta WHERE post_id IN ({id_list})"),
            )
            .map_err(|e| e.to_string())?;
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!("DELETE FROM {prefix}posts WHERE ID IN ({id_list})"),
            )
            .map_err(|e| e.to_string())?;
        for att in call["attachments"].as_array().into_iter().flatten() {
            let id = att["id"].as_i64().unwrap_or(0);
            let parent = att["parent"].as_i64().unwrap_or(0);
            let title = att["title"].as_str().unwrap_or("");
            let file = att["file"].as_str().unwrap_or("");
            let menu_order = att["menu_order"].as_i64().unwrap_or(0);
            ctx.database
                .query_rows(
                    &mut ctx.connection,
                    &format!(
                        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({id}, 1, '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', '{}', '', 'inherit', 'open', 'closed', '', 'gal-att-{id}', '', '', '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', {parent}, 'http://127.0.0.1/wp-content/uploads/{}', {menu_order}, 'attachment', 'image/jpeg', 0)",
                        sql_esc(title),
                        sql_esc(file),
                    ),
                )
                .map_err(|e| e.to_string())?;
            if !file.is_empty() {
                ctx.database
                    .query_rows(
                        &mut ctx.connection,
                        &format!(
                            "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({id}, '_wp_attached_file', '{}')",
                            sql_esc(file),
                        ),
                    )
                    .map_err(|e| e.to_string())?;
            }
            if let Some(meta_val) = att.get("meta") {
                let encoded =
                    wprs_php::storage::encode_stored(&wprs_php::Value::from_json(meta_val.clone()))
                        .map_err(|e| e.to_string())?;
                let meta_str = String::from_utf8_lossy(&encoded);
                ctx.database
                    .query_rows(
                        &mut ctx.connection,
                        &format!(
                            "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({id}, '_wp_attachment_metadata', '{}')",
                            sql_esc(&meta_str),
                        ),
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        for post in call["posts"].as_array().into_iter().flatten() {
            let id = post["id"].as_i64().unwrap_or(0);
            let title = post["title"].as_str().unwrap_or("");
            let content = post["content"].as_str().unwrap_or("");
            ctx.database
                .query_rows(
                    &mut ctx.connection,
                    &format!(
                        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({id}, 1, '2020-01-15 10:00:00', '2020-01-15 10:00:00', '{}', '{}', '', 'publish', 'open', 'open', '', 'gal-post-{id}', '', '', '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', 0, 'http://127.0.0.1/?p={id}', 0, 'post', '', 0)",
                        sql_esc(content),
                        sql_esc(title),
                    ),
                )
                .map_err(|e| e.to_string())?;
        }
        for did in &db_ids {
            ctx.cache
                .clean_meta_cache(wprs_query::cache::MetaGroup::Post, *did);
        }
    }

    let mut op_out = Vec::new();
    for op in call["ops"].as_array().into_iter().flatten() {
        let fn_name = op["fn"].as_str().unwrap_or("");
        let post_id = op["post_id"].as_i64().unwrap_or(0);
        let html = op["html"].as_bool().unwrap_or(true);
        let val = match fn_name {
            "get_post_galleries" => {
                let res = wprs_theme::gallery_shortcode::get_post_galleries(ctx, post_id, html)
                    .map_err(|e| e.to_string())?;
                serde_json::Value::Array(res.iter().map(php_value_to_json).collect())
            }
            "get_post_gallery" => {
                let res = wprs_theme::gallery_shortcode::get_post_gallery(ctx, post_id, html)
                    .map_err(|e| e.to_string())?;
                php_value_to_json(&res)
            }
            "get_post_galleries_images" => {
                let res = wprs_theme::gallery_shortcode::get_post_galleries_images(ctx, post_id)
                    .map_err(|e| e.to_string())?;
                let arr: Vec<Vec<String>> = res
                    .into_iter()
                    .map(|g| {
                        g.into_iter()
                            .map(|b| String::from_utf8_lossy(&b).into_owned())
                            .collect()
                    })
                    .collect();
                json!(arr)
            }
            "get_post_gallery_images" => {
                let res = wprs_theme::gallery_shortcode::get_post_gallery_images(ctx, post_id)
                    .map_err(|e| e.to_string())?;
                let arr: Vec<String> = res
                    .into_iter()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .collect();
                json!(arr)
            }
            "gallery_shortcode" => {
                let mut attr = wprs_php::PhpArray::new();
                if let Some(obj) = op["attr"].as_object() {
                    for (k, v) in obj {
                        attr.insert(
                            wprs_php::Key::from_bytes(k.as_bytes().to_vec()),
                            wprs_php::Value::from_json(v.clone()),
                        );
                    }
                }
                wprs_feeds::FeedContext::feed_state(ctx)
                    .shortcodes
                    .gallery_instance += 1;
                let instance = wprs_feeds::FeedContext::feed_state(ctx)
                    .shortcodes
                    .gallery_instance;
                let rendered = wprs_theme::gallery_shortcode::render(ctx, &attr, instance)
                    .map_err(|e| e.to_string())?;
                json!(String::from_utf8_lossy(&rendered).into_owned())
            }
            _ => json!(null),
        };
        op_out.push(val);
    }

    if !db_ids.is_empty() {
        let _ = ctx.database.query_rows(
            &mut ctx.connection,
            &format!("DELETE FROM {prefix}postmeta WHERE post_id IN ({id_list})"),
        );
        let _ = ctx.database.query_rows(
            &mut ctx.connection,
            &format!("DELETE FROM {prefix}posts WHERE ID IN ({id_list})"),
        );
        for did in &db_ids {
            ctx.cache
                .clean_meta_cache(wprs_query::cache::MetaGroup::Post, *did);
        }
    }
    Ok(serde_json::Value::Array(op_out))
}

fn content_tags_media_shortcodes_probe(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    let mut op_out = Vec::new();
    for op in call["ops"].as_array().into_iter().flatten() {
        let fn_name = op["fn"].as_str().unwrap_or("");
        let mut attr = wprs_php::PhpArray::new();
        if let Some(obj) = op["attr"].as_object() {
            for (k, v) in obj {
                attr.insert(
                    wprs_php::Key::from_bytes(k.as_bytes().to_vec()),
                    wprs_php::Value::from_json(v.clone()),
                );
            }
        }
        let val = match fn_name {
            "wp_mediaelement_fallback" => {
                let url = op["url"].as_str().unwrap_or("");
                let out =
                    wprs_feeds::content::shortcodes::wp_mediaelement_fallback(ctx, url.as_bytes())
                        .map_err(|e| e.to_string())?;
                json!(String::from_utf8_lossy(&out).into_owned())
            }
            "img_caption_shortcode" => {
                let content = op["content"].as_str().unwrap_or("");
                let out = wprs_feeds::content::shortcodes::img_caption_shortcode(
                    ctx,
                    attr,
                    content.as_bytes(),
                )
                .map_err(|e| e.to_string())?;
                json!(String::from_utf8_lossy(&out).into_owned())
            }
            "wp_audio_shortcode" => {
                let out = wprs_feeds::content::shortcodes::wp_audio_shortcode(ctx, &attr)
                    .map_err(|e| e.to_string())?;
                match out {
                    Some(b) => json!(String::from_utf8_lossy(&b).into_owned()),
                    None => serde_json::Value::Null,
                }
            }
            "wp_video_shortcode" => {
                let out = wprs_feeds::content::shortcodes::wp_video_shortcode(ctx, &attr)
                    .map_err(|e| e.to_string())?;
                match out {
                    Some(b) => json!(String::from_utf8_lossy(&b).into_owned()),
                    None => serde_json::Value::Null,
                }
            }
            _ => json!(null),
        };
        op_out.push(val);
    }
    Ok(serde_json::Value::Array(op_out))
}

fn content_tags_playlist_probe(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    let prefix = ctx.database.prefix().to_string();
    let sql_esc = |s: &str| s.replace('\\', "\\\\").replace('\'', "''");
    let mut db_ids: Vec<i64> = Vec::new();
    for att in call["attachments"].as_array().into_iter().flatten() {
        if let Some(id) = att["id"].as_i64() {
            db_ids.push(id);
        }
    }
    for post in call["posts"].as_array().into_iter().flatten() {
        if let Some(id) = post["id"].as_i64() {
            db_ids.push(id);
        }
    }
    let id_list = db_ids
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    if !db_ids.is_empty() {
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!("DELETE FROM {prefix}postmeta WHERE post_id IN ({id_list})"),
            )
            .map_err(|e| e.to_string())?;
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!("DELETE FROM {prefix}posts WHERE ID IN ({id_list})"),
            )
            .map_err(|e| e.to_string())?;
        for att in call["attachments"].as_array().into_iter().flatten() {
            let id = att["id"].as_i64().unwrap_or(0);
            let parent = att["parent"].as_i64().unwrap_or(0);
            let title = att["title"].as_str().unwrap_or("");
            let excerpt = att["excerpt"].as_str().unwrap_or("");
            let content = att["content"].as_str().unwrap_or("");
            let file = att["file"].as_str().unwrap_or("");
            let mime = att["mime"].as_str().unwrap_or("audio/mpeg");
            let menu_order = att["menu_order"].as_i64().unwrap_or(0);
            ctx.database
                .query_rows(
                    &mut ctx.connection,
                    &format!(
                        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({id}, 1, '2020-01-15 10:00:00', '2020-01-15 10:00:00', '{}', '{}', '{}', 'inherit', 'open', 'closed', '', 'pl-att-{id}', '', '', '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', {parent}, 'http://127.0.0.1/wp-content/uploads/{}', {menu_order}, 'attachment', '{}', 0)",
                        sql_esc(content),
                        sql_esc(title),
                        sql_esc(excerpt),
                        sql_esc(file),
                        sql_esc(mime),
                    ),
                )
                .map_err(|e| e.to_string())?;
            if !file.is_empty() {
                ctx.database
                    .query_rows(
                        &mut ctx.connection,
                        &format!(
                            "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({id}, '_wp_attached_file', '{}')",
                            sql_esc(file),
                        ),
                    )
                    .map_err(|e| e.to_string())?;
            }
            if let Some(meta_val) = att.get("meta") {
                let encoded =
                    wprs_php::storage::encode_stored(&wprs_php::Value::from_json(meta_val.clone()))
                        .map_err(|e| e.to_string())?;
                let meta_str = String::from_utf8_lossy(&encoded);
                ctx.database
                    .query_rows(
                        &mut ctx.connection,
                        &format!(
                            "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({id}, '_wp_attachment_metadata', '{}')",
                            sql_esc(&meta_str),
                        ),
                    )
                    .map_err(|e| e.to_string())?;
            }
            if let Some(thumb_id) = att["thumb_id"].as_i64()
                && thumb_id != 0
            {
                ctx.database
                    .query_rows(
                        &mut ctx.connection,
                        &format!(
                            "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({id}, '_thumbnail_id', '{thumb_id}')"
                        ),
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        for post in call["posts"].as_array().into_iter().flatten() {
            let id = post["id"].as_i64().unwrap_or(0);
            let title = post["title"].as_str().unwrap_or("");
            let content = post["content"].as_str().unwrap_or("");
            ctx.database
                .query_rows(
                    &mut ctx.connection,
                    &format!(
                        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({id}, 1, '2020-01-15 10:00:00', '2020-01-15 10:00:00', '{}', '{}', '', 'publish', 'open', 'open', '', 'pl-post-{id}', '', '', '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', 0, 'http://127.0.0.1/?p={id}', 0, 'post', '', 0)",
                        sql_esc(content),
                        sql_esc(title),
                    ),
                )
                .map_err(|e| e.to_string())?;
        }
        for did in &db_ids {
            ctx.cache
                .clean_meta_cache(wprs_query::cache::MetaGroup::Post, *did);
        }
    }

    let mut op_out = Vec::new();
    for op in call["ops"].as_array().into_iter().flatten() {
        let fn_name = op["fn"].as_str().unwrap_or("");
        let val = match fn_name {
            "wp_underscore_playlist_templates" => {
                json!(wprs_theme::playlist_shortcode::wp_underscore_playlist_templates())
            }
            "wp_playlist_scripts" => {
                let kind = op["type"].as_str().unwrap_or("audio");
                wprs_theme::playlist_shortcode::wp_playlist_scripts(ctx, kind);
                let style_enqueued = ctx
                    .render
                    .enqueued_styles
                    .iter()
                    .any(|h| h == "wp-mediaelement");
                let script_enqueued = ctx
                    .theme
                    .enqueued_scripts
                    .iter()
                    .any(|h| h == "wp-playlist");
                let templates = wprs_theme::playlist_shortcode::templates_loaded(ctx);
                json!({
                    "style_enqueued": style_enqueued,
                    "script_enqueued": script_enqueued,
                    "wp_footer_has": templates,
                    "admin_footer_has": templates,
                })
            }
            "wp_playlist_shortcode" => {
                let mut attr = wprs_php::PhpArray::new();
                if let Some(obj) = op["attr"].as_object() {
                    for (k, v) in obj {
                        attr.insert(
                            wprs_php::Key::from_bytes(k.as_bytes().to_vec()),
                            wprs_php::Value::from_json(v.clone()),
                        );
                    }
                }
                let prev_query = ctx.feed.wp_query.clone();
                if op["is_feed"].as_bool() == Some(true) {
                    let mut q = wprs_query::wp_query::WpQuery::default();
                    q.flags.is_feed = true;
                    ctx.feed.wp_query = Some(Arc::new(q));
                }
                let res = wprs_theme::playlist_shortcode::wp_playlist_shortcode(ctx, &attr)
                    .map_err(|e| e.to_string());
                ctx.feed.wp_query = prev_query;
                let rendered = res?;
                json!(String::from_utf8_lossy(&rendered).into_owned())
            }
            _ => json!(null),
        };
        op_out.push(val);
    }

    if !db_ids.is_empty() {
        let _ = ctx.database.query_rows(
            &mut ctx.connection,
            &format!("DELETE FROM {prefix}postmeta WHERE post_id IN ({id_list})"),
        );
        let _ = ctx.database.query_rows(
            &mut ctx.connection,
            &format!("DELETE FROM {prefix}posts WHERE ID IN ({id_list})"),
        );
        for did in &db_ids {
            ctx.cache
                .clean_meta_cache(wprs_query::cache::MetaGroup::Post, *did);
        }
    }
    Ok(serde_json::Value::Array(op_out))
}

fn content_tags_media_misc_probe(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    let mut op_out = Vec::new();
    for op in call["ops"].as_array().into_iter().flatten() {
        let val = match op["fn"].as_str().unwrap_or("") {
            "wp_get_chromium_major_version" => {
                let prev_ua = ctx.user_agent.clone();
                ctx.user_agent = op["ua"].as_str().map(|s| s.as_bytes().to_vec());
                let res = crate::admin::cross_origin::chromium_major_version(ctx);
                ctx.user_agent = prev_ua;
                match res {
                    Some(v) => json!(v),
                    None => json!(null),
                }
            }
            "wp_add_crossorigin_attributes" => {
                let site_url = crate::login::site_url(ctx, "", None)?;
                let html = op["html"].as_str().unwrap_or("");
                let out = crate::admin::cross_origin::add_crossorigin_attributes(
                    &site_url,
                    html.as_bytes(),
                );
                json!(String::from_utf8_lossy(&out).into_owned())
            }
            "wp_set_client_side_media_processing_flag" => {
                let prev_host = ctx.request_host.clone();
                let prev_ua = ctx.user_agent.clone();
                ctx.request_host = op["host"]
                    .as_str()
                    .unwrap_or("127.0.0.1:8081")
                    .as_bytes()
                    .to_vec();
                ctx.user_agent = op["ua"].as_str().map(|s| s.as_bytes().to_vec());
                let mut scripts =
                    wprs_scripts::Dependencies::new(wprs_scripts::Kind::Scripts, "", "7.1.4", &[]);
                scripts.add(wprs_scripts::Dependency::new(
                    "wp-block-editor",
                    Some("/wp-includes/js/dist/block-editor.min.js"),
                    &[],
                    wprs_scripts::Ver::Default,
                    false,
                ));
                crate::admin::cross_origin::set_client_side_media_processing_flag(
                    ctx,
                    &mut scripts,
                );
                ctx.request_host = prev_host;
                ctx.user_agent = prev_ua;
                let before = scripts
                    .get("wp-block-editor")
                    .map(|d| d.before.clone())
                    .unwrap_or_default();
                json!(before)
            }
            "wp_start_cross_origin_isolation_output_buffer" => {
                let prev_ua = ctx.user_agent.clone();
                ctx.user_agent = op["ua"].as_str().map(|s| s.as_bytes().to_vec());
                let site_url = crate::login::site_url(ctx, "", None)?;
                let html = op["html"].as_str().unwrap_or("");
                let (header, out) =
                    crate::admin::cross_origin::apply_cross_origin_isolation_output_buffer(
                        ctx,
                        &site_url,
                        html.as_bytes(),
                    );
                ctx.user_agent = prev_ua;
                json!({
                    "started": header.is_some(),
                    "html": String::from_utf8_lossy(&out).into_owned(),
                })
            }
            "wp_show_heic_upload_error" => {
                wprs_media::editor::wp_show_heic_upload_error(op["settings"].clone())
            }
            "wpview_media_sandbox_styles" => {
                let styles = crate::admin::cross_origin::wpview_media_sandbox_styles(ctx)?;
                json!(styles)
            }
            "wp_get_media_creation_timestamp" => {
                let meta = wprs_php::Value::from_json(op["metadata"].clone());
                match crate::admin::media::wp_get_media_creation_timestamp(&meta) {
                    Some(ts) => json!(ts),
                    None => json!(false),
                }
            }
            "wp_add_id3_tag_data" => {
                let mut meta = match wprs_php::Value::from_json(op["metadata"].clone()) {
                    wprs_php::Value::Array(arr) => arr,
                    _ => wprs_php::PhpArray::new(),
                };
                let data = wprs_php::Value::from_json(op["data"].clone());
                crate::admin::media::wp_add_id3_tag_data(ctx, &mut meta, &data)?;
                php_value_to_json(&wprs_php::Value::Array(meta))
            }
            "wp_read_video_metadata" => {
                let path = std::path::Path::new(op["path"].as_str().unwrap_or(""));
                match crate::admin::media::wp_read_video_metadata(ctx, path)? {
                    Some(meta) => php_value_to_json(&wprs_php::Value::Array(meta)),
                    None => json!(false),
                }
            }
            "_cleanup_image_add_caption" => {
                let text = op["text"].as_str().unwrap_or("");
                json!(crate::admin::media::_cleanup_image_add_caption(text))
            }
            "image_add_caption" => {
                let html = op["html"].as_str().unwrap_or("");
                let id = op["id"].as_i64().unwrap_or(0);
                let caption = op["caption"].as_str().unwrap_or("");
                let title = op["title"].as_str().unwrap_or("");
                let align = op["align"].as_str().unwrap_or("");
                let url = op["url"].as_str().unwrap_or("");
                let size = wprs_php::Value::from_json(
                    op.get("size").cloned().unwrap_or_else(|| json!("medium")),
                );
                let alt = op["alt"].as_str().unwrap_or("");
                json!(crate::admin::media::image_add_caption(
                    ctx, html, id, caption, title, align, url, &size, alt
                )?)
            }
            "get_image_send_to_editor" => {
                let id = op["id"].as_i64().unwrap_or(0);
                let caption = op["caption"].as_str().unwrap_or("");
                let title = op["title"].as_str().unwrap_or("");
                let align = op["align"].as_str().unwrap_or("");
                let url = op["url"].as_str().unwrap_or("");
                let rel = wprs_php::Value::from_json(
                    op.get("rel").cloned().unwrap_or_else(|| json!(false)),
                );
                let size = wprs_php::Value::from_json(
                    op.get("size").cloned().unwrap_or_else(|| json!("medium")),
                );
                let alt = op["alt"].as_str().unwrap_or("");
                json!(crate::admin::media::get_image_send_to_editor(
                    ctx, id, caption, title, align, url, &rel, &size, alt
                )?)
            }
            "image_media_send_to_editor" => {
                let html = op["html"].as_str().unwrap_or("");
                let id = op["id"].as_i64().unwrap_or(0);
                let attachment = match wprs_php::Value::from_json(
                    op.get("attachment").cloned().unwrap_or_else(|| json!({})),
                ) {
                    wprs_php::Value::Array(arr) => arr,
                    _ => wprs_php::PhpArray::new(),
                };
                json!(crate::admin::media::image_media_send_to_editor(
                    ctx,
                    html,
                    id,
                    &attachment
                )?)
            }
            "media_send_to_editor" => {
                let html = op["html"].as_str().unwrap_or("");
                json!(crate::admin::media::media_send_to_editor(html))
            }
            _ => json!(null),
        };
        op_out.push(val);
    }
    Ok(serde_json::Value::Array(op_out))
}

fn content_tags_maybe_generate_metadata_probe(
    ctx: &mut Ctx,
    call: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    let dir = std::env::temp_dir().join(format!(
        "wprs-rs-maybe-gen-{}-{}",
        std::process::id(),
        call["tag"].as_str().unwrap_or("0")
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("uploads")).map_err(|e| e.to_string())?;
    let dir_str = dir.to_string_lossy().into_owned();
    let hex = call["png_hex"].as_str().unwrap_or("");
    let png_bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0))
        .collect();
    let valid_file = dir.join("photo.png");
    std::fs::write(&valid_file, &png_bytes).map_err(|e| e.to_string())?;
    let valid_str = valid_file.to_string_lossy().into_owned();
    let missing_str = dir.join("missing.png").to_string_lossy().into_owned();

    let prefix = ctx.database.prefix().to_string();
    let ids: [i64; 5] = [9251, 9252, 9253, 9254, 9255];
    let id_list = "9251,9252,9253,9254,9255";
    let cleanup = |ctx: &mut Ctx| {
        let _ = ctx.database.query_rows(
            &mut ctx.connection,
            &format!("DELETE FROM {prefix}posts WHERE ID IN ({id_list})"),
        );
        let _ = ctx.database.query_rows(
            &mut ctx.connection,
            &format!("DELETE FROM {prefix}postmeta WHERE post_id IN ({id_list})"),
        );
        for id in ids {
            let _ = wprs_options::transients::delete(ctx, &format!("wp_generating_att_{id}"));
        }
    };
    cleanup(ctx);

    let esc = |s: &str| String::from_utf8_lossy(&wprs_db::esc_sql(s.as_bytes())).into_owned();
    for id in ids {
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!(
                    "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({id}, 1, '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', 'Maybe gen {id}', '', 'inherit', 'open', 'closed', '', 'maybe-gen-{id}', '', '', '2020-01-15 10:00:00', '2020-01-15 10:00:00', '', 0, 'http://127.0.0.1/?attachment_id={id}', 0, 'attachment', 'image/png', 0)"
                ),
            )
            .map_err(|e| e.to_string())?;
    }
    let insert_meta = |ctx: &mut Ctx,
                       id: i64,
                       k: &str,
                       v: &str|
     -> std::result::Result<(), String> {
        ctx.database
            .query_rows(
                &mut ctx.connection,
                &format!(
                    "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({id}, '{}', '{}')",
                    esc(k),
                    esc(v)
                ),
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    };
    insert_meta(ctx, 9251, "_wp_attached_file", &valid_str)?;
    insert_meta(ctx, 9252, "_wp_attached_file", &valid_str)?;
    let existing_val =
        wprs_php::Value::from_json(json!({"width": 11, "height": 22, "file": "existing.png"}));
    let existing_enc = String::from_utf8_lossy(
        &wprs_php::encode_stored(&existing_val).map_err(|e| e.to_string())?,
    )
    .into_owned();
    insert_meta(ctx, 9252, "_wp_attachment_metadata", &existing_enc)?;
    insert_meta(ctx, 9253, "_wp_attached_file", &valid_str)?;
    insert_meta(ctx, 9253, "_wp_attachment_metadata", "")?;
    insert_meta(ctx, 9254, "_wp_attached_file", &missing_str)?;
    insert_meta(ctx, 9255, "_wp_attached_file", &valid_str)?;
    wprs_options::transients::set(
        ctx,
        "wp_generating_att_9255",
        wprs_php::Value::String(valid_str.as_bytes().to_vec()),
        &wprs_php::Value::Int(0),
    )
    .map_err(|e| e.to_string())?;

    let _ = wprs_rest::media_writes::wp_maybe_generate_attachment_metadata(ctx, 0)
        .map_err(|e| e.to_string())?;
    let mut probe_out = Vec::new();
    for id in ids {
        let _ = wprs_rest::media_writes::wp_maybe_generate_attachment_metadata(ctx, id)
            .map_err(|e| e.to_string())?;
        ctx.cache.flush();
        let meta_row = ctx
            .database
            .query_column(
                &mut ctx.connection,
                &format!(
                    "SELECT meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = '_wp_attachment_metadata' ORDER BY meta_id ASC LIMIT 1"
                ),
            )
            .map_err(|e| e.to_string())?
            .into_iter()
            .next();
        let meta_json = match meta_row {
            None => json!(false),
            Some(bytes) => match wprs_php::storage::decode_stored(&bytes) {
                wprs_php::Value::Array(arr) => {
                    let w = arr
                        .get(&wprs_php::Key::from_bytes(b"width".to_vec()))
                        .and_then(|v| match v {
                            wprs_php::Value::Int(n) => Some(*n),
                            _ => None,
                        });
                    let h = arr
                        .get(&wprs_php::Key::from_bytes(b"height".to_vec()))
                        .and_then(|v| match v {
                            wprs_php::Value::Int(n) => Some(*n),
                            _ => None,
                        });
                    let f = arr
                        .get(&wprs_php::Key::from_bytes(b"file".to_vec()))
                        .and_then(|v| match v {
                            wprs_php::Value::String(s) => {
                                Some(String::from_utf8_lossy(s).replace(&dir_str, "<TMP>"))
                            }
                            _ => None,
                        });
                    json!({"width": w, "height": h, "file": f})
                }
                _ => json!(false),
            },
        };
        let lock_set = wprs_options::transients::get(ctx, &format!("wp_generating_att_{id}"))
            .map_err(|e| e.to_string())?
            .to_bool();
        probe_out.push(json!({
            "id": id,
            "meta": meta_json,
            "lock_set": lock_set,
        }));
    }

    cleanup(ctx);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(serde_json::Value::Array(probe_out))
}

/// `date-query-check`: each case builds `new WP_Date_Query( $date_query,
/// $column )` and records its SQL, the `doing_it_wrong_run` notices, the IDs
/// the SQL selects from the temporary tables and, for post columns, the
/// request and posts of a WP_Query given the same `date_query`.
fn date_query_check(
    database: &Arc<wprs_db::Database>,
    input: &serde_json::Value,
) -> Result<serde_json::Value> {
    use std::sync::Mutex;
    use wprs_php::{Key, PhpArray, Value};
    let mut ctx = tooling_ctx(database)?;
    let prefix = database.prefix().to_string();
    for statement in input["setup"].as_array().into_iter().flatten() {
        let sql = statement
            .as_str()
            .unwrap_or_default()
            .replace("{prefix}", &prefix);
        database.query_rows(&mut ctx.connection, &sql)?;
    }
    let mut out = Vec::new();
    for case in input["cases"].as_array().into_iter().flatten() {
        let notices: Arc<Mutex<Vec<serde_json::Value>>> = Arc::default();
        let mut hooks = wprs_hooks::Registry::<Ctx>::default();
        let sink = Arc::clone(&notices);
        hooks.add(
            "doing_it_wrong_run",
            "wprs_date_query_check_notices",
            10,
            wprs_hooks::Callback {
                function: Arc::new(move |_, args: &[Value]| {
                    if let Ok(mut list) = sink.lock() {
                        list.push(serde_json::Value::Array(
                            args.iter().map(php_json).collect(),
                        ));
                    }
                    Value::Null
                }),
                accepted_args: 3,
            },
        );
        for (name, value) in case["options"].as_object().into_iter().flatten() {
            let value = Value::from_json(value.clone());
            hooks.add(
                &format!("pre_option_{name}"),
                "wprs_date_query_check_option",
                10,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, _: &[Value]| value.clone()),
                    accepted_args: 1,
                },
            );
        }
        ctx.hooks = wprs_hooks::Hooks::new(Arc::new(hooks));
        ctx.cache = Default::default();
        let column = case["column"].as_str().unwrap_or("post_date");
        let date_query = Value::from_json(case["date_query"].clone());
        let mut row = serde_json::Map::new();
        row.insert("id".into(), case["id"].clone());
        let built = wprs_query::date_query::DateQuery::new(&mut ctx, &date_query, column)
            .and_then(|query| query.get_sql(&mut ctx));
        match built {
            Ok(sql) => {
                let (table, id) = match column {
                    "comment_date" => ("comments", "comment_ID"),
                    "user_registered" => ("users", "ID"),
                    _ => ("posts", "ID"),
                };
                let select =
                    format!("SELECT {id} FROM {prefix}{table} WHERE 1=1 {sql} ORDER BY {id}");
                row.insert(
                    "ids".into(),
                    match database.query_column(&mut ctx.connection, &select) {
                        Ok(ids) => ids
                            .iter()
                            .map(|id| String::from_utf8_lossy(id).into_owned().into())
                            .collect::<Vec<serde_json::Value>>()
                            .into(),
                        Err(_) => "database error".into(),
                    },
                );
                row.insert("sql".into(), sql.into());
            }
            Err(error) => {
                row.insert("error".into(), error.to_string().into());
            }
        }
        if case["wp_query"].as_bool() == Some(true) {
            let mut vars = PhpArray::new();
            let mut var = |name: &str, value: Value| {
                vars.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
            };
            var("date_query", date_query.clone());
            var("posts_per_page", Value::Int(-1));
            var("ignore_sticky_posts", Value::Bool(true));
            var("no_found_rows", Value::Bool(true));
            let mut query = wprs_query::wp_query::WpQuery::default();
            match query.query(&mut ctx, vars) {
                Ok(()) => {
                    row.insert("request".into(), query.request.clone().into());
                    row.insert(
                        "posts".into(),
                        query
                            .posts
                            .iter()
                            .map(wprs_query::wp_query::post_id)
                            .collect::<Vec<_>>()
                            .into(),
                    );
                }
                Err(wprs_query::QueryError::Database) => {
                    row.insert("query_error".into(), "database error".into());
                }
                Err(error) => {
                    row.insert("query_error".into(), error.to_string().into());
                }
            }
        }
        let notices = notices.lock().map(|list| list.clone()).unwrap_or_default();
        row.insert("notices".into(), notices.into());
        out.push(serde_json::Value::Object(row));
    }
    Ok(serde_json::Value::Array(out))
}

/// `new WP_Query( $args )` for a JSON argument object: the request SQL, the
/// post IDs and the counts.
fn query_args_check(ctx: &mut Ctx, id: &str, args: serde_json::Value) -> serde_json::Value {
    let wprs_php::Value::Array(vars) = wprs_php::Value::from_json(args) else {
        return json!({"id": id, "error": "arguments are not an object"});
    };
    let mut query = wprs_query::wp_query::WpQuery::default();
    if let Err(error) = query.query(ctx, vars) {
        return json!({"id": id, "error": error.to_string()});
    }
    json!({
        "id": id,
        "request": query.request,
        "posts": query.posts.iter().map(wprs_query::wp_query::post_id).collect::<Vec<_>>(),
        "found_posts": query.found_posts,
        "max_num_pages": query.max_num_pages,
    })
}

fn query_check(
    ctx: &mut Ctx,
    path: &str,
    templates: bool,
    block: Option<&str>,
    canvas: bool,
) -> serde_json::Value {
    let query = path.split_once('?').map_or("", |(_, q)| q);
    let Some(get) = wprs_php::functions::parse_str(query.as_bytes()) else {
        return json!({"path": path, "error": "array query string keys are not implemented"});
    };
    let post = wprs_php::PhpArray::new();
    let s_nonempty = get
        .get(&wprs_php::Key::from_bytes(b"s".to_vec()))
        .is_some_and(|v| !matches!(v, wprs_php::Value::String(s) if s.is_empty() || s == b"0"));
    let mut wp = wprs_query::wp::Wp::default();
    let mut main = wprs_query::wp_query::WpQuery::new_main(s_nonempty);
    let result = (|| {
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
    if let Err(error) = result {
        return json!({"path": path, "error": error.to_string()});
    }
    if canvas {
        ctx.theme.main = Some(main.clone());
        ctx.feed.post = main.posts.first().cloned();
        return match wprs_theme::canvas::template_html(ctx, &main) {
            Ok(html) => block_probe_output(ctx, path, &html),
            Err(error) => json!({"path": path, "error": error.to_string()}),
        };
    }
    if let Some(block) = block {
        ctx.theme.main = Some(main.clone());
        ctx.feed.post = main.posts.first().cloned();
        return match wprs_blocks::render::do_blocks(ctx, block.as_bytes()) {
            Ok((html, _)) => block_probe_output(ctx, path, &html),
            Err(error) => json!({"path": path, "error": error.to_string()}),
        };
    }
    if templates {
        return match wprs_theme::template::select(ctx, &main) {
            Ok(template) => json!({"path": path, "template": template}),
            Err(error) => json!({"path": path, "error": error.to_string()}),
        };
    }
    let mut row = serde_json::Map::new();
    row.insert("path".into(), path.into());
    row.insert(
        "request_vars".into(),
        php_json(&wprs_php::Value::Array(wp.query_vars.clone())),
    );
    row.insert("request".into(), main.request.clone().into());
    row.insert(
        "posts".into(),
        main.posts
            .iter()
            .map(wprs_query::wp_query::post_id)
            .collect::<Vec<_>>()
            .into(),
    );
    row.insert("post_count".into(), main.post_count.into());
    row.insert("found_posts".into(), main.found_posts.into());
    row.insert("max_num_pages".into(), main.max_num_pages.into());
    row.insert("comments".into(), main.comments.clone().into());
    for (name, value) in main.flags.named() {
        if name != "is_sitemap" {
            row.insert(name.into(), value.into());
        }
    }
    serde_json::Value::Object(row)
}

/// Hook-only context for auth oracle checks: no database or request state.
struct AuthOnly {
    hooks: wprs_hooks::Hooks<Self>,
    secrets: Arc<wprs_auth::cookie::Secrets>,
    now: i64,
}
impl wprs_hooks::HookContext for AuthOnly {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
        &mut self.hooks
    }
}
impl wprs_auth::cookie::AuthContext for AuthOnly {
    fn secrets(&self) -> &wprs_auth::cookie::Secrets {
        &self.secrets
    }
    fn now(&self) -> i64 {
        self.now
    }
}

fn auth_check(secrets: Arc<wprs_auth::cookie::Secrets>) -> Result<()> {
    use std::io::{BufRead, Write};
    use wprs_auth::cookie as auth;
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let request: serde_json::Value = serde_json::from_str(&line?)?;
        let field = |name: &str| {
            request[name]
                .as_str()
                .unwrap_or_default()
                .as_bytes()
                .to_vec()
        };
        let mut ctx = AuthOnly {
            hooks: wprs_hooks::Hooks::default(),
            secrets: Arc::clone(&secrets),
            now: request["now"].as_i64().unwrap_or(0),
        };
        let scheme: &'static str = match request["scheme"].as_str().unwrap_or("auth") {
            "secure_auth" => "secure_auth",
            "logged_in" => "logged_in",
            "nonce" => "nonce",
            "auth" => "auth",
            _ => "other",
        };
        let action = match &request["action"] {
            serde_json::Value::Number(n) => wprs_php::Value::Int(n.as_i64().unwrap_or(-1)),
            serde_json::Value::String(s) => wprs_php::Value::String(s.clone().into_bytes()),
            _ => wprs_php::Value::Int(-1),
        };
        let uid = request["uid"].as_u64().unwrap_or(0);
        let result = match request["op"].as_str().unwrap_or_default() {
            "salt" => auth::wp_salt(&mut ctx, scheme).map(|s| json!(String::from_utf8_lossy(&s))),
            "hash" => auth::wp_hash(&mut ctx, &field("data"), scheme).map(|h| json!(h)),
            "nonce" => auth::wp_create_nonce(&mut ctx, &action, uid, &field("token"))
                .map(|n| json!(String::from_utf8_lossy(&n))),
            "verify" => {
                auth::wp_verify_nonce(&mut ctx, &field("nonce"), &action, uid, &field("token"))
                    .map(|r| r.map_or(json!(false), |n| json!(n)))
            }
            "cookie" => auth::wp_generate_auth_cookie(
                &mut ctx,
                &auth::CookieUser {
                    id: uid,
                    login: field("login"),
                    pass: field("pass"),
                },
                request["expiration"].as_i64().unwrap_or(0),
                scheme,
                &field("token"),
            )
            .map(|c| json!(String::from_utf8_lossy(&c))),
            "names" => Ok(json!(auth::CookieNames::new(&field("siteurl")).logged_in)),
            _ => Ok(json!({"error": "unknown op"})),
        };
        let output = result.unwrap_or_else(|error| json!({"error": error.to_string()}));
        writeln!(stdout, "{output}")?;
    }
    Ok(())
}

pub fn import_wxr(
    config: &Path,
    file: &Path,
    user: u64,
    authors: &str,
    import_attachment_metadata: bool,
    fetch_attachments: bool,
    debug: bool,
) -> Result<()> {
    use crate::wxr::import::{AuthorMappingInput, AuthorMode, ImportOptions, import_wxr_file};
    let author_mode = if authors == "skip" {
        AuthorMode::Skip
    } else if authors == "create" {
        AuthorMode::Create
    } else if let Some(json_str) = authors.strip_prefix("map:") {
        let entries: Vec<AuthorMappingInput> = serde_json::from_str(json_str)?;
        AuthorMode::Map { entries }
    } else {
        return Err(format!(
            "invalid --authors value {authors:?}: expected skip, create, or map:<json>"
        )
        .into());
    };
    let config = config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let mut ctx = Ctx::new("IMPORT", Arc::clone(&database), database.connection()?);
    ctx.secrets = Arc::new(config.secrets());
    let options = ImportOptions {
        current_user_id: user,
        authors: author_mode,
        allow_create_users: true,
        fetch_attachments,
        import_attachment_metadata,
        debug,
    };
    let report = import_wxr_file(&mut ctx, file, &options)?;
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}

/// One `query-check --block`/`--canvas` row. `custom_css` (the inline data of
/// the wp-block-custom-css handle) and `support_styles` (what the
/// wp_enqueue_block_support_styles closures print) are present only when
/// non-empty.
fn block_probe_output(ctx: &mut Ctx, path: &str, html: &[u8]) -> serde_json::Value {
    let mut row = json!({"path": path, "html": String::from_utf8_lossy(html), "styles": ctx.render.enqueued_styles, "layout_css": ctx.theme.layout_styles.css(), "variation_css": ctx.theme.variation_styles.join("\n")});
    let custom_css = wprs_theme::custom_css::styles(ctx).join("\n");
    if !custom_css.is_empty() {
        row["custom_css"] = json!(custom_css);
    }
    let support_styles = wprs_theme::block_settings::printed(ctx);
    if !support_styles.is_empty() {
        row["support_styles"] = json!(String::from_utf8_lossy(&support_styles));
    }
    row
}

/// Extension kind scaffolded by `wprs new <plugin|theme> <name>` (SPEC §9.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionKind {
    Plugin,
    Theme,
}

fn validate_extension_slug(name: &str) -> Result<String> {
    let slug = name.trim();
    if slug.is_empty() || slug.len() > 64 {
        return Err("extension slug must be 1..=64 characters".into());
    }
    if slug.starts_with('-')
        || slug.ends_with('-')
        || slug.contains("--")
        || !slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!(
            "invalid extension slug {slug:?}: use lowercase ASCII letters, digits, and single hyphens"
        )
        .into());
    }
    Ok(slug.to_owned())
}

fn title_case_slug(slug: &str) -> String {
    slug.split('-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn pascal_case_slug(slug: &str) -> String {
    let raw: String = slug
        .split('-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect();
    if raw.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("Ext{raw}")
    } else {
        raw
    }
}

/// Scaffold a new Rust plugin or theme under `wp-content/{plugins,themes}/<slug>/`.
pub fn scaffold_extension(
    kind: ExtensionKind,
    name: &str,
    root: &Path,
) -> Result<serde_json::Value> {
    let slug = validate_extension_slug(name)?;
    let (subdir, kind_str, crate_prefix) = match kind {
        ExtensionKind::Plugin => ("wp-content/plugins", "plugin", "wprs-plugin"),
        ExtensionKind::Theme => ("wp-content/themes", "theme", "wprs-theme"),
    };
    let dir = root.join(subdir).join(&slug);
    if dir.exists() {
        return Err(format!("destination already exists: {}", dir.display()).into());
    }
    let src_dir = dir.join("src");
    std::fs::create_dir_all(&src_dir)?;

    let title = title_case_slug(&slug);
    let struct_name = pascal_case_slug(&slug);
    let sdk_version = wprs_sdk::SDK_VERSION;
    let crate_name = format!("{crate_prefix}-{slug}");

    let mut created_files = Vec::new();
    match kind {
        ExtensionKind::Plugin => {
            let cargo_toml = format!(
                r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2024"
license = "GPL-2.0-or-later"
description = "{title} plugin for wprs"

[package.metadata.wprs]
name = "{title}"
version = "0.1.0"
description = "{title} plugin for wprs."
author = ""
text_domain = "{slug}"
sdk_version = "{sdk_version}"

[dependencies]
wprs-sdk = {{ path = "../../../crates/wprs-sdk" }}
"#
            );
            let lib_rs = format!(
                r#"#![forbid(unsafe_code)]
//! {title} — WordPress Rust plugin scaffolded by `wprs new plugin {slug}`.

use wprs_sdk::prelude::*;

pub struct {struct_name};

impl<C> Plugin<C> for {struct_name}
where
    C: wprs_sdk::core_hooks::HookContext + 'static,
{{
    fn meta(&self) -> PluginMeta {{
        PluginMeta::new("{slug}", "{title}", "0.1.0")
            .with_description("{title} plugin for wprs.")
            .with_text_domain("{slug}")
    }}

    fn load(&self, cx: &mut C) {{
        add_filter(cx, hooks::THE_CONTENT, 10, |_cx, content: String| content);
    }}
}}
"#
            );
            std::fs::write(dir.join("Cargo.toml"), cargo_toml)?;
            std::fs::write(src_dir.join("lib.rs"), lib_rs)?;
            created_files.push(format!("{subdir}/{slug}/Cargo.toml"));
            created_files.push(format!("{subdir}/{slug}/src/lib.rs"));
        }
        ExtensionKind::Theme => {
            let cargo_toml = format!(
                r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2024"
license = "GPL-2.0-or-later"
description = "{title} theme for wprs"

[package.metadata.wprs]
name = "{title}"
version = "0.1.0"
text_domain = "{slug}"
sdk_version = "{sdk_version}"

[dependencies]
wprs-sdk = {{ path = "../../../crates/wprs-sdk" }}
"#
            );
            let style_css = format!(
                r#"/*
Theme Name: {title}
Version: 0.1.0
Description: {title} theme for wprs.
Text Domain: {slug}
*/
"#
            );
            let lib_rs = format!(
                r#"#![forbid(unsafe_code)]
//! {title} — WordPress Rust theme scaffolded by `wprs new theme {slug}`.

pub const SLUG: &str = "{slug}";
pub const NAME: &str = "{title}";
pub const VERSION: &str = "0.1.0";
"#
            );
            std::fs::write(dir.join("Cargo.toml"), cargo_toml)?;
            std::fs::write(dir.join("style.css"), style_css)?;
            std::fs::write(src_dir.join("lib.rs"), lib_rs)?;
            created_files.push(format!("{subdir}/{slug}/Cargo.toml"));
            created_files.push(format!("{subdir}/{slug}/style.css"));
            created_files.push(format!("{subdir}/{slug}/src/lib.rs"));
        }
    }

    Ok(json!({
        "kind": kind_str,
        "slug": slug,
        "name": title,
        "crate_name": crate_name,
        "sdk_version": sdk_version,
        "path": dir.display().to_string(),
        "files": created_files,
    }))
}

/// CLI entry point for `wprs new plugin|theme <name>`.
pub fn new_extension(kind: ExtensionKind, name: &str, root: &Path) -> Result<()> {
    let report = scaffold_extension(kind, name, root)?;
    println!("{report}");
    Ok(())
}

fn dir_writable(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    let probe = path.join(format!(".wprs-doctor-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// CLI entry point for `wprs doctor` (SPEC §9.7): checks config, database
/// connectivity, schema/db_version, writable directories, active theme, and
/// compiled/discovered extensions.
pub fn doctor(config_path: &Path, root: &Path) -> Result<()> {
    let mut healthy = true;
    let mut checks = serde_json::Map::new();

    // 1. Config check
    let cfg = match config::Config::read(config_path) {
        Ok(cfg) => {
            checks.insert(
                "config".into(),
                json!({"ok": true, "path": config_path.display().to_string()}),
            );
            Some(cfg)
        }
        Err(error) => {
            healthy = false;
            checks.insert(
                "config".into(),
                json!({"ok": false, "path": config_path.display().to_string(), "error": error.to_string()}),
            );
            None
        }
    };

    // 2. Database & schema check
    let mut active_stylesheet: Option<String> = None;
    let mut active_template: Option<String> = None;
    if let Some(cfg) = &cfg {
        match wprs_db::Database::connect(&cfg.database) {
            Ok(database) => {
                let db_arc = Arc::new(database);
                let pool_ok = db_arc.probe_pool();
                match db_arc.connection() {
                    Ok(conn) => {
                        let mut ctx = Ctx::new("DOCTOR", Arc::clone(&db_arc), conn);
                        let opt = |ctx: &mut Ctx, name: &str| -> Option<String> {
                            match wprs_options::get(ctx, name, None) {
                                Ok(wprs_php::Value::String(bytes)) => {
                                    Some(String::from_utf8_lossy(&bytes).into_owned())
                                }
                                Ok(wprs_php::Value::Int(n)) => Some(n.to_string()),
                                _ => None,
                            }
                        };
                        let db_version = opt(&mut ctx, "db_version");
                        let siteurl = opt(&mut ctx, "siteurl");
                        let home = opt(&mut ctx, "home");
                        active_stylesheet = opt(&mut ctx, "stylesheet");
                        active_template = opt(&mut ctx, "template");
                        let installed = db_version.is_some();
                        if !installed || pool_ok.is_err() {
                            healthy = false;
                        }
                        checks.insert(
                            "database".into(),
                            json!({
                                "ok": installed && pool_ok.is_ok(),
                                "installed": installed,
                                "db_version": db_version,
                                "siteurl": siteurl,
                                "home": home,
                                "stylesheet": active_stylesheet,
                                "template": active_template,
                            }),
                        );
                    }
                    Err(error) => {
                        healthy = false;
                        checks.insert(
                            "database".into(),
                            json!({"ok": false, "error": error.to_string()}),
                        );
                    }
                }
            }
            Err(error) => {
                healthy = false;
                checks.insert(
                    "database".into(),
                    json!({"ok": false, "error": error.to_string()}),
                );
            }
        }
    }

    // 3. Filesystem & permissions check
    let wp_includes = root.join("wp-includes");
    let wp_admin = root.join("wp-admin");
    let wp_content = root.join("wp-content");
    let uploads = wp_content.join("uploads");
    let languages = wp_content.join("languages");
    let uploads_ok = !uploads.exists() || dir_writable(&uploads);
    let fs_ok = wp_includes.is_dir() && wp_admin.is_dir() && wp_content.is_dir() && uploads_ok;
    if !fs_ok {
        healthy = false;
    }
    checks.insert(
        "filesystem".into(),
        json!({
            "ok": fs_ok,
            "root": root.display().to_string(),
            "wp_includes": wp_includes.is_dir(),
            "wp_admin": wp_admin.is_dir(),
            "wp_content": wp_content.is_dir(),
            "uploads_exists": uploads.is_dir(),
            "uploads_writable": uploads_ok,
            "languages_exists": languages.is_dir(),
        }),
    );

    // 4. Active theme check
    if let Some(sheet) = &active_stylesheet {
        let theme_dir = wp_content.join("themes").join(sheet);
        let classic = |name: &str| {
            crate::CLASSIC_THEMES
                .iter()
                .any(|theme| theme.stylesheet() == name)
        };
        let known = active_template.as_deref().is_some_and(|template| {
            (sheet == template && wprs_theme::bundled::by_stylesheet(sheet).is_some())
                || (classic(sheet) && classic(template))
        });
        if !known {
            healthy = false;
        }
        checks.insert(
            "active_theme".into(),
            json!({
                "ok": known,
                "stylesheet": sheet,
                "template": active_template,
                "directory_exists": theme_dir.is_dir(),
            }),
        );
    }

    // 5. Discovered extensions report
    let plugins: Vec<_> = crate::auto_extensions::DISCOVERED_PLUGINS
        .iter()
        .map(|ext| {
            json!({
                "slug": ext.slug,
                "crate": ext.crate_name,
                "name": ext.name,
                "version": ext.version,
                "sdk_version": ext.sdk_version,
            })
        })
        .collect();
    let themes: Vec<_> = crate::auto_extensions::DISCOVERED_THEMES
        .iter()
        .map(|ext| {
            json!({
                "slug": ext.slug,
                "crate": ext.crate_name,
                "name": ext.name,
                "version": ext.version,
                "sdk_version": ext.sdk_version,
            })
        })
        .collect();

    let report = json!({
        "healthy": healthy,
        "sdk_version": wprs_sdk::SDK_VERSION,
        "checks": checks,
        "discovered_plugins": plugins,
        "discovered_themes": themes,
    });
    println!("{report}");
    if !healthy {
        return Err("wprs doctor found one or more unhealthy checks".into());
    }
    Ok(())
}

/// Attribute a rustc/cargo diagnostic snippet to a plugin or theme under `wp-content/`.
fn attribute_build_failure(stderr: &str) -> Option<(String, String)> {
    for line in stderr.lines() {
        for (kind, prefix) in [
            ("plugin", "extensions/plugins/"),
            ("theme", "extensions/themes/"),
            ("plugin", "wp-content/plugins/"),
            ("theme", "wp-content/themes/"),
        ] {
            if let Some(idx) = line.find(prefix) {
                let rest = &line[idx + prefix.len()..];
                if let Some(slug) = rest.split(['/', '\\', ':', ' ', '"', '\'']).next()
                    && !slug.is_empty()
                {
                    return Some((kind.to_owned(), slug.to_owned()));
                }
            }
        }
    }
    None
}

/// CLI entry point for `wprs build [--release=true|false]` (SPEC §9.5).
/// Wraps `cargo build` and attributes compilation errors to the offending plugin
/// or theme without touching any running server process.
pub fn build_site(release: bool) -> Result<()> {
    let root = std::env::current_dir()?;
    for (kind, subdir) in [("plugin", "plugins"), ("theme", "themes")] {
        let dir = root.join("wp-content").join(subdir);
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        for entry in entries {
            let entry = entry?;
            if !entry.path().join("Cargo.toml").try_exists()? {
                continue;
            }
            let slug = entry.file_name();
            if kind == "theme"
                && crate::CLASSIC_THEMES
                    .iter()
                    .any(|theme| slug == std::ffi::OsStr::new(theme.stylesheet()))
            {
                continue;
            }
            return Err(format!(
                "wprs build cannot link the discovered Rust {kind} {:?}",
                slug
            )
            .into());
        }
    }
    let mut cmd = std::process::Command::new("cargo");
    cmd.arg("build");
    if release {
        cmd.arg("--release");
    }
    let output = cmd.output()?;
    if output.status.success() {
        let profile = if release { "release" } else { "debug" };
        println!(
            "{}",
            json!({
                "ok": true,
                "profile": profile,
                "binary": format!("target/{profile}/wprs"),
                "plugins": 0,
                "themes": crate::CLASSIC_THEMES.len(),
            })
        );
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    eprint!("{stderr}");
    if let Some((kind, slug)) = attribute_build_failure(&stderr) {
        return Err(
            format!("build failed in {kind} {slug:?}; running server was not touched").into(),
        );
    }
    Err("cargo build failed; running server was not touched".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_failure_attribution_identifies_plugin_and_theme() {
        let plugin_err = "error[E0425]: cannot find value `x`\n --> wp-content/plugins/reading-time/src/lib.rs:12:5\n";
        assert_eq!(
            attribute_build_failure(plugin_err),
            Some(("plugin".into(), "reading-time".into()))
        );
        let theme_err = "error: syntax error in wp-content/themes/acme-starter/src/lib.rs:4:1";
        assert_eq!(
            attribute_build_failure(theme_err),
            Some(("theme".into(), "acme-starter".into()))
        );
        assert_eq!(
            attribute_build_failure("error: failed in src/main.rs"),
            None
        );
    }

    #[test]
    fn scaffold_plugin_and_theme_and_reject_invalid_slugs() {
        let base = std::env::temp_dir().join(format!(
            "wprs-scaffold-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();

        // Invalid slugs are rejected.
        for bad in ["", "../escape", "Bad_Slug", "-lead", "trail-", "a--b"] {
            assert!(
                scaffold_extension(ExtensionKind::Plugin, bad, &base).is_err(),
                "expected {bad:?} to be rejected"
            );
        }

        // Valid plugin scaffold creates Cargo.toml and src/lib.rs.
        let plugin = scaffold_extension(ExtensionKind::Plugin, "reading-time", &base).unwrap();
        assert_eq!(plugin["slug"], "reading-time");
        assert_eq!(plugin["crate_name"], "wprs-plugin-reading-time");
        let manifest =
            std::fs::read_to_string(base.join("wp-content/plugins/reading-time/Cargo.toml"))
                .unwrap();
        assert!(manifest.contains("[package.metadata.wprs]"));
        assert!(manifest.contains("text_domain = \"reading-time\""));
        let lib = std::fs::read_to_string(base.join("wp-content/plugins/reading-time/src/lib.rs"))
            .unwrap();
        assert!(lib.contains("pub struct ReadingTime;"));
        assert!(lib.contains("impl<C> Plugin<C> for ReadingTime"));
        // Refuses overwriting existing plugin folder.
        assert!(scaffold_extension(ExtensionKind::Plugin, "reading-time", &base).is_err());

        // Valid theme scaffold creates Cargo.toml, style.css, and src/lib.rs.
        let theme = scaffold_extension(ExtensionKind::Theme, "acme-starter", &base).unwrap();
        assert_eq!(theme["slug"], "acme-starter");
        let style =
            std::fs::read_to_string(base.join("wp-content/themes/acme-starter/style.css")).unwrap();
        assert!(style.contains("Theme Name: Acme Starter"));
        assert!(style.contains("Text Domain: acme-starter"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
