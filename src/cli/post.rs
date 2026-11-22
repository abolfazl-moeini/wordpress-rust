//! `wp post` (wp-cli/entity-command Post_Command, WP-CLI 2.11.0).

use super::Arg;
use super::format::{Formatter, arg_string, out, truthy};
use super::{Assoc, Cli, Command, Halt, Param, unsupported};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "post create",
        alias: None,
        synopsis: "[--post_author=<post_author>] [--post_date=<post_date>] [--post_date_gmt=<post_date_gmt>] [--post_content=<post_content>] [--post_content_filtered=<post_content_filtered>] [--post_title=<post_title>] [--post_excerpt=<post_excerpt>] [--post_status=<post_status>] [--post_type=<post_type>] [--comment_status=<comment_status>] [--ping_status=<ping_status>] [--post_password=<post_password>] [--post_name=<post_name>] [--from-post=<post_id>] [--to_ping=<to_ping>] [--pinged=<pinged>] [--post_modified=<post_modified>] [--post_modified_gmt=<post_modified_gmt>] [--post_parent=<post_parent>] [--menu_order=<menu_order>] [--post_mime_type=<post_mime_type>] [--guid=<guid>] [--post_category=<post_category>] [--tags_input=<tags_input>] [--tax_input=<tax_input>] [--meta_input=<meta_input>] [<file>] [--<field>=<value>] [--edit] [--porcelain]",
        params: &[],
        run: Some(create),
    },
    Command {
        path: "post delete",
        alias: None,
        synopsis: "<id>... [--force] [--defer-term-counting]",
        params: &[],
        run: Some(delete),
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
        params: &[Param {
            name: "format",
            desc: "Render output in a particular format.",
            options: &["table", "csv", "ids", "json", "count", "yaml"],
            default: Some("table"),
        }],
        run: Some(list),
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
        run: Some(update),
    },
    Command {
        path: "post url-to-id",
        alias: None,
        synopsis: "<url>",
        params: &[],
        run: Some(url_to_id),
    },
];

const UPDATE_SYNOPSIS: &str = "<id>... [--post_author=<post_author>] [--post_date=<post_date>] [--post_date_gmt=<post_date_gmt>] [--post_content=<post_content>] [--post_content_filtered=<post_content_filtered>] [--post_title=<post_title>] [--post_excerpt=<post_excerpt>] [--post_status=<post_status>] [--post_type=<post_type>] [--comment_status=<comment_status>] [--ping_status=<ping_status>] [--post_password=<post_password>] [--post_name=<post_name>] [--to_ping=<to_ping>] [--pinged=<pinged>] [--post_modified=<post_modified>] [--post_modified_gmt=<post_modified_gmt>] [--post_parent=<post_parent>] [--menu_order=<menu_order>] [--post_mime_type=<post_mime_type>] [--guid=<guid>] [--post_category=<post_category>] [--tags_input=<tags_input>] [--tax_input=<tax_input>] [--meta_input=<meta_input>] [<file>] --<field>=<value> [--defer-term-counting]";

/// WP_CLI\Fetchers\Post::get: get_post( $arg ), which takes only an
/// is_numeric() string, as `WP_Post::get_instance( (int) $arg )`.
pub(super) fn fetch(cli: &mut Cli, arg: &str) -> Result<Option<Row>, Halt> {
    let arg = Value::String(arg.as_bytes().to_vec());
    if arg.numeric_value().is_none() {
        return Ok(None);
    }
    wprs_query::cache::get_post(&mut cli.ctx, arg.to_int())
        .map_err(|e| super::error(&format!("wprs: could not read the post: {e:?}")))
}

/// Fetchers\Base::get_check: `sprintf( $msg, $arg )` with `%d`.
pub(super) fn fetch_check(cli: &mut Cli, arg: &str) -> Result<Row, Halt> {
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

/// A post row's field as text.
pub(super) fn row_text<'a>(row: &'a Row, name: &str) -> &'a [u8] {
    row.iter()
        .find(|(n, _)| n == name)
        .and_then(|(_, v)| v.as_deref())
        .unwrap_or_default()
}

