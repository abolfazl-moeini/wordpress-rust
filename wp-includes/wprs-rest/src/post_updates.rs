//! revision.php::wp_save_post_revision for REST post and page updates
//! (the post_updated default callback).
use crate::post_writes::{field, model_error, row_fields, set};
use crate::{RestContext, RestError};
use wprs_db::Field;
use wprs_php::Value;
use wprs_query::Row;

pub(crate) fn save_revision<C: RestContext>(
    ctx: &mut C,
    id: i64,
    post: &Row,
) -> Result<(), RestError> {
    let prefix = ctx.table_prefix();
    let latest = ctx.query_rows(&format!("SELECT * FROM {prefix}posts WHERE post_parent = {id} AND post_type = 'revision' AND post_status = 'inherit' AND post_name LIKE '{id}-revision%' ORDER BY post_date DESC, ID DESC LIMIT 1"))?;
    if let Some(latest) = latest.first()
        && ["post_title", "post_content", "post_excerpt"]
            .iter()
            .all(|name| normalize(&field(latest, name)) == normalize(&field(post, name)))
    {
        return Ok(());
    }
    let mut revision: Row = Vec::new();
    for name in ["post_title", "post_content", "post_excerpt"] {
        set(&mut revision, name, field(post, name));
    }
    for (name, value) in [
        ("post_parent", id.to_string()),
        ("post_name", format!("{id}-revision-v1")),
        ("post_status", "inherit".into()),
        ("post_type", "revision".into()),
        ("comment_status", "closed".into()),
        ("ping_status", "closed".into()),
        (
            "post_author",
            wprs_auth::capabilities::CapabilityContext::current_user_id(ctx).to_string(),
        ),
    ] {
        set(&mut revision, name, value.into_bytes());
    }
    for name in [
        "post_content_filtered",
        "post_password",
        "to_ping",
        "pinged",
        "post_mime_type",
        "guid",
    ] {
        set(&mut revision, name, Vec::new());
    }
    for (name, original) in [
        ("post_date", "post_modified"),
        ("post_date_gmt", "post_modified_gmt"),
        ("post_modified", "post_modified"),
        ("post_modified_gmt", "post_modified_gmt"),
    ] {
        set(&mut revision, name, field(post, original));
    }
    let revision_id = ctx
        .insert_row("posts", &row_fields(&revision))
        .map_err(model_error)? as i64;
    set(&mut revision, "ID", revision_id.to_string().into_bytes());
    let guid =
        wprs_feeds::links::home_url(ctx, format!("?p={revision_id}").as_bytes(), Value::Null)?;
    ctx.update_rows(
        "posts",
        &[("guid", Field::Text(guid))],
        &[("ID", Field::Int(revision_id))],
    )
    .map_err(model_error)?;
    Ok(())
}

/// normalize_whitespace().
pub(crate) fn normalize_whitespace(bytes: &[u8]) -> Vec<u8> {
    normalize(bytes)
}

fn normalize(bytes: &[u8]) -> Vec<u8> {
    let trim = |byte: &u8| matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0 | 11);
    let start = bytes
        .iter()
        .position(|byte| !trim(byte))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|byte| !trim(byte))
        .map_or(start, |at| at + 1);
    let bytes = &bytes[start..end];
    let mut out = Vec::new();
    for byte in bytes
        .iter()
        .copied()
        .map(|byte| if byte == b'\r' { b'\n' } else { byte })
    {
        let byte = if byte == b'\t' { b' ' } else { byte };
        if matches!(byte, b'\n' | b' ') && out.last() == Some(&byte) {
            continue;
        }
        out.push(byte);
    }
    out
}
