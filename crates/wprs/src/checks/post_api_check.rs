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
    println!("{}", run(&database, &input, Arc::new(config.secrets()))?);
    Ok(())
}

fn mask_confirm_key(input: &[u8]) -> Vec<u8> {
    const NEEDLE: &[u8] = b"confirm_key=";
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i..].starts_with(NEEDLE) {
            out.extend_from_slice(NEEDLE);
            out.extend_from_slice(b"MASKED");
            i += NEEDLE.len();
            while i < input.len() && input[i].is_ascii_alphanumeric() {
                i += 1;
            }
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    out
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
        "generate_cache_key" => {
            let mut query = wprs_query::wp_query::WpQuery::default();
            query.flags.is_attachment = args.get(2).and_then(Json::as_bool).unwrap_or(false);
            query.flags.is_page = args.get(3).and_then(Json::as_bool).unwrap_or(false);
            let key = wprs_query::query_tags::generate_cache_key(
                &query,
                &match arg(0) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                },
                &bytes_arg(args, 1, ""),
            )?;
            Value::String(key.into_bytes())
        }
        _ => return write_call(ctx, name, args),
    })
}

fn rest(error: wprs_rest::RestError) -> wprs_query::QueryError {
    match error {
        wprs_rest::RestError::Unsupported(why) => {
            wprs_query::QueryError::Unsupported(Box::leak(why.into_boxed_str()))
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
trait RowId {
    fn from_bool_or_id(row: Option<wprs_query::Row>) -> Value;
}

impl RowId for Value {
    /// The user's ID, or `false` for no user.
    fn from_bool_or_id(row: Option<wprs_query::Row>) -> Value {
        row.map_or(Value::Bool(false), |row| {
            Value::Int(
                wprs_query::wp_query::post_field(&row, "ID")
                    .map_or(0, |v| Value::String(v.to_vec()).to_int()),
            )
        })
    }
}

/// `name@priority` in a filters map: the hook and the priority (10 by default).
fn hook_spec(spec: &str) -> (&str, i64) {
    match spec.rsplit_once('@') {
        Some((name, priority)) => (name, priority.parse().unwrap_or(10)),
        None => (spec, 10),
    }
}

fn user_arg(value: Option<&Json>) -> crate::user_auth::UserArg {
    match value {
        Some(Json::Null) | None => crate::user_auth::UserArg::None,
        Some(value) if value.get("user").is_some() => {
            crate::user_auth::UserArg::User(value["user"].as_i64().unwrap_or(0))
        }
        Some(value) => crate::user_auth::UserArg::Error(
            value["error"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|pair| {
                    (
                        pair[0].as_str().unwrap_or_default().to_owned(),
                        pair[1].as_str().unwrap_or_default().as_bytes().to_vec(),
                    )
                })
                .collect(),
        ),
    }
}

/// A cookie given as text, or generated from `{uid, exp, token}` for a scheme.
fn cookie_arg(
    ctx: &mut Ctx,
    spec: Option<&Json>,
    scheme: &'static str,
) -> std::result::Result<Vec<u8>, wprs_query::QueryError> {
    use wprs_auth::cookie::SessionStore;
    Ok(match spec {
        Some(Json::Object(spec)) => {
            let uid = spec["uid"].as_i64().unwrap_or(0);
            let login = ctx_login(ctx, uid);
            let record = ctx
                .user_by_login(&login)
                .map_err(|_| wprs_query::QueryError::Database)?;
            let exp =
                wprs_auth::cookie::AuthContext::now(ctx) + spec["exp"].as_i64().unwrap_or(3600);
            match record {
                Some(record) => wprs_auth::cookie::wp_generate_auth_cookie(
                    ctx,
                    &record,
                    exp,
                    scheme,
                    spec["token"].as_str().unwrap_or("").as_bytes(),
                )
                .map_err(|_| wprs_query::QueryError::Database)?,
                None => Vec::new(),
            }
        }
        Some(Json::String(text)) => text.as_bytes().to_vec(),
        _ => Vec::new(),
    })
}

/// A user given by login (a string) or ID.
fn login_to_id(
    ctx: &mut Ctx,
    arg: Option<&Json>,
    id: i64,
) -> std::result::Result<i64, wprs_query::QueryError> {
    use wprs_query::QueryContext;
    let Some(login) = arg.and_then(Json::as_str) else {
        return Ok(id);
    };
    let prefix = ctx.table_prefix();
    let escaped = String::from_utf8_lossy(&wprs_db::esc_sql(login.as_bytes())).into_owned();
    Ok(ctx
        .query_column(&format!(
            "SELECT ID FROM {prefix}users WHERE user_login = '{escaped}' LIMIT 1"
        ))?
        .first()
        .map_or(0, |v| Value::String(v.clone()).to_int()))
}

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
        "add_post_meta" => wprs_rest::post_meta::add_post_meta_value(
            ctx,
            id,
            &bytes_arg(args, 1, ""),
            arg(2),
            args.get(3).and_then(Json::as_bool).unwrap_or(false),
        )
        .map_err(rest)?,
        "update_post_meta" => {
            wprs_rest::post_meta::update_post_meta_value(ctx, id, &bytes_arg(args, 1, ""), arg(2))
                .map_err(rest)?
        }
        "delete_post_meta" => {
            let value = args.get(2).map(|v| Value::from_json(v.clone()));
            let value = value.filter(|v| !matches!(v, Value::String(s) if s.is_empty()));
            Value::Bool(
                wprs_rest::post_meta::delete_post_meta_value(
                    ctx,
                    id,
                    &bytes_arg(args, 1, ""),
                    value.as_ref(),
                )
                .map_err(rest)?,
            )
        }
        "wp_insert_post" | "wp_update_post" => {
            let Value::Array(postarr) = arg(0) else {
                return Err(wprs_query::QueryError::Unsupported("non-array postarr"));
            };
            match wprs_rest::wp_save_post_array(ctx, &postarr, name == "wp_update_post")
                .map_err(rest)?
            {
                Ok(id) => Value::Int(id),
                Err(message) => {
                    let mut error = PhpArray::new();
                    error.insert(
                        Key::from_bytes(b"error".to_vec()),
                        Value::String(message.as_bytes().to_vec()),
                    );
                    Value::Array(error)
                }
            }
        }
        "wp_delete_post" => {
            if wprs_query::cache::get_post(ctx, id)?.is_none() {
                return Ok(Value::Null);
            }
            let force = args.get(1).and_then(Json::as_bool).unwrap_or(false);
            Value::Bool(wprs_rest::wp_delete_post(ctx, id, force).map_err(rest)?)
        }
        "wp_delete_attachment" => {
            let Some(post) = wprs_query::cache::get_post(ctx, id)? else {
                return Ok(Value::Null);
            };
            let post_type = post
                .iter()
                .find(|(k, _)| k == "post_type")
                .and_then(|(_, v)| v.as_deref())
                .unwrap_or_default();
            if post_type != b"attachment" {
                return Ok(Value::Bool(false));
            }
            let done = wprs_rest::media_writes::wp_delete_attachment(ctx, id).map_err(rest)?;
            Value::Bool(done)
        }
        "wp_get_original_image_path" => {
            let unfiltered = args.get(1).and_then(Json::as_bool).unwrap_or(false);
            let basedir = args
                .get(2)
                .and_then(Json::as_str)
                .unwrap_or("/srv/uploads")
                .as_bytes();
            wprs_rest::query_api::wp_get_original_image_path(ctx, id, unfiltered, Some(basedir))
                .map_err(rest)?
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
        "validate_username" => {
            wprs_rest::user_api::validate_username(ctx, &bytes_arg(args, 0, "")).map_err(rest)?
        }
        "wp_get_password_hint" => wprs_rest::user_api::wp_get_password_hint(ctx),
        "wp_get_user_contact_methods" | "_wp_get_user_contactmethods" => {
            wprs_rest::user_api::wp_get_user_contact_methods(ctx, &arg(0))
        }
        "_get_additional_user_keys" => wprs_rest::user_api::get_additional_user_keys(ctx, &arg(0)),
        "get_user_count" => Value::Int(wprs_rest::user_api::get_user_count(ctx).map_err(rest)?),
        "wp_is_large_user_count" => {
            wprs_rest::user_api::wp_is_large_user_count(ctx).map_err(rest)?
        }
        "wp_is_password_reset_allowed_for_user" => {
            wprs_rest::user_api::wp_is_password_reset_allowed_for_user(ctx, &arg(0))
                .map_err(rest)?
        }
        "get_blogs_of_user" => wprs_rest::user_api::get_blogs_of_user(
            ctx,
            &arg(0),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        )
        .map_err(rest)?,
        "is_user_member_of_blog" => {
            Value::Bool(wprs_rest::user_api::is_user_member_of_blog(ctx, &arg(0)).map_err(rest)?)
        }
        "add_user_meta" => wprs_rest::user_api::add_user_meta(
            ctx,
            &arg(0),
            &bytes_arg(args, 1, ""),
            arg(2),
            args.get(3).and_then(Json::as_bool).unwrap_or(false),
        )
        .map_err(rest)?,
        "update_user_meta" => {
            wprs_rest::user_api::update_user_meta(ctx, &arg(0), &bytes_arg(args, 1, ""), arg(2))
                .map_err(rest)?
        }
        "delete_user_option" => wprs_rest::user_api::delete_user_option(
            ctx,
            &arg(0),
            &bytes_arg(args, 1, ""),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
        )
        .map_err(rest)?,
        "get_user" => wprs_rest::user_api::get_user(ctx, &arg(0)).map_err(rest)?,
        "user_query_info" => wprs_rest::user_api::user_query_info(ctx, &arg(0)).map_err(rest)?,
        "wp_insert_user" => wp_insert_user_case(ctx, &arg(0))?,
        "wp_update_user" => wp_update_user_case(ctx, &arg(0), &arg(1))?,
        "user_query_ops" => user_query_ops(ctx, &arg(0), &arg(1))?,
        "get_users" => wprs_rest::user_api::get_users(ctx, &arg(0)).map_err(rest)?,
        "new_user_email_admin_notice" => {
            let pagenow = bytes_arg(args, 0, "");
            let has_updated = args.get(1).and_then(Json::as_bool).unwrap_or(false);
            let uid = args.get(2).and_then(Json::as_i64).unwrap_or(0);
            crate::user_privacy_api::new_user_email_admin_notice(ctx, &pagenow, has_updated, uid)
                .map_err(|_| wprs_query::QueryError::Database)?
        }
        "wp_user_personal_data_exporter" => {
            let email = bytes_arg(args, 0, "");
            crate::user_privacy_api::wp_user_personal_data_exporter(ctx, &email)
                .map_err(|_| wprs_query::QueryError::Database)?
        }
        "wp_user_request_action_description" => {
            let action = bytes_arg(args, 0, "");
            Value::String(crate::user_privacy_api::wp_user_request_action_description(
                ctx, &action,
            ))
        }
        "reset_privacy_request" => {
            use wprs_db::Field;
            use wprs_model::RowContext;
            let status = bytes_arg(args, 1, "request-pending");
            let action = bytes_arg(args, 2, "export_personal_data");
            ctx.update_rows(
                "posts",
                &[
                    ("post_status", Field::Text(status)),
                    ("post_name", Field::Text(action)),
                ],
                &[("ID", Field::Int(id))],
            )
            .map_err(|_| wprs_query::QueryError::Database)?;
            wprs_rest::post_meta::delete_post_meta_value(ctx, id, b"_wp_admin_notified", None)
                .map_err(rest)?;
            wprs_rest::post_meta::delete_post_meta_value(ctx, id, b"_wp_user_notified", None)
                .map_err(rest)?;
            wprs_query::cache::clean_post_cache(ctx, &[id]);
            Value::Bool(true)
        }
        "wp_send_user_request" => crate::user_privacy_api::wp_send_user_request(ctx, id)
            .map_err(|_| wprs_query::QueryError::Database)?,
        "_wp_privacy_send_request_confirmation_notification" => {
            crate::user_privacy_api::wp_privacy_send_request_confirmation_notification(ctx, id)
                .map_err(|_| wprs_query::QueryError::Database)?
        }
        "_wp_privacy_send_erasure_fulfillment_notification" => {
            crate::user_privacy_api::wp_privacy_send_erasure_fulfillment_notification(ctx, id)
                .map_err(|_| wprs_query::QueryError::Database)?
        }
        "wp_dropdown_users" => crate::user_privacy_api::wp_dropdown_users(ctx, &arg(0))
            .map_err(|_| wprs_query::QueryError::Database)?,
        "reset_password_call" => {
            let pw = bytes_arg(args, 1, "");
            crate::user_auth::reset_password(ctx, id, &pw)
                .map_err(|_| wprs_query::QueryError::Database)?;
            Value::Bool(true)
        }
        "wp_insert_attachment" => {
            let Value::Array(postarr) = arg(0) else {
                return Err(wprs_query::QueryError::Unsupported("non-array attachment"));
            };
            let file = match args.get(1) {
                Some(Json::String(s)) => s.as_bytes().to_vec(),
                _ => Vec::new(),
            };
            let parent = args.get(2).and_then(Json::as_i64).unwrap_or(0);
            let new_id =
                wprs_rest::media_writes::wp_insert_attachment_array(ctx, &postarr, &file, parent)
                    .map_err(rest)?;
            Value::Int(new_id)
        }
        "register_new_user" => {
            let login = bytes_arg(args, 0, "");
            let email = bytes_arg(args, 1, "");
            match crate::login::register::register_new_user(ctx, &login, &email)
                .map_err(|_| wprs_query::QueryError::Database)?
            {
                crate::login::register::Registered::User(uid) => Value::Int(uid as i64),
                crate::login::register::Registered::Errors(err) => {
                    let code = err
                        .errors
                        .first()
                        .map(|(c, _, _)| c.as_ref())
                        .unwrap_or("error");
                    Value::String(format!("error:{code}").into_bytes())
                }
            }
        }
        "retrieve_password" => {
            let login = bytes_arg(args, 0, "");
            match crate::login::Login::retrieve_password_for(ctx, &login)
                .map_err(|_| wprs_query::QueryError::Database)?
            {
                None => Value::Bool(true),
                Some(err) => {
                    let code = err
                        .errors
                        .first()
                        .map(|(c, _, _)| c.as_ref())
                        .unwrap_or("error");
                    Value::String(format!("error:{code}").into_bytes())
                }
            }
        }
        "wp_signon" => {
            let Value::Array(creds) = arg(0) else {
                return Err(wprs_query::QueryError::Unsupported("non-array credentials"));
            };
            let secure = arg(1);
            let res = crate::user_auth::wp_signon(ctx, &creds, secure)
                .map_err(|_| wprs_query::QueryError::Database)?;
            match res {
                Value::Array(ref props)
                    if props
                        .get(&Key::from_bytes(b"class".to_vec()))
                        .is_some_and(|c| c.to_string_bytes() == b"WP_User") =>
                {
                    props
                        .get(&Key::from_bytes(b"id".to_vec()))
                        .cloned()
                        .unwrap_or(Value::Int(0))
                }
                Value::Array(ref props)
                    if props
                        .get(&Key::from_bytes(b"class".to_vec()))
                        .is_some_and(|c| c.to_string_bytes() == b"WP_Error") =>
                {
                    let code = props
                        .get(&Key::from_bytes(b"errors".to_vec()))
                        .and_then(|v| match v {
                            Value::Array(errs) => errs.iter().next().map(|(k, _)| match k {
                                Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                                Key::Int(i) => i.to_string(),
                            }),
                            _ => None,
                        })
                        .unwrap_or_else(|| "error".into());
                    Value::String(format!("error:{code}").into_bytes())
                }
                other => other,
            }
        }
        "wp_user_request_new" => {
            let id = args.first().and_then(Json::as_i64).unwrap_or(0);
            wprs_rest::user_requests::wp_user_request_value(ctx, id).map_err(rest)?
        }
        "session_tokens_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            let uid = args.get(1).and_then(Json::as_i64).unwrap_or(0).max(0) as u64;
            match op {
                "prepare_session" => wprs_auth::sessions::prepare_session(arg(2)),
                "get_sessions" => {
                    let s = wprs_auth::sessions::get_sessions(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Array(s)
                }
                "update_sessions" => {
                    let arr = match arg(2) {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    wprs_auth::sessions::update_sessions(ctx, uid, arr)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(true)
                }
                "destroy_other_sessions" => {
                    let v = bytes_arg(args, 2, "");
                    wprs_auth::sessions::destroy_other_sessions(ctx, uid, &v)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(true)
                }
                "destroy_all_sessions" => {
                    wprs_auth::sessions::destroy_all(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(true)
                }
                "drop_sessions" => {
                    wprs_model::RowContext::delete_rows(
                        ctx,
                        "usermeta",
                        &[("meta_key", wprs_db::Field::text("session_tokens"))],
                    )
                    .map_err(|_| wprs_query::QueryError::Database)?;
                    ctx.cache = Default::default();
                    Value::Bool(true)
                }
                "base_drop_sessions" => {
                    wprs_auth::sessions::SessionTokens::drop_sessions();
                    Value::Bool(true)
                }
                "get_instance" => {
                    let _ = wprs_auth::sessions::SessionTokens::get_instance(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::String(b"WP_User_Meta_Session_Tokens".to_vec())
                }
                "hash_token" => {
                    let tok = bytes_arg(args, 2, "");
                    Value::String(wprs_auth::sessions::SessionTokens::hash_token(&tok).into_bytes())
                }
                "is_still_valid" => Value::Bool(
                    wprs_auth::sessions::SessionTokens::is_still_valid(ctx, &arg(2)),
                ),
                "update" => {
                    let tok = bytes_arg(args, 2, "");
                    let mgr = wprs_auth::sessions::SessionTokens::get_instance(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    mgr.update(ctx, &tok, arg(3))
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(true)
                }
                "get" => {
                    let tok = bytes_arg(args, 2, "");
                    let mgr = wprs_auth::sessions::SessionTokens::get_instance(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    mgr.get(ctx, &tok)
                        .map_err(|_| wprs_query::QueryError::Database)?
                        .unwrap_or(Value::Null)
                }
                "verify" => {
                    let tok = bytes_arg(args, 2, "");
                    let mgr = wprs_auth::sessions::SessionTokens::get_instance(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(
                        mgr.verify(ctx, &tok)
                            .map_err(|_| wprs_query::QueryError::Database)?,
                    )
                }
                "get_all" => {
                    let mgr = wprs_auth::sessions::SessionTokens::get_instance(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Array(
                        mgr.get_all(ctx)
                            .map_err(|_| wprs_query::QueryError::Database)?,
                    )
                }
                "destroy" => {
                    let tok = bytes_arg(args, 2, "");
                    let mgr = wprs_auth::sessions::SessionTokens::get_instance(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    mgr.destroy(ctx, &tok)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(true)
                }
                "destroy_others" => {
                    let tok = bytes_arg(args, 2, "");
                    let mgr = wprs_auth::sessions::SessionTokens::get_instance(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    mgr.destroy_others(ctx, &tok)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(true)
                }
                "destroy_all" => {
                    let mgr = wprs_auth::sessions::SessionTokens::get_instance(ctx, uid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    mgr.destroy_all(ctx)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(true)
                }
                "destroy_all_for_all_users" => {
                    wprs_auth::sessions::SessionTokens::destroy_all_for_all_users(ctx, |c| {
                        wprs_model::RowContext::delete_rows(
                            c,
                            "usermeta",
                            &[("meta_key", wprs_db::Field::text("session_tokens"))],
                        )
                        .map_err(|_| wprs_auth::cookie::AuthError::Database)?;
                        c.cache = Default::default();
                        Ok(())
                    })
                    .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(true)
                }
                _ => Value::Null,
            }
        }
        "roles_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            match op {
                "wp_role_has_cap" => {
                    let name = bytes_arg(args, 1, "");
                    let caps = match arg(2) {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    let cap = bytes_arg(args, 3, "");
                    let r = wprs_auth::roles::WpRole::new(name, caps);
                    r.has_cap(ctx, &cap)
                }
                "wp_roles_info" => {
                    let site_id = args.get(1).and_then(Json::as_i64);
                    let role_name = bytes_arg(args, 2, "");
                    let rs = wprs_auth::roles::WpRoles::new(ctx, site_id)?;
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"site_id".to_vec()),
                        Value::Int(rs.get_site_id()),
                    );
                    out.insert(
                        Key::from_bytes(b"names".to_vec()),
                        Value::Array(rs.get_names().clone()),
                    );
                    let role_val = match rs.get_role(&role_name) {
                        Some(r) => Value::Array(r.to_array()),
                        None => Value::Null,
                    };
                    out.insert(Key::from_bytes(b"role".to_vec()), role_val);
                    Value::Array(out)
                }
                "wp_roles_reinit" => {
                    let mut rs = wprs_auth::roles::WpRoles::new(ctx, None)?;
                    rs.reinit(ctx)?;
                    let call_init = rs.call(ctx, "_init")?;
                    let call_bad = rs.call(ctx, "nonexistent_method")?;
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"site_id".to_vec()),
                        Value::Int(rs.get_site_id()),
                    );
                    out.insert(
                        Key::from_bytes(b"names".to_vec()),
                        Value::Array(rs.get_names().clone()),
                    );
                    out.insert(Key::from_bytes(b"call_init".to_vec()), call_init);
                    out.insert(Key::from_bytes(b"call_bad".to_vec()), call_bad);
                    Value::Array(out)
                }
                "get_role" => {
                    let name = bytes_arg(args, 1, "");
                    match wprs_auth::roles::get_role(ctx, &name)? {
                        Some(r) => Value::Array(r.to_array()),
                        None => Value::Null,
                    }
                }
                "current_user_can_for_site" => {
                    let prev = ctx.current_user;
                    ctx.current_user =
                        args.get(1).and_then(Json::as_i64).unwrap_or(0).max(0) as u64;
                    let site_id = args.get(2).and_then(Json::as_i64).unwrap_or(1);
                    let cap = bytes_arg(args, 3, "");
                    let res =
                        wprs_auth::capabilities::current_user_can_for_site(ctx, site_id, &cap, &[]);
                    ctx.current_user = prev;
                    Value::Bool(res.map_err(|_| wprs_query::QueryError::Database)?)
                }
                "user_can_for_site" => {
                    let uid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    let site_id = arg(2);
                    let cap = bytes_arg(args, 3, "");
                    Value::Bool(
                        wprs_auth::capabilities::user_can_for_site(ctx, uid, &site_id, &cap, &[])
                            .map_err(|_| wprs_query::QueryError::Database)?,
                    )
                }
                "get_super_admins" => wprs_auth::capabilities::get_super_admins(ctx)
                    .map_err(|_| wprs_query::QueryError::Database)?,
                "grant_super_admin" => {
                    let uid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    Value::Bool(wprs_auth::capabilities::grant_super_admin(uid))
                }
                "revoke_super_admin" => {
                    let uid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    Value::Bool(wprs_auth::capabilities::revoke_super_admin(uid))
                }
                _ => Value::Null,
            }
        }
        "get_post_format_slugs" => Value::Array(wprs_rest::post_formats::get_post_format_slugs()),
        "get_post_format_string" => {
            Value::String(wprs_rest::post_formats::get_post_format_string(&arg(0)))
        }
        "has_post_format" => {
            let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            Value::Bool(wprs_rest::post_formats::has_post_format(ctx, &arg(0), pid).map_err(rest)?)
        }
        "set_post_format" => {
            let pid = args.first().and_then(Json::as_i64).unwrap_or(0);
            let fmt = bytes_arg(args, 1, "");
            wprs_rest::post_formats::set_post_format(ctx, pid, &fmt).map_err(rest)?;
            Value::Bool(true)
        }
        "get_post_format_link" => {
            let fmt = bytes_arg(args, 0, "");
            wprs_rest::post_formats::get_post_format_link(ctx, &fmt).map_err(rest)?
        }
        "_post_format_link" => {
            let link = bytes_arg(args, 0, "");
            let slug = args
                .get(1)
                .and_then(|v| v.get("slug"))
                .and_then(Json::as_str)
                .unwrap_or("")
                .as_bytes()
                .to_vec();
            let tax = bytes_arg(args, 2, "");
            Value::String(
                wprs_rest::post_formats::_post_format_link(ctx, &link, &slug, &tax)
                    .map_err(rest)?,
            )
        }
        "_post_format_get_term" => wprs_rest::post_formats::_post_format_get_term(&arg(0)),
        "_post_format_get_terms" => {
            wprs_rest::post_formats::_post_format_get_terms(&arg(0), &arg(1), &arg(2))
        }
        "_post_format_wp_get_object_terms" => {
            wprs_rest::post_formats::_post_format_wp_get_object_terms(&arg(0))
        }
        "wp_is_post_revision" => {
            let id = args.first().and_then(Json::as_i64).unwrap_or(0);
            wprs_rest::revisions_api::wp_is_post_revision(ctx, id).map_err(rest)?
        }
        "_wp_get_post_revision_version" => {
            wprs_rest::revisions_api::_wp_get_post_revision_version(&arg(0))
        }
        "wp_get_post_revisions_url" => {
            let id = args.first().and_then(Json::as_i64).unwrap_or(0);
            wprs_rest::revisions_api::wp_get_post_revisions_url(ctx, id).map_err(rest)?
        }
        "_wp_copy_post_meta" => {
            let src = args.first().and_then(Json::as_i64).unwrap_or(0);
            let dst = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let k = bytes_arg(args, 2, "");
            wprs_rest::revisions_api::_wp_copy_post_meta(ctx, src, dst, &k).map_err(rest)?;
            Value::Bool(true)
        }
        "wp_save_revisioned_meta_fields" => {
            let rid = args.first().and_then(Json::as_i64).unwrap_or(0);
            let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            wprs_rest::revisions_api::wp_save_revisioned_meta_fields(ctx, rid, pid)
                .map_err(rest)?;
            Value::Bool(true)
        }
        "wp_restore_post_revision_meta" => {
            let pid = args.first().and_then(Json::as_i64).unwrap_or(0);
            let rid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            wprs_rest::revisions_api::wp_restore_post_revision_meta(ctx, pid, rid).map_err(rest)?;
            Value::Bool(true)
        }
        "wp_restore_post_revision" => {
            let rid = args.first().and_then(Json::as_i64).unwrap_or(0);
            let fields: Option<Vec<Vec<u8>>> = args.get(1).and_then(|v| v.as_array()).map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(|s| s.as_bytes().to_vec())
                    .collect()
            });
            wprs_rest::revisions_api::wp_restore_post_revision(ctx, rid, fields.as_deref())
                .map_err(rest)?
        }
        "wp_check_revisioned_meta_fields_have_changed" => {
            let changed = args.first().and_then(Json::as_bool).unwrap_or(false);
            let rid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let pid = args.get(2).and_then(Json::as_i64).unwrap_or(0);
            Value::Bool(
                wprs_rest::revisions_api::wp_check_revisioned_meta_fields_have_changed(
                    ctx, changed, rid, pid,
                )
                .map_err(rest)?,
            )
        }
        "_wp_upgrade_revisions_of_post" => {
            let pid = args.first().and_then(Json::as_i64).unwrap_or(0);
            let rids: Vec<i64> = args
                .get(1)
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_i64).collect())
                .unwrap_or_default();
            Value::Bool(
                wprs_rest::revisions_api::_wp_upgrade_revisions_of_post(ctx, pid, &rids)
                    .map_err(rest)?,
            )
        }
        "_wp_preview_post_thumbnail_filter" => {
            let val = arg(0);
            let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let mk = bytes_arg(args, 2, "");
            let cur = args.get(3).and_then(Json::as_i64).unwrap_or(0);
            let thumb = args.get(4).filter(|v| !v.is_null()).map(|v| match v {
                Json::String(s) => s.as_bytes().to_vec(),
                Json::Number(n) => n.to_string().into_bytes(),
                _ => Vec::new(),
            });
            let prev = args.get(5).filter(|v| !v.is_null()).map(|v| match v {
                Json::String(s) => s.as_bytes().to_vec(),
                Json::Number(n) => n.to_string().into_bytes(),
                _ => Vec::new(),
            });
            wprs_rest::revisions_api::_wp_preview_post_thumbnail_filter(
                ctx,
                val,
                pid,
                &mk,
                cur,
                thumb.as_deref(),
                prev.as_deref(),
            )
            .map_err(rest)?
        }
        "_wp_preview_meta_filter" => {
            let val = arg(0);
            let oid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let mk = bytes_arg(args, 2, "");
            let single = args.get(3).and_then(Json::as_bool).unwrap_or(false);
            let cur = args.get(4).and_then(Json::as_i64).unwrap_or(0);
            wprs_rest::revisions_api::_wp_preview_meta_filter(ctx, val, oid, &mk, single, cur)
                .map_err(rest)?
        }
        "_wp_preview_terms_filter" => {
            let terms = arg(0);
            let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let tax = bytes_arg(args, 2, "");
            let cur = args.get(3).and_then(Json::as_i64).unwrap_or(0);
            let pf = args
                .get(4)
                .and_then(Json::as_str)
                .map(|s| s.as_bytes().to_vec());
            wprs_rest::revisions_api::_wp_preview_terms_filter(
                ctx,
                terms,
                pid,
                &tax,
                cur,
                pf.as_deref(),
            )
            .map_err(rest)?
        }
        "meta_query_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            let qv = arg(1);
            let mut mq = wprs_query::meta_query::MetaQuery::new(&qv)?;
            if op == "has_or_relation" {
                return Ok(Value::Bool(mq.has_or_relation()));
            }
            let prefix = wprs_query::QueryContext::table_prefix(ctx);
            let primary = format!("{prefix}posts");
            match op {
                "get_clauses" => {
                    let _ = mq.get_sql(ctx, "post", &primary, "ID")?;
                    Value::Array(mq.get_clauses())
                }
                "get_sql_clauses" => {
                    let c = mq.get_sql_clauses(ctx, "post", &primary, "ID")?;
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"join".to_vec()),
                        Value::String(c.join.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"where".to_vec()),
                        Value::String(c.where_.into_bytes()),
                    );
                    Value::Array(out)
                }
                "get_sql" => {
                    let sql = mq.get_sql(ctx, "post", &primary, "ID")?;
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"join".to_vec()),
                        Value::String(sql.join.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"where".to_vec()),
                        Value::String(sql.where_.into_bytes()),
                    );
                    Value::Array(out)
                }
                _ => Value::Null,
            }
        }
        "date_query_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            let dq = wprs_query::date_query::DateQuery::new(ctx, &arg(1), "post_date")?;
            match op {
                "get_sql_clauses" => Value::Array(dq.get_sql_clauses(ctx)?),
                "get_sql_for_subquery" => {
                    let sub = match arg(2) {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    Value::Array(dq.get_sql_for_subquery(ctx, &sub)?)
                }
                _ => Value::Null,
            }
        }
        "post_thumbnail_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            match op {
                "get_the_post_thumbnail" => {
                    let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    let size = bytes_arg(args, 2, "post-thumbnail");
                    let html =
                        wprs_theme::classic::post::get_the_post_thumbnail_for(ctx, pid, &size, &[])
                            .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::String(html)
                }
                "get_the_post_thumbnail_url" => {
                    let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    let size = bytes_arg(args, 2, "post-thumbnail");
                    wprs_theme::classic::post::get_the_post_thumbnail_url_for(ctx, pid, &size)
                        .map_err(|_| wprs_query::QueryError::Database)?
                }
                "the_post_thumbnail_url" => {
                    let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    let size = bytes_arg(args, 2, "post-thumbnail");
                    let out =
                        wprs_theme::classic::post::the_post_thumbnail_url_for(ctx, pid, &size)
                            .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::String(out)
                }
                "get_the_post_thumbnail_caption" => {
                    let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    let cap =
                        wprs_theme::classic::post::get_the_post_thumbnail_caption_for(ctx, pid)
                            .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::String(cap)
                }
                "the_post_thumbnail_caption" => {
                    let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    let cap = wprs_theme::classic::post::the_post_thumbnail_caption_for(ctx, pid)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::String(cap)
                }
                "update_post_thumbnail_cache" => {
                    let ids: Vec<i64> = args
                        .get(1)
                        .and_then(Json::as_array)
                        .map(|a| a.iter().filter_map(Json::as_i64).collect())
                        .unwrap_or_default();
                    let _ = wprs_theme::classic::post::update_post_thumbnail_cache(ctx, &ids)
                        .map_err(|_| wprs_query::QueryError::Database)?;
                    Value::Bool(true)
                }
                _ => Value::Null,
            }
        }
        "network_query_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            let prefix = wprs_query::QueryContext::table_prefix(ctx);
            let site_table = format!("{prefix}site");
            match op {
                "query" => {
                    let qv = arg(1);
                    let mut q = wprs_query::wp_network_query::NetworkQuery::new(ctx, None)?;
                    let ret = q.query(ctx, &qv)?;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"return".to_vec()), ret);
                    out.insert(Key::from_bytes(b"networks".to_vec()), q.networks);
                    out.insert(
                        Key::from_bytes(b"found_networks".to_vec()),
                        Value::Int(q.found_networks),
                    );
                    out.insert(
                        Key::from_bytes(b"max_num_pages".to_vec()),
                        Value::Int(q.max_num_pages),
                    );
                    Value::Array(out)
                }
                "parse_order" => {
                    let mut out = PhpArray::new();
                    if let Value::Array(arr) = arg(1) {
                        for (i, (_, v)) in arr.iter().enumerate() {
                            out.insert(
                                Key::Int(i as i64),
                                Value::String(
                                    wprs_query::wp_network_query::NetworkQuery::parse_order(Some(
                                        v,
                                    ))
                                    .into_bytes(),
                                ),
                            );
                        }
                    }
                    Value::Array(out)
                }
                "parse_orderby" => {
                    let q = wprs_query::wp_network_query::NetworkQuery::new(ctx, None)?;
                    let mut out = PhpArray::new();
                    if let Value::Array(arr) = arg(1) {
                        for (i, (_, v)) in arr.iter().enumerate() {
                            let s = String::from_utf8_lossy(&v.to_string_bytes()).into_owned();
                            let val = match q.parse_orderby(&site_table, &s) {
                                Some(sql) => Value::String(sql.into_bytes()),
                                None => Value::Bool(false),
                            };
                            out.insert(Key::Int(i as i64), val);
                        }
                    }
                    Value::Array(out)
                }
                "get_search_sql" => {
                    let search = String::from_utf8_lossy(&bytes_arg(args, 1, "")).into_owned();
                    let cols: Vec<String> = args
                        .get(2)
                        .and_then(Json::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Json::as_str)
                                .map(|c| format!("{site_table}.{c}"))
                                .collect()
                        })
                        .unwrap_or_default();
                    Value::String(
                        wprs_query::wp_network_query::NetworkQuery::get_search_sql(&search, &cols)
                            .into_bytes(),
                    )
                }
                _ => Value::Null,
            }
        }
        "site_query_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            let prefix = wprs_query::QueryContext::table_prefix(ctx);
            let blogs_table = format!("{prefix}blogs");
            match op {
                "query" => {
                    ctx.cache = Default::default();
                    let qv = arg(1);
                    let mut q = wprs_query::wp_site_query::SiteQuery::new(ctx, None)?;
                    let ret = q.query(ctx, &qv)?;
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"return".to_vec()), ret);
                    out.insert(Key::from_bytes(b"sites".to_vec()), q.sites);
                    out.insert(
                        Key::from_bytes(b"found_sites".to_vec()),
                        Value::Int(q.found_sites),
                    );
                    out.insert(
                        Key::from_bytes(b"max_num_pages".to_vec()),
                        Value::Int(q.max_num_pages),
                    );
                    Value::Array(out)
                }
                "parse_order" => {
                    let mut out = PhpArray::new();
                    if let Value::Array(arr) = arg(1) {
                        for (i, (_, v)) in arr.iter().enumerate() {
                            out.insert(
                                Key::Int(i as i64),
                                Value::String(
                                    wprs_query::wp_site_query::SiteQuery::parse_order(Some(v))
                                        .into_bytes(),
                                ),
                            );
                        }
                    }
                    Value::Array(out)
                }
                "parse_orderby" => {
                    let q = wprs_query::wp_site_query::SiteQuery::new(ctx, None)?;
                    let mut out = PhpArray::new();
                    if let Value::Array(arr) = arg(1) {
                        for (i, (_, v)) in arr.iter().enumerate() {
                            let s = String::from_utf8_lossy(&v.to_string_bytes()).into_owned();
                            let val = match q.parse_orderby(&blogs_table, &s) {
                                Some(sql) => Value::String(sql.into_bytes()),
                                None => Value::Bool(false),
                            };
                            out.insert(Key::Int(i as i64), val);
                        }
                    }
                    Value::Array(out)
                }
                "get_search_sql" => {
                    let search = String::from_utf8_lossy(&bytes_arg(args, 1, "")).into_owned();
                    let cols: Vec<String> = args
                        .get(2)
                        .and_then(Json::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Json::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    Value::String(
                        wprs_query::wp_site_query::SiteQuery::get_search_sql(&search, &cols)
                            .into_bytes(),
                    )
                }
                _ => Value::Null,
            }
        }
        "wp_site_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            ctx.cache = Default::default();
            match op {
                "get_instance" => {
                    let sid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    match wprs_query::wp_site::WpSite::get_instance(ctx, sid)? {
                        Some(s) => Value::Array(s.to_array()),
                        None => Value::Bool(false),
                    }
                }
                "props" => {
                    let input = match arg(1) {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    let mut s = wprs_query::wp_site::WpSite::new(&input);
                    s.set_prop("id", Value::String(b"7".to_vec()));
                    s.set_prop("network_id", Value::String(b"2".to_vec()));
                    s.set_prop("custom_field", Value::String(b"hello".to_vec()));
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"id".to_vec()), s.get_prop(ctx, "id")?);
                    out.insert(
                        Key::from_bytes(b"network_id".to_vec()),
                        s.get_prop(ctx, "network_id")?,
                    );
                    out.insert(
                        Key::from_bytes(b"blogname".to_vec()),
                        s.get_prop(ctx, "blogname")?,
                    );
                    out.insert(
                        Key::from_bytes(b"isset_id".to_vec()),
                        Value::Bool(s.isset_prop(ctx, "id")?),
                    );
                    out.insert(
                        Key::from_bytes(b"isset_network_id".to_vec()),
                        Value::Bool(s.isset_prop(ctx, "network_id")?),
                    );
                    out.insert(
                        Key::from_bytes(b"isset_blogname".to_vec()),
                        Value::Bool(s.isset_prop(ctx, "blogname")?),
                    );
                    out.insert(
                        Key::from_bytes(b"isset_custom".to_vec()),
                        Value::Bool(
                            s.props
                                .get(&Key::from_bytes(b"custom_field".to_vec()))
                                .is_some(),
                        ),
                    );
                    out.insert(
                        Key::from_bytes(b"isset_missing".to_vec()),
                        Value::Bool(s.isset_prop(ctx, "missing_prop")?),
                    );
                    out.insert(
                        Key::from_bytes(b"array".to_vec()),
                        Value::Array(s.to_array()),
                    );
                    Value::Array(out)
                }
                "get_details" => {
                    let sid = args.get(1).and_then(Json::as_i64).unwrap_or(1);
                    match wprs_query::wp_site::WpSite::get_instance(ctx, sid)? {
                        Some(s) => Value::Array(s.get_details(ctx)?),
                        None => Value::Bool(false),
                    }
                }
                _ => Value::Null,
            }
        }
        "wp_network_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            ctx.cache = Default::default();
            match op {
                "get_instance" => {
                    let nid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    match wprs_query::wp_network::WpNetwork::get_instance(ctx, nid)? {
                        Some(n) => Value::Array(n.to_summary()),
                        None => Value::Bool(false),
                    }
                }
                "props" => {
                    let input = match arg(1) {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    let mut n = wprs_query::wp_network::WpNetwork::new(ctx, &input)?;
                    n.set_prop("id", Value::Int(5));
                    n.set_prop("site_id", Value::Int(42));
                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"id".to_vec()), n.get_prop(ctx, "id")?);
                    out.insert(
                        Key::from_bytes(b"blog_id".to_vec()),
                        n.get_prop(ctx, "blog_id")?,
                    );
                    out.insert(
                        Key::from_bytes(b"site_id".to_vec()),
                        n.get_prop(ctx, "site_id")?,
                    );
                    out.insert(
                        Key::from_bytes(b"domain".to_vec()),
                        n.get_prop(ctx, "domain")?,
                    );
                    out.insert(Key::from_bytes(b"path".to_vec()), n.get_prop(ctx, "path")?);
                    out.insert(
                        Key::from_bytes(b"cookie_domain".to_vec()),
                        n.get_prop(ctx, "cookie_domain")?,
                    );
                    out.insert(
                        Key::from_bytes(b"site_name".to_vec()),
                        n.get_prop(ctx, "site_name")?,
                    );
                    out.insert(
                        Key::from_bytes(b"isset_id".to_vec()),
                        Value::Bool(n.isset_prop("id")),
                    );
                    out.insert(
                        Key::from_bytes(b"isset_blog_id".to_vec()),
                        Value::Bool(n.isset_prop("blog_id")),
                    );
                    out.insert(
                        Key::from_bytes(b"isset_site_id".to_vec()),
                        Value::Bool(n.isset_prop("site_id")),
                    );
                    out.insert(
                        Key::from_bytes(b"isset_missing".to_vec()),
                        Value::Bool(n.isset_prop("nope")),
                    );
                    Value::Array(out)
                }
                "get_main_site_id" => {
                    let input = match arg(1) {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    let mut n = wprs_query::wp_network::WpNetwork::new(ctx, &input)?;
                    Value::Int(n.get_main_site_id(ctx)?)
                }
                "get_by_path" => {
                    let domain = String::from_utf8_lossy(&bytes_arg(args, 1, "")).into_owned();
                    let path = String::from_utf8_lossy(&bytes_arg(args, 2, "")).into_owned();
                    let segs = args.get(3).and_then(Json::as_i64);
                    wprs_query::wp_network::WpNetwork::get_by_path(ctx, &domain, &path, segs)?
                }
                _ => Value::Null,
            }
        }
        "post_type_rest_op" => {
            let name = bytes_arg(args, 0, "");
            let mut state = wprs_model::post_type_api::PostTypeState::new(false, b"");
            wprs_model::post_type_api::create_initial_post_types(ctx, &mut state, false);
            if let Some(pt) = state.types.get(&name).cloned() {
                let mut pt = pt;
                let mut out = PhpArray::new();
                out.insert(
                    Key::from_bytes(b"rest".to_vec()),
                    pt.get_rest_controller()
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                );
                out.insert(
                    Key::from_bytes(b"revisions".to_vec()),
                    pt.get_revisions_rest_controller(&state.supports)
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                );
                out.insert(
                    Key::from_bytes(b"autosave".to_vec()),
                    pt.get_autosave_rest_controller(&state.supports)
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                );
                Value::Array(out)
            } else {
                Value::Null
            }
        }
        "revision_extra_op" => {
            let op = args.first().and_then(Json::as_str).unwrap_or("");
            match op {
                "_show_post_preview" => {
                    let prev_uid = ctx.current_user;
                    ctx.current_user =
                        args.get(1).and_then(Json::as_i64).unwrap_or(0).max(0) as u64;
                    let pid = args.get(2).and_then(Json::as_i64).unwrap_or(0);
                    let mode = args.get(3).and_then(Json::as_str).unwrap_or("missing");
                    let res = match mode {
                        "valid" => {
                            let action = Value::String(format!("post_preview_{pid}").into_bytes());
                            let nonce = wprs_auth::cookie::wp_create_nonce(
                                ctx,
                                &action,
                                ctx.current_user,
                                b"",
                            )
                            .map_err(|_| wprs_query::QueryError::Database)?;
                            wprs_rest::revisions_api::_show_post_preview(
                                ctx,
                                Some(pid),
                                Some(&nonce),
                            )
                        }
                        "bad" => wprs_rest::revisions_api::_show_post_preview(
                            ctx,
                            Some(pid),
                            Some(b"badnonce"),
                        ),
                        _ => wprs_rest::revisions_api::_show_post_preview(ctx, None, None),
                    };
                    ctx.current_user = prev_uid;
                    let mut out = PhpArray::new();
                    match res {
                        Ok(has) => {
                            out.insert(Key::from_bytes(b"ok".to_vec()), Value::Bool(true));
                            out.insert(Key::from_bytes(b"has_filter".to_vec()), Value::Bool(has));
                        }
                        Err(_) => {
                            out.insert(Key::from_bytes(b"ok".to_vec()), Value::Bool(false));
                            out.insert(Key::from_bytes(b"died".to_vec()), Value::Bool(true));
                        }
                    }
                    Value::Array(out)
                }
                "prune" => {
                    let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
                    let keep = args.get(2).and_then(Json::as_i64).unwrap_or(1);
                    let _ = wprs_rest::revisions_api::wp_save_post_revision_prune(ctx, pid, keep)
                        .map_err(rest)?;
                    let prefix = wprs_query::QueryContext::table_prefix(ctx);
                    let rows = wprs_query::QueryContext::query_column(
                        ctx,
                        &format!(
                            "SELECT ID FROM {prefix}posts WHERE post_parent = {pid} AND post_type = 'revision' AND post_status = 'inherit'"
                        ),
                    )?;
                    Value::Int(rows.len() as i64)
                }
                _ => Value::Null,
            }
        }
        "_set_preview" => {
            let pid = args.first().and_then(Json::as_i64).unwrap_or(0);
            match wprs_rest::revisions_api::_set_preview(ctx, pid).map_err(rest)? {
                Value::Object { properties, .. } => {
                    let mut out = PhpArray::new();
                    for k in ["ID", "post_title", "post_content", "post_excerpt"] {
                        let key = Key::from_bytes(k.as_bytes().to_vec());
                        if let Some(v) = properties.get(&key) {
                            out.insert(
                                key,
                                if k == "ID" {
                                    Value::Int(v.to_int())
                                } else {
                                    v.clone()
                                },
                            );
                        }
                    }
                    Value::Array(out)
                }
                other => other,
            }
        }
        "_wp_get_current_user" => {
            let state = match args.first().and_then(|v| v["kind"].as_str()) {
                Some("user") => {
                    crate::user_auth::CurrentUser::User(args[0]["id"].as_i64().unwrap_or(0))
                }
                Some("object") => {
                    crate::user_auth::CurrentUser::Object(args[0]["id"].as_i64().unwrap_or(0))
                }
                Some("junk") => crate::user_auth::CurrentUser::Junk,
                _ => crate::user_auth::CurrentUser::Unset,
            };
            let auth = cookie_arg(ctx, args.get(1), "auth")?;
            let logged_in = cookie_arg(ctx, args.get(2), "logged_in")?;
            crate::user_auth::_wp_get_current_user(ctx, &state, &auth, &logged_in)
                .map_err(|_| wprs_query::QueryError::Database)?
        }
        "seed_app_passwords" => {
            let id = login_to_id(ctx, args.first(), id)?;
            let now = wprs_auth::cookie::AuthContext::now(ctx);
            let mut items = PhpArray::new();
            for (i, item) in args
                .get(1)
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                let text = |name: &str| {
                    Value::String(item[name].as_str().unwrap_or_default().as_bytes().to_vec())
                };
                let mut row = PhpArray::new();
                row.insert(Key::from_bytes(b"uuid".to_vec()), text("uuid"));
                row.insert(
                    Key::from_bytes(b"app_id".to_vec()),
                    Value::String(Vec::new()),
                );
                row.insert(Key::from_bytes(b"name".to_vec()), text("name"));
                row.insert(
                    Key::from_bytes(b"password".to_vec()),
                    Value::String(wprs_auth::fast_hash::wp_fast_hash(
                        item["raw"].as_str().unwrap_or_default().as_bytes(),
                    )),
                );
                row.insert(
                    Key::from_bytes(b"created".to_vec()),
                    Value::Int(1_700_000_000),
                );
                row.insert(
                    Key::from_bytes(b"last_used".to_vec()),
                    item["age"]
                        .as_i64()
                        .map_or(Value::Null, |age| Value::Int(now - age)),
                );
                row.insert(Key::from_bytes(b"last_ip".to_vec()), Value::Null);
                items.insert(Key::Int(i as i64), Value::Array(row));
            }
            wprs_model::meta::update(
                ctx,
                wprs_model::meta::MetaType::User,
                u64::try_from(id).unwrap_or(0),
                b"_application_passwords",
                Value::Array(items),
            )
            .map_err(|_| wprs_query::QueryError::Database)?;
            Value::Null
        }
        "app_password_state" => {
            use wprs_query::QueryContext;
            let id = login_to_id(ctx, args.first(), id)?;
            let prefix = ctx.table_prefix();
            let rows = ctx.query_column(&format!(
                "SELECT meta_value FROM {prefix}usermeta WHERE user_id = {id} AND meta_key = '_application_passwords' ORDER BY umeta_id ASC LIMIT 1"
            ))?;
            let now = wprs_auth::cookie::AuthContext::now(ctx);
            let mut out = PhpArray::new();
            if let Some(Value::Array(list)) = rows.first().map(|v| wprs_php::decode_stored(v)) {
                for (i, (_, item)) in list.iter().enumerate() {
                    let Value::Array(item) = item else { continue };
                    let get = |name: &str| {
                        item.get(&Key::from_bytes(name.as_bytes().to_vec()))
                            .cloned()
                            .unwrap_or(Value::Null)
                    };
                    let last_used = match get("last_used") {
                        Value::Null => Value::Null,
                        other => {
                            let age = now - other.to_int();
                            let label = if age < 10 {
                                Some("now")
                            } else if (age - 100).abs() < 10 {
                                Some("age100")
                            } else if (age - 200_000).abs() < 10 {
                                Some("age200000")
                            } else {
                                None
                            };
                            label.map_or(other, |l| Value::String(l.as_bytes().to_vec()))
                        }
                    };
                    let mut row = PhpArray::new();
                    row.insert(Key::Int(0), get("uuid"));
                    row.insert(Key::Int(1), last_used);
                    row.insert(Key::Int(2), get("last_ip"));
                    out.insert(Key::Int(i as i64), Value::Array(row));
                }
            }
            Value::Array(out)
        }
        "wp_authenticate_application_password" => {
            ctx.request_ip = Some("10.0.0.9".to_owned());
            crate::user_auth::wp_authenticate_application_password(
                ctx,
                &user_arg(args.first()),
                &bytes_arg(args, 1, ""),
                &bytes_arg(args, 2, ""),
            )
            .map_err(|_| wprs_query::QueryError::Database)?
        }
        "wp_validate_application_password" => {
            ctx.request_ip = Some("10.0.0.9".to_owned());
            let opt = |i: usize| match args.get(i) {
                Some(Json::String(text)) => Some(text.as_bytes().to_vec()),
                _ => None,
            };
            crate::user_auth::wp_validate_application_password(
                ctx,
                arg(0),
                opt(1).as_deref(),
                opt(2).as_deref(),
            )
            .map_err(|_| wprs_query::QueryError::Database)?
        }
        "wp_authenticate_cookie" => {
            let user = user_arg(args.first());
            let cookie = cookie_arg(ctx, args.get(3), "auth")?;
            crate::user_auth::wp_authenticate_cookie(
                ctx,
                &user,
                &bytes_arg(args, 1, ""),
                &bytes_arg(args, 2, ""),
                &cookie,
            )
            .map_err(|_| wprs_query::QueryError::Database)?
        }
        "wp_authenticate_username_password" | "wp_authenticate_email_password" => {
            let user = user_arg(args.first());
            let login = bytes_arg(args, 1, "");
            let password = bytes_arg(args, 2, "");
            let result = if name == "wp_authenticate_email_password" {
                crate::user_auth::wp_authenticate_email_password(ctx, &user, &login, &password)
            } else {
                crate::user_auth::wp_authenticate_username_password(ctx, &user, &login, &password)
            };
            result.map_err(|_| wprs_query::QueryError::Database)?
        }
        "sanitize_user_field" => crate::user_auth::sanitize_user_field(
            ctx,
            &bytes_arg(args, 0, ""),
            arg(1),
            &arg(2),
            &bytes_arg(args, 3, ""),
        )
        .map_err(|_| wprs_query::QueryError::Unsupported("sanitize_user_field"))?,
        "setup_userdata" => crate::user_auth::setup_userdata(ctx, arg(0).to_int())
            .map_err(|_| wprs_query::QueryError::Database)?,
        "wp_get_all_sessions"
        | "wp_destroy_current_session"
        | "wp_destroy_other_sessions"
        | "wp_destroy_all_sessions" => {
            let token = bytes_arg(args, 1, "");
            let db = |_: Box<dyn std::error::Error>| wprs_query::QueryError::Database;
            match name {
                "wp_get_all_sessions" => {
                    crate::user_auth::wp_get_all_sessions(ctx, id).map_err(db)?
                }
                "wp_destroy_current_session" => {
                    crate::user_auth::wp_destroy_current_session(ctx, id, &token).map_err(db)?;
                    Value::Null
                }
                "wp_destroy_other_sessions" => {
                    crate::user_auth::wp_destroy_other_sessions(ctx, id, &token).map_err(db)?;
                    Value::Null
                }
                _ => {
                    crate::user_auth::wp_destroy_all_sessions(ctx, id).map_err(db)?;
                    Value::Null
                }
            }
        }
        "set_activation_key" => {
            // users.user_activation_key = ( now - age ) . ':' . wp_fast_hash( key )
            use wprs_db::Field;
            use wprs_model::RowContext;
            let key = bytes_arg(args, 1, "");
            let age = args.get(2).and_then(Json::as_i64).unwrap_or(0);
            let now = wprs_auth::cookie::AuthContext::now(ctx);
            let stored = if args.get(3).and_then(Json::as_str) == Some("raw") {
                key
            } else {
                [
                    (now - age).to_string().into_bytes(),
                    b":".to_vec(),
                    wprs_auth::fast_hash::wp_fast_hash(&key),
                ]
                .concat()
            };
            ctx.update_rows(
                "users",
                &[("user_activation_key", Field::Text(stored))],
                &[("ID", Field::Int(id))],
            )
            .map_err(|_| wprs_query::QueryError::Database)?;
            Value::Null
        }
        "check_password_reset_key" => crate::user_auth::check_password_reset_key(
            ctx,
            &bytes_arg(args, 0, ""),
            &bytes_arg(args, 1, ""),
        )
        .map_err(|_| wprs_query::QueryError::Database)?,
        "password_reset_roundtrip" => {
            // get_password_reset_key() then check_password_reset_key() with it.
            let user_login = ctx_login(ctx, id);
            match crate::user_auth::get_password_reset_key(ctx, id)
                .map_err(|_| wprs_query::QueryError::Database)?
            {
                Value::String(key) => {
                    let checked =
                        crate::user_auth::check_password_reset_key(ctx, &key, &user_login)
                            .map_err(|_| wprs_query::QueryError::Database)?;
                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"key_length".to_vec()),
                        Value::Int(key.len() as i64),
                    );
                    out.insert(Key::from_bytes(b"check".to_vec()), checked);
                    Value::Array(out)
                }
                other => other,
            }
        }
        "reset_password" => {
            crate::user_auth::reset_password(ctx, id, &bytes_arg(args, 1, ""))
                .map_err(|_| wprs_query::QueryError::Database)?;
            Value::Null
        }
        "set_request_key" => {
            // posts.post_password = wp_fast_hash( key ); post_modified_gmt = now - age
            use wprs_db::Field;
            use wprs_model::RowContext;
            let age = args.get(2).and_then(Json::as_i64).unwrap_or(0);
            let now = wprs_auth::cookie::AuthContext::now(ctx);
            let stamp = wprs_php::date::gmdate_mysql(now - age);
            let hash = wprs_auth::fast_hash::wp_fast_hash(&bytes_arg(args, 1, ""));
            ctx.update_rows(
                "posts",
                &[
                    ("post_password", Field::Text(hash)),
                    ("post_modified_gmt", Field::text(stamp.as_bytes())),
                    (
                        "post_status",
                        Field::text(bytes_arg(args, 3, "request-pending")),
                    ),
                ],
                &[("ID", Field::Int(id))],
            )
            .map_err(|_| wprs_query::QueryError::Database)?;
            Value::Null
        }
        "wp_validate_user_request_key" => {
            crate::user_auth::wp_validate_user_request_key(ctx, id, &bytes_arg(args, 1, ""))
                .map_err(|_| wprs_query::QueryError::Database)?
        }
        "wp_generate_user_request_key" => {
            let key = crate::user_auth::wp_generate_user_request_key(ctx, id)
                .map_err(|_| wprs_query::QueryError::Database)?;
            let valid =
                crate::user_auth::wp_validate_user_request_key(ctx, id, &key.to_string_bytes())
                    .map_err(|_| wprs_query::QueryError::Database)?;
            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"key_length".to_vec()),
                Value::Int(key.to_string_bytes().len() as i64),
            );
            out.insert(Key::from_bytes(b"valid".to_vec()), valid);
            Value::Array(out)
        }
        "wp_list_users" => {
            let mut list = match arg(0) {
                Value::Array(list) => list,
                _ => PhpArray::new(),
            };
            list.insert(Key::from_bytes(b"echo".to_vec()), Value::Bool(false));
            wprs_rest::user_api::wp_list_users(ctx, &Value::Array(list)).map_err(rest)?
        }
        "_wp_privacy_account_request_confirmed_message" => {
            wprs_rest::user_api::wp_privacy_account_request_confirmed_message(ctx, id)
                .map_err(rest)?
        }
        "_wp_privacy_account_request_confirmed" => {
            wprs_rest::user_api::wp_privacy_account_request_confirmed(ctx, id).map_err(rest)?;
            Value::Null
        }
        "wp_authenticate_spam_check" => crate::user_auth::wp_authenticate_spam_check(&match args
            .first()
            .and_then(|v| v.get("user"))
            .and_then(Json::as_i64)
        {
            Some(id) => crate::user_auth::UserArg::User(id),
            None => crate::user_auth::UserArg::None,
        }),
        "wp_is_application_passwords_supported" => {
            Value::Bool(crate::user_auth::wp_is_application_passwords_supported())
        }
        "wp_is_application_passwords_available" => {
            crate::user_auth::wp_is_application_passwords_available(ctx)
        }
        "wp_check_for_changed_slugs" | "wp_check_for_changed_dates" => {
            let post = Value::from_json(args.get(1).cloned().unwrap_or(Json::Null));
            let before = Value::from_json(args.get(2).cloned().unwrap_or(Json::Null));
            if name == "wp_check_for_changed_slugs" {
                wprs_rest::post_api_writes::wp_check_for_changed_slugs(ctx, id, &post, &before)
            } else {
                wprs_rest::post_api_writes::wp_check_for_changed_dates(ctx, id, &post, &before)
            }
            .map_err(rest)?;
            Value::Null
        }
        "cache_op" => cache_op(ctx, args)?,
        "user_cache_op" => user_cache_op(ctx, args)?,
        "wp_add_trashed_suffix_to_post_name_for_post" => Value::String(
            wprs_rest::post_api_writes::wp_add_trashed_suffix_to_post_name_for_post(ctx, id)
                .map_err(rest)?,
        ),
        "wp_add_trashed_suffix_to_post_name_for_trashed_posts" => {
            wprs_rest::post_api_writes::wp_add_trashed_suffix_to_post_name_for_trashed_posts(
                ctx,
                &bytes_arg(args, 0, ""),
                args.get(1).and_then(Json::as_i64).unwrap_or(0),
            )
            .map_err(rest)?;
            Value::Null
        }
        "cache_users_op" => {
            use wprs_query::QueryContext;
            let ints = |index: usize| -> Vec<i64> {
                args.get(index)
                    .and_then(Json::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Json::as_i64)
                    .collect()
            };
            let (ids, extra, pre) = (ints(0), ints(1), ints(2));
            for id in pre {
                // get_userdata(): WP_User::get_data_by( 'id' ) caches the slug and email too.
                wprs_query::user_functions::get_data_by(ctx, b"id", &Value::Int(id))?;
            }
            wprs_query::cache::cache_users(ctx, &ids)?;
            let prefix = ctx.table_prefix();
            let mut out = PhpArray::new();
            for (i, id) in ids.iter().chain(extra.iter()).enumerate() {
                let row = ctx
                    .query_rows(&format!(
                        "SELECT user_nicename, user_email FROM {prefix}users WHERE ID = {id}"
                    ))?
                    .into_iter()
                    .next();
                let found = |ctx: &mut Ctx, key: Vec<u8>, group: &[u8]| {
                    ctx.cache
                        .get(&Value::String(key), group, false)
                        .map(|l| l.found)
                        .unwrap_or(false)
                };
                let mut item = PhpArray::new();
                item.insert(Key::Int(0), Value::Int(*id));
                item.insert(Key::Int(1), Value::Bool(ctx.cache.has_user(*id)));
                item.insert(
                    Key::Int(2),
                    Value::Bool(ctx.cache.has_meta(wprs_cache::MetaGroup::User, *id)),
                );
                let (slug, email) = match &row {
                    Some(row) => (
                        Some(
                            wprs_query::wp_query::post_field(row, "user_nicename")
                                .unwrap_or_default()
                                .to_vec(),
                        ),
                        Some(
                            wprs_query::wp_query::post_field(row, "user_email")
                                .unwrap_or_default()
                                .to_vec(),
                        ),
                    ),
                    None => (None, None),
                };
                item.insert(
                    Key::Int(3),
                    slug.map_or(Value::Null, |s| Value::Bool(found(ctx, s, b"userslugs"))),
                );
                item.insert(
                    Key::Int(4),
                    match email {
                        Some(e) if !e.is_empty() => Value::Bool(found(ctx, e, b"useremail")),
                        _ => Value::Null,
                    },
                );
                out.insert(Key::Int(i as i64), Value::Array(item));
            }
            Value::Array(out)
        }
        "wp_user_get" => {
            wprs_rest::user_api::wp_user_get(ctx, id, &bytes_arg(args, 1, "")).map_err(rest)?
        }
        "wp_user_isset" => {
            wprs_rest::user_api::wp_user_isset(ctx, id, &bytes_arg(args, 1, "")).map_err(rest)?
        }
        "wp_user_to_array" => wprs_rest::user_api::wp_user_to_array(ctx, id).map_err(rest)?,
        "get_data_by" => {
            let field = bytes_arg(args, 0, "");
            Value::from_bool_or_id(wprs_query::user_functions::get_data_by(
                ctx,
                &field,
                &arg(1),
            )?)
        }
        "get_data_by_user" => {
            use wprs_query::QueryContext;
            let field = bytes_arg(args, 0, "");
            let column = match field.as_slice() {
                b"login" => "user_login",
                b"slug" => "user_nicename",
                b"email" => "user_email",
                _ => "ID",
            };
            let prefix = ctx.table_prefix();
            let uid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let value = ctx
                .query_column(&format!(
                    "SELECT {column} FROM {prefix}users WHERE ID = {uid}"
                ))?
                .into_iter()
                .next()
                .unwrap_or_default();
            let value = match args.get(2).and_then(Json::as_str) {
                Some("upper") => value.to_ascii_uppercase(),
                Some("pad") => [b"  ".as_slice(), &value, b" \t"].concat(),
                Some("html") => [b"<b>".as_slice(), &value, b"</b>"].concat(),
                _ => value,
            };
            Value::from_bool_or_id(wprs_query::user_functions::get_data_by(
                ctx,
                &field,
                &Value::String(value),
            )?)
        }
        "user_caps_op" => {
            use wprs_model::user as wu;
            let which = String::from_utf8_lossy(&bytes_arg(args, 0, "")).into_owned();
            let uid = u64::try_from(args.get(1).and_then(Json::as_i64).unwrap_or(0)).unwrap_or(0);
            let arg = bytes_arg(args, 2, "");
            let grant = args.get(3).and_then(Json::as_bool).unwrap_or(true);
            let done = match which.as_str() {
                "add_role" => wu::add_role(ctx, uid, &arg),
                "remove_role" => wu::remove_role(ctx, uid, &arg),
                "set_role" => wu::set_role(ctx, uid, &arg),
                "add_cap" => wu::add_cap(ctx, uid, &arg, grant),
                "remove_cap" => wu::remove_cap(ctx, uid, &arg),
                _ => wu::remove_all_caps(ctx, uid),
            };
            done.map_err(|_| wprs_query::QueryError::Database)?;
            Value::Null
        }
        "rewrite_method" => {
            // A fresh WP_Rewrite: rewrite_rules() has not set `$matches` yet.
            let mut rw = (*wprs_query::rewrite::Rewrite::load(ctx)?).clone();
            rw.matches = false;
            let name = args.first().and_then(Json::as_str).unwrap_or_default();
            let string = |found: Option<String>| match found {
                Some(text) => Value::String(text.into_bytes()),
                None => Value::Bool(false),
            };
            match name {
                "using_permalinks" => Value::Bool(rw.using_permalinks()),
                "using_index_permalinks" => Value::Bool(rw.using_index_permalinks()),
                "using_mod_rewrite_permalinks" => {
                    Value::Bool(rw.using_permalinks() && !rw.using_index_permalinks())
                }
                "get_date_permastruct" | "get_day_permastruct" => string(rw.date_permastruct()),
                "get_year_permastruct" => string(rw.year_permastruct()),
                "get_month_permastruct" => string(rw.month_permastruct()),
                "get_category_permastruct" => {
                    string(rw.extra_permastruct("category").map(str::to_owned))
                }
                "get_tag_permastruct" => {
                    string(rw.extra_permastruct("post_tag").map(str::to_owned))
                }
                "get_extra_permastruct" => {
                    let wanted = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    string(rw.extra_permastruct(wanted).map(str::to_owned))
                }
                "get_author_permastruct" => string(rw.author_permastruct()),
                "get_search_permastruct" => string(rw.search_permastruct()),
                "get_page_permastruct" => string(rw.page_permastruct()),
                "get_feed_permastruct" => string(rw.feed_permastruct()),
                "get_comment_feed_permastruct" => string(rw.comment_feed_permastruct()),
                "generate_rewrite_rule" => {
                    let structure = args.get(1).and_then(Json::as_str).unwrap_or_default();
                    let walk = args.get(2).and_then(Json::as_bool).unwrap_or(false);
                    wprs_query::rewrite::rules_to_value(
                        &rw.generate_rewrite_rules(structure, 0, false, false, false, walk),
                    )
                }
                "page_rewrite_rules" => {
                    wprs_query::rewrite::rules_to_value(&rw.page_rewrite_rules())
                }
                _ => {
                    return Err(wprs_query::QueryError::Unsupported(
                        "unknown rewrite method",
                    ));
                }
            }
        }
        "rewrite_rules_op" => {
            let rw = wprs_query::rewrite::Rewrite::load(ctx)?;
            let rules = wprs_query::rewrite::rewrite_rules_filtered(ctx, &rw)?;
            wprs_query::rewrite::rules_to_value(&rules)
        }
        "get_pages" => match wprs_query::post_functions::get_pages(ctx, &arg(0))? {
            Value::Array(list) => {
                let mut out = PhpArray::new();
                for (k, v) in list.iter() {
                    let id = match v {
                        Value::Object { properties, .. } => properties
                            .get(&Key::from_bytes(b"ID".to_vec()))
                            .map_or(0, Value::to_int),
                        other => other.to_int(),
                    };
                    out.insert(k.clone(), Value::Int(id));
                }
                Value::Array(out)
            }
            other => other,
        },
        "wp_count_posts" => {
            let mut counts = wprs_rest::post_api_writes::wp_count_posts(
                ctx,
                &bytes_arg(args, 0, ""),
                &bytes_arg(args, 1, ""),
            )
            .map_err(rest)?;
            if args.get(2).and_then(Json::as_bool).unwrap_or(false) {
                counts = wprs_rest::post_api_writes::wp_count_posts(
                    ctx,
                    &bytes_arg(args, 0, ""),
                    &bytes_arg(args, 1, ""),
                )
                .map_err(rest)?;
            }
            match counts {
                Value::Object { properties, .. } => Value::Array(properties),
                other => other,
            }
        }
        "update_post_status" => match wprs_rest::wp_update_post_fields(
            ctx,
            id,
            vec![("post_status", bytes_arg(args, 1, ""))],
        )
        .map_err(rest)?
        {
            Ok(id) => Value::Int(id),
            Err(_) => Value::Bool(false),
        },
        "wp_unique_post_slug" => wprs_rest::wp_unique_post_slug_value(
            ctx,
            &bytes_arg(args, 0, ""),
            args.get(1).and_then(Json::as_i64).unwrap_or(0),
            &bytes_arg(args, 2, ""),
            &bytes_arg(args, 3, ""),
            args.get(4).and_then(Json::as_i64).unwrap_or(0),
        )
        .map_err(rest)?,
        "insert_draft_page" => wprs_rest::wp_insert_draft_page(
            ctx,
            args.first().and_then(Json::as_i64).unwrap_or(0),
            &bytes_arg(args, 1, ""),
            &bytes_arg(args, 2, ""),
        )
        .map_err(rest)?
        .map_or(Value::Bool(false), Value::Int),
        "insert_attachment" => {
            let opt = |i: usize| match args.get(i) {
                Some(Json::String(text)) => Some(text.as_bytes().to_vec()),
                _ => None,
            };
            let fields = wprs_rest::media_writes::AttachmentFields {
                title: opt(0),
                content: opt(1),
                excerpt: opt(2),
                parent: args.get(5).and_then(Json::as_i64),
            };
            let file = String::from_utf8_lossy(&bytes_arg(args, 6, "")).into_owned();
            Value::Int(
                wprs_rest::media_writes::insert_attachment_post(
                    ctx,
                    &fields,
                    &String::from_utf8_lossy(&bytes_arg(args, 3, "")),
                    &bytes_arg(args, 4, ""),
                    std::path::Path::new(&file),
                    std::path::Path::new("/srv/uploads"),
                )
                .map_err(rest)?,
            )
        }
        "wp_post_isset" => {
            if wprs_query::cache::get_post(ctx, id)?.is_none() {
                return Ok(Value::Null);
            }
            Value::Bool(
                wprs_rest::post_api_writes::wp_post_isset(ctx, id, &bytes_arg(args, 1, ""))
                    .map_err(rest)?,
            )
        }
        "count_users" => wprs_rest::user_counts::count_users(
            ctx,
            &bytes_arg(args, 0, "time"),
            &args
                .get(1)
                .map_or(Value::Null, |v| Value::from_json(v.clone())),
        )
        .map_err(rest)?,
        "count_many_users_posts" => wprs_rest::user_counts::count_many_users_posts(
            ctx,
            &arg(0),
            &args.get(1).map_or(Value::String(b"post".to_vec()), |v| {
                Value::from_json(v.clone())
            }),
            &args
                .get(2)
                .map_or(Value::Bool(false), |v| Value::from_json(v.clone())),
        )
        .map_err(rest)?,
        "count_user_posts" => wprs_rest::user_counts::count_user_posts(
            ctx,
            &arg(0),
            &args.get(1).map_or(Value::String(b"post".to_vec()), |v| {
                Value::from_json(v.clone())
            }),
            &args
                .get(2)
                .map_or(Value::Bool(false), |v| Value::from_json(v.clone())),
        )
        .map_err(rest)?,
        "get_posts_by_author_sql" => {
            let types: Vec<Vec<u8>> = match arg(0) {
                Value::Array(list) => list.iter().map(|(_, v)| v.to_string_bytes()).collect(),
                other => vec![other.to_string_bytes()],
            };
            let full = args.get(1).and_then(Json::as_bool).unwrap_or(true);
            let author = args.get(2).and_then(Json::as_i64);
            Value::String(
                wprs_rest::user_counts::get_posts_by_author_sql(
                    ctx,
                    &types,
                    full,
                    author,
                    &args
                        .get(3)
                        .map_or(Value::Bool(false), |v| Value::from_json(v.clone())),
                )
                .map_err(rest)?,
            )
        }
        "trackback_url_list" => {
            let post_id = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            crate::comment_pings::trackback_url_list(ctx, &bytes_arg(args, 0, ""), post_id)
                .map_err(|_| wprs_query::QueryError::Unsupported("trackback_url_list"))?;
            Value::Null
        }
        "wp_post_filter" => {
            let Some(row) = wprs_query::cache::get_post(ctx, id)? else {
                return Ok(Value::Null);
            };
            let filter = bytes_arg(args, 1, "");
            let post = pf::wp_post_value(&row);
            let post = if filter == b"raw" {
                post
            } else {
                wprs_model::post_read::sanitize_post(ctx, post, &filter)
                    .map_err(|_| wprs_query::QueryError::Unsupported("sanitize_post"))?
            };
            let mut vars = pf::post_vars(&post);
            for key in ["ancestors", "page_template", "post_category", "tags_input"] {
                let value = wprs_rest::post_api_writes::wp_post_get(ctx, id, key.as_bytes())
                    .map_err(rest)?;
                vars.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
            }
            Value::Array(vars)
        }
        "wp_post_get" => wprs_rest::post_api_writes::wp_post_get(ctx, id, &bytes_arg(args, 1, ""))
            .map_err(rest)?,
        "wp_post_to_array" => {
            wprs_rest::post_api_writes::wp_post_to_array(ctx, id).map_err(rest)?
        }
        "wp_mime_type_icon" => wprs_rest::query_api::wp_mime_type_icon(
            ctx,
            &arg(0),
            &args.get(1).map_or_else(
                || Value::String(b".png".to_vec()),
                |v| Value::from_json(v.clone()),
            ),
        )
        .map_err(rest)?,
        "wp_get_attachment_thumb_url" => {
            wprs_rest::query_api::wp_get_attachment_thumb_url(ctx, id).map_err(rest)?
        }
        "get_page" => {
            if wprs_query::cache::get_post(ctx, id)?.is_some() {
                Value::Bool(true)
            } else {
                Value::Null
            }
        }
        "is_local_attachment" => Value::Bool(
            wprs_rest::query_api::is_local_attachment(ctx, &bytes_arg(args, 0, ""))
                .map_err(rest)?,
        ),
        "wp_schedule_update_user_counts" => {
            if args.first().and_then(Json::as_bool).unwrap_or(false) {
                wprs_rest::cron_clear_hook(ctx, "wp_update_user_counts").map_err(rest)?;
            }
            let before = matches!(
                wprs_rest::cron_scheduled_events(ctx, "wp_update_user_counts").map_err(rest)?,
                Value::Array(list) if list.iter().next().is_some()
            );
            wprs_rest::wp_schedule_update_user_counts(ctx).map_err(rest)?;
            let events =
                wprs_rest::cron_scheduled_events(ctx, "wp_update_user_counts").map_err(rest)?;
            let mut out = PhpArray::new();
            out.insert(Key::Int(0), Value::Bool(before));
            out.insert(Key::Int(1), events);
            Value::Array(out)
        }
        "cron_events" => {
            wprs_rest::cron_scheduled_events(ctx, &String::from_utf8_lossy(&bytes_arg(args, 0, "")))
                .map_err(rest)?
        }
        "transition_op" => {
            let which = String::from_utf8_lossy(&bytes_arg(args, 0, "")).into_owned();
            let new = bytes_arg(args, 1, "");
            let old = bytes_arg(args, 2, "");
            let post_id = args.get(3).and_then(Json::as_i64).unwrap_or(0);
            let seed: Vec<(Vec<u8>, Vec<u8>)> = args
                .get(4)
                .and_then(|o| o["seed"].as_array())
                .into_iter()
                .flatten()
                .map(|pair| {
                    (
                        pair[0].as_str().unwrap_or_default().as_bytes().to_vec(),
                        pair[1].as_str().unwrap_or_default().as_bytes().to_vec(),
                    )
                })
                .collect();
            for (key, group) in &seed {
                ctx.cache
                    .set(
                        &Value::String(key.clone()),
                        Value::String(b"seed".to_vec()),
                        group,
                        0,
                    )
                    .ok();
            }
            let api = wprs_rest::post_api_writes::wp_transition_hooks;
            api(ctx, &which, &new, &old, post_id).map_err(rest)?;
            let mut out = PhpArray::new();
            for (i, (key, group)) in seed.iter().enumerate() {
                let value = ctx
                    .cache
                    .get(&Value::String(key.clone()), group, false)
                    .map_or(Value::Bool(false), |l| l.value);
                out.insert(Key::Int(i as i64), value);
            }
            Value::Array(out)
        }
        "wp_trash_post_comments" => {
            wprs_rest::post_api_writes::wp_trash_post_comments(ctx, id).map_err(rest)?
        }
        "wp_untrash_post_comments" => {
            wprs_rest::post_api_writes::wp_untrash_post_comments(ctx, id).map_err(rest)?
        }
        "wp_delete_auto_drafts" => {
            wprs_rest::post_api_writes::wp_delete_auto_drafts(ctx).map_err(rest)?;
            Value::Null
        }
        "wp_check_post_hierarchy_for_loops" => Value::Int(
            wprs_rest::post_api_writes::wp_check_post_hierarchy_for_loops(
                ctx,
                arg(0).to_int(),
                arg(1).to_int(),
            )
            .map_err(rest)?,
        ),
        "wp_get_post_terms" => wprs_rest::post_api_writes::wp_get_post_terms(
            ctx,
            &arg(0),
            &bytes_arg(args, 1, "post_tag"),
            &args
                .get(2)
                .map_or(Value::Array(PhpArray::new()), |_| arg(2)),
        )
        .map_err(rest)?,
        "wp_get_post_tags" => wprs_rest::post_api_writes::wp_get_post_tags(
            ctx,
            &arg(0),
            &args
                .get(1)
                .map_or(Value::Array(PhpArray::new()), |_| arg(1)),
        )
        .map_err(rest)?,
        "use_block_editor_for_post_type" => {
            wprs_rest::post_api_writes::use_block_editor_for_post_type(ctx, &arg(0))
        }
        "use_block_editor_for_post" => {
            wprs_rest::post_api_writes::use_block_editor_for_post(ctx, id).map_err(rest)?
        }
        "is_post_embeddable" => {
            wprs_rest::post_api_writes::is_post_embeddable(ctx, id).map_err(rest)?
        }
        "wp_untrash_post_set_previous_status" => {
            wprs_rest::post_api_writes::wp_untrash_post_set_previous_status(&arg(2))
        }
        "get_private_posts_cap_sql" => {
            wprs_rest::post_api_writes::get_private_posts_cap_sql(ctx, &arg(0)).map_err(rest)?
        }
        "sticky_op" => {
            let post_id = arg(1).to_int();
            if bytes_arg(args, 0, "") == b"stick" {
                wprs_rest::post_api_writes::stick_post(ctx, post_id).map_err(rest)?;
            } else {
                wprs_rest::post_api_writes::unstick_post(ctx, post_id).map_err(rest)?;
            }
            wprs_options::get(ctx, "sticky_posts", None)
                .map_err(|_| wprs_query::QueryError::Database)?
        }
        "set_option" => {
            wprs_options::update(
                ctx,
                &String::from_utf8_lossy(&bytes_arg(args, 0, "")),
                arg(1),
                &Value::Null,
            )
            .map_err(|_| wprs_query::QueryError::Database)?;
            Value::Null
        }
        "reset_settings_and_read" => {
            // _reset_front_page_settings_for_post / _reset_privacy_policy_page_for_post, then the options.
            wprs_rest::post_api_writes::reset_front_page_settings_for_post(ctx, id)
                .map_err(rest)?;
            wprs_rest::post_api_writes::reset_privacy_policy_page_for_post(ctx, id)
                .map_err(rest)?;
            let mut out = PhpArray::new();
            for name in [
                "show_on_front",
                "page_on_front",
                "page_for_posts",
                "wp_page_for_privacy_policy",
                "sticky_posts",
            ] {
                let value = wprs_options::get(ctx, name, None)
                    .map_err(|_| wprs_query::QueryError::Database)?;
                out.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
            }
            Value::Array(out)
        }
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
        format!(
            "SELECT * FROM {prefix}comments WHERE comment_post_ID IN ({list}) ORDER BY comment_ID"
        ),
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

