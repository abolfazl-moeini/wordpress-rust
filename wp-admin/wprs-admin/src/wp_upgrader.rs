//! `wp-admin/includes/class-wp-upgrader.php` and `class-core-upgrader.php`
//! local methods and hooks.
//!
//! Ported from pinned WordPress 7.1.4 (offline/local DB, lock, string,
//! version-decision, and hook logic; remote downloads are not performed).

use crate::update::WP_VERSION;
use crate::upgrade_helpers::UpgradeDbContext;
use std::path::Path;
use wprs_hooks::apply_filters;
use wprs_model::ModelError;
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn str_val(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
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

fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    };
    let va = parse(a);
    let vb = parse(b);
    let len = va.len().max(vb.len());
    for i in 0..len {
        let pa = va.get(i).copied().unwrap_or(0);
        let pb = vb.get(i).copied().unwrap_or(0);
        if pa != pb {
            return pa.cmp(&pb);
        }
    }
    std::cmp::Ordering::Equal
}

fn php_basename(path: &str, suffix: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    if !suffix.is_empty() && base.ends_with(suffix) && base.len() > suffix.len() {
        base[..base.len() - suffix.len()].to_owned()
    } else {
        base.to_owned()
    }
}

/// Port of `WP_Upgrader` (`wp-admin/includes/class-wp-upgrader.php`).
#[derive(Clone, Debug, Default)]
pub struct WpUpgrader {
    pub strings: PhpArray,
}

impl WpUpgrader {
    /// `WP_Upgrader::__construct()`.
    pub fn new() -> Self {
        Self {
            strings: PhpArray::new(),
        }
    }

    /// `WP_Upgrader::generic_strings()`.
    pub fn generic_strings(&mut self) -> &PhpArray {
        let pairs: &[(&str, &str)] = &[
            ("bad_request", "Invalid data provided."),
            ("fs_unavailable", "Could not access filesystem."),
            ("fs_error", "Filesystem error."),
            (
                "fs_no_root_dir",
                "Unable to locate WordPress root directory.",
            ),
            (
                "fs_no_content_dir",
                "Unable to locate WordPress content directory (wp-content).",
            ),
            (
                "fs_no_plugins_dir",
                "Unable to locate WordPress plugin directory.",
            ),
            (
                "fs_no_themes_dir",
                "Unable to locate WordPress theme directory.",
            ),
            ("fs_no_folder", "Unable to locate needed folder (%s)."),
            ("no_package", "Package not available."),
            ("download_failed", "Download failed."),
            ("installing_package", "Installing the latest version&#8230;"),
            ("no_files", "The package contains no files."),
            ("folder_exists", "Destination folder already exists."),
            ("mkdir_failed", "Could not create directory."),
            (
                "incompatible_archive",
                "The package could not be installed.",
            ),
            (
                "files_not_writable",
                "The update cannot be installed because some files could not be copied. This is usually due to inconsistent file permissions.",
            ),
            ("dir_not_readable", "A directory could not be read."),
            ("maintenance_start", "Enabling Maintenance mode&#8230;"),
            ("maintenance_end", "Disabling Maintenance mode&#8230;"),
            (
                "temp_backup_mkdir_failed",
                "Could not create the upgrade-temp-backup directory.",
            ),
            (
                "temp_backup_move_failed",
                "Could not move the old version to the upgrade-temp-backup directory.",
            ),
            (
                "temp_backup_restore_failed",
                "Could not restore the original version of %s.",
            ),
            (
                "temp_backup_delete_failed",
                "Could not delete the temporary backup directory for %s.",
            ),
        ];
        for (k, v) in pairs {
            self.strings.insert(key(k), str_val(v));
        }
        &self.strings
    }

    /// `WP_Upgrader::create_lock()`.
    pub fn create_lock<C: UpgradeDbContext>(
        ctx: &mut C,
        lock_name: &str,
        release_timeout: Option<i64>,
    ) -> Result<bool, ModelError> {
        let timeout = release_timeout.filter(|&t| t > 0).unwrap_or(3600);
        let lock_option = format!("{lock_name}.lock");
        let now = ctx.unix_time().unwrap_or(0);
        let options_table = ctx.upgrade_table("options")?;
        let now_str = now.to_string();
        let sql = format!(
            "INSERT IGNORE INTO {options_table} ( `option_name`, `option_value`, `autoload` ) VALUES ({}, {}, 'off') /* LOCK */",
            sql_quote(lock_option.as_bytes()),
            sql_quote(now_str.as_bytes()),
        );
        let inserted = ctx.upgrade_execute(&sql)?;
        if inserted == 0 {
            let existing = wprs_options::get(ctx, &lock_option, None)?;
            if !existing.to_bool() {
                return Ok(false);
            }
            if existing.to_int() > now - timeout {
                return Ok(false);
            }
            Self::release_lock(ctx, lock_name)?;
            return Self::create_lock(ctx, lock_name, Some(timeout));
        }
        // Clear any stale `notoptions` entry and fire option update hooks.
        ctx.cache().flush();
        let _ = wprs_options::update(ctx, &lock_option, Value::Int(now), &Value::Bool(false))?;
        Ok(true)
    }

