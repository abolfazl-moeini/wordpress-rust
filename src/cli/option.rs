//! `wp option` (wp-cli/entity-command Option_Command, WP-CLI 2.11.0).

use super::{Arg, Assoc, Cli, Command, Halt, Param, unsupported};
use wprs_options::OptionsWriteContext;
use wprs_php::Value;

const AUTOLOAD: &[&str] = &["on", "off", "yes", "no"];

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "option add",
        alias: None,
        synopsis: "<key> [<value>] [--format=<format>] [--autoload=<autoload>]",
        params: &[
            Param {
                name: "format",
                desc: "The serialization format for the value.",
                options: &["plaintext", "json"],
                default: Some("plaintext"),
            },
            Param {
                name: "autoload",
                desc: "Should this option be automatically loaded.",
                options: AUTOLOAD,
                default: None,
            },
        ],
        run: Some(add),
    },
    Command {
        path: "option delete",
        alias: None,
        synopsis: "<key>...",
        params: &[],
        run: Some(delete),
    },
    Command {
        path: "option get",
        alias: None,
        synopsis: "<key> [--format=<format>]",
        params: &[Param {
            name: "format",
            desc: "Get value in a particular format.",
            options: &["var_export", "json", "yaml"],
            default: Some("var_export"),
        }],
        run: Some(get),
    },
    Command {
        path: "option get-autoload",
        alias: None,
        synopsis: "<key>",
        params: &[],
        run: Some(get_autoload),
    },
    Command {
        path: "option list",
        alias: None,
        synopsis: "[--search=<pattern>] [--exclude=<pattern>] [--autoload=<value>] [--transients] [--unserialize] [--field=<field>] [--fields=<fields>] [--format=<format>] [--orderby=<fields>] [--order=<order>]",
        params: &[],
        run: None,
    },
    Command {
        path: "option patch",
        alias: None,
        synopsis: "<action> <key> <key-path>... [<value>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "option pluck",
        alias: None,
        synopsis: "<key> <key-path>... [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "option set-autoload",
        alias: None,
        synopsis: "<key> <autoload>",
        params: &[Param {
            name: "autoload",
            desc: "Should this option be automatically loaded.",
            options: AUTOLOAD,
            default: None,
        }],
        run: Some(set_autoload),
    },
    Command {
        path: "option update",
        alias: Some("set"),
        synopsis: "<key> [<value>] [--autoload=<autoload>] [--format=<format>]",
        params: &[
            Param {
                name: "autoload",
                desc: "Requires WP 4.2. Should this option be automatically loaded.",
                options: AUTOLOAD,
                default: None,
            },
            Param {
                name: "format",
                desc: "The serialization format for the value.",
                options: &["plaintext", "json"],
                default: Some("plaintext"),
            },
        ],
        run: Some(update),
    },
];

fn option_error(error: wprs_options::OptionError) -> Halt {
    match error {
        wprs_options::OptionError::Unsupported(part) => unsupported(part),
        other => super::error(&format!("wprs: {other}")),
    }
}

fn get(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let key = &args[0];
    let value = wprs_options::get(&mut cli.ctx, key, None).map_err(option_error)?;
    if value == Value::Bool(false) {
        return Err(cli.error(&format!("Could not get '{key}' option. Does it exist?")));
    }
    super::print_value(&value, assoc)
}

fn add(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let key = &args[0];
    let raw = super::arg_or_stdin(args, 1);
    let value = super::read_value(cli, raw, assoc)?;
    let autoload = match assoc.str("autoload") {
        Some("no" | "off") => "no",
        _ => "yes",
    };
    let autoload = Value::String(autoload.as_bytes().to_vec());
    if wprs_options::add(&mut cli.ctx, key, value, &autoload).map_err(option_error)? {
        cli.success(&format!("Added '{key}' option."));
        Ok(())
    } else {
        Err(cli.error(&format!(
            "Could not add option '{key}'. Does it already exist?"
        )))
    }
}

