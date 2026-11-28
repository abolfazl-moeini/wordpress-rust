//! `wp core` (wp-cli/core-command Core_Command, WP-CLI 2.11.0). Unported
//! leaves (`run: None`) fail explicitly; their synopses keep `wp core` usage
//! exact. Downloads, installs, updates and checksums stay unported: wprs
//! never contacts wordpress.org.

use super::format::{arg_string, truthy};
use super::{Assoc, Cli, Command, Halt};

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
        params: &[],
        run: None,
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
        run: None,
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
