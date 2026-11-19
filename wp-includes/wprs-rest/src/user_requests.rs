//! Personal data requests (the `user_request` post type): wp_get_user_request,
//! _wp_privacy_account_request_confirmed with the wp_update_post status
//! change it makes, and the `_wp_admin_notified` meta of
//! _wp_privacy_send_request_confirmation_notification.
use crate::post_save::{meta_values, timestamp, update_post_meta};
use crate::post_writes::{field, model_error, sanitize_saved_row, site_time};
use crate::{RestContext, RestError, cron, posts, require_unhooked, unsupported};
use wprs_db::Field;
use wprs_php::Value;

/// class-wp-user-request.php::WP_User_Request, the fields the ported
/// callers read.
#[derive(Clone, Debug)]
pub struct UserRequest {
    pub id: i64,
    pub user_id: i64,
    /// post_title.
    pub email: Vec<u8>,
    /// post_name.
    pub action_name: Vec<u8>,
    pub status: Vec<u8>,
    /// strtotime( post_modified_gmt ).
    pub modified_timestamp: i64,
    /// post_password: the wp_fast_hash() of the emailed key.
    pub confirm_key: Vec<u8>,
}

/// user.php::wp_get_user_request( $request_id ): None unless the post is a
/// user_request.
pub fn get_user_request<C: RestContext>(
    ctx: &mut C,
    id: i64,
) -> Result<Option<UserRequest>, RestError> {
    if id <= 0 {
        return Ok(None);
    }
    let Some(post) = posts::get_post(ctx, id)? else {
        return Ok(None);
    };
    if field(&post, "post_type") != b"user_request" {
        return Ok(None);
    }
    let modified = field(&post, "post_modified_gmt");
    if modified.is_empty() || modified == b"0000-00-00 00:00:00" {
        return unsupported("user requests without a modified date");
    }
    Ok(Some(UserRequest {
        id,
        user_id: Value::String(field(&post, "post_author")).to_int(),
        email: field(&post, "post_title"),
        action_name: field(&post, "post_name"),
        status: field(&post, "post_status"),
        modified_timestamp: timestamp(&modified)?,
        confirm_key: field(&post, "post_password"),
    }))
}

/// user.php::_wp_privacy_account_request_confirmed( $request_id ).
pub fn wp_privacy_account_request_confirmed<
    C: RestContext + wprs_options::transients::TransientContext,
>(
    ctx: &mut C,
    id: i64,
) -> Result<(), RestError> {
    let Some(request) = get_user_request(ctx, id)? else {
        return Ok(());
    };
    if !matches!(
        request.status.as_slice(),
        b"request-pending" | b"request-failed"
    ) {
        return Ok(());
    }
    let now = wprs_auth::cookie::AuthContext::now(ctx);
    update_post_meta(
        ctx,
        id,
        "_wp_user_request_confirmed_timestamp",
        now.to_string().as_bytes(),
    )?;
    update_status(ctx, id, b"request-confirmed")
}

/// (bool) get_post_meta( $request_id, '_wp_admin_notified', true ).
pub fn user_request_admin_notified<C: RestContext>(
    ctx: &mut C,
    id: i64,
) -> Result<bool, RestError> {
    Ok(meta_values(ctx, id, "_wp_admin_notified")?
        .first()
        .is_some_and(|value| Value::String(value.clone()).to_bool()))
}

/// update_post_meta( $request_id, '_wp_admin_notified', true ).
pub fn mark_user_request_admin_notified<C: RestContext>(
    ctx: &mut C,
    id: i64,
) -> Result<(), RestError> {
    update_post_meta(ctx, id, "_wp_admin_notified", b"1")
}

