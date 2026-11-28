//! `wp-admin/includes/upgrade.php` utility and schema helpers.
//!
//! Ported from pinned WordPress 7.1.4:
//! `deslash`, `translate_level_to_role`, `__get_option`,
//! `wp_should_upgrade_global_tables`, `maybe_create_table`, `maybe_add_column`,
//! `drop_index`, `add_clean_index`, `maybe_convert_table_to_utf8mb4`,
//! `maybe_disable_link_manager`, `maybe_disable_automattic_widgets`,
//! `get_alloptions_110`, and `wp_check_mysql_version`.

use wprs_formatting::comment::stripslashes;
use wprs_formatting::strings::untrailingslashit;
use wprs_hooks::{HookContext, apply_filters};
use wprs_model::ModelError;
use wprs_options::OptionsWriteContext;
use wprs_php::{Key, PhpArray, Value};

/// Pinned WordPress 7.1.4 `wp-includes/version.php::$required_mysql_version`.
pub const REQUIRED_MYSQL_VERSION: &str = "5.5.5";

pub type UpgradeRow = Vec<(String, Option<Vec<u8>>)>;

/// Database and constant hooks required by `wp-admin/includes/upgrade.php`.
pub trait UpgradeDbContext: OptionsWriteContext + HookContext {
    fn upgrade_query_rows(&mut self, sql: &str) -> Result<Vec<UpgradeRow>, ModelError>;
    fn upgrade_execute(&mut self, sql: &str) -> Result<u64, ModelError>;
    fn upgrade_table(&self, name: &str) -> Result<String, ModelError>;
    fn upgrade_constant_str(&self, name: &str) -> Option<String>;
    fn upgrade_constant_defined(&self, name: &str) -> bool;
}

/// `wp-admin/includes/upgrade.php::deslash()`.
pub fn deslash(content: &[u8]) -> Vec<u8> {
    let pass1 = replace_backslash_runs_before(content, b'\'');
    let pass2 = replace_backslash_runs_before(&pass1, b'"');
    collapse_backslashes(&pass2)
}

fn replace_backslash_runs_before(input: &[u8], target: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'\\' {
            let start = i;
            while i < input.len() && input[i] == b'\\' {
                i += 1;
            }
            if i < input.len() && input[i] == target {
                out.push(target);
                i += 1;
            } else {
                out.extend_from_slice(&input[start..i]);
            }
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    out
}

fn collapse_backslashes(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'\\' {
            out.push(b'\\');
            while i < input.len() && input[i] == b'\\' {
                i += 1;
            }
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    out
}

/// `wp-admin/includes/upgrade.php::translate_level_to_role()`.
pub fn translate_level_to_role(level: &Value) -> &'static str {
    if level.loose_eq(&Value::Int(10))
        || level.loose_eq(&Value::Int(9))
        || level.loose_eq(&Value::Int(8))
    {
        "administrator"
    } else if level.loose_eq(&Value::Int(7))
        || level.loose_eq(&Value::Int(6))
        || level.loose_eq(&Value::Int(5))
    {
        "editor"
    } else if level.loose_eq(&Value::Int(4))
        || level.loose_eq(&Value::Int(3))
        || level.loose_eq(&Value::Int(2))
    {
        "author"
    } else if level.loose_eq(&Value::Int(1)) {
        "contributor"
    } else {
        "subscriber"
    }
}

fn sql_quote(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() + 2);
    out.push('\'');
    for &b in bytes {
        match b {
            b'\'' => out.push_str("\\'"),
            b'\\' => out.push_str("\\\\"),
            b'\0' => out.push_str("\\0"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            _ => out.push(b as char),
        }
    }
    out.push('\'');
    out
}

fn esc_like(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn first_var(rows: &[UpgradeRow]) -> Option<&[u8]> {
    rows.first()
        .and_then(|r| r.first())
        .and_then(|(_, v)| v.as_deref())
}

fn col_value<'a>(row: &'a UpgradeRow, name: &str) -> Option<&'a [u8]> {
    row.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .and_then(|(_, v)| v.as_deref())
}

/// `wp-admin/includes/upgrade.php::__get_option()`.
pub fn __get_option<C: UpgradeDbContext>(ctx: &mut C, setting: &str) -> Result<Value, ModelError> {
    if setting == "home"
        && let Some(wp_home) = ctx.upgrade_constant_str("WP_HOME")
    {
        return Ok(Value::String(untrailingslashit(wp_home.as_bytes())));
    }
    if setting == "siteurl"
        && let Some(wp_siteurl) = ctx.upgrade_constant_str("WP_SITEURL")
    {
        return Ok(Value::String(untrailingslashit(wp_siteurl.as_bytes())));
    }

    let options_table = ctx.upgrade_table("options")?;
    let sql = format!(
        "SELECT option_value FROM {options_table} WHERE option_name = {}",
        sql_quote(setting.as_bytes())
    );
    let rows = ctx.upgrade_query_rows(&sql)?;
    let mut option = first_var(&rows).map(|b| b.to_vec());

    if setting == "home" && option.as_deref().is_none_or(|b| b.is_empty() || b == b"0") {
        return __get_option(ctx, "siteurl");
    }

    if matches!(setting, "siteurl" | "home" | "category_base" | "tag_base") {
        let raw = option.unwrap_or_default();
        option = Some(untrailingslashit(&raw));
    }

    match option {
        None => Ok(Value::Null),
        Some(bytes) => Ok(wprs_php::storage::decode_stored(&bytes)),
    }
}