fn run(
    database: &Arc<wprs_db::Database>,
    input: &Json,
    secrets: Arc<wprs_auth::cookie::Secrets>,
) -> Result<Json> {
    let mut ctx = Ctx {
        request_uri: b"/".to_vec(),
        secrets,
        ..Ctx::new("GET", Arc::clone(database), database.connection()?)
    };
    // WP-CLI without --user: kses_remove_filters() on init.
    wprs_theme::ThemeContext::theme_state(&mut ctx)
        .features
        .get_mut::<wprs_rest::KsesFiltersRemoved>()
        .0 = true;
    let prefix = database.prefix().to_string();
    let setup = input["setup_rust"]
        .as_array()
        .or_else(|| input["setup"].as_array());
    for statement in setup.into_iter().flatten() {
        let sql = statement
            .as_str()
            .unwrap_or_default()
            .replace("{prefix}", &prefix);
        database.query_rows(&mut ctx.connection, &sql)?;
    }
    if input["queries"].is_array() {
        return Ok(run_queries(&mut ctx, input));
    }
    let mut out = Vec::new();
    for case in input["calls"].as_array().into_iter().flatten() {
        ctx.cache = Default::default();
        let mut registry = wprs_hooks::Registry::<Ctx>::default();
        for (hook, constant) in case["filters"].as_object().into_iter().flatten() {
            let constant = constant_value(constant);
            let (hook, priority) = hook_spec(hook);
            registry.add(
                hook,
                "constant",
                priority,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, _: &[Value]| constant.clone()),
                    accepted_args: 9,
                },
            );
        }
        let counters: Vec<(String, Arc<std::sync::atomic::AtomicUsize>)> = case["counts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .map(|hook| (hook.to_string(), Arc::default()))
            .collect();
        for (hook, count) in &counters {
            let count = Arc::clone(count);
            let (hook_name, priority) = hook_spec(hook);
            registry.add(
                hook_name,
                "count",
                priority,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, args: &[Value]| {
                        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        args.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 9,
                },
            );
        }
        registry.add(
            "wp_trigger_error_always_run",
            "count",
            10,
            wprs_hooks::Callback {
                function: Arc::new(move |_, _: &[Value]| {
                    TRIGGERS.with(|t| t.set(t.get() + 1));
                    Value::Null
                }),
                accepted_args: 9,
            },
        );
        let name = case["fn"].as_str().unwrap_or_default();
        let capture_mail = matches!(
            name,
            "wp_send_user_request"
                | "_wp_privacy_send_request_confirmation_notification"
                | "_wp_privacy_send_erasure_fulfillment_notification"
        );
        let skip_mail = matches!(name, "register_new_user" | "retrieve_password");
        let captured_mail: Arc<std::sync::Mutex<Option<Value>>> =
            Arc::new(std::sync::Mutex::new(None));
        if skip_mail {
            registry.add(
                "pre_wp_mail",
                "skip",
                99,
                wprs_hooks::Callback {
                    function: Arc::new(|_, _: &[Value]| Value::Bool(true)),
                    accepted_args: 2,
                },
            );
        }
        if capture_mail {
            let slot = Arc::clone(&captured_mail);
            registry.add(
                "pre_wp_mail",
                "capture",
                99,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, args: &[Value]| {
                        if let Some(Value::Array(atts)) = args.get(1) {
                            let get = |k: &str| {
                                atts.get(&Key::from_bytes(k.as_bytes().to_vec()))
                                    .cloned()
                                    .unwrap_or_else(|| Value::String(Vec::new()))
                            };
                            let msg = mask_confirm_key(&get("message").to_string_bytes());
                            let mut out = PhpArray::new();
                            out.insert(Key::from_bytes(b"to".to_vec()), get("to"));
                            out.insert(Key::from_bytes(b"subject".to_vec()), get("subject"));
                            out.insert(Key::from_bytes(b"message".to_vec()), Value::String(msg));
                            out.insert(Key::from_bytes(b"headers".to_vec()), get("headers"));
                            if let Ok(mut guard) = slot.lock() {
                                *guard = Some(Value::Array(out));
                            }
                        }
                        Value::Bool(true)
                    }),
                    accepted_args: 2,
                },
            );
        }
        ctx.hooks = wprs_hooks::Hooks::new(Arc::new(registry));
        let args: Vec<Json> = case["args"].as_array().cloned().unwrap_or_default();
        let ids: Option<Vec<i64>> = case["ids"]
            .as_array()
            .map(|list| list.iter().filter_map(Json::as_i64).collect());
        let mut row = match call(&mut ctx, name, &args) {
            Ok(value) => {
                let value = if capture_mail {
                    let sent = captured_mail
                        .lock()
                        .ok()
                        .and_then(|mut g| g.take())
                        .unwrap_or(Value::Null);
                    let mut pair = PhpArray::new();
                    pair.insert(Key::Int(0), value);
                    pair.insert(Key::Int(1), sent);
                    Value::Array(pair)
                } else {
                    value
                };
                json!({ "value": crate::url_vectors::transport(&plain(&value)) })
            }
            Err(wprs_query::QueryError::Unsupported(why)) => {
                json!({ "refused": why })
            }
            Err(wprs_query::QueryError::Database) => json!({ "error": "database error" }),
            Err(error) => json!({ "error": error.to_string() }),
        };
        if !counters.is_empty() {
            let mut map = serde_json::Map::new();
            for (hook, count) in &counters {
                map.insert(
                    hook.clone(),
                    json!(count.load(std::sync::atomic::Ordering::SeqCst)),
                );
            }
            row["counts"] = Json::Object(map);
        }
        if let Some(ids) = ids {
            row["dump"] = dump(&mut ctx, &ids);
        }
        if case["dump_result"].as_bool().unwrap_or(false)
            && let Some(id) = row["value"].as_i64()
        {
            row["dump"] = dump(&mut ctx, &[id]);
        }
        if let Some(uids) = case["uids"].as_array() {
            let uids: Vec<i64> = uids.iter().filter_map(Json::as_i64).collect();
            row["dump"] = dump_users(&mut ctx, &uids);
        }
        out.push(row);
    }
    let _ = pf::wp_post_value;
    Ok(Json::Array(out))
}

