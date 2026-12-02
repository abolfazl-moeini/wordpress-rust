#![forbid(unsafe_code)]

pub mod date;
pub mod helpers;
#[path = "admin_includes/schema.rs"]
pub mod schema;
#[path = "wpdb/session.rs"]
pub mod session;

use mysql::{OptsBuilder, Pool, PoolConstraints, PoolOpts, PooledConn, prelude::Queryable};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    error::Error,
    fmt,
    sync::{
        Arc, OnceLock, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// Re-ping a clean pooled connection only after it has been idle this many seconds.
const IDLE_PING_SECS: u64 = 30;
/// Prepared statement cache capacity per pooled MySQL connection (mysql default is 32).
const STMT_CACHE_SIZE: usize = 256;

fn monotonic_secs() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs()
}

pub use date::WpDateTime;
pub type OptionRows = Vec<(Vec<u8>, Vec<u8>)>;
pub use session::{compatible_sql_modes, determine_charset};

/// Callback invoked whenever a mutating SQL statement executes through
/// [`Connection`], enabling process-wide caches to invalidate affected groups.
pub type WriteObserver = Arc<dyn Fn(&str) + Send + Sync>;

fn leading_sql_keyword(sql: &str) -> &str {
    let mut rest = sql.trim_start();
    while let Some(after) = rest.strip_prefix("/*") {
        let Some(end) = after.find("*/") else {
            break;
        };
        rest = after[end + 2..].trim_start();
    }
    rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()
        .unwrap_or("")
}

fn contains_ascii_icase(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return false;
    }
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

fn sql_may_write(sql: &str) -> bool {
    let kw = leading_sql_keyword(sql);
    !(kw.eq_ignore_ascii_case("SELECT")
        || kw.eq_ignore_ascii_case("SHOW")
        || kw.eq_ignore_ascii_case("DESCRIBE")
        || kw.eq_ignore_ascii_case("DESC")
        || kw.eq_ignore_ascii_case("EXPLAIN")
        || kw.eq_ignore_ascii_case("SET")
        || kw.eq_ignore_ascii_case("USE"))
}

fn sql_may_dirty_session(sql: &str) -> bool {
    let kw = leading_sql_keyword(sql);
    if kw.eq_ignore_ascii_case("SET")
        || kw.eq_ignore_ascii_case("USE")
        || kw.eq_ignore_ascii_case("START")
        || kw.eq_ignore_ascii_case("BEGIN")
        || kw.eq_ignore_ascii_case("COMMIT")
        || kw.eq_ignore_ascii_case("ROLLBACK")
        || kw.eq_ignore_ascii_case("LOCK")
        || kw.eq_ignore_ascii_case("UNLOCK")
        || kw.eq_ignore_ascii_case("PREPARE")
        || kw.eq_ignore_ascii_case("DEALLOCATE")
        || kw.eq_ignore_ascii_case("SAVEPOINT")
        || kw.eq_ignore_ascii_case("XA")
        || kw.eq_ignore_ascii_case("FLUSH")
        || kw.eq_ignore_ascii_case("RESET")
    {
        return true;
    }
    sql.contains(":=")
        || contains_ascii_icase(sql, "temporary")
        || contains_ascii_icase(sql, "get_lock")
        || contains_ascii_icase(sql, "release_lock")
}

/// A checked-out pooled MySQL connection with optional per-request SQL
/// counting and statement logging (zero-allocation when logging is off).
///
/// Connections obtained via [`Database::lazy_connection`] defer checking out a
/// pooled MySQL socket until the first actual SQL statement runs, so requests
/// served completely from shared memory caches incur zero database pool locks.
type ConfiguredConns = Arc<RwLock<HashMap<u32, Arc<AtomicU64>>>>;

pub struct Connection {
    inner: Option<PooledConn>,
    conn_id: u32,
    lazy_db: Option<Database>,
    configured_connections: ConfiguredConns,
    last_active: Option<Arc<AtomicU64>>,
    write_observer: Option<WriteObserver>,
    dirty_session: bool,
    query_count: usize,
    record_queries: bool,
    queries: Vec<String>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        if self.dirty_session {
            if let Some(inner) = self.inner.as_mut() {
                inner.reset_connection(true);
                if let Ok(mut map) = self.configured_connections.write() {
                    map.remove(&self.conn_id);
                }
            }
        } else if let Some(last_active) = &self.last_active {
            last_active.store(monotonic_secs(), Ordering::Relaxed);
        }
    }
}

impl Connection {
    fn new(
        inner: PooledConn,
        configured_connections: ConfiguredConns,
        last_active: Option<Arc<AtomicU64>>,
        write_observer: Option<WriteObserver>,
    ) -> Self {
        let conn_id = inner.as_ref().connection_id();
        Self {
            inner: Some(inner),
            conn_id,
            lazy_db: None,
            configured_connections,
            last_active,
            write_observer,
            dirty_session: false,
            query_count: 0,
            record_queries: false,
            queries: Vec::new(),
        }
    }

    fn lazy(db: Database) -> Self {
        let configured_connections = Arc::clone(&db.configured_connections);
        let write_observer = db.write_observer.clone();
        Self {
            inner: None,
            conn_id: 0,
            lazy_db: Some(db),
            configured_connections,
            last_active: None,
            write_observer,
            dirty_session: false,
            query_count: 0,
            record_queries: false,
            queries: Vec::new(),
        }
    }

    fn ensure_connected(&mut self) -> mysql::Result<&mut PooledConn> {
        if self.inner.is_none() {
            let db = self.lazy_db.clone().ok_or_else(|| {
                mysql::Error::IoError(std::io::Error::new(
                    std::io::ErrorKind::NotConnected,
                    "lazy connection missing database handle",
                ))
            })?;
            let mut connected = db.connection().map_err(|_| {
                mysql::Error::IoError(std::io::Error::new(
                    std::io::ErrorKind::ConnectionRefused,
                    "Could not check out pooled database connection",
                ))
            })?;
            self.inner = connected.inner.take();
            self.conn_id = connected.conn_id;
            self.last_active = connected.last_active.take();
            self.dirty_session = connected.dirty_session;
        }
        Ok(self.inner.as_mut().expect("connection initialized"))
    }

    /// Returns true if this connection has executed session-mutating SQL
    /// (transactions, temporary tables, `SET`, locks, or errors).
    pub fn is_dirty_session(&self) -> bool {
        self.dirty_session
    }

    pub fn set_record_queries(&mut self, enabled: bool) {
        self.record_queries = enabled;
    }

    pub fn reset_query_stats(&mut self) {
        self.query_count = 0;
        self.queries.clear();
    }

    pub fn query_count(&self) -> usize {
        self.query_count
    }

    pub fn queries(&self) -> &[String] {
        &self.queries
    }

    fn record(&mut self, sql: &str) {
        self.query_count += 1;
        if self.record_queries {
            self.queries.push(sql.to_owned());
        }
        if !self.dirty_session && sql_may_dirty_session(sql) {
            self.dirty_session = true;
        }
    }

    fn finish_sql<T>(&mut self, sql: &str, result: mysql::Result<T>) -> mysql::Result<T> {
        if result.is_err() {
            self.dirty_session = true;
        }
        if let Some(observer) = &self.write_observer
            && sql_may_write(sql)
        {
            observer(sql);
        }
        result
    }

    fn query<T, Q>(&mut self, query: Q) -> mysql::Result<Vec<T>>
    where
        Q: AsRef<str>,
        T: mysql::prelude::FromRow,
    {
        let sql = query.as_ref();
        self.record(sql);
        let result = self.ensure_connected().and_then(|conn| conn.query(sql));
        self.finish_sql(sql, result)
    }

    fn query_first<T, Q>(&mut self, query: Q) -> mysql::Result<Option<T>>
    where
        Q: AsRef<str>,
        T: mysql::prelude::FromRow,
    {
        let sql = query.as_ref();
        self.record(sql);
        let result = self
            .ensure_connected()
            .and_then(|conn| conn.query_first(sql));
        self.finish_sql(sql, result)
    }

    fn query_drop<Q>(&mut self, query: Q) -> mysql::Result<()>
    where
        Q: AsRef<str>,
    {
        let sql = query.as_ref();
        self.record(sql);
        let result = self
            .ensure_connected()
            .and_then(|conn| conn.query_drop(sql));
        self.finish_sql(sql, result)
    }

    fn exec<T, Q, P>(&mut self, query: Q, params: P) -> mysql::Result<Vec<T>>
    where
        Q: AsRef<str>,
        P: Into<mysql::Params>,
        T: mysql::prelude::FromRow,
    {
        let sql = query.as_ref();
        self.record(sql);
        let result = self
            .ensure_connected()
            .and_then(|conn| conn.exec(sql, params));
        self.finish_sql(sql, result)
    }

    fn exec_first<T, Q, P>(&mut self, query: Q, params: P) -> mysql::Result<Option<T>>
    where
        Q: AsRef<str>,
        P: Into<mysql::Params>,
        T: mysql::prelude::FromRow,
    {
        let sql = query.as_ref();
        self.record(sql);
        let result = self
            .ensure_connected()
            .and_then(|conn| conn.exec_first(sql, params));
        self.finish_sql(sql, result)
    }

    fn exec_drop<Q, P>(&mut self, query: Q, params: P) -> mysql::Result<()>
    where
        Q: AsRef<str>,
        P: Into<mysql::Params>,
    {
        let sql = query.as_ref();
        self.record(sql);
        let result = self
            .ensure_connected()
            .and_then(|conn| conn.exec_drop(sql, params));
        self.finish_sql(sql, result)
    }

    fn exec_batch<Q, P, I>(&mut self, query: Q, params: I) -> mysql::Result<()>
    where
        Q: AsRef<str>,
        P: Into<mysql::Params>,
        I: IntoIterator<Item = P>,
    {
        let sql = query.as_ref();
        self.record(sql);
        let result = self
            .ensure_connected()
            .and_then(|conn| conn.exec_batch(sql, params));
        self.finish_sql(sql, result)
    }

    fn last_insert_id(&self) -> u64 {
        self.inner.as_ref().map_or(0, |c| c.last_insert_id())
    }

    fn affected_rows(&self) -> u64 {
        self.inner.as_ref().map_or(0, |c| c.affected_rows())
    }
}

