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

pub fn install(
    config: &Path,
    url: &str,
    title: &str,
    admin_user: &str,
    admin_email: &str,
    admin_password_stdin: bool,
    private: bool,
) -> Result<()> {
    let config = config::Config::read(config)?;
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
    println!(
        "{}",
        json!({"tables_created": tables, "url": installed.url, "user_id": installed.user_id,
        "user_created": installed.user_created, "generated_password": installed.generated_password,
        "ready_to_serve": true,
        "next": "Front-end page rendering is not implemented yet; serve still answers 501"})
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

pub fn content_tags_check(config: &Path, programs: &Path) -> Result<()> {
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
    let result = match call["fn"].as_str() {
        Some("filter") => {
            wprs_feeds::media::wp_filter_content_tags(ctx, &content, context.as_deref())
                .map(|out| json!(String::from_utf8_lossy(&out)))
        }
        Some("the_content") => wprs_feeds::content::the_content(ctx, &content)
            .map(|out| json!(String::from_utf8_lossy(&out))),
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
        }
        _ => return json!({"error": "unknown call"}),
    };
    match result {
        Ok(value) => value,
        Err(error) => json!({"error": error.to_string()}),
    }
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
