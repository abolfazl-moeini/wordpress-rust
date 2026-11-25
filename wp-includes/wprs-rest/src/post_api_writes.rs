//! Small `wp-includes/post.php` writers: `set_post_type`, `add_ping`,
//! `update_attached_file`, `wp_update_attachment_metadata` and
//! `delete_post_meta_by_key`.

use crate::post_writes::model_error;
use crate::{RestContext, RestError};
use wprs_db::Field;
use wprs_hooks::apply_filters;
use wprs_model::meta::{self, MetaType};
use wprs_php::{Key, PhpArray, Value};

fn int_value(rows: u64) -> Value {
    Value::Int(rows as i64)
}

/// `set_post_type( $post_id, $post_type = 'post' )`: the rows `$wpdb->update`
/// reports.
pub fn set_post_type<C: RestContext>(
    ctx: &mut C,
    post_id: i64,
    post_type: &[u8],
) -> Result<Value, RestError> {
    // sanitize_post_field( 'post_type', $post_type, $post_id, 'db' )
    // The default `pre_post_type` filter is sanitize_key.
    let mut value = wprs_formatting::strings::sanitize_key(ctx, post_type);
    value = apply_filters(ctx, "pre_post_type", value, &[]);
    value = apply_filters(ctx, "post_type_pre", value, &[]);
    let rows = ctx
        .update_rows(
            "posts",
            &[("post_type", Field::Text(value.to_string_bytes()))],
            &[("ID", Field::Int(post_id))],
        )
        .map_err(model_error)?;
    wprs_query::cache::clean_post_cache(ctx, &[post_id]);
    Ok(int_value(rows))
}

/// `add_ping( $post_id, $uri )`: `Value::Bool( false )` for a missing post,
/// otherwise the rows updated.
pub fn add_ping<C: RestContext>(
    ctx: &mut C,
    post_id: i64,
    uri: &Value,
) -> Result<Value, RestError> {
    let Some(post) = crate::posts::get_post(ctx, post_id)? else {
        return Ok(Value::Bool(false));
    };
    let field = |name: &str| {
        post.iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let pinged = field("pinged");
    let trimmed = wprs_php::functions::trim_default(&pinged);
    // preg_split( '/\s/', $pung ) then merge or append.
    let mut pung: Vec<Vec<u8>> = trimmed
        .split(|b| matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'))
        .map(<[u8]>::to_vec)
        .collect();
    match uri {
        Value::Array(list) => pung.extend(list.iter().map(|(_, v)| v.to_string_bytes())),
        other => pung.push(other.to_string_bytes()),
    }
    let new = Value::String(pung.join(&b'\n'));
    let new = apply_filters(ctx, "add_ping", new, &[]);
    let id = Value::String(field("ID")).to_int();
    let rows = ctx
        .update_rows(
            "posts",
            &[("pinged", Field::Text(new.to_string_bytes()))],
            &[("ID", Field::Int(id))],
        )
        .map_err(model_error)?;
    wprs_query::cache::clean_post_cache(ctx, &[id]);
    Ok(int_value(rows))
}

/// `update_attached_file( $attachment_id, $file )`; `basedir` is the uploads
/// base directory `_wp_relative_upload_path()` strips.
pub fn update_attached_file<C: RestContext>(
    ctx: &mut C,
    attachment_id: i64,
    file: &Value,
    basedir: &[u8],
) -> Result<Value, RestError> {
    if crate::posts::get_post(ctx, attachment_id)?.is_none() {
        return Ok(Value::Bool(false));
    }
    let file = apply_filters(
        ctx,
        "update_attached_file",
        file.clone(),
        &[Value::Int(attachment_id)],
    );
    let relative =
        wprs_model::post_api::_wp_relative_upload_path(ctx, &file.to_string_bytes(), basedir);
    let uid = u64::try_from(attachment_id).unwrap_or(0);
    if relative.to_bool() {
        meta::update_value(ctx, MetaType::Post, uid, b"_wp_attached_file", relative)
            .map_err(model_error)
    } else {
        Ok(Value::Bool(
            meta::delete(ctx, MetaType::Post, uid, b"_wp_attached_file").map_err(model_error)?,
        ))
    }
}

/// `wp_update_attachment_metadata( $attachment_id, $data )`.
pub fn wp_update_attachment_metadata<C: RestContext>(
    ctx: &mut C,
    attachment_id: i64,
    data: &Value,
) -> Result<Value, RestError> {
    let Some(post) = crate::posts::get_post(ctx, attachment_id)? else {
        return Ok(Value::Bool(false));
    };
    let post_id = Value::String(
        post.iter()
            .find(|(k, _)| k == "ID")
            .and_then(|(_, v)| v.clone())
            .unwrap_or_default(),
    )
    .to_int();
    let data = apply_filters(
        ctx,
        "wp_update_attachment_metadata",
        data.clone(),
        &[Value::Int(post_id)],
    );
    let uid = u64::try_from(post_id).unwrap_or(0);
    if data.to_bool() {
        meta::update_value(ctx, MetaType::Post, uid, b"_wp_attachment_metadata", data)
            .map_err(model_error)
    } else {
        Ok(Value::Bool(
            meta::delete(ctx, MetaType::Post, uid, b"_wp_attachment_metadata")
                .map_err(model_error)?,
        ))
    }
}

/// `delete_post_meta_by_key( $post_meta_key )`:
/// `delete_metadata( 'post', null, $key, '', true )`.
pub fn delete_post_meta_by_key<C: RestContext>(
    ctx: &mut C,
    key: &[u8],
) -> Result<Value, RestError> {
    if key.is_empty() || key == b"0" {
        return Ok(Value::Bool(false));
    }
    let check = apply_filters(
        ctx,
        "delete_post_metadata",
        Value::Null,
        &[
            Value::Int(0),
            Value::String(key.to_vec()),
            Value::String(Vec::new()),
            Value::Bool(true),
        ],
    );
    if !matches!(check, Value::Null) {
        return Ok(Value::Bool(check.to_bool()));
    }
    let filter = [("meta_key", Field::text(key))];
    let ids = ctx
        .select_column("postmeta", "meta_id", &filter, "meta_id")
        .map_err(model_error)?;
    if ids.is_empty() {
        return Ok(Value::Bool(false));
    }
    let objects = ctx
        .select_column("postmeta", "post_id", &filter, "meta_id")
        .map_err(model_error)?;
    let mut meta_ids = PhpArray::new();
    for (i, id) in ids.iter().enumerate() {
        meta_ids.insert(Key::Int(i as i64), Value::String(id.clone()));
    }
    let meta_ids = Value::Array(meta_ids);
    let args = [
        meta_ids.clone(),
        Value::Int(0),
        Value::String(key.to_vec()),
        Value::String(Vec::new()),
    ];
    wprs_hooks::do_action(ctx, "delete_post_meta", &args);
    wprs_hooks::do_action(ctx, "delete_postmeta", std::slice::from_ref(&meta_ids));
    wprs_model::take_deferred(ctx).map_err(model_error)?;
    let count = ctx.delete_rows("postmeta", &filter).map_err(model_error)?;
    if count == 0 {
        return Ok(Value::Bool(false));
    }
    for object in objects {
        let object_id = Value::String(object).to_int();
        wprs_query::cache::clean_meta_cache(ctx, wprs_query::cache::MetaGroup::Post, object_id);
    }
    wprs_hooks::do_action(ctx, "deleted_post_meta", &args);
    wprs_hooks::do_action(ctx, "deleted_postmeta", std::slice::from_ref(&meta_ids));
    Ok(Value::Bool(true))
}
