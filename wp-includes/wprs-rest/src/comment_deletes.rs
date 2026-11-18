//! comment.php::wp_delete_comment( $id, true ) and wp_update_comment_count_now,
//! with the core callbacks on the hooks they fire (none write the database).
use crate::post_writes::{field, model_error};
use crate::{RestContext, RestError, require_unhooked};
use wprs_db::Field;
use wprs_php::Value;

/// wp_transition_comment_status() names for a stored comment_approved.
fn status_name(approved: &[u8]) -> String {
    match approved {
        b"0" => "unapproved".into(),
        b"1" => "approved".into(),
        other => String::from_utf8_lossy(other).into_owned(),
    }
}

/// Refuses the hooks wp_delete_comment fires when a callback is attached.
pub(crate) fn delete_checks<C: RestContext>(
    ctx: &mut C,
    comment: &wprs_query::Row,
) -> Result<(), RestError> {
    let old = status_name(&field(comment, "comment_approved"));
    let kind = String::from_utf8_lossy(&field(comment, "comment_type")).into_owned();
    for hook in [
        "delete_comment".to_string(),
        "deleted_comment".to_string(),
        "clean_comment_cache".to_string(),
        "delete_comment_metadata".to_string(),
        "delete_comment_meta".to_string(),
        "deleted_comment_meta".to_string(),
        "wp_set_comment_status".to_string(),
        "transition_comment_status".to_string(),
        format!("comment_{old}_to_delete"),
        format!("comment_delete_{kind}"),
        "pre_wp_update_comment_count_now".to_string(),
        "wp_update_comment_count".to_string(),
        "edit_post".to_string(),
    ] {
        require_unhooked(ctx, &hook)?;
    }
    Ok(())
}

fn comment_row<C: RestContext>(ctx: &mut C, id: i64) -> Result<Option<wprs_query::Row>, RestError> {
    let prefix = ctx.table_prefix();
    Ok(ctx
        .query_rows(&format!(
            "SELECT * FROM {prefix}comments WHERE comment_ID = {id}"
        ))?
        .into_iter()
        .next())
}

/// wp_delete_comment( $id, true ). `count` is false while the caller defers
/// comment counting (wp_delete_post), which recounts a post it then deletes.
pub(crate) fn delete_comment<C: RestContext>(
    ctx: &mut C,
    id: i64,
    count: bool,
) -> Result<bool, RestError> {
    let Some(comment) = comment_row(ctx, id)? else {
        return Ok(false);
    };
    delete_checks(ctx, &comment)?;
    let prefix = ctx.table_prefix();
    let parent = Value::String(field(&comment, "comment_parent")).to_int();
    // Move children up a level.
    ctx.query_column(&format!(
        "UPDATE {prefix}comments SET comment_parent = {parent} WHERE comment_parent = {id}"
    ))?;
    ctx.query_column(&format!(
        "DELETE FROM {prefix}commentmeta WHERE comment_id = {id}"
    ))?;
    ctx.query_column(&format!(
        "DELETE FROM {prefix}comments WHERE comment_ID = {id}"
    ))?;
    let post_id = Value::String(field(&comment, "comment_post_ID")).to_int();
    if count && post_id != 0 && field(&comment, "comment_approved") == b"1" {
        update_comment_count_now(ctx, post_id)?;
    }
    Ok(true)
}

/// wp_update_comment_count_now( $post_id ).
pub(crate) fn update_comment_count_now<C: RestContext>(
    ctx: &mut C,
    post_id: i64,
) -> Result<(), RestError> {
    let Some(post) = crate::posts::get_post(ctx, post_id)? else {
        return Ok(());
    };
    let ty = String::from_utf8_lossy(&field(&post, "post_type")).into_owned();
    require_unhooked(ctx, &format!("edit_post_{ty}"))?;
    let prefix = ctx.table_prefix();
    let count = ctx
        .query_column(&format!("SELECT COUNT(*) FROM {prefix}comments WHERE comment_post_ID = {post_id} AND comment_approved = '1' AND comment_type != 'note'"))?
        .into_iter()
        .next()
        .map(|n| Value::String(n).to_int())
        .unwrap_or(0);
    ctx.update_rows(
        "posts",
        &[("comment_count", Field::Int(count))],
        &[("ID", Field::Int(post_id))],
    )
    .map_err(model_error)?;
    Ok(())
}
