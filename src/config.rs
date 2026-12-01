//! Runtime replacement for wp-config.php (SPEC §4.5); no PHP config is executed.

use serde::Deserialize;
use std::{collections::BTreeMap, error::Error, fmt, fs, path::Path};
use wprs_db::DatabaseConfig;

/// PHP constant equivalents use their original names under [wordpress]. Values
/// remain immutable boot configuration until their owning subsystems consume them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub database: DatabaseConfig,
    #[serde(default)]
    pub wordpress: BTreeMap<String, Constant>,
    /// wp_mail delivery (`[mail]`); the default writes to a local log file.
    #[serde(default)]
    pub mail: wprs_mail::MailConfig,
    /// `[themes]`: which compiled-in classic themes this site has installed.
    #[serde(default)]
    pub themes: ThemesConfig,
    /// `[cache]`: optional process-wide object cache (SPEC §5.5).
    #[serde(default)]
    pub cache: CacheConfig,
    /// `[server]`: optional HTTP request safety limits (SPEC §10).
    #[serde(default)]
    pub server: ServerConfig,
}

/// Process-wide object cache configuration (`[cache]`, SPEC §5.5).
/// Defaults to `shared = false` and `page_cache = false` so external DB
/// mutations (such as differential test harnesses) never see stale reads;
/// enable `shared = true` (and optionally `page_cache = true`) in single-writer
/// production deployments.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct CacheConfig {
    #[serde(default)]
    pub shared: bool,
    #[serde(default = "default_cache_max_entries")]
    pub max_entries: usize,
    #[serde(default = "default_cache_ttl_secs")]
    pub ttl_secs: u64,
    #[serde(default)]
    pub page_cache: bool,
    #[serde(default = "default_page_cache_max_entries")]
    pub page_cache_max_entries: usize,
    #[serde(default = "default_page_cache_ttl_secs")]
    pub page_cache_ttl_secs: u64,
}

fn default_cache_max_entries() -> usize {
    10_000
}

fn default_cache_ttl_secs() -> u64 {
    60
}

fn default_page_cache_max_entries() -> usize {
    1_000
}

fn default_page_cache_ttl_secs() -> u64 {
    60
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            shared: false,
            max_entries: default_cache_max_entries(),
            ttl_secs: default_cache_ttl_secs(),
            page_cache: false,
            page_cache_max_entries: default_page_cache_max_entries(),
            page_cache_ttl_secs: default_page_cache_ttl_secs(),
        }
    }
}

/// HTTP server hardening limits (`[server]`, SPEC §10).
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct ServerConfig {
    #[serde(default = "default_max_body_bytes")]
    pub max_body_bytes: usize,
    #[serde(default = "default_request_timeout_secs")]
    pub request_timeout_secs: u64,
}

fn default_max_body_bytes() -> usize {
    16 * 1024 * 1024
}

fn default_request_timeout_secs() -> u64 {
    120
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            max_body_bytes: default_max_body_bytes(),
            request_timeout_secs: default_request_timeout_secs(),
        }
    }
}

/// A WordPress site lists a theme in wp-admin when its directory is in
/// wp-content/themes (search_theme_directories()). Every wprs build ships its
/// compiled classic themes, so the site names the ones it installed:
/// `installed = ["twentytwentyone"]`. The bundled block themes are always
/// installed, as in a fresh WordPress, and the active theme always is.
#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub struct ThemesConfig {
    #[serde(default)]
    pub installed: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
#[derive(Clone)]
pub enum Constant {
    Bool(bool),
    Integer(i64),
    String(String),
}
impl Constant {
    pub(crate) fn to_bool(&self) -> bool {
        match self {
            Self::Bool(value) => *value,
            Self::Integer(value) => *value != 0,
            Self::String(value) => !value.is_empty() && value != "0",
        }
    }

    pub(crate) fn to_int(&self) -> i64 {
        match self {
            Self::Bool(value) => i64::from(*value),
            Self::Integer(value) => *value,
            Self::String(value) => wprs_php::Value::String(value.as_bytes().to_vec()).to_int(),
        }
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Read,
    Parse { line: usize },
    InvalidConstant,
    MissingSecret,
    DeferredMultisite,
    Database(wprs_db::DbError),
    Mail(String),
}
impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read => formatter.write_str("Could not read wprs.toml; configure a fresh installation before serving"),
            // TOML's normal error includes source lines, which can contain passwords.
            Self::Parse { line } => write!(formatter, "Invalid runtime configuration near line {line}; source text is withheld to protect secrets"),
            Self::InvalidConstant => formatter.write_str("WordPress constant names must use uppercase ASCII letters, digits and underscores"),
            Self::MissingSecret => formatter.write_str("Configure all eight nonempty AUTH/SECURE_AUTH/LOGGED_IN/NONCE keys and salts under [wordpress]"),
            Self::DeferredMultisite => formatter.write_str("Multisite is deferred; configure a single-site installation before running wprs (SPEC section 2.4)"),
            Self::Database(error) => fmt::Display::fmt(error, formatter),
            Self::Mail(error) => formatter.write_str(error),
        }
    }
}
impl Error for ConfigError {}