/// Pinned wp-includes/version.php::$wp_db_version; no legacy schema upgrades.
pub const DB_VERSION: &str = "61833";
/// SPEC §5.1 marker for databases initialized for the Rust stored-value format.
pub const WPRS_DB_VERSION: &str = "1";

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatabaseConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    pub socket: Option<String>,
    pub name: String,
    pub user: String,
    pub password: String,
    #[serde(default = "default_charset")]
    pub charset: String,
    #[serde(default)]
    pub collate: String,
    #[serde(default = "default_prefix")]
    pub prefix: String,
    #[serde(default = "default_pool_max")]
    pub pool_max: usize,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u64,
}

fn default_host() -> String {
    "localhost".into()
}
fn default_port() -> u16 {
    3306
}
fn default_charset() -> String {
    "utf8mb4".into()
}
fn default_prefix() -> String {
    "wp_".into()
}
fn default_pool_max() -> usize {
    32
}
fn default_timeout() -> u64 {
    10
}

impl fmt::Debug for DatabaseConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DatabaseConfig")
            .field("connection", &"[redacted]")
            .field("prefix", &self.prefix)
            .field("charset", &self.charset)
            .field("collate", &self.collate)
            .field("pool_max", &self.pool_max)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub enum DbError {
    Configuration(&'static str),
    Connection,
    Query(&'static str),
    UnsupportedServer,
    MissingMarker,
    MarkerVersion,
    SchemaVersion,
    NonemptyInstall,
    InstallBusy,
}

impl fmt::Display for DbError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Configuration(message) => message,
            Self::NonemptyInstall => "Fresh schema creation requires an empty database; existing tables or views will not be changed",
            Self::InstallBusy => "Another schema installer holds the database lock",
            Self::Connection => "Could not connect to the configured MySQL database",
            Self::Query(operation) => operation,
            Self::UnsupportedServer => "Requires MySQL 8.0+ or MariaDB 10.6+",
            Self::MissingMarker => "Database has no wprs_db_version marker. Databases made by PHP WordPress are not supported. Create a fresh WordPress Rust database; WXR import/export is deferred",
            Self::MarkerVersion => "Unsupported wprs_db_version; no migration is available",
            Self::SchemaVersion => "Database db_version does not match the pinned WordPress schema; legacy upgrades are not supported",
        })
    }
}
impl Error for DbError {}

impl DatabaseConfig {
    /// Validation follows wp-includes/class-wpdb.php::set_prefix. Charset names
    /// are SQL identifiers, and SPEC §5.2 requires utf8mb4 throughout.
    pub fn validate(&self) -> Result<(), DbError> {
        if !self
            .prefix
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return Err(DbError::Configuration(
                "Table prefix may contain only ASCII letters, digits and underscores",
            ));
        }
        if !matches!(self.charset.as_str(), "utf8" | "utf8mb4") {
            return Err(DbError::Configuration(
                "Database charset must be utf8mb4 (legacy utf8 is upgraded)",
            ));
        }
        if !self
            .collate
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return Err(DbError::Configuration(
                "Invalid database collation identifier",
            ));
        }
        if self.name.is_empty() || self.user.is_empty() || self.host.is_empty() || self.port == 0 {
            return Err(DbError::Configuration(
                "Database name, user, host and port must be configured",
            ));
        }
        if !(1..=256).contains(&self.pool_max) || !(1..=300).contains(&self.timeout_seconds) {
            return Err(DbError::Configuration(
                "Database pool_max must be 1..256 and timeout_seconds 1..300",
            ));
        }
        Ok(())
    }
}

/// Outcome of [`Database::setup_probe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupProbe {
    ConnectFailed,
    SelectFailed,
    /// `SELECT $prefix` succeeded: the prefix is a value, not an identifier.
    PrefixParses,
    Ready,
}

/// Blocking pool shared by immutable boot state. Connections belong to individual
/// requests and never hold user/request globals between checkouts.
#[derive(Clone)]
pub struct Database {
    pool: Pool,
    base_prefix: String,
    prefix: String,
    charset: String,
    collate: String,
    timeout: Duration,
    configured_connections: ConfiguredConns,
    cached_sql_mode: Arc<OnceLock<String>>,
    write_observer: Option<WriteObserver>,
}

#[derive(Debug, Serialize)]
pub struct SessionInfo {
    pub charset: String,
    pub connection_charset: String,
    pub results_charset: String,
    pub collate: String,
    pub sql_modes: Vec<String>,
    pub server_version: String,
}

#[derive(Debug, Serialize)]
pub struct PoolProbe {
    pub initial: SessionInfo,
    pub reused: SessionInfo,
    pub same_connection: bool,
    pub request_variable_cleared: bool,
    pub zero_date_roundtrip: bool,
}

impl Database {
    /// Boot adaptation of wp-includes/class-wpdb.php::db_connect and SPEC §5.1.
    /// This is read-only: never create, migrate or mark an existing database.
    pub fn connect(config: &DatabaseConfig) -> Result<Self, DbError> {
        let database = Self::open(config)?;
        let mut connection = database.connection()?;
        database.verify_schema(&mut connection)?;
        drop(connection);
        Ok(database)
    }