/// A post row's field as `(int)`.
pub(super) fn row_int(row: &Row, name: &str) -> i64 {
    Value::String(row_text(row, name).to_vec()).to_int()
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

/// Post_Command::$obj_fields.
const OBJ_FIELDS: &[&str] = &["ID", "post_title", "post_name", "post_date", "post_status"];

fn query_error(e: wprs_query::QueryError) -> Halt {
    match e {
        wprs_query::QueryError::Unsupported(what) => unsupported(format_args!("{what}")),
        e => super::error(&format!("wprs: the post query failed: {e}")),
    }
}

/// Post_Command::list_: every assoc arg is a WP_Query argument.
fn list(cli: &mut Cli, _: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let mut formatter = Formatter::new(assoc, OBJ_FIELDS).prefix("post");
    // array_merge( [ 'posts_per_page' => -1, 'post_status' => 'any' ], $assoc_args ).
    let mut vars = PhpArray::new();
    vars.insert(Key::from_bytes(b"posts_per_page".to_vec()), Value::Int(-1));
    vars.insert(
        Key::from_bytes(b"post_status".to_vec()),
        Value::String(b"any".to_vec()),
    );
    for (name, arg) in assoc.iter() {
        let value = match arg {
            Arg::Str(s) => Value::String(s.as_bytes().to_vec()),
            Arg::Bool(b) => Value::Bool(*b),
        };
        // process_csv_arguments_to_arrays: keys holding "__" are exploded;
        // post_type is exploded unless it is 'any'.
        let explode = name.contains("__")
            || (name == "post_type" && !matches!(arg, Arg::Str(s) if s == "any"));
        let value = if explode {
            // explode() takes the (string) of a flag: "1" or "".
            let text: &[u8] = match arg {
                Arg::Str(s) => s.as_bytes(),
                Arg::Bool(true) => b"1",
                Arg::Bool(false) => b"",
            };
            let mut list = PhpArray::new();
            for (i, part) in text.split(|b| *b == b',').enumerate() {
                list.insert(Key::Int(i as i64), Value::String(part.to_vec()));
            }
            Value::Array(list)
        } else {
            value
        };
        vars.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    }
    let format = formatter.format().to_string();
    if matches!(format.as_str(), "ids" | "count") {
        vars.insert(
            Key::from_bytes(b"fields".to_vec()),
            Value::String(b"ids".to_vec()),
        );
    }
    let mut query = wprs_query::wp_query::WpQuery::default();
    query.query(&mut cli.ctx, vars).map_err(query_error)?;
    match format.as_str() {
        "ids" => {
            // echo implode( ' ', $query->posts ).
            let ids: Vec<String> = query
                .posts
                .iter()
                .map(|post| wprs_query::wp_query::post_id(post).to_string())
                .collect();
            out(ids.join(" ").as_bytes());
            Ok(())
        }
        "count" => {
            if formatter.has_field() {
                return Err(unsupported("--field with --format=count"));
            }
            let items = vec![PhpArray::new(); query.posts.len()];
            formatter.display_items(cli, items)
        }
        _ => {
            let mut items = Vec::with_capacity(query.posts.len());
            for row in &query.posts {
                let mut item = post_vars(row);
                // sanitize_post( $post, 'raw' ) in get_post().
                item.insert(
                    Key::from_bytes(b"filter".to_vec()),
                    Value::String(b"raw".to_vec()),
                );
                let url = wprs_feeds::permalinks::get_permalink(&mut cli.ctx, row)
                    .map_err(|e| unsupported(format_args!("get_permalink here ({e})")))?;
                item.insert(Key::from_bytes(b"url".to_vec()), Value::String(url));
                items.push(item);
            }
            formatter.display_items(cli, items)
        }
    }
}

/// The wp_insert_post() fields `wp post create`/`update` pass through.
const WRITE_FIELDS: &[&str] = &[
    "post_author",
    "post_date",
    "post_date_gmt",
    "post_content",
    "post_content_filtered",
    "post_title",
    "post_excerpt",
    "post_status",
    "comment_status",
    "ping_status",
    "post_password",
    "post_name",
    "post_parent",
    "menu_order",
];

/// wp_insert_post() fields (and Post_Command options) wprs does not write
/// from the command line yet.
const UNPORTED_FIELDS: &[&str] = &[
    "edit",
    "from-post",
    "to_ping",
    "pinged",
    "post_modified",
    "post_modified_gmt",
    "post_mime_type",
    "guid",
    "post_category",
    "tags_input",
    "tax_input",
    "meta_input",
    "page_template",
    "import_id",
    "context",
    "edit_date",
    "file",
];

/// The $postarr fields of the assoc args; unknown keys are ignored, as
/// wp_insert_post() ignores them.
fn write_fields(assoc: &Assoc) -> Result<Vec<(&'static str, Vec<u8>)>, Halt> {
    let mut fields = Vec::new();
    for (key, value) in assoc.iter() {
        if UNPORTED_FIELDS.contains(&key.as_str()) {
            return Err(unsupported(format!("wp post --{key}")));
        }
        let Some(name) = WRITE_FIELDS.iter().find(|name| **name == key.as_str()) else {
            continue;
        };
        let value = arg_string(value);
        if *name == "post_status"
            && !matches!(
                value.as_str(),
                "draft" | "pending" | "publish" | "private" | "future"
            )
        {
            return Err(unsupported(format!(
                "wp post writes with post_status {value}"
            )));
        }
        fields.push((*name, value.into_bytes()));
    }
    Ok(fields)
}

/// Post_Command::url_to_id: url_to_postid(), then get_post() (null for 0:
/// WP-CLI sets no global post).
fn url_to_id(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let id =
        wprs_rest::oembed::url_to_postid(&mut cli.ctx, args[0].as_bytes()).map_err(rest_error)?;
    let found = id != 0
        && wprs_query::cache::get_post(&mut cli.ctx, id)
            .map_err(query_error)?
            .is_some();
    if !found {
        return Err(cli.error(&format!("Could not get post with url {}.", args[0])));
    }
    super::print_value(&Value::Int(id), assoc)
}

fn rest_error(e: wprs_rest::RestError) -> Halt {
    match e {
        wprs_rest::RestError::Unsupported(part) => unsupported(part),
        wprs_rest::RestError::Database => super::error("wprs: the post write failed."),
    }
}

/// Post_Command::create: CommandWithDBObject::_create over
/// wp_insert_post( $assoc_args, true ).
fn create(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    if args
        .first()
        .is_some_and(|file| !file.is_empty() && file != "0")
    {
        return Err(unsupported("wp post create <file>"));
    }
    let fields = write_fields(assoc)?;
    let post_type = match assoc.get("post_type") {
        Some(value) => arg_string(value),
        None => "post".into(),
    };
    let id = wprs_rest::wp_save_post_fields(&mut cli.ctx, post_type.as_bytes(), None, fields)
        .map_err(rest_error)?;
    let id = match id {
        Ok(id) => id,
        Err(message) => return Err(cli.error(message)),
    };
    if assoc
        .get("porcelain")
        .is_some_and(|v| truthy(&arg_string(v)))
    {
        cli.line(id.to_string().as_bytes());
    } else {
        cli.success(&format!("Created post {id}."));
    }
    Ok(())
}

/// Post_Command::update: CommandWithDBObject::_update over
/// wp_update_post( $params, true ); the exit status is the last post's.
fn update(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let mut ids = Vec::new();
    for arg in args {
        if Value::String(arg.as_bytes().to_vec())
            .numeric_value()
            .is_none()
        {
            return Err(unsupported("wp post update <file>"));
        }
        ids.push(arg);
    }
    if assoc.iter().next().is_none() {
        return Err(cli.error("Need some fields to update."));
    }
    if assoc.get("post_type").is_some() {
        return Err(unsupported("wp post update --post_type"));
    }
    let fields = write_fields(assoc)?;
    let mut status = 0;
    for arg in ids {
        let id = Value::String(arg.as_bytes().to_vec()).to_int();
        let saved = wprs_rest::wp_save_post_fields(&mut cli.ctx, b"", Some(id), fields.clone())
            .map_err(rest_error)?;
        status = match saved {
            Ok(_) => {
                cli.success(&format!("Updated post {arg}."));
                0
            }
            Err(message) => {
                cli.warning(message);
                1
            }
        };
    }
    if status == 0 {
        Ok(())
    } else {
        Err(Halt(status))
    }
}

/// Post_Command::delete: delete_callback over wp_delete_post( $id, $force )
/// for each ID; the exit status is the last post's.
fn delete(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let force = assoc.get("force").is_some_and(|v| truthy(&arg_string(v)));
    let mut status = 0;
    for arg in args {
        let id = Value::String(arg.as_bytes().to_vec()).to_int();
        // get_post_status()/get_post_type() read the post before the delete.
        let post = wprs_query::cache::get_post(&mut cli.ctx, id)
            .map_err(|e| super::error(&format!("wprs: could not read the post: {e:?}")))?;
        let (post_status, post_type) = match &post {
            Some(row) => (
                row_text(row, "post_status").to_vec(),
                row_text(row, "post_type").to_vec(),
            ),
            None => (Vec::new(), Vec::new()),
        };
        let post_type = String::from_utf8_lossy(&post_type).into_owned();
        let response = if !force && post_type != "post" && post_type != "page" {
            Err(format!(
                "Posts of type '{post_type}' do not support being sent to trash.\nPlease use the --force flag to skip trash and delete them permanently."
            ))
        } else if !wprs_rest::wp_delete_post(&mut cli.ctx, id, force).map_err(rest_error)? {
            Err(format!("Failed deleting post {arg}."))
        } else {
            let action = if force || post_status == b"trash" || post_type == "revision" {
                "Deleted"
            } else {
                "Trashed"
            };
            Ok(format!("{action} post {arg}."))
        };
        status = match response {
            Ok(message) => {
                cli.success(&message);
                0
            }
            Err(message) => {
                cli.warning(&message);
                1
            }
        };
    }
    if status == 0 {
        Ok(())
    } else {
        Err(Halt(status))
    }
}