/// sanitize_key() leaves the value unchanged.
fn plain_key(value: &[u8]) -> bool {
    value
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

/// wp_update_post( array( 'ID' => $id, 'post_status' => $status ) ) for a
/// user_request: wp_insert_post re-saves the stored row through
/// sanitize_post( 'db' ), sets the modified dates and fires the update hooks.
/// For this post type (no editor, revisions or taxonomies; not viewable) the
/// core default callbacks reduce to wp_clear_scheduled_hook(
/// 'publish_future_post' ) and __clear_multi_author_cache's
/// delete_transient( 'is_multi_author' ). Rows outside that shape refuse.
fn update_status<C: RestContext + wprs_options::transients::TransientContext>(
    ctx: &mut C,
    id: i64,
    status: &[u8],
) -> Result<(), RestError> {
    for hook in [
        "wp_insert_post_empty_content",
        "wp_insert_post_parent",
        "wp_insert_post_data",
        "pre_post_insert",
        "pre_post_update",
        "transition_post_status",
        "edit_post",
        "edit_post_user_request",
        "post_updated",
        "save_post",
        "save_post_user_request",
        "wp_insert_post",
        "wp_after_insert_post",
        "clean_post_cache",
        "title_save_pre",
        "content_save_pre",
        "excerpt_save_pre",
        "content_filtered_save_pre",
        "pre_post_title",
        "pre_post_content",
        "pre_post_excerpt",
        "pre_post_status",
        "pre_post_type",
        "pre_post_comment_status",
        "pre_post_ping_status",
        "pre_post_name",
        "name_save_pre",
        "pre_post_password",
        "pre_post_parent",
        "pre_post_date",
        "pre_post_date_gmt",
        "pre_post_modified",
        "pre_post_modified_gmt",
        "pre_post_to_ping",
        "pre_post_pinged",
        "pre_post_mime_type",
        "wp_unique_post_slug",
        "delete_transient_is_multi_author",
        "delete_transient",
        "deleted_transient",
    ] {
        require_unhooked(ctx, hook)?;
    }
    if wprs_options::get(ctx, "use_balanceTags", None)?.to_bool() {
        return unsupported("user request updates with automatic tag balancing");
    }
    let Some(mut row) = posts::get_post(ctx, id)? else {
        return Err(RestError::Database);
    };
    let old_status = field(&row, "post_status");
    for hook in [
        format!(
            "{}_to_{}",
            String::from_utf8_lossy(&old_status),
            String::from_utf8_lossy(status)
        ),
        format!("{}_user_request", String::from_utf8_lossy(status)),
    ] {
        require_unhooked(ctx, &hook)?;
    }
    // sanitize_post( 'db' ): title/content/excerpt; the others must be values
    // their default filters (sanitize_key, sanitize_mime_type, ...) keep.
    sanitize_saved_row(ctx, &mut row)?;
    let unchanged_keys = ["post_type", "comment_status", "ping_status", "post_name"]
        .iter()
        .all(|name| plain_key(&field(&row, name)))
        && plain_key(status);
    if !unchanged_keys
        || !field(&row, "post_content_filtered").is_empty()
        || !field(&row, "post_mime_type").is_empty()
        || !field(&row, "to_ping").is_empty()
        || field(&row, "post_parent") != b"0"
        || field(&row, "post_name").is_empty()
    {
        return unsupported("user requests outside the default stored shape");
    }
    let comment_status = match field(&row, "comment_status") {
        value if value.is_empty() => b"closed".to_vec(),
        value => value,
    };
    let now = wprs_auth::cookie::AuthContext::now(ctx);
    let modified = site_time(ctx, now)?;
    let modified_gmt = wprs_php::date::gmdate_mysql(now).into_bytes();
    ctx.update_rows(
        "posts",
        &[
            ("post_title", Field::Text(field(&row, "post_title"))),
            ("post_content", Field::Text(field(&row, "post_content"))),
            ("post_excerpt", Field::Text(field(&row, "post_excerpt"))),
            ("post_status", Field::Text(status.to_vec())),
            ("comment_status", Field::Text(comment_status)),
            ("post_modified", Field::Text(modified)),
            ("post_modified_gmt", Field::Text(modified_gmt)),
        ],
        &[("ID", Field::Int(id))],
    )
    .map_err(model_error)?;
    // wp_transition_post_status: _transition_post_status (the guid and
    // lastpostmodified branches need 'publish'; the count cache is not
    // persistent) and __clear_multi_author_cache.
    cron::clear_scheduled_hook(ctx, "publish_future_post", &[id])?;
    wprs_options::transients::delete(ctx, "is_multi_author")?;
    Ok(())
}
