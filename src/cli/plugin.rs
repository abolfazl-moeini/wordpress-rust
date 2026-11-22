//! `wp plugin` (wp-cli/extension-command Plugin_Command, WP-CLI 2.11.0).
//!
//! wprs runs no PHP plugins and compiles none in (SPEC §2.3, §7.4), so
//! get_plugins() is empty and WP_CLI\Fetchers\Plugin finds nothing: every
//! command that names a plugin takes WP-CLI's not-found path, and `--all`
//! selects no plugins. Leaves that list must-use plugins, print the plugin
//! directory or reach WordPress.org (`run: None`, or the refusals below)
//! fail explicitly.

use super::format::{arg_string, truthy};
use super::{Assoc, Cli, Command, Halt, Param};

const FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["table", "csv", "json", "yaml"],
    default: Some("table"),
};

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "plugin activate",
        alias: None,
        synopsis: "[<plugin>...] [--all] [--exclude=<name>] [--network]",
        params: &[],
        run: Some(activate),
    },
    Command {
        path: "plugin auto-updates",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "plugin deactivate",
        alias: None,
        synopsis: "[<plugin>...] [--uninstall] [--all] [--exclude=<name>] [--network]",
        params: &[],
        run: Some(deactivate),
    },
    Command {
        path: "plugin delete",
        alias: None,
        synopsis: "[<plugin>...] [--all] [--exclude=<name>]",
        params: &[],
        run: Some(delete),
    },
    Command {
        path: "plugin get",
        alias: None,
        synopsis: "<plugin> [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[FORMAT],
        run: Some(get),
    },
    Command {
        path: "plugin install",
        alias: None,
        synopsis: "<plugin|zip|url>... [--version=<version>] [--force] [--activate] [--activate-network] [--insecure]",
        params: &[],
        run: None,
    },
    Command {
        path: "plugin is-active",
        alias: None,
        synopsis: "<plugin> [--network]",
        params: &[],
        run: Some(is_installed),
    },
    Command {
        path: "plugin is-installed",
        alias: None,
        synopsis: "<plugin>",
        params: &[],
        run: Some(is_installed),
    },
    Command {
        path: "plugin list",
        alias: None,
        synopsis: "[--<field>=<value>] [--field=<field>] [--fields=<fields>] [--format=<format>] [--status=<status>] [--skip-update-check] [--recently-active]",
        params: &[],
        run: None,
    },
    Command {
        path: "plugin path",
        alias: None,
        synopsis: "[<plugin>] [--dir]",
        params: &[],
        run: Some(path),
    },
    Command {
        path: "plugin search",
        alias: None,
        synopsis: "<search> [--page=<page>] [--per-page=<per-page>] [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "plugin status",
        alias: None,
        synopsis: "[<plugin>]",
        params: &[],
        run: Some(status),
    },
    Command {
        path: "plugin toggle",
        alias: None,
        synopsis: "<plugin>... [--network]",
        params: &[],
        run: Some(toggle),
    },
    Command {
        path: "plugin uninstall",
        alias: None,
        synopsis: "[<plugin>...] [--deactivate] [--skip-delete] [--all] [--exclude=<name>]",
        params: &[],
        run: Some(uninstall),
    },
    Command {
        path: "plugin update",
        alias: None,
        synopsis: "[<plugin>...] [--all] [--exclude=<name>] [--minor] [--patch] [--format=<format>] [--version=<version>] [--dry-run] [--insecure]",
        params: &[],
        run: None,
    },
    Command {
        path: "plugin verify-checksums",
        alias: None,
        synopsis: "[<plugin>...] [--all] [--strict] [--version=<version>] [--format=<format>] [--insecure] [--exclude=<name>]",
        params: &[],
        run: None,
    },
];

fn flag(assoc: &Assoc, name: &str) -> bool {
    assoc.get(name).is_some_and(|a| truthy(&arg_string(a)))
}

