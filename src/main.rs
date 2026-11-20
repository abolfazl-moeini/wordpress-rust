#![forbid(unsafe_code)]

mod admin;
mod assets;
mod autoload_vectors;
mod block_vectors;
mod cache_vectors;
mod cap_check;
mod comment_notify;
mod comment_post;
pub mod config;
mod cron;
mod escaping_vectors;
mod hook_vectors;
mod html_vectors;
mod install;
mod login;
mod login_post;
mod opml;
mod option_vectors;
mod parity;
mod render_vectors;
mod sanitize_option_vectors;
mod setup_config;
mod tag_vectors;
mod texturize_vectors;
mod transient_vectors;
mod url_vectors;
mod xmlrpc;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use clap::{Parser, Subcommand};
use serde_json::json;
use std::{net::SocketAddr, path::PathBuf, sync::Arc};

#[derive(Parser)]
#[command(name = "wprs", version, about = "WordPress Rust")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start the HTTP front end. WordPress entry points are not implemented yet.
    Serve {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
        #[arg(long, default_value = "127.0.0.1:8080")]
        listen: SocketAddr,
        #[arg(long, default_value = "4", value_parser = clap::value_parser!(u16).range(1..=256))]
        workers: u16,
        /// Installation directory containing the public WordPress assets.
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Create the pinned tables in an empty database (schema only; not a full install).
    InstallSchema {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
    },
    /// Install a fresh single site: tables, settings, roles, administrator and first content.
    Install {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
        /// Site address (wp_guess_url); https enables is_ssl for the install.
        #[arg(long)]
        url: String,
        #[arg(long, default_value = "My WordPress Website")]
        title: String,
        #[arg(long, default_value = "admin")]
        admin_user: String,
        #[arg(long)]
        admin_email: String,
        /// Read the administrator password from the first line of stdin.
        /// Without it a 12-character password is generated and printed once.
        #[arg(long)]
        admin_password_stdin: bool,
        /// Discourage search engines (blog_public = 0).
        #[arg(long)]
        private: bool,
    },
    /// Check database ownership, schema, session settings and pooled isolation.
    DbCheck {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
    },
    /// Print the core post type/taxonomy/status registries (test tooling).
    RegistryDump,
    /// Print the core block type registry (test tooling).
    BlockRegistryDump,
    /// Run WP::parse_request + main WP_Query for front-end GET paths (test tooling).
    QueryCheck {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
        /// JSON array of request paths, e.g. ["/?p=5"].
        paths: PathBuf,
        /// Include block-template resolution instead of query diagnostics.
        #[arg(long)]
        templates: bool,
        /// Render this block document in each main-query context (test tooling).
        #[arg(long)]
        block: Option<String>,
        /// Render get_the_block_template_html for each request (test tooling).
        #[arg(long)]
        canvas: bool,
    },
    /// Run WP_Date_Query cases against temporary tables (test tooling).
    DateQueryCheck {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
        /// JSON object with `setup` SQL statements and `cases`.
        input: PathBuf,
    },
    /// Run media.php wp_filter_content_tags programs (test tooling).
    ContentTagsCheck {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
        /// JSON array of programs; each is a list of calls.
        programs: PathBuf,
    },
    /// Read selected non-secret fixture options and probe temporary-table writes.
    OptionsCheck {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
    },
    /// Exercise transient APIs through production Ctx and owned scratch SQL stores.
    TransientsCheck {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
        #[arg(long)]
        cleanup_now: Option<i64>,
    },
    /// Evaluate salts, hashes, nonces and auth cookies for JSON-lines stdin
    /// requests with the configured secrets (development test tooling).
    AuthCheck {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
    },
    /// Evaluate map_meta_cap/user_can for JSON-lines stdin requests against
    /// the configured database (development test tooling).
    CapCheck {
        #[arg(long, default_value = "wprs.toml")]
        config: PathBuf,
    },
    /// Replay function vectors over JSON-lines stdin (development test tooling).
    Vectors { function: String },
    /// Generate the development parity ledger from the harness's JSON inventory.
    Parity {
        #[arg(long, default_value = "harness/.local/inventory.json")]
        inventory: PathBuf,
        #[arg(long, default_value = "harness/ports.json")]
        ports: PathBuf,
        #[arg(long, default_value = "harness/.local/report.json")]
        report: PathBuf,
        #[arg(long, default_value = "docs/PARITY.md")]
        output: PathBuf,
    },
}

/// Request-owned state, extended as WordPress subsystems are ported.
/// No request state is retained in the worker pool or immutable boot state.
struct Ctx {
    method: String,
    utf8_charset: Option<bool>,
    installing: bool,
    roles: wprs_auth::roles::RoleState,
    protocols: wprs_formatting::protocols::ProtocolState,
    kses: wprs_formatting::kses::KsesState<<Self as wprs_formatting::utf8::Utf8Context>::Error>,
    entities: Arc<wprs_formatting::entities::EntityTables>,
    connection: wprs_db::Connection,
    database: Arc<wprs_db::Database>,
    hooks: wprs_hooks::Hooks<Self>,
    cache: wprs_cache::ObjectCache,
    deferred: Option<wprs_model::ModelError>,
    texturize: wprs_formatting::texturize::TexturizeState,
    smilies: wprs_formatting::smilies::SmiliesState,
    render: wprs_blocks::render::RenderState,
    feed: wprs_feeds::FeedState,
    theme: wprs_theme::ThemeState,
    request_uri: Vec<u8>,
    request_host: Vec<u8>,
    request_ip: Option<String>,
    user_agent: Option<Vec<u8>>,
    /// `$_SERVER['HTTP_REFERER']`.
    http_referer: Option<Vec<u8>>,
    http_origin: Option<Vec<u8>>,
    method_override: Option<Vec<u8>>,
    /// `$_COOKIE`: names with values URL-decoded as PHP does.
    cookies: Vec<(Vec<u8>, Vec<u8>)>,
    /// `$_SERVER['HTTP_X_WP_NONCE']`.
    wp_nonce: Option<Vec<u8>>,
    /// Whether an Authorization header (application passwords) was sent.
    authorization: bool,
    rest_body: (Vec<u8>, Option<Vec<u8>>),
    /// Upload request headers (lower-case name, value).
    request_headers: Vec<(String, Vec<u8>)>,
    secrets: Arc<wprs_auth::cookie::Secrets>,
    /// The determined current user (0 when logged out).
    current_user: u64,
    caps: wprs_auth::capabilities::CapState,
    /// `$_SERVER['HTTP_ACCEPT']`.
    accept: Option<Vec<u8>>,
    /// A configured constant that changes wp-login.php cookies, SSL or
    /// script loading in ways not ported yet.
    unported_login_constant: Option<&'static str>,
    /// A configured constant that changes REST post writes (trash, revisions)
    /// in ways not ported yet.
    unported_write_constant: Option<&'static str>,
    /// DISABLE_WP_CRON is configured.
    disable_wp_cron: bool,
    /// The configured WordPress constants (`[wordpress]`).
    wp_constants: Arc<std::collections::BTreeMap<String, config::Constant>>,
    /// WP_HTTP_BLOCK_EXTERNAL: outbound HTTP to other hosts fails as
    /// WP_Http::block_request() makes it (wprs has no HTTP client otherwise).
    block_external_http: bool,
    /// _show_post_preview() verified the preview nonce on this request.
    show_post_preview: bool,
    /// wp_set_comment_status( ..., 'approve' ) added
    /// wp_new_comment_notify_postauthor to the wp_set_comment_status action.
    comment_status_notify: bool,
    /// wp_mail delivery settings (`[mail]`).
    mail: Arc<wprs_mail::MailConfig>,
}

impl wprs_formatting::protocols::ProtocolContext for Ctx {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}
impl wprs_formatting::url::UrlContext for Ctx {
    fn url_entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}
impl wprs_formatting::escaping::EscapeContext for Ctx {
    fn entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}

impl wprs_formatting::utf8::Utf8Context for Ctx {
    type Error = wprs_options::OptionError;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8_charset
    }
    fn blog_charset(&mut self) -> Result<wprs_php::Value, Self::Error> {
        wprs_options::get(self, "blog_charset", None)
    }
}

impl wprs_hooks::HookContext for Ctx {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
        &mut self.hooks
    }
}