/// `wp-admin/includes/upgrade.php::wp_should_upgrade_global_tables()`.
pub fn wp_should_upgrade_global_tables<C: UpgradeDbContext>(ctx: &mut C) -> bool {
    if ctx.upgrade_constant_defined("DO_NOT_UPGRADE_GLOBAL_TABLES") {
        return false;
    }
    // Single-site: is_main_network() and is_main_site() are both true.
    let should_upgrade = Value::Bool(true);
    apply_filters(ctx, "wp_should_upgrade_global_tables", should_upgrade, &[]).to_bool()
}

/// `wp-admin/includes/upgrade.php::maybe_create_table()`.
pub fn maybe_create_table<C: UpgradeDbContext>(
    ctx: &mut C,
    table_name: &str,
    create_ddl: &str,
) -> Result<bool, ModelError> {
    let query = format!(
        "SHOW TABLES LIKE {}",
        sql_quote(esc_like(table_name).as_bytes())
    );
    let rows = ctx.upgrade_query_rows(&query)?;
    if first_var(&rows) == Some(table_name.as_bytes()) {
        return Ok(true);
    }
    let _ = ctx.upgrade_execute(create_ddl);
    let rows = ctx.upgrade_query_rows(&query)?;
    Ok(first_var(&rows) == Some(table_name.as_bytes()))
}

/// `wp-admin/includes/upgrade.php::drop_index()`.
pub fn drop_index<C: UpgradeDbContext>(
    ctx: &mut C,
    table: &str,
    index: &str,
) -> Result<bool, ModelError> {
    let _ = ctx.upgrade_execute(&format!("ALTER TABLE `{table}` DROP INDEX `{index}`"));
    for i in 0..25 {
        let _ = ctx.upgrade_execute(&format!("ALTER TABLE `{table}` DROP INDEX `{index}_{i}`"));
    }
    Ok(true)
}

/// `wp-admin/includes/upgrade.php::add_clean_index()`.
pub fn add_clean_index<C: UpgradeDbContext>(
    ctx: &mut C,
    table: &str,
    index: &str,
) -> Result<bool, ModelError> {
    drop_index(ctx, table, index)?;
    let _ = ctx.upgrade_execute(&format!("ALTER TABLE `{table}` ADD INDEX ( `{index}` )"));
    Ok(true)
}

/// `wp-admin/includes/upgrade.php::maybe_add_column()`.
pub fn maybe_add_column<C: UpgradeDbContext>(
    ctx: &mut C,
    table_name: &str,
    column_name: &str,
    create_ddl: &str,
) -> Result<bool, ModelError> {
    let has_col = |rows: &[UpgradeRow]| {
        rows.iter()
            .any(|row| row.first().and_then(|(_, v)| v.as_deref()) == Some(column_name.as_bytes()))
    };
    let desc_sql = format!("DESC {table_name}");
    if let Ok(rows) = ctx.upgrade_query_rows(&desc_sql)
        && has_col(&rows)
    {
        return Ok(true);
    }
    let _ = ctx.upgrade_execute(create_ddl);
    if let Ok(rows) = ctx.upgrade_query_rows(&desc_sql)
        && has_col(&rows)
    {
        return Ok(true);
    }
    Ok(false)
}

/// `wp-admin/includes/upgrade.php::maybe_convert_table_to_utf8mb4()`.
pub fn maybe_convert_table_to_utf8mb4<C: UpgradeDbContext>(
    ctx: &mut C,
    table: &str,
) -> Result<bool, ModelError> {
    let Ok(rows) = ctx.upgrade_query_rows(&format!("SHOW FULL COLUMNS FROM `{table}`")) else {
        return Ok(false);
    };
    if rows.is_empty() {
        return Ok(false);
    }
    for row in &rows {
        if let Some(collation) = col_value(row, "Collation")
            && !collation.is_empty()
        {
            let coll_str = String::from_utf8_lossy(collation);
            let charset = coll_str
                .split('_')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if charset != "utf8" && charset != "utf8mb4" {
                return Ok(false);
            }
        }
    }
    let Ok(status_rows) = ctx.upgrade_query_rows(&format!("SHOW TABLE STATUS LIKE '{table}'"))
    else {
        return Ok(false);
    };
    let Some(table_details) = status_rows.first() else {
        return Ok(false);
    };
    let table_collation = col_value(table_details, "Collation")
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();
    let table_charset = table_collation
        .split('_')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if table_charset == "utf8mb4" {
        return Ok(true);
    }
    Ok(ctx
        .upgrade_execute(&format!(
            "ALTER TABLE {table} CONVERT TO CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"
        ))
        .is_ok())
}