/// CommandWithUpgrade::check_optional_args_and_all(): `--all` selects
/// every installed plugin (none; `--exclude` filters nothing), and an
/// empty selection is an error without `--all`, a success with it.
/// Returns the plugin names to act on, or None when the command is done.
fn optional_args_and_all(
    cli: &mut Cli,
    args: &[String],
    assoc: &Assoc,
    past_tense: &str,
) -> Result<Option<Vec<String>>, Halt> {
    let args: Vec<String> = if flag(assoc, "all") {
        Vec::new()
    } else {
        args.to_vec()
    };
    if args.is_empty() {
        if !flag(assoc, "all") {
            return Err(cli.error("Please specify one or more plugins, or use --all."));
        }
        cli.success(&format!("No plugins {past_tense}."));
        return Ok(None);
    }
    Ok(Some(args))
}

/// wp_update_plugins() offline (the CommandWithUpgrade `upgrade_refresh`
/// that `status` runs first): no plugin is installed, so `checked` is empty
/// and a due check only stamps last_checked, as when the request fails.
fn update_check(cli: &mut Cli) -> Result<(), Halt> {
    crate::admin::require_unhooked(&mut cli.ctx, "plugins_update_check_locales")
        .map_err(super::theme::admin_error)?;
    crate::admin::themes::offline_update_check(&mut cli.ctx, "update_plugins", 12 * 3600, &[])
        .map_err(super::theme::admin_error)
}

/// WP_CLI\Fetchers\Base::get_many(): warns for every name it cannot find.
/// No plugin is installed, so it finds none.
fn get_many(cli: &mut Cli, args: &[String]) {
    for name in args {
        cli.warning(&format!("The '{name}' plugin could not be found."));
    }
}

/// WP_CLI\Utils\report_batch_operation_results() with no successes: every
/// name failed.
fn report_none(cli: &mut Cli, past_tense: &str) -> Halt {
    cli.error(&format!("No plugins {past_tense}."))
}

/// WP_CLI\Fetchers\Base::get_check() for a plugin that is not installed.
fn not_found(cli: &mut Cli, name: &str) -> Halt {
    cli.error(&format!("The '{name}' plugin could not be found."))
}

/// Plugin_Command::activate.
fn activate(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let verb = if flag(assoc, "network") {
        "network activated"
    } else {
        "activated"
    };
    let Some(args) = optional_args_and_all(cli, args, assoc, "activated")? else {
        return Ok(());
    };
    get_many(cli, &args);
    Err(report_none(cli, verb))
}

/// Plugin_Command::deactivate.
fn deactivate(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let verb = if flag(assoc, "network") {
        "network deactivated"
    } else {
        "deactivated"
    };
    let Some(args) = optional_args_and_all(cli, args, assoc, "deactivated")? else {
        return Ok(());
    };
    get_many(cli, &args);
    Err(report_none(cli, verb))
}

/// Plugin_Command::toggle.
fn toggle(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    get_many(cli, args);
    Err(report_none(cli, "toggled"))
}

/// Plugin_Command::uninstall.
fn uninstall(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let Some(args) = optional_args_and_all(cli, args, assoc, "uninstalled")? else {
        return Ok(());
    };
    get_many(cli, &args);
    Err(report_none(cli, "uninstalled"))
}

/// Plugin_Command::delete: names it cannot find count as already deleted.
fn delete(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let Some(args) = optional_args_and_all(cli, args, assoc, "deleted")? else {
        return Ok(());
    };
    get_many(cli, &args);
    let noun = if args.len() > 1 { "Plugins" } else { "Plugin" };
    cli.success(&format!("{noun} already deleted."));
    Ok(())
}

/// Plugin_Command::get.
fn get(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    Err(not_found(cli, &args[0]))
}

/// Plugin_Command::is_installed and is_active: the fetcher finds no
/// plugin, so both halt with 1.
fn is_installed(_cli: &mut Cli, _args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    Err(Halt(1))
}

/// Plugin_Command::path. Without a plugin it prints WP_PLUGIN_DIR, which
/// wprs does not have.
fn path(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    match args.first() {
        Some(name) => Err(not_found(cli, name)),
        None => Err(super::unsupported("`wp plugin path` without a plugin")),
    }
}

/// Plugin_Command::status. Without a plugin it lists the installed and
/// must-use plugins; wprs has no must-use plugin list.
fn status(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    match args.first() {
        Some(name) => {
            update_check(cli)?;
            Err(not_found(cli, name))
        }
        None => Err(super::unsupported("`wp plugin status` without a plugin")),
    }
}