/// `{ vars, main, calls }`: build the query, then call the template tags.
fn run_queries(ctx: &mut Ctx, input: &Json) -> Json {
    use wprs_query::query_tags as tags;
    let mut out = Vec::new();
    for case in input["queries"].as_array().into_iter().flatten() {
        ctx.cache = Default::default();
        let mut registry = wprs_hooks::Registry::<Ctx>::default();
        for (hook, constant) in case["filters"].as_object().into_iter().flatten() {
            let constant = constant_value(constant);
            let (hook, priority) = hook_spec(hook);
            registry.add(
                hook,
                "constant",
                priority,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, _: &[Value]| constant.clone()),
                    accepted_args: 9,
                },
            );
        }
        // `counts`: hooks whose firings the case counts, as `hook_counts` reports.
        let counters: Vec<(String, Arc<std::sync::atomic::AtomicUsize>)> = case["counts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .map(|hook| (hook.to_string(), Arc::default()))
            .collect();
        for (hook, count) in &counters {
            let count = Arc::clone(count);
            let (hook_name, priority) = hook_spec(hook);
            registry.add(
                hook_name,
                "count",
                priority,
                wprs_hooks::Callback {
                    function: Arc::new(move |_, args: &[Value]| {
                        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        args.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 9,
                },
            );
        }
        ctx.hooks = wprs_hooks::Hooks::new(Arc::new(registry));
        ctx.current_user = case["user_id"].as_u64().unwrap_or(0);
        let vars = match Value::from_json(case["vars"].clone()) {
            Value::Array(vars) => vars,
            _ => PhpArray::new(),
        };
        let mut query = if case["main"].as_bool().unwrap_or(true) {
            wprs_query::wp_query::WpQuery::new_main(false)
        } else {
            wprs_query::wp_query::WpQuery::default()
        };
        // WP_Query::__construct() runs the query only for a non-empty argument.
        let snapshot = case["snapshot"].as_bool().unwrap_or(false);
        let mut state = wprs_query::loop_state::LoopState::default();
        let mut data = wprs_query::loop_state::Postdata::default();
        let mut global_comment: Option<i64> = None;
        let built = if vars.is_empty() {
            Ok(())
        } else {
            query.query(ctx, vars)
        };
        let mut results = Vec::new();
        for call in case["calls"].as_array().into_iter().flatten() {
            let name = call["fn"].as_str().unwrap_or_default();
            let args: Vec<Value> = call["args"]
                .as_array()
                .map(|list| list.iter().map(|v| Value::from_json(v.clone())).collect())
                .unwrap_or_default();
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::String(Vec::new()));
            if let Err(error) = &built {
                results.push(match error {
                    wprs_query::QueryError::Database => json!("database error"),
                    other => json!({ "refused": other.to_string() }),
                });
                continue;
            }
            use wprs_query::loop_state as lp;
            let value: std::result::Result<Value, wprs_query::QueryError> = match name {
                "query_posts" => {
                    // $GLOBALS['wp_query'] = new WP_Query(); ->query( $query )
                    query = wprs_query::wp_query::WpQuery::default();
                    state = lp::LoopState::default();
                    let vars = match arg(0) {
                        Value::Array(vars) => vars,
                        _ => PhpArray::new(),
                    };
                    query.query(ctx, vars).map(|()| {
                        let mut list = PhpArray::new();
                        for (i, row) in query.posts.iter().enumerate() {
                            list.insert(
                                Key::Int(i as i64),
                                Value::Int(wprs_query::wp_query::post_id(row)),
                            );
                        }
                        Value::Array(list)
                    })
                }
                "have_comments" => Ok(Value::Bool(lp::have_comments(&query, &mut state))),
                "rewind_comments" => {
                    lp::rewind_comments(&query, &mut state);
                    Ok(Value::Null)
                }
                "next_comment" => {
                    Ok(lp::next_comment(&query, &mut state).map_or(Value::Null, Value::Int))
                }
                "the_comment" => {
                    lp::the_comment(ctx, &query, &mut state, &mut global_comment);
                    Ok(Value::Null)
                }
                "have_posts" => Ok(Value::Bool(lp::have_posts(ctx, &query, &mut state))),
                "in_the_loop" => Ok(Value::Bool(state.in_the_loop)),
                "rewind_posts" => {
                    lp::rewind_posts(&query, &mut state);
                    Ok(Value::Null)
                }
                "the_post" => {
                    lp::the_post(ctx, &query, &mut state, &mut data).map(|()| Value::Null)
                }
                "next_post" => Ok(
                    lp::next_post(&query, &mut state).map_or(Value::Null, |row| {
                        identify(wprs_query::post_functions::wp_post_value(&row))
                    }),
                ),
                "wp_reset_postdata" | "wp_reset_query" => {
                    lp::reset_postdata(ctx, &query, &state, &mut data).map(|()| Value::Null)
                }
                "setup_postdata" | "generate_postdata" => {
                    let id = arg(0).to_int();
                    match wprs_query::cache::get_post(ctx, id) {
                        Ok(Some(row)) if name == "setup_postdata" => {
                            data.post = data.post.clone();
                            lp::setup_postdata(ctx, &query, &mut data, &row).map(Value::Bool)
                        }
                        Ok(Some(row)) => {
                            lp::generate_postdata(ctx, &query, &row).map(|d| elements(&d))
                        }
                        Ok(None) => Ok(Value::Bool(false)),
                        Err(error) => Err(error),
                    }
                }
                "is_single" => tags::is_single(ctx, &query, &arg(0)).map(Value::Bool),
                "is_page" => tags::is_page(ctx, &query, &arg(0)).map(Value::Bool),
                "is_attachment" => tags::is_attachment(ctx, &query, &arg(0)).map(Value::Bool),
                "is_author" => tags::is_author(ctx, &query, &arg(0)).map(Value::Bool),
                "is_category" => tags::is_category(ctx, &query, &arg(0)).map(Value::Bool),
                "is_tag" => tags::is_tag(ctx, &query, &arg(0)).map(Value::Bool),
                "is_tax" => tags::is_tax(ctx, &query, &arg(0), &arg(1)).map(Value::Bool),
                "is_post_type_archive" => {
                    Ok(Value::Bool(tags::is_post_type_archive(&query, &arg(0))))
                }
                "is_singular" => tags::is_singular(ctx, &query, &arg(0)).map(Value::Bool),
                "is_feed" => Ok(Value::Bool(tags::is_feed(&query, &arg(0)))),
                "hook_counts" => {
                    let mut counts = PhpArray::new();
                    for (hook, count) in &counters {
                        counts.insert(
                            wprs_php::Key::from_bytes(hook.as_bytes().to_vec()),
                            Value::Int(count.load(std::sync::atomic::Ordering::SeqCst) as i64),
                        );
                    }
                    Ok(Value::Array(counts))
                }
                "is_main_query" => Ok(Value::Bool(tags::is_main_query(&query))),
                "get_query_var" => Ok(tags::get_query_var(
                    &query,
                    &arg(0),
                    &args.get(1).cloned().unwrap_or(Value::String(Vec::new())),
                )),
                "set_query_var" => {
                    tags::set_query_var(&mut query, &arg(0), arg(1));
                    Ok(Value::Null)
                }
                "get_the_ID" => Ok(wprs_query::post_template::get_the_id(data.post.as_ref())),
                "has_excerpt" => {
                    wprs_query::post_template::has_excerpt(ctx, &arg(0), data.post.as_ref())
                        .map(Value::Bool)
                }
                "get_post_parent" => {
                    wprs_query::post_template::get_post_parent(ctx, &arg(0), data.post.as_ref())
                        .map(|p| {
                            p.map_or(Value::Null, |row| {
                                Value::Int(wprs_query::wp_query::post_id(&row))
                            })
                        })
                }
                "has_post_parent" => {
                    wprs_query::post_template::has_post_parent(ctx, &arg(0), data.post.as_ref())
                        .map(Value::Bool)
                }
                "get_page_template_slug" => wprs_query::post_template::get_page_template_slug(
                    ctx,
                    &arg(0),
                    data.post.as_ref(),
                ),
                "is_page_template" => {
                    wprs_query::post_template::is_page_template(ctx, &query, &arg(0))
                        .map(Value::Bool)
                }
                "post_custom" => wprs_query::post_template::post_custom(
                    ctx,
                    &arg(0).to_string_bytes(),
                    data.post.as_ref(),
                ),
                "query_request" => Ok(query.request.as_ref().map_or(Value::Null, |r| {
                    Value::String(
                        r.split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .into_bytes(),
                    )
                })),
                "query_post_ids" => {
                    let mut out = PhpArray::new();
                    for (i, post) in query.posts.iter().enumerate() {
                        out.insert(
                            Key::Int(i as i64),
                            Value::Int(wprs_query::wp_query::post_id(post)),
                        );
                    }
                    Ok(Value::Array(out))
                }
                "query_found_posts" => Ok(Value::Int(query.found_posts)),
                "query_vars_serialized" => Ok(Value::String(
                    wprs_php::storage::php_serialize(&Value::Array(query.vars.clone()))
                        .unwrap_or_default(),
                )),
                "__get" => Ok(query.compat_get(&arg(0).to_string_bytes())),
                "__isset" => Ok(Value::Bool(query.compat_isset(&arg(0).to_string_bytes()))),
                "__call" => query.compat_call(ctx, &arg(0).to_string_bytes()),
                "parse_query_vars" => query.parse_query_vars(ctx).map(|()| Value::Null),
                "is_comments_popup" => Ok(Value::Bool(query.is_comments_popup(ctx))),
                "lazyload_term_meta" => Ok(query.lazyload_term_meta(ctx, arg(0))),
                "lazyload_comment_meta" => Ok(query.lazyload_comment_meta(ctx, arg(0))),
                "get_queried_object_id" => wprs_query::wp_query::get_queried_object(ctx, &query)
                    .map(|(_, id)| Value::Int(id)),
                "get_queried_object" => tags::queried_object_value(ctx, &query).map(identify),
                "wp_old_slug_redirect" => {
                    if case["force_404"].as_bool().unwrap_or(false) && !query.flags.is_404 {
                        query.set_404(ctx);
                    }
                    wprs_rest::query_api::wp_old_slug_redirect_link(ctx, &query)
                        .map(|link| link.map_or(Value::Null, Value::String))
                        .map_err(|_| wprs_query::QueryError::Database)
                }
                "_find_post_by_old_slug" => {
                    tags::find_post_by_old_slug(ctx, &query, &arg(0).to_string_bytes())
                        .map(Value::Int)
                }
                "_find_post_by_old_date" => {
                    tags::find_post_by_old_date(ctx, &query, &arg(0).to_string_bytes())
                        .map(Value::Int)
                }
                flagged => Ok(Value::Bool(tags::flag(&query, flagged))),
            };
            if snapshot && let Ok(v) = &value {
                results.push(json!({
                    "v": crate::url_vectors::transport(&plain(v)),
                    "g": globals(&data, &state, global_comment),
                }));
                continue;
            }
            results.push(match value {
                Ok(v) => crate::url_vectors::transport(&plain(&v)),
                Err(wprs_query::QueryError::Database) => json!("database error"),
                Err(other) => json!({ "refused": other.to_string() }),
            });
        }
        out.push(Json::Array(results));
    }
    Json::Array(out)
}

