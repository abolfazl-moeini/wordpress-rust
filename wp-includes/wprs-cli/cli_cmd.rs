//! `wp cli` (wp-cli/wp-cli `CLI_Command`, `CLI_Alias_Command`, `CLI_Cache_Command`,
//! WP-CLI 2.11.0).
//!
//! Ported: `version`, `param-dump`, `has-command`, `completions`,
//! `alias list`, `alias get`, `alias is-group`, and parent usage for
//! `cli`, `cli alias`, and `cli cache`.

use super::cli_catalog::{CATALOG, CatalogEntry};
use super::format::{arg_string, json_encode, out, truthy};
use super::{Assoc, Cli, Command, Halt, Kind, Param, parse_synopsis, print_value, var_export};
use wprs_php::{Key, PhpArray, Value};

const WP_CLI_VERSION: &str = "2.11.0";

const PARAM_DUMP_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["var_export", "json"],
    default: Some("json"),
};

const ALIAS_LIST_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["yaml", "json", "var_export"],
    default: Some("yaml"),
};

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "cli alias",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "cli alias add",
        alias: None,
        synopsis: "<key> [--set-user=<user>] [--set-url=<url>] [--set-path=<path>] [--set-ssh=<ssh>] [--set-http=<http>] [--grouping=<grouping>] [--config=<config>]",
        params: &[],
        run: None,
    },
    Command {
        path: "cli alias delete",
        alias: None,
        synopsis: "<key> [--config=<config>]",
        params: &[],
        run: None,
    },
    Command {
        path: "cli alias get",
        alias: None,
        synopsis: "<key>",
        params: &[],
        run: Some(alias_get),
    },
    Command {
        path: "cli alias is-group",
        alias: None,
        synopsis: "<key>",
        params: &[],
        run: Some(alias_is_group),
    },
    Command {
        path: "cli alias list",
        alias: None,
        synopsis: "[--format=<format>]",
        params: &[ALIAS_LIST_FORMAT],
        run: Some(alias_list),
    },
    Command {
        path: "cli alias update",
        alias: None,
        synopsis: "<key> [--set-user=<user>] [--set-url=<url>] [--set-path=<path>] [--set-ssh=<ssh>] [--set-http=<http>] [--grouping=<grouping>] [--config=<config>]",
        params: &[],
        run: None,
    },
    Command {
        path: "cli cache",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "cli cache clear",
        alias: None,
        synopsis: "",
        params: &[],
        run: None,
    },
    Command {
        path: "cli cache prune",
        alias: None,
        synopsis: "",
        params: &[],
        run: None,
    },
    Command {
        path: "cli check-update",
        alias: None,
        synopsis: "[--patch] [--minor] [--major] [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "cli cmd-dump",
        alias: None,
        synopsis: "",
        params: &[],
        run: None,
    },
    Command {
        path: "cli completions",
        alias: None,
        synopsis: "--line=<line> --point=<point>",
        params: &[
            Param {
                name: "line",
                desc: "The current command line to be executed.",
                options: &[],
                default: None,
            },
            Param {
                name: "point",
                desc: "The index to the current cursor position relative to the beginning of the command.",
                options: &[],
                default: None,
            },
        ],
        run: Some(completions),
    },
    Command {
        path: "cli has-command",
        alias: None,
        synopsis: "<command_name>...",
        params: &[],
        run: Some(has_command),
    },
    Command {
        path: "cli info",
        alias: None,
        synopsis: "[--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "cli param-dump",
        alias: None,
        synopsis: "[--with-values] [--format=<format>]",
        params: &[PARAM_DUMP_FORMAT],
        run: Some(param_dump),
    },
    Command {
        path: "cli update",
        alias: None,
        synopsis: "[--patch] [--minor] [--major] [--stable] [--nightly] [--yes] [--insecure]",
        params: &[],
        run: None,
    },
    Command {
        path: "cli version",
        alias: None,
        synopsis: "",
        params: &[],
        run: Some(version),
    },
];

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn flag(assoc: &Assoc, name: &str) -> bool {
    assoc.get(name).is_some_and(|a| truthy(&arg_string(a)))
}

