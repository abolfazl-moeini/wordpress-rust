//! WP_REST_Navigation_Fallback_Controller (`/wp-block-editor/v1/navigation-fallback`)
//! and WP_Navigation_Fallback::get_fallback: the most recently published
//! wp_navigation post, or a new one holding the default page list. Classic
//! menu conversion (WP_Classic_To_Block_Menu_Converter) is not ported and
//! refuses when classic menus exist.
use crate::url::rest_url;
use crate::{
    Links, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link, assoc, can,
    require_unhooked, unsupported,
};
use wprs_php::Value;

/// get_item_permissions_check.
pub(crate) fn permission<C: RestContext>(
    ctx: &mut C,
    q: &crate::params::Query,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    // $post_type->cap->create_posts and ->edit_posts are edit_theme_options.
    if !can(ctx, b"edit_theme_options", &[])?
        || !can(ctx, b"edit_theme_options", &[])?
        || !can(ctx, b"edit_posts", &[])?
    {
        return Ok(Err(RestErrorResponse {
            code: "rest_cannot_create",
            message: "Sorry, you are not allowed to create Navigation Menus as this user.",
            status: crate::auth_required_code(ctx),
        }));
    }
    // The route registers no arguments: `context` is read unvalidated.
    let edit = matches!(
        q.raw.get(&wprs_php::Key::from_bytes(b"context".to_vec())),
        Some(Value::String(c)) if c == b"edit"
    );
    if edit && !can(ctx, b"edit_theme_options", &[])? {
        return Ok(Err(RestErrorResponse {
            code: "rest_forbidden_context",
            message: "Sorry, you are not allowed to edit Navigation Menus as this user.",
            status: crate::auth_required_code(ctx),
        }));
    }
    Ok(Ok(()))
}

/// get_most_recently_published_navigation.
fn most_recent<C: RestContext>(ctx: &mut C) -> Result<Option<i64>, RestError> {
    for hook in [
        "pre_get_posts",
        "posts_pre_query",
        "posts_where",
        "posts_clauses",
        "posts_results",
        "the_posts",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let p = ctx.table_prefix();
    let ids = ctx.query_column(&format!(
        "SELECT {p}posts.ID FROM {p}posts WHERE 1=1 AND {p}posts.post_type = 'wp_navigation' AND (({p}posts.post_status = 'publish')) ORDER BY {p}posts.post_date DESC LIMIT 0, 1"
    ))?;
    Ok(ids.first().map(|id| Value::String(id.clone()).to_int()))
}

/// WP_Navigation_Fallback::get_fallback.
pub fn get_fallback<C: RestContext>(ctx: &mut C) -> Result<Option<i64>, RestError> {
    require_unhooked(ctx, "wp_navigation_should_create_fallback")?;
    if let Some(id) = most_recent(ctx)? {
        return Ok(Some(id));
    }
    // create_classic_menu_fallback: wp_get_nav_menus().
    let p = ctx.table_prefix();
    let menus = ctx.query_column(&format!(
        "SELECT COUNT(*) FROM {p}term_taxonomy WHERE taxonomy = 'nav_menu'"
    ))?;
    if menus.first().is_some_and(|n| n != b"0") {
        return unsupported("navigation fallbacks converted from classic menus");
    }
    // create_default_fallback: core/page-list is registered.
    let prepared: crate::post_save::Prepared = vec![
        ("post_content", b"<!-- wp:page-list /-->".to_vec()),
        ("post_title", b"Navigation".to_vec()),
        ("post_name", b"navigation".to_vec()),
        ("post_status", b"publish".to_vec()),
        ("post_type", b"wp_navigation".to_vec()),
    ];
    match crate::post_save::insert_post_with(
        ctx,
        &crate::posts::WP_NAVIGATION,
        None,
        &prepared,
        false,
        false,
    )? {
        Ok(_) => most_recent(ctx),
        Err(_) => Ok(None),
    }
}

/// get_item.
pub(crate) fn get_item<C: RestContext + 'static>(ctx: &mut C) -> Outcome {
    require_unhooked(ctx, "rest_prepare_wp_navigation")?;
    let Some(id) = get_fallback(ctx)? else {
        return Ok(Err(RestErrorResponse {
            code: "no_fallback_menu",
            message: "No fallback menu found.",
            status: 404,
        }));
    };
    let mut response = RestResponse::new(assoc(vec![("id", Value::Int(id))]));
    let mut links = Links::new();
    let href = rest_url(ctx, format!("/wp/v2/navigation/{id}").as_bytes())?;
    add_link(
        &mut links,
        "self",
        href,
        vec![("embeddable".into(), Value::Bool(true))],
    );
    response.links = links;
    Ok(Ok(response))
}

/// This module's REST handlers (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<crate::handlers::Handler<C>> {
    use crate::handlers::{Handler, READABLE};
    vec![Handler::new(
        "/wp-block-editor/v1/navigation-fallback",
        READABLE,
        |ctx, _| get_item(ctx),
    )]
}

/// The permission_callback of each endpoint.
pub(crate) fn permissions<C: RestContext>() -> Vec<crate::handlers::Permission<C>> {
    use crate::handlers::{Permission, READABLE};
    vec![Permission::new(
        "/wp-block-editor/v1/navigation-fallback",
        READABLE,
        |ctx, c| permission(ctx, c.query),
    )]
}
