//! `wp db` (wp-cli/db-command DB_Command, WP-CLI 2.11.0).
//!
//! Ported: `prefix`, `tables` and `columns`, which read the site's tables
//! through `$wpdb`. The subcommands that shell out to the `mysql` and
//! `mysqldump` binaries, `search` and `size` stay listed for exact usage
//! and fail explicitly.

use super::format::{Formatter, arg_string};
use super::{Arg, Assoc, Cli, Command, Halt, Param, unsupported};
use wprs_php::{Key, PhpArray, Value};

const MYSQL_ARGS: &str = "[--dbuser=<value>] [--dbpass=<value>] [--<field>=<value>] [--defaults]";

pub(super) static COMMANDS: &[Command] = &[
    unported("db check", MYSQL_ARGS),
    unported(
        "db clean",
        "[--dbuser=<value>] [--dbpass=<value>] [--yes] [--defaults]",
    ),
    Command {
        path: "db cli",
        alias: Some("connect"),
        synopsis: "[--database=<database>] [--default-character-set=<character-set>] [--dbuser=<value>] [--dbpass=<value>] [--<field>=<value>] [--defaults]",
        params: &[],
        run: None,
    },
    Command {
        path: "db columns",
        alias: None,
        synopsis: "<table> [--format]",
        params: &[],
        run: Some(columns),
    },
    unported(
        "db create",
        "[--dbuser=<value>] [--dbpass=<value>] [--defaults]",
    ),
    unported(
        "db drop",
        "[--dbuser=<value>] [--dbpass=<value>] [--yes] [--defaults]",
    ),
    Command {
        path: "db export",
        alias: Some("dump"),
        synopsis: "[<file>] [--dbuser=<value>] [--dbpass=<value>] [--<field>=<value>] [--tables=<tables>] [--exclude_tables=<tables>] [--include-tablespaces] [--porcelain] [--defaults]",
        params: &[],
        run: None,
    },
    unported(
        "db import",
        "[<file>] [--dbuser=<value>] [--dbpass=<value>] [--<field>=<value>] [--skip-optimization] [--defaults]",
    ),
    unported("db optimize", MYSQL_ARGS),
    Command {
        path: "db prefix",
        alias: None,
        synopsis: "",
        params: &[],
        run: Some(prefix),
    },
    unported(
        "db query",
        "[<sql>] [--dbuser=<value>] [--dbpass=<value>] [--<field>=<value>] [--defaults]",
    ),
    unported("db repair", MYSQL_ARGS),
    unported(
        "db reset",
        "[--dbuser=<value>] [--dbpass=<value>] [--yes] [--defaults]",
    ),
    unported(
        "db search",
        "<search> [<tables>...] [--network] [--all-tables-with-prefix] [--all-tables] [--before_context=<num>] [--after_context=<num>] [--regex] [--regex-flags=<regex-flags>] [--regex-delimiter=<regex-delimiter>] [--table_column_once] [--one_line] [--matches_only] [--stats] [--table_column_color=<color_code>] [--id_color=<color_code>] [--match_color=<color_code>] [--fields=<fields>] [--format=<format>]",
    ),
    unported(
        "db size",
        "[--size_format=<format>] [--tables] [--human-readable] [--format=<format>] [--scope=<scope>] [--network] [--decimals=<decimals>] [--all-tables-with-prefix] [--all-tables] [--order=<order>] [--orderby=<orderby>]",
    ),
    Command {
        path: "db tables",
        alias: None,
        synopsis: "[<table>...] [--scope=<scope>] [--network] [--all-tables-with-prefix] [--all-tables] [--format=<format>]",
        params: &[Param {
            name: "format",
            desc: "Render output in a particular format.",
            options: &["list", "csv"],
            default: Some("list"),
        }],
        run: Some(tables),
    },
];

const fn unported(path: &'static str, synopsis: &'static str) -> Command {
    Command {
        path,
        alias: None,
        synopsis,
        params: &[],
        run: None,
    }
}

/// DB_Command::prefix: `WP_CLI::log( $wpdb->prefix )`.
fn prefix(cli: &mut Cli, _args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let prefix = cli.ctx.database.prefix().to_string();
    cli.log(prefix.as_bytes());
    Ok(())
}

/// DB_Command::tables.
fn tables(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let mut assoc = assoc.clone();
    let format = assoc.remove("format").map(|a| arg_string(&a));
    let tables = super::search_replace::table_names(cli, args, &assoc)?;
    if format.as_deref() == Some("csv") {
        cli.line(tables.join(",").as_bytes());
    } else {
        for table in tables {
            cli.line(table.as_bytes());
        }
    }
    Ok(())
}

/// DB_Command::columns.
fn columns(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let table = &args[0];
    if table.contains('*') || table.contains('?') {
        // wp_get_table_names() accepts the pattern, then the unescaped
        // `SHOW COLUMNS FROM` fails in $wpdb.
        return Err(unsupported("wp db columns with a wildcard table name"));
    }
    let mut all_tables = Assoc::default();
    all_tables.set("all-tables", Arg::Bool(true));
    super::search_replace::table_names(cli, std::slice::from_ref(table), &all_tables)?;
    let database = cli.ctx.database.clone();
    let rows = database
        .query_rows(
            &mut cli.ctx.connection,
            &format!("SHOW COLUMNS FROM {table}"),
        )
        .map_err(|e| super::error(&format!("wprs: the columns query failed: {e}")))?;
    let items: Vec<PhpArray> = rows
        .into_iter()
        .map(|row| {
            let mut item = PhpArray::new();
            for (name, value) in row {
                item.insert(
                    Key::from_bytes(name.into_bytes()),
                    value.map_or(Value::Null, Value::String),
                );
            }
            item
        })
        .collect();
    // `new Formatter( [ 'format' => $format ], $fields )`: only --format
    // reaches it. A bare `--format` is true, which `switch` matches against
    // 'count' first; an absent one is null, which isset() skips.
    let mut format_args = Assoc::default();
    match assoc.get("format") {
        None => {}
        Some(Arg::Bool(true)) => format_args.set("format", Arg::Str("count".into())),
        Some(arg) => format_args.set("format", arg.clone()),
    }
    let mut formatter = Formatter::new(
        &format_args,
        &["Field", "Type", "Null", "Key", "Default", "Extra"],
    );
    formatter.display_items(cli, items)
}