/// `wp-admin/includes/upgrade.php::get_alloptions_110()`.
pub fn get_alloptions_110<C: UpgradeDbContext>(ctx: &mut C) -> Result<PhpArray, ModelError> {
    let options_table = ctx.upgrade_table("options")?;
    let rows = ctx.upgrade_query_rows(&format!(
        "SELECT option_name, option_value FROM {options_table}"
    ))?;
    let mut all = PhpArray::new();
    for row in rows {
        let Some(name_bytes) = col_value(&row, "option_name") else {
            continue;
        };
        let mut val = col_value(&row, "option_value").unwrap_or(&[]).to_vec();
        if matches!(name_bytes, b"siteurl" | b"home" | b"category_base") {
            val = untrailingslashit(&val);
        }
        val = stripslashes(&val);
        all.insert(Key::from_bytes(name_bytes.to_vec()), Value::String(val));
    }
    Ok(all)
}

/// `wp-admin/includes/upgrade.php::maybe_disable_link_manager()`.
pub fn maybe_disable_link_manager<C: UpgradeDbContext>(
    ctx: &mut C,
    current_db_version: i64,
) -> Result<(), ModelError> {
    if current_db_version < 22006 {
        return Ok(());
    }
    let enabled = wprs_options::get(ctx, "link_manager_enabled", None)?;
    if !enabled.to_bool() {
        return Ok(());
    }
    let links_table = ctx.upgrade_table("links")?;
    let rows = ctx.upgrade_query_rows(&format!("SELECT link_id FROM {links_table} LIMIT 1"))?;
    if first_var(&rows).is_none() {
        wprs_options::update(ctx, "link_manager_enabled", Value::Int(0), &Value::Null)?;
    }
    Ok(())
}

/// `wp-admin/includes/upgrade.php::maybe_disable_automattic_widgets()`.
pub fn maybe_disable_automattic_widgets<C: UpgradeDbContext>(
    ctx: &mut C,
) -> Result<(), ModelError> {
    let plugins = __get_option(ctx, "active_plugins")?;
    let Value::Array(arr) = plugins else {
        return Ok(());
    };
    let mut found_idx: Option<usize> = None;
    for (idx, (_, val)) in arr.iter().enumerate() {
        let bytes = val.to_string_bytes();
        let trimmed = bytes.as_slice().trim_ascii_end();
        let base = trimmed
            .rsplit(|&b| b == b'/' || b == b'\\')
            .next()
            .unwrap_or(trimmed);
        if base == b"widgets.php" {
            found_idx = Some(idx);
            break;
        }
    }
    let Some(remove_idx) = found_idx else {
        return Ok(());
    };
    // array_splice( $plugins, array_search( $plugin, $plugins, true ), 1 ):
    // re-indexes numeric keys sequentially while preserving string keys.
    let mut updated = PhpArray::new();
    let mut next_int = 0i64;
    for (idx, (k, v)) in arr.iter().enumerate() {
        if idx == remove_idx {
            continue;
        }
        match k {
            Key::Int(_) => {
                updated.insert(Key::Int(next_int), v.clone());
                next_int += 1;
            }
            Key::String(_) => {
                updated.insert(k.clone(), v.clone());
            }
        }
    }
    wprs_options::update(ctx, "active_plugins", Value::Array(updated), &Value::Null)?;
    Ok(())
}

/// `wp-admin/includes/upgrade.php::wp_check_mysql_version()`.
/// Returns `Ok(())` when the connected database meets `REQUIRED_MYSQL_VERSION`.
pub fn wp_check_mysql_version<C: UpgradeDbContext>(ctx: &mut C) -> Result<(), ModelError> {
    let rows = ctx.upgrade_query_rows("SELECT VERSION()")?;
    let raw = first_var(&rows)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();
    let version: String = raw
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if version_lt(&version, REQUIRED_MYSQL_VERSION) {
        return Err(ModelError::Unsupported(
            "database version below WordPress required_mysql_version",
        ));
    }
    Ok(())
}

fn version_lt(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let va = parse(a);
    let vb = parse(b);
    let len = va.len().max(vb.len());
    for i in 0..len {
        let pa = va.get(i).copied().unwrap_or(0);
        let pb = vb.get(i).copied().unwrap_or(0);
        if pa != pb {
            return pa < pb;
        }
    }
    false
}
