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

fn is_icons(route: &str) -> bool {
    route.starts_with("/wp/v2/icons/")
}

/// The permission_callback of a gated route, or None when the route is not in this module.
fn rule(route: &str, method: &str) -> Option<Rule> {
    Some(match (route, method) {
        ("/wp/v2/block-types", "GET") => Rule::EditPosts(
            "rest_block_type_cannot_view",
            "Sorry, you are not allowed to manage block types.",
        ),
        (r, "GET") if r.starts_with("/wp/v2/block-types/") => Rule::EditPosts(
            "rest_block_type_cannot_view",
            "Sorry, you are not allowed to manage block types.",
        ),
        ("/wp/v2/pattern-directory/patterns", "GET") => Rule::EditPosts(
            "rest_pattern_directory_cannot_view",
            "Sorry, you are not allowed to browse the local block pattern directory.",
        ),
        ("/wp/v2/icons", "GET") => Rule::EditPosts(
            "rest_cannot_view",
            "Sorry, you are not allowed to view the registered icons.",
        ),
        (r, "GET") if is_icons(r) => Rule::EditPosts(
            "rest_cannot_view",
            "Sorry, you are not allowed to view the registered icons.",
        ),
        ("/wp/v2/icon-collections", "GET") => Rule::EditPosts(
            "rest_cannot_view",
            "Sorry, you are not allowed to view the registered icon collections.",
        ),
        (r, "GET") if r.starts_with("/wp/v2/icon-collections/") => Rule::EditPosts(
            "rest_cannot_view",
            "Sorry, you are not allowed to view the registered icon collections.",
        ),
        ("/wp/v2/plugins", "GET") => Rule::Require(
            &[b"activate_plugins"],
            "rest_cannot_view_plugins",
            "Sorry, you are not allowed to manage plugins for this site.",
        ),
        ("/wp/v2/plugins", "POST") => Rule::Require(
            &[b"install_plugins"],
            "rest_cannot_install_plugin",
            "Sorry, you are not allowed to install plugins on this site.",
        ),
        (r, "GET") if r.starts_with("/wp/v2/plugins/") => Rule::Require(
            &[b"activate_plugins"],
            "rest_cannot_view_plugin",
            "Sorry, you are not allowed to manage plugins for this site.",
        ),
        (r, "POST" | "PUT" | "PATCH") if r.starts_with("/wp/v2/plugins/") => Rule::Require(
            &[b"activate_plugins"],
            "rest_cannot_manage_plugins",
            "Sorry, you are not allowed to manage plugins for this site.",
        ),
        (r, "DELETE") if r.starts_with("/wp/v2/plugins/") => Rule::Require(
            &[b"activate_plugins", b"delete_plugins"],
            "rest_cannot_manage_plugins",
            "Sorry, you are not allowed to manage plugins for this site.",
        ),
        ("/wp/v2/block-directory/search", "GET") => Rule::Require(
            &[b"install_plugins", b"activate_plugins"],
            "rest_block_directory_cannot_view",
            "Sorry, you are not allowed to browse the block directory.",
        ),
        ("/oembed/1.0/proxy", "GET") => Rule::Require(
            &[b"edit_posts"],
            "rest_forbidden",
            "Sorry, you are not allowed to make proxied oEmbed requests.",
        ),
        ("/wp-block-editor/v1/export", "GET") => Rule::Require(
            &[b"export"],
            "rest_cannot_export_templates",
            "Sorry, you are not allowed to export templates and template parts.",
        ),
        (
            r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)/encode"#
            | r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)/render"#,
            "POST",
        ) => Rule::ManageWidgets,
        (
            "/wp-abilities/v1/categories"
            | "/wp-abilities/v1/abilities"
            | r#"/wp-abilities/v1/categories/(?P<slug>[a-z0-9]+(?:-[a-z0-9]+)*)"#
            | r#"/wp-abilities/v1/abilities/(?P<name>[a-zA-Z0-9\-\/]+)"#,
            "GET",
        ) => Rule::Read,
        (r#"/wp-abilities/v1/abilities/(?P<name>[a-zA-Z0-9\-\/]+?)/run"#, _) => Rule::AbilityRun,
        _ => return None,
    })
}

