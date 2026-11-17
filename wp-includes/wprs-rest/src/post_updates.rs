//! class-wp-rest-posts-controller.php::update_item, post.php::wp_update_post,
//! and revision.php::wp_save_post_revision for draft/pending posts and pages.
use crate::post_writes::{
    bytes, dates, field, model_error, param, row_fields, sanitize_saved_row, set, site_time,
    title_slug,
};
use crate::{Matched, Outcome, RestContext, RestError, RestErrorResponse, posts, unsupported};
use wprs_db::Field;
use wprs_php::{PhpArray, Value};
use wprs_query::Row;

pub(crate) fn update<C: RestContext + 'static>(
    ctx: &mut C,
    ty: &posts::PostType,
    matched: &Matched,
    args: &PhpArray,
) -> Outcome {
    let id = Value::String(matched.param("id").unwrap_or_default().to_vec()).to_int();
    let mut post = posts::get_post(ctx, id)?.ok_or(RestError::Database)?;
    for name in [
        "author",
        "sticky",
        "categories",
        "tags",
        "meta",
        "template",
        "featured_media",
        "format",
        "parent",
        "menu_order",
    ] {
        if param(args, name).is_some() {
            return unsupported(format!("REST post update argument {name}"));
        }
    }
    if !matches!(
        field(&post, "post_status").as_slice(),
        b"draft" | b"pending"
    ) {
        return unsupported("REST updates outside existing draft/pending posts");
    }
    if !crate::can(ctx, b"unfiltered_html", &[])? {
        return unsupported("REST post updates without unfiltered_html");
    }
    if wprs_options::get(ctx, "use_balanceTags", None)?.to_bool() {
        return unsupported("REST post updates with tag balancing");
    }
    if let Some(status) = bytes(args, "status")? {
        if !matches!(status.as_slice(), b"draft" | b"pending") {
            return unsupported("REST update status outside draft/pending");
        }
        set(&mut post, "post_status", status);
    }
    if param(args, "slug").is_some() {
        return unsupported("REST update slug changes");
    }
    for name in ["title", "content", "excerpt", "password"] {
        if let Some(value) = bytes(args, name)? {
            if ty.name == "page" && name == "excerpt" {
                return unsupported("REST page excerpts");
            }
            set(&mut post, &format!("post_{name}"), value);
        }
    }
    sanitize_saved_row(&mut post);
    if ty.name == "post"
        && ["post_title", "post_content", "post_excerpt"]
            .iter()
            .all(|name| field(&post, name).is_empty() || field(&post, name) == b"0")
    {
        return Ok(Err(RestErrorResponse {
            code: "empty_content",
            message: "Content, title, and excerpt are empty.",
            status: 400,
        }));
    }
    for name in ["comment_status", "ping_status"] {
        if let Some(value) = bytes(args, name)? {
            if !matches!(value.as_slice(), b"open" | b"closed") {
                return unsupported("REST update comment/ping status");
            }
            set(&mut post, name, value);
        }
    }
    if param(args, "date").is_some() || param(args, "date_gmt").is_some() {
        let (local, gmt) = dates(ctx, args)?;
        set(&mut post, "post_date", local);
        set(&mut post, "post_date_gmt", gmt);
    } else if field(&post, "post_date_gmt") == b"0000-00-00 00:00:00" {
        set(
            &mut post,
            "post_date",
            site_time(ctx, wprs_auth::cookie::AuthContext::now(ctx))?,
        );
    }
    let now = wprs_auth::cookie::AuthContext::now(ctx);
    set(&mut post, "post_modified", site_time(ctx, now)?);
    set(
        &mut post,
        "post_modified_gmt",
        wprs_php::date::gmdate_mysql(now).into_bytes(),
    );
    for hook in [
        "wp_insert_post_data",
        "pre_post_update",
        "wp_after_insert_post",
        "_wp_post_revision_fields",
        "wp_save_post_revision_check_for_changes",
        "wp_save_post_revision_post_has_changed",
        "wp_revisions_to_keep",
        "sanitize_title",
    ] {
        crate::require_unhooked(ctx, hook)?;
    }
    crate::require_unhooked(ctx, &format!("rest_pre_insert_{}", ty.name))?;
    crate::require_unhooked(ctx, &format!("wp_{}_revisions_to_keep", ty.name))?;
    title_slug(ctx, &field(&post, "post_title"), id.to_string().as_bytes())?;
    let prefix = ctx.table_prefix();
    let revision_meta = ctx.query_rows(&format!("SELECT meta_key, meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key IN ('footnotes', '_wp_ignored_hooked_blocks') ORDER BY meta_id"))?;
    if !revision_meta.is_empty() {
        return unsupported("REST updates with revisioned post metadata");
    }
    ctx.update_rows("posts", &row_fields(&post), &[("ID", Field::Int(id))])
        .map_err(model_error)?;
    save_revision(ctx, id, &post)?;
    Ok(Ok(posts::written_response(ctx, ty, id)?))
}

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
