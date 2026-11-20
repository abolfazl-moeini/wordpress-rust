//! Permission callbacks of controllers whose handlers are not ported.
//!
//! Every one of these checks a capability that a logged-out request lacks, so
//! the response is the controller's WP_Error with rest_authorization_required_code().
//! A request that passes the check reaches a handler that is `Unsupported`.
use crate::{RestContext, RestError, RestErrorResponse, auth_required_code, can};

type Check = Result<Result<(), RestErrorResponse>, RestError>;

fn require<C: RestContext>(
    ctx: &mut C,
    caps: &[&[u8]],
    code: &'static str,
    message: &'static str,
) -> Check {
    for cap in caps {
        if !can(ctx, cap, &[])? {
            return Ok(Err(RestErrorResponse {
                code,
                message,
                status: auth_required_code(ctx),
            }));
        }
    }
    Ok(Ok(()))
}

/// The edit_posts check shared by block types, the pattern directory and the
/// icon controllers. Their loop over every show_in_rest post type's own
/// edit_posts capability only grants what a role or capability filter adds
/// for a logged-out user, and only a logged-out request reaches it.
fn edit_posts<C: RestContext>(ctx: &mut C, code: &'static str, message: &'static str) -> Check {
    require(ctx, &[b"edit_posts"], code, message)
}

/// WP_REST_Menu_Items_Controller::check_has_read_only_access.
pub(crate) fn menu_read_access<C: RestContext>(ctx: &mut C) -> Check {
    crate::require_unhooked(ctx, "rest_menu_read_access")?;
    for cap in [&b"edit_theme_options"[..], b"edit_posts"] {
        if can(ctx, cap, &[])? {
            return Ok(Ok(()));
        }
    }
    for ty in crate::users::REST_POST_TYPES {
        if let Some(cap) = wprs_auth::capabilities::post_type(ty.as_bytes())
            .and_then(|caps| caps.get("edit_posts"))
            && can(ctx, cap.as_bytes(), &[])?
        {
            return Ok(Ok(()));
        }
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_view",
        message: "Sorry, you are not allowed to view menu items.",
        status: auth_required_code(ctx),
    }))
}

fn is_icons(route: &str) -> bool {
    route.starts_with("/wp/v2/icons/")
}

/// The permission_callback of a route, or None when the route is not in this module.
pub(crate) fn permission<C: RestContext>(
    ctx: &mut C,
    route: &str,
    method: &str,
) -> Result<Option<Result<(), RestErrorResponse>>, RestError> {
    let check = match (route, method) {
        ("/wp/v2/block-types", "GET") => edit_posts(
            ctx,
            "rest_block_type_cannot_view",
            "Sorry, you are not allowed to manage block types.",
        ),
        (r, "GET") if r.starts_with("/wp/v2/block-types/") => edit_posts(
            ctx,
            "rest_block_type_cannot_view",
            "Sorry, you are not allowed to manage block types.",
        ),
        ("/wp/v2/pattern-directory/patterns", "GET") => edit_posts(
            ctx,
            "rest_pattern_directory_cannot_view",
            "Sorry, you are not allowed to browse the local block pattern directory.",
        ),
        ("/wp/v2/icons", "GET") => edit_posts(
            ctx,
            "rest_cannot_view",
            "Sorry, you are not allowed to view the registered icons.",
        ),
        (r, "GET") if is_icons(r) => edit_posts(
            ctx,
            "rest_cannot_view",
            "Sorry, you are not allowed to view the registered icons.",
        ),
        ("/wp/v2/icon-collections", "GET") => edit_posts(
            ctx,
            "rest_cannot_view",
            "Sorry, you are not allowed to view the registered icon collections.",
        ),
        (r, "GET") if r.starts_with("/wp/v2/icon-collections/") => edit_posts(
            ctx,
            "rest_cannot_view",
            "Sorry, you are not allowed to view the registered icon collections.",
        ),
        ("/wp/v2/plugins", "GET") => require(
            ctx,
            &[b"activate_plugins"],
            "rest_cannot_view_plugins",
            "Sorry, you are not allowed to manage plugins for this site.",
        ),
        ("/wp/v2/plugins", "POST") => require(
            ctx,
            &[b"install_plugins"],
            "rest_cannot_install_plugin",
            "Sorry, you are not allowed to install plugins on this site.",
        ),
        (r, "GET") if r.starts_with("/wp/v2/plugins/") => require(
            ctx,
            &[b"activate_plugins"],
            "rest_cannot_view_plugin",
            "Sorry, you are not allowed to manage plugins for this site.",
        ),
        (r, "POST" | "PUT" | "PATCH") if r.starts_with("/wp/v2/plugins/") => require(
            ctx,
            &[b"activate_plugins"],
            "rest_cannot_manage_plugins",
            "Sorry, you are not allowed to manage plugins for this site.",
        ),
        (r, "DELETE") if r.starts_with("/wp/v2/plugins/") => require(
            ctx,
            &[b"activate_plugins", b"delete_plugins"],
            "rest_cannot_manage_plugins",
            "Sorry, you are not allowed to manage plugins for this site.",
        ),
        ("/wp/v2/block-directory/search", "GET") => require(
            ctx,
            &[b"install_plugins", b"activate_plugins"],
            "rest_block_directory_cannot_view",
            "Sorry, you are not allowed to browse the block directory.",
        ),
        ("/oembed/1.0/proxy", "GET") => require(
            ctx,
            &[b"edit_posts"],
            "rest_forbidden",
            "Sorry, you are not allowed to make proxied oEmbed requests.",
        ),
        ("/wp-block-editor/v1/export", "GET") => require(
            ctx,
            &[b"export"],
            "rest_cannot_export_templates",
            "Sorry, you are not allowed to export templates and template parts.",
        ),
        (
            r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)/encode"#
            | r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)/render"#,
            "POST",
        ) => crate::widgets::manage_permission(ctx),
        (
            "/wp-abilities/v1/categories"
            | "/wp-abilities/v1/abilities"
            | r#"/wp-abilities/v1/categories/(?P<slug>[a-z0-9]+(?:-[a-z0-9]+)*)"#
            | r#"/wp-abilities/v1/abilities/(?P<name>[a-zA-Z0-9\-\/]+)"#,
            "GET",
        ) => {
            // A bool false from the callback becomes rest_forbidden.
            if can(ctx, b"read", &[])? {
                Ok(Ok(()))
            } else {
                let mut error = crate::forbidden();
                error.status = auth_required_code(ctx);
                Ok(Err(error))
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(check?))
}

