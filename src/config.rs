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
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Constant {
    Bool(bool),
    Integer(i64),
    String(String),
}

#[derive(Debug)]
pub enum ConfigError {
    Read,
    Parse { line: usize },
    InvalidConstant,
    MissingSecret,
    Database(wprs_db::DbError),
}
impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read => formatter.write_str("Could not read wprs.toml; configure a fresh installation before serving"),
            // TOML's normal error includes source lines, which can contain passwords.
            Self::Parse { line } => write!(formatter, "Invalid runtime configuration near line {line}; source text is withheld to protect secrets"),
            Self::InvalidConstant => formatter.write_str("WordPress constant names must use uppercase ASCII letters, digits and underscores"),
            Self::MissingSecret => formatter.write_str("Configure all eight nonempty AUTH/SECURE_AUTH/LOGGED_IN/NONCE keys and salts under [wordpress]"),
            Self::Database(error) => fmt::Display::fmt(error, formatter),
        }
    }
}
impl Error for ConfigError {}

impl Config {
    pub fn read(path: &Path) -> Result<Self, ConfigError> {
        Self::parse(&fs::read_to_string(path).map_err(|_| ConfigError::Read)?)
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
        Ok(config)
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
        source.push_str("WP_DEBUG=true\nWP_POST_REVISIONS=5\nWP_MEMORY_LIMIT='40M'\nMULTISITE=true\nWP_HOME='https://example.test'\n");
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
}