    /// `WP_Upgrader::release_lock()`.
    pub fn release_lock<C: UpgradeDbContext>(
        ctx: &mut C,
        lock_name: &str,
    ) -> Result<bool, ModelError> {
        Ok(wprs_options::delete(ctx, &format!("{lock_name}.lock"))?)
    }

    /// `WP_Upgrader::flatten_dirlist()`.
    pub fn flatten_dirlist(nested_files: &PhpArray, path: &str) -> PhpArray {
        let mut files = PhpArray::new();
        for (k, details) in nested_files.iter() {
            let name = match k {
                Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                Key::Int(i) => i.to_string(),
            };
            let full_key = format!("{path}{name}");
            files.insert(key(&full_key), details.clone());
            if let Value::Array(det_arr) = details
                && let Some(Value::Array(sub_files)) = det_arr.get(&key("files"))
                && !sub_files.is_empty()
            {
                let children = Self::flatten_dirlist(sub_files, &format!("{full_key}/"));
                for (ck, cv) in children.iter() {
                    // PHP `$files = $files + $children` keeps existing keys from `$files`.
                    if files.get(ck).is_none() {
                        files.insert(ck.clone(), cv.clone());
                    }
                }
            }
        }
        files
    }

    /// `WP_Upgrader::get_working_dir_name()`.
    pub fn get_working_dir_name(package: &str) -> Result<String, ModelError> {
        let step1 = php_basename(package, ".tmp");
        let name = php_basename(&step1, ".zip");
        let suffix =
            wprs_auth::pluggable::generate_password(16).map_err(|_| ModelError::Password)?;
        Ok(format!("{name}-{suffix}"))
    }

    /// `WP_Upgrader::download_package()` (pre-download filter, local file passthrough, empty error).
    pub fn download_package<C: UpgradeDbContext>(
        &self,
        ctx: &mut C,
        package: &str,
        hook_extra: &PhpArray,
    ) -> Result<Value, ModelError> {
        let reply = apply_filters(
            ctx,
            "upgrader_pre_download",
            Value::Bool(false),
            &[
                str_val(package),
                Value::Null,
                Value::Array(hook_extra.clone()),
            ],
        );
        if reply != Value::Bool(false) {
            return Ok(reply);
        }

        let lower = package.to_ascii_lowercase();
        let is_remote = lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("ftp://");
        if !is_remote && !package.is_empty() && Path::new(package).exists() {
            return Ok(str_val(package));
        }

        if package.is_empty() || package == "0" {
            let msg = self
                .strings
                .get(&key("no_package"))
                .cloned()
                .unwrap_or_else(|| str_val(""));
            let mut err = PhpArray::new();
            err.insert(key("error_code"), str_val("no_package"));
            err.insert(key("error_message"), msg);
            return Ok(Value::Array(err));
        }

        Err(ModelError::Unsupported(
            "remote download_package is disabled offline",
        ))
    }

    /// `WP_Upgrader::schedule_temp_backup_cleanup()`.
    pub fn schedule_temp_backup_cleanup<C: UpgradeDbContext>(
        ctx: &mut C,
    ) -> Result<(), ModelError> {
        let mut crons = match wprs_options::get(ctx, "cron", None)? {
            Value::Array(a) => a,
            _ => {
                let mut a = PhpArray::new();
                a.insert(key("version"), Value::Int(2));
                a
            }
        };
        let hook_key = key("wp_delete_temp_updater_backups");
        let empty_sig = key("40cd750bba9870f18aada2478b24840a");
        let already = crons.iter().any(|(_, v)| {
            if let Value::Array(hooks) = v
                && let Some(Value::Array(sigs)) = hooks.get(&hook_key)
            {
                sigs.get(&empty_sig).is_some()
            } else {
                false
            }
        });
        if already {
            return Ok(());
        }
        let now = ctx.unix_time().unwrap_or(0);
        let mut event = PhpArray::new();
        event.insert(key("schedule"), str_val("weekly"));
        event.insert(key("args"), Value::Array(PhpArray::new()));
        event.insert(key("interval"), Value::Int(604_800));
        let mut sigs = PhpArray::new();
        sigs.insert(empty_sig, Value::Array(event));
        let mut ts_hooks = match crons.get(&Key::Int(now)) {
            Some(Value::Array(a)) => a.clone(),
            _ => PhpArray::new(),
        };
        ts_hooks.insert(hook_key, Value::Array(sigs));
        crons.insert(Key::Int(now), Value::Array(ts_hooks));
        wprs_options::update(ctx, "cron", Value::Array(crons), &Value::Bool(true))?;
        Ok(())
    }
}