impl wprs_options::OptionsContext for Ctx {
    fn cache(&mut self) -> &mut wprs_cache::ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> wprs_options::Flags {
        wprs_options::Flags {
            installing: self.installing,
            ..Default::default()
        }
    }
    fn option_rows(
        &mut self,
        autoload: Option<&[Vec<u8>]>,
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        self.database
            .option_rows(&mut self.connection, autoload)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn option_rows_named(
        &mut self,
        names: &[Vec<u8>],
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        self.database
            .option_rows_named(&mut self.connection, names)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn option_value(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, wprs_options::OptionError> {
        match self.database.option_value(&mut self.connection, name) {
            Ok(value) => Ok(value),
            // get_option() suppresses database errors while installing: the
            // options table of an empty database does not exist yet.
            Err(_) if self.installing => Ok(None),
            Err(_) => Err(wprs_options::OptionError::Database),
        }
    }
}

impl wprs_options::OptionsWriteContext for Ctx {
    fn autoload_candidates(
        &mut self,
        on: &[Vec<u8>],
        off: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, wprs_options::OptionError> {
        self.database
            .autoload_candidates(&mut self.connection, on, off)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn set_autoload_rows(
        &mut self,
        names: &[Vec<u8>],
        mode: &[u8],
    ) -> Result<bool, wprs_options::OptionError> {
        self.database
            .set_autoload_rows(&mut self.connection, names, mode)
            .map_err(|_| wprs_options::OptionError::Database)
    }

    fn update_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        autoload: Option<&[u8]>,
    ) -> Result<bool, wprs_options::OptionError> {
        self.database
            .update_option_row(&mut self.connection, name, value, autoload)
            .map_err(|_| wprs_options::OptionError::Database)
    }

    fn insert_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        autoload: &[u8],
    ) -> Result<bool, wprs_options::OptionError> {
        self.database
            .insert_option_row(&mut self.connection, name, value, autoload)
            .map_err(|_| wprs_options::OptionError::Database)
    }

    fn option_autoload(
        &mut self,
        name: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_options::OptionError> {
        self.database
            .option_autoload(&mut self.connection, name)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn delete_option_row(&mut self, name: &[u8]) -> Result<bool, wprs_options::OptionError> {
        self.database
            .delete_option_row(&mut self.connection, name)
            .map_err(|_| wprs_options::OptionError::Database)
    }
}

impl wprs_options::transients::TransientCleanupContext for Ctx {
    fn delete_expired_rows(
        &mut self,
        site: bool,
        before: i64,
    ) -> Result<(), wprs_options::OptionError> {
        self.database
            .delete_expired_transient_rows(&mut self.connection, site, before)
            .map_err(|_| wprs_options::OptionError::Database)
    }
}

impl wprs_options::transients::TransientContext for Ctx {
    fn unix_time(&self) -> Result<i64, wprs_options::OptionError> {
        use std::time::{SystemTime, UNIX_EPOCH};
        let seconds = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(duration) => i128::from(duration.as_secs()),
            Err(error) => {
                let duration = error.duration();
                -i128::from(duration.as_secs()) - i128::from(duration.subsec_nanos() != 0)
            }
        };
        i64::try_from(seconds).map_err(|_| wprs_options::OptionError::Clock)
    }
}

struct Boot {
    asset_root: PathBuf,
    workers: rayon::ThreadPool,
    database: Arc<wprs_db::Database>,
    hooks: Arc<wprs_hooks::Registry<Ctx>>,
    entities: Arc<wprs_formatting::entities::EntityTables>,
    secrets: Arc<wprs_auth::cookie::Secrets>,
    unported_login_constant: Option<&'static str>,
    unported_write_constant: Option<&'static str>,
    disable_wp_cron: bool,
    wp_constants: Arc<std::collections::BTreeMap<String, config::Constant>>,
    /// WP_HTTP_BLOCK_EXTERNAL: outbound HTTP to other hosts fails as
    /// WP_Http::block_request() makes it (wprs has no HTTP client otherwise).
    block_external_http: bool,
    mail: Arc<wprs_mail::MailConfig>,
    /// Setup mode (an empty database): install.php runs the installation.
    setup: Option<install::Setup>,
}

/// Constants whose REST post-write effects (trash lifetime, revision limits,
/// media trash, autosaves) are not ported; their defaults are.
const WRITE_CONSTANTS: &[&str] = &[
    "EMPTY_TRASH_DAYS",
    "WP_POST_REVISIONS",
    "MEDIA_TRASH",
    "AUTOSAVE_INTERVAL",
];

/// Constants whose wp-login.php effects (cookie paths/names, SSL, relocation,
/// script concatenation and compression, locale) are not ported.
const LOGIN_CONSTANTS: &[&str] = &[
    "FORCE_SSL_ADMIN",
    "FORCE_SSL_LOGIN",
    "RELOCATE",
    "COOKIEPATH",
    "SITECOOKIEPATH",
    "ADMIN_COOKIE_PATH",
    "PLUGINS_COOKIE_PATH",
    "COOKIE_DOMAIN",
    "COOKIEHASH",
    "TEST_COOKIE",
    "AUTH_COOKIE",
    "SECURE_AUTH_COOKIE",
    "LOGGED_IN_COOKIE",
    "USER_COOKIE",
    "PASS_COOKIE",
    "WP_PLUGIN_URL",
    "CONCATENATE_SCRIPTS",
    "COMPRESS_SCRIPTS",
    "COMPRESS_CSS",
    "ENFORCE_GZIP",
    "SCRIPT_DEBUG",
    "WP_CONTENT_URL",
    "WPLANG",
    "WP_LANG_DIR",
];

async fn entry_point(State(boot): State<Arc<Boot>>, request: Request) -> impl IntoResponse {
    // HEAD runs as GET and sends the headers only: template-loader.php exits
    // on HEAD (exit_on_http_head) and the REST server matches HEAD to GET
    // routes and drops the body.
    let head = request.method() == axum::http::Method::HEAD;
    let method = if head {
        "GET".to_string()
    } else {
        request.method().to_string()
    };
    let path = request.uri().path().to_string();
    let query = request.uri().query().unwrap_or("").to_string();
    let request_ip = request
        .extensions()
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .map(|peer| peer.0.ip().to_string());
    let user_agent = request
        .headers()
        .get("user-agent")
        .map(|v| v.as_bytes().to_vec());
    let http_referer = request
        .headers()
        .get("referer")
        .map(|v| v.as_bytes().to_vec());
    let request_host = request
        .headers()
        .get("host")
        .map(|value| value.as_bytes().to_vec())
        .unwrap_or_default();
    let request_uri = request
        .uri()
        .path_and_query()
        .map_or_else(|| path.clone(), |p| p.as_str().to_string());
    let http_origin = request
        .headers()
        .get("origin")
        .map(|value| value.as_bytes().to_vec());
    let asset_etag = request
        .headers()
        .get("if-none-match")
        .map(|v| v.as_bytes().to_vec());
    let method_override = request
        .headers()
        .get("x-http-method-override")
        .map(|v| v.as_bytes().to_vec());
    // PHP's cookie parser: `;`-separated pairs, URL-decoded values; the first
    // occurrence of a name wins. Name mangling of `.`/space is not ported and
    // such names are kept verbatim.
    let mut cookies: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for value in request.headers().get_all("cookie") {
        for pair in value.as_bytes().split(|c| *c == b';') {
            let pair = pair.trim_ascii();
            let (name, value) = match pair.iter().position(|c| *c == b'=') {
                Some(at) => (&pair[..at], &pair[at + 1..]),
                None => (pair, &b""[..]),
            };
            let name = wprs_php::functions::urldecode(name.trim_ascii());
            if !name.is_empty() && !cookies.iter().any(|(n, _)| *n == name) {
                cookies.push((name, wprs_php::functions::urldecode(value)));
            }
        }
    }
    let wp_nonce = request
        .headers()
        .get("x-wp-nonce")
        .map(|value| value.as_bytes().to_vec());
    let authorization = request.headers().contains_key("authorization");
    let accept = request
        .headers()
        .get("accept")
        .map(|value| value.as_bytes().to_vec());
    let ie = is_ie(user_agent.as_deref());
    // vars.php::wp_is_mobile: client hint takes precedence over User-Agent.
    let mobile = request.headers().get("sec-ch-ua-mobile").map_or_else(
        || {
            user_agent.as_ref().is_some_and(|ua| {
                [
                    "Mobile",
                    "Android",
                    "Silk/",
                    "Kindle",
                    "BlackBerry",
                    "Opera Mini",
                    "Opera Mobi",
                ]
                .iter()
                .any(|s| ua.windows(s.len()).any(|w| w == s.as_bytes()))
            })
        },
        |hint| hint.as_bytes() == b"?1",
    );
    // Conditional GETs (304 handling) are not ported yet.
    let conditional = request.headers().contains_key("if-none-match")
        || request.headers().contains_key("if-modified-since");
    let request_headers: Vec<(String, Vec<u8>)> =
        ["content-disposition", "content-md5", "authorization"]
            .iter()
            .filter_map(|name| {
                request
                    .headers()
                    .get(*name)
                    .map(|value| (name.to_string(), value.as_bytes().to_vec()))
            })
            .collect();
    let content_type = request
        .headers()
        .get("content-type")
        .map(|value| value.as_bytes().to_vec());
    let body = match axum::body::to_bytes(request.into_body(), 16 * 1024 * 1024).await {
        Ok(body) => body.to_vec(),
        Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
    };
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let state = Arc::clone(&boot);
    boot.workers.spawn(move || {
        let not_implemented = |function: &str| {
            (
                StatusCode::NOT_IMPLEMENTED,
                Json(json!({"code": "wprs_not_implemented", "function": function})),
            )
                .into_response()
        };
        if let Some(response) = assets::serve(
            &state.asset_root,
            &method,
            &path,
            &query,
            asset_etag.as_deref(),
        ) {
            let _ = sender.send(response);
            return;
        }
        let connection = match state.database.connection() {
            Ok(connection) => connection,
            Err(error) => {
                tracing::error!(%error, "Database checkout failed");
                let _ = sender.send(
                    (
                        StatusCode::SERVICE_UNAVAILABLE,
                        Json(json!({"code":"wprs_database_unavailable"})),
                    )
                        .into_response(),
                );
                return;
            }
        };
        let mut ctx = Ctx {
            method,
            utf8_charset: None,
            installing: state.setup.as_ref().is_some_and(install::Setup::pending),
            roles: Default::default(),
            protocols: Default::default(),
            kses: Default::default(),
            entities: Arc::clone(&state.entities),
            connection,
            database: Arc::clone(&state.database),
            hooks: wprs_hooks::Hooks::new(Arc::clone(&state.hooks)),
            cache: wprs_cache::ObjectCache::new(false, 1),
            deferred: None,
            texturize: Default::default(),
            smilies: Default::default(),
            render: Default::default(),
            feed: Default::default(),
            theme: Default::default(),
            request_uri: request_uri.into_bytes(),
            request_host,
            request_ip,
            user_agent,
            http_referer,
            http_origin,
            method_override,
            cookies,
            wp_nonce,
            authorization,
            rest_body: (body, content_type),
            request_headers,
            secrets: Arc::clone(&state.secrets),
            current_user: 0,
            caps: Default::default(),
            accept,
            unported_login_constant: state.unported_login_constant,
            unported_write_constant: state.unported_write_constant,
            disable_wp_cron: state.disable_wp_cron,
            wp_constants: Arc::clone(&state.wp_constants),
            block_external_http: state.block_external_http,
            show_post_preview: false,
            comment_status_notify: false,
            mail: Arc::clone(&state.mail),
        };
        ctx.theme.mobile = mobile;
        match ie {
            Some(ie) => ctx.theme.is_ie = ie,
            None => ctx.theme.chrome_frame = true,
        }
        if conditional {
            let _ = sender.send(not_implemented("dispatch_entry_point"));
            return;
        }
        let installing = state.setup.as_ref().is_some_and(install::Setup::pending);
        if !installing && let Err(error) = admin::theme_switch::wp_widgets_init(&mut ctx) {
            tracing::warn!(%error, path, "WordPress behavior is not implemented");
            let _ = sender.send(not_implemented("wp_widgets_init"));
            return;
        }
        let routed = if path == "/wp-admin/setup-config.php" {
            setup_config::config_exists(&query, &ctx.rest_body.0, ctx.rest_body.1.as_deref())
                .map(Some)
        } else if path == "/wp-admin/install.php" {
            install::serve(&mut ctx, &state, &query)
        } else if state.setup.as_ref().is_some_and(install::Setup::pending) {
            install::wp_not_installed(&mut ctx)
        } else {
            dispatch(&mut ctx, &path, &query)
        };
        let response = match routed {
            Ok(Some(feed)) => {
                let mut response = axum::response::Response::new(axum::body::Body::from(feed.body));
                *response.status_mut() =
                    StatusCode::from_u16(feed.status).unwrap_or(StatusCode::OK);
                for (name, value) in feed.headers {
                    if let (Ok(name), Ok(value)) = (
                        axum::http::HeaderName::from_bytes(name.as_bytes()),
                        axum::http::HeaderValue::from_str(&value),
                    ) {
                        response.headers_mut().append(name, value);
                    }
                }
                response
            }
            Ok(None) => not_implemented("dispatch_entry_point"),
            Err(error) => {
                tracing::warn!(%error, path, "WordPress behavior is not implemented");
                not_implemented("dispatch_entry_point")
            }
        };
        let _ = sender.send(response);
    });
    match receiver.await {
        Ok(response) if head => {
            let (parts, _) = response.into_parts();
            axum::response::Response::from_parts(parts, axum::body::Body::empty())
        }
        Ok(response) => response,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The front controller's state: the booted site, or setup-config.php
/// until a configuration file exists.
struct Front {
    boot: std::sync::RwLock<Option<Arc<Boot>>>,
    setup_config: Option<setup_config::SetupConfig>,
}

async fn front_entry(
    State(front): State<Arc<Front>>,
    request: Request,
) -> axum::response::Response {
    let boot = front.boot.read().expect("front lock").clone();
    match boot {
        Some(boot) => entry_point(State(boot), request).await.into_response(),
        None => setup_config::entry(front, request).await,
    }
}

/// Boot the site from its configuration file: an installed database, or
/// setup mode (wp-admin/install.php) for an empty one. Any other unmarked
/// database is refused (SPEC §5.1). Must run inside the Tokio runtime.
fn start(
    config_path: &std::path::Path,
    asset_root: &std::path::Path,
    workers: u16,
) -> Result<Arc<Boot>, Box<dyn std::error::Error + Send + Sync>> {
    let config = config::Config::read(config_path)?;
    let disable_cron = config
        .constant("DISABLE_WP_CRON")
        .is_some_and(config::Constant::to_bool);
    let (database, setup) = match wprs_db::Database::connect(&config.database) {
        Ok(database) => (database, None),
        Err(error) => match wprs_db::Database::open_empty(&config.database)? {
            Some(database) => {
                tracing::info!("Empty database: serving wp-admin/install.php");
                let defined = |name: &str| config.constant(name).is_some();
                let setup = install::Setup {
                    database: config.database.clone(),
                    force_ssl_admin: matches!(
                        config.wordpress.get("FORCE_SSL_ADMIN"),
                        Some(config::Constant::Bool(true))
                    ),
                    do_not_upgrade_global_tables: defined("DO_NOT_UPGRADE_GLOBAL_TABLES"),
                    site_url_constant: defined("WP_SITEURL") || defined("WP_HOME"),
                    installed: Default::default(),
                    cron: !disable_cron,
                    runtime: tokio::runtime::Handle::current(),
                };
                (database, Some(setup))
            }
            None => return Err(error.into()),
        },
    };
    let mut hooks = wprs_hooks::Registry::default();
    wprs_options::register_autoload_filter(&mut hooks);
    wprs_formatting::kses::register_defaults(&mut hooks);
    wprs_blocks::render::register_defaults(&mut hooks);
    wprs_feeds::content::register_defaults(&mut hooks);
    wprs_auth::capabilities::register_defaults(&mut hooks, database.prefix());
    // user_register's wp_maybe_update_user_counts (registration).
    wprs_model::user::register_defaults(&mut hooks);
    let secrets = Arc::new(config.secrets());
    let unported_login_constant = LOGIN_CONSTANTS
        .iter()
        .copied()
        .find(|name| config.constant(name).is_some());
    let boot = Arc::new(Boot {
        mail: Arc::new(config.mail.clone()),
        asset_root: asset_root.to_path_buf(),
        secrets,
        unported_login_constant,
        unported_write_constant: WRITE_CONSTANTS
            .iter()
            .copied()
            .find(|name| config.constant(name).is_some()),
        disable_wp_cron: disable_cron,
        wp_constants: Arc::new(config.wordpress.clone()),
        block_external_http: config
            .constant("WP_HTTP_BLOCK_EXTERNAL")
            .is_some_and(config::Constant::to_bool),
        database: Arc::new(database),
        hooks: Arc::new(hooks),
        entities: Arc::new(wprs_formatting::entities::EntityTables::default()),
        workers: rayon::ThreadPoolBuilder::new()
            .num_threads(usize::from(workers))
            .thread_name(|i| format!("wprs-request-{i}"))
            .build()?,
        setup,
    });
    // DISABLE_WP_CRON turns off the in-process scheduler, as it turns
    // off spawn_cron(); wp-cron.php still answers. In setup mode it
    // starts once install.php has installed the site.
    if !disable_cron && boot.setup.is_none() {
        cron::spawn_scheduler(Arc::clone(&boot));
    }
    Ok(boot)
}

async fn shutdown() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "Failed to listen for shutdown signal");
    }
}

/// vars.php's browser detection, reduced to `$is_IE`. Chrome Frame agents
/// (whose result depends on a filter and adds a header) give None.
fn is_ie(user_agent: Option<&[u8]>) -> Option<bool> {
    let Some(ua) = user_agent else {
        return Some(false);
    };
    let has = |s: &str| ua.windows(s.len()).any(|w| w == s.as_bytes());
    let lower = ua.to_ascii_lowercase();
    let has_i = |s: &str| lower.windows(s.len()).any(|w| w == s.as_bytes());
    Some(
        if has("Lynx") || has("Edg") || has("Opera") || has("OPR/") {
            false
        } else if has_i("chrome") {
            if has_i("chromeframe") {
                return None;
            }
            false
        } else if has_i("safari") {
            false
        } else if (has("MSIE") || has("Trident")) && has("Win") {
            true
        } else {
            has("MSIE") && has("Mac")
        },
    )
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("wprs: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "wprs=info".into()),
        )
        .init();
    match Args::parse().command {
        Command::Serve {
            config,
            listen,
            workers,
            root,
        } => {
            let asset_root = root.canonicalize()?;
            let _ = login::INSTALL_ROOT.set(asset_root.clone());
            // Without a configuration file, setup-config.php writes one and
            // the site boots from it (SPEC §4.5).
            let front = Arc::new(Front {
                boot: std::sync::RwLock::new(None),
                setup_config: (!config.exists()).then(|| setup_config::SetupConfig {
                    config_path: config.clone(),
                    asset_root: asset_root.clone(),
                    workers,
                    runtime: tokio::runtime::Handle::current(),
                    failed: std::sync::Mutex::new(None),
                }),
            });
            if front.setup_config.is_some() {
                tracing::info!("No configuration file: serving wp-admin/setup-config.php");
            } else {
                let boot = start(&config, &asset_root, workers)
                    .map_err(|error| -> Box<dyn std::error::Error> { error })?;
                *front.boot.write().expect("front lock") = Some(boot);
            }
            let app = Router::new()
                .route(
                    "/__wprs/health",
                    get(|| async {
                        Json(json!({"service": "wprs", "status": "starting-implementation"}))
                    }),
                )
                .fallback(front_entry)
                .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
                .with_state(front);
            let listener = tokio::net::TcpListener::bind(listen).await?;
            tracing::info!(%listen, workers, "HTTP front end listening");
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(shutdown())
            .await?;
        }
        Command::InstallSchema { config } => {
            let config = config::Config::read(&config)?;
            let count = wprs_db::Database::create_fresh_schema(&config.database)?;
            println!(
                "{}",
                json!({"tables_created": count, "ready_to_serve": false,
                "next": "Default options, roles and first-run content are not implemented; no ownership marker was written"})
            );
        }
        Command::Install {
            config,
            url,
            title,
            admin_user,
            admin_email,
            admin_password_stdin,
            private,
        } => {
            let config = config::Config::read(&config)?;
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
                            return Err(
                                format!("Installer {name} selection is not implemented").into()
                            );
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
        }
        Command::DbCheck { config } => {
            let config = config::Config::read(&config)?;
            let database = wprs_db::Database::connect(&config.database)?;
            println!("{}", serde_json::to_string(&database.probe_pool()?)?);
        }
        Command::BlockRegistryDump => {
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
        Command::RegistryDump => {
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
        Command::QueryCheck {
            config,
            paths,
            templates,
            block,
            canvas,
        } => {
            let config = config::Config::read(&config)?;
            let database = Arc::new(wprs_db::Database::connect(&config.database)?);
            let items: Vec<serde_json::Value> =
                serde_json::from_str(&std::fs::read_to_string(paths)?)?;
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
                    method: "GET".into(),
                    utf8_charset: None,
                    installing: false,
                    roles: Default::default(),
                    protocols: Default::default(),
                    kses: Default::default(),
                    entities: Arc::new(wprs_formatting::entities::EntityTables::default()),
                    connection: database.connection()?,
                    database: Arc::clone(&database),
                    hooks: wprs_hooks::Hooks::default(),
                    cache: wprs_cache::ObjectCache::default(),
                    deferred: None,
                    texturize: Default::default(),
                    smilies: Default::default(),
                    render: Default::default(),
                    feed: Default::default(),
                    theme: Default::default(),
                    request_uri: Vec::new(),
                    request_host: Vec::new(),
                    request_ip: None,
                    user_agent: None,
                    http_referer: None,
                    http_origin: None,
                    cookies: Vec::new(),
                    wp_nonce: None,
                    authorization: false,
                    rest_body: Default::default(),
                    request_headers: Default::default(),
                    secrets: Default::default(),
                    current_user: 0,
                    caps: Default::default(),
                    accept: None,
                    unported_login_constant: None,
                    unported_write_constant: None,
                    disable_wp_cron: false,
                    wp_constants: Default::default(),
                    block_external_http: config
                        .constant("WP_HTTP_BLOCK_EXTERNAL")
                        .is_some_and(config::Constant::to_bool),
                    show_post_preview: false,
                    comment_status_notify: false,
                    mail: Default::default(),
                    method_override: None,
                };
                ctx.request_uri = path.as_bytes().to_vec();
                if block.is_some() || canvas {
                    let mut hooks = wprs_hooks::Registry::default();
                    wprs_blocks::render::register_defaults(&mut hooks);
                    wprs_feeds::content::register_defaults(&mut hooks);
                    ctx.hooks = wprs_hooks::Hooks::new(Arc::new(hooks));
                }
                if let Some(args) = args {
                    out.push(query_args_check(&mut ctx, &path, args));
                    continue;
                }
                out.push(query_check(
                    &mut ctx,
                    &path,
                    templates,
                    block.as_deref(),
                    canvas,
                ));
            }
            println!("{}", serde_json::Value::Array(out));
        }
        Command::DateQueryCheck { config, input } => {
            let config = config::Config::read(&config)?;
            let database = Arc::new(wprs_db::Database::connect(&config.database)?);
            let input: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(input)?)?;
            println!("{}", date_query_check(&database, &input)?);
        }
        Command::ContentTagsCheck { config, programs } => {
            let config = config::Config::read(&config)?;
            let database = Arc::new(wprs_db::Database::connect(&config.database)?);
            let programs: Vec<Vec<serde_json::Value>> =
                serde_json::from_str(&std::fs::read_to_string(programs)?)?;
            let mut out = Vec::new();
            for program in programs {
                let mut ctx = tooling_ctx(&database)?;
                let mut hooks = wprs_hooks::Registry::default();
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
        }
        Command::OptionsCheck { config } => {
            let config = config::Config::read(&config)?;
            let database = Arc::new(wprs_db::Database::connect(&config.database)?);
            let mut ctx = Ctx {
                method: "OPTIONS_CHECK".into(),
                utf8_charset: None,
                installing: false,
                roles: Default::default(),
                protocols: Default::default(),
                kses: Default::default(),
                entities: Arc::new(wprs_formatting::entities::EntityTables::default()),
                connection: database.connection()?,
                database,
                hooks: wprs_hooks::Hooks::default(),
                cache: wprs_cache::ObjectCache::default(),
                deferred: None,
                texturize: Default::default(),
                smilies: Default::default(),
                render: Default::default(),
                feed: Default::default(),
                theme: Default::default(),
                request_uri: Vec::new(),
                request_host: Vec::new(),
                request_ip: None,
                user_agent: None,
                http_referer: None,
                http_origin: None,
                cookies: Vec::new(),
                wp_nonce: None,
                authorization: false,
                rest_body: Default::default(),
                request_headers: Default::default(),
                secrets: Default::default(),
                current_user: 0,
                caps: Default::default(),
                accept: None,
                unported_login_constant: None,
                unported_write_constant: None,
                disable_wp_cron: false,
                wp_constants: Default::default(),
                block_external_http: false,
                show_post_preview: false,
                comment_status_notify: false,
                mail: Default::default(),
                method_override: None,
            };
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
        }
        Command::TransientsCheck {
            config,
            cleanup_now,
        } => {
            let config = config::Config::read(&config)?;
            let original = wprs_db::Database::connect(&config.database)?;
            let mut connection = original.connection()?;
            let database = Arc::new(original.temporary_options_database(&mut connection)?);
            let mut hooks = wprs_hooks::Registry::default();
            wprs_options::register_autoload_filter(&mut hooks);
            wprs_formatting::kses::register_defaults(&mut hooks);
            let mut ctx = Ctx {
                method: "TRANSIENTS_CHECK".into(),
                utf8_charset: None,
                installing: false,
                roles: Default::default(),
                protocols: Default::default(),
                kses: Default::default(),
                entities: Arc::new(wprs_formatting::entities::EntityTables::default()),
                connection,
                database,
                hooks: wprs_hooks::Hooks::new(Arc::new(hooks)),
                cache: wprs_cache::ObjectCache::default(),
                deferred: None,
                texturize: Default::default(),
                smilies: Default::default(),
                render: Default::default(),
                feed: Default::default(),
                theme: Default::default(),
                request_uri: Vec::new(),
                request_host: Vec::new(),
                request_ip: None,
                user_agent: None,
                http_referer: None,
                http_origin: None,
                cookies: Vec::new(),
                wp_nonce: None,
                authorization: false,
                rest_body: Default::default(),
                request_headers: Default::default(),
                secrets: Default::default(),
                current_user: 0,
                caps: Default::default(),
                accept: None,
                unported_login_constant: None,
                unported_write_constant: None,
                disable_wp_cron: false,
                wp_constants: Default::default(),
                block_external_http: false,
                show_post_preview: false,
                comment_status_notify: false,
                mail: Default::default(),
                method_override: None,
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
        }
        Command::AuthCheck { config } => {
            let config = config::Config::read(&config)?;
            auth_check(Arc::new(config.secrets()))?;
        }
        Command::CapCheck { config } => {
            cap_check::run(&config::Config::read(&config)?)?;
        }
        Command::Vectors { function } => {
            use std::io::{BufRead, Write};
            let mut output = std::io::BufWriter::new(std::io::stdout().lock());
            for line in std::io::stdin().lock().lines() {
                let input_json: serde_json::Value = serde_json::from_str(&line?)?;
                let input = wprs_php::Value::from_json(input_json.clone());
                let value = match function.as_str() {
                    "theme-css-front" => match wprs_theme::theme_json::resolve(input_json).and_then(|data| {
                        Ok(json!({
                            "base": wprs_theme::stylesheet::global_base(&data["merged"])?,
                            "blocks": wprs_theme::stylesheet::block_node_styles(&data["merged"])?,
                        }))
                    }) {
                        Ok(value) => value,
                        Err(error) => json!({"error": error.to_string()}),
                    },
                    "theme-css-styles" => match wprs_theme::theme_json::resolve(input_json)
                        .and_then(|data| wprs_theme::stylesheet::styles(&data["merged"]))
                    {
                        Ok(css) => json!(css),
                        Err(error) => json!({"error": error.to_string()}),
                    },
                    "theme-css-body" => json!(wprs_theme::stylesheet::body(
                        &wprs_theme::theme_json::resolve(input_json)?["merged"]
                    )?),
                    "theme-css-root-layout" => json!(wprs_theme::stylesheet::root_layout(
                        &wprs_theme::theme_json::resolve(input_json)?["merged"]
                    )?),
                    "theme-css-presets" => json!(wprs_theme::stylesheet::presets(
                        &wprs_theme::theme_json::resolve(input_json)?["merged"]
                    )?),
                    "theme-css-variables" => json!(wprs_theme::stylesheet::variables(
                        &wprs_theme::theme_json::resolve(input_json)?["merged"]
                    )?),
                    "theme-json" => wprs_theme::theme_json::resolve(input_json)?,
                    "theme-json-constants" => wprs_theme::theme_json::constants().clone(),
                    "theme-pattern" => {
                        let slug = input_json
                            .as_str()
                            .ok_or("theme-pattern needs a slug string")?;
                        json!(wprs_theme::patterns::get(slug)?)
                    }
                    "WP_HTML_Decoder::decode" => html_vectors::replay(input_json)?,
                    "WP_HTML_Tag_Processor::next_token" => tag_vectors::replay(input_json)?,
                    "do_blocks" => render_vectors::replay(input_json)?,
                    "wptexturize" | "wpautop" | "shortcode_unautop" | "capital_P_dangit"
                    | "ent2ncr" | "convert_chars" | "wp_trim_words" | "convert_smilies" => {
                        texturize_vectors::replay(&function, input_json)?
                    }
                    "filter_block_content" => block_vectors::replay_filter(input_json)?,
                    "parse_blocks" => block_vectors::replay(input_json)?,
                    "hooks" => hook_vectors::replay(input_json)?,
                    "cache" => cache_vectors::replay(input_json)?,
                    "options" => option_vectors::replay(input_json)?,
                    "transients" => transient_vectors::replay(input_json)?,
                    "autoload" => autoload_vectors::replay(input_json)?,
                    "sanitize-option" => sanitize_option_vectors::replay(input_json)?,
                    "wp_allowed_protocols"
                    | "esc_url"
                    | "sanitize_url"
                    | "esc_url_raw"
                    | "wp_parse_url"
                    | "_deep_replace"
                    | "wp_kses_no_null"
                    | "wp_kses_decode_entities"
                    | "wp_kses_bad_protocol"
                    | "wp_kses_bad_protocol_once"
                    | "wp_kses_bad_protocol_once2"
                    | "wp_kses_hair"
                    | "wp_kses_data" => url_vectors::replay(&function, input_json)?,
                    "wp_strip_all_tags"
                    | "wp_pre_kses_less_than"
                    | "_sanitize_text_fields"
                    | "sanitize_text_field"
                    | "sanitize_textarea_field"
                    | "_wp_specialchars"
                    | "_canonical_charset"
                    | "esc_html"
                    | "esc_attr" => escaping_vectors::replay(&function, input_json)?,
                    "wp_kses_normalize_entities" | "valid_unicode" => {
                        sanitize_option_vectors::replay_entities(&function, input_json)?
                    }
                    "wp_check_invalid_utf8" => {
                        sanitize_option_vectors::replay_utf8_request(input_json)?
                    }
                    "wp_is_valid_utf8" | "wp_scrub_utf8" | "_is_utf8_charset" => {
                        sanitize_option_vectors::replay_utf8(&function, input_json)?
                    }
                    "sanitize_email" | "is_email" => {
                        sanitize_option_vectors::replay_email(&function, input_json)?
                    }
                    "db_determine_charset" => {
                        let wprs_php::Value::Array(array) = &input else {
                            return Err("Database charset vector must be an array".into());
                        };
                        let strings = array
                            .iter()
                            .map(|(_, value)| match value {
                                wprs_php::Value::String(bytes) => std::str::from_utf8(bytes)
                                    .map_err(|_| "Invalid UTF-8 in charset vector"),
                                _ => Err("Charset vector values must be strings"),
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        if strings.len() != 2 {
                            return Err("Database charset vector needs charset/collate".into());
                        }
                        let (charset, collate) = wprs_db::determine_charset(strings[0], strings[1]);
                        serde_json::json!({"charset":charset, "collate":collate})
                    }
                    "db_sql_modes" => {
                        let wprs_php::Value::String(bytes) = &input else {
                            return Err("SQL mode vector must be a string".into());
                        };
                        let mut modes = wprs_db::compatible_sql_modes(std::str::from_utf8(bytes)?);
                        modes.sort();
                        serde_json::json!(modes)
                    }
                    "stored_value" => {
                        let bytes = wprs_php::encode_stored(&input)?;
                        serde_json::json!(String::from_utf8(bytes)?)
                    }
                    "absint" => match wprs_php::absint(&input) {
                        wprs_php::Value::Int(value) => serde_json::json!(value),
                        wprs_php::Value::Float(value) => serde_json::json!(value),
                        _ => unreachable!("absint returns an int or float"),
                    },
                    "wp_validate_boolean" => {
                        serde_json::json!(wprs_php::wp_validate_boolean(&input))
                    }
                    _ => return Err(format!("Function {function} is not implemented").into()),
                };
                let mut encoder = serde_json::Serializer::new(&mut output);
                serde::Serialize::serialize(&value, serde_stacker::Serializer::new(&mut encoder))?;
                writeln!(output)?;
            }
            output.flush()?;
        }
        Command::Parity {
            inventory,
            ports,
            report,
            output,
        } => {
            parity::generate(&inventory, &ports, &report, &output)?;
        }
    }
    Ok(())
}

impl wprs_formatting::kses::KsesContext for Ctx {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
    }
}

impl wprs_auth::roles::RoleContext for Ctx {
    fn role_state(&mut self) -> &mut wprs_auth::roles::RoleState {
        &mut self.roles
    }
    fn role_key(&self) -> String {
        format!("{}user_roles", self.database.prefix())
    }
}
impl wprs_formatting::OptionSanitizeContext for Ctx {
    fn setting_role_exists(
        &mut self,
        role: &wprs_php::Value,
    ) -> Result<bool, wprs_formatting::SanitizeError<Self::Error>> {
        wprs_auth::roles::exists(self, role).map_err(wprs_formatting::SanitizeError::Context)
    }
    fn setting_stored_value(
        &mut self,
        option: &str,
    ) -> Result<wprs_php::Value, wprs_formatting::SanitizeError<Self::Error>> {
        wprs_options::get(self, option, None).map_err(wprs_formatting::SanitizeError::Context)
    }
}

impl wprs_model::RowContext for Ctx {
    fn insert_row(
        &mut self,
        table: &str,
        fields: &[(&str, wprs_model::Field)],
    ) -> Result<u64, wprs_model::ModelError> {
        self.database
            .insert_row(&mut self.connection, table, fields)
            .map_err(|_| wprs_model::ModelError::Database)
    }
    fn update_rows(
        &mut self,
        table: &str,
        set: &[(&str, wprs_model::Field)],
        conditions: &[(&str, wprs_model::Field)],
    ) -> Result<u64, wprs_model::ModelError> {
        self.database
            .update_rows(&mut self.connection, table, set, conditions)
            .map_err(|_| wprs_model::ModelError::Database)
    }
    fn select_column(
        &mut self,
        table: &str,
        column: &str,
        conditions: &[(&str, wprs_model::Field)],
        order_by: &str,
    ) -> Result<Vec<Vec<u8>>, wprs_model::ModelError> {
        self.database
            .select_column(&mut self.connection, table, column, conditions, order_by)
            .map_err(|_| wprs_model::ModelError::Database)
    }
    fn deferred_error(&mut self) -> &mut Option<wprs_model::ModelError> {
        &mut self.deferred
    }
}
impl wprs_query::QueryContext for Ctx {
    fn query_column(&mut self, sql: &str) -> Result<Vec<Vec<u8>>, wprs_query::QueryError> {
        self.database
            .query_column(&mut self.connection, sql)
            .map_err(|_| wprs_query::QueryError::Database)
    }
    fn query_rows(&mut self, sql: &str) -> Result<Vec<wprs_query::Row>, wprs_query::QueryError> {
        self.database
            .query_rows(&mut self.connection, sql)
            .map_err(|_| wprs_query::QueryError::Database)
    }
    fn table_prefix(&self) -> String {
        self.database.prefix().to_string()
    }
    fn query_can(
        &mut self,
        cap: &str,
        args: &[wprs_php::Value],
    ) -> Result<bool, wprs_query::QueryError> {
        wprs_auth::capabilities::current_user_can(self, cap.as_bytes(), args)
            .map_err(|_| wprs_query::QueryError::Unsupported("query capability check"))
    }
    fn current_user_id(&self) -> u64 {
        self.current_user
    }
    fn query_time(&self) -> Result<i64, wprs_query::QueryError> {
        wprs_options::transients::TransientContext::unix_time(self)
            .map_err(wprs_query::QueryError::Option)
    }
    fn query_current_time(&mut self) -> Result<Vec<u8>, wprs_query::QueryError> {
        wprs_theme::date::current_time_mysql(self, false)
            .map(String::into_bytes)
            .map_err(|_| wprs_query::QueryError::Unsupported("site time zone for previews"))
    }
    fn show_post_preview(&self) -> bool {
        self.show_post_preview
    }
}

/// PHP json_encode shape for development comparisons: list arrays become JSON
/// arrays, other arrays objects; byte strings are decoded lossily as UTF-8.
fn php_json(value: &wprs_php::Value) -> serde_json::Value {
    use wprs_php::{Key, Value};
    match value {
        Value::Null => serde_json::Value::Null,
        Value::Bool(b) => (*b).into(),
        Value::Int(n) => (*n).into(),
        Value::Float(n) => {
            serde_json::Number::from_f64(*n).map_or(serde_json::Value::Null, Into::into)
        }
        Value::String(s) => String::from_utf8_lossy(s).into_owned().into(),
        Value::Array(list) => {
            let is_list = list
                .iter()
                .enumerate()
                .all(|(i, (k, _))| *k == Key::Int(i as i64));
            if is_list {
                list.iter().map(|(_, v)| php_json(v)).collect()
            } else {
                serde_json::Value::Object(
                    list.iter()
                        .map(|(k, v)| {
                            let k = match k {
                                Key::Int(n) => n.to_string(),
                                Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                            };
                            (k, php_json(v))
                        })
                        .collect(),
                )
            }
        }
        Value::Object { properties, .. } => php_json(&Value::Array(properties.clone())),
    }
}

/// A request context for test tooling commands.
fn tooling_ctx(database: &Arc<wprs_db::Database>) -> Result<Ctx, Box<dyn std::error::Error>> {
    Ok(Ctx {
        method: "GET".into(),
        utf8_charset: None,
        installing: false,
        roles: Default::default(),
        protocols: Default::default(),
        kses: Default::default(),
        entities: Arc::new(wprs_formatting::entities::EntityTables::default()),
        connection: database.connection()?,
        database: Arc::clone(database),
        hooks: wprs_hooks::Hooks::default(),
        cache: wprs_cache::ObjectCache::default(),
        deferred: None,
        texturize: Default::default(),
        smilies: Default::default(),
        render: Default::default(),
        feed: Default::default(),
        theme: Default::default(),
        request_uri: b"/".to_vec(),
        request_host: Vec::new(),
        request_ip: None,
        user_agent: None,
        http_referer: None,
        http_origin: None,
        cookies: Vec::new(),
        wp_nonce: None,
        authorization: false,
        secrets: Default::default(),
        current_user: 0,
        caps: Default::default(),
        accept: None,
        unported_login_constant: None,
        unported_write_constant: None,
        disable_wp_cron: false,
        wp_constants: Default::default(),
        block_external_http: false,
        show_post_preview: false,
        comment_status_notify: false,
        mail: Default::default(),
        rest_body: Default::default(),
        request_headers: Default::default(),
        method_override: None,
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
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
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
            Ok(html) => {
                json!({"path": path, "html": String::from_utf8_lossy(&html), "styles": ctx.render.enqueued_styles, "layout_css": ctx.theme.layout_styles.css(), "variation_css": ctx.theme.variation_styles.join("\n")})
            }
            Err(error) => json!({"path": path, "error": error.to_string()}),
        };
    }
    if let Some(block) = block {
        ctx.theme.main = Some(main.clone());
        ctx.feed.post = main.posts.first().cloned();
        return match wprs_blocks::render::do_blocks(ctx, block.as_bytes()) {
            Ok((html, _)) => {
                json!({"path": path, "html": String::from_utf8_lossy(&html), "styles": ctx.render.enqueued_styles, "layout_css": ctx.theme.layout_styles.css(), "variation_css": ctx.theme.variation_styles.join("\n")})
            }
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

impl wprs_formatting::texturize::TexturizeContext for Ctx {
    fn texturize_state(&mut self) -> &mut wprs_formatting::texturize::TexturizeState {
        &mut self.texturize
    }
    fn shortcode_tags(&self) -> Vec<Vec<u8>> {
        wprs_formatting::texturize::CORE_SHORTCODES
            .iter()
            .map(|s| s.as_bytes().to_vec())
            .collect()
    }
}
fn option_text(ctx: &mut Ctx, name: &str) -> Vec<u8> {
    match wprs_options::get(ctx, name, None) {
        Ok(wprs_php::Value::String(s)) => s,
        _ => Vec::new(),
    }
}
impl wprs_formatting::smilies::SmiliesContext for Ctx {
    fn smilies_state(&mut self) -> &mut wprs_formatting::smilies::SmiliesState {
        &mut self.smilies
    }
    fn use_smilies(&mut self) -> bool {
        wprs_options::get(self, "use_smilies", None).is_ok_and(|v| v.to_bool())
    }
    fn site_url(&mut self) -> Vec<u8> {
        option_text(self, "siteurl")
    }
    /// link-template.php::includes_url via get_site_url('wp-includes/').
    fn includes_url(&mut self, path: &[u8]) -> Vec<u8> {
        let url = [
            option_text(self, "siteurl").as_slice(),
            b"/wp-includes/",
            path,
        ]
        .concat();
        match wprs_hooks::apply_filters(
            self,
            "includes_url",
            wprs_php::Value::String(url.clone()),
            &[
                wprs_php::Value::String(path.to_vec()),
                wprs_php::Value::Null,
            ],
        ) {
            wprs_php::Value::String(s) => s,
            _ => url,
        }
    }
}
impl wprs_theme::ThemeContext for Ctx {
    fn theme_state(&mut self) -> &mut wprs_theme::ThemeState {
        &mut self.theme
    }
    fn navigation_fallback(&mut self) -> Result<Option<i64>, wprs_theme::ThemeError> {
        wprs_rest::navigation_fallback::get_fallback(self).map_err(|error| match error {
            wprs_rest::RestError::Unsupported(part) => wprs_theme::ThemeError::Unsupported(part),
            wprs_rest::RestError::Database => wprs_theme::ThemeError::Unsupported(
                "database error creating the navigation fallback".into(),
            ),
        })
    }
    fn request_cookies(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        self.cookies.clone()
    }
    fn request_time(&self) -> Result<i64, wprs_theme::ThemeError> {
        wprs_options::transients::TransientContext::unix_time(self)
            .map_err(wprs_theme::ThemeError::Option)
    }
    fn theme_can(
        &mut self,
        cap: &str,
        args: &[wprs_php::Value],
    ) -> Result<bool, wprs_theme::ThemeError> {
        wprs_auth::capabilities::current_user_can(self, cap.as_bytes(), args)
            .map_err(|e| wprs_theme::ThemeError::Unsupported(e.to_string()))
    }
    fn theme_nonce(&mut self, action: &[u8]) -> Result<Vec<u8>, wprs_theme::ThemeError> {
        let site = option_text(self, "siteurl");
        let names = wprs_auth::cookie::CookieNames::new(&site);
        let cookie = self
            .cookies
            .iter()
            .find(|(n, _)| n == names.logged_in.as_bytes())
            .map(|(_, v)| v.clone());
        let token = wprs_auth::cookie::session_token(cookie.as_deref());
        wprs_auth::cookie::wp_create_nonce(
            self,
            &wprs_php::Value::String(action.to_vec()),
            self.current_user,
            &token,
        )
        .map_err(|e| wprs_theme::ThemeError::Unsupported(e.to_string()))
    }
    fn classic_themes(&self) -> &'static [&'static dyn wprs_theme::classic::Theme<Self>] {
        static THEMES: [&dyn wprs_theme::classic::Theme<Ctx>; 1] =
            [&wprs_theme_twentytwentyone::THEME];
        &THEMES
    }
    fn theme_hash(&mut self, data: &[u8]) -> Result<Vec<u8>, wprs_theme::ThemeError> {
        wprs_auth::cookie::wp_hash(self, data, "auth")
            .map(String::into_bytes)
            .map_err(|e| wprs_theme::ThemeError::Unsupported(e.to_string()))
    }
}
impl wprs_blocks::render::RenderContext for Ctx {
    fn wp_unique_id(&mut self, prefix: &[u8]) -> Result<Vec<u8>, wprs_blocks::render::RenderError> {
        Ok(wprs_theme::wp_unique_id(self, prefix))
    }
    fn image_lightbox(
        &mut self,
        block: &wprs_blocks::Block,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        let context = wprs_blocks::render::RenderContext::render_state(self)
            .context
            .clone();
        wprs_theme::lightbox::render(self, block, content, &context)
            .map(Some)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn process_interactivity(
        &mut self,
        block: &wprs_blocks::Block,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::process_interactivity(self, block, content)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }
    fn render_states_support(
        &mut self,
        block: &wprs_php::Value,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::layout::states(self, block, content)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }
    fn render_block_visibility(
        &mut self,
        viewport: &wprs_php::Value,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::block_visibility::render(self, viewport, content)
            .map(Some)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }
    fn navigation_container_classes(
        &mut self,
        block: &wprs_php::Value,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::layout::navigation_container(self, block, content)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }
    fn global_duotone_enabled(
        &mut self,
        block_name: &[u8],
    ) -> Result<Option<bool>, wprs_blocks::render::RenderError> {
        wprs_theme::global_styles::has_global_duotone(self, &String::from_utf8_lossy(block_name))
            .map(Some)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn render_duotone_support(
        &mut self,
        block: &wprs_php::Value,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::duotone::render(self, block, content)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn render_layout_support(
        &mut self,
        block: &wprs_php::Value,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::layout::render(self, block, content)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn block_style_variation(
        &mut self,
        block: wprs_php::Value,
    ) -> Result<wprs_php::Value, wprs_blocks::render::RenderError> {
        wprs_theme::variations::apply(self, block)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn theme_has_theme_json(&mut self) -> bool {
        wprs_theme::classic::loaded(self).is_none()
    }
    fn render_typography_support(
        &mut self,
        block: &wprs_php::Value,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::supports::render_typography(self, block, content)
            .map(Some)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn render_background_support(
        &mut self,
        block: &wprs_php::Value,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::supports::render_background(self, block, content)
            .map(Some)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn render_position_support(
        &mut self,
        block: &wprs_php::Value,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::supports::render_position(self, block, content)
            .map(Some)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn elements_support_styles(
        &mut self,
        block: wprs_php::Value,
    ) -> Result<wprs_php::Value, wprs_blocks::render::RenderError> {
        wprs_theme::elements::support_styles(self, block)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn render_dynamic_block(
        &mut self,
        block: &wprs_blocks::Block,
        content: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_blocks::render::RenderError> {
        wprs_theme::blocks::render(self, block, content)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }

    fn theme_block_bindings_source(
        &mut self,
        name: &[u8],
    ) -> Result<bool, wprs_blocks::render::RenderError> {
        // Of the bundled themes, only Twenty Twenty-Five's functions.php
        // registers a source (twentytwentyfive_register_block_bindings).
        let (stylesheet, _) = wprs_theme::bundled::current(self)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))?;
        Ok(stylesheet == "twentytwentyfive" && name == b"twentytwentyfive/format")
    }
    fn theme_block_bindings_value(
        &mut self,
        name: &[u8],
        _args: &wprs_php::PhpArray,
        _attribute: &str,
    ) -> Result<Option<wprs_php::Value>, wprs_blocks::render::RenderError> {
        if name != b"twentytwentyfive/format" {
            return Err(wprs_blocks::render::RenderError::Unsupported(format!(
                "block bindings: {} values",
                String::from_utf8_lossy(name)
            )));
        }
        // twentytwentyfive_format_binding: get_post_format() of the global
        // post; the name of any format but 'standard', else nothing (null).
        if self.feed.post.is_none() {
            return Ok(None);
        }
        let format = wprs_theme::classic::post::get_post_format(self)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))?;
        Ok(match format {
            Some(slug) if !slug.is_empty() && slug != b"standard" => Some(wprs_php::Value::String(
                wprs_query::wp_query::get_post_format_string(&slug)
                    .as_bytes()
                    .to_vec(),
            )),
            _ => None,
        })
    }
    fn post_data_value(
        &mut self,
        post_id: &wprs_php::Value,
        field: &[u8],
    ) -> Result<Option<wprs_php::Value>, wprs_blocks::render::RenderError> {
        wprs_theme::blocks::post_data_value_of(self, post_id, field)
            .map(|value| value.map(wprs_php::Value::String))
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }
    fn post_meta_value(
        &mut self,
        post_id: &wprs_php::Value,
        meta_key: &[u8],
    ) -> Result<Option<wprs_php::Value>, wprs_blocks::render::RenderError> {
        wprs_theme::blocks::post_meta_value_of(self, post_id, meta_key)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }
    fn term_data_value(
        &mut self,
        term_id: &wprs_php::Value,
        taxonomy: &wprs_php::Value,
        field: &[u8],
    ) -> Result<Option<wprs_php::Value>, wprs_blocks::render::RenderError> {
        wprs_theme::blocks::term_data_value_of(self, term_id, taxonomy, field)
            .map(|value| value.map(wprs_php::Value::String))
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }
    fn kses_post(&mut self, data: &[u8]) -> Result<Vec<u8>, wprs_blocks::render::RenderError> {
        wprs_theme::classic::general::wp_kses_post(self, data)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(error.to_string()))
    }
    fn set_html_attribute(
        &mut self,
        processor: &mut wprs_html::tag_processor::TagProcessor,
        name: &[u8],
        value: wprs_html::tag_processor::AttributeValue,
    ) -> Result<bool, wprs_blocks::render::RenderError> {
        wprs_formatting::html_api::set_attribute(self, processor, name, value)
            .map_err(|error| wprs_blocks::render::RenderError::Unsupported(format!("{error:?}")))
    }
    fn render_state(&mut self) -> &mut wprs_blocks::render::RenderState {
        &mut self.render
    }
    fn current_post(&self) -> Option<(i64, Vec<u8>)> {
        self.feed.post.as_ref().map(|post| {
            (
                wprs_query::wp_query::post_id(post),
                wprs_query::wp_query::post_field(post, "post_type")
                    .unwrap_or_default()
                    .to_vec(),
            )
        })
    }
}
impl wprs_mail::MailContext for Ctx {
    fn mail_config(&self) -> Arc<wprs_mail::MailConfig> {
        Arc::clone(&self.mail)
    }
    /// network_home_url() is home_url() on a single site.
    fn network_home_url(&mut self) -> Result<Vec<u8>, wprs_mail::MailError> {
        login::home_url(self, "").map_err(wprs_mail::MailError::Context)
    }
    /// get_bloginfo( 'charset' ).
    fn blog_charset(&mut self) -> Result<Vec<u8>, wprs_mail::MailError> {
        let value = wprs_options::get(self, "blog_charset", None)
            .map_err(|e| wprs_mail::MailError::Context(e.to_string()))?;
        Ok(match value {
            wprs_php::Value::String(v) if !v.is_empty() => v,
            _ => b"UTF-8".to_vec(),
        })
    }
    fn mail_time(&mut self) -> i64 {
        wprs_auth::cookie::AuthContext::now(self)
    }
    /// `$_SERVER['SERVER_NAME']`: the Host header without its port.
    fn server_name(&self) -> Vec<u8> {
        let host = &self.request_host;
        match host.iter().rposition(|b| *b == b':') {
            Some(at) if !host.starts_with(b"[") || host[..at].ends_with(b"]") => {
                host[..at].to_vec()
            }
            _ => host.clone(),
        }
    }
}
impl wprs_feeds::FeedContext for Ctx {
    fn feed_state(&mut self) -> &mut wprs_feeds::FeedState {
        &mut self.feed
    }
    fn request_uri(&self) -> Vec<u8> {
        self.request_uri.clone()
    }
    fn request_host(&self) -> Vec<u8> {
        self.request_host.clone()
    }
    /// The only bundled theme is the block theme Twenty Twenty-Five.
    fn is_block_theme(&self) -> bool {
        self.theme.classic.theme.is_none()
    }
    fn theme_supports_html5(&mut self, kind: &str) -> Option<bool> {
        if wprs_theme::classic::loaded(self).is_none() {
            // _add_default_theme_supports() for block themes.
            return Some(true);
        }
        wprs_theme::classic::supports::current_theme_supports(
            self,
            "html5",
            &[wprs_php::Value::String(kind.as_bytes().to_vec())],
        )
        .ok()
    }
    fn version(&self) -> &'static str {
        "7.1.4"
    }
    /// WP_ADMIN is defined by every wp-admin entry point.
    fn is_admin(&self) -> bool {
        self.request_uri.starts_with(b"/wp-admin/")
    }
    fn gallery_shortcode(
        &mut self,
        attr: &wprs_php::PhpArray,
        instance: i64,
    ) -> Option<Result<Vec<u8>, wprs_feeds::FeedError>> {
        Some(
            wprs_theme::gallery_shortcode::render(self, attr, instance).map_err(|e| match e {
                wprs_theme::ThemeError::Unsupported(what) => {
                    wprs_feeds::FeedError::Unsupported(what)
                }
                other => wprs_feeds::FeedError::Unsupported(other.to_string()),
            }),
        )
    }
    fn playlist_shortcode(
        &mut self,
        attr: &wprs_php::PhpArray,
    ) -> Option<Result<Vec<u8>, wprs_feeds::FeedError>> {
        Some(
            wprs_theme::playlist_shortcode::render(self, attr).map_err(|e| match e {
                wprs_theme::ThemeError::Unsupported(what) => {
                    wprs_feeds::FeedError::Unsupported(what)
                }
                other => wprs_feeds::FeedError::Unsupported(other.to_string()),
            }),
        )
    }
    fn block_external_http(&self) -> bool {
        self.block_external_http
    }
    fn update_post_meta(
        &mut self,
        id: i64,
        key: &str,
        value: &[u8],
    ) -> Result<(), wprs_feeds::FeedError> {
        wprs_rest::media_writes::set_meta(self, id, key, &wprs_php::Value::String(value.to_vec()))
            .map_err(|e| wprs_feeds::FeedError::Unsupported(e.to_string()))
    }
    fn attachment_url(&mut self, id: i64) -> Result<Option<Vec<u8>>, wprs_feeds::FeedError> {
        wprs_theme::attachment::wp_get_attachment_url(self, id).map_err(|e| match e {
            wprs_theme::ThemeError::Unsupported(what) => wprs_feeds::FeedError::Unsupported(what),
            other => wprs_feeds::FeedError::Unsupported(other.to_string()),
        })
    }
    fn enqueue_mediaelement(&mut self, vimeo: bool) -> Result<(), wprs_feeds::FeedError> {
        let styles = &mut wprs_blocks::render::RenderContext::render_state(self).enqueued_styles;
        if !styles.iter().any(|h| h == "wp-mediaelement") {
            styles.push("wp-mediaelement".into());
        }
        let scripts = &mut wprs_theme::ThemeContext::theme_state(self).enqueued_scripts;
        for handle in ["wp-mediaelement", "mediaelement-vimeo"] {
            if (vimeo || handle == "wp-mediaelement") && !scripts.iter().any(|h| h == handle) {
                scripts.push(handle.into());
            }
        }
        Ok(())
    }
}

impl wprs_rest::RestContext for Ctx {
    fn set_current_user(&mut self, user_id: u64) {
        self.current_user = user_id;
    }
    fn http_origin(&self) -> Option<Vec<u8>> {
        self.http_origin.clone()
    }
    fn method_override(&self) -> Option<Vec<u8>> {
        self.method_override.clone()
    }
    fn request_method(&self) -> &str {
        &self.method
    }
    fn cookie(&self, name: &[u8]) -> Option<&[u8]> {
        self.cookies
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_slice())
    }
    fn cookie_names(&self) -> Vec<&[u8]> {
        self.cookies.iter().map(|(n, _)| n.as_slice()).collect()
    }
    fn wp_nonce_header(&self) -> Option<&[u8]> {
        self.wp_nonce.as_deref()
    }
    fn has_authorization(&self) -> bool {
        self.authorization
    }
    fn request_body(&self) -> (&[u8], Option<&[u8]>) {
        (&self.rest_body.0, self.rest_body.1.as_deref())
    }
    fn request_header(&self, name: &str) -> Option<Vec<u8>> {
        self.request_headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    }
    fn uploads_basedir(&self) -> Option<std::path::PathBuf> {
        login::INSTALL_ROOT
            .get()
            .map(|root| root.join("wp-content").join("uploads"))
    }
    fn unported_write_constant(&self) -> Option<&'static str> {
        self.unported_write_constant
    }
    fn site_health_test(&mut self, check: &str) -> Result<serde_json::Value, String> {
        admin::site_health_test(self, check)
    }
    fn site_health_sizes(
        &mut self,
    ) -> Result<Result<serde_json::Value, serde_json::Value>, String> {
        admin::site_health_sizes(self)
    }
    fn available_languages(&mut self) -> Result<Vec<Vec<u8>>, String> {
        login::get_available_languages(self)
    }
    fn insert_rest_comment(
        &mut self,
        comment: &wprs_rest::NewRestComment,
    ) -> Result<wprs_rest::CommentInsert, String> {
        comment_post::insert_rest_comment(self, comment)
    }
    fn update_rest_comment(
        &mut self,
        update: &wprs_rest::RestCommentUpdate,
    ) -> Result<bool, String> {
        comment_post::update_rest_comment(self, update)
    }
    fn comment_status_notify_check(
        &mut self,
        comment_id: i64,
        status: &[u8],
        approving: bool,
    ) -> Result<(), String> {
        if approving {
            self.comment_status_notify = true;
        }
        if !self.comment_status_notify {
            return Ok(());
        }
        comment_notify::status_check(self, comment_id, status)
    }
    fn comment_status_set(&mut self, comment_id: i64) -> Result<(), String> {
        if !self.comment_status_notify {
            return Ok(());
        }
        comment_notify::new_comment_notify_postauthor(self, comment_id)
    }
}

impl wprs_auth::cookie::AuthContext for Ctx {
    fn secrets(&self) -> &wprs_auth::cookie::Secrets {
        &self.secrets
    }
    fn now(&self) -> i64 {
        use wprs_options::transients::TransientContext;
        self.unix_time().unwrap_or(0)
    }
}

impl wprs_auth::capabilities::CapabilityContext for Ctx {
    fn cap_state(&mut self) -> &mut wprs_auth::capabilities::CapState {
        &mut self.caps
    }
    /// wp-config defines none of DISALLOW_FILE_EDIT/MODS, ALLOW_UNFILTERED_UPLOADS
    /// or DISALLOW_UNFILTERED_HTML for the served configuration; defined values
    /// are not yet read from wprs.toml.
    fn cap_constants(&self) -> wprs_auth::capabilities::CapConstants {
        wprs_auth::capabilities::CapConstants::default()
    }
    fn current_user_id(&self) -> u64 {
        self.current_user
    }
    fn cap_key(&self) -> String {
        format!("{}capabilities", self.database.prefix())
    }
    fn cap_post(
        &mut self,
        id: u64,
    ) -> Result<Option<wprs_auth::capabilities::CapPost>, wprs_auth::capabilities::CapError> {
        cap_check::sql_post(&self.database, &mut self.connection, id)
    }
    fn cap_comment_post_id(
        &mut self,
        id: i64,
    ) -> Result<Option<Vec<u8>>, wprs_auth::capabilities::CapError> {
        cap_check::sql_comment_post_id(&self.database, &mut self.connection, id)
    }
    fn cap_term_rows(
        &mut self,
        id: i64,
    ) -> Result<Vec<wprs_auth::capabilities::CapTerm>, wprs_auth::capabilities::CapError> {
        cap_check::sql_term_rows(&self.database, &mut self.connection, id)
    }
    fn cap_user_exists(&mut self, id: u64) -> Result<bool, wprs_auth::capabilities::CapError> {
        cap_check::sql_user_exists(&self.database, &mut self.connection, id)
    }
    fn cap_meta(
        &mut self,
        kind: wprs_auth::capabilities::MetaKind,
        object_id: u64,
        key: &[u8],
    ) -> Result<Option<wprs_php::Value>, wprs_auth::capabilities::CapError> {
        cap_check::sql_meta(&self.database, &mut self.connection, kind, object_id, key)
    }
}

impl wprs_auth::cookie::SessionStore for Ctx {
    fn user_by_login(
        &mut self,
        login: &[u8],
    ) -> Result<Option<wprs_auth::cookie::CookieUser>, wprs_auth::cookie::AuthError> {
        use wprs_auth::cookie::AuthError;
        use wprs_query::QueryContext;
        // WP_User::get_data_by('login'): trim, sanitize_user, then the lookup.
        let login = wprs_auth::pluggable::php_trim(login);
        if login.is_empty() || login == b"0" {
            return Ok(None);
        }
        let plain = login.iter().all(|c| c.is_ascii_graphic() || *c == b' ')
            && !login.iter().any(|c| matches!(c, b'<' | b'>' | b'%' | b'&'))
            && !login.windows(2).any(|w| w == b"  ");
        if !plain {
            return Err(AuthError::Unsupported(
                "sanitize_user changes to cookie logins",
            ));
        }
        let filtered = match wprs_hooks::apply_filters(
            self,
            "sanitize_user",
            wprs_php::Value::String(login.to_vec()),
            &[
                wprs_php::Value::String(login.to_vec()),
                wprs_php::Value::Bool(false),
            ],
        ) {
            wprs_php::Value::String(s) => s,
            _ => return Err(AuthError::Unsupported("non-string sanitize_user")),
        };
        let escaped = String::from_utf8(wprs_db::esc_sql(&filtered))
            .map_err(|_| AuthError::Unsupported("non-UTF-8 cookie logins"))?;
        let prefix = self.table_prefix();
        let rows = self
            .query_rows(&format!(
                "SELECT ID, user_login, user_pass FROM {prefix}users WHERE user_login = '{escaped}' LIMIT 1"
            ))
            .map_err(|_| AuthError::Database)?;
        Ok(rows.first().map(|row| {
            let field = |name: &str| {
                wprs_query::wp_query::post_field(row, name)
                    .unwrap_or_default()
                    .to_vec()
            };
            wprs_auth::cookie::CookieUser {
                id: wprs_php::Value::String(field("ID")).to_int().max(0) as u64,
                login: field("user_login"),
                pass: field("user_pass"),
            }
        }))
    }
    fn session_tokens(
        &mut self,
        user_id: u64,
    ) -> Result<wprs_php::Value, wprs_auth::cookie::AuthError> {
        use wprs_query::QueryContext;
        let prefix = self.table_prefix();
        let rows = self
            .query_column(&format!(
                "SELECT meta_value FROM {prefix}usermeta WHERE user_id = {user_id} AND meta_key = 'session_tokens' ORDER BY umeta_id ASC LIMIT 1"
            ))
            .map_err(|_| wprs_auth::cookie::AuthError::Database)?;
        Ok(rows.first().map_or(wprs_php::Value::Null, |stored| {
            wprs_php::decode_stored(stored)
        }))
    }
}

impl wprs_auth::sessions::SessionWriter for Ctx {
    fn save_sessions(
        &mut self,
        user_id: u64,
        sessions: wprs_php::Value,
    ) -> Result<(), wprs_auth::cookie::AuthError> {
        wprs_model::meta::update(
            self,
            wprs_model::meta::MetaType::User,
            user_id,
            b"session_tokens",
            sessions,
        )
        .map_err(|_| wprs_auth::cookie::AuthError::Database)?;
        Ok(())
    }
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

fn auth_check(secrets: Arc<wprs_auth::cookie::Secrets>) -> Result<(), Box<dyn std::error::Error>> {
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

/// wp-admin/admin-ajax.php: requests with auth cookies (src/admin), logged-out
/// POST requests (src/admin/ajax.rs), and anonymous GET requests whose action
/// has no wp_ajax_nopriv_ handler: wp_die( '0', 400 ) through
/// _ajax_wp_die_handler.
fn admin_ajax(ctx: &mut Ctx, query: &str) -> Result<Option<wprs_feeds::Response>, String> {
    // A logged-in request dispatches wp_ajax_{action} after admin_init.
    if ctx.cookies.iter().any(|(name, _)| {
        name.starts_with(b"wordpress_logged_in_")
            || name.starts_with(b"wordpress_sec_")
            || name.starts_with(b"wordpress_")
    }) {
        return admin::ajax(ctx, query).map(Some);
    }
    // Logged-out POST requests: wp_ajax_nopriv_heartbeat (src/admin/ajax.rs).
    if ctx.method == "POST" {
        return admin::ajax_logged_out_post(ctx, query).map(Some);
    }
    if ctx.method != "GET" {
        return Ok(None);
    }
    let Some(get) = wprs_php::functions::parse_str(query.as_bytes()) else {
        return Ok(None);
    };
    let action = get
        .get(&wprs_php::Key::from_bytes(b"action".to_vec()))
        .cloned();
    let charset = match wprs_options::get(ctx, "blog_charset", None).map_err(|e| e.to_string())? {
        wprs_php::Value::String(s) => String::from_utf8_lossy(&s).into_owned(),
        _ => String::new(),
    };
    let empty = match &action {
        None => true,
        Some(wprs_php::Value::String(s)) => s.is_empty() || s == b"0",
        Some(wprs_php::Value::Array(_)) => true,
        Some(value) => !value.to_bool(),
    };
    if !empty {
        // Core registers these no-privilege handlers before dispatching.
        if let Some(wprs_php::Value::String(s)) = &action
            && (s == b"heartbeat" || s == b"generate-password")
        {
            return Err("admin-ajax.php no-privilege core actions".into());
        }
        if ctx.hooks.has("admin_init", None, None).to_bool() {
            return Err("admin_init callbacks for admin-ajax.php".into());
        }
    }
    Ok(Some(wprs_feeds::Response {
        status: 400,
        headers: vec![
            (
                "Content-Type".into(),
                format!("text/html; charset={charset}"),
            ),
            ("X-Robots-Tag".into(), "noindex".into()),
            ("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()),
            (
                "Cache-Control".into(),
                "no-cache, must-revalidate, max-age=0, no-store, private".into(),
            ),
        ],
        body: b"0".to_vec(),
    }))
}

/// revision.php::_show_post_preview.
fn show_post_preview(
    ctx: &mut Ctx,
    get: &wprs_php::PhpArray,
    logged_in: Option<&[u8]>,
) -> Result<Option<wprs_feeds::Response>, String> {
    use wprs_php::{Key, Value};
    let (Some(id), Some(nonce)) = (
        get.get(&Key::from_bytes(b"preview_id".to_vec())),
        get.get(&Key::from_bytes(b"preview_nonce".to_vec())),
    ) else {
        return Ok(None);
    };
    let Value::String(nonce) = nonce else {
        return Err("non-string preview nonces".into());
    };
    let action = Value::String(format!("post_preview_{}", id.to_int()).into_bytes());
    let token = if ctx.current_user == 0 {
        Vec::new()
    } else {
        wprs_auth::cookie::session_token(logged_in)
    };
    let user = ctx.current_user;
    let valid = wprs_auth::cookie::wp_verify_nonce(ctx, nonce, &action, user, &token)
        .map_err(|e| e.to_string())?;
    if valid.is_none() {
        // wp_die( __( 'Sorry, you are not allowed to preview drafts.' ), 403 ).
        return login::die_page(
            ctx,
            b"WordPress &rsaquo; Error",
            b"<div class=\"wp-die-message\">Sorry, you are not allowed to preview drafts.</div>",
            403,
            Vec::new(),
        )
        .map(Some);
    }
    ctx.show_post_preview = true;
    Ok(None)
}

/// index.php front controller for GET requests that the ported layers cover.
/// functions.php::do_favicon: redirect to the site icon or the default
/// WordPress logo, after WP::send_headers and the template_redirect Link headers.
fn do_favicon(
    ctx: &mut Ctx,
    main: &wprs_query::wp_query::WpQuery,
) -> Result<wprs_feeds::Response, String> {
    wprs_hooks::do_action(ctx, "do_faviconico", &[]);
    if option_text(ctx, "site_icon") != b"" && option_text(ctx, "site_icon") != b"0" {
        return Err("Theme rendering is not implemented: site icon favicons".into());
    }
    let fallback = login::includes_url(ctx, "images/w-logo-gray-white-bg.png")?;
    let url = match wprs_hooks::apply_filters(
        ctx,
        "get_site_icon_url",
        wprs_php::Value::String(fallback),
        &[wprs_php::Value::Int(32), wprs_php::Value::Int(0)],
    ) {
        wprs_php::Value::String(url) => url,
        _ => return Err("Theme rendering is not implemented: non-string site icon URLs".into()),
    };
    let charset = String::from_utf8_lossy(&option_text(ctx, "blog_charset")).into_owned();
    let mut headers = vec![(
        "Content-Type".to_string(),
        format!("text/html; charset={charset}"),
    )];
    headers.extend(wprs_theme::page::link_headers(ctx, main).map_err(|e| e.to_string())?);
    login::redirect(ctx, headers, url, 302)
}

/// canonical.php::wp_redirect_admin_locations.
fn wp_redirect_admin_locations(
    ctx: &mut Ctx,
    main: &wprs_query::wp_query::WpQuery,
) -> Result<Option<wprs_feeds::Response>, String> {
    let rw = wprs_query::rewrite::Rewrite::load(ctx).map_err(|e| e.to_string())?;
    if !(main.flags.is_404 && rw.using_permalinks()) {
        return Ok(None);
    }
    let uri = ctx.request_uri.clone();
    let mut requested = uri.as_slice();
    while let Some(rest) = requested
        .strip_suffix(b"/")
        .or_else(|| requested.strip_suffix(b"\\"))
    {
        requested = rest;
    }
    let requested = requested.to_vec();
    // Headers already sent: WP::send_headers (Content-Type, 404 nocache) and
    // the priority-11 rest_output_link_header / wp_shortlink_header.
    let charset = String::from_utf8_lossy(&option_text(ctx, "blog_charset")).into_owned();
    let mut headers = vec![(
        "Content-Type".to_string(),
        format!("text/html; charset={charset}"),
    )];
    headers.push(("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()));
    headers.push((
        "Cache-Control".into(),
        "no-cache, must-revalidate, max-age=0, no-store, private".into(),
    ));
    headers.extend(wprs_theme::page::link_headers(ctx, main).map_err(|e| e.to_string())?);
    let admins = [
        login::home_url_relative(ctx, "wp-admin")?,
        login::home_url_relative(ctx, "dashboard")?,
        login::home_url_relative(ctx, "admin")?,
        login::site_url(ctx, "dashboard", Some("relative"))?,
        login::site_url(ctx, "admin", Some("relative"))?,
    ];
    if admins.contains(&requested) {
        let location = login::admin_url(ctx, "", "admin")?;
        return login::redirect(ctx, headers, location, 302).map(Some);
    }
    let logins = [
        login::home_url_relative(ctx, "wp-login.php")?,
        login::home_url_relative(ctx, "login.php")?,
        login::home_url_relative(ctx, "login")?,
        login::site_url(ctx, "login", Some("relative"))?,
    ];
    if logins.contains(&requested) {
        let location = login::wp_login_url(ctx)?;
        return login::redirect(ctx, headers, location, 302).map(Some);
    }
    Ok(None)
}

/// The PHP files in the WordPress root directory.
const ROOT_PHP_FILES: &[&str] = &[
    "/index.php",
    "/wp-activate.php",
    "/wp-blog-header.php",
    "/wp-comments-post.php",
    "/wp-config-sample.php",
    "/wp-config.php",
    "/wp-cron.php",
    "/wp-links-opml.php",
    "/wp-load.php",
    "/wp-login.php",
    "/wp-mail.php",
    "/wp-settings.php",
    "/wp-signup.php",
    "/wp-trackback.php",
    "/xmlrpc.php",
];

/// A request the web server hands to index.php (WordPress's rewrite rules
/// send what is not a file or directory there) although it looks like
/// another entry point: a root-level `.php` name that is not a file, or a
/// core directory without its trailing slash. Encoded and dot-segment
/// paths stay refused.
fn reaches_index(path: &str) -> bool {
    if matches!(path, "/wp-admin" | "/wp-content" | "/wp-includes") {
        return true;
    }
    // assets::serve answers what exists under the asset directories; a
    // request that gets this far there is not a file.
    if [
        "/wp-content/",
        "/wp-includes/",
        "/wp-admin/js/",
        "/wp-admin/css/",
        "/wp-admin/images/",
    ]
    .iter()
    .any(|prefix| path.starts_with(prefix))
    {
        return true;
    }
    path.ends_with(".php")
        && path.len() > ".php".len() + 1
        && path[1..].bytes().all(|c| c != b'/' && c != b'%')
        && !path.starts_with("/.")
        && !ROOT_PHP_FILES.contains(&path)
}

fn dispatch(
    ctx: &mut Ctx,
    path: &str,
    query: &str,
) -> Result<Option<wprs_feeds::Response>, String> {
    // check_theme_switched() on init (priority 99) of every WordPress load.
    admin::check_theme_switched(ctx)?;
    if path == "/wp-admin/admin-ajax.php" {
        return admin_ajax(ctx, query);
    }
    if path == "/xmlrpc.php" {
        return xmlrpc::serve(ctx, query);
    }
    if path == "/wp-login.php" {
        return login::serve(ctx, query);
    }
    if path == "/wp-comments-post.php" {
        return comment_post::serve(ctx);
    }
    if path == "/wp-cron.php" {
        return cron::serve(ctx, query);
    }
    // wp-config.php and wp-load.php only bootstrap WordPress (wp-settings.php,
    // init) and print nothing; PHP's default_mimetype and default_charset
    // give the only header.
    if matches!(path, "/wp-config.php" | "/wp-load.php") && ctx.method == "GET" {
        return Ok(Some(wprs_feeds::Response {
            status: 200,
            headers: vec![("Content-Type".into(), "text/html; charset=UTF-8".into())],
            body: Vec::new(),
        }));
    }
    if path == "/wp-links-opml.php" {
        return opml::serve(ctx);
    }
    if let Some(response) = admin::serve(ctx, path, query)? {
        return Ok(Some(response));
    }
    // Requests that do not map to a file reach index.php through the rewrite
    // rules; other PHP entry points (wp-login.php, xmlrpc.php, wp-admin/*)
    // are not served by this front controller. Public assets were handled
    // before database checkout.
    // wp-trackback.php runs wp( array( 'tb' => '1' ) ) itself, without the
    // template loader.
    let trackback_entry = path == "/wp-trackback.php" && ctx.method == "GET";
    let other_entry_point = (path.ends_with(".php") && path != "/index.php" && !trackback_entry)
        || path.starts_with("/wp-admin")
        || path.starts_with("/wp-content/")
        || path.starts_with("/wp-includes/");
    if other_entry_point && !reaches_index(path) {
        return Ok(None);
    }
    // Array query arguments (`p[]=1`) become nested PHP arrays; code that
    // cannot handle an array value fails explicitly (Unsupported).
    let mut get = match wprs_php::functions::parse_str(query.as_bytes()) {
        Some(get) => get,
        None => {
            if trackback_entry {
                return Ok(None);
            }
            let get = wprs_php::functions::parse_str_arrays(query.as_bytes());
            if let Some(wprs_php::Value::String(route)) =
                get.get(&wprs_php::Key::from_bytes(b"rest_route".to_vec()))
                && !route.is_empty()
                && route != b"0"
                && (path == "/" || path == "/index.php")
            {
                wprs_theme::classic::load_theme(ctx).map_err(|error| error.to_string())?;
                wprs_feeds::robots::init(ctx).map_err(|error| error.to_string())?;
                wprs_theme::classic::init(ctx).map_err(|error| error.to_string())?;
                let route = wprs_php::Value::String(route.clone());
                return wprs_rest::serve(ctx, &route, &get)
                    .map(Some)
                    .map_err(|error| error.to_string());
            }
            get
        }
    };
    // wp-settings.php: the active classic theme's functions.php and
    // after_setup_theme run before init.
    wprs_theme::classic::load_theme(ctx).map_err(|error| error.to_string())?;
    wprs_feeds::robots::init(ctx).map_err(|error| error.to_string())?;
    wprs_theme::classic::init(ctx).map_err(|error| error.to_string())?;
    let post = wprs_php::PhpArray::new();
    let s_nonempty = get
        .get(&wprs_php::Key::from_bytes(b"s".to_vec()))
        .is_some_and(|v| !matches!(v, wprs_php::Value::String(s) if s.is_empty() || s == b"0"));
    let mut wp = wprs_query::wp::Wp::default();
    let mut main = wprs_query::wp_query::WpQuery::new_main(s_nonempty);
    if trackback_entry {
        // $extra_query_vars take precedence over $_GET; with no $_POST the
        // GET value is used the same way.
        get.insert(
            wprs_php::Key::from_bytes(b"tb".to_vec()),
            wprs_php::Value::String(b"1".to_vec()),
        );
    }
    wp.parse_request(
        ctx,
        &wprs_query::wp::Request {
            get: &get,
            post: &post,
            path,
            script: if trackback_entry {
                "wp-trackback.php"
            } else {
                "index.php"
            },
        },
    )
    .map_err(|e| e.to_string())?;
    if get
        .get(&wprs_php::Key::from_bytes(b"preview_id".to_vec()))
        .is_some()
        && get
            .get(&wprs_php::Key::from_bytes(b"preview_nonce".to_vec()))
            .is_some()
        && wp
            .query_vars
            .get(&wprs_php::Key::from_bytes(b"rest_route".to_vec()))
            .is_some_and(|route| route.to_bool())
    {
        return Err("preview nonces on REST requests".into());
    }
    // rest_api_loaded runs on the parse_request action.
    if let Some(route) = wp
        .query_vars
        .get(&wprs_php::Key::from_bytes(b"rest_route".to_vec()))
        .filter(|route| route.to_bool())
        .cloned()
    {
        return wprs_rest::serve(ctx, &route, &get)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    if ctx.method != "GET" {
        return Ok(None);
    }
    let names = wprs_auth::cookie::CookieNames::new(&option_text(ctx, "siteurl"));
    let cookie = |name: &str| {
        ctx.cookies
            .iter()
            .find(|(n, _)| n == name.as_bytes())
            .map(|(_, v)| v.clone())
    };
    let auth = cookie(&names.auth);
    let logged = cookie(&names.logged_in);
    ctx.current_user = wprs_auth::cookie::determine_current_user(
        ctx,
        auth.as_deref(),
        logged.as_deref(),
        false,
        false,
    )
    .map_err(|e| e.to_string())?;
    // _show_post_preview() on init: a preview_id/preview_nonce pair must
    // verify for the current session, or the request dies.
    if let Some(response) = show_post_preview(ctx, &get, logged.as_deref())? {
        return Ok(Some(response));
    }
    wp.query_posts(ctx, &mut main).map_err(|e| e.to_string())?;
    wp.handle_404(ctx, &mut main).map_err(|e| e.to_string())?;
    {
        // WP::send_headers: status_header( (int) $query_vars['error'] ).
        let error = wp
            .query_vars
            .get(&wprs_php::Key::from_bytes(b"error".to_vec()))
            .map_or(0, wprs_php::Value::to_int);
        if error != 0 && error != 404 {
            return Err(format!(
                "Theme rendering is not implemented: error={error} status headers"
            ));
        }
        let state = wprs_theme::ThemeContext::theme_state(ctx);
        state.sent_404 = wp.status == 404 || error == 404;
    }
    if trackback_entry {
        return wprs_theme::trackback_entry(ctx, &main)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    if main.flags.is_home
        && query.is_empty()
        && let Some(response) =
            wprs_feeds::canonical::plain_front_page(ctx, path).map_err(|error| error.to_string())?
    {
        return Ok(Some(response));
    }
    // template_redirect: redirect_canonical, then WP_Sitemaps::render_sitemaps
    // (both priority 10), then wp_redirect_admin_locations (priority 1000),
    // before the template loader's robots, feed and theme output.
    if let Some(response) =
        wprs_theme::template_redirect(ctx, &mut main).map_err(|error| error.to_string())?
    {
        return Ok(Some(response));
    }
    match wprs_feeds::sitemaps::render_sitemaps(ctx, &main.vars.clone())
        .map_err(|error| error.to_string())?
    {
        Some(wprs_feeds::sitemaps::Outcome::Render(response)) => return Ok(Some(response)),
        Some(wprs_feeds::sitemaps::Outcome::NotFound) => {
            // WP_Sitemaps::send_404: set_404, status_header( 404 ), nocache_headers.
            main.set_404(ctx);
            wprs_theme::ThemeContext::theme_state(ctx).sent_404 = true;
        }
        None => {}
    }
    if let Some(response) = wp_redirect_admin_locations(ctx, &main)? {
        return Ok(Some(response));
    }
    if main.flags.is_robots {
        return wprs_feeds::robots::serve(ctx)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    if main.flags.is_favicon {
        return do_favicon(ctx, &main).map(Some);
    }
    if main.flags.is_trackback && !main.flags.is_feed {
        return wprs_theme::trackback(ctx, &main)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    if !main.flags.is_feed {
        return wprs_theme::serve(ctx, &main)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    // do_feed_rdf() and do_feed_rss() load the posts templates for comment
    // feeds too.
    let posts_template = matches!(
        main.vars
            .get(&wprs_php::Key::from_bytes(b"feed".to_vec())),
        Some(wprs_php::Value::String(feed)) if feed == b"rdf" || feed == b"rss"
    );
    if main.flags.is_comment_feed && !posts_template {
        return wprs_theme::comment_feed::serve(ctx, &wp, &main)
            .map(Some)
            .map_err(|e| e.to_string());
    }
    if main.flags.is_404
        || main.flags.is_search
        || main.flags.is_home
        || main.flags.is_singular
        || main.flags.is_archive
        || main.flags.is_post_type_archive
        || main.flags.is_tax
    {
        let title = wprs_theme::page::feed_document_title(ctx, &main).map_err(|e| e.to_string())?;
        wprs_feeds::FeedContext::feed_state(ctx).document_title = Some(title);
    }
    // The feed template reads the global $wp_query, which is the feed's query.
    ctx.theme.main = Some(main.clone());
    let links = wprs_theme::page::link_headers(ctx, &main).map_err(|e| e.to_string())?;
    wprs_feeds::FeedContext::feed_state(ctx).link_headers = Some(links);
    wprs_feeds::rss2::serve(ctx, &wp, &main)
        .map(Some)
        .map_err(|e| e.to_string())
}

impl wprs_model::user::UserContext for Ctx {
    fn blog_prefix(&self) -> String {
        self.database.prefix().to_string()
    }
}

impl wprs_admin::install::InstallContext for Ctx {
    fn insert_initial_options(
        &mut self,
        rows: &[wprs_admin::install::InitialOption],
    ) -> Result<(), wprs_options::OptionError> {
        self.database
            .insert_initial_options(&mut self.connection, rows)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn delete_obsolete_rss_options(&mut self) -> Result<(), wprs_options::OptionError> {
        self.database
            .delete_obsolete_rss_options(&mut self.connection)
            .map_err(|_| wprs_options::OptionError::Database)
    }
}