/// The identity of a queried object, as the PHP oracle's `wprs_identity`.
fn identify(value: Value) -> Value {
    let Value::Object { class, properties } = &value else {
        return match value {
            Value::Int(id) => {
                let mut out = PhpArray::new();
                out.insert(
                    Key::from_bytes(b"class".to_vec()),
                    Value::String(b"WP_User".to_vec()),
                );
                out.insert(Key::from_bytes(b"id".to_vec()), Value::Int(id));
                Value::Array(out)
            }
            other => other,
        };
    };
    let text = |name: &str| {
        properties
            .get_bytes(name.as_bytes())
            .map(Value::to_string_bytes)
            .unwrap_or_default()
    };
    let int = |name: &str| {
        properties
            .get_bytes(name.as_bytes())
            .map_or(0, Value::to_int)
    };
    let mut out = PhpArray::new();
    let mut put = |k: &str, v: Value| out.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
    put("class", Value::String(class.as_bytes().to_vec()));
    if class == "WP_Term" {
        put("id", Value::Int(int("term_id")));
        put("taxonomy", Value::String(text("taxonomy")));
        put("slug", Value::String(text("slug")));
        put("name", Value::String(text("name")));
    } else {
        put("id", Value::Int(int("ID")));
        put("title", Value::String(text("post_title")));
        put("name", Value::String(text("post_name")));
        put("type", Value::String(text("post_type")));
    }
    Value::Array(out)
}

