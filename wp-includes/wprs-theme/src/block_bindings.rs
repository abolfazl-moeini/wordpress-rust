//! Pinned block bindings sources (wp-includes/block-bindings/) for the
//! navigation-link and navigation-submenu `url` attribute.
use crate::blocks::{attribute, escape_html};
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_php::{Key, Value};

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

/// PHP empty().
fn empty(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty() || s == b"0",
        Some(v) => !v.to_bool(),
    }
}

fn arg<'a>(args: &'a Value, name: &str) -> Option<&'a Value> {
    match args {
        Value::Array(list) => list.get(&Key::from_bytes(name.as_bytes().to_vec())),
        _ => None,
    }
}

/// `(string) $value` for the scalar ids the sources print.
fn string_of(value: &Value) -> Result<Vec<u8>, ThemeError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(n) => Ok(n.to_string().into_bytes()),
        _ => unsupported("block bindings term ids that are not strings or integers"),
    }
}

/// The source's get_value_callback for a navigation-link or
/// navigation-submenu block. None is PHP null.
pub fn value<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    source: &str,
    args: &Value,
) -> Result<Option<Value>, ThemeError> {
    match source {
        "core/post-data" => post_data(ctx, block, args),
        "core/term-data" => term_data(ctx, block, args),
        _ => unsupported("the core/post-meta and core/pattern-overrides block bindings sources"),
    }
}

/// _block_bindings_post_data_get_value() for a navigation block, which reads
/// the post ID from its `id` attribute.
fn post_data<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    args: &Value,
) -> Result<Option<Value>, ThemeError> {
    let field = match (arg(args, "field"), arg(args, "key")) {
        (field, _) if !empty(field) => field.cloned().unwrap_or(Value::Null),
        (_, key) if !empty(key) => key.cloned().unwrap_or(Value::Null),
        _ => return Ok(None),
    };
    let field = match field {
        Value::String(s) => s,
        _ => return unsupported("post-data block bindings fields that are not strings"),
    };
    let Some(id) = attribute(block, &["id"]).filter(|v| !empty(Some(v))) else {
        return Ok(None);
    };
    let post_id = id.to_int();
    let Some(post) = crate::comments::get_post(ctx, post_id)? else {
        // get_post( null ) in is_post_publicly_viewable() falls back to the
        // global post, but get_permalink() of a missing post is false anyway.
        if field == b"link" {
            return Ok(None);
        }
        if matches!(field.as_slice(), b"date" | b"modified") {
            return unsupported("post-data block bindings dates for missing posts");
        }
        return Ok(None);
    };
    let status = content::field(&post, "post_status");
    if status == b"inherit" {
        return unsupported("post-data block bindings for inherited post statuses");
    }
    if !crate::redirect::publicly_viewable(ctx, &post, &status)?
        && !ctx.theme_can("read_post", &[Value::Int(post_id)])?
    {
        return Ok(None);
    }
    if content::post_password_required(ctx, &post) {
        return Ok(None);
    }
    match field.as_slice() {
        b"date" | b"modified" => unsupported("post-data block bindings dates"),
        b"link" => {
            let permalink = content::get_permalink(ctx, &post)?;
            Ok(Some(Value::String(content::esc_url(ctx, &permalink)?)))
        }
        _ => Ok(None),
    }
}

/// _block_bindings_term_data_get_value() for a navigation block, which reads
/// the term ID and type from its attributes.
fn term_data<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    args: &Value,
) -> Result<Option<Value>, ThemeError> {
    let field = match arg(args, "field") {
        field if empty(field) => return Ok(None),
        Some(Value::String(s)) => s.clone(),
        _ => return unsupported("term-data block bindings fields that are not strings"),
    };
    let term_id = attribute(block, &["id"]).cloned().unwrap_or(Value::Null);
    let kind = match attribute(block, &["type"]) {
        Some(Value::String(s)) => s.clone(),
        None | Some(Value::Null) => Vec::new(),
        Some(_) => return unsupported("navigation link types that are not strings"),
    };
    let taxonomy = if kind == b"tag" {
        b"post_tag".to_vec()
    } else {
        kind
    };
    if empty(Some(&term_id)) || taxonomy.is_empty() || taxonomy == b"0" {
        return Ok(None);
    }
    // get_term(): an unregistered taxonomy is a WP_Error.
    let Some(tax) = wprs_model::registry::taxonomy(&taxonomy) else {
        return Ok(None);
    };
    let taxonomy_name = String::from_utf8_lossy(&taxonomy).into_owned();
    for filter in ["get_term".to_string(), format!("get_{taxonomy_name}")] {
        if ctx.hooks().has(&filter, None, None).to_bool() {
            return unsupported("get_term filter callbacks");
        }
    }
    let Some(term) = wprs_feeds::permalinks::term_row(ctx, term_id.to_int(), &taxonomy_name)?
    else {
        return Ok(None);
    };
    if !tax.publicly_queryable && !ctx.theme_can("read", &[])? {
        return Ok(None);
    }
    let column = |name: &str| content::field(&term, name);
    let text = match field.as_slice() {
        b"id" => string_of(&term_id)?,
        b"name" => column("name"),
        b"slug" => column("slug"),
        b"parent" => column("parent"),
        b"count" => column("count"),
        b"link" => {
            let link = wprs_feeds::permalinks::get_term_link(ctx, &term)?;
            return Ok(Some(Value::String(content::esc_url(ctx, &link)?)));
        }
        b"description" => return unsupported("term-data block bindings descriptions"),
        _ => return Ok(None),
    };
    Ok(Some(Value::String(escape_html(ctx, &text)?)))
}
