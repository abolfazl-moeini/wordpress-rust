//! `wp theme` (wp-cli/extension-command Theme_Command, WP-CLI 2.11.0) and
//! `wp theme mod` (Theme_Mod_Command). Unported leaves (`run: None`) fail
//! explicitly; their synopses keep `wp theme` usage exact.

use super::format::{Formatter, arg_string, truthy};
use super::menu::theme_error;
use super::{Assoc, Cli, Command, Halt, Param};
use wprs_php::{Key, PhpArray, Value};

const FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["table", "json", "csv", "yaml"],
    default: Some("table"),
};

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "theme activate",
        alias: None,
        synopsis: "<theme>",
        params: &[],
        run: None,
    },
    Command {
        path: "theme auto-updates",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "theme delete",
        alias: None,
        synopsis: "[<theme>...] [--all] [--force]",
        params: &[],
        run: None,
    },
    Command {
        path: "theme disable",
        alias: None,
        synopsis: "<theme> [--network]",
        params: &[],
        run: None,
    },
    Command {
        path: "theme enable",
        alias: None,
        synopsis: "<theme> [--network] [--activate]",
        params: &[],
        run: None,
    },
    Command {
        path: "theme get",
        alias: None,
        synopsis: "<theme> [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "theme install",
        alias: None,
        synopsis: "<theme|zip|url>... [--version=<version>] [--force] [--activate] [--insecure]",
        params: &[],
        run: None,
    },
    Command {
        path: "theme is-active",
        alias: None,
        synopsis: "<theme>",
        params: &[],
        run: None,
    },
    Command {
        path: "theme is-installed",
        alias: None,
        synopsis: "<theme>",
        params: &[],
        run: None,
    },
    Command {
        path: "theme list",
        alias: None,
        synopsis: "[--<field>=<value>] [--field=<field>] [--fields=<fields>] [--format=<format>] [--status=<status>] [--skip-update-check]",
        params: &[],
        run: None,
    },
    Command {
        path: "theme mod",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "theme mod get",
        alias: None,
        synopsis: "[<mod>...] [--field=<field>] [--all] [--format=<format>]",
        params: &[FORMAT],
        run: Some(mod_get),
    },
    Command {
        path: "theme mod list",
        alias: None,
        synopsis: "[--field=<field>] [--format=<format>]",
        params: &[FORMAT],
        run: Some(mod_list),
    },
    Command {
        path: "theme mod remove",
        alias: None,
        synopsis: "[<mod>...] [--all]",
        params: &[],
        run: Some(mod_remove),
    },
    Command {
        path: "theme mod set",
        alias: None,
        synopsis: "<mod> <value>",
        params: &[],
        run: Some(mod_set),
    },
    Command {
        path: "theme path",
        alias: None,
        synopsis: "[<theme>] [--dir]",
        params: &[],
        run: None,
    },
    Command {
        path: "theme search",
        alias: None,
        synopsis: "<search> [--page=<page>] [--per-page=<per-page>] [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "theme status",
        alias: None,
        synopsis: "[<theme>]",
        params: &[],
        run: None,
    },
    Command {
        path: "theme update",
        alias: None,
        synopsis: "[<theme>...] [--all] [--exclude=<theme-names>] [--minor] [--patch] [--format=<format>] [--version=<version>] [--dry-run] [--insecure]",
        params: &[],
        run: None,
    },
];

/// Utils\get_flag_value( $assoc_args, $flag ): PHP truthiness of the value.
fn flag(assoc: &Assoc, name: &str) -> bool {
    assoc.get(name).is_some_and(|a| truthy(&arg_string(a)))
}

fn row(key: Value, value: Value) -> PhpArray {
    let mut row = PhpArray::new();
    row.insert(Key::from_bytes(b"key".to_vec()), key);
    row.insert(Key::from_bytes(b"value".to_vec()), value);
    row
}

fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::String(s) => Value::String(s.clone()),
    }
}

/// Theme_Mod_Command::get.
fn mod_get(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let all = flag(assoc, "all");
    if !all && args.is_empty() {
        return Err(cli.error("You must specify at least one mod or use --all."));
    }
    let args: &[String] = if all { &[] } else { args };
    let mods = wprs_theme::classic::mods::get_theme_mods(&mut cli.ctx).map_err(theme_error)?;
    let mut list = Vec::new();
    for (k, v) in mods.iter() {
        // in_array( $k, $args, true ): an integer key never matches.
        if !args.is_empty()
            && !matches!(k, Key::String(s) if args.iter().any(|a| a.as_bytes() == s.as_slice()))
        {
            continue;
        }
        if let Value::Array(inner) = v {
            list.push(row(key_value(k), Value::String(b"=>".to_vec())));
            for (inner_key, inner_value) in inner.iter() {
                let mut name = b"    ".to_vec();
                name.extend_from_slice(
                    match inner_key {
                        Key::Int(i) => i.to_string().into_bytes(),
                        Key::String(s) => s.clone(),
                    }
                    .as_slice(),
                );
                list.push(row(Value::String(name), inner_value.clone()));
            }
        } else {
            list.push(row(key_value(k), v.clone()));
        }
    }
    // For unset mods (isset: missing or null), show a blank value.
    for name in args {
        let key = Key::from_bytes(name.as_bytes().to_vec());
        if matches!(mods.get(&key), None | Some(Value::Null)) {
            list.push(row(
                Value::String(name.as_bytes().to_vec()),
                Value::String(Vec::new()),
            ));
        }
    }
    Formatter::new(assoc, &["key", "value"])
        .prefix("thememods")
        .display_items(cli, list)
}

/// Theme_Mod_Command::list_.
fn mod_list(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let mut assoc = assoc.clone();
    assoc.set("all", super::Arg::Str("1".into()));
    mod_get(cli, args, &assoc)
}

/// Theme_Mod_Command::remove.
fn mod_remove(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    if !flag(assoc, "all") && args.is_empty() {
        return Err(cli.error("You must specify at least one mod or use --all."));
    }
    if flag(assoc, "all") {
        wprs_theme::classic::mods::remove_theme_mods(&mut cli.ctx).map_err(theme_error)?;
        cli.success("Theme mods removed.");
        return Ok(());
    }
    for name in args {
        wprs_theme::classic::mods::remove_theme_mod(&mut cli.ctx, name).map_err(theme_error)?;
    }
    let count = args.len();
    if count == 1 {
        cli.success("1 mod removed.");
    } else {
        cli.success(&format!("{count} mods removed."));
    }
    Ok(())
}

/// Theme_Mod_Command::set.
fn mod_set(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let (name, value) = (&args[0], &args[1]);
    let bytes = Value::String(value.as_bytes().to_vec());
    wprs_theme::classic::mods::set_theme_mod(&mut cli.ctx, name, bytes.clone())
        .map_err(theme_error)?;
    let now = wprs_theme::classic::mods::get_theme_mod(&mut cli.ctx, name, Value::Bool(false))
        .map_err(theme_error)?;
    if now == bytes {
        cli.success(&format!("Theme mod {name} set to {value}."));
    } else {
        cli.success(&format!("Could not update theme mod {name}."));
    }
    Ok(())
}