fn text_or_false(value: &Value) -> Value {
    value.clone()
}

/// `generate_postdata()`'s elements as the oracle returns them.
fn elements(data: &wprs_query::loop_state::Postdata) -> Value {
    let mut out = PhpArray::new();
    let mut put = |k: &str, v: Value| out.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
    put("id", Value::Int(data.id.unwrap_or(0)));
    put(
        "authordata",
        data.authordata.map_or(Value::Bool(false), Value::Int),
    );
    put("currentday", text_or_false(&data.currentday));
    put("currentmonth", text_or_false(&data.currentmonth));
    put("page", data.page.clone());
    put("pages", string_list(&data.pages));
    put("multipage", Value::Int(data.multipage));
    put("more", Value::Int(data.more));
    put("numpages", Value::Int(data.numpages));
    Value::Array(out)
}

fn string_list(list: &[Vec<u8>]) -> Value {
    let mut out = PhpArray::new();
    for (i, p) in list.iter().enumerate() {
        out.insert(Key::Int(i as i64), Value::String(p.clone()));
    }
    Value::Array(out)
}

/// The globals and loop counters after a call, as the oracle's snapshot.
fn globals(
    data: &wprs_query::loop_state::Postdata,
    state: &wprs_query::loop_state::LoopState,
    comment: Option<i64>,
) -> Json {
    let mut out = PhpArray::new();
    let mut put = |k: &str, v: Value| out.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
    let set = data.set;
    put(
        "post",
        data.post.as_ref().map_or(Value::Null, |row| {
            Value::Int(wprs_query::wp_query::post_id(row))
        }),
    );
    put(
        "id",
        if set {
            Value::Int(data.id.unwrap_or(0))
        } else {
            Value::Null
        },
    );
    put(
        "authordata",
        if set {
            data.authordata.map_or(Value::Bool(false), Value::Int)
        } else {
            Value::Null
        },
    );
    put(
        "currentday",
        if set {
            data.currentday.clone()
        } else {
            Value::Null
        },
    );
    put(
        "currentmonth",
        if set {
            data.currentmonth.clone()
        } else {
            Value::Null
        },
    );
    put("page", if set { data.page.clone() } else { Value::Null });
    put(
        "pages",
        if set {
            string_list(&data.pages)
        } else {
            Value::Null
        },
    );
    put(
        "multipage",
        if set {
            Value::Int(data.multipage)
        } else {
            Value::Null
        },
    );
    put(
        "more",
        if set {
            Value::Int(data.more)
        } else {
            Value::Null
        },
    );
    put(
        "numpages",
        if set {
            Value::Int(data.numpages)
        } else {
            Value::Null
        },
    );
    put("current_post", Value::Int(state.current_post));
    put("current_comment", Value::Int(state.current_comment));
    put("comment", comment.map_or(Value::Null, Value::Int));
    put("in_the_loop", Value::Bool(state.in_the_loop));
    crate::url_vectors::transport(&Value::Array(out))
}