impl Config {
    pub fn read(path: &Path) -> Result<Self, ConfigError> {
        let mut config = Self::parse(&fs::read_to_string(path).map_err(|_| ConfigError::Read)?)?;
        // A relative mail log path is relative to the configuration file.
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        config.mail = std::mem::take(&mut config.mail)
            .validate(dir)
            .map_err(ConfigError::Mail)?;
        Ok(config)
    }

    pub fn parse(source: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(source).map_err(|error: toml::de::Error| {
            let offset = error
                .span()
                .map(|span| span.start)
                .unwrap_or(0)
                .min(source.len());
            let line = source.as_bytes()[..offset]
                .iter()
                .filter(|b| **b == b'\n')
                .count()
                + 1;
            ConfigError::Parse { line }
        })?;
        config.database.validate().map_err(ConfigError::Database)?;
        for name in config.wordpress.keys() {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            {
                return Err(ConfigError::InvalidConstant);
            }
        }
        for name in [
            "AUTH_KEY",
            "SECURE_AUTH_KEY",
            "LOGGED_IN_KEY",
            "NONCE_KEY",
            "AUTH_SALT",
            "SECURE_AUTH_SALT",
            "LOGGED_IN_SALT",
            "NONCE_SALT",
        ] {
            if !matches!(config.wordpress.get(name), Some(Constant::String(value)) if !value.is_empty())
            {
                return Err(ConfigError::MissingSecret);
            }
        }
        // load.php::is_multisite: an explicitly defined MULTISITE wins. With
        // no MULTISITE, merely defining any legacy switch enables multisite,
        // even when its value is false. Refuse before connecting or listening.
        let multisite = match config.wordpress.get("MULTISITE") {
            Some(value) => value.to_bool(),
            None => ["SUBDOMAIN_INSTALL", "VHOST", "SUNRISE"]
                .iter()
                .any(|name| config.wordpress.contains_key(*name)),
        };
        // schema.php also engages network schemas during network installation,
        // independently of is_multisite(). Provisioning is deferred as well.
        let network_install = config
            .wordpress
            .get("WP_INSTALLING_NETWORK")
            .is_some_and(Constant::to_bool);
        if multisite || network_install {
            return Err(ConfigError::DeferredMultisite);
        }
        let mut config = config;
        config.mail = std::mem::take(&mut config.mail)
            .validate(Path::new(""))
            .map_err(ConfigError::Mail)?;
        Ok(config)
    }

    /// The defined key/salt string constants for wp_salt.
    pub fn secrets(&self) -> wprs_auth::cookie::Secrets {
        wprs_auth::cookie::Secrets::new(|name| match self.wordpress.get(name) {
            Some(Constant::String(value)) => Some(value.as_bytes().to_vec()),
            Some(Constant::Integer(value)) => Some(value.to_string().into_bytes()),
            Some(Constant::Bool(true)) => Some(b"1".to_vec()),
            Some(Constant::Bool(false)) => Some(Vec::new()),
            None => None,
        })
    }