fn sanitize(cli: &mut Cli, key: &str, value: Value) -> Result<Value, Halt> {
    wprs_formatting::sanitize_option(&mut cli.ctx, key, value).map_err(|e| match e {
        wprs_formatting::SanitizeError::Unsupported(part) => unsupported(part),
        wprs_formatting::SanitizeError::Context(error) => option_error(error),
    })
}

fn update(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let key = args[0].as_str();
    let raw = super::arg_or_stdin(args, 1);
    let value = super::read_value(cli, raw, assoc)?;
    let autoload = match assoc.get("autoload") {
        Some(Arg::Str(a)) if AUTOLOAD.contains(&a.as_str()) => Some(a.clone()),
        _ => None,
    };
    let mut value = sanitize(cli, key, value)?;
    // "Sanitization WordPress normally performs when getting an option".
    if matches!(key, "siteurl" | "home" | "category_base" | "tag_base") {
        let Value::String(text) = &value else {
            return Err(unsupported("untrailingslashit() of a non-string value"));
        };
        let end = text
            .iter()
            .rposition(|b| !matches!(b, b'/' | b'\\'))
            .map_or(0, |i| i + 1);
        value = Value::String(text[..end].to_vec());
    }
    let current = wprs_options::get(&mut cli.ctx, key, None).map_err(option_error)?;
    let old = sanitize(cli, key, current)?;
    if value == old && autoload.is_none() {
        cli.success(&format!("Value passed for '{key}' option is unchanged."));
        return Ok(());
    }
    // Core's update_option_{$option} callbacks that write more than the
    // option (default-filters.php, update.php).
    if value != old && key == "home" {
        return Err(unsupported(
            "wp_update_https_migration_required() for a changed home",
        ));
    }
    if key == "WPLANG" {
        return Err(unsupported("wp_clean_update_cache() for WPLANG"));
    }
    let autoload = autoload.map_or(Value::Null, |a| Value::String(a.into_bytes()));
    if wprs_options::update(&mut cli.ctx, key, value, &autoload).map_err(option_error)? {
        cli.success(&format!("Updated '{key}' option."));
        Ok(())
    } else {
        Err(cli.error(&format!("Could not update option '{key}'.")))
    }
}

fn get_autoload(cli: &mut Cli, args: &[String], _: &Assoc) -> Result<(), Halt> {
    let key = &args[0];
    match cli
        .ctx
        .option_autoload(key.as_bytes())
        .map_err(option_error)?
    {
        Some(autoload) => {
            cli.log(&autoload);
            Ok(())
        }
        None => Err(cli.error(&format!("Could not get '{key}' option. Does it exist?"))),
    }
}

fn set_autoload(cli: &mut Cli, args: &[String], _: &Assoc) -> Result<(), Halt> {
    let (key, autoload) = (&args[0], &args[1]);
    let Some(previous) = cli
        .ctx
        .option_autoload(key.as_bytes())
        .map_err(option_error)?
    else {
        return Err(cli.error(&format!("Could not get '{key}' option. Does it exist?")));
    };
    if previous == autoload.as_bytes() {
        cli.success(&format!(
            "Autoload value passed for '{key}' option is unchanged."
        ));
        return Ok(());
    }
    // $wpdb->update(); the cache refresh only touches this process's cache.
    cli.ctx
        .set_autoload_rows(&[key.as_bytes().to_vec()], autoload.as_bytes())
        .map_err(option_error)?;
    cli.success(&format!("Updated autoload value for '{key}' option."));
    Ok(())
}

fn delete(cli: &mut Cli, args: &[String], _: &Assoc) -> Result<(), Halt> {
    if args.iter().any(|key| key == "site_logo") {
        return Err(unsupported(
            "_delete_custom_logo_on_remove_site_logo() for site_logo",
        ));
    }
    for key in args {
        if wprs_options::delete(&mut cli.ctx, key).map_err(option_error)? {
            cli.success(&format!("Deleted '{key}' option."));
        } else {
            cli.warning(&format!("Could not delete '{key}' option. Does it exist?"));
        }
    }
    Ok(())
}
