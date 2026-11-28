//! wp-admin/includes/schema.php::wp_get_db_schema, single-site `all` scope.
//! The SQL is a Rust-owned port; the product never reads PHP source.
use crate::DbError;

pub const SINGLE_SITE_TABLES: &[&str] = &[
    "users",
    "usermeta",
    "termmeta",
    "terms",
    "term_taxonomy",
    "term_relationships",
    "commentmeta",
    "comments",
    "links",
    "options",
    "postmeta",
    "posts",
];

/// Render the pinned schema with validated identifiers and a resolved charset.
/// Hooks, alternate scopes and deferred multisite schemas remain separate work.
pub fn single_site(prefix: &str, charset: &str, collate: &str) -> Result<Vec<String>, DbError> {
    let identifier = |value: &str| {
        value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    };
    if !identifier(prefix)
        || SINGLE_SITE_TABLES
            .iter()
            .any(|name| prefix.len() + name.len() > 64)
    {
        return Err(DbError::Configuration(
            "Invalid or overlong schema table prefix",
        ));
    }
    if charset != "utf8mb4" || collate.is_empty() || !identifier(collate) {
        return Err(DbError::Configuration(
            "Invalid schema charset or collation",
        ));
    }
    let source = include_str!("../../schema/single-site.sql");
    let sql = source
        .lines()
        .filter(|line| !line.starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    let sql = sql.replace("{prefix}", prefix).replace(
        "{charset_collate}",
        &format!("DEFAULT CHARACTER SET {charset} COLLATE {collate}"),
    );
    Ok(sql
        .split(';')
        .map(str::trim)
        .filter(|sql| !sql.is_empty())
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_identifiers_reject_injection_and_mysql_name_overflow() {
        for prefix in ["wp_;DROP TABLE users", "wp_`", "é_", &"p".repeat(47)] {
            assert!(single_site(prefix, "utf8mb4", "utf8mb4_bin").is_err());
        }
        assert!(single_site(&"p".repeat(46), "utf8mb4", "utf8mb4_bin").is_ok());
        assert!(single_site("wp_", "utf8mb4;SELECT 1", "utf8mb4_bin").is_err());
        assert!(single_site("wp_", "utf8mb4", "utf8mb4_bin;SELECT 1").is_err());
    }
}
