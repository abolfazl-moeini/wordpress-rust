//! `wp core` (wp-cli/core-command Core_Command, WP-CLI 2.11.0). Unported
//! leaves (`run: None`) fail explicitly; their synopses keep `wp core` usage
//! exact. Downloads, installs, updates and checksums stay unported: wprs
//! never contacts wordpress.org.

use super::format::{Formatter, arg_string, truthy};
use super::{Assoc, Cli, Command, Globals, Halt, Param};
use std::path::Path;
use wprs_php::Value;
use wprs_query::QueryContext;

const CHECK_UPDATE_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["table", "csv", "count", "json", "yaml"],
    default: Some("table"),
};

const CORE_INSTALL_PARAMS: &[Param] = &[
    Param {
        name: "url",
        desc: "The address of the new site.",
        options: &[],
        default: None,
    },
    Param {
        name: "title",
        desc: "The title of the new site.",
        options: &[],
        default: None,
    },
    Param {
        name: "admin_user",
        desc: "The name of the admin user.",
        options: &[],
        default: None,
    },
    Param {
        name: "admin_email",
        desc: "The email address for the admin user.",
        options: &[],
        default: None,
    },
];

/// The pinned wp-includes/version.php values Core_Command::get_wp_details
/// reads (`$wp_local_package` is not set there).
const WP_VERSION: &str = "7.1.4";
const TINYMCE_VERSION: &str = "49110-20250317";

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "core check-update",
        alias: None,
        synopsis: "[--minor] [--major] [--force-check] [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[CHECK_UPDATE_FORMAT],
        run: Some(check_update),
    },
    Command {
        path: "core download",
        alias: None,
        synopsis: "[<download-url>] [--path=<path>] [--locale=<locale>] [--version=<version>] [--skip-content] [--force] [--insecure] [--extract]",
        params: &[],
        run: Some(download_unreachable),
    },
    Command {
        path: "core install",
        alias: None,
        synopsis: "--url=<url> --title=<site-title> --admin_user=<username> [--admin_password=<password>] --admin_email=<email> [--locale=<locale>] [--skip-email]",
        params: CORE_INSTALL_PARAMS,
        run: Some(install),
    },
    Command {
        path: "core is-installed",
        alias: None,
        synopsis: "[--network]",
        params: &[],
        run: Some(is_installed),
    },
    Command {
        path: "core multisite-convert",
        alias: None,
        synopsis: "[--title=<network-title>] [--base=<url-path>] [--subdomains] [--skip-config]",
        params: &[],
        run: None,
    },
    Command {
        path: "core multisite-install",
        alias: None,
        synopsis: "[--url=<url>] [--base=<url-path>] [--subdomains] --title=<site-title> --admin_user=<username> [--admin_password=<password>] --admin_email=<email> [--skip-email] [--skip-config]",
        params: &[],
        run: None,
    },
    Command {
        path: "core update",
        alias: None,
        synopsis: "[<zip>] [--minor] [--version=<version>] [--force] [--locale=<locale>] [--insecure]",
        params: &[],
        run: Some(update),
    },
    Command {
        path: "core update-db",
        alias: None,
        synopsis: "[--network] [--dry-run]",
        params: &[],
        run: Some(update_db),
    },
    Command {
        path: "core verify-checksums",
        alias: None,
        synopsis: "[--include-root] [--version=<version>] [--locale=<locale>] [--insecure]",
        params: &[],
        run: None,
    },
    Command {
        path: "core version",
        alias: None,
        synopsis: "[--extra]",
        params: &[],
        run: Some(version),
    },
];

fn flag(assoc: &Assoc, name: &str) -> bool {
    assoc.get(name).is_some_and(|a| truthy(&arg_string(a)))
}

/// Core_Command::install. The site already booted (`is_blog_installed()` is
/// true), so WP-CLI prints the already-installed notice and exits 0.
fn install(cli: &mut Cli, _args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    cli.log(b"WordPress is already installed.");
    Ok(())
}

