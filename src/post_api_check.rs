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
        _ => {
            return Err(wprs_query::QueryError::Unsupported(
                "unknown post-api-check call",
            ));
        }
    })
}

fn run(database: &Arc<wprs_db::Database>, input: &Json) -> Result<Json> {
    let mut ctx = Ctx {
        request_uri: b"/".to_vec(),
        ..Ctx::new("GET", Arc::clone(database), database.connection()?)
    };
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
        out.push(match call(&mut ctx, name, &args) {
            Ok(value) => json!({ "value": crate::url_vectors::transport(&plain(&value)) }),
            Err(wprs_query::QueryError::Unsupported(why)) => {
                json!({ "refused": why })
            }
            Err(wprs_query::QueryError::Database) => json!({ "error": "database error" }),
            Err(error) => json!({ "error": error.to_string() }),
        });
    }
    let _ = pf::wp_post_value;
    Ok(Json::Array(out))
}
