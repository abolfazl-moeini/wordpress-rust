//! `wp core` (wp-cli/core-command Core_Command, WP-CLI 2.11.0). Unported
//! leaves (`run: None`) fail explicitly; their synopses keep `wp core` usage
//! exact. Downloads, installs, updates and checksums stay unported: wprs
//! never contacts wordpress.org.

use super::format::{arg_string, truthy};
use super::{Assoc, Cli, Command, Halt, Param};
use wprs_php::Value;
use wprs_query::QueryContext;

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
        params: &[],
        run: None,
    },
    Command {
        path: "core download",
        alias: None,
        synopsis: "[<download-url>] [--path=<path>] [--locale=<locale>] [--version=<version>] [--skip-content] [--force] [--insecure] [--extract]",
        params: &[],
        run: None,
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
        run: None,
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