/// The abilities core registers on wp_abilities_api_init (wp_register_core_abilities).
const CORE_ABILITIES: &[&[u8]] = &[
    b"core/get-site-info",
    b"core/get-user-info",
    b"core/get-environment-info",
];

/// WP_REST_Abilities_V1_Run_Controller::check_ability_permissions for a name
/// that is no registered ability.
pub(crate) fn run_permission(name: &[u8]) -> Result<Result<(), RestErrorResponse>, RestError> {
    if CORE_ABILITIES.contains(&name) {
        return crate::unsupported("running a registered ability");
    }
    Ok(Err(RestErrorResponse {
        code: "rest_ability_not_found",
        message: "Ability not found.",
        status: 404,
    }))
}

/// The registered argument names of a gated route; a request that supplies
/// one is `Unsupported`, as its validation is not ported.
pub(crate) fn unported_args(route: &str) -> Option<&'static [&'static str]> {
    Some(match route {
        "/wp/v2/block-types" => &["context", "namespace"],
        r if r.starts_with("/wp/v2/block-types/") => &["context", "namespace", "name"],
        "/wp/v2/pattern-directory/patterns" => &[
            "context", "per_page", "search", "category", "keyword", "slug", "offset", "order",
            "orderby",
        ],
        "/wp/v2/icons" => &["context", "per_page", "page", "search", "collection"],
        r if is_icons(r) => &["context", "collection", "name"],
        "/wp/v2/icon-collections" => &["context", "per_page", "page", "search"],
        r if r.starts_with("/wp/v2/icon-collections/") => &["context", "slug"],
        "/wp/v2/plugins" => &["context", "search", "status", "slug", "page", "per_page"],
        r if r.starts_with("/wp/v2/plugins/") => &["context", "plugin", "status"],
        "/wp/v2/block-directory/search" => &["context", "term", "search"],
        "/wp-block-editor/v1/export" => &[],
        "/oembed/1.0/proxy" => &["url", "format", "maxwidth", "maxheight", "discover"],
        r if r.starts_with("/wp/v2/widget-types/")
            && (r.ends_with("/encode") || r.ends_with("/render")) =>
        {
            &["id", "instance", "form_data"]
        }
        "/wp-abilities/v1/categories" => &["context", "page", "per_page"],
        "/wp-abilities/v1/abilities" => &["context", "page", "per_page", "category"],
        r if r.starts_with("/wp-abilities/v1/categories/") => &["slug", "context"],
        r if r.starts_with("/wp-abilities/v1/abilities/") && !r.ends_with("/run") => {
            &["name", "context"]
        }
        // `input` accepts every JSON type; `name` is the URL's.
        r if r.starts_with("/wp-abilities/v1/abilities/") => &[],
        // slug (string, required) and the optional is_active and template_prefix
        // matter only to the handler, which a logged-out request never reaches.
        "/wp/v2/template-parts/lookup" => &[],
        _ => return None,
    })
}

/// Required arguments (has_valid_params reports a missing one before the
/// permission callback runs).
pub(crate) fn required_args(route: &str, method: &str) -> &'static [&'static str] {
    match (route, method) {
        ("/wp/v2/block-directory/search", "GET") => &["term"],
        ("/wp/v2/plugins", "POST") => &["slug"],
        ("/oembed/1.0/proxy", "GET") => &["url"],
        ("/batch/v1", "POST") => &["requests"],
        ("/wp/v2/template-parts/lookup", "GET") => &["slug"],
        ("/wp/v2/menus" | "/wp/v2/wp_pattern_category", "POST") => &["name"],
        (r"/wp/v2/media/(?P<id>[\d]+)/edit", "POST") => &["src"],
        _ => &[],
    }
}
