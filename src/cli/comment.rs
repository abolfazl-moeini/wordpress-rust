//! `wp comment` (wp-cli/entity-command Comment_Command, WP-CLI 2.11.0).
//!
//! get, exists, status and count. The write subcommands (create, update,
//! delete, the status changes, generate, recount) and list are listed so
//! usage stays exact and fail explicitly.

use super::format::{Formatter, arg_string, truthy};
use super::{Assoc, Cli, Command, Halt, Param, unsupported};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::{QueryContext, Row};

const fn stub(path: &'static str, synopsis: &'static str) -> Command {
    Command {
        path,
        alias: None,
        synopsis,
        params: &[],
        run: None,
    }
}

pub(super) static COMMANDS: &[Command] = &[
    stub("comment approve", "<id>..."),
    Command {
        path: "comment count",
        alias: None,
        synopsis: "[<post-id>]",
        params: &[],
        run: Some(count),
    },
    stub("comment create", "[--<field>=<value>] [--porcelain]"),
    stub("comment delete", "<id>... [--force]"),
    Command {
        path: "comment exists",
        alias: None,
        synopsis: "<id>",
        params: &[],
        run: Some(exists),
    },
    Command {
        path: "comment generate",
        alias: None,
        synopsis: "[--count=<number>] [--post_id=<post-id>] [--format=<format>]",
        params: &[Param {
            name: "format",
            desc: "Render output in a particular format.",
            options: &["progress", "ids"],
            default: Some("progress"),
        }],
        run: None,
    },
    Command {
        path: "comment get",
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
    stub(
        "comment list",
        "[--<field>=<value>] [--field=<field>] [--fields=<fields>] [--format=<format>]",
    ),
    Command {
        path: "comment meta",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    stub("comment recount", "<id>..."),
    stub("comment spam", "<id>..."),
    Command {
        path: "comment status",
        alias: None,
        synopsis: "<id>",
        params: &[],
        run: Some(status),
    },
    stub("comment trash", "<id>..."),
    stub("comment unapprove", "<id>..."),
    stub("comment unspam", "<id>..."),
    stub("comment untrash", "<id>..."),
    stub("comment update", "<id>... --<field>=<value>"),
];

/// WP_Comment's public properties in declaration order.
const COMMENT_VARS: &[&str] = &[
    "comment_ID",
    "comment_post_ID",
    "comment_author",
    "comment_author_email",
    "comment_author_url",
    "comment_author_IP",
    "comment_date",
    "comment_date_gmt",
    "comment_content",
    "comment_karma",
    "comment_approved",
    "comment_agent",
    "comment_type",
    "comment_parent",
    "user_id",
];

/// WP_Comment::$post_fields.
const POST_FIELDS: &[&str] = &[
    "post_author",
    "post_date",
    "post_date_gmt",
    "post_content",
    "post_title",
    "post_excerpt",
    "post_status",
    "comment_status",
    "ping_status",
    "post_name",
    "to_ping",
    "pinged",
    "post_modified",
    "post_modified_gmt",
    "post_content_filtered",
    "post_parent",
    "guid",
    "menu_order",
    "post_type",
    "post_mime_type",
    "comment_count",
];

fn query_error(e: wprs_query::QueryError) -> Halt {
    match e {
        wprs_query::QueryError::Unsupported(what) => unsupported(format_args!("{what}")),
        e => super::error(&format!("wprs: the comment query failed: {e}")),
    }
}

fn text(row: &Row, name: &str) -> Vec<u8> {
    super::post::row_text(row, name).to_vec()
}

/// PHP `(int) $arg`.
pub(super) fn int_arg(arg: &str) -> i64 {
    Value::String(arg.as_bytes().to_vec()).to_int()
}

/// get_comment( $id ) after WP_Comment::get_instance's `(int)` cast.
pub(super) fn get_comment(cli: &mut Cli, id: i64) -> Result<Option<Row>, Halt> {
    wprs_query::cache::get_comment(&mut cli.ctx, id).map_err(query_error)
}

fn get(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let Some(row) = get_comment(cli, int_arg(&args[0]))? else {
        return Err(cli.error("Invalid comment ID."));
    };
    let mut item = PhpArray::new();
    for name in COMMENT_VARS {
        item.insert(
            Key::from_bytes(name.as_bytes().to_vec()),
            Value::String(text(&row, name)),
        );
    }
    // The protected properties of a fresh WP_Comment, seen by YAML output.
    item.insert(Key::from_bytes(b"\0*\0children".to_vec()), Value::Null);
    item.insert(
        Key::from_bytes(b"\0*\0populated_children".to_vec()),
        Value::Bool(false),
    );
    let mut post_fields = PhpArray::new();
    for (index, name) in POST_FIELDS.iter().enumerate() {
        post_fields.insert(
            Key::Int(index as i64),
            Value::String(name.as_bytes().to_vec()),
        );
    }
    item.insert(
        Key::from_bytes(b"\0*\0post_fields".to_vec()),
        Value::Array(post_fields),
    );
    let url = wprs_theme::comments::comment_link(&mut cli.ctx, &row)
        .map_err(|e| unsupported(format_args!("get_comment_link here ({e:?})")))?;
    item.insert(Key::from_bytes(b"url".to_vec()), Value::String(url));
    let mut assoc = assoc.clone();
    // `empty( $assoc_args['fields'] )`: every property of the comment.
    if assoc
        .get("fields")
        .is_some_and(|fields| !truthy(&arg_string(fields)))
    {
        assoc.remove("fields");
    }
    let mut keys: Vec<&str> = COMMENT_VARS.to_vec();
    keys.push("url");
    Formatter::new(&assoc, &keys)
        .prefix("comment")
        .display_item(cli, item)
}

fn exists(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    if get_comment(cli, int_arg(&args[0]))?.is_some() {
        cli.success(&format!("Comment with ID {} exists.", args[0]));
    }
    Ok(())
}

/// wp_get_comment_status.
fn status(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let status = get_comment(cli, int_arg(&args[0]))?.and_then(|row| {
        match super::post::row_text(&row, "comment_approved") {
            b"1" => Some("approved"),
            b"0" => Some("unapproved"),
            b"spam" => Some("spam"),
            b"trash" => Some("trash"),
            _ => None,
        }
    });
    match status {
        Some(status) => {
            cli.line(status.as_bytes());
            Ok(())
        }
        None => Err(cli.error(&format!("Could not check status of comment {}.", args[0]))),
    }
}

/// wp_count_comments( $post_id ) over get_comment_count: one
/// WP_Comment_Query count per status, which leaves out the 'note' type.
fn count(cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    let post_id = args.first().map_or(0, |arg| int_arg(arg));
    for hook in [
        "wp_count_comments",
        "comments_pre_query",
        "comments_clauses",
    ] {
        if wprs_hooks::HookContext::hooks(&mut cli.ctx)
            .has(hook, None, None)
            .to_bool()
        {
            return Err(unsupported(format_args!("a hooked {hook} filter")));
        }
    }
    let prefix = cli.ctx.table_prefix();
    let post = if post_id > 0 {
        format!(" AND comment_post_ID = {post_id}")
    } else {
        String::new()
    };
    let rows = cli
        .ctx
        .query_rows(&format!(
            "SELECT comment_approved, COUNT(*) FROM {prefix}comments WHERE comment_type NOT IN ('note'){post} GROUP BY comment_approved"
        ))
        .map_err(|e| super::error(&format!("wprs: the comment query failed: {e}")))?;
    let (mut approved, mut moderated, mut spam, mut trash, mut post_trashed) = (0, 0, 0, 0, 0);
    for row in rows {
        let mut cols = row.into_iter().map(|(_, v)| v.unwrap_or_default());
        let status = cols.next().unwrap_or_default();
        let total = Value::String(cols.next().unwrap_or_default()).to_int();
        match status.as_slice() {
            b"1" => approved += total,
            b"0" => moderated += total,
            b"spam" => spam += total,
            b"trash" => trash += total,
            b"post-trashed" => post_trashed += total,
            _ => {}
        }
    }
    let all = approved + moderated;
    // get_comment_count's key order, `moderated` appended by
    // wp_count_comments, then total_comments moved to the end by WP-CLI.
    for (status, count) in [
        ("approved", approved),
        ("spam", spam),
        ("trash", trash),
        ("post-trashed", post_trashed),
        ("all", all),
        ("moderated", moderated),
        ("total_comments", all + spam),
    ] {
        cli.line(format!("{:<17}{count}", format!("{status}:")).as_bytes());
    }
    Ok(())
}
