//! `wprs post-api-check`: post.php functions that read or write the posts
//! tables, run against connection-local temporary tables that shadow the
//! real ones on both the reference and this side. Each call is
//! `{ "fn": name, "args": [...] }`; its result is transported like the golden
//! vectors, with objects as arrays that start with `__class`.

use crate::{Ctx, config};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
use serde_json::{Value as Json, json};
use std::{path::Path, sync::Arc};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::post_functions::{
    self as pf, Output, PostTypes, get_all_page_ids, get_available_post_mime_types, get_children,
    get_last_post_time, get_lastpostdate, get_lastpostmodified, get_page_by_path, get_posts,
    wp_count_attachments, wp_get_recent_posts, wp_post_value,
};

pub fn post_api_check_file(config: &Path, input: &Path) -> Result<()> {
    let config = config::Config::read(config)?;
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let input: Json = serde_json::from_str(&std::fs::read_to_string(input)?)?;
    println!("{}", run(&database, &input)?);
    Ok(())
}

/// Objects become `[ '__class' => class, ...properties ]` before transport.
fn plain(value: &Value) -> Value {
    match value {
        Value::Object { class, properties } => {
            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"__class".to_vec()),
                Value::String(class.as_bytes().to_vec()),
            );
            for (k, v) in properties.iter() {
                out.insert(k.clone(), plain(v));
            }
            Value::Array(out)
        }
        Value::Array(list) => {
            let mut out = PhpArray::new();
            for (k, v) in list.iter() {
                out.insert(k.clone(), plain(v));
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

fn output(arg: Option<&Json>) -> Output {
    match arg.and_then(Json::as_str) {
        Some("ARRAY_A") => Output::ArrayA,
        Some("ARRAY_N") => Output::ArrayN,
        _ => Output::Object,
    }
}

fn bytes_arg(args: &[Json], at: usize, default: &str) -> Vec<u8> {
    args.get(at)
        .and_then(Json::as_str)
        .unwrap_or(default)
        .as_bytes()
        .to_vec()
}

fn list_of_rows(rows: &[wprs_query::Row]) -> Value {
    let mut list = PhpArray::new();
    for (i, row) in rows.iter().enumerate() {
        list.insert(Key::Int(i as i64), wp_post_value(row));
    }
    Value::Array(list)
}

fn call(
    ctx: &mut Ctx,
    name: &str,
    args: &[Json],
) -> std::result::Result<Value, wprs_query::QueryError> {
    let arg = |i: usize| Value::from_json(args.get(i).cloned().unwrap_or(Json::Null));
    Ok(match name {
        "get_posts" => list_of_rows(&get_posts(ctx, &arg(0))?),
        "wp_get_recent_posts" => {
            let array = args.get(1).and_then(Json::as_str) != Some("OBJECT");
            wp_get_recent_posts(ctx, &arg(0), array)?
        }
        "get_children" => {
            let global = args.get(2).and_then(Json::as_i64);
            get_children(ctx, &arg(0), output(args.get(1)), global)?
        }
        "get_page_by_path" => {
            let types = match args.get(2) {
                Some(Json::Array(list)) => PostTypes::Many(
                    list.iter()
                        .map(|v| v.as_str().unwrap_or_default().as_bytes().to_vec())
                        .collect(),
                ),
                other => PostTypes::One(
                    other
                        .and_then(Json::as_str)
                        .unwrap_or("page")
                        .as_bytes()
                        .to_vec(),
                ),
            };
            get_page_by_path(ctx, &bytes_arg(args, 0, ""), output(args.get(1)), &types)?
        }
        "get_all_page_ids" => {
            let ids = get_all_page_ids(ctx)?;
            let mut list = PhpArray::new();
            for (i, id) in ids.into_iter().enumerate() {
                list.insert(Key::Int(i as i64), Value::String(id));
            }
            Value::Array(list)
        }
        "get_available_post_mime_types" => {
            let kind = if args.is_empty() {
                b"attachment".to_vec()
            } else {
                bytes_arg(args, 0, "")
            };
            let mut list = PhpArray::new();
            for (i, m) in get_available_post_mime_types(ctx, &kind)?
                .into_iter()
                .enumerate()
            {
                list.insert(Key::Int(i as i64), Value::String(m));
            }
            Value::Array(list)
        }
        "wp_count_attachments" => wp_count_attachments(ctx, &arg(0))?,
        "_get_last_post_time" => get_last_post_time(
            ctx,
            &bytes_arg(args, 0, ""),
            &bytes_arg(args, 1, "date"),
            &bytes_arg(args, 2, "any"),
        )?,
        "get_lastpostdate" => get_lastpostdate(
            ctx,
            &bytes_arg(args, 0, "server"),
            &bytes_arg(args, 1, "any"),
        )?,
        "get_lastpostmodified" => get_lastpostmodified(
            ctx,
            &bytes_arg(args, 0, "server"),
            &bytes_arg(args, 1, "any"),
        )?,
        _ => return write_call(ctx, name, args),
    })
}

fn rest(error: wprs_rest::RestError) -> wprs_query::QueryError {
    match error {
        wprs_rest::RestError::Unsupported(_) => {
            wprs_query::QueryError::Unsupported("a REST write branch is not ported")
        }
        _ => wprs_query::QueryError::Database,
    }
}

fn post_status(
    ctx: &mut Ctx,
    id: i64,
) -> std::result::Result<Option<Vec<u8>>, wprs_query::QueryError> {
    Ok(wprs_query::cache::get_post(ctx, id)?.map(|row| {
        wprs_query::wp_query::post_field(&row, "post_status")
            .unwrap_or_default()
            .to_vec()
    }))
}

/// Calls that write: the PHP result is a `WP_Post` (true), `false` or `null`.
fn write_call(
    ctx: &mut Ctx,
    name: &str,
    args: &[Json],
) -> std::result::Result<Value, wprs_query::QueryError> {
    let id = args.first().and_then(Json::as_i64).unwrap_or(0);
    let arg = |i: usize| Value::from_json(args.get(i).cloned().unwrap_or(Json::Null));
    Ok(match name {
        "wp_trash_post" | "wp_untrash_post" => {
            let Some(status) = post_status(ctx, id)? else {
                return Ok(Value::Null);
            };
            let trashed = status == b"trash";
            if (name == "wp_trash_post") == trashed {
                return Ok(Value::Bool(false));
            }
            let done = if name == "wp_trash_post" {
                wprs_rest::wp_trash_post(ctx, id)
            } else {
                wprs_rest::wp_untrash_post(ctx, id)
            }
            .map_err(rest)?;
            Value::Bool(done)
        }
        "wp_delete_post" => {
            if wprs_query::cache::get_post(ctx, id)?.is_none() {
                return Ok(Value::Null);
            }
            let force = args.get(1).and_then(Json::as_bool).unwrap_or(false);
            Value::Bool(wprs_rest::wp_delete_post(ctx, id, force).map_err(rest)?)
        }
        "set_post_type" => {
            wprs_rest::post_api_writes::set_post_type(ctx, id, &bytes_arg(args, 1, ""))
                .map_err(rest)?
        }
        "add_ping" => wprs_rest::post_api_writes::add_ping(ctx, id, &arg(1)).map_err(rest)?,
        "update_attached_file" => wprs_rest::post_api_writes::update_attached_file(
            ctx,
            id,
            &arg(1),
            &bytes_arg(args, 2, ""),
        )
        .map_err(rest)?,
        "wp_update_attachment_metadata" => {
            wprs_rest::post_api_writes::wp_update_attachment_metadata(ctx, id, &arg(1))
                .map_err(rest)?
        }
        "wp_set_post_terms" => wprs_rest::post_api_writes::wp_set_post_terms(
            ctx,
            &arg(0),
            &arg(1),
            &String::from_utf8_lossy(&bytes_arg(args, 2, "post_tag")),
            args.get(3).and_then(Json::as_bool).unwrap_or(false),
        )
        .map_err(rest)?,
        "wp_set_post_tags" => wprs_rest::post_api_writes::wp_set_post_tags(
            ctx,
            &arg(0),
            &arg(1),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
        )
        .map_err(rest)?,
        "wp_add_post_tags" => {
            wprs_rest::post_api_writes::wp_add_post_tags(ctx, &arg(0), &arg(1)).map_err(rest)?
        }
        "wp_set_post_categories" => wprs_rest::post_api_writes::wp_set_post_categories(
            ctx,
            &arg(0),
            &arg(1),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
        )
        .map_err(rest)?,
        "delete_post_meta_by_key" => {
            wprs_rest::post_api_writes::delete_post_meta_by_key(ctx, &bytes_arg(args, 0, ""))
                .map_err(rest)?
        }
        _ => {
            return Err(wprs_query::QueryError::Unsupported(
                "unknown post-api-check call",
            ));
        }
    })
}

/// The tables a write call touched, as the PHP oracle's `wprs_dump` reads them.
fn dump(ctx: &mut Ctx, ids: &[i64]) -> Json {
    use wprs_query::QueryContext;
    let prefix = ctx.table_prefix();
    let list = if ids.is_empty() {
        "0".to_owned()
    } else {
        ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
    };
    let queries = [
        format!(
            "SELECT * FROM {prefix}posts WHERE ID IN ({list}) OR post_parent IN ({list}) ORDER BY ID"
        ),
        format!(
            "SELECT * FROM {prefix}postmeta WHERE post_id IN ({list}) OR post_id IN (SELECT ID FROM {prefix}posts WHERE post_parent IN ({list})) ORDER BY meta_id"
        ),
        format!(
            "SELECT * FROM {prefix}term_relationships WHERE object_id IN ({list}) ORDER BY object_id, term_taxonomy_id"
        ),
        format!("SELECT * FROM {prefix}term_taxonomy ORDER BY term_taxonomy_id"),
        format!("SELECT * FROM {prefix}terms ORDER BY term_id"),
    ];
    let mut out = Vec::new();
    for sql in queries {
        let rows = ctx.query_rows(&sql).unwrap_or_default();
        let mut table = PhpArray::new();
        for (i, row) in rows.iter().enumerate() {
            let mut cells = PhpArray::new();
            for (j, (_, value)) in row.iter().enumerate() {
                cells.insert(
                    Key::Int(j as i64),
                    value.clone().map_or(Value::Null, Value::String),
                );
            }
            table.insert(Key::Int(i as i64), Value::Array(cells));
        }
        out.push(crate::url_vectors::transport(&Value::Array(table)));
    }
    Json::Array(out)
}

fn run(database: &Arc<wprs_db::Database>, input: &Json) -> Result<Json> {
    let mut ctx = Ctx {
        request_uri: b"/".to_vec(),
        ..Ctx::new("GET", Arc::clone(database), database.connection()?)
    };
    // WP-CLI without --user: kses_remove_filters() on init.
    wprs_theme::ThemeContext::theme_state(&mut ctx)
        .features
        .get_mut::<wprs_rest::KsesFiltersRemoved>()
        .0 = true;
    let prefix = database.prefix().to_string();
    for statement in input["setup"].as_array().into_iter().flatten() {
        let sql = statement
            .as_str()
            .unwrap_or_default()
            .replace("{prefix}", &prefix);
        database.query_rows(&mut ctx.connection, &sql)?;
    }
    let mut out = Vec::new();
    for case in input["calls"].as_array().into_iter().flatten() {
        ctx.cache = Default::default();
        ctx.hooks = wprs_hooks::Hooks::new(Arc::new(wprs_hooks::Registry::<Ctx>::default()));
        let name = case["fn"].as_str().unwrap_or_default();
        let args: Vec<Json> = case["args"].as_array().cloned().unwrap_or_default();
        let ids: Option<Vec<i64>> = case["ids"]
            .as_array()
            .map(|list| list.iter().filter_map(Json::as_i64).collect());
        let mut row = match call(&mut ctx, name, &args) {
            Ok(value) => json!({ "value": crate::url_vectors::transport(&plain(&value)) }),
            Err(wprs_query::QueryError::Unsupported(why)) => {
                json!({ "refused": why })
            }
            Err(wprs_query::QueryError::Database) => json!({ "error": "database error" }),
            Err(error) => json!({ "error": error.to_string() }),
        };
        if let Some(ids) = ids {
            row["dump"] = dump(&mut ctx, &ids);
        }
        out.push(row);
    }
    let _ = pf::wp_post_value;
    Ok(Json::Array(out))
}