/// Port of `Core_Upgrader` (`wp-admin/includes/class-core-upgrader.php`).
#[derive(Clone, Debug, Default)]
pub struct CoreUpgrader {
    pub base: WpUpgrader,
}

impl CoreUpgrader {
    pub fn new() -> Self {
        Self {
            base: WpUpgrader::new(),
        }
    }

    /// `Core_Upgrader::upgrade_strings()`.
    pub fn upgrade_strings(&mut self) -> &PhpArray {
        let pairs: &[(&str, &str)] = &[
            ("up_to_date", "WordPress is at the latest version."),
            ("locked", "Another update is currently in progress."),
            ("no_package", "Update package not available."),
            (
                "downloading_package",
                "Downloading update from <span class=\"code pre\">%s</span>&#8230;",
            ),
            ("unpack_package", "Unpacking the update&#8230;"),
            ("copy_failed", "Could not copy files."),
            (
                "copy_failed_space",
                "Could not copy files. You may have run out of disk space.",
            ),
            (
                "start_rollback",
                "Attempting to restore the previous version.",
            ),
            (
                "rollback_was_required",
                "Due to an error during updating, WordPress has been restored to your previous version.",
            ),
        ];
        for (k, v) in pairs {
            self.base.strings.insert(key(k), str_val(v));
        }
        &self.base.strings
    }

    /// `Core_Upgrader::should_update_to_version()`.
    pub fn should_update_to_version<C: UpgradeDbContext>(
        ctx: &mut C,
        offered_ver: &str,
    ) -> Result<bool, ModelError> {
        let wp_version = WP_VERSION;
        let branch_of =
            |v: &str| -> String { v.split(['.', '-']).take(2).collect::<Vec<_>>().join(".") };
        let current_branch = branch_of(wp_version);
        let new_branch = branch_of(offered_ver);
        let current_is_dev = wp_version.find('-').is_some_and(|idx| idx > 0);

        let opt_eq = |v: Value, expected: &str| -> bool {
            match v {
                Value::String(b) => b == expected.as_bytes(),
                _ => false,
            }
        };
        let mut upgrade_dev = opt_eq(
            wprs_options::get(ctx, "auto_update_core_dev", Some(str_val("enabled")))?,
            "enabled",
        );
        let mut upgrade_minor = opt_eq(
            wprs_options::get(ctx, "auto_update_core_minor", Some(str_val("enabled")))?,
            "enabled",
        );
        let mut upgrade_major = opt_eq(
            wprs_options::get(ctx, "auto_update_core_major", Some(str_val("unset")))?,
            "enabled",
        );

        if let Some(const_val) = ctx.upgrade_constant_str("WP_AUTO_UPDATE_CORE") {
            if matches!(
                const_val.as_str(),
                "beta" | "rc" | "development" | "branch-development"
            ) {
                upgrade_dev = true;
                upgrade_minor = true;
                upgrade_major = true;
            } else if const_val == "minor" {
                upgrade_dev = false;
                upgrade_minor = true;
                upgrade_major = false;
            }
        }

        if offered_ver == wp_version {
            return Ok(false);
        }
        if version_cmp(wp_version, offered_ver) == std::cmp::Ordering::Greater {
            return Ok(false);
        }

        if let Value::Array(failure_data) = wprs_options::get(ctx, "auto_core_update_failed", None)?
        {
            if failure_data
                .get(&key("critical"))
                .is_some_and(Value::to_bool)
            {
                return Ok(false);
            }
            let fail_current = failure_data
                .get(&key("current"))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_default();
            if wp_version == fail_current && offered_ver.contains(".1.next.minor") {
                return Ok(false);
            }
            let retry = failure_data.get(&key("retry")).is_some_and(Value::to_bool);
            let fail_attempted = failure_data
                .get(&key("attempted"))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_default();
            if !retry && wp_version == fail_current && offered_ver == fail_attempted {
                return Ok(false);
            }
        }

        if current_is_dev
            && !apply_filters(
                ctx,
                "allow_dev_auto_core_updates",
                Value::Bool(upgrade_dev),
                &[],
            )
            .to_bool()
        {
            return Ok(false);
        }

        if current_branch == new_branch {
            return Ok(apply_filters(
                ctx,
                "allow_minor_auto_core_updates",
                Value::Bool(upgrade_minor),
                &[],
            )
            .to_bool());
        }

        if version_cmp(&new_branch, &current_branch) == std::cmp::Ordering::Greater {
            return Ok(apply_filters(
                ctx,
                "allow_major_auto_core_updates",
                Value::Bool(upgrade_major),
                &[],
            )
            .to_bool());
        }

        Ok(false)
    }
}