/// The users and usermeta rows of the given users, as the oracle's `wprs_dump_users`.
fn dump_users(ctx: &mut Ctx, ids: &[i64]) -> Json {
    use wprs_query::QueryContext;
    let prefix = ctx.table_prefix();
    let list = if ids.is_empty() {
        "0".to_owned()
    } else {
        ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
    };
    let queries = [
        format!("SELECT * FROM {prefix}usermeta WHERE user_id IN ({list}) ORDER BY umeta_id"),
        format!(
            "SELECT ID, user_login, user_nicename, user_email, user_pass, user_activation_key FROM {prefix}users WHERE ID IN ({list}) ORDER BY ID"
        ),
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

/// `{ prep, probe, pages, type, term, meta }` around one cache function.
fn cache_op(ctx: &mut Ctx, args: &[Json]) -> std::result::Result<Value, wprs_query::QueryError> {
    use wprs_query::{QueryContext, cache, post_functions as pf};
    let name = args
        .first()
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned();
    let ids: Vec<i64> = args
        .get(1)
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(Json::as_i64)
        .collect();
    let opts = args.get(2).cloned().unwrap_or(Json::Null);
    let list = |key: &str| -> Vec<i64> {
        opts[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_i64)
            .collect()
    };
    let prep = list("prep");
    for id in list("preparent") {
        ctx.cache
            .add(
                &Value::String(format!("post_parent:{id}").into_bytes()),
                Value::Int(777),
                b"posts",
                0,
            )
            .ok();
    }
    for id in &prep {
        let post = cache::get_post(ctx, *id)?;
        cache::get_meta_all(ctx, wprs_cache::MetaGroup::Post, *id)?;
        if let Some(post) = post {
            let author = wprs_query::wp_query::post_field(&post, "post_author")
                .map_or(0, |v| Value::String(v.to_vec()).to_int());
            cache::cache_users(ctx, &[author])?;
        }
        for taxonomy in ["category", "post_tag", "post_format"] {
            ctx.cache.set_object_terms(taxonomy, *id, Vec::new());
        }
    }
    if opts["pages"].as_bool().unwrap_or(false) {
        pf::get_all_page_ids(ctx)?;
    }
    let before = ctx.cache.get_last_changed(b"posts");
    let prefix = ctx.table_prefix();
    let rows = if ids.is_empty() {
        Vec::new()
    } else {
        let joined = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        ctx.query_rows(&format!(
            "SELECT * FROM {prefix}posts WHERE ID IN ({joined}) ORDER BY ID"
        ))?
    };
    let flag = |key: &str| opts[key].as_bool().unwrap_or(true);
    match name.as_str() {
        "clean_post_cache" => {
            for id in &ids {
                pf::clean_post_cache(ctx, &Value::Int(*id))?;
            }
        }
        "update_post_caches" => {
            let post_type = Value::from_json(
                opts.get("type")
                    .cloned()
                    .unwrap_or(Json::String("post".into())),
            );
            pf::update_post_caches(ctx, &rows, &post_type, flag("term"), flag("meta"))?;
        }
        "update_post_author_caches" => cache::update_post_author_caches(ctx, &rows)?,
        "update_post_parent_caches" => pf::update_post_parent_caches(ctx, &rows)?,
        "_prime_post_caches" => pf::prime_post_caches_full(ctx, &ids, flag("term"), flag("meta"))?,
        "_prime_post_parent_id_caches" => {
            let values: Vec<Value> = ids.iter().map(|id| Value::Int(*id)).collect();
            pf::prime_post_parent_id_caches(ctx, &values)?;
        }
        _ => return Err(wprs_query::QueryError::Unsupported("unknown cache_op")),
    }
    let mut probe_ids = ids.clone();
    probe_ids.extend(prep.iter().copied());
    probe_ids.extend(list("probe"));
    let mut unique: Vec<i64> = Vec::new();
    for id in probe_ids {
        if !unique.contains(&id) {
            unique.push(id);
        }
    }
    let mut out = PhpArray::new();
    for (i, id) in unique.iter().enumerate() {
        let author = ctx
            .query_column(&format!(
                "SELECT post_author FROM {prefix}posts WHERE ID = {id}"
            ))?
            .into_iter()
            .next()
            .map_or(0, |v| Value::String(v).to_int());
        let mut item = PhpArray::new();
        let cache_ref = &mut ctx.cache;
        item.insert(Key::Int(0), Value::Int(*id));
        item.insert(Key::Int(1), Value::Bool(cache_ref.has_post(*id)));
        item.insert(
            Key::Int(2),
            Value::Bool(cache_ref.has_meta(wprs_cache::MetaGroup::Post, *id)),
        );
        item.insert(
            Key::Int(3),
            if author != 0 {
                Value::Bool(cache_ref.has_user(author))
            } else {
                Value::Null
            },
        );
        for (n, taxonomy) in ["category", "post_tag", "post_format"].iter().enumerate() {
            item.insert(
                Key::Int(4 + n as i64),
                Value::Bool(cache_ref.has_object_terms(taxonomy, *id)),
            );
        }
        out.insert(Key::Int(i as i64), Value::Array(item));
    }
    let after = ctx.cache.get_last_changed(b"posts");
    let all_pages = ctx
        .cache
        .get(&Value::String(b"all_page_ids".to_vec()), b"posts", false)
        .map(|l| l.found)
        .unwrap_or(false);
    let mut result = PhpArray::new();
    result.insert(Key::from_bytes(b"probe".to_vec()), Value::Array(out));
    result.insert(
        Key::from_bytes(b"all_page_ids".to_vec()),
        Value::Bool(all_pages),
    );
    let mut parents = PhpArray::new();
    for id in &unique {
        let value = ctx
            .cache
            .get(
                &Value::String(format!("post_parent:{id}").into_bytes()),
                b"posts",
                false,
            )
            .map_or(Value::Bool(false), |l| l.value);
        parents.insert(Key::Int(*id), value);
    }
    result.insert(Key::from_bytes(b"parents".to_vec()), Value::Array(parents));
    result.insert(
        Key::from_bytes(b"last_changed_updated".to_vec()),
        Value::Bool(after != before),
    );
    Ok(Value::Array(result))
}

fn ctx_login(ctx: &mut Ctx, id: i64) -> Vec<u8> {
    use wprs_query::QueryContext;
    let prefix = ctx.table_prefix();
    ctx.query_column(&format!(
        "SELECT user_login FROM {prefix}users WHERE ID = {id}"
    ))
    .ok()
    .and_then(|rows| rows.into_iter().next())
    .unwrap_or_default()
}

/// `{ prep }` around one user cache function; reports which cache entries exist.
fn user_cache_op(
    ctx: &mut Ctx,
    args: &[Json],
) -> std::result::Result<Value, wprs_query::QueryError> {
    use wprs_query::{QueryContext, cache, user_functions as uf};
    let name = args
        .first()
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned();
    let ids: Vec<i64> = args
        .get(1)
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(Json::as_i64)
        .collect();
    let prep: Vec<i64> = args
        .get(2)
        .and_then(|o| o["prep"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Json::as_i64)
        .collect();
    for id in &prep {
        cache::get_user(ctx, *id)?;
        cache::get_meta_all(ctx, wprs_cache::MetaGroup::User, *id)?;
        // WP_User::get_data_by() also fills the slug and email groups.
        if let Some(row) = cache::get_user(ctx, *id)? {
            uf::update_user_caches(ctx, &row);
        }
    }
    let before = ctx.cache.get_last_changed(b"users");
    let prefix = ctx.table_prefix();
    match name.as_str() {
        "clean_user_cache" => {
            for id in &ids {
                uf::clean_user_cache(ctx, &Value::Int(*id))?;
            }
        }
        "update_user_caches" => {
            for id in &ids {
                if let Some(row) = ctx
                    .query_rows(&format!("SELECT * FROM {prefix}users WHERE ID = {id}"))?
                    .into_iter()
                    .next()
                {
                    uf::update_user_caches(ctx, &row);
                }
            }
        }
        "wp_cache_set_users_last_changed" => uf::wp_cache_set_users_last_changed(ctx),
        _ => return Err(wprs_query::QueryError::Unsupported("unknown user_cache_op")),
    }
    let mut probe: Vec<i64> = ids.clone();
    probe.extend(prep.iter().copied());
    let mut seen: Vec<i64> = Vec::new();
    let mut out = PhpArray::new();
    for id in probe {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let row = ctx
            .query_rows(&format!("SELECT * FROM {prefix}users WHERE ID = {id}"))?
            .into_iter()
            .next();
        let (login, nicename, email) =
            row.as_ref()
                .map_or((Vec::new(), Vec::new(), Vec::new()), |r| {
                    let f = |n: &str| {
                        wprs_query::wp_query::post_field(r, n)
                            .unwrap_or_default()
                            .to_vec()
                    };
                    (f("user_login"), f("user_nicename"), f("user_email"))
                });
        let mut item = PhpArray::new();
        item.insert(Key::Int(0), Value::Int(id));
        item.insert(Key::Int(1), Value::Bool(ctx.cache.has_user(id)));
        item.insert(
            Key::Int(2),
            Value::Bool(ctx.cache.get_user_id_by_login(&login).is_some()),
        );
        let found = |ctx: &mut Ctx, key: &[u8], group: &[u8]| {
            ctx.cache
                .get(&Value::String(key.to_vec()), group, false)
                .map(|l| l.found)
                .unwrap_or(false)
        };
        item.insert(
            Key::Int(3),
            Value::Bool(found(ctx, &nicename, b"userslugs")),
        );
        item.insert(Key::Int(4), Value::Bool(found(ctx, &email, b"useremail")));
        item.insert(
            Key::Int(5),
            Value::Bool(ctx.cache.has_meta(wprs_cache::MetaGroup::User, id)),
        );
        out.insert(Key::Int(seen.len() as i64 - 1), Value::Array(item));
    }
    let mut result = PhpArray::new();
    result.insert(Key::from_bytes(b"probe".to_vec()), Value::Array(out));
    result.insert(
        Key::from_bytes(b"last_changed_updated".to_vec()),
        Value::Bool(ctx.cache.get_last_changed(b"users") != before),
    );
    Ok(Value::Array(result))
}

thread_local! {
    /// Firings of `wp_trigger_error_always_run` during the current call.
    static TRIGGERS: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

/// `{ new WP_User_Query( $args ); ops }`: each op's value and how many errors it triggered.
fn user_query_ops(
    ctx: &mut Ctx,
    args: &Value,
    ops: &Value,
) -> std::result::Result<Value, wprs_query::QueryError> {
    use wprs_query::user_query::UserQueryObject;
    TRIGGERS.with(|t| t.set(0));
    let args = match args {
        Value::Array(a) => a.clone(),
        _ => PhpArray::new(),
    };
    let mut query = UserQueryObject::new(ctx, &args)?;
    let mut out = PhpArray::new();
    let Value::Array(ops) = ops else {
        return Ok(Value::Array(out));
    };
    for (i, op) in ops.iter().enumerate() {
        let Value::Array(op) = op.1 else { continue };
        let part = |at: i64| op.get(&Key::Int(at)).cloned().unwrap_or(Value::Null);
        let name = part(0).to_string_bytes();
        let (x, y) = (part(1), part(2));
        let before = TRIGGERS.with(std::cell::Cell::get);
        let value = match name.as_slice() {
            b"get" => query.get(&x),
            b"set" => {
                query.set(&x, y);
                Value::Null
            }
            b"__get" => query.magic_get(ctx, &x.to_string_bytes()),
            b"__set" => {
                query.magic_set(ctx, &x.to_string_bytes(), y);
                Value::Null
            }
            b"__isset" => Value::Bool(query.magic_isset(ctx, &x.to_string_bytes())),
            b"__unset" => {
                query.magic_unset(ctx, &x.to_string_bytes());
                Value::Null
            }
            b"__call" => query.magic_call(&x.to_string_bytes()),
            b"groups" => {
                let args = match &x {
                    Value::Array(a) => a.clone(),
                    _ => PhpArray::new(),
                };
                let full = wprs_query::user_query::fill_query_vars(&args);
                Value::Int(UserQueryObject::cache_last_changed_groups(&full).len() as i64)
            }
            b"vars" => Value::Array(query.query_vars.clone()),
            _ => return Err(wprs_query::QueryError::Unsupported("unknown op")),
        };
        let after = TRIGGERS.with(std::cell::Cell::get);
        let mut row = PhpArray::new();
        row.insert(Key::Int(0), value);
        row.insert(Key::Int(1), Value::Int(after - before));
        out.insert(Key::Int(i as i64), Value::Array(row));
    }
    Ok(Value::Array(out))
}

/// `wp_insert_user( $userdata )` for the fields the port supports, and the
/// stored `users` row and usermeta of the new user.
fn wp_insert_user_case(
    ctx: &mut Ctx,
    data: &Value,
) -> std::result::Result<Value, wprs_query::QueryError> {
    use wprs_query::QueryContext;
    let Value::Array(data) = data else {
        return Err(wprs_query::QueryError::Unsupported("non-array userdata"));
    };
    let mut out = PhpArray::new();
    let id = match wprs_model::user_save::wp_insert_user(ctx, data) {
        Ok(id) => id,
        Err(wprs_model::ModelError::Invalid(code, _)) => {
            out.insert(
                Key::Int(0),
                Value::String(format!("error:{code}").into_bytes()),
            );
            out.insert(Key::Int(1), Value::Array(PhpArray::new()));
            out.insert(Key::Int(2), Value::Array(PhpArray::new()));
            return Ok(Value::Array(out));
        }
        Err(wprs_model::ModelError::Unsupported(why)) => {
            return Err(wprs_query::QueryError::Unsupported(why));
        }
        Err(_) => return Err(wprs_query::QueryError::Database),
    };
    let prefix = ctx.table_prefix();
    let rows_to_list = |rows: Vec<wprs_query::Row>| {
        let mut list = PhpArray::new();
        for (i, row) in rows.iter().enumerate() {
            let mut cells = PhpArray::new();
            for (j, (_, value)) in row.iter().enumerate() {
                cells.insert(
                    Key::Int(j as i64),
                    value.clone().map_or(Value::Null, Value::String),
                );
            }
            list.insert(Key::Int(i as i64), Value::Array(cells));
        }
        list
    };
    let user = ctx.query_rows(&format!(
        "SELECT user_login, user_nicename, user_email, user_url, user_registered, user_activation_key, user_status, display_name, user_pass FROM {prefix}users WHERE ID = {id}"
    ))?;
    let meta = ctx.query_rows(&format!(
        "SELECT meta_key, meta_value FROM {prefix}usermeta WHERE user_id = {id} ORDER BY umeta_id"
    ))?;
    out.insert(Key::Int(0), Value::Int(id as i64));
    out.insert(
        Key::Int(1),
        // $wpdb->get_row() is null when the user row does not exist.
        rows_to_list(user)
            .get(&Key::Int(0))
            .cloned()
            .unwrap_or(Value::Null),
    );
    out.insert(Key::Int(2), Value::Array(rows_to_list(meta)));
    Ok(Value::Array(out))
}

/// `wp_update_user( array( 'ID' => $id ) + $fields )` for the fields the port
/// supports, and the stored `users` row and usermeta afterwards.
fn wp_update_user_case(
    ctx: &mut Ctx,
    id: &Value,
    fields: &Value,
) -> std::result::Result<Value, wprs_query::QueryError> {
    use wprs_query::QueryContext;
    let Value::Array(fields) = fields else {
        return Err(wprs_query::QueryError::Unsupported("non-array userdata"));
    };
    let mut text: std::collections::HashMap<String, Vec<u8>> = Default::default();
    for (key, value) in fields.iter() {
        let name = match key {
            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
            Key::Int(i) => i.to_string(),
        };
        if ![
            "user_pass",
            "user_nicename",
            "user_email",
            "display_name",
            "first_name",
            "last_name",
            "nickname",
            "description",
            "user_url",
            "locale",
            "role",
            "user_registered",
            "rich_editing",
        ]
        .contains(&name.as_str())
        {
            return Err(wprs_query::QueryError::Unsupported("unported userdata key"));
        }
        text.insert(name, value.to_string_bytes());
    }
    let get = |name: &str| text.get(name).map(Vec::as_slice);
    let update = wprs_model::user::UserUpdate {
        password: get("user_pass"),
        nicename: get("user_nicename"),
        email: get("user_email"),
        display_name: get("display_name"),
        first_name: get("first_name"),
        last_name: get("last_name"),
        nickname: get("nickname"),
        description: get("description"),
        url: get("user_url"),
        locale: get("locale"),
        role: get("role"),
        user_registered: get("user_registered"),
        rich_editing: get("rich_editing"),
        ..wprs_model::user::UserUpdate::default()
    };
    let user_id = id.to_int().max(0) as u64;
    let mut out = PhpArray::new();
    match wprs_model::user::update_user(ctx, user_id, &update) {
        Ok(()) => {}
        Err(wprs_model::ModelError::Invalid(code, _)) => {
            out.insert(
                Key::Int(0),
                Value::String(format!("error:{code}").into_bytes()),
            );
            out.insert(Key::Int(1), Value::Array(PhpArray::new()));
            out.insert(Key::Int(2), Value::Array(PhpArray::new()));
            return Ok(Value::Array(out));
        }
        Err(wprs_model::ModelError::Unsupported(why)) => {
            return Err(wprs_query::QueryError::Unsupported(why));
        }
        Err(_) => return Err(wprs_query::QueryError::Database),
    }
    let prefix = ctx.table_prefix();
    let cells = |rows: Vec<wprs_query::Row>| {
        let mut list = PhpArray::new();
        for (i, row) in rows.iter().enumerate() {
            let mut line = PhpArray::new();
            for (j, (_, value)) in row.iter().enumerate() {
                line.insert(
                    Key::Int(j as i64),
                    value.clone().map_or(Value::Null, Value::String),
                );
            }
            list.insert(Key::Int(i as i64), Value::Array(line));
        }
        list
    };
    let user = ctx.query_rows(&format!(
        "SELECT user_login, user_nicename, user_email, user_url, user_registered, user_activation_key, user_status, display_name, user_pass FROM {prefix}users WHERE ID = {user_id}"
    ))?;
    let meta = ctx.query_rows(&format!(
        "SELECT meta_key, meta_value FROM {prefix}usermeta WHERE user_id = {user_id} ORDER BY umeta_id"
    ))?;
    out.insert(Key::Int(0), Value::Int(user_id as i64));
    out.insert(
        Key::Int(1),
        cells(user)
            .get(&Key::Int(0))
            .cloned()
            .unwrap_or(Value::Array(PhpArray::new())),
    );
    out.insert(Key::Int(2), Value::Array(cells(meta)));
    Ok(Value::Array(out))
}

/// A hook constant from the case JSON. `{"__wp_error": [code, message]}` is a
/// WP_Error and `{"__wp_user": id}` a WP_User; anything else is plain data.
fn constant_value(json: &Json) -> Value {
    if let Some(pair) = json.get("__wp_error").and_then(Json::as_array) {
        let code = pair.first().and_then(Json::as_str).unwrap_or_default();
        let message = pair.get(1).and_then(Json::as_str).unwrap_or_default();
        let mut list = PhpArray::new();
        list.insert(Key::Int(0), Value::String(message.as_bytes().to_vec()));
        let mut errors = PhpArray::new();
        errors.insert(
            Key::from_bytes(code.as_bytes().to_vec()),
            Value::Array(list),
        );
        let mut properties = PhpArray::new();
        properties.insert(Key::from_bytes(b"errors".to_vec()), Value::Array(errors));
        properties.insert(
            Key::from_bytes(b"error_data".to_vec()),
            Value::Array(PhpArray::new()),
        );
        return Value::Object {
            class: "WP_Error".into(),
            properties,
        };
    }
    if let Some(id) = json.get("__wp_user").and_then(Json::as_i64) {
        let mut properties = PhpArray::new();
        properties.insert(Key::from_bytes(b"ID".to_vec()), Value::Int(id));
        return Value::Object {
            class: "WP_User".into(),
            properties,
        };
    }
    Value::from_json(json.clone())
}
