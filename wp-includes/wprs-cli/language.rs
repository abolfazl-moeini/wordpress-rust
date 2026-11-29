//! `wp language` (`Core_Language_Command`, `Plugin_Language_Command`,
//! `Theme_Language_Command`) and `wp site switch-language`
//! (`Site_Switch_Language_Command`, WP-CLI 2.11.0).

use super::{Assoc, Cli, Command, Halt};
use std::path::Path;
use wprs_php::Value;

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "language core",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "language core activate",
        alias: None,
        synopsis: "<language>",
        params: &[],
        run: Some(core_activate),
    },
    Command {
        path: "language core install",
        alias: None,
        synopsis: "<language>... [--activate]",
        params: &[],
        run: None,
    },
    Command {
        path: "language core is-installed",
        alias: None,
        synopsis: "<language>",
        params: &[],
        run: Some(core_is_installed),
    },
    Command {
        path: "language core list",
        alias: None,
        synopsis: "[--field=<field>] [--<field>=<value>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "language core uninstall",
        alias: None,
        synopsis: "<language>...",
        params: &[],
        run: None,
    },
    Command {
        path: "language core update",
        alias: None,
        synopsis: "[--dry-run]",
        params: &[],
        run: None,
    },
    Command {
        path: "language plugin",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "language plugin install",
        alias: None,
        synopsis: "[<plugin>] [--all] <language>... [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "language plugin is-installed",
        alias: None,
        synopsis: "<plugin> <language>...",
        params: &[],
        run: Some(plugin_is_installed),
    },
    Command {
        path: "language plugin list",
        alias: None,
        synopsis: "[<plugin>...] [--all] [--field=<field>] [--<field>=<value>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "language plugin uninstall",
        alias: None,
        synopsis: "[<plugin>] [--all] <language>... [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "language plugin update",
        alias: None,
        synopsis: "[<plugin>...] [--all] [--dry-run]",
        params: &[],
        run: None,
    },
    Command {
        path: "language theme",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "language theme install",
        alias: None,
        synopsis: "[<theme>] [--all] <language>... [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "language theme is-installed",
        alias: None,
        synopsis: "<theme> <language>...",
        params: &[],
        run: Some(theme_is_installed),
    },
    Command {
        path: "language theme list",
        alias: None,
        synopsis: "[<theme>...] [--all] [--field=<field>] [--<field>=<value>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "language theme uninstall",
        alias: None,
        synopsis: "[<theme>] [--all] <language>... [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "language theme update",
        alias: None,
        synopsis: "[<theme>...] [--all] [--dry-run]",
        params: &[],
        run: None,
    },
];

/// `CommandWithTranslation::get_installed_languages( $slug )` backed by
/// `wp_get_installed_translations( $type )`.
fn installed_languages(root: &Path, obj_type: &str, slug: &str) -> Vec<String> {
    let mut langs = Vec::new();
    let dir = match obj_type {
        "core" => root.join("wp-content/languages"),
        "plugins" => root.join("wp-content/languages/plugins"),
        "themes" => root.join("wp-content/languages/themes"),
        _ => return vec!["en_US".to_string()],
    };
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let stem = if let Some(s) = name.strip_suffix(".po") {
                s
            } else {
                continue;
            };
            let (domain, locale) = if obj_type == "core" {
                match stem.split_once('-') {
                    Some(("admin", loc))
                    | Some(("admin-network", loc))
                    | Some(("continents-cities", loc)) => ("default", loc),
                    None => ("default", stem),
                    _ => continue,
                }
            } else {
                match stem.rsplit_once('-') {
                    Some((dom, loc)) => (dom, loc),
                    None => continue,
                }
            };
            if domain == slug
                && !locale.is_empty()
                && !langs.iter().any(|existing| existing == locale)
            {
                langs.push(locale.to_string());
            }
        }
    }
    langs.push("en_US".to_string());
    langs
}

/// `get_locale()` for single-site CLI.
fn get_locale(cli: &mut Cli) -> Result<String, Halt> {
    let val = wprs_options::get(&mut cli.ctx, "WPLANG", None)
        .map_err(|e| super::error(&format!("wprs: {e}")))?;
    match val {
        Value::String(bytes) if !bytes.is_empty() => {
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
        _ => Ok("en_US".to_string()),
    }
}

/// Shared body of `Core_Language_Command::activate_language` and
/// `Site_Switch_Language_Command::__invoke`.
pub(super) fn activate_language(cli: &mut Cli, language_code: &str) -> Result<(), Halt> {
    let available = installed_languages(&cli.root, "core", "default");
    if !available.iter().any(|l| l == language_code) {
        return Err(cli.error("Language not installed."));
    }
    let target = if language_code == "en_US" {
        ""
    } else {
        language_code
    };
    if get_locale(cli)? == target {
        cli.warning(&format!("Language '{target}' already active."));
        return Ok(());
    }
    wprs_options::update(
        &mut cli.ctx,
        "WPLANG",
        Value::String(target.as_bytes().to_vec()),
        &Value::Null,
    )
    .map_err(|e| super::error(&format!("wprs: {e}")))?;
    cli.success("Language activated.");
    Ok(())
}

/// Core_Language_Command::activate.
fn core_activate(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    cli.warning("This command is deprecated. use wp site switch-language instead");
    activate_language(cli, &args[0])
}

/// Site_Switch_Language_Command::__invoke.
pub(super) fn site_switch_language(
    cli: &mut Cli,
    args: &[String],
    _assoc: &Assoc,
) -> Result<(), Halt> {
    activate_language(cli, &args[0])
}

/// Core_Language_Command::is_installed.
fn core_is_installed(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let available = installed_languages(&cli.root, "core", "default");
    if available.iter().any(|l| l == &args[0]) {
        Ok(())
    } else {
        Err(Halt(1))
    }
}

/// Plugin_Language_Command::is_installed.
fn plugin_is_installed(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let slug = &args[0];
    let available = installed_languages(&cli.root, "plugins", slug);
    for lang in &args[1..] {
        if !available.iter().any(|l| l == lang) {
            return Err(Halt(1));
        }
    }
    Ok(())
}

/// Theme_Language_Command::is_installed.
fn theme_is_installed(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let slug = &args[0];
    let available = installed_languages(&cli.root, "themes", slug);
    for lang in &args[1..] {
        if !available.iter().any(|l| l == lang) {
            return Err(Halt(1));
        }
    }
    Ok(())
}
