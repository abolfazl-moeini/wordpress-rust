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

    /// `WP_Upgrader::init()`.
    pub fn init(&mut self) -> &PhpArray {
        self.generic_strings()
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

fn wp_error_val(code: &str, message: &str, data: Option<&str>) -> Value {
    let mut err = PhpArray::new();
    err.insert(key("error_code"), str_val(code));
    err.insert(key("error_message"), str_val(message));
    if let Some(d) = data {
        err.insert(key("error_data"), str_val(d));
    }
    Value::Array(err)
}

fn is_error_val(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.get(&key("error_code")).is_some(),
        Value::Object { class, .. } => class == "WP_Error",
        _ => false,
    }
}

fn is_wp_version_compatible(required: &str) -> bool {
    if required.is_empty() {
        return true;
    }
    let clean_wp = WP_VERSION.split('-').next().unwrap_or(WP_VERSION);
    version_cmp(clean_wp, required) != std::cmp::Ordering::Less
}

fn wp_doing_cron<C: UpgradeDbContext>(ctx: &mut C) -> bool {
    let defined = ctx.upgrade_constant_defined("DOING_CRON");
    apply_filters(ctx, "wp_doing_cron", Value::Bool(defined), &[]).to_bool()
}

fn is_plugin_active<C: UpgradeDbContext>(ctx: &mut C, plugin: &str) -> Result<bool, ModelError> {
    if plugin.is_empty() {
        return Ok(false);
    }
    let active = wprs_options::get(ctx, "active_plugins", Some(Value::Array(PhpArray::new())))?;
    if let Value::Array(arr) = active {
        for (_, v) in arr.iter() {
            if v.to_string_bytes() == plugin.as_bytes() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn deactivate_plugin_silently<C: UpgradeDbContext>(
    ctx: &mut C,
    plugin: &str,
) -> Result<(), ModelError> {
    let active = wprs_options::get(ctx, "active_plugins", Some(Value::Array(PhpArray::new())))?;
    if let Value::Array(arr) = active {
        let mut updated = PhpArray::new();
        let mut changed = false;
        for (k, v) in arr.iter() {
            if v.to_string_bytes() == plugin.as_bytes() {
                changed = true;
            } else {
                updated.insert(k.clone(), v.clone());
            }
        }
        if changed {
            wprs_options::update(ctx, "active_plugins", Value::Array(updated), &Value::Null)?;
        }
    }
    Ok(())
}

fn active_stylesheet<C: UpgradeDbContext>(ctx: &mut C) -> Result<String, ModelError> {
    let raw = wprs_options::get(ctx, "stylesheet", Some(str_val("")))?;
    let filtered = apply_filters(ctx, "stylesheet", raw, &[]);
    Ok(String::from_utf8_lossy(&filtered.to_string_bytes()).into_owned())
}

fn transient_has_response<C: UpgradeDbContext>(
    ctx: &mut C,
    transient_name: &str,
    item_key: &str,
) -> Result<bool, ModelError> {
    let current = wprs_options::site_transients::get(ctx, transient_name)?;
    let props = match &current {
        Value::Object { properties, .. } => Some(properties),
        Value::Array(a) => match a.get(&key("__php_properties")) {
            Some(Value::Array(p)) => Some(p),
            _ => Some(a),
        },
        _ => None,
    };
    let Some(props) = props else {
        return Ok(false);
    };
    let Some(Value::Array(resp)) = props.get(&key("response")) else {
        return Ok(false);
    };
    Ok(resp.get(&key(item_key)).is_some())
}

/// Port of `Plugin_Upgrader` (`wp-admin/includes/class-plugin-upgrader.php`).
#[derive(Clone, Debug)]
pub struct PluginUpgrader {
    pub base: WpUpgrader,
    pub result: Value,
    pub bulk: bool,
    pub new_plugin_data: PhpArray,
}

impl Default for PluginUpgrader {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginUpgrader {
    pub fn new() -> Self {
        Self {
            base: WpUpgrader::new(),
            result: Value::Null,
            bulk: false,
            new_plugin_data: PhpArray::new(),
        }
    }

    /// `Plugin_Upgrader::upgrade_strings()`.
    pub fn upgrade_strings(&mut self) -> &PhpArray {
        let pairs: &[(&str, &str)] = &[
            ("up_to_date", "The plugin is at the latest version."),
            ("no_package", "Update package not available."),
            (
                "downloading_package",
                "Downloading update from <span class=\"code pre\">%s</span>&#8230;",
            ),
            ("unpack_package", "Unpacking the update&#8230;"),
            (
                "remove_old",
                "Removing the old version of the plugin&#8230;",
            ),
            ("remove_old_failed", "Could not remove the old plugin."),
            ("process_failed", "Plugin update failed."),
            ("process_success", "Plugin updated successfully."),
            ("process_bulk_success", "Plugins updated successfully."),
        ];
        for (k, v) in pairs {
            self.base.strings.insert(key(k), str_val(v));
        }
        &self.base.strings
    }

    /// `Plugin_Upgrader::install_strings()`.
    pub fn install_strings(&mut self, skin_overwrite: Option<&str>) -> &PhpArray {
        let pairs: &[(&str, &str)] = &[
            ("no_package", "Installation package not available."),
            (
                "downloading_package",
                "Downloading installation package from <span class=\"code pre\">%s</span>&#8230;",
            ),
            ("unpack_package", "Unpacking the package&#8230;"),
            ("installing_package", "Installing the plugin&#8230;"),
            ("remove_old", "Removing the current plugin&#8230;"),
            ("remove_old_failed", "Could not remove the current plugin."),
            ("no_files", "The plugin contains no files."),
            ("process_failed", "Plugin installation failed."),
            ("process_success", "Plugin installed successfully."),
            (
                "process_success_specific",
                "Successfully installed the plugin <strong>%1$s %2$s</strong>.",
            ),
        ];
        for (k, v) in pairs {
            self.base.strings.insert(key(k), str_val(v));
        }
        match skin_overwrite {
            Some("update-plugin") => {
                self.base.strings.insert(
                    key("installing_package"),
                    str_val("Updating the plugin&#8230;"),
                );
                self.base
                    .strings
                    .insert(key("process_failed"), str_val("Plugin update failed."));
                self.base.strings.insert(
                    key("process_success"),
                    str_val("Plugin updated successfully."),
                );
            }
            Some("downgrade-plugin") => {
                self.base.strings.insert(
                    key("installing_package"),
                    str_val("Downgrading the plugin&#8230;"),
                );
                self.base
                    .strings
                    .insert(key("process_failed"), str_val("Plugin downgrade failed."));
                self.base.strings.insert(
                    key("process_success"),
                    str_val("Plugin downgraded successfully."),
                );
            }
            _ => {}
        }
        &self.base.strings
    }

    /// `Plugin_Upgrader::check_package()`.
    pub fn check_package<C: UpgradeDbContext>(&mut self, ctx: &mut C, source: Value) -> Value {
        self.new_plugin_data = PhpArray::new();
        if is_error_val(&source) {
            return source;
        }
        let source_str = String::from_utf8_lossy(&source.to_string_bytes()).into_owned();
        let dir = Path::new(&source_str);
        if !dir.is_dir() {
            return source;
        }

        let mut php_files: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "php"))
            .collect();
        php_files.sort();

        let mut default_headers = PhpArray::new();
        for (k, v) in [
            ("Name", "Plugin Name"),
            ("PluginURI", "Plugin URI"),
            ("Version", "Version"),
            ("Description", "Description"),
            ("Author", "Author"),
            ("AuthorURI", "Author URI"),
            ("TextDomain", "Text Domain"),
            ("DomainPath", "Domain Path"),
            ("Network", "Network"),
            ("RequiresWP", "Requires at least"),
            ("RequiresPHP", "Requires PHP"),
            ("UpdateURI", "Update URI"),
            ("RequiresPlugins", "Requires Plugins"),
        ] {
            default_headers.insert(key(k), str_val(v));
        }

        for file in php_files {
            if let Some(p) = file.to_str() {
                let data =
                    wprs_hooks::get_file_data(ctx, p.as_bytes(), &default_headers, b"plugin");
                let has_name = data
                    .get(&key("Name"))
                    .is_some_and(|v| !v.to_string_bytes().is_empty());
                if has_name {
                    self.new_plugin_data = data;
                    break;
                }
            }
        }

        let incompat = self
            .base
            .strings
            .get(&key("incompatible_archive"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();

        if self.new_plugin_data.is_empty() {
            return wp_error_val(
                "incompatible_archive_no_plugins",
                &incompat,
                Some("No valid plugins were found."),
            );
        }

        let requires_wp = self
            .new_plugin_data
            .get(&key("RequiresWP"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        if !is_wp_version_compatible(&requires_wp) {
            let err = format!(
                "Your WordPress version is {WP_VERSION}, however the uploaded plugin requires {requires_wp}."
            );
            return wp_error_val("incompatible_wp_required_version", &incompat, Some(&err));
        }

        source
    }

    /// `Plugin_Upgrader::plugin_info()`.
    pub fn plugin_info(&self) -> Value {
        let Value::Array(res) = &self.result else {
            return Value::Bool(false);
        };
        let Some(dest) = res.get(&key("destination_name")) else {
            return Value::Bool(false);
        };
        if dest.to_string_bytes().is_empty() {
            return Value::Bool(false);
        }
        // wprs has no PHP plugin files (SPEC §2.3).
        Value::Bool(false)
    }

    /// `Plugin_Upgrader::deactivate_plugin_before_upgrade()`.
    pub fn deactivate_plugin_before_upgrade<C: UpgradeDbContext>(
        &self,
        ctx: &mut C,
        response: Value,
        plugin_args: &PhpArray,
    ) -> Result<Value, ModelError> {
        if is_error_val(&response) {
            return Ok(response);
        }
        if wp_doing_cron(ctx) {
            return Ok(response);
        }
        let plugin = plugin_args
            .get(&key("plugin"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        if plugin.is_empty() {
            let bad = self
                .base
                .strings
                .get(&key("bad_request"))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_default();
            return Ok(wp_error_val("bad_request", &bad, None));
        }
        if is_plugin_active(ctx, &plugin)? {
            deactivate_plugin_silently(ctx, &plugin)?;
        }
        Ok(response)
    }

    /// `Plugin_Upgrader::active_before()`.
    pub fn active_before<C: UpgradeDbContext>(
        &self,
        ctx: &mut C,
        response: Value,
        plugin_args: &PhpArray,
    ) -> Result<Value, ModelError> {
        if is_error_val(&response) || !wp_doing_cron(ctx) {
            return Ok(response);
        }
        let plugin = plugin_args
            .get(&key("plugin"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        if !is_plugin_active(ctx, &plugin)? {
            return Ok(response);
        }
        Ok(response)
    }

    /// `Plugin_Upgrader::active_after()`.
    pub fn active_after<C: UpgradeDbContext>(
        &self,
        ctx: &mut C,
        response: Value,
        plugin_args: &PhpArray,
    ) -> Result<Value, ModelError> {
        if is_error_val(&response) || !wp_doing_cron(ctx) {
            return Ok(response);
        }
        let plugin = plugin_args
            .get(&key("plugin"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        if !is_plugin_active(ctx, &plugin)? {
            return Ok(response);
        }
        Ok(response)
    }

    /// `Plugin_Upgrader::upgrade()` (local up-to-date check; remote downloads refuse).
    pub fn upgrade<C: UpgradeDbContext>(
        &mut self,
        ctx: &mut C,
        plugin: &str,
    ) -> Result<Value, ModelError> {
        self.base.generic_strings();
        self.upgrade_strings();
        if !transient_has_response(ctx, "update_plugins", plugin)? {
            self.result = Value::Bool(false);
            return Ok(Value::Bool(false));
        }
        Err(ModelError::Unsupported(
            "remote Plugin_Upgrader::upgrade is disabled offline",
        ))
    }
}

/// Port of `Theme_Upgrader` (`wp-admin/includes/class-theme-upgrader.php`).
#[derive(Clone, Debug)]
pub struct ThemeUpgrader {
    pub base: WpUpgrader,
    pub result: Value,
    pub bulk: bool,
    pub new_theme_data: PhpArray,
}

impl Default for ThemeUpgrader {
    fn default() -> Self {
        Self::new()
    }
}

impl ThemeUpgrader {
    pub fn new() -> Self {
        Self {
            base: WpUpgrader::new(),
            result: Value::Null,
            bulk: false,
            new_theme_data: PhpArray::new(),
        }
    }

    /// `Theme_Upgrader::upgrade_strings()`.
    pub fn upgrade_strings(&mut self) -> &PhpArray {
        let pairs: &[(&str, &str)] = &[
            ("up_to_date", "The theme is at the latest version."),
            ("no_package", "Update package not available."),
            (
                "downloading_package",
                "Downloading update from <span class=\"code pre\">%s</span>&#8230;",
            ),
            ("unpack_package", "Unpacking the update&#8230;"),
            ("remove_old", "Removing the old version of the theme&#8230;"),
            ("remove_old_failed", "Could not remove the old theme."),
            ("process_failed", "Theme update failed."),
            ("process_success", "Theme updated successfully."),
        ];
        for (k, v) in pairs {
            self.base.strings.insert(key(k), str_val(v));
        }
        &self.base.strings
    }

    /// `Theme_Upgrader::install_strings()`.
    pub fn install_strings(&mut self, skin_overwrite: Option<&str>) -> &PhpArray {
        let pairs: &[(&str, &str)] = &[
            ("no_package", "Installation package not available."),
            (
                "downloading_package",
                "Downloading installation package from <span class=\"code pre\">%s</span>&#8230;",
            ),
            ("unpack_package", "Unpacking the package&#8230;"),
            ("installing_package", "Installing the theme&#8230;"),
            ("remove_old", "Removing the old version of the theme&#8230;"),
            ("remove_old_failed", "Could not remove the old theme."),
            ("no_files", "The theme contains no files."),
            ("process_failed", "Theme installation failed."),
            ("process_success", "Theme installed successfully."),
            (
                "process_success_specific",
                "Successfully installed the theme <strong>%1$s %2$s</strong>.",
            ),
            (
                "parent_theme_search",
                "This theme requires a parent theme. Checking if it is installed&#8230;",
            ),
            (
                "parent_theme_prepare_install",
                "Preparing to install <strong>%1$s %2$s</strong>&#8230;",
            ),
            (
                "parent_theme_currently_installed",
                "The parent theme, <strong>%1$s %2$s</strong>, is currently installed.",
            ),
            (
                "parent_theme_install_success",
                "Successfully installed the parent theme, <strong>%1$s %2$s</strong>.",
            ),
            (
                "parent_theme_not_found",
                "<strong>The parent theme could not be found.</strong> You will need to install the parent theme, <strong>%s</strong>, before you can use this child theme.",
            ),
            (
                "current_theme_has_errors",
                "The active theme has the following error: \"%s\".",
            ),
        ];
        for (k, v) in pairs {
            self.base.strings.insert(key(k), str_val(v));
        }
        match skin_overwrite {
            Some("update-theme") => {
                self.base.strings.insert(
                    key("installing_package"),
                    str_val("Updating the theme&#8230;"),
                );
                self.base
                    .strings
                    .insert(key("process_failed"), str_val("Theme update failed."));
                self.base.strings.insert(
                    key("process_success"),
                    str_val("Theme updated successfully."),
                );
            }
            Some("downgrade-theme") => {
                self.base.strings.insert(
                    key("installing_package"),
                    str_val("Downgrading the theme&#8230;"),
                );
                self.base
                    .strings
                    .insert(key("process_failed"), str_val("Theme downgrade failed."));
                self.base.strings.insert(
                    key("process_success"),
                    str_val("Theme downgraded successfully."),
                );
            }
            _ => {}
        }
        &self.base.strings
    }

    /// `Theme_Upgrader::hide_activate_preview_actions()`.
    pub fn hide_activate_preview_actions(actions: &PhpArray) -> PhpArray {
        let mut out = actions.clone();
        out.remove(&key("activate"));
        out.remove(&key("preview"));
        out
    }

    /// `Theme_Upgrader::check_package()`.
    pub fn check_package<C: UpgradeDbContext>(&mut self, ctx: &mut C, source: Value) -> Value {
        self.new_theme_data = PhpArray::new();
        if is_error_val(&source) {
            return source;
        }
        let source_str = String::from_utf8_lossy(&source.to_string_bytes()).into_owned();
        let dir = Path::new(&source_str);
        if !dir.is_dir() {
            return source;
        }

        let incompat = self
            .base
            .strings
            .get(&key("incompatible_archive"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();

        let style_path = dir.join("style.css");
        if !style_path.exists() {
            return wp_error_val(
                "incompatible_archive_theme_no_style",
                &incompat,
                Some("The theme is missing the <code>style.css</code> stylesheet."),
            );
        }

        let mut headers = PhpArray::new();
        for (k, v) in [
            ("Name", "Theme Name"),
            ("Version", "Version"),
            ("Author", "Author"),
            ("Template", "Template"),
            ("RequiresWP", "Requires at least"),
            ("RequiresPHP", "Requires PHP"),
        ] {
            headers.insert(key(k), str_val(v));
        }

        let new_theme_data =
            wprs_hooks::get_file_data(ctx, style_path.to_string_lossy().as_bytes(), &headers, b"");

        let name = new_theme_data
            .get(&key("Name"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        if name.is_empty() {
            return wp_error_val(
                "incompatible_archive_theme_no_name",
                &incompat,
                Some(
                    "The <code>style.css</code> stylesheet does not contain a valid theme header.",
                ),
            );
        }

        let template = new_theme_data
            .get(&key("Template"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        if template.is_empty()
            && !dir.join("index.php").exists()
            && !dir.join("templates/index.html").exists()
            && !dir.join("block-templates/index.html").exists()
        {
            return wp_error_val(
                "incompatible_archive_theme_no_index",
                &incompat,
                Some(
                    "Template is missing. Standalone themes need to have a <code>templates/index.html</code> or <code>index.php</code> template file. <a href=\"https://developer.wordpress.org/themes/advanced-topics/child-themes/\">Child themes</a> need to have a <code>Template</code> header in the <code>style.css</code> stylesheet.",
                ),
            );
        }

        let requires_wp = new_theme_data
            .get(&key("RequiresWP"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        if !is_wp_version_compatible(&requires_wp) {
            let err = format!(
                "Your WordPress version is {WP_VERSION}, however the uploaded theme requires {requires_wp}."
            );
            return wp_error_val("incompatible_wp_required_version", &incompat, Some(&err));
        }

        self.new_theme_data = new_theme_data;
        source
    }

    /// `Theme_Upgrader::theme_info()`.
    pub fn theme_info<C: UpgradeDbContext>(&self, ctx: &mut C, theme: Option<&str>) -> Value {
        let slug = match theme {
            Some(s) if !s.is_empty() => s.to_owned(),
            _ => match &self.result {
                Value::Array(res) => match res.get(&key("destination_name")) {
                    Some(v) if !v.to_string_bytes().is_empty() => {
                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                    }
                    _ => return Value::Bool(false),
                },
                _ => return Value::Bool(false),
            },
        };
        let Some((name, stylesheet, template, exists)) = ctx.upgrade_theme_info(&slug) else {
            return Value::Bool(false);
        };
        let mut out = PhpArray::new();
        out.insert(key("name"), str_val(&name));
        out.insert(key("stylesheet"), str_val(&stylesheet));
        out.insert(key("template"), str_val(&template));
        out.insert(key("exists"), Value::Bool(exists));
        Value::Array(out)
    }

    /// `Theme_Upgrader::current_before()`.
    pub fn current_before<C: UpgradeDbContext>(
        &self,
        ctx: &mut C,
        response: Value,
        theme_args: &PhpArray,
    ) -> Result<Value, ModelError> {
        if is_error_val(&response) {
            return Ok(response);
        }
        let theme = theme_args
            .get(&key("theme"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        if active_stylesheet(ctx)? != theme {
            return Ok(response);
        }
        Ok(response)
    }

    /// `Theme_Upgrader::current_after()`.
    pub fn current_after<C: UpgradeDbContext>(
        &self,
        ctx: &mut C,
        response: Value,
        theme_args: &PhpArray,
    ) -> Result<Value, ModelError> {
        if is_error_val(&response) {
            return Ok(response);
        }
        let theme = theme_args
            .get(&key("theme"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        if active_stylesheet(ctx)? != theme {
            return Ok(response);
        }
        Ok(response)
    }

    /// `Theme_Upgrader::upgrade()` (local up-to-date check; remote downloads refuse).
    pub fn upgrade<C: UpgradeDbContext>(
        &mut self,
        ctx: &mut C,
        theme: &str,
    ) -> Result<Value, ModelError> {
        self.base.generic_strings();
        self.upgrade_strings();
        if !transient_has_response(ctx, "update_themes", theme)? {
            self.result = Value::Bool(false);
            return Ok(Value::Bool(false));
        }
        Err(ModelError::Unsupported(
            "remote Theme_Upgrader::upgrade is disabled offline",
        ))
    }
}

/// `wp-includes/update.php::wp_get_translation_updates()`.
pub fn wp_get_translation_updates<C: UpgradeDbContext>(
    ctx: &mut C,
) -> Result<Vec<Value>, ModelError> {
    let mut updates = Vec::new();
    for transient_name in ["update_core", "update_plugins", "update_themes"] {
        let val = wprs_options::site_transients::get(ctx, transient_name)?;
        let props = match &val {
            Value::Object { properties, .. } => Some(properties),
            Value::Array(a) => match a.get(&key("__php_properties")) {
                Some(Value::Array(p)) => Some(p),
                _ => Some(a),
            },
            _ => None,
        };
        let Some(props) = props else {
            continue;
        };
        let Some(Value::Array(translations)) = props.get(&key("translations")) else {
            continue;
        };
        for (_, item) in translations.iter() {
            let item_obj = match item {
                Value::Object { .. } => item.clone(),
                Value::Array(a) => {
                    if let Some(Value::Array(p)) = a.get(&key("__php_properties")) {
                        Value::Object {
                            class: "stdClass".into(),
                            properties: p.clone(),
                        }
                    } else {
                        Value::Object {
                            class: "stdClass".into(),
                            properties: a.clone(),
                        }
                    }
                }
                _ => continue,
            };
            updates.push(item_obj);
        }
    }
    Ok(updates)
}

/// Port of `Language_Pack_Upgrader` (`wp-admin/includes/class-language-pack-upgrader.php`).
#[derive(Clone, Debug)]
pub struct LanguagePackUpgrader {
    pub base: WpUpgrader,
    pub result: Value,
    pub bulk: bool,
}

impl Default for LanguagePackUpgrader {
    fn default() -> Self {
        Self::new()
    }
}

impl LanguagePackUpgrader {
    pub fn new() -> Self {
        Self {
            base: WpUpgrader::new(),
            result: Value::Null,
            bulk: true,
        }
    }

    /// `Language_Pack_Upgrader::upgrade_strings()`.
    pub fn upgrade_strings(&mut self) -> &PhpArray {
        let pairs: &[(&str, &str)] = &[
            (
                "starting_upgrade",
                "Some of your translations need updating. Sit tight for a few more seconds while they are updated as well.",
            ),
            ("up_to_date", "Your translations are all up to date."),
            ("no_package", "Update package not available."),
            (
                "downloading_package",
                "Downloading translation from <span class=\"code pre\">%s</span>&#8230;",
            ),
            ("unpack_package", "Unpacking the update&#8230;"),
            ("process_failed", "Translation update failed."),
            ("process_success", "Translation updated successfully."),
            (
                "remove_old",
                "Removing the old version of the translation&#8230;",
            ),
            ("remove_old_failed", "Could not remove the old translation."),
        ];
        for (k, v) in pairs {
            self.base.strings.insert(key(k), str_val(v));
        }
        &self.base.strings
    }

    /// `Language_Pack_Upgrader::get_name_for_update()`.
    pub fn get_name_for_update<C: UpgradeDbContext>(
        &self,
        ctx: &mut C,
        update: &PhpArray,
    ) -> String {
        let kind = update
            .get(&key("type"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        let slug = update
            .get(&key("slug"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        match kind.as_str() {
            "core" => "WordPress".to_owned(),
            "theme" => match ctx.upgrade_theme_info(&slug) {
                Some((name, _, _, true)) => name,
                _ => String::new(),
            },
            "plugin" => String::new(),
            _ => String::new(),
        }
    }

    /// `Language_Pack_Upgrader::check_package()`.
    pub fn check_package(&self, source: Value, remote_source: &str) -> Value {
        if is_error_val(&source) {
            return source;
        }
        let mut po = false;
        let mut mo = false;
        let mut php = false;
        if let Ok(entries) = std::fs::read_dir(remote_source) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let s = name.to_string_lossy();
                if s.ends_with(".po") {
                    po = true;
                } else if s.ends_with(".mo") {
                    mo = true;
                } else if s.ends_with(".l10n.php") {
                    php = true;
                }
            }
        }
        if php || (mo && po) {
            return source;
        }
        let incompat = self
            .base
            .strings
            .get(&key("incompatible_archive"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();
        wp_error_val(
            "incompatible_archive_pomo",
            &incompat,
            Some(
                "The language pack is missing either the <code>.po</code>, <code>.mo</code>, or <code>.l10n.php</code> files.",
            ),
        )
    }

    /// `Language_Pack_Upgrader::async_upgrade()`.
    pub fn async_upgrade<C: UpgradeDbContext>(
        ctx: &mut C,
        is_self_recursion: bool,
        wp_content_dir: &str,
    ) -> Result<bool, ModelError> {
        if is_self_recursion {
            return Ok(false);
        }
        let language_updates = wp_get_translation_updates(ctx)?;
        if language_updates.is_empty() {
            return Ok(false);
        }
        let vcs = crate::wp_automatic_updater::WpAutomaticUpdater::new(wp_content_dir);
        if vcs.is_vcs_checkout(ctx, wp_content_dir) {
            return Ok(false);
        }
        let mut remaining = Vec::new();
        for update in language_updates {
            let autoupdate = match &update {
                Value::Object { properties, .. } => properties
                    .get(&key("autoupdate"))
                    .is_some_and(Value::to_bool),
                Value::Array(a) => a.get(&key("autoupdate")).is_some_and(Value::to_bool),
                _ => false,
            };
            let allowed = apply_filters(
                ctx,
                "async_update_translation",
                Value::Bool(autoupdate),
                std::slice::from_ref(&update),
            )
            .to_bool();
            if allowed {
                remaining.push(update);
            }
        }
        if remaining.is_empty() {
            return Ok(false);
        }
        Err(ModelError::Unsupported(
            "remote Language_Pack_Upgrader::async_upgrade download is disabled offline",
        ))
    }

    /// `Language_Pack_Upgrader::bulk_upgrade()` (local up-to-date path).
    pub fn bulk_upgrade<C: UpgradeDbContext>(
        &mut self,
        ctx: &mut C,
        language_updates: Option<Vec<Value>>,
    ) -> Result<Value, ModelError> {
        self.base.generic_strings();
        self.upgrade_strings();
        let updates = match language_updates {
            Some(v) if !v.is_empty() => v,
            _ => wp_get_translation_updates(ctx)?,
        };
        if updates.is_empty() {
            return Ok(Value::Bool(true));
        }
        Err(ModelError::Unsupported(
            "remote Language_Pack_Upgrader::bulk_upgrade download is disabled offline",
        ))
    }

    /// `Language_Pack_Upgrader::upgrade()`.
    pub fn upgrade<C: UpgradeDbContext>(
        &mut self,
        ctx: &mut C,
        update: Option<Value>,
    ) -> Result<Value, ModelError> {
        let updates = update.map(|u| vec![u]);
        let results = self.bulk_upgrade(ctx, updates)?;
        match results {
            Value::Array(a) => Ok(a.get(&Key::Int(0)).cloned().unwrap_or(Value::Null)),
            other => Ok(other),
        }
    }
}

/// `Language_Pack_Upgrader_Skin::bulk_footer()` — applies `update_translations_complete_actions`.
pub fn language_pack_skin_complete_actions<C: UpgradeDbContext>(
    ctx: &mut C,
    update_actions: PhpArray,
) -> Value {
    apply_filters(
        ctx,
        "update_translations_complete_actions",
        Value::Array(update_actions),
        &[],
    )
}

/// `Plugin_Upgrader_Skin::after()` — applies `update_plugin_complete_actions`.
pub fn plugin_skin_complete_actions<C: UpgradeDbContext>(
    ctx: &mut C,
    update_actions: PhpArray,
    plugin: &str,
) -> Value {
    apply_filters(
        ctx,
        "update_plugin_complete_actions",
        Value::Array(update_actions),
        &[str_val(plugin)],
    )
}

/// `Theme_Upgrader_Skin::after()` — applies `update_theme_complete_actions`.
pub fn theme_skin_complete_actions<C: UpgradeDbContext>(
    ctx: &mut C,
    update_actions: PhpArray,
    theme: &str,
) -> Value {
    apply_filters(
        ctx,
        "update_theme_complete_actions",
        Value::Array(update_actions),
        &[str_val(theme)],
    )
}