/// Core_Command::is_installed. The site booted, so is_blog_installed() is
/// true; wprs is single-site, so `--network` halts 1.
fn is_installed(_cli: &mut Cli, _args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    if flag(assoc, "network") {
        return Err(Halt(1));
    }
    Ok(())
}

/// Core_Command::version, with templates/versions.mustache for `--extra`.
fn version(cli: &mut Cli, _args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    if !flag(assoc, "extra") {
        cli.line(WP_VERSION.as_bytes());
        return Ok(());
    }
    // preg_match( '/(\d)(\d+)-/', $tinymce_version ).
    let digits = TINYMCE_VERSION.split('-').next().unwrap_or("");
    let mce = if digits.len() >= 2 && digits.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}.{} ({TINYMCE_VERSION})", &digits[..1], &digits[1..])
    } else {
        TINYMCE_VERSION.to_string()
    };
    super::format::out(
        format!(
            "WordPress version: {WP_VERSION}\nDatabase revision: {}\nTinyMCE version:   {mce}\nPackage language:  en_US\n",
            wprs_db::DB_VERSION
        )
        .as_bytes(),
    );
    Ok(())
}

/// Core_Command::update_db.
fn update_db(cli: &mut Cli, _args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    if flag(assoc, "network") {
        return Err(cli.error("This is not a multisite installation."));
    }
    let dry_run = flag(assoc, "dry-run");
    if dry_run {
        cli.log(b"Performing a dry run, with no database modification.");
    }
    // __get_option( 'db_version' ) reads directly from wp_options.
    let options_table = cli
        .ctx
        .database
        .table("options")
        .map_err(|_| super::unsupported("the options table name"))?;
    let rows = cli
        .ctx
        .query_rows(&format!(
            "SELECT option_value FROM {options_table} WHERE option_name = 'db_version' LIMIT 1"
        ))
        .map_err(|e| super::error(&format!("wprs: could not read db_version: {e}")))?;
    let current = rows
        .first()
        .and_then(|r| r.iter().find(|(k, _)| k == "option_value"))
        .and_then(|(_, v)| v.as_deref())
        .map(|b| Value::String(b.to_vec()).to_int())
        .unwrap_or(0);
    let target: i64 = wprs_db::DB_VERSION.parse().unwrap_or(0);
    if current != target {
        if dry_run {
            cli.success(&format!(
                "WordPress database will be upgraded from db version {current} to {target}."
            ));
            Ok(())
        } else {
            Err(super::unsupported(
                "running wp_upgrade() for an older db_version",
            ))
        }
    } else {
        cli.success(&format!(
            "WordPress database already at latest db version {target}."
        ));
        Ok(())
    }
}

fn download_unreachable(_: &mut Cli, _: &[String], _: &Assoc) -> Result<(), Halt> {
    unreachable!("wp core download runs before_wp_load")
}

/// Dispatch `@when before_wp_load` `wp core download`.
pub(super) fn try_run_before_wp_load(
    path: &str,
    globals: &Globals,
    args: &[String],
    assoc: &Assoc,
) -> Option<Result<(), Halt>> {
    if path == "core download" {
        return Some(download(globals, args, assoc));
    }
    None
}

