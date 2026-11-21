//! `wp post` (wp-cli/entity-command Post_Command, WP-CLI 2.11.0).

use super::format::{Formatter, arg_string, truthy};
use super::{Assoc, Cli, Command, Halt, Param, unsupported};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "post create",
        alias: None,
        synopsis: "[--post_author=<post_author>] [--post_date=<post_date>] [--post_date_gmt=<post_date_gmt>] [--post_content=<post_content>] [--post_content_filtered=<post_content_filtered>] [--post_title=<post_title>] [--post_excerpt=<post_excerpt>] [--post_status=<post_status>] [--post_type=<post_type>] [--comment_status=<comment_status>] [--ping_status=<ping_status>] [--post_password=<post_password>] [--post_name=<post_name>] [--from-post=<post_id>] [--to_ping=<to_ping>] [--pinged=<pinged>] [--post_modified=<post_modified>] [--post_modified_gmt=<post_modified_gmt>] [--post_parent=<post_parent>] [--menu_order=<menu_order>] [--post_mime_type=<post_mime_type>] [--guid=<guid>] [--post_category=<post_category>] [--tags_input=<tags_input>] [--tax_input=<tax_input>] [--meta_input=<meta_input>] [<file>] [--<field>=<value>] [--edit] [--porcelain]",
        params: &[],
        run: None,
    },
    Command {
        path: "post delete",
        alias: None,
        synopsis: "<id>... [--force] [--defer-term-counting]",
        params: &[],
        run: None,
    },
    Command {
        path: "post edit",
        alias: None,
        synopsis: "<id>",
        params: &[],
        run: None,
    },
    Command {
        path: "post exists",
        alias: None,
        synopsis: "<id>",
        params: &[],
        run: Some(exists),
    },
    Command {
        path: "post generate",
        alias: None,
        synopsis: "[--count=<number>] [--post_type=<type>] [--post_status=<status>] [--post_title=<post_title>] [--post_author=<login>] [--post_date=<yyyy-mm-dd-hh-ii-ss>] [--post_date_gmt=<yyyy-mm-dd-hh-ii-ss>] [--post_content] [--max_depth=<number>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "post get",
        alias: None,
        synopsis: "<id> [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[Param {
            name: "format",
            desc: "Render output in a particular format.",
            options: &["table", "csv", "json", "yaml"],
            default: Some("table"),
        }],
        run: Some(get),
    },
    Command {
        path: "post list",
        alias: None,
        synopsis: "[--<field>=<value>] [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "post meta",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "post term",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "post update",
        alias: None,
        synopsis: UPDATE_SYNOPSIS,
        params: &[],
        run: None,
    },
    Command {
        path: "post url-to-id",
        alias: None,
        synopsis: "<url>",
        params: &[],
        run: None,
    },
];

const UPDATE_SYNOPSIS: &str = "<id>... [--post_author=<post_author>] [--post_date=<post_date>] [--post_date_gmt=<post_date_gmt>] [--post_content=<post_content>] [--post_content_filtered=<post_content_filtered>] [--post_title=<post_title>] [--post_excerpt=<post_excerpt>] [--post_status=<post_status>] [--post_type=<post_type>] [--comment_status=<comment_status>] [--ping_status=<ping_status>] [--post_password=<post_password>] [--post_name=<post_name>] [--to_ping=<to_ping>] [--pinged=<pinged>] [--post_modified=<post_modified>] [--post_modified_gmt=<post_modified_gmt>] [--post_parent=<post_parent>] [--menu_order=<menu_order>] [--post_mime_type=<post_mime_type>] [--guid=<guid>] [--post_category=<post_category>] [--tags_input=<tags_input>] [--tax_input=<tax_input>] [--meta_input=<meta_input>] [<file>] --<field>=<value> [--defer-term-counting]";

/// WP_CLI\Fetchers\Post::get: get_post( $arg ), which takes only an
/// is_numeric() string, as `WP_Post::get_instance( (int) $arg )`.
fn fetch(cli: &mut Cli, arg: &str) -> Result<Option<Row>, Halt> {
    let arg = Value::String(arg.as_bytes().to_vec());
    if arg.numeric_value().is_none() {
        return Ok(None);
    }
    wprs_query::cache::get_post(&mut cli.ctx, arg.to_int())
        .map_err(|e| super::error(&format!("wprs: could not read the post: {e:?}")))
}

/// Fetchers\Base::get_check: `sprintf( $msg, $arg )` with `%d`.
fn fetch_check(cli: &mut Cli, arg: &str) -> Result<Row, Halt> {
    match fetch(cli, arg)? {
        Some(row) => Ok(row),
        None => {
            let id = Value::String(arg.as_bytes().to_vec()).to_int();
            Err(cli.error(&format!("Could not find the post with ID {id}.")))
        }
    }
}

fn exists(cli: &mut Cli, args: &[String], _: &Assoc) -> Result<(), Halt> {
    if fetch(cli, &args[0])?.is_some() {
        cli.success(&format!("Post with ID {} exists.", args[0]));
        Ok(())
    } else {
        Err(Halt(1))
    }
}

/// get_object_vars( WP_Post ) without `filter`: sanitize_post( 'raw' )
/// casts ID, post_parent and menu_order to int.
fn post_vars(row: &Row) -> PhpArray {
    let mut vars = PhpArray::new();
    for (name, value) in row {
        let bytes = value.clone().unwrap_or_default();
        let value = if matches!(name.as_str(), "ID" | "post_parent" | "menu_order") {
            Value::Int(Value::String(bytes).to_int())
        } else {
            Value::String(bytes)
        };
        vars.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    }
    vars
}

fn get(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let row = fetch_check(cli, &args[0])?;
    let mut item = post_vars(&row);
    let url = wprs_feeds::permalinks::get_permalink(&mut cli.ctx, &row)
        .map_err(|e| unsupported(format_args!("get_permalink here ({e})")))?;
    item.insert(Key::from_bytes(b"url".to_vec()), Value::String(url));
    let mut assoc = assoc.clone();
    // `empty( $assoc_args['fields'] )`: every key of the post, in order.
    if assoc
        .get("fields")
        .is_some_and(|fields| !truthy(&arg_string(fields)))
    {
        assoc.remove("fields");
    }
    let keys: Vec<String> = item
        .iter()
        .map(|(key, _)| match key {
            Key::Int(n) => n.to_string(),
            Key::String(s) => String::from_utf8_lossy(s).into_owned(),
        })
        .collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    Formatter::new(&assoc, &keys)
        .prefix("post")
        .display_item(cli, item)
}
