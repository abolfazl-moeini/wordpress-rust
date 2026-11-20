//! The callbacks of the ported REST route handlers.
//!
//! Each endpoint module lists its own handlers in a `handlers()` function, the
//! way each WordPress controller registers its own routes in
//! `register_routes()`. Adding or porting a handler touches only that module.
//! [`all`] lists each module once; a new module adds one line there.
//!
//! The route table itself ([`crate::routes::ROUTES`]) is generated from the
//! reference installation and decides which routes exist (`rest_no_route`).
//! A registered route without a ported handler raises Unsupported.

use crate::media_writes::{Multipart, UploadedFile};
use crate::{Matched, Outcome, RestContext, params};
use wprs_php::PhpArray;

/// WP_REST_Server::READABLE.
pub(crate) const READABLE: &[&str] = &["GET"];
/// WP_REST_Server::CREATABLE.
pub(crate) const CREATABLE: &[&str] = &["POST"];
/// WP_REST_Server::EDITABLE.
pub(crate) const EDITABLE: &[&str] = &["POST", "PUT", "PATCH"];
/// WP_REST_Server::DELETABLE.
pub(crate) const DELETABLE: &[&str] = &["DELETE"];

/// What a handler callback receives besides the context: the request as
/// WP_REST_Request carries it after validation and the permission check.
pub(crate) struct Call<'a> {
    /// The matched route pattern, as registered.
    pub route: &'static str,
    pub matched: &'a Matched,
    /// The validated and sanitized query parameters.
    pub query: &'a params::Query,
    /// The raw request arguments (query string and body parameters).
    pub args: &'a PhpArray,
    /// The parsed multipart/form-data body, when the request had one.
    pub multipart: Option<&'a Multipart>,
    /// Every uploaded file field ( $_FILES ).
    pub files: &'a [(Vec<u8>, UploadedFile)],
}

pub(crate) type Callback<C> = fn(&mut C, &Call<'_>) -> Outcome;

/// One endpoint of a route: its methods and its callback.
pub(crate) struct Handler<C> {
    pub route: &'static str,
    pub methods: &'static [&'static str],
    pub callback: Callback<C>,
}

impl<C> Handler<C> {
    pub(crate) fn new(
        route: &'static str,
        methods: &'static [&'static str],
        callback: Callback<C>,
    ) -> Self {
        Handler {
            route,
            methods,
            callback,
        }
    }
}

/// Every module's handlers. Order does not matter: a route and method pair
/// has at most one handler.
fn all<C: RestContext + 'static>() -> Vec<Handler<C>> {
    [
        crate::block_patterns::handlers(),
        crate::comment_writes::handlers(),
        crate::comments::handlers(),
        crate::discovery::handlers(),
        crate::font_families::handlers(),
        crate::global_styles::handlers(),
        crate::index::handlers(),
        crate::media_edit::handlers(),
        crate::media_sideload::handlers(),
        crate::media_writes::handlers(),
        crate::navigation_fallback::handlers(),
        crate::oembed::handlers(),
        crate::post_deletes::handlers(),
        crate::post_save::handlers(),
        crate::posts::handlers(),
        crate::registries::handlers(),
        crate::revisions::handlers(),
        crate::search::handlers(),
        crate::settings::handlers(),
        crate::sidebars::handlers(),
        crate::site_health::handlers(),
        crate::templates::handlers(),
        crate::term_writes::handlers(),
        crate::terms::handlers(),
        crate::themes::handlers(),
        crate::url_details::handlers(),
        crate::users::handlers(),
        crate::view_config::handlers(),
        crate::widget_types::handlers(),
        crate::widgets::handlers(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The ported callback for `method` on `route`, if any.
pub(crate) fn find<C: RestContext + 'static>(route: &str, method: &str) -> Option<Callback<C>> {
    let mut found = all::<C>()
        .into_iter()
        .filter(|h| h.route == route && h.methods.contains(&method));
    let first = found.next();
    debug_assert!(
        found.next().is_none(),
        "two REST handlers for {method} {route}"
    );
    first.map(|h| h.callback)
}