    /// setup-config.php's checks of submitted settings, as wpdb::db_connect()
    /// and wpdb::select() report them, then `SELECT $prefix`, which must not
    /// parse as a value. Uses one unpooled connection.
    pub fn setup_probe(config: &DatabaseConfig) -> SetupProbe {
        let timeout = Duration::from_secs(config.timeout_seconds);
        let options = OptsBuilder::new()
            .ip_or_hostname(Some(config.host.clone()))
            .tcp_port(config.port)
            .socket(config.socket.clone())
            .prefer_socket(config.socket.is_some())
            .user(Some(config.user.clone()))
            .pass(Some(config.password.clone()))
            .tcp_connect_timeout(Some(timeout))
            .read_timeout(Some(timeout))
            .write_timeout(Some(timeout));
        let Ok(mut connection) = mysql::Conn::new(options) else {
            return SetupProbe::ConnectFailed;
        };
        if config.name.is_empty()
            || connection
                .query_drop(format!("USE `{}`", config.name.replace('`', "``")))
                .is_err()
        {
            return SetupProbe::SelectFailed;
        }
        if !config
            .prefix
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return SetupProbe::PrefixParses;
        }
        match connection.query_drop(format!("SELECT {}", config.prefix)) {
            Ok(()) => SetupProbe::PrefixParses,
            Err(_) => SetupProbe::Ready,
        }
    }

    /// wp-admin/install.php setup mode: a connection to a database with no
    /// tables or views at all. Returns None for any other database, which
    /// startup keeps refusing through `connect` (SPEC §5.1).
    pub fn open_empty(config: &DatabaseConfig) -> Result<Option<Self>, DbError> {
        let database = Self::open(config)?;
        let mut connection = database.connection()?;
        let tables: Vec<mysql::Row> = connection
            .query("SHOW FULL TABLES")
            .map_err(|_| DbError::Query("Could not inspect the database for setup"))?;
        drop(connection);
        Ok(tables.is_empty().then_some(database))
    }

    /// Installer-only connection. Normal runtime startup must use connect and
    /// its ownership/version gate; this function is deliberately private.
    fn open(config: &DatabaseConfig) -> Result<Self, DbError> {
        config.validate()?;
        let timeout = Duration::from_secs(config.timeout_seconds);
        let constraints = PoolConstraints::new(0, config.pool_max)
            .ok_or(DbError::Configuration("Invalid database pool bounds"))?;
        let options = OptsBuilder::new()
            .ip_or_hostname(Some(config.host.clone()))
            .tcp_port(config.port)
            .socket(config.socket.clone())
            .prefer_socket(config.socket.is_some())
            .db_name(Some(config.name.clone()))
            .user(Some(config.user.clone()))
            .pass(Some(config.password.clone()))
            .tcp_connect_timeout(Some(timeout))
            .read_timeout(Some(timeout))
            .write_timeout(Some(timeout))
            .tcp_nodelay(true)
            .tcp_keepalive_time_ms(Some(60_000))
            .stmt_cache_size(Some(STMT_CACHE_SIZE))
            .pool_opts(
                PoolOpts::default()
                    .with_constraints(constraints)
                    .with_reset_connection(false)
                    .with_check_health(false),
            );
        let pool = Pool::new(options).map_err(|_| DbError::Connection)?;
        let (charset, collate) = determine_charset(&config.charset, &config.collate);
        let database = Self {
            pool,
            base_prefix: config.prefix.clone(),
            prefix: config.prefix.clone(),
            charset,
            collate,
            timeout,
            configured_connections: Arc::new(RwLock::new(HashMap::new())),
            cached_sql_mode: Arc::new(OnceLock::new()),
            write_observer: None,
        };
        let mut connection = database.connection()?;
        let version: String = connection
            .query_first("SELECT VERSION()")
            .map_err(|_| DbError::Query("Could not read database server version"))?
            .ok_or(DbError::UnsupportedServer)?;
        if !supported_server(&version) {
            return Err(DbError::UnsupportedServer);
        }
        drop(connection);
        Ok(database)
    }

    /// Fresh-install schema stage of wp-admin/includes/upgrade.php::make_db_current_silent.
    /// Creates only the pinned single-site DDL in an empty database. Default
    /// options, roles and content are a later stage: no marker is written here.
    /// MySQL DDL commits implicitly; a failed install leaves an unmarked partial
    /// schema for inspection, and retries refuse it rather than dropping data.
    pub fn create_fresh_schema(config: &DatabaseConfig) -> Result<usize, DbError> {
        Self::initialize_fresh(config, |_, connection| (connection, Ok(())))
    }

    /// Hold the installer lock across schema creation and data initialization.
    /// DDL stays unmarked on failure; data writes are transactional. Returning
    /// the same connection lets this boundary commit/roll back and release the
    /// lock even when the initializer fails. Only a full installer may add the
    /// ownership marker; the defaults stage deliberately does not.
    pub fn initialize_fresh<F>(config: &DatabaseConfig, initialize: F) -> Result<usize, DbError>
    where
        F: FnOnce(Self, Connection) -> (Connection, Result<(), DbError>),
    {
        config.validate()?;
        let (charset, collate) = determine_charset(&config.charset, &config.collate);
        let statements = schema::single_site(&config.prefix, &charset, &collate)?;
        let database = Self::open(config)?;
        let mut connection = database.connection()?;
        // Lock the entire database, since even an unrelated table disqualifies
        // it as empty. SHA2 produces a bounded, credential-free lock name.
        let locked: Option<u8> = connection
            .query_first("SELECT GET_LOCK(SHA2(CONCAT('wprs-install:', DATABASE()), 256), 0)")
            .map_err(|_| DbError::Query("Could not acquire fresh installer lock"))?;
        if locked != Some(1) {
            return Err(DbError::InstallBusy);
        }
        let result = (|| {
            let tables: Vec<mysql::Row> = connection
                .query("SHOW FULL TABLES")
                .map_err(|_| DbError::Query("Could not inspect fresh installer database"))?;
            if !tables.is_empty() {
                return Err(DbError::NonemptyInstall);
            }
            for statement in &statements {
                connection.query_drop(statement)
                    .map_err(|_| DbError::Query("Could not create fresh schema; partial tables may remain and no ownership marker was written"))?;
            }
            Ok(statements.len())
        })();
        let result = match result {
            Ok(count) => match connection.query_drop("START TRANSACTION") {
                Ok(()) => {
                    let (returned, initialized) = initialize(database.clone(), connection);
                    connection = returned;
                    match initialized {
                        Ok(()) => connection.query_drop("COMMIT").map(|()| count).map_err(|_| {
                            let _ = connection.query_drop("ROLLBACK");
                            DbError::Query("Could not commit installer data; no ownership marker was written")
                        }),
                        Err(error) => {
                            let _ = connection.query_drop("ROLLBACK");
                            Err(error)
                        }
                    }
                }
                Err(_) => Err(DbError::Query("Could not begin installer data transaction")),
            },
            Err(error) => Err(error),
        };
        let release: Result<Option<u8>, _> = connection
            .query_first("SELECT RELEASE_LOCK(SHA2(CONCAT('wprs-install:', DATABASE()), 256))");
        if result.is_ok() && !matches!(release, Ok(Some(1))) {
            return Err(DbError::Query(
                "Fresh schema was created but installer lock release failed",
            ));
        }
        result
    }

    /// Attach a SQL write observer invoked after every non-read SQL statement
    /// executed through connections checked out from this handle.
    pub fn with_write_observer(&self, observer: WriteObserver) -> Self {
        let mut cloned = self.clone();
        cloned.write_observer = Some(observer);
        cloned
    }

    /// Lightweight readiness check against the connection pool (`SELECT 1`).
    pub fn ping(&self) -> Result<(), DbError> {
        let mut conn = self.connection()?;
        let _: Option<u8> = conn
            .query_first("SELECT 1")
            .map_err(|_| DbError::Connection)?;
        Ok(())
    }

    /// Create a lazy connection handle that defers pool checkout until the
    /// first SQL statement executes.
    pub fn lazy_connection(&self) -> Connection {
        Connection::lazy(self.clone())
    }

    /// wp-includes/class-wpdb.php::set_charset and set_sql_mode default behavior.
    /// Already-configured clean pooled connections skip redundant `COM_PING`,
    /// `SET NAMES`, and `sql_mode` roundtrips; connections idle for longer than
    /// `IDLE_PING_SECS` are health-checked before reuse, and any connection whose
    /// session state is dirtied (`SET`, `TEMPORARY`, transactions, locks, or
    /// errors) is reset on return and re-configured on next checkout.
    pub fn connection(&self) -> Result<Connection, DbError> {
        let now = monotonic_secs();
        let mut last_active: Option<Arc<AtomicU64>> = None;
        let mut pooled = None;
        for attempt in 0..2 {
            let mut raw = self
                .pool
                .try_get_conn(self.timeout)
                .map_err(|_| DbError::Connection)?;
            let conn_id = raw.as_ref().connection_id();
            let existing = self
                .configured_connections
                .read()
                .ok()
                .and_then(|map| map.get(&conn_id).cloned());
            if let Some(ts) = existing {
                let idle = now.saturating_sub(ts.load(Ordering::Relaxed));
                if idle >= IDLE_PING_SECS && raw.as_mut().ping().is_err() {
                    // Stale/closed socket: force PooledConn::drop to discard it
                    // from the pool (reset fails on a dead socket) and retry once.
                    raw.reset_connection(true);
                    if let Ok(mut map) = self.configured_connections.write() {
                        map.remove(&conn_id);
                    }
                    drop(raw);
                    if attempt == 0 {
                        continue;
                    }
                    return Err(DbError::Connection);
                }
                last_active = Some(ts);
            }
            pooled = Some(raw);
            break;
        }
        let raw = pooled.ok_or(DbError::Connection)?;
        let already_configured = last_active.is_some();
        let mut connection = Connection::new(
            raw,
            Arc::clone(&self.configured_connections),
            last_active,
            self.write_observer.clone(),
        );
        if !already_configured {
            connection
                .query_drop(format!(
                    "SET NAMES '{}' COLLATE '{}'",
                    self.charset, self.collate
                ))
                .map_err(|_| DbError::Query("Could not set database charset/collation"))?;
            let modes = if let Some(cached) = self.cached_sql_mode.get() {
                cached.clone()
            } else {
                let raw: String = connection
                    .query_first("SELECT @@SESSION.sql_mode")
                    .map_err(|_| DbError::Query("Could not read database SQL modes"))?
                    .unwrap_or_default();
                let computed = compatible_sql_modes(&raw).join(",");
                let _ = self.cached_sql_mode.set(computed.clone());
                computed
            };
            if modes
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b',')
            {
                connection
                    .query_drop(format!("SET SESSION sql_mode = '{modes}'"))
                    .map_err(|_| DbError::Query("Could not set compatible database SQL modes"))?;
            } else {
                connection
                    .exec_drop("SET SESSION sql_mode = ?", (modes,))
                    .map_err(|_| DbError::Query("Could not set compatible database SQL modes"))?;
            }
            connection.dirty_session = false;
            let ts = Arc::new(AtomicU64::new(monotonic_secs()));
            connection.last_active = Some(Arc::clone(&ts));
            if let Ok(mut map) = self.configured_connections.write() {
                map.insert(connection.conn_id, ts);
            }
        }
        // Reset stats after session initialization so Connection::query_count()
        // mirrors PHP's $wpdb->num_queries (queries executed after db_connect).
        connection.reset_query_stats();
        Ok(connection)
    }

    /// SPEC §5.1, deliberately stricter than PHP's upgrade-capable bootstrap.
    fn verify_schema(&self, connection: &mut Connection) -> Result<(), DbError> {
        let table = self.table("options")?;
        let option = |connection: &mut Connection, name: &str| -> Result<Option<String>, DbError> {
            connection
                .exec_first(
                    format!("SELECT option_value FROM {table} WHERE option_name = ? LIMIT 1"),
                    (name,),
                )
                .map_err(|_| {
                    DbError::Query("Could not read options table; run the fresh installer")
                })
        };
        let marker = option(connection, "wprs_db_version")?.ok_or(DbError::MissingMarker)?;
        if marker != WPRS_DB_VERSION {
            return Err(DbError::MarkerVersion);
        }
        if option(connection, "db_version")?.as_deref() != Some(DB_VERSION) {
            return Err(DbError::SchemaVersion);
        }
        Ok(())
    }

    /// Active blog table prefix (`$wpdb->prefix`): `wp_` on single-site and
    /// blog 1, `wp_{blog_id}_` on multisite sub-sites.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// Network base table prefix (`$wpdb->base_prefix`), always used for
    /// shared global tables (`users`, `usermeta`, `blogs`, `blogmeta`, `site`,
    /// `sitemeta`, `signups`, `registration_log`).
    pub fn base_prefix(&self) -> &str {
        &self.base_prefix
    }

    /// `$wpdb->get_blog_prefix( $blog_id )`: `base_prefix` for blog <= 1,
    /// `{base_prefix}{blog_id}_` for sub-sites.
    pub fn blog_prefix(&self, blog_id: i64) -> String {
        if blog_id <= 1 {
            self.base_prefix.clone()
        } else {
            format!("{}{blog_id}_", self.base_prefix)
        }
    }

    /// Return a lightweight handle targeting `blog_id` while sharing the same
    /// connection pool, session state cache and write observer.
    pub fn for_blog(&self, blog_id: i64) -> Self {
        let mut cloned = self.clone();
        cloned.prefix = self.blog_prefix(blog_id);
        cloned
    }

    pub fn charset(&self) -> &str {
        &self.charset
    }

    pub fn collate(&self) -> &str {
        &self.collate
    }

    /// wp-includes/class-wpdb.php::tables table naming, validated identifiers only.
    /// Global tables (`users`, `usermeta`, `blogs`, `blogmeta`, `site`, `sitemeta`,
    /// `signups`, `registration_log`) always use `base_prefix`; per-blog tables use
    /// the active blog `prefix`.
    pub fn table(&self, name: &str) -> Result<String, DbError> {
        if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return Err(DbError::Configuration("Invalid table identifier"));
        }
        let prefix = if schema::is_global_table(name) {
            &self.base_prefix
        } else {
            &self.prefix
        };
        Ok(format!("`{prefix}{name}`"))
    }

    /// Check whether the core multisite global tables (`site`, `blogs`, `sitemeta`) exist.
    pub fn has_multisite_tables(&self, connection: &mut Connection) -> Result<bool, DbError> {
        for name in ["site", "blogs", "sitemeta"] {
            let table_name = format!("{}{name}", self.base_prefix);
            let found: Option<String> = connection
                .exec_first(
                    "SELECT TABLE_NAME FROM information_schema.TABLES \
                     WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = ? LIMIT 1",
                    (table_name,),
                )
                .map_err(|_| DbError::Query("Could not inspect multisite tables"))?;
            if found.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Create any missing multisite global tables (`blogs`, `blogmeta`,
    /// `registration_log`, `site`, `sitemeta`, `signups`) under `base_prefix`.
    pub fn create_multisite_tables(&self, connection: &mut Connection) -> Result<usize, DbError> {
        let statements =
            schema::multisite_global_tables(&self.base_prefix, &self.charset, &self.collate)?;
        for statement in &statements {
            let if_not_exists =
                statement.replacen("CREATE TABLE ", "CREATE TABLE IF NOT EXISTS ", 1);
            connection
                .query_drop(if_not_exists)
                .map_err(|_| DbError::Query("Could not create multisite global tables"))?;
        }
        Ok(statements.len())
    }

    /// Create the 10 per-blog tables for a multisite sub-site (`wp_{blog_id}_*`).
    pub fn create_blog_tables(
        &self,
        connection: &mut Connection,
        blog_id: i64,
    ) -> Result<usize, DbError> {
        if blog_id <= 0 {
            return Err(DbError::Configuration("Invalid blog_id for blog tables"));
        }
        let blog_prefix = self.blog_prefix(blog_id);
        let statements = schema::blog_tables(&blog_prefix, &self.charset, &self.collate)?;
        for statement in &statements {
            let if_not_exists =
                statement.replacen("CREATE TABLE ", "CREATE TABLE IF NOT EXISTS ", 1);
            connection
                .query_drop(if_not_exists)
                .map_err(|_| DbError::Query("Could not create sub-site blog tables"))?;
        }
        Ok(statements.len())
    }

    /// Drop the 10 per-blog tables for a multisite sub-site (`blog_id > 1`).
    pub fn drop_blog_tables(
        &self,
        connection: &mut Connection,
        blog_id: i64,
    ) -> Result<(), DbError> {
        if blog_id <= 1 {
            return Err(DbError::Configuration(
                "Refusing to drop main site blog tables",
            ));
        }
        let blog_prefix = self.blog_prefix(blog_id);
        for table in schema::BLOG_TABLES {
            connection
                .query_drop(format!("DROP TABLE IF EXISTS `{blog_prefix}{table}`"))
                .map_err(|_| DbError::Query("Could not drop sub-site blog table"))?;
        }
        Ok(())
    }

    /// class-wpdb.php::insert with bound values. Column identifiers are
    /// validated, never escaped; the result is the source's `insert_id`.
    pub fn insert_row(
        &self,
        connection: &mut Connection,
        table: &str,
        fields: &[(&str, Field)],
    ) -> Result<u64, DbError> {
        let table = self.table(table)?;
        let columns = identifiers(fields)?;
        let marks = vec!["?"; fields.len()].join(",");
        connection
            .exec_drop(
                format!("INSERT INTO {table} ({columns}) VALUES ({marks})"),
                params(fields),
            )
            .map_err(|_| DbError::Query("Could not insert row"))?;
        Ok(connection.last_insert_id())
    }

    /// class-wpdb.php::update with bound values and AND-joined equality
    /// conditions. Returns MySQL's changed-row count, as wpdb::update does.
    pub fn update_rows(
        &self,
        connection: &mut Connection,
        table: &str,
        set: &[(&str, Field)],
        conditions: &[(&str, Field)],
    ) -> Result<u64, DbError> {
        if set.is_empty() || conditions.is_empty() {
            return Err(DbError::Query("Refusing an unconditional or empty update"));
        }
        let table = self.table(table)?;
        let assignments = assignments(set, ",")?;
        let filter = assignments_where(conditions)?;
        let mut values = params(set);
        values.extend(params(conditions));
        connection
            .exec_drop(
                format!("UPDATE {table} SET {assignments} WHERE {filter}"),
                values,
            )
            .map_err(|_| DbError::Query("Could not update rows"))?;
        Ok(connection.affected_rows())
    }

    /// class-wpdb.php::delete with bound AND-joined equality conditions.
    /// Returns MySQL's affected-row count.
    pub fn delete_rows(
        &self,
        connection: &mut Connection,
        table: &str,
        conditions: &[(&str, Field)],
    ) -> Result<u64, DbError> {
        if conditions.is_empty() {
            return Err(DbError::Query("Refusing an unconditional delete"));
        }
        let table = self.table(table)?;
        let filter = assignments_where(conditions)?;
        connection
            .exec_drop(
                format!("DELETE FROM {table} WHERE {filter}"),
                params(conditions),
            )
            .map_err(|_| DbError::Query("Could not delete rows"))?;
        Ok(connection.affected_rows())
    }

    /// wpdb::get_col for one validated column with AND-joined equality
    /// conditions, ordered by a validated column (ascending).
    pub fn select_column(
        &self,
        connection: &mut Connection,
        table: &str,
        column: &str,
        conditions: &[(&str, Field)],
        order_by: &str,
    ) -> Result<Vec<Vec<u8>>, DbError> {
        let table = self.table(table)?;
        let column = identifier(column)?;
        let order_by = identifier(order_by)?;
        let filter = if conditions.is_empty() {
            "1=1".to_string()
        } else {
            assignments_where(conditions)?
        };
        let rows: Vec<mysql::Row> = connection
            .exec(
                format!("SELECT {column} FROM {table} WHERE {filter} ORDER BY {order_by}"),
                params(conditions),
            )
            .map_err(|_| DbError::Query("Could not select rows"))?;
        // wpdb returns every column as PHP text; NULL reads as an empty string.
        rows.into_iter()
            .map(|mut row| match row.take::<mysql::Value, _>(0) {
                Some(mysql::Value::Bytes(bytes)) => Ok(bytes),
                Some(mysql::Value::Int(value)) => Ok(value.to_string().into_bytes()),
                Some(mysql::Value::UInt(value)) => Ok(value.to_string().into_bytes()),
                Some(mysql::Value::NULL) => Ok(Vec::new()),
                _ => Err(DbError::Query("Unsupported selected column type")),
            })
            .collect()
    }

    /// schema.php::populate_options bulk INSERT. Bind values and names; no
    /// interpolation of option contents, including custom override keys.
    pub fn insert_initial_options(
        &self,
        connection: &mut Connection,
        rows: &[(Vec<u8>, Vec<u8>, &'static str)],
    ) -> Result<(), DbError> {
        if rows.is_empty() {
            return Ok(());
        }
        let values = rows
            .iter()
            .flat_map(|(name, value, autoload)| {
                [
                    mysql::Value::Bytes(name.clone()),
                    mysql::Value::Bytes(value.clone()),
                    mysql::Value::Bytes(autoload.as_bytes().to_vec()),
                ]
            })
            .collect();
        connection
            .exec_drop(
                format!(
                    "INSERT INTO {} (option_name, option_value, autoload) VALUES {}",
                    self.table("options")?,
                    vec!["(?,?,?)"; rows.len()].join(",")
                ),
                mysql::Params::Positional(values),
            )
            .map_err(|_| DbError::Query("Could not insert initial options"))
    }
    /// schema.php::populate_options obsolete Magpie RSS cleanup.
    pub fn delete_obsolete_rss_options(&self, connection: &mut Connection) -> Result<(), DbError> {
        connection
            .query_drop(format!(
                "DELETE FROM {} WHERE option_name REGEXP '^rss_[0-9a-f]{{32}}(_ts)?$'",
                self.table("options")?
            ))
            .map_err(|_| DbError::Query("Could not remove obsolete RSS options"))
    }
    /// wp-includes/option.php::get_option SQL, using bound name bytes and
    /// get_row semantics: an empty value remains an existing row.
    pub fn option_value(
        &self,
        connection: &mut Connection,
        name: &[u8],
    ) -> Result<Option<Vec<u8>>, DbError> {
        connection
            .exec_first(
                format!(
                    "SELECT option_value FROM {} WHERE option_name = ? LIMIT 1",
                    self.table("options")?
                ),
                (name,),
            )
            .map_err(|_| DbError::Query("Could not read option row"))
    }

    /// wp-includes/option.php::wp_load_alloptions SQL. An empty autoload list
    /// becomes IN ('') in the reference, so it selects the empty autoload value.
    pub fn option_rows(
        &self,
        connection: &mut Connection,
        autoload: Option<&[Vec<u8>]>,
    ) -> Result<OptionRows, DbError> {
        let mut query = format!(
            "SELECT option_name, option_value FROM {}",
            self.table("options")?
        );
        let mut parameters = Vec::new();
        if let Some(values) = autoload {
            let count = values.len().max(1);
            query.push_str(" WHERE autoload IN (");
            query.push_str(&vec!["?"; count].join(","));
            query.push(')');
            parameters = if values.is_empty() {
                vec![mysql::Value::Bytes(Vec::new())]
            } else {
                values.iter().cloned().map(mysql::Value::Bytes).collect()
            };
        }
        connection
            .exec(query, mysql::Params::Positional(parameters))
            .map_err(|_| DbError::Query("Could not read autoload option rows"))
    }

    /// wp-includes/option.php::wp_prime_option_caches batch read. Empty requests
    /// perform no SQL; every name is bound rather than interpolated.
    pub fn option_rows_named(
        &self,
        connection: &mut Connection,
        names: &[Vec<u8>],
    ) -> Result<OptionRows, DbError> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let query = format!(
            "SELECT option_name, option_value FROM {} WHERE option_name IN ({})",
            self.table("options")?,
            vec!["?"; names.len()].join(",")
        );
        connection
            .exec(
                query,
                mysql::Params::Positional(names.iter().cloned().map(mysql::Value::Bytes).collect()),
            )
            .map_err(|_| DbError::Query("Could not prime option rows"))
    }

    /// wp-includes/option.php::wp_set_option_autoload_values candidate selection.
    pub fn autoload_candidates(
        &self,
        connection: &mut Connection,
        on: &[Vec<u8>],
        off: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, DbError> {
        autoload_candidates_sql(connection, &self.table("options")?, on, off)
    }
    /// wp-includes/option.php::wp_set_option_autoload_values grouped UPDATE.
    pub fn set_autoload_rows(
        &self,
        connection: &mut Connection,
        names: &[Vec<u8>],
        mode: &[u8],
    ) -> Result<bool, DbError> {
        set_autoload_sql(connection, &self.table("options")?, names, mode)
    }

    /// wp-includes/option.php::update_option / wpdb::update. Preserve unchanged
    /// row counts and only write autoload when requested by the owning layer.
    pub fn update_option_row(
        &self,
        connection: &mut Connection,
        name: &[u8],
        value: &[u8],
        autoload: Option<&[u8]>,
    ) -> Result<bool, DbError> {
        update_option_sql(connection, &self.table("options")?, name, value, autoload)
    }

    /// wp-includes/option.php::add_option upsert, with bound stored bytes and
    /// MySQL affected-row semantics for an unchanged duplicate.
    pub fn insert_option_row(
        &self,
        connection: &mut Connection,
        name: &[u8],
        value: &[u8],
        autoload: &[u8],
    ) -> Result<bool, DbError> {
        insert_option_sql(connection, &self.table("options")?, name, value, autoload)
    }

    /// wp-includes/option.php::delete_option's metadata read; empty autoload
    /// text still represents an existing row rather than a get_var-style miss.
    pub fn option_autoload(
        &self,
        connection: &mut Connection,
        name: &[u8],
    ) -> Result<Option<Vec<u8>>, DbError> {
        option_autoload_sql(connection, &self.table("options")?, name)
    }

    /// wp-includes/option.php::delete_option / wpdb::delete affected-row result.
    pub fn delete_option_row(
        &self,
        connection: &mut Connection,
        name: &[u8],
    ) -> Result<bool, DbError> {
        delete_option_sql(connection, &self.table("options")?, name)
    }

    /// Multisite `wp-includes/option.php::get_network_option` read from `sitemeta`.
    pub fn sitemeta_value(
        &self,
        connection: &mut Connection,
        site_id: i64,
        name: &[u8],
    ) -> Result<Option<Vec<u8>>, DbError> {
        connection
            .exec_first(
                format!(
                    "SELECT meta_value FROM {} WHERE meta_key = ? AND site_id = ? LIMIT 1",
                    self.table("sitemeta")?
                ),
                (name, site_id),
            )
            .map_err(|_| DbError::Query("Could not read sitemeta row"))
    }

    /// Multisite `wp_prime_network_option_caches` batch read from `sitemeta`.
    pub fn sitemeta_rows_named(
        &self,
        connection: &mut Connection,
        site_id: i64,
        names: &[Vec<u8>],
    ) -> Result<OptionRows, DbError> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let query = format!(
            "SELECT meta_key, meta_value FROM {} WHERE site_id = ? AND meta_key IN ({})",
            self.table("sitemeta")?,
            vec!["?"; names.len()].join(",")
        );
        let mut params = Vec::with_capacity(names.len() + 1);
        params.push(mysql::Value::Int(site_id));
        params.extend(names.iter().cloned().map(mysql::Value::Bytes));
        connection
            .exec(query, mysql::Params::Positional(params))
            .map_err(|_| DbError::Query("Could not prime sitemeta rows"))
    }

    /// Multisite `add_network_option` insert into `sitemeta`.
    pub fn insert_sitemeta_row(
        &self,
        connection: &mut Connection,
        site_id: i64,
        name: &[u8],
        value: &[u8],
    ) -> Result<bool, DbError> {
        connection
            .exec_drop(
                format!(
                    "INSERT INTO {} (site_id, meta_key, meta_value) VALUES (?, ?, ?)",
                    self.table("sitemeta")?
                ),
                (site_id, name, value),
            )
            .map_err(|_| DbError::Query("Could not insert sitemeta row"))?;
        Ok(connection.affected_rows() > 0)
    }

    /// Multisite `update_network_option` update on `sitemeta`.
    pub fn update_sitemeta_row(
        &self,
        connection: &mut Connection,
        site_id: i64,
        name: &[u8],
        value: &[u8],
    ) -> Result<bool, DbError> {
        connection
            .exec_drop(
                format!(
                    "UPDATE {} SET meta_value = ? WHERE site_id = ? AND meta_key = ?",
                    self.table("sitemeta")?
                ),
                (value, site_id, name),
            )
            .map_err(|_| DbError::Query("Could not update sitemeta row"))?;
        Ok(connection.affected_rows() > 0)
    }

    /// Multisite `delete_network_option` delete from `sitemeta`.
    pub fn delete_sitemeta_row(
        &self,
        connection: &mut Connection,
        site_id: i64,
        name: &[u8],
    ) -> Result<bool, DbError> {
        connection
            .exec_drop(
                format!(
                    "DELETE FROM {} WHERE meta_key = ? AND site_id = ?",
                    self.table("sitemeta")?
                ),
                (name, site_id),
            )
            .map_err(|_| DbError::Query("Could not delete sitemeta row"))?;
        Ok(connection.affected_rows() > 0)
    }

    /// option.php::delete_expired_transients SQL, preserving server numeric and
    /// collation semantics. Caller chooses the ordinary or single-site namespace.
    pub fn delete_expired_transient_rows(
        &self,
        connection: &mut Connection,
        site: bool,
        before: i64,
    ) -> Result<(), DbError> {
        delete_expired_transient_sql(connection, &self.table("options")?, site, before)
    }

    /// Multisite `delete_expired_transients`: clean expired `_site_transient_*`
    /// rows from `{base_prefix}sitemeta` for `site_id`.
    pub fn delete_expired_sitemeta_transients(
        &self,
        connection: &mut Connection,
        site_id: i64,
        before: i64,
    ) -> Result<(), DbError> {
        let table = self.table("sitemeta")?;
        connection
            .exec_drop(
                format!(
                    "DELETE a, b FROM {table} a, {table} b \
                     WHERE a.site_id = ? AND b.site_id = ? \
                     AND a.meta_key LIKE ? AND a.meta_key NOT LIKE ? \
                     AND b.meta_key = CONCAT(?, SUBSTRING(a.meta_key, 17)) \
                     AND b.meta_value < ?"
                ),
                (
                    site_id,
                    site_id,
                    r"\_site\_transient\_%",
                    r"\_site\_transient\_timeout\_%",
                    "_site_transient_timeout_",
                    before,
                ),
            )
            .map_err(|_| DbError::Query("Could not clean expired sitemeta transient rows"))
    }

    /// Development-only SQL evidence on a fresh, uniquely named derived table.
    /// MySQL forbids reopening a TEMPORARY table for the required self-join, so
    /// this probe uses an owned persistent scratch table and drops it on exit.
    pub fn probe_expired_transient_cleanup(
        &self,
        connection: &mut Connection,
        now: i64,
    ) -> Result<Vec<(String, String, String)>, DbError> {
        let past = now
            .checked_sub(1000)
            .ok_or(DbError::Configuration("Cleanup probe time is out of range"))?;
        let future = now
            .checked_add(1000)
            .ok_or(DbError::Configuration("Cleanup probe time is out of range"))?;
        let id: String = connection
            .query_first("SELECT REPLACE(UUID(),'-','')")
            .map_err(|_| DbError::Query("Could not name transient cleanup probe"))?
            .ok_or(DbError::Query("Missing cleanup probe identifier"))?;
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(DbError::Query("Invalid cleanup probe identifier"));
        }
        let table = format!("`wprs_cleanup_probe_{id}`");
        connection
            .query_drop(format!(
                "CREATE TABLE {table} LIKE {}",
                self.table("options")?
            ))
            .map_err(|_| DbError::Query("Could not create cleanup probe"))?;
        let result = (|| {
            let mut rows = vec![("anchor".to_owned(), "stable".to_owned(), "on".to_owned())];
            for prefix in ["_transient_", "_site_transient_"] {
                for (name, timeout) in [
                    ("expired", past.to_string()),
                    ("equal", now.to_string()),
                    ("future", future.to_string()),
                    ("zero", "0".into()),
                    ("junk", "not-a-number".into()),
                    ("numeric_prefix", "10junk".into()),
                    ("", past.to_string()),
                    ("q'%_é", past.to_string()),
                    ("update_core", past.to_string()),
                ] {
                    rows.push((format!("{prefix}{name}"), "value".into(), "on".into()));
                    rows.push((format!("{prefix}timeout_{name}"), timeout, "off".into()));
                }
                rows.push((format!("{prefix}orphan_value"), "keep".into(), "off".into()));
                rows.push((format!("{prefix}timeout_orphan"), "0".into(), "off".into()));
            }
            rows.push(("xtransient_decoy".into(), "keep".into(), "off".into()));
            rows.push(("_transient_timeout_decoy".into(), "0".into(), "off".into()));
            connection
                .exec_batch(
                    format!(
                        "INSERT INTO {table} (option_name,option_value,autoload) VALUES (?,?,?)"
                    ),
                    rows,
                )
                .map_err(|_| DbError::Query("Could not seed cleanup probe"))?;
            delete_expired_transient_sql(connection, &table, false, now)?;
            delete_expired_transient_sql(connection, &table, true, now)?;
            connection.query(format!("SELECT option_name,option_value,autoload FROM {table} ORDER BY BINARY option_name"))
                .map_err(|_| DbError::Query("Could not inspect cleanup probe"))
        })();
        let cleanup = connection
            .query_drop(format!("DROP TABLE {table}"))
            .map_err(|_| DbError::Query("Could not drop owned cleanup probe"));
        let rows = result?;
        cleanup?;
        Ok(rows)
    }

    /// Development-only derived store on a connection-local temporary table.
    /// Use the supplied connection for all probe calls; no pool checkout or site
    /// table is changed. The original database ownership was checked at connect.
    pub fn temporary_options_database(&self, connection: &mut Connection) -> Result<Self, DbError> {
        let mut probe = self.clone();
        probe.prefix = "wprs_transient_probe_".into();
        connection
            .query_drop(format!(
                "CREATE TEMPORARY TABLE {} LIKE {}",
                probe.table("options")?,
                self.table("options")?
            ))
            .map_err(|_| DbError::Query("Could not create temporary options database"))?;
        Ok(probe)
    }
    /// Cleanup for the development-only temporary store. DROP TEMPORARY TABLE
    /// cannot drop a persistent site table, even when its name is identical.
    pub fn drop_temporary_options(&self, connection: &mut Connection) -> Result<(), DbError> {
        if self.prefix != "wprs_transient_probe_" {
            return Err(DbError::Configuration("Expected a temporary options probe"));
        }
        connection
            .query_drop(format!("DROP TEMPORARY TABLE {}", self.table("options")?))
            .map_err(|_| DbError::Query("Could not drop temporary options database"))
    }

    /// Development-only SQL adapter probe on a connection-local temporary table.
    /// It shares the production bound read/write helpers and changes no site rows.
    pub fn probe_option_writes(&self, connection: &mut Connection) -> Result<bool, DbError> {
        const TABLE: &str = "`wprs_option_delete_probe`";
        connection
            .query_drop(format!(
                "CREATE TEMPORARY TABLE {TABLE} LIKE {}",
                self.table("options")?
            ))
            .map_err(|_| DbError::Query("Could not create temporary option probe"))?;
        let observation = (|| {
            for name in ["keep", "drop"] {
                connection
                    .exec_drop(
                        format!(
                            "INSERT INTO {TABLE} (option_name,option_value,autoload) VALUES (?,?,?)"
                        ),
                        (name, "probe-value", "off"),
                    )
                    .map_err(|_| DbError::Query("Could not seed temporary option probe"))?;
            }
            let value = "probe\0'\\é".as_bytes();
            let inserted = insert_option_sql(connection, TABLE, b"new", value, b"on")?;
            let unchanged = !insert_option_sql(connection, TABLE, b"new", value, b"on")?;
            let updated = insert_option_sql(connection, TABLE, b"new", value, b"off")?;
            let actual: Option<Vec<u8>> = connection
                .exec_first(
                    format!("SELECT option_value FROM {TABLE} WHERE option_name=?"),
                    ("new",),
                )
                .map_err(|_| DbError::Query("Could not inspect temporary option insert"))?;
            let initial_mode = option_autoload_sql(connection, TABLE, b"new")?;
            let no_change = !update_option_sql(connection, TABLE, b"new", value, None)?;
            let missing_update =
                !update_option_sql(connection, TABLE, b"new' OR 1=1 --", value, Some(b"on"))?;
            let mode_change = update_option_sql(connection, TABLE, b"new", value, Some(b"on"))?;
            let changed_bytes = "updated\0'\\é".as_bytes();
            let value_change = update_option_sql(connection, TABLE, b"new", changed_bytes, None)?;
            let repeated = !update_option_sql(connection, TABLE, b"new", changed_bytes, None)?;
            let readback: Option<Vec<u8>> = connection
                .exec_first(
                    format!("SELECT option_value FROM {TABLE} WHERE option_name=?"),
                    ("new",),
                )
                .map_err(|_| DbError::Query("Could not inspect temporary option update"))?;
            let mut candidates = autoload_candidates_sql(
                connection,
                TABLE,
                &[b"KEEP".to_vec(), b"missing' OR 1=1 --".to_vec()],
                &[b"new".to_vec()],
            )?;
            candidates.sort();
            let candidates_match = candidates == vec![b"keep".to_vec(), b"new".to_vec()];
            let group_on = set_autoload_sql(connection, TABLE, &[b"keep".to_vec()], b"on")?;
            let group_unchanged = !set_autoload_sql(connection, TABLE, &[b"keep".to_vec()], b"on")?;
            let group_off = set_autoload_sql(connection, TABLE, &[b"new".to_vec()], b"off")?;
            type ProbeRow = (u64, Vec<u8>, Vec<u8>);
            let after_groups: Option<ProbeRow> = connection
                .exec_first(
                    format!(
                        "SELECT option_id,option_value,autoload FROM {TABLE} WHERE option_name=?"
                    ),
                    ("new",),
                )
                .map_err(|_| DbError::Query("Could not inspect temporary autoload updates"))?;
            let group_rows_match =
                after_groups == Some((3, changed_bytes.to_vec(), b"off".to_vec()));
            Ok(inserted
                && candidates_match
                && group_on
                && group_unchanged
                && group_off
                && group_rows_match
                && initial_mode.as_deref() == Some(b"off")
                && no_change
                && missing_update
                && mode_change
                && value_change
                && repeated
                && readback.as_deref() == Some(changed_bytes)
                && unchanged
                && updated
                && actual.as_deref() == Some(value)
                && option_autoload_sql(connection, TABLE, b"new")? == Some(b"off".to_vec())
                && option_autoload_sql(connection, TABLE, b"drop")? == Some(b"off".to_vec())
                && option_autoload_sql(connection, TABLE, b"missing")?.is_none()
                && !delete_option_sql(connection, TABLE, b"drop' OR 1=1 --")?
                && delete_option_sql(connection, TABLE, b"drop")?
                && !delete_option_sql(connection, TABLE, b"drop")?
                && option_autoload_sql(connection, TABLE, b"drop")?.is_none()
                && option_autoload_sql(connection, TABLE, b"keep")? == Some(b"on".to_vec()))
        })();
        let cleanup = connection
            .query_drop(format!("DROP TEMPORARY TABLE {TABLE}"))
            .map_err(|_| DbError::Query("Could not drop temporary option probe"));
        let result = observation?;
        cleanup?;
        Ok(result)
    }

    pub fn session_info(connection: &mut Connection) -> Result<SessionInfo, DbError> {
        let (charset, connection_charset, results_charset, collate, modes, server_version):
            (String, String, String, String, String, String) = connection.query_first(
                "SELECT @@character_set_client, @@character_set_connection, @@character_set_results, @@collation_connection, @@SESSION.sql_mode, VERSION()")
            .map_err(|_| DbError::Query("Could not inspect database session"))?
            .ok_or(DbError::Query("Database session inspection returned no row"))?;
        let mut sql_modes: Vec<_> = modes
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        sql_modes.sort();
        Ok(SessionInfo {
            charset,
            connection_charset,
            results_charset,
            collate,
            sql_modes,
            server_version,
        })
    }

    /// Development probe for connection reuse. Only session state is changed;
    /// persistent user tables and schema remain untouched.
    pub fn probe_pool(&self) -> Result<PoolProbe, DbError> {
        let mut first = self.connection()?;
        let initial = Self::session_info(&mut first)?;
        let first_id: Option<u64> = first
            .query_first("SELECT CONNECTION_ID()")
            .map_err(|_| DbError::Query("Could not inspect pooled connection"))?;
        let zero_date_roundtrip = Self::zero_date_roundtrip(&mut first)?;
        first
            .query_drop("SET @wprs_request_probe = 1")
            .and_then(|()| {
                first.query_drop("SET SESSION sql_mode = 'STRICT_ALL_TABLES,NO_ZERO_DATE'")
            })
            .and_then(|()| first.query_drop("SET NAMES latin1"))
            .map_err(|_| DbError::Query("Could not set disposable session probe state"))?;
        drop(first);
        let mut next = self.connection()?;
        let reused = Self::session_info(&mut next)?;
        let next_id: Option<u64> = next
            .query_first("SELECT CONNECTION_ID()")
            .map_err(|_| DbError::Query("Could not inspect reused connection"))?;
        let cleared: Option<bool> = next
            .query_first("SELECT @wprs_request_probe IS NULL")
            .map_err(|_| DbError::Query("Could not inspect request session isolation"))?;
        Ok(PoolProbe {
            initial,
            reused,
            same_connection: first_id == next_id,
            request_variable_cleared: cleared == Some(true),
            zero_date_roundtrip,
        })
    }

    /// Development probe for zero DATETIME reads/writes using bound parameters.
    /// Does not write persistent tables.
    pub fn zero_date_roundtrip(connection: &mut Connection) -> Result<bool, DbError> {
        let value = WpDateTime::ZERO;
        let actual: Option<mysql::Value> = connection
            .exec_first("SELECT CAST(? AS DATETIME)", (value.to_mysql(),))
            .map_err(|_| DbError::Query("Could not round-trip a zero DATETIME"))?;
        Ok(actual.as_ref().and_then(WpDateTime::from_mysql) == Some(value))
    }
}

fn autoload_candidates_sql(
    connection: &mut Connection,
    table: &str,
    on: &[Vec<u8>],
    off: &[Vec<u8>],
) -> Result<Vec<Vec<u8>>, DbError> {
    let mut clauses = Vec::new();
    let mut values = Vec::new();
    for (mode, names) in [(b"on".as_slice(), on), (b"off".as_slice(), off)] {
        if names.is_empty() {
            continue;
        }
        clauses.push(format!(
            "(autoload != ? AND option_name IN ({}))",
            vec!["?"; names.len()].join(",")
        ));
        values.push(mysql::Value::Bytes(mode.to_vec()));
        values.extend(names.iter().cloned().map(mysql::Value::Bytes));
    }
    if clauses.is_empty() {
        return Ok(Vec::new());
    }
    connection
        .exec(
            format!(
                "SELECT option_name FROM {table} WHERE {}",
                clauses.join(" OR ")
            ),
            mysql::Params::Positional(values),
        )
        .map_err(|_| DbError::Query("Could not select autoload updates"))
}
fn set_autoload_sql(
    connection: &mut Connection,
    table: &str,
    names: &[Vec<u8>],
    mode: &[u8],
) -> Result<bool, DbError> {
    if names.is_empty() {
        return Ok(false);
    }
    let mut values = vec![mysql::Value::Bytes(mode.to_vec())];
    values.extend(names.iter().cloned().map(mysql::Value::Bytes));
    connection
        .exec_drop(
            format!(
                "UPDATE {table} SET autoload=? WHERE option_name IN ({})",
                vec!["?"; names.len()].join(",")
            ),
            mysql::Params::Positional(values),
        )
        .map_err(|_| DbError::Query("Could not set autoload values"))?;
    Ok(connection.affected_rows() > 0)
}

fn update_option_sql(
    connection: &mut Connection,
    table: &str,
    name: &[u8],
    value: &[u8],
    autoload: Option<&[u8]>,
) -> Result<bool, DbError> {
    let query = if autoload.is_some() {
        format!("UPDATE {table} SET option_value=?,autoload=? WHERE option_name=?")
    } else {
        format!("UPDATE {table} SET option_value=? WHERE option_name=?")
    };
    let mut values = vec![mysql::Value::Bytes(value.to_vec())];
    if let Some(mode) = autoload {
        values.push(mysql::Value::Bytes(mode.to_vec()));
    }
    values.push(mysql::Value::Bytes(name.to_vec()));
    connection
        .exec_drop(query, mysql::Params::Positional(values))
        .map_err(|_| DbError::Query("Could not update option row"))?;
    Ok(connection.affected_rows() > 0)
}

fn insert_option_sql(
    connection: &mut Connection,
    table: &str,
    name: &[u8],
    value: &[u8],
    autoload: &[u8],
) -> Result<bool, DbError> {
    connection.exec_drop(format!("INSERT INTO {table} (option_name,option_value,autoload) VALUES (?,?,?) ON DUPLICATE KEY UPDATE option_name=VALUES(option_name),option_value=VALUES(option_value),autoload=VALUES(autoload)"),
        (name,value,autoload)).map_err(|_|DbError::Query("Could not add option row"))?;
    Ok(connection.affected_rows() > 0)
}

fn option_autoload_sql(
    connection: &mut Connection,
    table: &str,
    name: &[u8],
) -> Result<Option<Vec<u8>>, DbError> {
    connection
        .exec_first(
            format!("SELECT autoload FROM {table} WHERE option_name = ?"),
            (name,),
        )
        .map_err(|_| DbError::Query("Could not read option autoload metadata"))
}
fn delete_option_sql(
    connection: &mut Connection,
    table: &str,
    name: &[u8],
) -> Result<bool, DbError> {
    connection
        .exec_drop(
            format!("DELETE FROM {table} WHERE option_name = ?"),
            (name,),
        )
        .map_err(|_| DbError::Query("Could not delete option row"))?;
    Ok(connection.affected_rows() > 0)
}

fn supported_server(version: &str) -> bool {
    let mariadb = version.contains("MariaDB");
    let version = version.strip_prefix("5.5.5-").unwrap_or(version);
    let mut parts = version.split('.');
    let major = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    if mariadb {
        (major, minor) >= (10, 6)
    } else {
        major >= 8
    }
}

// LIKE prefixes use bound escaped underscores, matching wpdb::esc_like. Keep the
// two-table delete: orphaned value/timeout rows must survive, as in WordPress.
fn delete_expired_transient_sql(
    connection: &mut Connection,
    table: &str,
    site: bool,
    before: i64,
) -> Result<(), DbError> {
    let (like, not_like, timeout, substring) = if site {
        (
            r"\_site\_transient\_%",
            r"\_site\_transient\_timeout\_%",
            "_site_transient_timeout_",
            17,
        )
    } else {
        (
            r"\_transient\_%",
            r"\_transient\_timeout\_%",
            "_transient_timeout_",
            12,
        )
    };
    connection.exec_drop(format!("DELETE a, b FROM {table} a, {table} b WHERE a.option_name LIKE ? AND a.option_name NOT LIKE ? AND b.option_name = CONCAT(?, SUBSTRING(a.option_name, {substring})) AND b.option_value < ?"), (like, not_like, timeout, before))
        .map_err(|_| DbError::Query("Could not clean expired transient rows"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_db_version_matches_reference() {
        let pin: serde_json::Value =
            serde_json::from_str(include_str!("../../../reference/REFERENCE_VERSION")).unwrap();
        assert_eq!(DB_VERSION, pin["db_version"].to_string());
    }
    #[test]
    fn server_floor_handles_mariadb_compatibility_prefix() {
        for version in ["8.0.40", "9.3.0", "10.6.1-MariaDB", "5.5.5-10.11.0-MariaDB"] {
            assert!(supported_server(version));
        }
        for version in ["5.7.44", "10.5.27-MariaDB", "garbage"] {
            assert!(!supported_server(version));
        }
    }

    #[test]
    fn sql_write_and_dirty_session_classification() {
        assert!(!sql_may_write("SELECT * FROM wp_posts WHERE ID = 1"));
        assert!(!sql_may_write("  /* comment */ SELECT 1"));
        assert!(!sql_may_write("SHOW FULL TABLES"));
        assert!(!sql_may_write("SET NAMES 'utf8mb4'"));
        assert!(sql_may_write(
            "INSERT INTO wp_posts (post_title) VALUES ('hi')"
        ));
        assert!(sql_may_write("UPDATE wp_options SET option_value = 'x'"));
        assert!(sql_may_write(
            "DELETE FROM wp_comments WHERE comment_ID = 5"
        ));
        assert!(sql_may_write(
            "REPLACE INTO wp_options VALUES (1, 'a', 'b', 'on')"
        ));
        assert!(sql_may_write("TRUNCATE TABLE wp_posts"));

        assert!(!sql_may_dirty_session(
            "SELECT * FROM wp_users WHERE user_email = 'alice@example.test'"
        ));
        assert!(!sql_may_dirty_session(
            "UPDATE wp_posts SET post_title = 'ok' WHERE ID = 1"
        ));
        assert!(sql_may_dirty_session("SET @wprs_request_probe = 1"));
        assert!(sql_may_dirty_session("SET NAMES latin1"));
        assert!(sql_may_dirty_session(
            "SET SESSION sql_mode = 'STRICT_ALL_TABLES'"
        ));
        assert!(sql_may_dirty_session(
            "CREATE TEMPORARY TABLE `t` LIKE `wp_options`"
        ));
        assert!(sql_may_dirty_session("SELECT @x := 1"));
        assert!(sql_may_dirty_session("SELECT GET_LOCK('a', 0)"));
        assert!(sql_may_dirty_session("START TRANSACTION"));
    }

    #[test]
    fn rewrite_global_tables_isolates_subsite_and_preserves_literals() {
        let q1 = "SELECT * FROM wp_users WHERE ID = 1";
        assert_eq!(rewrite_global_tables(q1, "wp_", "wp_").as_ref(), q1);

        let q2 = "SELECT u.ID, m.meta_value FROM wp_2_users u \
                  JOIN `wp_2_usermeta` m ON u.ID = m.user_id \
                  WHERE m.meta_key = 'wp_2_capabilities' AND u.display_name = 'wp_2_users ü عربى'";
        let expected = "SELECT u.ID, m.meta_value FROM wp_users u \
                        JOIN `wp_usermeta` m ON u.ID = m.user_id \
                        WHERE m.meta_key = 'wp_2_capabilities' AND u.display_name = 'wp_2_users ü عربى'";
        assert_eq!(rewrite_global_tables(q2, "wp_2_", "wp_").as_ref(), expected);

        let q3 = "SELECT * FROM wp_2_posts p JOIN wp_2_blogs b ON b.blog_id = 2";
        assert_eq!(
            rewrite_global_tables(q3, "wp_2_", "wp_").as_ref(),
            "SELECT * FROM wp_2_posts p JOIN wp_blogs b ON b.blog_id = 2"
        );

        let q4 = "SELECT * FROM wp_2_sitemeta WHERE meta_key = 'site_admins'";
        assert_eq!(
            rewrite_global_tables(q4, "wp_2_", "wp_").as_ref(),
            "SELECT * FROM wp_sitemeta WHERE meta_key = 'site_admins'"
        );
    }

    #[test]
    fn multisite_and_blog_schema_generators_match_counts() {
        let blog = schema::blog_tables("wp_2_", "utf8mb4", "utf8mb4_unicode_ci").unwrap();
        assert_eq!(blog.len(), 10);
        assert!(
            blog.iter()
                .any(|s| s.starts_with("CREATE TABLE `wp_2_posts`"))
        );
        assert!(
            blog.iter()
                .any(|s| s.starts_with("CREATE TABLE `wp_2_options`"))
        );
        assert!(!blog.iter().any(|s| s.contains("`wp_2_users`")));
        assert!(!blog.iter().any(|s| s.contains("`wp_2_usermeta`")));

        let ms = schema::multisite_global_tables("wp_", "utf8mb4", "utf8mb4_unicode_ci").unwrap();
        assert_eq!(ms.len(), 6);
        for tbl in schema::MS_GLOBAL_TABLES {
            assert!(
                ms.iter()
                    .any(|s| s.starts_with(&format!("CREATE TABLE `wp_{tbl}`"))),
                "missing table {tbl}"
            );
        }
    }
}

/// A bound wpdb field value: `%s` bytes or `%d` integer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Field {
    Text(Vec<u8>),
    Int(i64),
}
impl Field {
    pub fn text(value: impl AsRef<[u8]>) -> Self {
        Self::Text(value.as_ref().to_vec())
    }
}
fn identifier(name: &str) -> Result<String, DbError> {
    if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return Err(DbError::Configuration("Invalid column identifier"));
    }
    Ok(format!("`{name}`"))
}
fn identifiers(fields: &[(&str, Field)]) -> Result<String, DbError> {
    if fields.is_empty() {
        return Err(DbError::Query("Refusing an empty insert"));
    }
    Ok(fields
        .iter()
        .map(|(name, _)| identifier(name))
        .collect::<Result<Vec<_>, _>>()?
        .join(","))
}
fn assignments(fields: &[(&str, Field)], separator: &str) -> Result<String, DbError> {
    Ok(fields
        .iter()
        .map(|(name, _)| identifier(name).map(|name| format!("{name} = ?")))
        .collect::<Result<Vec<_>, _>>()?
        .join(separator))
}
fn assignments_where(fields: &[(&str, Field)]) -> Result<String, DbError> {
    assignments(fields, " AND ")
}
fn params(fields: &[(&str, Field)]) -> Vec<mysql::Value> {
    fields
        .iter()
        .map(|(_, value)| match value {
            Field::Text(bytes) => mysql::Value::Bytes(bytes.clone()),
            Field::Int(value) => mysql::Value::Int(*value),
        })
        .collect()
}

/// class-wpdb.php::_real_escape with mysqli_real_escape_string semantics for
/// the utf8mb4/utf8 connection charsets: NUL, LF, CR, backslash, quotes and
/// Ctrl-Z are backslash-escaped. Callers quote the result themselves.
pub fn esc_sql(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    for &byte in value {
        match byte {
            0 => out.extend_from_slice(b"\\0"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\'' => out.extend_from_slice(b"\\'"),
            b'"' => out.extend_from_slice(b"\\\""),
            0x1a => out.extend_from_slice(b"\\Z"),
            byte => out.push(byte),
        }
    }
    out
}

fn text_value(value: mysql::Value) -> Result<Option<Vec<u8>>, DbError> {
    match value {
        mysql::Value::Bytes(bytes) => Ok(Some(bytes)),
        mysql::Value::Int(value) => Ok(Some(value.to_string().into_bytes())),
        mysql::Value::UInt(value) => Ok(Some(value.to_string().into_bytes())),
        mysql::Value::NULL => Ok(None),
        _ => Err(DbError::Query("Unsupported result column type")),
    }
}

/// When executing on a multisite sub-site (`prefix != base_prefix`, e.g. `wp_2_`
/// vs `wp_`), rewrite unquoted table references to the 8 WordPress global tables
/// (`wp_2_users` -> `wp_users`, `wp_2_usermeta` -> `wp_usermeta`, etc.) while
/// leaving string literals (like `'wp_2_capabilities'`) and blog tables untouched.
pub fn rewrite_global_tables<'a>(
    sql: &'a str,
    prefix: &str,
    base_prefix: &str,
) -> std::borrow::Cow<'a, str> {
    if prefix == base_prefix || prefix.is_empty() || !sql.contains(prefix) {
        return std::borrow::Cow::Borrowed(sql);
    }
    let bytes = sql.as_bytes();
    let pbytes = prefix.as_bytes();
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = String::with_capacity(sql.len());
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;
    let mut changed = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\\' && i + 1 < bytes.len() {
                out.push('\\');
                i += 1;
                let ch = sql[i..].chars().next().expect("valid utf8 boundary");
                out.push(ch);
                i += ch.len_utf8();
                continue;
            }
            if b == b'\'' {
                out.push('\'');
                if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                    out.push('\'');
                    i += 2;
                } else {
                    in_single = false;
                    i += 1;
                }
                continue;
            }
            let ch = sql[i..].chars().next().expect("valid utf8 boundary");
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        if in_double {
            if b == b'\\' && i + 1 < bytes.len() {
                out.push('\\');
                i += 1;
                let ch = sql[i..].chars().next().expect("valid utf8 boundary");
                out.push(ch);
                i += ch.len_utf8();
                continue;
            }
            if b == b'"' {
                out.push('"');
                in_double = false;
                i += 1;
                continue;
            }
            let ch = sql[i..].chars().next().expect("valid utf8 boundary");
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        if b == b'\'' {
            in_single = true;
            out.push('\'');
            i += 1;
            continue;
        }
        if b == b'"' {
            in_double = true;
            out.push('"');
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(pbytes) && (i == 0 || !is_ident(bytes[i - 1])) {
            let after_prefix = i + pbytes.len();
            let mut matched = None;
            for &table in schema::GLOBAL_TABLES {
                let tbytes = table.as_bytes();
                if bytes[after_prefix..].starts_with(tbytes) {
                    let end = after_prefix + tbytes.len();
                    if end == bytes.len() || !is_ident(bytes[end]) {
                        matched = Some((table, end));
                        break;
                    }
                }
            }
            if let Some((table, end)) = matched {
                out.push_str(base_prefix);
                out.push_str(table);
                i = end;
                changed = true;
                continue;
            }
        }
        // Copy UTF-8 char intact.
        let ch = sql[i..].chars().next().expect("valid utf8 boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    if changed {
        std::borrow::Cow::Owned(out)
    } else {
        std::borrow::Cow::Borrowed(sql)
    }
}

impl Database {
    /// wpdb::get_col for SQL built by core query classes (WP_Query and
    /// friends) with every value already escaped or integer-cast, as wpdb does.
    pub fn query_column(
        &self,
        connection: &mut Connection,
        sql: &str,
    ) -> Result<Vec<Vec<u8>>, DbError> {
        if sql.contains('\0') {
            // wpdb::query() fails on invalid UTF-8; see wprs_query::sql_text.
            return Ok(Vec::new());
        }
        let sql = rewrite_global_tables(sql, &self.prefix, &self.base_prefix);
        let rows: Vec<mysql::Row> = connection
            .query(sql.as_ref())
            .map_err(|_| DbError::Query("Could not run core query"))?;
        rows.into_iter()
            .map(|mut row| {
                Ok(row
                    .take::<mysql::Value, _>(0)
                    .map(text_value)
                    .transpose()?
                    .flatten()
                    .unwrap_or_default())
            })
            .collect()
    }

    /// wpdb::query() for a write statement built from core SQL; returns
    /// MySQL's affected-row count.
    pub fn execute(&self, connection: &mut Connection, sql: &str) -> Result<u64, DbError> {
        if sql.contains('\0') {
            return Err(DbError::Query("Refusing SQL with a NUL byte"));
        }
        let sql = rewrite_global_tables(sql, &self.prefix, &self.base_prefix);
        connection
            .query_drop(sql.as_ref())
            .map_err(|_| DbError::Query("Could not run core statement"))?;
        Ok(connection.affected_rows())
    }

    /// wpdb::get_results(ARRAY_A) for core query SQL. NULL columns are None.
    #[allow(clippy::type_complexity)]
    pub fn query_rows(
        &self,
        connection: &mut Connection,
        sql: &str,
    ) -> Result<Vec<Vec<(String, Option<Vec<u8>>)>>, DbError> {
        if sql.contains('\0') {
            // wpdb::query() fails on invalid UTF-8; see wprs_query::sql_text.
            return Ok(Vec::new());
        }
        let sql = rewrite_global_tables(sql, &self.prefix, &self.base_prefix);
        let rows: Vec<mysql::Row> = connection
            .query(sql.as_ref())
            .map_err(|_| DbError::Query("Could not run core query"))?;
        rows.into_iter()
            .map(|row| {
                let names: Vec<String> = row
                    .columns_ref()
                    .iter()
                    .map(|column| column.name_str().into_owned())
                    .collect();
                names
                    .into_iter()
                    .zip(row.unwrap())
                    .map(|(name, value)| Ok((name, text_value(value)?)))
                    .collect()
            })
            .collect()
    }
}

/// One statement's outcome, as mysqli reports it to wpdb::query().
#[derive(Debug, Clone, Default)]
pub struct RawOutcome {
    /// Column names of the result set (empty for statements without one).
    pub columns: Vec<String>,
    /// Rows of text values; NULL is None.
    pub rows: Vec<Vec<Option<Vec<u8>>>>,
    /// Whether the statement produced a result set.
    pub has_result_set: bool,
    /// mysqli_affected_rows()
    pub affected: u64,
    /// mysqli_insert_id()
    pub insert_id: u64,
}

/// A server error: mysqli_errno() and mysqli_error().
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerError {
    pub code: u16,
    pub message: String,
}

impl Database {
    /// Runs one statement as mysqli_query() would for wpdb::_do_query().
    ///
    /// The driver only sends query text as `&str`. A statement whose string
    /// literals hold bytes that are not UTF-8 is sent as a prepared
    /// statement with those literals bound as string parameters, which the
    /// server reads in character_set_client exactly as it reads the literal.
    pub fn raw_query(
        &self,
        connection: &mut Connection,
        sql: &[u8],
    ) -> Result<RawOutcome, ServerError> {
        let server = |e: mysql::Error| match e {
            mysql::Error::MySqlError(e) => ServerError {
                code: e.code,
                message: e.message,
            },
            other => ServerError {
                code: 2006,
                message: other.to_string(),
            },
        };
        match std::str::from_utf8(sql) {
            Ok(text) => {
                connection.record(text);
                let outcome = match connection
                    .ensure_connected()
                    .and_then(|conn| conn.query_iter(text))
                {
                    Ok(res) => collect_outcome(res).map_err(server),
                    Err(e) => Err(server(e)),
                };
                if outcome.is_err() {
                    connection.dirty_session = true;
                }
                if let Some(observer) = &connection.write_observer
                    && sql_may_write(text)
                {
                    observer(text);
                }
                outcome
            }
            Err(_) => {
                let (text, _) = split_invalid_literals(sql);
                connection.record(&text);
                let outcome = match connection
                    .ensure_connected()
                    .and_then(|conn| conn.query_iter(&text))
                {
                    Ok(res) => collect_outcome(res).map_err(server),
                    Err(e) => Err(server(e)),
                };
                if outcome.is_err() {
                    connection.dirty_session = true;
                }
                if let Some(observer) = &connection.write_observer
                    && sql_may_write(&text)
                {
                    observer(&text);
                }
                outcome
            }
        }
    }
}

/// Reads one statement's result as mysqli does: affected rows and insert id
/// of the statement, then the text of every row.
fn collect_outcome<P: mysql::prelude::Protocol>(
    mut result: mysql::QueryResult<'_, '_, '_, P>,
) -> Result<RawOutcome, mysql::Error> {
    let mut outcome = RawOutcome {
        affected: result.affected_rows(),
        insert_id: result.last_insert_id().unwrap_or(0),
        ..RawOutcome::default()
    };
    if let Some(set) = result.iter() {
        let columns: Vec<String> = set
            .columns()
            .as_ref()
            .iter()
            .map(|c| c.name_str().into_owned())
            .collect();
        outcome.has_result_set = !columns.is_empty();
        outcome.columns = columns;
        for row in set {
            let values = row?
                .unwrap()
                .into_iter()
                .map(|value| match value {
                    mysql::Value::NULL => None,
                    mysql::Value::Bytes(b) => Some(b),
                    mysql::Value::Int(n) => Some(n.to_string().into_bytes()),
                    mysql::Value::UInt(n) => Some(n.to_string().into_bytes()),
                    other => Some(other.as_sql(true).trim_matches('\'').as_bytes().to_vec()),
                })
                .collect();
            outcome.rows.push(values);
        }
    }
    drop(result);
    Ok(outcome)
}

/// Splits `sql` into UTF-8 text with a `?` for each quoted literal that is
/// not UTF-8, and the unescaped bytes of those literals. Bytes outside a
/// literal that are not UTF-8 are replaced, as no statement can carry them.
fn split_invalid_literals(sql: &[u8]) -> (String, Vec<Vec<u8>>) {
    let mut text: Vec<u8> = Vec::with_capacity(sql.len());
    let mut params = Vec::new();
    let mut at = 0;
    while at < sql.len() {
        let quote = sql[at];
        if quote != b'\'' && quote != b'"' {
            text.push(quote);
            at += 1;
            continue;
        }
        let start = at;
        let mut value = Vec::new();
        at += 1;
        let mut closed = false;
        while at < sql.len() {
            let b = sql[at];
            if b == b'\\' && at + 1 < sql.len() {
                let next = sql[at + 1];
                match next {
                    b'0' => value.push(0),
                    b'b' => value.push(8),
                    b'n' => value.push(b'\n'),
                    b'r' => value.push(b'\r'),
                    b't' => value.push(b'\t'),
                    b'Z' => value.push(26),
                    b'%' | b'_' => value.extend_from_slice(&[b'\\', next]),
                    other => value.push(other),
                }
                at += 2;
            } else if b == quote && sql.get(at + 1) == Some(&quote) {
                value.push(quote);
                at += 2;
            } else if b == quote {
                at += 1;
                closed = true;
                break;
            } else {
                value.push(b);
                at += 1;
            }
        }
        if closed && std::str::from_utf8(&value).is_err() {
            text.extend_from_slice(b"_binary X'");
            for b in &value {
                text.extend_from_slice(format!("{b:02X}").as_bytes());
            }
            text.push(b'\'');
            params.push(value);
        } else {
            text.extend_from_slice(&sql[start..at]);
        }
    }
    (String::from_utf8_lossy(&text).into_owned(), params)
}
