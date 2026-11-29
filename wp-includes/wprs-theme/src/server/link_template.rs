//! link-template.php functions that need the authentication context.

use crate::{Ctx, login};
use wprs_php::Value;
use wprs_query::Row;

type Result<T> = std::result::Result<T, String>;

/// get_delete_post_link( $post, '', $force_delete ): None when the post type is
/// unknown or the current user cannot delete the post. EMPTY_TRASH_DAYS keeps
/// its default (30).
pub(crate) fn get_delete_post_link(
    ctx: &mut Ctx,
    post: &Row,
    force_delete: bool,
) -> Result<Option<Vec<u8>>> {
    let post_type = wprs_feeds::content::field(post, "post_type");
    if wprs_model::registry::post_type(&post_type).is_none() {
        return Ok(None);
    }
    let id = wprs_query::wp_query::post_id(post);
    if !wprs_query::QueryContext::query_can(ctx, "delete_post", &[Value::Int(id)])
        .map_err(|e| e.to_string())?
    {
        return Ok(None);
    }
    // sprintf( $post_type_object->_edit_link, $post->ID ).
    let edit_link = match post_type.as_slice() {
        // The template link has two placeholders; PHP raises an ArgumentCountError.
        b"wp_template" | b"wp_template_part" => {
            return Err("delete links of template post types".into());
        }
        b"wp_navigation" => format!("site-editor.php?p=%2Fwp_navigation%2F{id}&canvas=edit"),
        b"wp_global_styles" => "site-editor.php?canvas=edit".to_string(),
        b"revision" => format!("revision.php?revision={id}"),
        b"nav_menu_item"
        | b"custom_css"
        | b"customize_changeset"
        | b"oembed_cache"
        | b"user_request"
        | b"wp_font_family"
        | b"wp_font_face" => String::new(),
        _ => format!("post.php?post={id}"),
    };
    let action = if force_delete { "delete" } else { "trash" };
    let url = login::admin_url(ctx, &edit_link, "admin")?;
    let url = login::add_query_arg(ctx, &[("action", Value::String(action.into()))], &url)?;
    let user = ctx.current_user;
    let nonce = wprs_auth::cookie::wp_create_nonce(
        ctx,
        &Value::String(format!("{action}-post_{id}").into_bytes()),
        user,
        b"",
    )
    .map_err(|e| format!("{e:?}"))?;
    let url = wprs_formatting::query_arg::wp_nonce_url(ctx, &url, &nonce, b"_wpnonce")?;
    login::filter(
        ctx,
        "get_delete_post_link",
        &url,
        &[Value::Int(id), Value::Bool(force_delete)],
    )
    .map(Some)
}

/// get_edit_bookmark_link( $link ): None when the current user cannot `manage_links`.
pub(crate) fn get_edit_bookmark_link(ctx: &mut Ctx, link_id: i64) -> Result<Option<Vec<u8>>> {
    if !wprs_query::QueryContext::query_can(ctx, "manage_links", &[]).map_err(|e| e.to_string())? {
        return Ok(None);
    }
    let mut location = login::admin_url(ctx, "link.php?action=edit&amp;link_id=", "admin")?;
    location.extend_from_slice(link_id.to_string().as_bytes());
    login::filter(
        ctx,
        "get_edit_bookmark_link",
        &location,
        &[Value::Int(link_id)],
    )
    .map(Some)
}