/// What a gated route's permission_callback checks.
enum Rule {
    /// [`edit_posts`] with the controller's error.
    EditPosts(&'static str, &'static str),
    /// Every capability, else the controller's error.
    Require(&'static [&'static [u8]], &'static str, &'static str),
    /// WP_REST_Widgets_Controller::permissions_check.
    ManageWidgets,
    /// The abilities read check (`read`; a bool false becomes rest_forbidden).
    Read,
    /// WP_REST_Abilities_V1_Run_Controller::check_ability_permissions.
    AbilityRun,
}

fn check<C: RestContext>(ctx: &mut C, c: &crate::handlers::Check<'_>, method: &str) -> Check {
    let Some(rule) = rule(c.route, method) else {
        return crate::unsupported(format!("REST route {method} {}", c.route));
    };
    match rule {
        Rule::EditPosts(code, message) => edit_posts(ctx, code, message),
        Rule::Require(caps, code, message) => require(ctx, caps, code, message),
        Rule::ManageWidgets => crate::widgets::manage_permission(ctx),
        Rule::Read => {
            if can(ctx, b"read", &[])? {
                Ok(Ok(()))
            } else {
                let mut error = crate::forbidden();
                error.status = auth_required_code(ctx);
                Ok(Err(error))
            }
        }
        Rule::AbilityRun => run_permission(c.matched.param("name").unwrap_or_default()),
    }
}

/// The permission_callback of every gated route and method (see
/// `crate::handlers`): the routes of the reference's route table that
/// [`rule`] covers.
pub(crate) fn permissions<C: RestContext>() -> Vec<crate::handlers::Permission<C>> {
    use crate::handlers::{Permission, PermissionCallback};
    fn callback<C: RestContext>(method: &str) -> Option<PermissionCallback<C>> {
        Some(match method {
            "GET" => |ctx, c| check(ctx, c, "GET"),
            "POST" => |ctx, c| check(ctx, c, "POST"),
            "PUT" => |ctx, c| check(ctx, c, "PUT"),
            "PATCH" => |ctx, c| check(ctx, c, "PATCH"),
            "DELETE" => |ctx, c| check(ctx, c, "DELETE"),
            _ => return None,
        })
    }
    let mut out = Vec::new();
    for (route, methods) in crate::routes::ROUTES {
        for (i, method) in methods.iter().enumerate() {
            if rule(route, method).is_some()
                && let Some(callback) = callback::<C>(method)
            {
                out.push(Permission::new(route, &methods[i..=i], callback));
            }
        }
    }
    out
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

/// Whether `context=edit` is accepted on a gated route: every one of these
/// checks a capability a logged-out request lacks (the permission callback
/// does not read the context), and a logged-in request reaches a handler that
/// is `Unsupported`.
pub(crate) fn edit_context(route: &str) -> bool {
    matches!(
        route,
        "/wp/v2/block-types"
            | r#"/wp/v2/block-types/(?P<namespace>[a-zA-Z0-9_-]+)"#
            | r#"/wp/v2/block-types/(?P<namespace>[a-zA-Z0-9_-]+)/(?P<name>[a-zA-Z0-9_-]+)"#
            | "/wp/v2/icons"
            | "/wp/v2/icon-collections"
            | "/wp/v2/plugins"
            | "/wp-abilities/v1/categories"
            | "/wp-abilities/v1/abilities"
            | "/wp/v2/pattern-directory/patterns"
    ) || route.starts_with("/wp/v2/icons/")
        || route.starts_with("/wp/v2/icon-collections/")
        || route.starts_with("/wp/v2/plugins/")
}

/// The registered argument names of a gated route whose validation is not
/// ported (the others are in `params::gated_args`); a request that supplies
/// one is `Unsupported`.
pub(crate) fn unported_args(route: &str) -> Option<&'static [&'static str]> {
    Some(match route {
        "/wp-block-editor/v1/export" => &[],
        // The item route registers `name` only (the URL's); `input` of /run
        // accepts every JSON type.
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
