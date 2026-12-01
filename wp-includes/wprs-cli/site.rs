//! `wp site` (wp-cli/entity-command Site_Command, WP-CLI 2.11.0).
//!
//! Single site only: the multisite leaves, `site meta`, `site option` and
//! `site switch-language` stay `run: None` so `wp site` usage is exact.
//! `site empty --uploads` refuses after the confirmation: wprs has no
//! wp_upload_dir() here, and its uploads base is inside the install.

use super::format::{arg_string, truthy};
use super::multisite::{
    META_GET_FORMAT, META_LIST_FORMAT, META_LIST_ORDER, META_LIST_ORDERBY, META_WRITE_FORMAT,
    not_multisite,
};
use super::{Assoc, Cli, Command, Halt, Param, unsupported};
use wprs_php::{PhpArray, Value};
use wprs_query::QueryContext;

const SITE_GENERATE_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["progress", "ids"],
    default: Some("progress"),
};

const SITE_LIST_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["table", "csv", "count", "ids", "json", "yaml"],
    default: Some("table"),
};

const SITE_OPTION_LIST_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["table", "json", "csv", "count", "yaml", "total_bytes"],
    default: Some("table"),
};

/// A leaf wprs has not ported: listed so `wp site` usage stays exact.
const fn later(path: &'static str, synopsis: &'static str) -> Command {
    Command {
        path,
        alias: None,
        synopsis,
        params: &[],
        run: None,
    }
}

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "site activate",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
    Command {
        path: "site archive",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
    Command {
        path: "site create",
        alias: None,
        synopsis: "--slug=<slug> [--title=<title>] [--email=<email>] [--network_id=<network-id>] [--private] [--porcelain]",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "site deactivate",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
    Command {
        path: "site delete",
        alias: None,
        synopsis: "[<site-id>] [--slug=<slug>] [--yes] [--keep-tables]",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "site empty",
        alias: None,
        synopsis: "[--uploads] [--yes]",
        params: &[],
        run: Some(empty),
    },
    Command {
        path: "site generate",
        alias: None,
        synopsis: "[--count=<number>] [--slug=<slug>] [--email=<email>] [--network_id=<network-id>] [--private] [--format=<format>]",
        params: &[SITE_GENERATE_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site list",
        alias: None,
        synopsis: "[--network=<id>] [--<field>=<value>] [--site__in=<value>] [--site_user=<value>] [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[SITE_LIST_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site mature",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
    later("site meta", "<command>"),
    Command {
        path: "site meta add",
        alias: None,
        synopsis: "<id> <key> [<value>] [--format=<format>]",
        params: &[META_WRITE_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site meta delete",
        alias: None,
        synopsis: "<id> [<key>] [<value>] [--all]",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "site meta get",
        alias: None,
        synopsis: "<id> <key> [--format=<format>]",
        params: &[META_GET_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site meta list",
        alias: None,
        synopsis: "<id> [--keys=<keys>] [--fields=<fields>] [--format=<format>] [--orderby=<fields>] [--order=<order>] [--unserialize]",
        params: &[META_LIST_FORMAT, META_LIST_ORDERBY, META_LIST_ORDER],
        run: Some(not_multisite),
    },
    Command {
        path: "site meta patch",
        alias: None,
        synopsis: "<action> <id> <key> <key-path>... [<value>] [--format=<format>]",
        params: &[META_WRITE_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site meta pluck",
        alias: None,
        synopsis: "<id> <key> <key-path>... [--format=<format>]",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "site meta update",
        alias: None,
        synopsis: "<id> <key> [<value>] [--format=<format>]",
        params: &[META_WRITE_FORMAT],
        run: Some(not_multisite),
    },
    later("site option", "<command>"),
    Command {
        path: "site option add",
        alias: None,
        synopsis: "<key> [<value>] [--format=<format>]",
        params: &[META_WRITE_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site option delete",
        alias: None,
        synopsis: "<key>",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "site option get",
        alias: None,
        synopsis: "<key> [--format=<format>]",
        params: &[META_GET_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site option list",
        alias: None,
        synopsis: "[--search=<pattern>] [--site_id=<id>] [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[SITE_OPTION_LIST_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site option patch",
        alias: None,
        synopsis: "<action> <key> <key-path>... [<value>] [--format=<format>]",
        params: &[META_WRITE_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site option pluck",
        alias: None,
        synopsis: "<key> <key-path>... [--format=<format>]",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "site option update",
        alias: None,
        synopsis: "<key> [<value>] [--format=<format>]",
        params: &[META_WRITE_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "site private",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
    Command {
        path: "site public",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
    Command {
        path: "site spam",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
    Command {
        path: "site switch-language",
        alias: None,
        synopsis: "<language>",
        params: &[],
        run: Some(super::language::site_switch_language),
    },
    Command {
        path: "site unarchive",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
    Command {
        path: "site unmature",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
    Command {
        path: "site unspam",
        alias: None,
        synopsis: "[<id>...] [--slug=<slug>]",
        params: &[],
        run: Some(update_site_status),
    },
];

/// `Site_Command::get_sites_ids` + `update_site_status` on single-site installs.
fn update_site_status(cli: &mut Cli, args: &[String], assoc: &Assoc) -> Result<(), Halt> {
    if assoc.get("slug").is_some() {
        return Err(unsupported("`wp site <status> --slug` on single-site"));
    }
    if args.is_empty() {
        return Err(cli.error(
            "Please specify one or more IDs of sites, or pass the slug for a single site using --slug.",
        ));
    }
    // Single-site: get_site( (int) $id ) always returns null because wp_blogs does not exist.
    let id = Value::String(args[0].as_bytes().to_vec()).to_int();
    Err(cli.error(&format!("Could not find the site with ID {id}.")))
}

fn flag_set(assoc: &Assoc, key: &str) -> bool {
    assoc.get(key).is_some_and(|v| truthy(&arg_string(v)))
}

fn option_error(error: wprs_options::OptionError) -> Halt {
    match error {
        wprs_options::OptionError::Unsupported(part) => unsupported(part),
        other => super::error(&format!("wprs: {other}")),
    }
}

/// `{$wpdb->$name}`.
fn table(cli: &Cli, name: &str) -> Result<String, Halt> {
    cli.ctx
        .database
        .table(name)
        .map_err(|_| unsupported(format_args!("the {name} table name")))
}

/// `$wpdb->query( $sql )`.
fn query(cli: &mut Cli, sql: &str) -> Result<(), Halt> {
    let database = cli.ctx.database.clone();
    database
        .execute(&mut cli.ctx.connection, sql)
        .map(|_| ())
        .map_err(|e| super::error(&format!("wprs: the site empty query failed: {e}")))
}

/// `$wpdb->insert( $wpdb->$name, $fields )`.
fn insert(cli: &mut Cli, name: &str, fields: &[(&str, wprs_db::Field)]) -> Result<(), Halt> {
    let database = cli.ctx.database.clone();
    database
        .insert_row(&mut cli.ctx.connection, name, fields)
        .map(|_| ())
        .map_err(|e| super::error(&format!("wprs: the site empty insert failed: {e}")))
}

fn truncate(cli: &mut Cli, name: &str) -> Result<(), Halt> {
    let table = table(cli, name)?;
    query(cli, &format!("TRUNCATE TABLE {table}"))
}

/// Site_Command::empty_.
fn empty(cli: &mut Cli, _: &[String], assoc: &Assoc) -> Result<(), Halt> {
    let uploads = flag_set(assoc, "uploads");
    let upload_message = if uploads {
        ", and delete its uploads directory"
    } else {
        ""
    };
    let url = crate::login::site_url(&mut cli.ctx, "", None)
        .map_err(|e| unsupported(format_args!("site_url here ({e})")))?;
    let url = String::from_utf8_lossy(&url).into_owned();
    if !flag_set(assoc, "yes") {
        super::confirm(&format!(
            "Are you sure you want to empty the site at '{url}' of all posts, links, comments, and terms{upload_message}?"
        ))?;
    }

    // empty_posts(): object cache deletes only, then truncation.
    truncate(cli, "posts")?;
    truncate(cli, "postmeta")?;

    // empty_links(): wp_delete_object_term_relationships() per link only
    // touches the term tables that empty_taxonomies() truncates below.
    truncate(cli, "links")?;

    // empty_comments().
    truncate(cli, "comments")?;
    truncate(cli, "commentmeta")?;

    // empty_taxonomies(): delete_option( "{$taxonomy}_children" ) once per
    // taxonomy, in first-seen order.
    let term_taxonomy = table(cli, "term_taxonomy")?;
    let rows = cli
        .ctx
        .query_rows(&format!("SELECT term_id, taxonomy FROM {term_taxonomy}"))
        .map_err(|e| super::error(&format!("wprs: could not read the terms: {e}")))?;
    let mut taxonomies: Vec<Vec<u8>> = Vec::new();
    for row in &rows {
        let taxonomy = super::post::row_text(row, "taxonomy").to_vec();
        if !taxonomies.contains(&taxonomy) {
            taxonomies.push(taxonomy);
        }
    }
    for taxonomy in taxonomies {
        let name = format!("{}_children", String::from_utf8_lossy(&taxonomy));
        wprs_options::delete(&mut cli.ctx, &name).map_err(option_error)?;
    }
    truncate(cli, "terms")?;
    truncate(cli, "term_taxonomy")?;
    truncate(cli, "term_relationships")?;
    truncate(cli, "termmeta")?;

    // insert_default_terms(): global_terms_enabled() is false on a single
    // site, so the category is term 1.
    use wprs_db::Field;
    insert(
        cli,
        "terms",
        &[
            ("term_id", Field::Int(1)),
            ("name", Field::text("Uncategorized")),
            ("slug", Field::text("uncategorized")),
            ("term_group", Field::Int(0)),
        ],
    )?;
    insert(
        cli,
        "term_taxonomy",
        &[
            ("term_id", Field::Int(1)),
            ("taxonomy", Field::text("category")),
            ("description", Field::text("")),
            ("parent", Field::Int(0)),
            ("count", Field::Int(0)),
        ],
    )?;

    // reset_options().
    wprs_options::update(
        &mut cli.ctx,
        "wp_page_for_privacy_policy",
        Value::Int(0),
        &Value::Null,
    )
    .map_err(option_error)?;
    wprs_options::update(
        &mut cli.ctx,
        "sticky_posts",
        Value::Array(PhpArray::new()),
        &Value::Null,
    )
    .map_err(option_error)?;

    if uploads {
        let _ = crate::login::INSTALL_ROOT.set(cli.root.clone());
        let upload_dir = wprs_rest::media_writes::upload_dir(&mut cli.ctx, None)
            .map_err(super::term::rest_error)?;
        empty_uploads_dir(&upload_dir.basedir)?;
    }

    cli.success(&format!("The site at '{url}' was emptied."));
    Ok(())
}

/// Remove files and subdirectories inside `basedir`, preserving `/sites/` on
/// the main site, matching Site_Command::empty_() with `--uploads`.
fn empty_uploads_dir(basedir: &std::path::Path) -> Result<(), Halt> {
    if !basedir.is_dir() {
        return Ok(());
    }
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    let mut stack = vec![basedir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir)
            .map_err(|e| super::error(&format!("wprs: could not read {}: {e}", dir.display())))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            // Don't clobber subsites when operating on the main site.
            if real
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("/sites/")
            {
                continue;
            }
            if path.is_dir() && !path.is_symlink() {
                dirs.push(real);
                stack.push(path);
            } else {
                files.push(real);
            }
        }
    }
    for file in files {
        let _ = std::fs::remove_file(file);
    }
    // Remove deepest directories first.
    dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for dir in dirs {
        let _ = std::fs::remove_dir(dir);
    }
    let _ = std::fs::remove_dir(basedir);
    Ok(())
}