    /// Exact configured value, with absent constants left for their reference
    /// default-constants.php subsystem to resolve. WP_MEMORY_LIMIT is accepted
    /// as a configuration value; Rust has no PHP memory-limit setting.
    pub fn constant(&self, name: &str) -> Option<&Constant> {
        self.wordpress.get(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn valid() -> String {
        let mut config = String::from(
            "[database]\nname='test'\nuser='test'\npassword='SECRET_NEVER_LOG'\n[wordpress]\n",
        );
        for name in [
            "AUTH_KEY",
            "SECURE_AUTH_KEY",
            "LOGGED_IN_KEY",
            "NONCE_KEY",
            "AUTH_SALT",
            "SECURE_AUTH_SALT",
            "LOGGED_IN_SALT",
            "NONCE_SALT",
        ] {
            config.push_str(&format!("{name}='SECRET_NEVER_LOG'\n"));
        }
        config
    }
    #[test]
    fn config_accepts_constant_equivalents_and_preserves_types() {
        let mut source = valid();
        source.push_str("WP_DEBUG=true\nWP_POST_REVISIONS=5\nWP_MEMORY_LIMIT='40M'\nMULTISITE=false\nWP_HOME='https://example.test'\n");
        let config = Config::parse(&source).unwrap();
        assert!(matches!(
            config.constant("WP_DEBUG"),
            Some(Constant::Bool(true))
        ));
        assert!(matches!(
            config.constant("WP_POST_REVISIONS"),
            Some(Constant::Integer(5))
        ));
        assert!(config.constant("ABSENT").is_none());
    }
    #[test]
    fn deferred_network_installation_cannot_enable_network_schemas() {
        for value in ["true", "1", "'false'"] {
            let source = format!(
                "{}MULTISITE=false\nWP_INSTALLING_NETWORK={value}\n",
                valid()
            );
            assert!(matches!(
                Config::parse(&source),
                Err(ConfigError::DeferredMultisite)
            ));
        }
        for value in ["false", "0", "'0'", "''"] {
            let source = format!("{}WP_INSTALLING_NETWORK={value}\n", valid());
            assert!(Config::parse(&source).is_ok());
        }
    }

    #[test]
    fn malformed_secret_and_database_debug_are_redacted() {
        let broken = valid().replace("password='SECRET_NEVER_LOG'", "password='SECRET_NEVER_LOG");
        let error = Config::parse(&broken).err().unwrap();
        assert!(!error.to_string().contains("SECRET_NEVER_LOG"));
        assert!(!format!("{error:?}").contains("SECRET_NEVER_LOG"));
        let database = Config::parse(&valid()).unwrap().database;
        assert!(!format!("{database:?}").contains("SECRET_NEVER_LOG"));
    }
    #[test]
    fn prefix_injection_unknown_database_fields_and_missing_keys_are_rejected() {
        assert!(
            Config::parse(
                &valid().replace("name='test'", "name='test'\nprefix='wp_;DROP TABLE users;'")
            )
            .is_err()
        );
        assert!(
            Config::parse(
                &valid().replace("[wordpress]", "unknown='SECRET_NEVER_LOG'\n[wordpress]")
            )
            .is_err()
        );
        assert!(
            Config::parse(&valid().replace("AUTH_KEY='SECRET_NEVER_LOG'", "AUTH_KEY=''")).is_err()
        );
    }

    #[test]
    fn cache_and_server_config_defaults_and_overrides() {
        let default_cfg = Config::parse(&valid()).unwrap();
        assert!(!default_cfg.cache.shared);
        assert_eq!(default_cfg.cache.max_entries, 10_000);
        assert_eq!(default_cfg.cache.ttl_secs, 60);
        assert!(!default_cfg.cache.page_cache);
        assert_eq!(default_cfg.cache.page_cache_max_entries, 1_000);
        assert_eq!(default_cfg.cache.page_cache_ttl_secs, 60);
        assert_eq!(default_cfg.server.max_body_bytes, 16 * 1024 * 1024);
        assert_eq!(default_cfg.server.request_timeout_secs, 120);

        let mut custom = valid();
        custom.push_str(
            "[cache]\nshared = true\nmax_entries = 25000\nttl_secs = 300\n\
             page_cache = true\npage_cache_max_entries = 5000\npage_cache_ttl_secs = 120\n\
             [server]\nmax_body_bytes = 8388608\nrequest_timeout_secs = 30\n",
        );
        let cfg = Config::parse(&custom).unwrap();
        assert!(cfg.cache.shared);
        assert_eq!(cfg.cache.max_entries, 25_000);
        assert_eq!(cfg.cache.ttl_secs, 300);
        assert!(cfg.cache.page_cache);
        assert_eq!(cfg.cache.page_cache_max_entries, 5_000);
        assert_eq!(cfg.cache.page_cache_ttl_secs, 120);
        assert_eq!(cfg.server.max_body_bytes, 8 * 1024 * 1024);
        assert_eq!(cfg.server.request_timeout_secs, 30);
    }

    #[test]
    fn single_site_guard_matches_pinned_wordpress_detection() {
        let document: serde_json::Value =
            serde_json::from_str(include_str!("../harness/golden/config.json")).unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(document["source"], "wp-includes/load.php::is_multisite");
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 96);
        for (index, case) in cases.iter().enumerate() {
            assert_eq!(case["id"], format!("config:multisite:{index:04}"));
            let mut source = valid();
            for (name, value) in case["constants"].as_object().unwrap() {
                source.push_str(&format!("{name}={value}\n"));
            }
            let result = Config::parse(&source);
            if case["multisite"].as_bool().unwrap() {
                let error = result.err().expect("multisite must be refused");
                assert!(
                    matches!(error, ConfigError::DeferredMultisite),
                    "{}",
                    case["id"]
                );
                assert!(!error.to_string().contains("SECRET_NEVER_LOG"));
                assert!(!format!("{error:?}").contains("SECRET_NEVER_LOG"));
            } else {
                assert!(result.is_ok(), "{}", case["id"]);
            }
        }
    }
}