/// Core_Command::download (offline validation & existing-files checks).
fn download(globals: &Globals, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let download_dir = match assoc.get("path").map(arg_string).filter(|s| !s.is_empty()) {
        Some(p) => std::path::PathBuf::from(p),
        None => globals
            .path
            .clone()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| std::path::PathBuf::from(".")),
    };
    let wordpress_present = [
        "wp-load.php",
        "wp-mail.php",
        "wp-cron.php",
        "wp-links-opml.php",
    ]
    .iter()
    .any(|f| download_dir.join(f).is_file());
    if wordpress_present && !flag(assoc, "force") {
        return Err(super::error(
            "WordPress files seem to already be present here.",
        ));
    }
    let locale = assoc
        .get("locale")
        .map(arg_string)
        .unwrap_or_else(|| "en_US".to_string());
    let skip_content = flag(assoc, "skip-content");
    let extract = assoc
        .get("extract")
        .map(|a| truthy(&arg_string(a)))
        .unwrap_or(true);
    if skip_content && !extract {
        return Err(super::error(
            "Cannot use both --skip-content and --no-extract at the same time.",
        ));
    }
    let from_url = args.first().is_some_and(|s| !s.is_empty());
    if from_url {
        if assoc.get("version").is_some() {
            return Err(super::error(
                "Version option is not available for URL downloads.",
            ));
        }
        if skip_content || locale != "en_US" {
            return Err(super::error(
                "Skip content and locale options are not available for URL downloads.",
            ));
        }
    }
    Err(super::unsupported(
        "downloading WordPress core from the network",
    ))
}

/// Offline `wp_version_check( [], $force_check )`.
fn wp_version_check_offline(cli: &mut Cli, force_check: bool) -> Result<(), Halt> {
    crate::admin::wp_version_check(&mut cli.ctx, force_check)
        .map_err(|e| super::error(&format!("wprs: {e}")))
}

/// Core_Command::check_update.
fn check_update(cli: &mut Cli, _args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let format = assoc
        .get("format")
        .map(arg_string)
        .unwrap_or_else(|| "table".to_string());
    wp_version_check_offline(cli, flag(assoc, "force-check"))?;
    if format != "table" {
        Formatter::new(assoc, &["version", "update_type", "package_url"])
            .display_items(cli, Vec::new())
    } else {
        cli.success("WordPress is at the latest version.");
        Ok(())
    }
}

/// Core_Command::update.
fn update(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    if let Some(pkg) = args.first().filter(|s| !s.is_empty()) {
        if !Path::new(pkg).is_file() && !pkg.starts_with("http://") && !pkg.starts_with("https://")
        {
            cli.log(b"Starting update...");
            // Core_Upgrader::upgrade() acquires and releases `core_updater.lock`
            // via WP_Upgrader::create_lock() / release_lock().
            let now = wprs_auth::cookie::AuthContext::now(&cli.ctx);
            let locked = wprs_options::add(
                &mut cli.ctx,
                "core_updater.lock",
                Value::Int(now),
                &Value::Bool(false),
            )
            .map_err(|e| super::error(&format!("wprs: {e}")))?;
            if !locked {
                return Err(cli.error("Another update is currently in progress."));
            }
            cli.log(format!("Downloading update from {pkg}...").as_bytes());
            let _ = wprs_options::delete(&mut cli.ctx, "core_updater.lock")
                .map_err(|e| super::error(&format!("wprs: {e}")))?;
            return Err(cli.error(&format!(
                "Failed to get url '{pkg}': Only HTTP(S) requests are handled.."
            )));
        }
        return Err(super::unsupported("installing a core update package"));
    }
    let version = assoc
        .get("version")
        .map(arg_string)
        .filter(|s| !s.is_empty());
    match version.as_deref() {
        None => {
            wp_version_check_offline(cli, false)?;
            if flag(assoc, "minor") {
                cli.success("WordPress is at the latest minor release.");
            } else {
                cli.success("WordPress is up to date.");
            }
            Ok(())
        }
        Some(ver) => {
            let ver = if ver == "trunk" { "nightly" } else { ver };
            let needs_update = ver == "nightly"
                || flag(assoc, "force")
                || wprs_php::functions_php::php_version_compare(
                    WP_VERSION.as_bytes(),
                    ver.as_bytes(),
                ) == std::cmp::Ordering::Less;
            if needs_update && (ver != WP_VERSION || flag(assoc, "force")) {
                Err(super::unsupported(
                    "downloading a WordPress core update from wordpress.org",
                ))
            } else {
                cli.success("WordPress is up to date.");
                Ok(())
            }
        }
    }
}