/// CLI_Command::version.
fn version(cli: &mut Cli, _args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    cli.line(format!("WP-CLI {WP_CLI_VERSION}").as_bytes());
    Ok(())
}

/// WP-CLI 2.11.0 `php/config-spec.php` merged with `Configurator::__construct` defaults.
fn config_spec() -> PhpArray {
    #[allow(clippy::type_complexity)]
    struct SpecDef {
        name: &'static str,
        runtime: Value,
        file: Value,
        default: Value,
        multiple: bool,
        desc: Option<&'static str>,
        deprecated: Option<&'static str>,
        hidden: bool,
    }
    let defs = [
        SpecDef {
            name: "path",
            runtime: text("=<path>"),
            file: text("<path>"),
            default: Value::Null,
            multiple: false,
            desc: Some("Path to the WordPress files."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "url",
            runtime: text("=<url>"),
            file: text("<url>"),
            default: Value::Null,
            multiple: false,
            desc: Some(
                "Pretend request came from given URL. In multisite, this argument is how the target site is specified.",
            ),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "ssh",
            runtime: text("=[<scheme>:][<user>@]<host|container>[:<port>][<path>]"),
            file: text("[<scheme>:][<user>@]<host|container>[:<port>][<path>]"),
            default: Value::Null,
            multiple: false,
            desc: Some(
                "Perform operation against a remote server over SSH (or a container using scheme of \"docker\", \"docker-compose\", \"docker-compose-run\", \"vagrant\").",
            ),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "http",
            runtime: text("=<http>"),
            file: text("<http>"),
            default: Value::Null,
            multiple: false,
            desc: Some("Perform operation against a remote WordPress installation over HTTP."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "blog",
            runtime: text("=<url>"),
            file: Value::Bool(false),
            default: Value::Null,
            multiple: false,
            desc: None,
            deprecated: Some("Use --url instead."),
            hidden: false,
        },
        SpecDef {
            name: "user",
            runtime: text("=<id|login|email>"),
            file: text("<id|login|email>"),
            default: Value::Null,
            multiple: false,
            desc: Some("Set the WordPress user."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "skip-plugins",
            runtime: text("[=<plugins>]"),
            file: text("<list>"),
            default: text(""),
            multiple: false,
            desc: Some(
                "Skip loading all plugins, or a comma-separated list of plugins. Note: mu-plugins are still loaded.",
            ),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "skip-themes",
            runtime: text("[=<themes>]"),
            file: text("<list>"),
            default: text(""),
            multiple: false,
            desc: Some("Skip loading all themes, or a comma-separated list of themes."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "skip-packages",
            runtime: text(""),
            file: text("<bool>"),
            default: Value::Bool(false),
            multiple: false,
            desc: Some("Skip loading all installed packages."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "require",
            runtime: text("=<path>"),
            file: text("<path>"),
            default: Value::Array(PhpArray::new()),
            multiple: true,
            desc: Some("Load PHP file before running the command (may be used more than once)."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "exec",
            runtime: text("=<php-code>"),
            file: text("<php-code>"),
            default: Value::Array(PhpArray::new()),
            multiple: true,
            desc: Some("Execute PHP code before running the command (may be used more than once)."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "context",
            runtime: text("=<context>"),
            file: text("<context>"),
            default: text("cli"),
            multiple: false,
            desc: Some("Load WordPress in a given context."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "disabled_commands",
            runtime: Value::Bool(false),
            file: text("<list>"),
            default: Value::Array(PhpArray::new()),
            multiple: false,
            desc: Some("(Sub)commands to disable."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "color",
            runtime: Value::Bool(true),
            file: text("<bool>"),
            default: text("auto"),
            multiple: false,
            desc: Some("Whether to colorize the output."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "debug",
            runtime: text("[=<group>]"),
            file: text("<group>"),
            default: Value::Bool(false),
            multiple: false,
            desc: Some(
                "Show all PHP errors and add verbosity to WP-CLI output. Built-in groups include: bootstrap, commandfactory, and help.",
            ),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "prompt",
            runtime: text("[=<assoc>]"),
            file: Value::Bool(false),
            default: Value::Bool(false),
            multiple: false,
            desc: Some(
                "Prompt the user to enter values for all command arguments, or a subset specified as comma-separated values.",
            ),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "quiet",
            runtime: text(""),
            file: text("<bool>"),
            default: Value::Bool(false),
            multiple: false,
            desc: Some("Suppress informational messages."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "apache_modules",
            runtime: Value::Bool(false),
            file: text("<list>"),
            default: Value::Array(PhpArray::new()),
            multiple: true,
            desc: Some("List of Apache Modules that are to be reported as loaded."),
            deprecated: None,
            hidden: false,
        },
        SpecDef {
            name: "allow-root",
            runtime: text(""),
            file: Value::Bool(false),
            default: Value::Null,
            multiple: false,
            desc: None,
            deprecated: None,
            hidden: true,
        },
    ];
    let mut spec = PhpArray::new();
    for def in defs {
        let mut entry = PhpArray::new();
        entry.insert(key("runtime"), def.runtime);
        entry.insert(key("file"), def.file);
        entry.insert(key("synopsis"), text(""));
        entry.insert(key("default"), def.default);
        entry.insert(key("multiple"), Value::Bool(def.multiple));
        if let Some(desc) = def.desc {
            entry.insert(key("desc"), text(desc));
        }
        if let Some(deprecated) = def.deprecated {
            entry.insert(key("deprecated"), text(deprecated));
        }
        if def.hidden {
            entry.insert(key("hidden"), Value::Bool(true));
        }
        spec.insert(key(def.name), Value::Array(entry));
    }
    spec
}

/// CLI_Command::param_dump.
fn param_dump(cli: &mut Cli, _args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let mut spec = config_spec();
    if flag(assoc, "with-values") {
        let mut updated = PhpArray::new();
        for (k, v) in spec.iter() {
            let mut entry = match v {
                Value::Array(a) => a.clone(),
                _ => continue,
            };
            let name = match k {
                Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                Key::Int(i) => i.to_string(),
            };
            let current = match name.as_str() {
                "path" => text(&cli.root.to_string_lossy()),
                "quiet" => Value::Bool(cli.quiet),
                _ => entry.get(&key("default")).cloned().unwrap_or(Value::Null),
            };
            entry.insert(key("current"), current);
            updated.insert(k.clone(), Value::Array(entry));
        }
        spec = updated;
    }
    let value = Value::Array(spec);
    let format = assoc.get("format").map(arg_string).unwrap_or_default();
    if format == "var_export" {
        let mut bytes = Vec::new();
        var_export(&value, 1, &mut bytes)?;
        out(&bytes);
    } else {
        let bytes = json_encode(&value)?;
        out(&bytes);
    }
    Ok(())
}

/// Runner::find_command_to_run over the static WP-CLI 2.11.0 catalog.
/// Returns `Some((Option<entry>, remaining_args))` where `None` entry is the
/// root `wp` command itself.
fn find_command_in_catalog<'a>(
    args: &[&'a str],
) -> Option<(Option<&'static CatalogEntry>, Vec<&'a str>)> {
    let mut current: Option<&'static CatalogEntry> = None;
    let mut idx = 0usize;
    while idx < args.len() {
        let can_have_subcommands = current.is_none_or(|c| c.composite);
        if !can_have_subcommands {
            break;
        }
        let token = args[idx];
        let parent_prefix = current.map(|c| c.path);
        let found = CATALOG.iter().find(|entry| {
            let child_name = match parent_prefix {
                None => (!entry.path.contains(' ')).then_some(entry.path),
                Some(prefix) => entry
                    .path
                    .strip_prefix(prefix)
                    .and_then(|rest| rest.strip_prefix(' '))
                    .filter(|rest| !rest.contains(' ')),
            };
            child_name.is_some_and(|n| n == token || entry.alias == Some(token))
        })?;
        current = Some(found);
        idx += 1;
    }
    Some((current, args[idx..].to_vec()))
}

/// CLI_Command::has_command.
fn has_command(_cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let joined = args.join(" ");
    let parts: Vec<&str> = joined.split(' ').collect();
    if find_command_in_catalog(&parts).is_some() {
        Ok(())
    } else {
        Err(Halt(1))
    }
}

/// PHP `substr( $str, 0, (int) $point )`.
fn php_substr_from_zero(s: &str, point_str: &str) -> String {
    let point = Value::String(point_str.as_bytes().to_vec()).to_int();
    let bytes = s.as_bytes();
    let len = bytes.len() as i64;
    let end = if point < 0 {
        (len + point).max(0) as usize
    } else {
        point.min(len) as usize
    };
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// `WP_CLI\Completions::get_global_parameters()`.
fn global_completion_params() -> Vec<(String, bool)> {
    // Returns (flag_name, takes_equals) matching Completions::get_global_parameters()
    // in config-spec.php order.
    let spec = config_spec();
    let mut out = Vec::new();
    for (k, v) in spec.iter() {
        let Key::String(name_bytes) = k else {
            continue;
        };
        let Value::Array(details) = v else {
            continue;
        };
        if details.get(&key("deprecated")).is_some() || details.get(&key("hidden")).is_some() {
            continue;
        }
        let name = String::from_utf8_lossy(name_bytes).into_owned();
        match details.get(&key("runtime")) {
            Some(Value::Bool(false)) | None => continue,
            Some(Value::Bool(true)) => {
                // `color` -> `--color ` and `--no-color `
                out.push((name.clone(), false));
                out.push((format!("no-{name}"), false));
            }
            Some(Value::String(s)) if s.is_empty() => {
                out.push((name, false));
            }
            Some(Value::String(_)) => {
                out.push((name, true));
            }
            _ => {
                out.push((name, false));
            }
        }
    }
    out
}

/// CLI_Command::completions (`WP_CLI\Completions`).
fn completions(cli: &mut Cli, _args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let raw_line = assoc.get("line").map(arg_string).unwrap_or_default();
    let raw_point = assoc.get("point").map(arg_string).unwrap_or_default();
    let line = php_substr_from_zero(&raw_line, &raw_point);

    let mut words: Vec<String> = line.split(' ').map(str::to_string).collect();
    if !words.is_empty() {
        words.remove(0); // First word is always `wp`.
    }
    let cur_word = words.last().cloned().unwrap_or_default();
    if !cur_word.is_empty() && !cur_word.starts_with('-') {
        words.pop();
    }

    let mut is_alias = false;
    let mut is_help = false;
    if let Some(first) = words.first() {
        if first.starts_with('@') {
            words.remove(0);
            if !words.is_empty() {
                is_alias = true;
            }
        } else if first == "help" {
            words.remove(0);
            is_help = true;
        }
    }

    // Completions::get_command($words).
    let mut positional: Vec<String> = Vec::new();
    let mut assoc_seen: Vec<String> = Vec::new();
    let last_idx = words.len().saturating_sub(1);
    for (i, arg) in words.iter().enumerate() {
        if let Some(rest) = arg.strip_prefix("--")
            && !rest.is_empty()
        {
            if let Some((name, _)) = rest.split_once('=') {
                if !name.is_empty() {
                    assoc_seen.push(name.to_string());
                }
            } else if i != last_idx {
                assoc_seen.push(rest.to_string());
            }
            continue;
        }
        positional.push(arg.clone());
    }

    let pos_refs: Vec<&str> = positional.iter().map(String::as_str).collect();
    let found = match find_command_in_catalog(&pos_refs) {
        Some(res) => Some(res),
        None => {
            if positional.last().is_some_and(|w| w == &cur_word) {
                positional.pop();
                let pos_refs2: Vec<&str> = positional.iter().map(String::as_str).collect();
                find_command_in_catalog(&pos_refs2)
            } else {
                None
            }
        }
    };
    let Some((cmd_opt, _rem)) = found else {
        return Ok(());
    };

    let mut opts: Vec<String> = Vec::new();
    let mut add = |opt: String| {
        if cur_word.is_empty() || opt.starts_with(&cur_word) {
            opts.push(opt);
        }
    };

    let synopsis = cmd_opt.map_or("", |c| c.synopsis);
    let specs = parse_synopsis(synopsis);
    for spec in &specs {
        if matches!(spec.kind, Kind::Positional) && spec.name == "file" {
            add("<file> ".to_string());
            for opt in opts {
                cli.line(opt.as_bytes());
            }
            return Ok(());
        }
    }

    let can_have_subcommands = cmd_opt.is_none_or(|c| c.composite);
    if can_have_subcommands {
        if cmd_opt.is_none() && !is_alias && !is_help {
            for (k, _) in runtime_aliases().iter() {
                if let Key::String(s) = k {
                    add(format!("{} ", String::from_utf8_lossy(s)));
                }
            }
        }
        let parent_prefix = cmd_opt.map(|c| c.path);
        let mut sub_names: Vec<&str> = CATALOG
            .iter()
            .filter_map(|entry| match parent_prefix {
                None => (!entry.path.contains(' ')).then_some(entry.path),
                Some(prefix) => entry
                    .path
                    .strip_prefix(prefix)
                    .and_then(|rest| rest.strip_prefix(' '))
                    .filter(|rest| !rest.contains(' ')),
            })
            .collect();
        sub_names.sort_unstable();
        for name in sub_names {
            add(format!("{name} "));
        }
    } else {
        for spec in &specs {
            if !matches!(spec.kind, Kind::Flag | Kind::Assoc) {
                continue;
            }
            if assoc_seen.iter().any(|s| s == &spec.name) {
                continue;
            }
            let mut opt = format!("--{}", spec.name);
            if matches!(spec.kind, Kind::Flag) {
                opt.push(' ');
            } else if !spec.value_optional {
                opt.push('=');
            }
            add(opt);
        }
        for (param, takes_eq) in global_completion_params() {
            if assoc_seen.iter().any(|s| s == &param) {
                continue;
            }
            let mut opt = format!("--{param}");
            opt.push(if takes_eq { '=' } else { ' ' });
            add(opt);
        }
    }

    for opt in opts {
        cli.line(opt.as_bytes());
    }
    Ok(())
}

/// Aliases loaded from `WP_CLI_RUNTIME_ALIAS` (no global/project wp-cli.yml in wprs).
fn runtime_aliases() -> PhpArray {
    let Ok(raw) = std::env::var("WP_CLI_RUNTIME_ALIAS") else {
        return PhpArray::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return PhpArray::new();
    };
    match Value::from_json(json) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

/// CLI_Alias_Command::list_.
fn alias_list(_cli: &mut Cli, _args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let aliases = runtime_aliases();
    let mut assoc = assoc.clone();
    if assoc.get("format").is_none() {
        assoc.set("format", super::Arg::Str("yaml".into()));
    }
    print_value(&Value::Array(aliases), &assoc)
}

/// CLI_Alias_Command::get.
fn alias_get(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let alias = &args[0];
    let aliases = runtime_aliases();
    let Some(Value::Array(entry)) = aliases.get(&key(alias)) else {
        return Err(cli.error(&format!("No alias found with key '{alias}'.")));
    };
    if entry.is_empty() {
        return Err(cli.error(&format!("No alias found with key '{alias}'.")));
    }
    for (k, v) in entry.iter() {
        let k_str = match k {
            Key::Int(i) => i.to_string(),
            Key::String(s) => String::from_utf8_lossy(s).into_owned(),
        };
        let v_bytes = super::format::scalar_string(v)?;
        let v_str = String::from_utf8_lossy(&v_bytes);
        cli.log(format!("{k_str}: {v_str}").as_bytes());
    }
    Ok(())
}

/// CLI_Alias_Command::is_group.
fn alias_is_group(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let alias = &args[0];
    let aliases = runtime_aliases();
    let Some(Value::Array(entry)) = aliases.get(&key(alias)) else {
        return Err(cli.error(&format!("No alias found with key '{alias}'.")));
    };
    let Some((first_key, first_val)) = entry.iter().next() else {
        return Err(cli.error(&format!("No alias found with key '{alias}'.")));
    };
    let is_numeric_key = match first_key {
        Key::Int(_) => true,
        Key::String(s) => Value::String(s.clone()).numeric_value().is_some(),
    };
    let starts_with_at = match first_val {
        Value::String(s) => s.starts_with(b"@"),
        _ => false,
    };
    if is_numeric_key && starts_with_at {
        Ok(())
    } else {
        Err(Halt(1))
    }
}
