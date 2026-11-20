#![forbid(unsafe_code)]
//! WP_REST_Server front controller (rest-api.php::rest_api_loaded and
//! class-wp-rest-server.php::serve_request/dispatch) for anonymous GET
//! requests on plain permalinks, plus the ported wp/v2 endpoints.
//!
//! Scope: the request may carry only the `rest_route` query parameter.
//! JSONP, envelopes, embedding, `_fields`, method overrides, CORS origins,
//! authenticated users and callbacks on object-valued REST filters are not
//! ported and raise [`RestError::Unsupported`] before any output is produced.
//! Routes that are registered by core but not ported also raise Unsupported,
//! so an unported endpoint is never reported as `rest_no_route`.
pub mod auth_cookies;
mod batch;
mod block_patterns;
mod comment_deletes;
pub use comment_deletes::{
    delete_or_trash_comment, set_comment_status, spam_comment, trash_comment, unspam_comment,
    untrash_comment,
};
mod comment_note_meta;
mod comment_writes;
mod comments;
mod cron;
pub use cron::wp_cron;
mod cron_core_hooks;
mod discovery;
mod font_families;
mod gated;
mod global_styles;
pub use global_styles::get_or_create_user_global_styles_post_id;
mod index;
pub use post_deletes::{wp_delete_post_unforced, wp_delete_post_unforced_check};
pub use post_save::{gmt_from_date, wp_insert_draft_page, wp_update_post_fields};
pub use users_delete::wp_delete_user;
pub mod json;
mod media;
mod media_edit;
mod media_sideload;
pub mod media_writes;
mod menu_items;
pub mod navigation_fallback;
mod oembed;
mod options;
mod params;
mod post_deletes;
mod post_save;
mod post_updates;
mod post_writes;
mod posts;
mod registries;
mod revisions;
pub mod routes;
mod search;
mod settings;
mod sidebars;
mod site_health;
mod site_terms;
mod templates;
mod term_writes;
mod widget_types;
mod widgets;
pub use term_writes::{
    Deleted, TermError, TermUpdate, wp_delete_term, wp_insert_term, wp_update_term,
};
mod terms;
mod themes;
mod type_objects;
pub mod url;
mod url_details;
mod user_requests;
pub use user_requests::{
    REQUEST_TYPES, UserRequest, get_user_request, mark_user_request_admin_notified,
    mark_user_request_user_notified, user_request_admin_notified, user_request_user_notified,
    wp_create_user_request, wp_delete_user_request, wp_generate_user_request_key,
    wp_personal_data_cleanup_requests, wp_privacy_account_request_confirmed,
    wp_privacy_completed_request,
};
mod users;
mod users_create;
mod users_delete;
mod users_update;
mod view_config;

use indexmap::IndexMap;
use std::fmt;
use wprs_feeds::{FeedContext, FeedError, Response};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestError {
    Unsupported(String),
    Database,
}
impl fmt::Display for RestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(part) => write!(f, "REST behavior is not implemented: {part}"),
            Self::Database => f.write_str("REST database operation failed"),
        }
    }
}
impl std::error::Error for RestError {}
pub(crate) fn unsupported<T>(part: impl Into<String>) -> Result<T, RestError> {
    Err(RestError::Unsupported(part.into()))
}
impl From<FeedError> for RestError {
    fn from(error: FeedError) -> Self {
        match error {
            FeedError::Database => Self::Database,
            FeedError::Unsupported(part) => Self::Unsupported(part),
        }
    }
}
impl From<wprs_query::QueryError> for RestError {
    fn from(error: wprs_query::QueryError) -> Self {
        match error {
            wprs_query::QueryError::Database => Self::Database,
            other => Self::Unsupported(other.to_string()),
        }
    }
}
impl From<wprs_options::OptionError> for RestError {
    fn from(error: wprs_options::OptionError) -> Self {
        Self::Unsupported(error.to_string())
    }
}
impl From<wprs_php::pcre::PcreError> for RestError {
    fn from(error: wprs_php::pcre::PcreError) -> Self {
        Self::Unsupported(error.to_string())
    }
}

pub trait RestContext:
    FeedContext
    + wprs_theme::ThemeContext
    + wprs_auth::cookie::AuthContext
    + wprs_auth::cookie::SessionStore
    + wprs_auth::capabilities::CapabilityContext
    + wprs_model::RowContext
    + wprs_model::user::UserContext
    + wprs_mail::MailContext
    + wprs_options::OptionsWriteContext
{
    /// wp_set_current_user.
    fn set_current_user(&mut self, user_id: u64);
    /// get_http_origin(): the request's Origin header, if any.
    fn http_origin(&self) -> Option<Vec<u8>>;
    /// `$_SERVER['HTTP_X_HTTP_METHOD_OVERRIDE']`, if sent.
    fn method_override(&self) -> Option<Vec<u8>>;
    /// `$_SERVER['REQUEST_METHOD']`.
    fn request_method(&self) -> &str;
    /// `$_COOKIE[$name]`.
    fn cookie(&self, name: &[u8]) -> Option<&[u8]>;
    /// The names of all request cookies.
    fn cookie_names(&self) -> Vec<&[u8]>;
    /// `$_SERVER['HTTP_X_WP_NONCE']`.
    fn wp_nonce_header(&self) -> Option<&[u8]>;
    /// Whether the request carries an Authorization header.
    fn has_authorization(&self) -> bool;
    fn request_body(&self) -> (&[u8], Option<&[u8]>) {
        (&[], None)
    }
    /// `$_SERVER['REMOTE_ADDR']`.
    fn remote_addr(&self) -> Option<Vec<u8>> {
        None
    }
    /// A request header by lower-case name (`$_SERVER['HTTP_*']`).
    fn request_header(&self, _name: &str) -> Option<Vec<u8>> {
        None
    }
    /// WP_CONTENT_DIR . '/uploads', where uploads are written.
    fn uploads_basedir(&self) -> Option<std::path::PathBuf> {
        None
    }
    /// A configured EMPTY_TRASH_DAYS/WP_POST_REVISIONS-style constant whose
    /// write behaviour is not ported; writes refuse while one is set.
    fn unported_write_constant(&self) -> Option<&'static str> {
        None
    }
    /// WP_Site_Health::get_test_{check}() for the REST test routes.
    fn site_health_test(&mut self, check: &str) -> Result<serde_json::Value, String> {
        Err(format!("the Site Health {check} test"))
    }
    /// WP_Debug_Data::get_sizes() shaped as the directory-sizes route returns
    /// it; Err(sizes) when the total is not available.
    fn site_health_sizes(
        &mut self,
    ) -> Result<Result<serde_json::Value, serde_json::Value>, String> {
        Err("Site Health directory sizes".into())
    }
    /// l10n.php::get_available_languages() (WP_LANG_DIR `.mo` files).
    fn available_languages(&mut self) -> Result<Vec<Vec<u8>>, String> {
        Err("get_available_languages".into())
    }
    /// The comment write of WP_REST_Comments_Controller::create_item:
    /// wp_allow_comment( $comment, true ), then
    /// wp_insert_comment( wp_filter_comment( wp_slash( $comment ) ) ).
    fn insert_rest_comment(&mut self, _comment: &NewRestComment) -> Result<CommentInsert, String> {
        Err("REST comment creation".into())
    }
    /// wp_update_comment( wp_slash( $prepared_args ), true ) for the
    /// controller's update_item: Ok(false) when no comment was found.
    fn update_rest_comment(&mut self, _update: &RestCommentUpdate) -> Result<bool, String> {
        Err("REST comment updates".into())
    }
    /// wp_set_comment_status()'s 'approve' case adds
    /// wp_new_comment_notify_postauthor to the wp_set_comment_status action
    /// for the rest of the request. Called before the write with the status
    /// being set (`approving` for 'approve'/'1'): records the add_action and
    /// refuses what the callback could not do. Default: mail is unavailable.
    fn comment_status_notify_check(
        &mut self,
        _comment_id: i64,
        _status: &[u8],
        approving: bool,
    ) -> Result<(), String> {
        if approving {
            Err("approving comments (post author notification mail)".into())
        } else {
            Ok(())
        }
    }
    /// do_action( 'wp_set_comment_status', $comment_id, $status ) with the
    /// callback above when it was added.
    fn comment_status_set(&mut self, _comment_id: i64) -> Result<(), String> {
        Ok(())
    }
}

/// update_item's prepared arguments (unslashed); `comment_author_IP` and
/// the user agent come from the request in the binary.
#[derive(Debug, Clone, Default)]
pub struct RestCommentUpdate {
    pub id: i64,
    pub content: Option<Vec<u8>>,
    pub author: Option<Vec<u8>>,
    pub email: Option<Vec<u8>>,
    pub url: Option<Vec<u8>>,
    pub user_id: Option<i64>,
    pub parent: Option<i64>,
    /// comment_post_ID (only the new post's comment count is updated).
    pub post_id: Option<i64>,
    /// comment_date (wp_update_comment recomputes the GMT date from it).
    pub date: Option<Vec<u8>>,
    /// A moderator's `author_ip` (else REMOTE_ADDR or 127.0.0.1).
    pub ip: Option<Vec<u8>>,
    /// The sanitized `author_user_agent` (else the User-Agent header).
    pub agent: Option<Vec<u8>>,
}

/// A REST comment ready for wp_allow_comment (unslashed values).
#[derive(Debug, Clone, Default)]
pub struct NewRestComment {
    pub post_id: i64,
    pub parent: i64,
    pub user_id: i64,
    pub author: Vec<u8>,
    pub email: Vec<u8>,
    pub url: Vec<u8>,
    pub content: Vec<u8>,
    pub agent: Vec<u8>,
    /// A moderator's `author_ip` (else REMOTE_ADDR or 127.0.0.1).
    pub ip: Option<Vec<u8>>,
    /// comment_type 'note': approved without wp_allow_comment.
    pub note: bool,
    /// comment_date when the request set one (else the current local time).
    pub date: Option<Vec<u8>>,
    pub date_gmt: Vec<u8>,
}

/// The outcome of insert_rest_comment.
#[derive(Debug, Clone)]
pub enum CommentInsert {
    Inserted(i64),
    /// wp_allow_comment's WP_Error: code and (filtered) message.
    Refused {
        code: &'static str,
        message: Vec<u8>,
    },
}

pub(crate) fn text(bytes: &[u8]) -> Value {
    Value::String(bytes.to_vec())
}
pub(crate) fn assoc(pairs: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
    }
    Value::Array(array)
}
pub(crate) fn list(items: Vec<Value>) -> Value {
    let mut array = PhpArray::new();
    for (i, item) in items.into_iter().enumerate() {
        array.insert(Key::Int(i as i64), item);
    }
    Value::Array(array)
}
pub(crate) fn string_of(value: Value, what: &str) -> Result<Vec<u8>, RestError> {
    match value {
        Value::String(s) => Ok(s),
        _ => unsupported(format!("non-string {what}")),
    }
}
/// Object-valued filters (WP_REST_Response, WP_REST_Request, WP_User, ...)
/// run only their core defaults natively; extra callbacks are not ported.
pub(crate) fn require_unhooked<C: RestContext>(ctx: &mut C, name: &str) -> Result<(), RestError> {
    if ctx.hooks().has(name, None, None).to_bool() {
        return unsupported(format!("callbacks on the {name} filter"));
    }
    Ok(())
}

/// A WP_REST_Response's links: rel => [(href, attributes)].
pub(crate) type Links = IndexMap<String, Vec<(Vec<u8>, Vec<(String, Value)>)>>;

pub(crate) fn add_link(
    links: &mut Links,
    rel: &str,
    href: Vec<u8>,
    attributes: Vec<(String, Value)>,
) {
    links
        .entry(rel.to_string())
        .or_default()
        .push((href, attributes));
}

/// WP_REST_Response state carried through dispatch.
pub(crate) struct RestResponse {
    pub status: u16,
    /// WP_REST_Response::header keyed by the given name.
    pub headers: IndexMap<String, String>,
    pub data: Value,
    pub links: Links,
    pub matched_route: Option<usize>,
    /// The handler already applied the `_fields` link check itself
    /// (WP_REST_Server::get_index), so every link it added is output.
    pub links_checked: bool,
}
impl RestResponse {
    pub fn new(data: Value) -> Self {
        Self {
            status: 200,
            headers: IndexMap::new(),
            data,
            links: Links::new(),
            matched_route: None,
            links_checked: false,
        }
    }
    /// WP_REST_Response::header($key, $value, $replace).
    pub fn header(&mut self, key: &str, value: String, replace: bool) {
        match self.headers.get_mut(key) {
            Some(existing) if !replace => {
                existing.push_str(", ");
                existing.push_str(&value);
            }
            _ => {
                self.headers.insert(key.to_string(), value);
            }
        }
    }
    /// WP_REST_Response::link_header.
    pub fn link_header(&mut self, rel: &str, link: &[u8], attributes: &[(&str, &str)]) {
        let mut header = format!("<{}>; rel=\"{}\"", String::from_utf8_lossy(link), rel);
        for (key, value) in attributes {
            header.push_str(&format!("; {key}={value}"));
        }
        self.header("Link", header, false);
    }
}

/// A WP_Error converted by WP_REST_Server::error_to_response.
pub(crate) struct RestErrorResponse {
    pub code: &'static str,
    pub message: &'static str,
    pub status: u16,
}
impl RestErrorResponse {
    pub fn into_response(self) -> RestResponse {
        let mut response = RestResponse::new(assoc(vec![
            ("code", text(self.code.as_bytes())),
            ("message", text(self.message.as_bytes())),
            (
                "data",
                assoc(vec![("status", Value::Int(i64::from(self.status)))]),
            ),
        ]));
        response.status = self.status;
        response
    }
}
pub(crate) type Outcome = Result<Result<RestResponse, RestErrorResponse>, RestError>;

/// rest_authorization_required_code() for a logged-out request.
pub(crate) const UNAUTHORIZED: u16 = 401;

/// rest_authorization_required_code(): 403 when logged in, 401 otherwise.
pub(crate) fn auth_required_code<C: RestContext>(ctx: &C) -> u16 {
    if wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) != 0 {
        403
    } else {
        401
    }
}

/// current_user_can.
pub(crate) fn can<C: RestContext>(
    ctx: &mut C,
    cap: &[u8],
    args: &[Value],
) -> Result<bool, RestError> {
    wprs_auth::capabilities::current_user_can(ctx, cap, args).map_err(|e| match e {
        wprs_auth::capabilities::CapError::Database => RestError::Database,
        other => RestError::Unsupported(other.to_string()),
    })
}

/// Routes whose handlers and permission callbacks are ported for logged-in users.
fn logged_in_ported(route: &str) -> bool {
    route == "/"
        || index::NAMESPACE_ROUTES.contains(&route)
        || matches!(
            route,
            "/wp/v2/users/me"
                | url_details::ROUTE
                | "/wp-site-health/v1/tests/background-updates"
                | "/wp-site-health/v1/tests/loopback-requests"
                | "/wp-site-health/v1/tests/https-status"
                | "/wp-site-health/v1/tests/dotorg-communication"
                | "/wp-site-health/v1/tests/authorization-header"
                | "/wp-site-health/v1/tests/page-cache"
                | "/wp-site-health/v1/directory-sizes"
                | "/wp/v2/settings"
                | "/wp/v2/menu-locations"
                | r"/wp/v2/menu-locations/(?P<location>[\w-]+)"
                | "/wp/v2/block-patterns/categories"
                | "/wp/v2/block-patterns/patterns"
                | "/wp/v2/media"
                | r"/wp/v2/media/(?P<id>[\d]+)"
                | r"/wp/v2/media/(?P<id>[\d]+)/sideload"
                | r"/wp/v2/media/(?P<id>[\d]+)/finalize"
                | r"/wp/v2/media/(?P<id>[\d]+)/post-process"
                | r"/wp/v2/media/(?P<id>[\d]+)/edit"
                | "/wp/v2/posts"
                | "/wp/v2/pages"
                | "/wp/v2/blocks"
                | r"/wp/v2/blocks/(?P<id>[\d]+)"
                | r"/wp/v2/users/(?P<id>[\d]+)"
                | r"/wp/v2/posts/(?P<id>[\d]+)"
                | r"/wp/v2/pages/(?P<id>[\d]+)"
                | "/wp/v2/categories"
                | "/wp/v2/tags"
                | "/wp/v2/wp_pattern_category"
                | r"/wp/v2/wp_pattern_category/(?P<id>[\d]+)"
                | "/batch/v1"
                | "/wp/v2/menus"
                | font_families::FAMILIES
                | font_families::FAMILY
                | font_families::FACES
                | font_families::FACE
                | font_families::COLLECTIONS
                | font_families::COLLECTION
                | r"/wp/v2/menus/(?P<id>[\d]+)"
                | "/wp/v2/comments"
                | r"/wp/v2/categories/(?P<id>[\d]+)"
                | r"/wp/v2/tags/(?P<id>[\d]+)"
                | "/wp/v2/types"
                | "/wp/v2/search"
                | "/wp/v2/themes"
                | "/wp/v2/templates/lookup"
                | "/wp/v2/templates"
                | "/wp/v2/template-parts"
                | "/wp/v2/navigation"
                | r"/wp/v2/navigation/(?P<id>[\d]+)"
                | "/wp/v2/menu-items"
                | r"/wp/v2/menu-items/(?P<id>[\d]+)"
                | "/wp-block-editor/v1/navigation-fallback"
                | "/wp/v2/view-config"
                | "/wp/v2/widget-types"
                | r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)"#
                | "/wp/v2/widgets"
                | r#"/wp/v2/widgets/(?P<id>[\w\-]+)"#
                | "/wp/v2/sidebars"
                | r#"/wp/v2/sidebars/(?P<id>[\w-]+)"#
                | oembed::EMBED
                | "/wp/v2/users"
                | templates::TEMPLATES_ITEM
                | templates::PARTS_ITEM
                | templates::TEMPLATE_REVISIONS
                | templates::TEMPLATE_REVISION
                | templates::PART_REVISIONS
                | templates::PART_REVISION
                | r"/wp/v2/types/(?P<type>[\w-]+)"
                | "/wp/v2/taxonomies"
                | r"/wp/v2/taxonomies/(?P<taxonomy>[\w-]+)"
                | r"/wp/v2/posts/(?P<parent>[\d]+)/revisions"
                | r"/wp/v2/posts/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)"
                | r"/wp/v2/posts/(?P<id>[\d]+)/autosaves"
                | r"/wp/v2/posts/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)"
                | r"/wp/v2/pages/(?P<parent>[\d]+)/revisions"
                | r"/wp/v2/pages/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)"
                | r"/wp/v2/pages/(?P<id>[\d]+)/autosaves"
                | r"/wp/v2/pages/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)"
                | r#"/wp/v2/global-styles/themes/(?P<stylesheet>[\/\s%\w\.\(\)\[\]\@_\-]+)/variations"#
                | r#"/wp/v2/global-styles/themes/(?P<stylesheet>[^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)"#
                | r"/wp/v2/global-styles/(?P<id>[\/\d+]+)"
                | global_styles::REVISIONS
        )
}
pub(crate) fn forbidden() -> RestErrorResponse {
    RestErrorResponse {
        code: "rest_forbidden",
        message: "Sorry, you are not allowed to do that.",
        status: UNAUTHORIZED,
    }
}

/// A matched route: the route-table index and its named URL parameters.
pub(crate) struct Matched {
    pub index: usize,
    pub params: Vec<(String, Vec<u8>)>,
}
impl Matched {
    pub fn param(&self, name: &str) -> Option<&[u8]> {
        self.params
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_slice())
    }
}

/// WP_REST_Server::match_request_to_handler: the first route whose pattern
/// matches and that has a handler for the method.
pub(crate) fn match_route<C: RestContext>(
    ctx: &mut C,
    path: &[u8],
    method: &str,
) -> Result<Option<Matched>, RestError> {
    let client_media = index::client_side_media_processing(ctx)?;
    for (index, (pattern, methods)) in routes::ROUTES.iter().enumerate() {
        // Registered only while client-side media processing is enabled.
        if !client_media && routes::CLIENT_MEDIA_ROUTES.contains(pattern) {
            continue;
        }
        let regex = wprs_php::pcre::compile(format!("@^{pattern}$@i").as_bytes())?;
        let captures = regex
            .captures(path)
            .map_err(|e| RestError::Unsupported(e.to_string()))?;
        let Some(captures) = captures else { continue };
        // `*` matches any route regardless of its methods (OPTIONS).
        if method != "*" && !methods.contains(&method) {
            continue;
        }
        let mut params = Vec::new();
        for (i, name) in regex.capture_names().iter().enumerate() {
            if let (Some(name), Some(m)) = (name, captures.get(i)) {
                params.push((name.clone(), m.as_bytes().to_vec()));
            }
        }
        return Ok(Some(Matched { index, params }));
    }
    Ok(None)
}

/// The permission_callback of each ported route handler, for an anonymous
/// request with only URL parameters (used by dispatch and rest_send_allow_header).
fn permission<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    method: &str,
    q: &params::Query,
    args: &PhpArray,
    upload_type: Option<&[u8]>,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let route = routes::ROUTES[matched.index].0;
    if method == "GET" && (route == "/" || index::NAMESPACE_ROUTES.contains(&route)) {
        // The index routes register no permission_callback.
        return Ok(Ok(()));
    }
    match (route, method) {
        ("/wp/v2/users", "GET") => users::get_items_permission(ctx, q),
        (
            r"/wp/v2/posts/(?P<parent>[\d]+)/revisions"
            | r"/wp/v2/posts/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)",
            "GET",
        ) => revisions::permission(ctx, &posts::POST, matched, false),
        (r"/wp/v2/posts/(?P<id>[\d]+)/autosaves", "GET") => {
            revisions::permission(ctx, &posts::POST, matched, true)
        }
        (
            r"/wp/v2/pages/(?P<parent>[\d]+)/revisions"
            | r"/wp/v2/pages/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)",
            "GET",
        ) => revisions::permission(ctx, &posts::PAGE, matched, false),
        (r"/wp/v2/pages/(?P<id>[\d]+)/autosaves", "GET") => {
            revisions::permission(ctx, &posts::PAGE, matched, true)
        }
        (r"/wp/v2/posts/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)", "GET") => {
            revisions::permission(ctx, &posts::POST, matched, false)
        }
        (r"/wp/v2/pages/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)", "GET") => {
            revisions::permission(ctx, &posts::PAGE, matched, false)
        }
        (r"/wp/v2/posts/(?P<id>[\d]+)/autosaves", "POST") => {
            post_save::update_permission(ctx, &posts::POST, matched, args)
        }
        (r"/wp/v2/pages/(?P<id>[\d]+)/autosaves", "POST") => {
            post_save::update_permission(ctx, &posts::PAGE, matched, args)
        }
        (r"/wp/v2/posts/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)", "DELETE") => {
            revisions::delete_permission(ctx, &posts::POST, matched)
        }
        (r"/wp/v2/pages/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)", "DELETE") => {
            revisions::delete_permission(ctx, &posts::PAGE, matched)
        }
        (
            r#"/wp/v2/global-styles/themes/(?P<stylesheet>[\/\s%\w\.\(\)\[\]\@_\-]+)/variations"#
            | r#"/wp/v2/global-styles/themes/(?P<stylesheet>[^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)"#,
            "GET",
        ) => global_styles::theme_permission(ctx),
        (global_styles::REVISIONS, "GET") => global_styles::revisions_permission(ctx, matched),
        (r"/wp/v2/global-styles/(?P<id>[\/\d+]+)", "GET") => {
            global_styles::item_permission(ctx, matched, q)
        }
        (r"/wp/v2/global-styles/(?P<id>[\/\d+]+)", "POST" | "PUT" | "PATCH") => {
            global_styles::update_permission(ctx, matched)
        }
        ("/wp/v2/themes", "GET") => themes::items_permission(ctx, q),
        ("/wp/v2/blocks", "GET") => posts::get_items_permission(ctx, &posts::WP_BLOCK, q),
        ("/wp/v2/view-config", "GET") => view_config::permission(ctx, q),
        // WP_oEmbed_Controller: permission_callback __return_true.
        (oembed::EMBED, "GET") => Ok(Ok(())),
        (site_health::SIZES, "GET") => site_health::permission(ctx, "directory_sizes"),
        (url_details::ROUTE, "GET") => url_details::permission(ctx),
        (route, "GET") if site_health::test_name(route).is_some() => {
            site_health::permission(ctx, site_health::test_name(route).unwrap_or_default())
        }
        ("/wp-block-editor/v1/navigation-fallback", "GET") => {
            navigation_fallback::permission(ctx, q)
        }
        ("/wp/v2/navigation", "GET") => posts::get_items_permission(ctx, &posts::WP_NAVIGATION, q),
        ("/wp/v2/navigation", "POST") => {
            post_save::create_permission(ctx, &posts::WP_NAVIGATION, args)
        }
        (r"/wp/v2/navigation/(?P<id>[\d]+)", "GET") => {
            posts::get_item_permission(ctx, &posts::WP_NAVIGATION, matched, q)
        }
        (r"/wp/v2/navigation/(?P<id>[\d]+)", "DELETE") => {
            posts::write_permission(ctx, &posts::WP_NAVIGATION, matched, true)
        }
        (r"/wp/v2/navigation/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
            post_save::update_permission(ctx, &posts::WP_NAVIGATION, matched, args)
        }
        ("/wp/v2/blocks", "POST") => post_save::create_permission(ctx, &posts::WP_BLOCK, args),
        ("/wp/v2/templates" | "/wp/v2/template-parts", "GET") => templates::read_permission(ctx),
        ("/wp/v2/templates" | "/wp/v2/template-parts", "POST") => templates::manage_permission(ctx),
        (templates::PARTS_ITEM, "GET") => templates::read_permission(ctx),
        (templates::TEMPLATE_REVISIONS | templates::TEMPLATE_REVISION, "GET") => {
            templates::revisions_permission(ctx, &templates::WP_TEMPLATE, matched)
        }
        (templates::PART_REVISIONS | templates::PART_REVISION, "GET") => {
            templates::revisions_permission(ctx, &templates::WP_TEMPLATE_PART, matched)
        }
        (templates::TEMPLATE_REVISION, "DELETE") => {
            templates::revision_delete_permission(ctx, &templates::WP_TEMPLATE, matched)
        }
        (templates::PART_REVISION, "DELETE") => {
            templates::revision_delete_permission(ctx, &templates::WP_TEMPLATE_PART, matched)
        }
        (templates::PARTS_ITEM, "POST" | "PUT" | "PATCH" | "DELETE") => {
            templates::manage_permission(ctx)
        }
        ("/wp/v2/templates/lookup" | "/wp/v2/template-parts/lookup", "GET")
        | (
            r#"/wp/v2/templates/(?P<id>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)"#,
            "GET",
        ) => templates::read_permission(ctx),
        (
            r#"/wp/v2/templates/(?P<id>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)"#,
            "POST" | "PUT" | "PATCH" | "DELETE",
        ) => templates::manage_permission(ctx),
        (r#"/wp/v2/themes/(?P<stylesheet>[^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)"#, "GET") => {
            themes::item_permission(ctx, matched)
        }
        ("/wp/v2/types", "GET") => discovery::types_permission(ctx, q),
        ("/wp/v2/taxonomies", "GET") => discovery::taxonomies_permission(ctx, q),
        (r"/wp/v2/types/(?P<type>[\w-]+)" | "/wp/v2/statuses" | "/wp/v2/search", "GET") => {
            Ok(Ok(()))
        }
        ("/wp/v2/settings", "GET" | "POST" | "PUT" | "PATCH") => settings::permission(ctx),
        ("/wp/v2/menu-locations" | r"/wp/v2/menu-locations/(?P<location>[\w-]+)", "GET") => {
            registries::menu_locations_permission(ctx)
        }
        ("/wp/v2/block-patterns/patterns", "GET") => block_patterns::permission(ctx),
        ("/wp/v2/block-patterns/categories", "GET") => {
            registries::pattern_categories_permission(ctx)
        }
        ("/wp/v2/posts", "GET") => posts::get_items_permission(ctx, &posts::POST, q),
        ("/wp/v2/pages", "GET") => posts::get_items_permission(ctx, &posts::PAGE, q),
        ("/wp/v2/media", "GET") => posts::get_items_permission(ctx, &posts::ATTACHMENT, q),
        (r"/wp/v2/media/(?P<id>[\d]+)", "GET") => {
            posts::get_item_permission(ctx, &posts::ATTACHMENT, matched, q)
        }
        (r"/wp/v2/taxonomies/(?P<taxonomy>[\w-]+)", "GET") => {
            discovery::taxonomy_permission(ctx, matched, q)
        }
        (r"/wp/v2/statuses/(?P<status>[\w-]+)", "GET") => Ok(discovery::status_permission(matched)),
        ("/wp/v2/comments", "GET") => comments::get_items_permission(ctx, q),
        ("/wp/v2/categories", "GET") => terms::get_items_permission(ctx, &terms::CATEGORY, q),
        (font_families::FAMILIES, "GET") => font_families::get_items_permission(ctx, false),
        (font_families::FACES, "GET") => font_families::get_items_permission(ctx, true),
        (font_families::FAMILY, "GET") => font_families::get_item_permission(ctx, matched, false),
        (font_families::FACE, "GET") => font_families::get_item_permission(ctx, matched, true),
        (font_families::COLLECTIONS | font_families::COLLECTION, "GET") => {
            font_families::collections_permission(ctx)
        }
        (font_families::FAMILIES | font_families::FACES, "POST") => {
            font_families::create_permission(ctx)
        }
        (font_families::FAMILY, "POST" | "PUT" | "PATCH" | "DELETE") => {
            font_families::write_permission(ctx, matched, false, method == "DELETE")
        }
        (font_families::FACE, "DELETE") => {
            font_families::write_permission(ctx, matched, true, true)
        }
        // WP_REST_Menus_Controller: the terms checks, then read-only access.
        // WP_REST_Widget_Types_Controller.
        ("/wp/v2/widget-types", "GET") => widget_types::read_permission(ctx),
        (r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)"#, "GET") => {
            widget_types::get_item_permission(ctx, matched)
        }
        // WP_REST_Widgets_Controller.
        ("/wp/v2/widgets", "GET") => widgets::get_items_permission(ctx, q),
        ("/wp/v2/widgets", "POST") => widgets::manage_permission(ctx),
        (r#"/wp/v2/widgets/(?P<id>[\w\-]+)"#, "GET") => widgets::get_item_permission(ctx, matched),
        (r#"/wp/v2/widgets/(?P<id>[\w\-]+)"#, "POST" | "PUT" | "PATCH" | "DELETE") => {
            widgets::manage_permission(ctx)
        }
        // WP_REST_Sidebars_Controller.
        ("/wp/v2/sidebars", "GET") => sidebars::get_items_permission(ctx),
        (r#"/wp/v2/sidebars/(?P<id>[\w-]+)"#, "GET") => sidebars::get_item_permission(ctx, matched),
        // update_item_permissions_check() (the Allow header's other methods).
        (r#"/wp/v2/sidebars/(?P<id>[\w-]+)"#, "POST" | "PUT" | "PATCH") => {
            sidebars::manage_permission(ctx)
        }
        ("/wp/v2/menus", "GET") => match terms::get_items_permission(ctx, &terms::NAV_MENU, q)? {
            Ok(()) => terms::check_menu_read_access(ctx),
            denied => Ok(denied),
        },
        (r"/wp/v2/menus/(?P<id>[\d]+)", "GET") => {
            match terms::get_item_permission(ctx, &terms::NAV_MENU, matched, q)? {
                Ok(()) => terms::check_menu_read_access(ctx),
                denied => Ok(denied),
            }
        }
        ("/wp/v2/menus", "POST") => term_writes::create_permission(ctx, &terms::NAV_MENU),
        (r"/wp/v2/menus/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH" | "DELETE") => {
            term_writes::write_permission(ctx, &terms::NAV_MENU, matched, method == "DELETE")
        }
        ("/wp/v2/tags", "GET") => terms::get_items_permission(ctx, &terms::POST_TAG, q),
        ("/wp/v2/wp_pattern_category", "GET") => {
            terms::get_items_permission(ctx, &terms::WP_PATTERN_CATEGORY, q)
        }
        (r"/wp/v2/comments/(?P<id>[\d]+)", "GET") => comments::get_item_permission(ctx, matched, q),
        (r"/wp/v2/wp_pattern_category/(?P<id>[\d]+)", "GET") => {
            terms::get_item_permission(ctx, &terms::WP_PATTERN_CATEGORY, matched, q)
        }
        (r"/wp/v2/wp_pattern_category/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH" | "DELETE") => {
            term_writes::write_permission(
                ctx,
                &terms::WP_PATTERN_CATEGORY,
                matched,
                method == "DELETE",
            )
        }
        (r"/wp/v2/categories/(?P<id>[\d]+)", "GET") => {
            terms::get_item_permission(ctx, &terms::CATEGORY, matched, q)
        }
        (r"/wp/v2/tags/(?P<id>[\d]+)", "GET") => {
            terms::get_item_permission(ctx, &terms::POST_TAG, matched, q)
        }
        (r"/wp/v2/posts/(?P<id>[\d]+)", "GET") => {
            posts::get_item_permission(ctx, &posts::POST, matched, q)
        }
        (r"/wp/v2/pages/(?P<id>[\d]+)", "GET") => {
            posts::get_item_permission(ctx, &posts::PAGE, matched, q)
        }
        (r"/wp/v2/blocks/(?P<id>[\d]+)", "GET") => {
            posts::get_item_permission(ctx, &posts::WP_BLOCK, matched, q)
        }
        (r"/wp/v2/blocks/(?P<id>[\d]+)", "DELETE") => {
            posts::write_permission(ctx, &posts::WP_BLOCK, matched, true)
        }
        (r"/wp/v2/blocks/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
            post_save::update_permission(ctx, &posts::WP_BLOCK, matched, args)
        }
        (r#"/wp-abilities/v1/abilities/(?P<name>[a-zA-Z0-9\-\/]+?)/run"#, _) => {
            gated::run_permission(matched.param("name").unwrap_or_default())
        }
        ("/wp/v2/menu-items", "GET") => {
            match posts::get_items_permission(ctx, &posts::NAV_MENU_ITEM, q)? {
                Ok(()) => gated::menu_read_access(ctx),
                error => Ok(error),
            }
        }
        ("/wp/v2/menu-items", "POST") => {
            post_save::create_permission(ctx, &posts::NAV_MENU_ITEM, args)
        }
        (r"/wp/v2/menu-items/(?P<id>[\d]+)", "GET") => {
            match posts::get_item_permission(ctx, &posts::NAV_MENU_ITEM, matched, q)? {
                Ok(()) => gated::menu_read_access(ctx),
                error => Ok(error),
            }
        }
        (r"/wp/v2/menu-items/(?P<id>[\d]+)", "DELETE") => {
            posts::write_permission(ctx, &posts::NAV_MENU_ITEM, matched, true)
        }
        (r"/wp/v2/menu-items/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
            post_save::update_permission(ctx, &posts::NAV_MENU_ITEM, matched, args)
        }
        (r"/wp/v2/menu-items/(?P<id>[\d]+)/autosaves", "GET") => {
            revisions::permission(ctx, &posts::NAV_MENU_ITEM, matched, true)
        }
        (r"/wp/v2/menu-items/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)", "GET") => {
            revisions::permission(ctx, &posts::NAV_MENU_ITEM, matched, false)
        }
        (r"/wp/v2/menu-items/(?P<id>[\d]+)/autosaves", "POST") => {
            post_save::update_permission(ctx, &posts::NAV_MENU_ITEM, matched, args)
        }
        (
            r"/wp/v2/blocks/(?P<parent>[\d]+)/revisions"
            | r"/wp/v2/blocks/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)"
            | r"/wp/v2/blocks/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)",
            "GET",
        ) => revisions::permission(ctx, &posts::WP_BLOCK, matched, false),
        (
            r"/wp/v2/navigation/(?P<parent>[\d]+)/revisions"
            | r"/wp/v2/navigation/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)"
            | r"/wp/v2/navigation/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)",
            "GET",
        ) => revisions::permission(ctx, &posts::WP_NAVIGATION, matched, false),
        (r"/wp/v2/blocks/(?P<id>[\d]+)/autosaves", "GET") => {
            revisions::permission(ctx, &posts::WP_BLOCK, matched, true)
        }
        (r"/wp/v2/navigation/(?P<id>[\d]+)/autosaves", "GET") => {
            revisions::permission(ctx, &posts::WP_NAVIGATION, matched, true)
        }
        (r"/wp/v2/blocks/(?P<id>[\d]+)/autosaves", "POST") => {
            post_save::update_permission(ctx, &posts::WP_BLOCK, matched, args)
        }
        (r"/wp/v2/navigation/(?P<id>[\d]+)/autosaves", "POST") => {
            post_save::update_permission(ctx, &posts::WP_NAVIGATION, matched, args)
        }
        (r"/wp/v2/blocks/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)", "DELETE") => {
            revisions::delete_permission(ctx, &posts::WP_BLOCK, matched)
        }
        (r"/wp/v2/navigation/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)", "DELETE") => {
            revisions::delete_permission(ctx, &posts::WP_NAVIGATION, matched)
        }
        (r"/wp/v2/global-styles/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)", "GET") => {
            global_styles::revisions_permission(ctx, matched)
        }
        (r"/wp/v2/users/(?P<id>[\d]+)", "GET") => users::get_item_permission(ctx, matched),
        ("/wp/v2/users/me", "GET") => Ok(Ok(())),
        ("/wp/v2/users/me", "POST" | "PUT" | "PATCH") => {
            let id = wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) as i64;
            users_update::permission_for(ctx, id, args)
        }
        ("/wp/v2/users/me", "DELETE") => {
            let id = wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) as i64;
            users::write_permission(ctx, id, true)
        }
        (r"/wp/v2/users/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
            users_update::permission(ctx, matched, args)
        }
        (r"/wp/v2/users/(?P<id>[\d]+)", "DELETE") => {
            let id = Value::String(matched.param("id").unwrap_or_default().to_vec()).to_int();
            users::write_permission(ctx, id, true)
        }
        ("/wp/v2/users", "POST") => {
            if can(ctx, b"create_users", &[])? {
                Ok(Ok(()))
            } else {
                Ok(Err(RestErrorResponse {
                    code: "rest_cannot_create_user",
                    message: "Sorry, you are not allowed to create new users.",
                    status: auth_required_code(ctx),
                }))
            }
        }
        // Every write permission check requires a capability (create_posts,
        // edit_post, delete_post, create_users, edit_user, delete_user and the
        // taxonomy edit/assign/delete term caps, edit_comment); a logged-out
        // user has none, so each returns a WP_Error. Anonymous comment creation
        // is refused unless rest_allow_anonymous_comments is filtered to true.
        ("/wp/v2/posts", "POST") => post_save::create_permission(ctx, &posts::POST, args),
        ("/wp/v2/pages", "POST") => post_save::create_permission(ctx, &posts::PAGE, args),
        ("/wp/v2/media", "POST") => media_writes::create_permission(ctx, args, upload_type),
        (media_sideload::SIDELOAD_ROUTE | media_sideload::FINALIZE_ROUTE, "POST") => {
            media_sideload::permission(ctx, matched)
        }
        // post_process_item_permissions_check(): update_item_permissions_check().
        (media_sideload::POST_PROCESS_ROUTE, "POST") => {
            posts::write_permission(ctx, &posts::ATTACHMENT, matched, false)
        }
        (media_edit::EDIT_ROUTE, "POST") => media_sideload::permission(ctx, matched),
        (r"/wp/v2/media/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH" | "DELETE") => {
            posts::write_permission(ctx, &posts::ATTACHMENT, matched, method == "DELETE")
        }
        (r"/wp/v2/posts/(?P<id>[\d]+)", "DELETE") => {
            posts::write_permission(ctx, &posts::POST, matched, true)
        }
        (r"/wp/v2/pages/(?P<id>[\d]+)", "DELETE") => {
            posts::write_permission(ctx, &posts::PAGE, matched, true)
        }
        (r"/wp/v2/posts/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
            post_save::update_permission(ctx, &posts::POST, matched, args)
        }
        (r"/wp/v2/pages/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
            post_save::update_permission(ctx, &posts::PAGE, matched, args)
        }
        ("/wp/v2/categories", "POST") => term_writes::create_permission(ctx, &terms::CATEGORY),
        ("/wp/v2/tags", "POST") => term_writes::create_permission(ctx, &terms::POST_TAG),
        ("/wp/v2/wp_pattern_category", "POST") => {
            term_writes::create_permission(ctx, &terms::WP_PATTERN_CATEGORY)
        }
        (r"/wp/v2/categories/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH" | "DELETE") => {
            term_writes::write_permission(ctx, &terms::CATEGORY, matched, method == "DELETE")
        }
        (r"/wp/v2/tags/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH" | "DELETE") => {
            term_writes::write_permission(ctx, &terms::POST_TAG, matched, method == "DELETE")
        }
        ("/wp/v2/comments", "POST")
            if wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) != 0
                && ctx.request_method() == "POST" =>
        {
            comment_writes::create_permission(ctx, args)
        }
        ("/wp/v2/comments", "POST")
            if wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) != 0 =>
        {
            comments::create_permission_for_get(ctx, q)
        }
        (r"/wp/v2/comments/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH" | "DELETE") => {
            comments::write_permission(ctx, matched, args, method == "DELETE")
        }
        ("/wp/v2/comments", "POST") => comment_writes::anonymous_create_permission(ctx),
        // WP_REST_Server's batch route registers no permission_callback.
        ("/batch/v1", "POST") => Ok(Ok(())),
        _ => match gated::permission(ctx, route, method)? {
            Some(check) => Ok(check),
            None => unsupported(format!("REST route {method} {route}")),
        },
    }
}

/// rest_send_allow_header's method list for a matched route.
pub(crate) fn allowed_methods<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    q: &params::Query,
    args: &PhpArray,
) -> Result<Vec<&'static str>, RestError> {
    let mut allowed = Vec::new();
    for method in routes::ROUTES[matched.index].1 {
        if permission(ctx, matched, method, q, args, None)?.is_ok() {
            allowed.push(*method);
        }
    }
    Ok(allowed)
}

/// WP_REST_Server::get_target_hints_for_link for a self link built by core,
/// with WP_REST_Request::from_url for the request it builds.
pub(crate) fn target_hints<C: RestContext>(
    ctx: &mut C,
    href: &[u8],
) -> Result<Option<Value>, RestError> {
    // parse_url( $url ): the query ends at a fragment.
    let query = href
        .iter()
        .position(|c| *c == b'?')
        .map_or(&[][..], |at| &href[at + 1..]);
    let query = query
        .iter()
        .position(|c| *c == b'#')
        .map_or(query, |at| &query[..at]);
    let mut parsed = wprs_php::functions::parse_str(query).unwrap_or_default();
    let api_root = url::rest_url(ctx, b"")?;
    let route = if wprs_options::get(ctx, "permalink_structure", None)?.to_bool()
        && href.starts_with(&api_root)
    {
        // Pretty permalinks on, and URL is under the API root.
        let mut root = api_root.as_slice();
        while let [rest @ .., b'/' | b'\\'] = root {
            root = rest;
        }
        let part = &href[root.len()..];
        // parse_url( $api_url_part, PHP_URL_PATH ) for a path-only string.
        if part.starts_with(b"//") || part.contains(&b':') {
            return unsupported("REST link path with an authority or colon");
        }
        let end = part
            .iter()
            .position(|c| *c == b'?' || *c == b'#')
            .unwrap_or(part.len());
        part[..end].to_vec()
    } else {
        // ?rest_route=... set directly.
        let key = Key::from_bytes(b"rest_route".to_vec());
        match parsed.get(&key) {
            Some(value) if value.to_bool() => {
                let Value::String(route) = value else {
                    return unsupported("non-string rest_route in a REST link");
                };
                let route = route.clone();
                parsed.remove(&key);
                route
            }
            _ => return Ok(None),
        }
    };
    if route.is_empty() || route == b"0" {
        return Ok(None);
    }
    require_unhooked(ctx, "rest_request_from_url")?;
    let Some(matched) = match_route(ctx, &route, "GET")? else {
        return Ok(None);
    };
    // from_url keeps the other query arguments; invalid ones give no hints.
    let Ok(q) = params::validate(ctx, routes::ROUTES[matched.index].0, &parsed)? else {
        return Ok(None);
    };
    let allowed = allowed_methods(ctx, &matched, &q, &PhpArray::new())?;
    if allowed.is_empty() {
        return Ok(None);
    }
    Ok(Some(assoc(vec![(
        "allow",
        list(allowed.into_iter().map(|m| text(m.as_bytes())).collect()),
    )])))
}

/// WP_REST_Server::get_compact_response_links with the default `wp` curie.
pub(crate) fn compact_links<C: RestContext>(
    ctx: &mut C,
    links: &Links,
) -> Result<Value, RestError> {
    require_unhooked(ctx, "rest_response_link_curies")?;
    let mut data: IndexMap<String, Value> = IndexMap::new();
    for (rel, items) in links {
        let mut out = Vec::new();
        for (href, attributes) in items {
            let mut item: Vec<(&str, Value)> = attributes
                .iter()
                .map(|(k, v)| (k.as_str(), v.clone()))
                .collect();
            item.retain(|(k, _)| *k != "href");
            item.push(("href", text(href)));
            if rel == "self"
                && !attributes.iter().any(|(k, _)| k == "targetHints")
                && let Some(hints) = target_hints(ctx, href)?
            {
                item.push(("targetHints", hints));
            }
            out.push(assoc(item));
        }
        data.insert(rel.clone(), list(out));
    }
    let prefix = "https://api.w.org/";
    let mut used = false;
    let rels: Vec<String> = data.keys().cloned().collect();
    for rel in rels {
        if let Some(name) = rel.strip_prefix(prefix)
            && !name.is_empty()
        {
            let items = data.shift_remove(&rel).expect("present");
            data.insert(format!("wp:{name}"), items);
            used = true;
        }
    }
    if used {
        data.insert(
            "curies".into(),
            list(vec![assoc(vec![
                ("name", text(b"wp")),
                ("href", text(b"https://api.w.org/{rel}")),
                ("templated", Value::Bool(true)),
            ])]),
        );
    }
    let mut array = PhpArray::new();
    for (k, v) in data {
        array.insert(Key::from_bytes(k.into_bytes()), v);
    }
    Ok(Value::Array(array))
}

/// WP_REST_Controller::prepare_response_for_collection.
pub(crate) fn for_collection<C: RestContext>(
    ctx: &mut C,
    response: RestResponse,
) -> Result<Value, RestError> {
    let mut data = match response.data {
        Value::Array(a) => a,
        _ => return unsupported("non-array collection item"),
    };
    if !response.links.is_empty() {
        let links = compact_links(ctx, &response.links)?;
        data.insert(Key::from_bytes(b"_links".to_vec()), links);
    }
    Ok(Value::Array(data))
}

/// The prev/next Link headers every core collection adds:
/// add_query_arg(urlencode_deep($request->get_query_params()), $collection_url).
pub(crate) fn pagination_links<C: RestContext>(
    ctx: &mut C,
    response: &mut RestResponse,
    q: &params::Query,
    route: &[u8],
    page: i64,
    max_pages: i64,
) -> Result<(), RestError> {
    if page <= 1 && max_pages <= page {
        return Ok(());
    }
    let collection = url::rest_url(ctx, route)?;
    let mut encoded: Vec<(Vec<u8>, Value)> = url::urlencode_flat(&q.raw)?
        .iter()
        .map(|(k, v)| {
            let key = match k {
                Key::Int(n) => n.to_string().into_bytes(),
                Key::String(s) => s.clone(),
            };
            (key, v.clone())
        })
        .collect();
    if page > 1 {
        let prev = (page - 1).min(max_pages);
        encoded.push((b"page".to_vec(), Value::Int(prev)));
        let link = url::add_query_arg(ctx, &encoded, &collection)?;
        response.link_header("prev", &link, &[]);
    }
    if max_pages > page {
        encoded.push((b"page".to_vec(), Value::Int(page + 1)));
        let link = url::add_query_arg(ctx, &encoded, &collection)?;
        response.link_header("next", &link, &[]);
    }
    Ok(())
}

/// rest_filter_response_by_context for `context=embed`: keep the listed
/// top-level fields (and, when given, only the listed sub-fields).
pub(crate) fn embed_view(data: Value, keep: &[(&str, &[&str])]) -> Value {
    let Value::Array(array) = data else {
        return data;
    };
    let mut out = PhpArray::new();
    for (key, value) in array.iter() {
        let Key::String(name) = key else { continue };
        let Some((_, sub)) = keep.iter().find(|(k, _)| k.as_bytes() == name.as_slice()) else {
            continue;
        };
        let value = match value {
            Value::Array(inner) if !sub.is_empty() => {
                let mut kept = PhpArray::new();
                for (k, v) in inner.iter() {
                    if matches!(k, Key::String(n) if sub.iter().any(|s| s.as_bytes() == n.as_slice()))
                    {
                        kept.insert(k.clone(), v.clone());
                    }
                }
                Value::Array(kept)
            }
            other => other.clone(),
        };
        out.insert(key.clone(), value);
    }
    Value::Array(out)
}

/// Whether a request is an attachment upload (POST /wp/v2/media) or a
/// sideload (POST /wp/v2/media/{id}/sideload).
fn is_media_upload(route: &[u8], method: &str) -> bool {
    if method != "POST" {
        return false;
    }
    if route.eq_ignore_ascii_case(b"/wp/v2/media") {
        return true;
    }
    let lower = route.to_ascii_lowercase();
    lower
        .strip_prefix(b"/wp/v2/media/")
        .and_then(|rest| rest.strip_suffix(b"/sideload"))
        .is_some_and(|id| !id.is_empty() && id.iter().all(u8::is_ascii_digit))
}

/// Whether a request is a font library write (POST to the font families
/// collection, a font family or its font faces). PHP parses multipart
/// bodies into $_POST/$_FILES for POST requests only.
fn is_font_write(route: &[u8], method: &str) -> bool {
    if method != "POST" {
        return false;
    }
    let lower = route.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix(b"/wp/v2/font-families") else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(b"/").filter(|_| !rest.is_empty()) else {
        return rest.is_empty();
    };
    let id = rest.strip_suffix(b"/font-faces").unwrap_or(rest);
    !id.is_empty() && id.iter().all(u8::is_ascii_digit)
}

fn content_type_is(content_type: Option<&[u8]>, expected: &[u8]) -> bool {
    content_type.is_some_and(|value| {
        value
            .split(|byte| *byte == b';')
            .next()
            .is_some_and(|value| value.trim_ascii().eq_ignore_ascii_case(expected))
    })
}

/// WP_REST_Request::get_params: URL parameters overridden by a JSON body.
/// An upload's multipart fields are body parameters; a raw upload body is
/// not parsed.
fn request_arguments<C: RestContext>(
    ctx: &C,
    route: &[u8],
    method: &str,
    get: &PhpArray,
) -> Result<(PhpArray, Option<media_writes::Multipart>), RestError> {
    let mut arguments = get.clone();
    let (body, content_type) = ctx.request_body();
    if is_media_upload(route, method) && !content_type_is(content_type, b"application/json") {
        if content_type_is(content_type, b"multipart/form-data") {
            let parsed = media_writes::parse_multipart(body, content_type.unwrap_or_default())?;
            for (name, value) in &parsed.fields {
                match media_writes::split_indexed_field(name) {
                    (base, Some(index)) => {
                        let base = Key::from_bytes(base.to_vec());
                        if !matches!(arguments.get(&base), Some(Value::Array(_))) {
                            arguments.insert(base.clone(), Value::Array(PhpArray::new()));
                        }
                        if let Some(Value::Array(items)) = arguments.get_mut(&base) {
                            items.insert(Key::Int(index), Value::String(value.clone()));
                        }
                    }
                    (_, None) => {
                        arguments
                            .insert(Key::from_bytes(name.clone()), Value::String(value.clone()));
                    }
                }
            }
            return Ok((arguments, Some(parsed)));
        }
        if content_type_is(content_type, b"application/x-www-form-urlencoded") {
            return unsupported("form-encoded REST upload bodies");
        }
        return Ok((arguments, None));
    }
    if is_font_write(route, method) && content_type_is(content_type, b"multipart/form-data") {
        // The font library sends its settings (and font face files) as
        // multipart/form-data.
        let parsed =
            media_writes::parse_multipart_files(body, content_type.unwrap_or_default(), b"")?;
        for (name, value) in &parsed.fields {
            if media_writes::split_indexed_field(name).1.is_some() {
                return unsupported("indexed multipart fields on font routes");
            }
            arguments.insert(Key::from_bytes(name.clone()), Value::String(value.clone()));
        }
        return Ok((arguments, Some(parsed)));
    }
    if !body.is_empty() {
        if method == "GET"
            || !content_type.is_some_and(|value| {
                value
                    .split(|byte| *byte == b';')
                    .next()
                    .is_some_and(|value| {
                        value.trim_ascii().eq_ignore_ascii_case(b"application/json")
                    })
            })
        {
            return unsupported("REST bodies outside JSON write requests");
        }
        let body: serde_json::Value = serde_json::from_slice(body)
            .map_err(|_| RestError::Unsupported("malformed REST JSON body".into()))?;
        if !body.is_object() {
            return unsupported("REST write bodies outside JSON objects");
        }
        let Value::Array(body) = Value::from_json(body) else {
            unreachable!()
        };
        for (key, value) in body.iter() {
            if matches!(key, Key::String(name) if name.starts_with(b"_")) {
                return unsupported("REST server-control arguments in JSON bodies");
            }
            arguments.insert(key.clone(), value.clone());
        }
    }
    Ok((arguments, None))
}

/// WP_REST_Server::dispatch and respond_to_request for ported handlers.
fn dispatch<C: RestContext + 'static>(
    ctx: &mut C,
    route: &[u8],
    method: &str,
    get: &PhpArray,
) -> Result<RestResponse, RestError> {
    let (arguments, multipart) = request_arguments(ctx, route, method, get)?;
    dispatch_request(ctx, route, method, &arguments, multipart.as_ref(), false)?
        .ok_or_else(|| RestError::Unsupported("REST dispatch without a response".into()))
}

/// WP_REST_Server::dispatch for a request whose parameters are already
/// merged. With `validate_only` (the first pass of serve_batch_request_v1),
/// a request that passes has_valid_params and sanitize_params returns None
/// before its permission check.
pub(crate) fn dispatch_request<C: RestContext + 'static>(
    ctx: &mut C,
    route: &[u8],
    method: &str,
    arguments: &PhpArray,
    multipart: Option<&media_writes::Multipart>,
    validate_only: bool,
) -> Result<Option<RestResponse>, RestError> {
    let get = arguments;
    for name in [
        "rest_pre_dispatch",
        "rest_request_before_callbacks",
        "rest_dispatch_request",
        "rest_request_after_callbacks",
    ] {
        require_unhooked(ctx, name)?;
    }
    if method == "OPTIONS" {
        return options::handle(ctx, route).map(Some);
    }
    let Some(matched) = match_route(ctx, route, method)? else {
        return Ok(Some(
            RestErrorResponse {
                code: "rest_no_route",
                message: "No route was found matching the URL and request method.",
                status: 404,
            }
            .into_response(),
        ));
    };
    if wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) != 0
        && !logged_in_ported(routes::ROUTES[matched.index].0)
        && routes::ROUTES[matched.index].0 != r"/wp/v2/comments/(?P<id>[\d]+)"
    {
        return unsupported(format!(
            "logged-in REST requests to {}",
            routes::ROUTES[matched.index].0
        ));
    }
    // has_valid_params and sanitize_params run before the permission check.
    let mut validation_args = get.clone();
    if method != "GET" {
        for name in [
            "id",
            "title",
            "content",
            "excerpt",
            "status",
            "slug",
            "date",
            "date_gmt",
            "password",
            "author",
            "sticky",
            "categories",
            "tags",
            "wp_pattern_category",
            "meta",
            "featured_media",
            "format",
            "template",
            "parent",
            "menu_order",
            "comment_status",
            "ping_status",
            "force",
        ] {
            validation_args.remove(&Key::from_bytes(name.as_bytes().to_vec()));
        }
        // The comment write arguments are validated by their handlers, not
        // as the collection's GET filters of the same names.
        if routes::ROUTES[matched.index]
            .0
            .starts_with("/wp/v2/comments")
        {
            for name in [
                "author_email",
                "author_name",
                "author_url",
                "author_ip",
                "author_user_agent",
                "post",
                "type",
            ] {
                validation_args.remove(&Key::from_bytes(name.as_bytes().to_vec()));
            }
        }
    }
    let route_pattern = routes::ROUTES[matched.index].0;
    // `reassign` is a required argument of both user DELETE routes.
    if method == "DELETE"
        && matches!(
            route_pattern,
            r"/wp/v2/users/(?P<id>[\d]+)" | "/wp/v2/users/me"
        )
        && users_delete::missing_reassign(get)
    {
        let mut response = RestResponse::new(assoc(vec![
            ("code", text(b"rest_missing_callback_param")),
            ("message", text(b"Missing parameter(s): reassign")),
            (
                "data",
                assoc(vec![
                    ("status", Value::Int(400)),
                    ("params", list(vec![text(b"reassign")])),
                ]),
            ),
        ]));
        response.status = 400;
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    let creating_user = method == "POST" && route_pattern == "/wp/v2/users";
    let updating_user = matches!(method, "POST" | "PUT" | "PATCH")
        && matches!(
            route_pattern,
            r"/wp/v2/users/(?P<id>[\d]+)" | "/wp/v2/users/me"
        );
    let validation_route = if creating_user || updating_user {
        validation_args.remove(&Key::from_bytes(b"context".to_vec()));
        "/wp/v2/users/me"
    } else {
        route_pattern
    };
    let query = match params::validate(ctx, validation_route, &validation_args)? {
        Ok(query) => query,
        Err(mut response) => {
            response.matched_route = Some(matched.index);
            return Ok(Some(response));
        }
    };
    let user_create_args = if creating_user || updating_user {
        match users_create::validate(ctx, get, creating_user)? {
            Ok(args) => Some(args),
            Err(mut response) => {
                response.matched_route = Some(matched.index);
                return Ok(Some(response));
            }
        }
    } else {
        None
    };
    if method == "GET"
        && matches!(
            route_pattern,
            "/wp/v2/posts" | "/wp/v2/pages" | "/wp/v2/media" | "/wp/v2/navigation"
        )
    {
        let ty = match route_pattern {
            "/wp/v2/posts" => &posts::POST,
            "/wp/v2/pages" => &posts::PAGE,
            "/wp/v2/navigation" => &posts::WP_NAVIGATION,
            _ => &posts::ATTACHMENT,
        };
        if let Err(error) = posts::sanitize_statuses(ctx, ty, &query)? {
            let mut response = RestResponse::new(assoc(vec![
                ("code", text(b"rest_invalid_param")),
                ("message", text(b"Invalid parameter(s): status")),
                (
                    "data",
                    assoc(vec![
                        ("status", Value::Int(400)),
                        (
                            "params",
                            assoc(vec![("status", text(error.message.as_bytes()))]),
                        ),
                        (
                            "details",
                            assoc(vec![("status", error.into_response().data)]),
                        ),
                    ]),
                ),
            ]));
            response.status = 400;
            response.matched_route = Some(matched.index);
            return Ok(Some(response));
        }
    }
    if method == "GET"
        && route_pattern == url_details::ROUTE
        && let Some(mut response) = url_details::validate_params(ctx, get)?
    {
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    if method == "GET"
        && route_pattern == oembed::EMBED
        && get.get(&Key::from_bytes(b"url".to_vec())).is_none()
    {
        let mut response = RestResponse::new(assoc(vec![
            ("code", text(b"rest_missing_callback_param")),
            ("message", text(b"Missing parameter(s): url")),
            (
                "data",
                assoc(vec![
                    ("status", Value::Int(400)),
                    ("params", list(vec![text(b"url")])),
                ]),
            ),
        ]));
        response.status = 400;
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    if let missing @ [_, ..] = gated::required_args(route_pattern, method)
        && let missing = missing
            .iter()
            .filter(|name| {
                get.get(&Key::from_bytes(name.as_bytes().to_vec()))
                    .is_none()
            })
            .collect::<Vec<_>>()
        && !missing.is_empty()
    {
        // WP_REST_Request::has_valid_params: required arguments come first.
        let mut response = RestResponse::new(assoc(vec![
            ("code", text(b"rest_missing_callback_param")),
            (
                "message",
                text(
                    format!(
                        "Missing parameter(s): {}",
                        missing.iter().map(|m| **m).collect::<Vec<_>>().join(", ")
                    )
                    .as_bytes(),
                ),
            ),
            (
                "data",
                assoc(vec![
                    ("status", Value::Int(400)),
                    (
                        "params",
                        list(missing.iter().map(|m| text(m.as_bytes())).collect()),
                    ),
                ]),
            ),
        ]));
        response.status = 400;
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    if method == "GET" && route_pattern == "/wp/v2/view-config" {
        // WP_REST_Request::has_valid_params: required arguments come first.
        let missing: Vec<&str> = ["kind", "name"]
            .into_iter()
            .filter(|name| {
                get.get(&Key::from_bytes(name.as_bytes().to_vec()))
                    .is_none()
            })
            .collect();
        if !missing.is_empty() {
            let mut response = RestResponse::new(assoc(vec![
                ("code", text(b"rest_missing_callback_param")),
                (
                    "message",
                    text(format!("Missing parameter(s): {}", missing.join(", ")).as_bytes()),
                ),
                (
                    "data",
                    assoc(vec![
                        ("status", Value::Int(400)),
                        (
                            "params",
                            list(missing.iter().map(|m| text(m.as_bytes())).collect()),
                        ),
                    ]),
                ),
            ]));
            response.status = 400;
            response.matched_route = Some(matched.index);
            return Ok(Some(response));
        }
    }
    if method == "POST"
        && matches!(route_pattern, "/wp/v2/categories" | "/wp/v2/tags")
        && get.get(&Key::from_bytes(b"name".to_vec())).is_none()
    {
        // WP_REST_Request::has_valid_params: required arguments come first.
        let mut response = RestResponse::new(assoc(vec![
            ("code", text(b"rest_missing_callback_param")),
            ("message", text(b"Missing parameter(s): name")),
            (
                "data",
                assoc(vec![
                    ("status", Value::Int(400)),
                    ("params", list(vec![text(b"name")])),
                ]),
            ),
        ]));
        response.status = 400;
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    if method == "POST"
        && matches!(
            route_pattern,
            media_sideload::SIDELOAD_ROUTE
                | media_sideload::FINALIZE_ROUTE
                | media_sideload::POST_PROCESS_ROUTE
        )
        && let Some(mut response) = media_sideload::validate_params(ctx, route_pattern, get)?
    {
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    let files: &[(Vec<u8>, media_writes::UploadedFile)] =
        multipart.map_or(&[], |m| m.files.as_slice());
    if let Some(mut response) = templates::validate_params(route_pattern, method, get)? {
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    if matches!(method, "POST" | "PUT" | "PATCH")
        && matches!(
            route_pattern,
            "/wp/v2/comments" | r"/wp/v2/comments/(?P<id>[\d]+)"
        )
        && let Some(mut response) = comment_note_meta::validate_params(get)
    {
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    if let Some(mut response) =
        font_families::validate_params(ctx, route_pattern, method, get, files)?
    {
        response.matched_route = Some(matched.index);
        return Ok(Some(response));
    }
    if validate_only {
        return Ok(None);
    }
    let upload_type = multipart
        .and_then(|m| m.file.as_ref())
        .map(|f| f.mime.clone());
    let allowed = permission(ctx, &matched, method, &query, get, upload_type.as_deref())?;
    let outcome: Outcome = match allowed {
        Err(error) => Ok(Err(error)),
        Ok(()) => {
            let route = routes::ROUTES[matched.index].0;
            if method != "GET" {
                if let Some(name) = ctx.unported_write_constant() {
                    return unsupported(format!("REST writes with {name} configured"));
                }
                match (route, method) {
                    ("/wp/v2/media", "POST") => {
                        let (body, content_type) = ctx.request_body();
                        // php://input is empty for multipart/form-data requests.
                        let body = if multipart.is_some() {
                            Vec::new()
                        } else {
                            body.to_vec()
                        };
                        let content_type = content_type.map(<[u8]>::to_vec);
                        let raw = media_writes::RawUpload {
                            body: &body,
                            content_type: content_type.as_deref(),
                            disposition: ctx.request_header("content-disposition"),
                            md5: ctx.request_header("content-md5"),
                        };
                        let file = multipart.and_then(|m| m.file.as_ref());
                        media_writes::create(ctx, get, raw, file)
                    }
                    (media_sideload::SIDELOAD_ROUTE, "POST") => {
                        let (body, content_type) = ctx.request_body();
                        let body = if multipart.is_some() {
                            Vec::new()
                        } else {
                            body.to_vec()
                        };
                        let content_type = content_type.map(<[u8]>::to_vec);
                        let raw = media_writes::RawUpload {
                            body: &body,
                            content_type: content_type.as_deref(),
                            disposition: ctx.request_header("content-disposition"),
                            md5: ctx.request_header("content-md5"),
                        };
                        let file = multipart.and_then(|m| m.file.as_ref());
                        media_sideload::sideload(ctx, &matched, get, raw, file)
                    }
                    (media_sideload::FINALIZE_ROUTE, "POST") => {
                        media_sideload::finalize(ctx, &matched, get)
                    }
                    (media_sideload::POST_PROCESS_ROUTE, "POST") => {
                        media_sideload::post_process(ctx, &matched)
                    }
                    (media_edit::EDIT_ROUTE, "POST") => media_edit::edit(ctx, &matched, get),
                    (r"/wp/v2/media/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        media_writes::update(ctx, &matched, get)
                    }
                    (r"/wp/v2/media/(?P<id>[\d]+)", "DELETE") => {
                        media_writes::delete(ctx, &matched, get)
                    }
                    ("/wp/v2/blocks", "POST") => post_save::create(ctx, &posts::WP_BLOCK, get),
                    (r"/wp/v2/blocks/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        post_save::update(ctx, &posts::WP_BLOCK, &matched, get)
                    }
                    (r"/wp/v2/blocks/(?P<id>[\d]+)", "DELETE") => {
                        post_deletes::delete(ctx, &posts::WP_BLOCK, &matched, get)
                    }
                    ("/wp/v2/wp_pattern_category", "POST") => {
                        term_writes::create(ctx, &terms::WP_PATTERN_CATEGORY, get)
                    }
                    ("/wp/v2/posts", "POST") => post_save::create(ctx, &posts::POST, get),
                    ("/wp/v2/pages", "POST") => post_save::create(ctx, &posts::PAGE, get),
                    ("/wp/v2/templates", "POST") => {
                        templates::create_item(ctx, &templates::WP_TEMPLATE, get)
                    }
                    ("/wp/v2/template-parts", "POST") => {
                        templates::create_item(ctx, &templates::WP_TEMPLATE_PART, get)
                    }
                    (templates::TEMPLATES_ITEM, "POST" | "PUT" | "PATCH") => {
                        templates::update_item(ctx, &templates::WP_TEMPLATE, &matched, get)
                    }
                    (templates::PARTS_ITEM, "POST" | "PUT" | "PATCH") => {
                        templates::update_item(ctx, &templates::WP_TEMPLATE_PART, &matched, get)
                    }
                    (templates::TEMPLATES_ITEM, "DELETE") => {
                        templates::delete_item(ctx, &templates::WP_TEMPLATE, &matched, get)
                    }
                    (templates::PARTS_ITEM, "DELETE") => {
                        templates::delete_item(ctx, &templates::WP_TEMPLATE_PART, &matched, get)
                    }
                    (font_families::FAMILIES, "POST") => font_families::create_family(ctx, get),
                    (font_families::FAMILY, "POST" | "PUT" | "PATCH") => {
                        font_families::update_family(ctx, &matched, get)
                    }
                    (font_families::FAMILY, "DELETE") => {
                        font_families::delete_family(ctx, &matched, get)
                    }
                    (font_families::FACES, "POST") => {
                        font_families::create_face(ctx, &matched, get, files)
                    }
                    (font_families::FACE, "DELETE") => {
                        font_families::delete_face(ctx, &matched, get)
                    }
                    (r"/wp/v2/global-styles/(?P<id>[\/\d+]+)", "POST" | "PUT" | "PATCH") => {
                        global_styles::update_item(ctx, &matched, get)
                    }
                    ("/wp/v2/navigation", "POST") => {
                        post_save::create(ctx, &posts::WP_NAVIGATION, get)
                    }
                    (r"/wp/v2/navigation/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        post_save::update(ctx, &posts::WP_NAVIGATION, &matched, get)
                    }
                    (r"/wp/v2/navigation/(?P<id>[\d]+)", "DELETE") => {
                        post_deletes::delete(ctx, &posts::WP_NAVIGATION, &matched, get)
                    }
                    (r"/wp/v2/posts/(?P<id>[\d]+)", "DELETE") => {
                        post_deletes::delete(ctx, &posts::POST, &matched, get)
                    }
                    (r"/wp/v2/pages/(?P<id>[\d]+)", "DELETE") => {
                        post_deletes::delete(ctx, &posts::PAGE, &matched, get)
                    }
                    (r"/wp/v2/posts/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        post_save::update(ctx, &posts::POST, &matched, get)
                    }
                    (r"/wp/v2/posts/(?P<id>[\d]+)/autosaves", "POST") => {
                        revisions::create_autosave(ctx, &posts::POST, &matched, get, &query)
                    }
                    (r"/wp/v2/pages/(?P<id>[\d]+)/autosaves", "POST") => {
                        revisions::create_autosave(ctx, &posts::PAGE, &matched, get, &query)
                    }
                    (r"/wp/v2/pages/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        post_save::update(ctx, &posts::PAGE, &matched, get)
                    }
                    ("/wp/v2/users", "POST") => users_create::create(
                        ctx,
                        user_create_args
                            .as_ref()
                            .expect("validated user creation arguments"),
                    ),
                    (r"/wp/v2/users/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        users_update::update(
                            ctx,
                            &matched,
                            user_create_args
                                .as_ref()
                                .expect("validated user update arguments"),
                        )
                    }
                    ("/wp/v2/users/me", "POST" | "PUT" | "PATCH") => {
                        let args = user_create_args
                            .as_ref()
                            .expect("validated user update arguments");
                        if users::preferences_only(args) {
                            users::update_current_item(ctx, get)
                        } else {
                            let id =
                                wprs_auth::capabilities::CapabilityContext::current_user_id(ctx)
                                    as i64;
                            users_update::update_for(ctx, id, args)
                        }
                    }
                    (r"/wp/v2/users/(?P<id>[\d]+)", "DELETE") => {
                        let id = Value::String(matched.param("id").unwrap_or_default().to_vec())
                            .to_int();
                        users_delete::delete(ctx, id, get)
                    }
                    ("/wp/v2/users/me", "DELETE") => {
                        let id =
                            wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) as i64;
                        users_delete::delete(ctx, id, get)
                    }
                    ("/wp/v2/settings", "POST" | "PUT" | "PATCH") => {
                        settings::update_item(ctx, get)
                    }
                    ("/wp/v2/categories", "POST") => {
                        term_writes::create(ctx, &terms::CATEGORY, get)
                    }
                    ("/wp/v2/tags", "POST") => term_writes::create(ctx, &terms::POST_TAG, get),
                    (r"/wp/v2/categories/(?P<id>[\d]+)", "DELETE") => {
                        term_writes::delete(ctx, &terms::CATEGORY, &matched, get)
                    }
                    (r"/wp/v2/tags/(?P<id>[\d]+)", "DELETE") => {
                        term_writes::delete(ctx, &terms::POST_TAG, &matched, get)
                    }
                    (r"/wp/v2/wp_pattern_category/(?P<id>[\d]+)", "DELETE") => {
                        term_writes::delete(ctx, &terms::WP_PATTERN_CATEGORY, &matched, get)
                    }
                    (r"/wp/v2/menus/(?P<id>[\d]+)", "DELETE") => {
                        term_writes::delete_menu(ctx, &matched, get)
                    }
                    (r#"/wp/v2/widgets/(?P<id>[\w\-]+)"#, "DELETE") => {
                        widgets::delete_item(ctx, &matched, get)
                    }
                    (r"/wp/v2/wp_pattern_category/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        term_writes::update(ctx, &terms::WP_PATTERN_CATEGORY, &matched, get)
                    }
                    ("/batch/v1", "POST") => batch::serve_batch_request_v1(ctx, get),
                    (r"/wp/v2/comments/(?P<id>[\d]+)", "DELETE") => {
                        comments::delete_item(ctx, &matched, get)
                    }
                    ("/wp/v2/comments", "POST") => comment_writes::create(ctx, get),
                    (r"/wp/v2/comments/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        comment_writes::update(ctx, &matched, get)
                    }
                    (r"/wp/v2/categories/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        term_writes::update(ctx, &terms::CATEGORY, &matched, get)
                    }
                    (r"/wp/v2/tags/(?P<id>[\d]+)", "POST" | "PUT" | "PATCH") => {
                        term_writes::update(ctx, &terms::POST_TAG, &matched, get)
                    }
                    _ => unsupported(format!("REST handler {method} {route}")),
                }
            } else {
                match route {
                    "/" => index::get_index(ctx, &query),
                    _ if index::NAMESPACE_ROUTES.contains(&route) => {
                        index::get_namespace_index(ctx, route, &query)
                    }
                    "/wp/v2/posts" => posts::get_items(ctx, &posts::POST, &query),
                    "/wp/v2/pages" => posts::get_items(ctx, &posts::PAGE, &query),
                    "/wp/v2/blocks" => posts::get_items(ctx, &posts::WP_BLOCK, &query),
                    "/wp/v2/navigation" => posts::get_items(ctx, &posts::WP_NAVIGATION, &query),
                    "/wp/v2/menu-items" => posts::get_items(ctx, &posts::NAV_MENU_ITEM, &query),
                    r"/wp/v2/menu-items/(?P<id>[\d]+)" => {
                        posts::get_item(ctx, &posts::NAV_MENU_ITEM, &matched, &query)
                    }
                    "/wp-block-editor/v1/navigation-fallback" => navigation_fallback::get_item(ctx),
                    "/wp/v2/view-config" => view_config::get_items(ctx, &query),
                    oembed::EMBED => oembed::get_item(ctx, get),
                    site_health::SIZES => site_health::sizes(ctx),
                    url_details::ROUTE => url_details::parse_url_details(ctx, get),
                    route if site_health::test_name(route).is_some() => {
                        site_health::test(ctx, site_health::test_name(route).unwrap_or_default())
                    }
                    r"/wp/v2/navigation/(?P<id>[\d]+)" => {
                        posts::get_item(ctx, &posts::WP_NAVIGATION, &matched, &query)
                    }
                    "/wp/v2/media" => posts::get_items(ctx, &posts::ATTACHMENT, &query),
                    r"/wp/v2/media/(?P<id>[\d]+)" => {
                        posts::get_item(ctx, &posts::ATTACHMENT, &matched, &query)
                    }
                    r"/wp/v2/posts/(?P<id>[\d]+)" => {
                        posts::get_item(ctx, &posts::POST, &matched, &query)
                    }
                    r"/wp/v2/pages/(?P<id>[\d]+)" => {
                        posts::get_item(ctx, &posts::PAGE, &matched, &query)
                    }
                    r"/wp/v2/blocks/(?P<id>[\d]+)" => {
                        posts::get_item(ctx, &posts::WP_BLOCK, &matched, &query)
                    }
                    "/wp/v2/users" => users::get_items(ctx, &query),
                    "/wp/v2/search" => search::get_items(ctx, &query),
                    "/wp/v2/settings" => settings::get_item(ctx),
                    "/wp/v2/menu-locations" => registries::menu_locations(ctx, &query),
                    r"/wp/v2/menu-locations/(?P<location>[\w-]+)" => {
                        registries::menu_location(ctx, &matched, &query)
                    }
                    "/wp/v2/block-patterns/categories" => registries::pattern_categories(ctx),
                    "/wp/v2/block-patterns/patterns" => block_patterns::get_items(ctx),
                    "/wp/v2/comments" => comments::get_items(ctx, &query),
                    "/wp/v2/types" => discovery::get_types(ctx, &query),
                    r"/wp/v2/types/(?P<type>[\w-]+)" => discovery::get_type(ctx, &matched, &query),
                    "/wp/v2/taxonomies" => discovery::get_taxonomies(ctx, &query),
                    r"/wp/v2/taxonomies/(?P<taxonomy>[\w-]+)" => {
                        discovery::get_taxonomy(ctx, &matched, &query)
                    }
                    "/wp/v2/statuses" => discovery::get_statuses(ctx, &query),
                    r"/wp/v2/statuses/(?P<status>[\w-]+)" => {
                        discovery::get_status(ctx, &matched, &query)
                    }
                    r"/wp/v2/comments/(?P<id>[\d]+)" => comments::get_item(ctx, &matched, &query),
                    "/wp/v2/categories" => terms::get_items(ctx, &terms::CATEGORY, &query),
                    "/wp/v2/widget-types" => widget_types::get_items(ctx, &query),
                    r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)"# => {
                        widget_types::get_item(ctx, &matched, &query)
                    }
                    "/wp/v2/widgets" => widgets::get_items(ctx, &query),
                    r#"/wp/v2/widgets/(?P<id>[\w\-]+)"# => widgets::get_item(ctx, &matched, &query),
                    "/wp/v2/sidebars" => sidebars::get_items(ctx, &query),
                    r#"/wp/v2/sidebars/(?P<id>[\w-]+)"# => {
                        sidebars::get_item(ctx, &matched, &query)
                    }
                    "/wp/v2/menus" => terms::get_items(ctx, &terms::NAV_MENU, &query),
                    font_families::FAMILIES => font_families::get_families(ctx, &query),
                    font_families::FAMILY => font_families::get_family(ctx, &matched, &query),
                    font_families::FACES => font_families::get_faces(ctx, &matched, &query),
                    font_families::FACE => font_families::get_face(ctx, &matched, &query),
                    font_families::COLLECTIONS => font_families::get_collections(ctx, &query),
                    font_families::COLLECTION => font_families::get_collection(ctx),
                    r"/wp/v2/menus/(?P<id>[\d]+)" => {
                        terms::get_item(ctx, &terms::NAV_MENU, &matched, &query)
                    }
                    "/wp/v2/tags" => terms::get_items(ctx, &terms::POST_TAG, &query),
                    "/wp/v2/wp_pattern_category" => {
                        terms::get_items(ctx, &terms::WP_PATTERN_CATEGORY, &query)
                    }
                    r"/wp/v2/categories/(?P<id>[\d]+)" => {
                        terms::get_item(ctx, &terms::CATEGORY, &matched, &query)
                    }
                    r"/wp/v2/tags/(?P<id>[\d]+)" => {
                        terms::get_item(ctx, &terms::POST_TAG, &matched, &query)
                    }
                    r"/wp/v2/wp_pattern_category/(?P<id>[\d]+)" => {
                        terms::get_item(ctx, &terms::WP_PATTERN_CATEGORY, &matched, &query)
                    }
                    r"/wp/v2/users/(?P<id>[\d]+)" => users::get_item(ctx, &matched, &query),
                    "/wp/v2/users/me" => users::get_current_item(ctx, &query),
                    "/wp/v2/themes" => {
                        let admin = ctx.is_admin();
                        themes::get_items(ctx, &query, admin)
                    }
                    "/wp/v2/templates/lookup" => templates::lookup(ctx, &query),
                    "/wp/v2/templates" => {
                        templates::get_items(ctx, &templates::WP_TEMPLATE, &query)
                    }
                    "/wp/v2/template-parts" => {
                        templates::get_items(ctx, &templates::WP_TEMPLATE_PART, &query)
                    }
                    templates::TEMPLATES_ITEM => {
                        templates::get_item(ctx, &templates::WP_TEMPLATE, &matched, &query)
                    }
                    templates::TEMPLATE_REVISIONS => {
                        templates::get_revisions(ctx, &templates::WP_TEMPLATE, &matched, &query)
                    }
                    templates::PART_REVISIONS => templates::get_revisions(
                        ctx,
                        &templates::WP_TEMPLATE_PART,
                        &matched,
                        &query,
                    ),
                    templates::TEMPLATE_REVISION => {
                        templates::get_revision(ctx, &templates::WP_TEMPLATE, &matched, &query)
                    }
                    templates::PART_REVISION => {
                        templates::get_revision(ctx, &templates::WP_TEMPLATE_PART, &matched, &query)
                    }
                    templates::PARTS_ITEM => {
                        templates::get_item(ctx, &templates::WP_TEMPLATE_PART, &matched, &query)
                    }
                    r#"/wp/v2/global-styles/themes/(?P<stylesheet>[\/\s%\w\.\(\)\[\]\@_\-]+)/variations"# => {
                        global_styles::get_theme_items(ctx, &matched)
                    }
                    r#"/wp/v2/global-styles/themes/(?P<stylesheet>[^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)"# => {
                        global_styles::get_theme_item(ctx, &matched, &query)
                    }
                    r"/wp/v2/global-styles/(?P<id>[\/\d+]+)" => {
                        global_styles::get_item(ctx, &matched, &query)
                    }
                    global_styles::REVISIONS => global_styles::get_revisions(ctx, &matched, &query),
                    r"/wp/v2/posts/(?P<parent>[\d]+)/revisions" => {
                        revisions::get_items(ctx, &posts::POST, &matched, &query)
                    }
                    r"/wp/v2/posts/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)" => {
                        revisions::get_item(ctx, &posts::POST, &matched, &query)
                    }
                    r"/wp/v2/posts/(?P<id>[\d]+)/autosaves" => {
                        revisions::get_autosaves(ctx, &posts::POST, &matched, &query)
                    }
                    r"/wp/v2/posts/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)" => {
                        revisions::get_autosave(ctx, &posts::POST, &matched, &query)
                    }
                    r"/wp/v2/pages/(?P<parent>[\d]+)/revisions" => {
                        revisions::get_items(ctx, &posts::PAGE, &matched, &query)
                    }
                    r"/wp/v2/pages/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)" => {
                        revisions::get_item(ctx, &posts::PAGE, &matched, &query)
                    }
                    r"/wp/v2/pages/(?P<id>[\d]+)/autosaves" => {
                        revisions::get_autosaves(ctx, &posts::PAGE, &matched, &query)
                    }
                    r"/wp/v2/pages/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)" => {
                        revisions::get_autosave(ctx, &posts::PAGE, &matched, &query)
                    }

                    _ => unsupported(format!("REST handler {method} {route}")),
                }
            }
        }
    };
    let mut response = match outcome? {
        Ok(response) => response,
        Err(error) => error.into_response(),
    };
    response.matched_route = Some(matched.index);
    Ok(Some(response))
}

fn params_is_list(array: &PhpArray) -> bool {
    array
        .iter()
        .enumerate()
        .all(|(i, (k, _))| *k == Key::Int(i as i64))
}

/// rest_parse_embed_param: None embeds every relation.
fn parse_embed(value: &Value) -> Result<Option<Vec<Vec<u8>>>, RestError> {
    let Value::String(s) = value else {
        return unsupported("non-string _embed");
    };
    if s.is_empty() || s == b"0" || s == b"true" || s == b"1" {
        return Ok(None);
    }
    let rels: Vec<Vec<u8>> = s
        .split(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0c | 0x0b | b','))
        .filter(|p| !p.is_empty())
        .map(<[u8]>::to_vec)
        .collect();
    Ok(if rels.is_empty() { None } else { Some(rels) })
}

/// WP_REST_Server::embed_links with a request-local embed cache.
fn embed_links<C: RestContext + 'static>(
    ctx: &mut C,
    data: Value,
    rels: Option<&[Vec<u8>]>,
    cache: &mut Vec<(Vec<u8>, Value)>,
) -> Result<Value, RestError> {
    let Value::Array(mut data) = data else {
        return Ok(data);
    };
    let links = match data.get(&Key::from_bytes(b"_links".to_vec())) {
        Some(Value::Array(links)) if !links.is_empty() => links.clone(),
        _ => return Ok(Value::Array(data)),
    };
    let mut embedded = PhpArray::new();
    for (rel, items) in links.iter() {
        let Key::String(rel) = rel else { continue };
        if rels.is_some_and(|r| !r.contains(rel)) {
            continue;
        }
        let Value::Array(items) = items else { continue };
        let mut embeds = Vec::new();
        for (_, item) in items.iter() {
            let Value::Array(item) = item else { continue };
            let embeddable = item
                .get(&Key::from_bytes(b"embeddable".to_vec()))
                .is_some_and(Value::to_bool);
            let href = match item.get(&Key::from_bytes(b"href".to_vec())) {
                Some(Value::String(h)) => h.clone(),
                _ => Vec::new(),
            };
            if !embeddable {
                embeds.push(Value::Array(PhpArray::new()));
                continue;
            }
            if let Some((_, cached)) = cache.iter().find(|(h, _)| *h == href) {
                embeds.push(cached.clone());
                continue;
            }
            let embedded_data = embed_request(ctx, &href)?;
            cache.push((href, embedded_data.clone()));
            embeds.push(embedded_data);
        }
        // count(array_filter($embeds)): empty arrays do not count.
        let has_links = embeds
            .iter()
            .any(|e| !matches!(e, Value::Array(a) if a.is_empty()));
        if has_links {
            embedded.insert(Key::String(rel.clone()), list(embeds));
        }
    }
    if !embedded.is_empty() {
        data.insert(
            Key::from_bytes(b"_embedded".to_vec()),
            Value::Array(embedded),
        );
    }
    Ok(Value::Array(data))
}

/// The internal request embed_links dispatches for one href.
fn embed_request<C: RestContext + 'static>(ctx: &mut C, href: &[u8]) -> Result<Value, RestError> {
    require_unhooked(ctx, "rest_request_from_url")?;
    let query = href
        .iter()
        .position(|c| *c == b'?')
        .map_or(&[][..], |at| &href[at + 1..]);
    let mut get = wprs_php::functions::parse_str(query).unwrap_or_default();
    let route = match get.remove(&Key::from_bytes(b"rest_route".to_vec())) {
        Some(Value::String(route)) if !route.is_empty() => route,
        _ => return Ok(Value::Array(PhpArray::new())),
    };
    let context = Key::from_bytes(b"context".to_vec());
    if !get.get(&context).is_some_and(Value::to_bool) {
        get.insert(context, text(b"embed"));
    }
    let per_page = Key::from_bytes(b"per_page".to_vec());
    if !get.get(&per_page).is_some_and(Value::to_bool)
        && let Some(matched) = match_route(ctx, &route, "GET")?
        && params::has_per_page(routes::ROUTES[matched.index].0)
    {
        get.insert(per_page, Value::Int(100));
    }
    let response = dispatch(ctx, &route, "GET", &get)?;
    require_unhooked(ctx, "rest_post_dispatch")?;
    // response_to_data($response, false).
    let mut data = response.data;
    if !response.links.is_empty() {
        let links = compact_links(ctx, &response.links)?;
        if let Value::Array(a) = &mut data {
            a.insert(Key::from_bytes(b"_links".to_vec()), links);
        }
    }
    Ok(data)
}

/// rest_send_allow_header for a dispatched request.
pub(crate) fn send_allow_header<C: RestContext + 'static>(
    ctx: &mut C,
    route: &[u8],
    method: &str,
    get: &PhpArray,
    arguments: Option<&PhpArray>,
    result: &mut RestResponse,
) -> Result<(), RestError> {
    if let Some(index) = result.matched_route {
        let matched = match_route(ctx, route, if method == "OPTIONS" { "*" } else { method })?
            .filter(|m| m.index == index)
            .ok_or_else(|| RestError::Unsupported("rematching REST route".into()))?;
        // Successful post writes and term creates/updates set the request's
        // context to 'edit' before rest_send_allow_header runs.
        let mut allow_get = get.clone();
        let route_pattern = routes::ROUTES[matched.index].0;
        let term_route = route_pattern.starts_with("/wp/v2/categories")
            || route_pattern.starts_with("/wp/v2/tags");
        // A comment create sets 'edit' only for moderators.
        let comment_view = route_pattern == "/wp/v2/comments"
            && method == "POST"
            && !can(ctx, b"moderate_comments", &[])?;
        if !matches!(method, "GET" | "OPTIONS")
            && result.status < 300
            && !(term_route && method == "DELETE")
            && !(method == "DELETE"
                && matches!(
                    route_pattern,
                    r"/wp/v2/users/(?P<id>[\d]+)" | "/wp/v2/users/me"
                ))
        {
            allow_get.insert(
                Key::from_bytes(b"context".to_vec()),
                text(if comment_view { b"view" } else { b"edit" }),
            );
        }
        // User updates validate their editable arguments like users/me.
        let validate_route = if route_pattern == r"/wp/v2/users/(?P<id>[\d]+)"
            && matches!(method, "POST" | "PUT" | "PATCH")
        {
            "/wp/v2/users/me"
        } else {
            route_pattern
        };
        let q = match params::validate(ctx, validate_route, &allow_get)? {
            Ok(q) => q,
            // Invalid parameters: permission callbacks still see the request.
            Err(_) => params::Query::defaults(&allow_get),
        };
        // The permission callbacks see the request's own arguments; GET
        // requests keep the URL-parameter-only checks of the ported reads.
        let empty = PhpArray::new();
        let arguments = if matches!(method, "GET" | "OPTIONS") {
            empty
        } else if let Some(arguments) = arguments {
            arguments.clone()
        } else {
            request_arguments(ctx, route, method, get)?.0
        };
        let mut allowed = allowed_methods(ctx, &matched, &q, &arguments)?;
        // A comment POST request carries no GET defaults: without
        // edit_posts, get_items_permissions_check finds `status` and `type`
        // unset (not 'approve' / 'comment') and forbids GET.
        if route_pattern == "/wp/v2/comments" && method == "POST" && !can(ctx, b"edit_posts", &[])?
        {
            allowed.retain(|m| *m != "GET");
        }
        if !allowed.is_empty() {
            result.header("Allow", allowed.join(", "), true);
        }
    }
    Ok(())
}

/// rest_filter_response_fields, then WP_REST_Server::response_to_data with
/// `_embed` (links and embedded resources).
pub(crate) fn response_to_data<C: RestContext + 'static>(
    ctx: &mut C,
    get: &PhpArray,
    result: RestResponse,
) -> Result<Value, RestError> {
    let is_error = result.status >= 400;
    let mut data = if is_error {
        result.data
    } else {
        params::filter_fields(get, result.data)?
    };
    if !result.links.is_empty()
        && (is_error || result.links_checked || params::includes_links(get)?)
    {
        let links = compact_links(ctx, &result.links)?;
        match &mut data {
            Value::Array(a) => a.insert(Key::from_bytes(b"_links".to_vec()), links),
            _ => return unsupported("links on a non-array response"),
        }
    }
    if let Some(embed) = get.get(&Key::from_bytes(b"_embed".to_vec())) {
        let rels = parse_embed(embed)?;
        let mut cache: Vec<(Vec<u8>, Value)> = Vec::new();
        data = match data {
            Value::Array(items) if params_is_list(&items) => {
                let mut out = PhpArray::new();
                for (i, (_, item)) in items.iter().enumerate() {
                    out.insert(
                        Key::Int(i as i64),
                        embed_links(ctx, item.clone(), rels.as_deref(), &mut cache)?,
                    );
                }
                Value::Array(out)
            }
            other => embed_links(ctx, other, rels.as_deref(), &mut cache)?,
        };
    }
    Ok(data)
}

/// Server-level header() with PHP's default replace semantics.
fn send_header(headers: &mut Vec<(String, String)>, name: &str, value: String) {
    headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
    headers.push((name.to_string(), value));
}

/// The request's authenticated user and logged-in session token.
struct Auth {
    user_id: u64,
    token: Vec<u8>,
}

/// wp_get_current_user over the request cookies (front end, plain HTTP GET).
fn authenticate<C: RestContext>(ctx: &mut C) -> Result<Auth, RestError> {
    let siteurl = string_of(wprs_options::get(ctx, "siteurl", None)?, "siteurl")?;
    let names = wprs_auth::cookie::CookieNames::new(&siteurl);
    let auth_cookie = ctx.cookie(names.auth.as_bytes()).map(<[u8]>::to_vec);
    let logged_in = ctx.cookie(names.logged_in.as_bytes()).map(<[u8]>::to_vec);
    let user_id = wprs_auth::cookie::determine_current_user(
        ctx,
        auth_cookie.as_deref(),
        logged_in.as_deref(),
        false,
        false,
    )
    .map_err(|e| match e {
        wprs_auth::cookie::AuthError::Database => RestError::Database,
        other => RestError::Unsupported(other.to_string()),
    })?;
    Ok(Auth {
        user_id,
        token: wprs_auth::cookie::session_token(logged_in.as_deref()),
    })
}

/// rest_api_loaded + WP_REST_Server::serve_request.
pub fn serve<C: RestContext + 'static>(
    ctx: &mut C,
    rest_route: &Value,
    get: &PhpArray,
) -> Result<Response, RestError> {
    let Value::String(route) = rest_route else {
        return unsupported("non-string rest_route (wp_die)");
    };
    let mut route = route.clone();
    while matches!(route.last(), Some(b'/' | b'\\')) {
        route.pop();
    }
    if route.is_empty() || route == b"0" {
        route = b"/".to_vec();
    }
    if wprs_auth::capabilities::CapabilityContext::current_user_id(ctx) != 0 {
        return unsupported("a current user set before REST authentication");
    }
    // Post-password and commenter cookies change some responses; their
    // handling and application-password authentication are not ported.
    if ctx
        .cookie_names()
        .iter()
        .any(|name| name.starts_with(b"wp-postpass_") || name.starts_with(b"comment_author_"))
    {
        return unsupported("post-password and commenter cookies on REST requests");
    }
    let jsonp_enabled = apply_filters(ctx, "rest_jsonp_enabled", Value::Bool(true), &[]).to_bool();
    // $_GET['_jsonp'] is a callback only when truthy.
    let jsonp_callback: Option<Value> = get
        .get(&Key::from_bytes(b"_jsonp".to_vec()))
        .filter(|callback| callback.to_bool())
        .cloned();
    // HTTP method override for clients that can't use PUT/PATCH/DELETE:
    // $_GET['_method'] first, then X-HTTP-Method-Override
    // (WP_REST_Request::set_method upper-cases it).
    let mut method_overridden = false;
    let method = match get.get(&Key::from_bytes(b"_method".to_vec())) {
        Some(Value::String(m)) => String::from_utf8_lossy(m).to_ascii_uppercase(),
        Some(_) => return unsupported("non-string _method"),
        None => match ctx.method_override() {
            Some(m) => {
                method_overridden = true;
                String::from_utf8_lossy(&m).to_ascii_uppercase()
            }
            None => ctx.request_method().to_string(),
        },
    };
    if !matches!(
        method.as_str(),
        "GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE" | "OPTIONS"
    ) {
        return unsupported(format!("REST {method} requests"));
    }
    // A HEAD request runs the route's GET handler (no core route registers
    // HEAD) and is served without a body.
    let head = method == "HEAD";
    let method = if head { "GET".to_string() } else { method };
    let mut headers: Vec<(String, String)> = Vec::new();
    let charset = string_of(
        wprs_options::get(ctx, "blog_charset", None)?,
        "blog_charset",
    )?;
    let content_type = if jsonp_callback.is_some() && jsonp_enabled {
        "application/javascript"
    } else {
        "application/json"
    };
    send_header(
        &mut headers,
        "Content-Type",
        format!(
            "{content_type}; charset={}",
            String::from_utf8_lossy(&charset)
        ),
    );
    send_header(&mut headers, "X-Robots-Tag", "noindex".into());
    if let Some((name, value)) = wprs_feeds::links::rest_link_header(ctx)? {
        send_header(&mut headers, &name, value);
    }
    send_header(&mut headers, "X-Content-Type-Options", "nosniff".into());
    require_unhooked(ctx, "rest_enabled")?;
    if let Some(callback) = &jsonp_callback {
        // wp_check_jsonp_callback: a string of word characters and dots.
        let failure = if !jsonp_enabled {
            Some((
                "rest_callback_disabled",
                "JSONP support is disabled on this site.",
            ))
        } else if !matches!(callback, Value::String(c)
            if c.iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.')))
        {
            Some(("rest_callback_invalid", "Invalid JSONP callback function."))
        } else {
            None
        };
        if let Some((code, message)) = failure {
            // json_error(): status 400 and an echoed {code, message}.
            let body = json::encode(&assoc(vec![
                ("code", text(code.as_bytes())),
                ("message", text(message.as_bytes())),
            ]))?;
            return Ok(Response {
                status: 400,
                headers,
                body,
            });
        }
    }
    let request = Value::Object {
        class: "WP_REST_Request".into(),
        properties: PhpArray::new(),
    };
    for (filter, header, defaults) in [
        (
            "rest_exposed_cors_headers",
            "Access-Control-Expose-Headers",
            &["X-WP-Total", "X-WP-TotalPages", "Link"][..],
        ),
        (
            "rest_allowed_cors_headers",
            "Access-Control-Allow-Headers",
            &[
                "Authorization",
                "X-WP-Nonce",
                "Content-Disposition",
                "Content-MD5",
                "Content-Type",
            ][..],
        ),
    ] {
        require_unhooked(ctx, filter)?;
        let _ = &request;
        send_header(&mut headers, header, defaults.join(", "));
    }
    // check_authentication: the rest_authentication_errors defaults
    // (application passwords at 90, rest_cookie_check_errors at 100).
    require_unhooked(ctx, "rest_authentication_errors")?;
    let auth = authenticate(ctx)?;
    // determine_current_user: wp_validate_logged_in_cookie runs before
    // wp_validate_application_password (both priority 20, added in that
    // order), so a cookie session makes an Authorization header irrelevant
    // to authentication. Application passwords themselves are not ported.
    if ctx.has_authorization() && auth.user_id == 0 {
        return unsupported("Authorization headers on REST requests");
    }
    let mut logged_in = auth.user_id != 0;
    let mut force_nocache = false;
    let mut auth_error = None;
    // rest_cookie_check_errors: $_REQUEST['_wpnonce'] before X-WP-Nonce.
    let nonce = match get.get(&Key::from_bytes(b"_wpnonce".to_vec())) {
        Some(Value::String(nonce)) => Some(nonce.clone()),
        Some(_) => return unsupported("non-string _wpnonce"),
        None => ctx.wp_nonce_header().map(<[u8]>::to_vec),
    };
    match nonce {
        None => logged_in = false,
        Some(nonce) => {
            let action = text(b"wp_rest");
            match wprs_auth::cookie::wp_verify_nonce(
                ctx,
                &nonce,
                &action,
                auth.user_id,
                &auth.token,
            )
            .map_err(|e| RestError::Unsupported(e.to_string()))?
            {
                None => {
                    force_nocache = true;
                    auth_error = Some(RestErrorResponse {
                        code: "rest_cookie_invalid_nonce",
                        message: "Cookie check failed",
                        status: 403,
                    });
                }
                Some(_) => {
                    if auth.user_id != 0 {
                        ctx.set_current_user(auth.user_id);
                    }
                    let fresh =
                        wprs_auth::cookie::wp_create_nonce(ctx, &action, auth.user_id, &auth.token)
                            .map_err(|e| RestError::Unsupported(e.to_string()))?;
                    send_header(
                        &mut headers,
                        "X-WP-Nonce",
                        String::from_utf8_lossy(&fresh).into_owned(),
                    );
                }
            }
        }
    }
    let mut result = match auth_error {
        Some(error) => error.into_response(),
        None => dispatch(ctx, &route, &method, get)?,
    };
    // rest_post_dispatch: rest_send_allow_header, then rest_filter_response_fields
    // (a no-op without `_fields`).
    require_unhooked(ctx, "rest_post_dispatch")?;
    send_allow_header(ctx, &route, &method, get, None, &mut result)?;
    let enveloped = get.get(&Key::from_bytes(b"_envelope".to_vec())).is_some();
    if enveloped {
        if route == oembed::EMBED.as_bytes() {
            return unsupported("REST _envelope on the oEmbed route");
        }
        // envelope_response, then rest_ensure_response: a fresh 200
        // response whose data is the envelope and which has no headers.
        require_unhooked(ctx, "rest_envelope_response")?;
        let envelope_status = result.status;
        let mut envelope_headers = PhpArray::new();
        for (name, value) in &result.headers {
            // The collections pass (int) totals to WP_REST_Response::header.
            let value = match (name.as_str(), value.parse::<i64>()) {
                ("X-WP-Total" | "X-WP-TotalPages", Ok(n)) => Value::Int(n),
                _ => text(value.as_bytes()),
            };
            envelope_headers.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
        }
        let body = response_to_data(ctx, get, result)?;
        result = RestResponse::new(assoc(vec![
            ("body", body),
            ("status", Value::Int(i64::from(envelope_status))),
            ("headers", Value::Array(envelope_headers)),
        ]));
        result.links_checked = true;
    }
    for (name, value) in &result.headers {
        if name == "Set-Cookie" {
            // PHP's setcookie() queues one header per cookie: a handler joins
            // them with newlines, which no header value can contain.
            headers.extend(value.split('\n').map(|c| (name.clone(), c.to_string())));
        } else {
            send_header(&mut headers, name, value.clone());
        }
    }
    let nocache = apply_filters(
        ctx,
        "rest_send_nocache_headers",
        Value::Bool(logged_in),
        &[],
    )
    .to_bool();
    // No-cache headers also follow a method override that ended in a 4xx.
    let overridden_4xx = method_overridden && (400..500).contains(&result.status);
    if nocache || force_nocache || overridden_4xx {
        // wp_get_nocache_headers(); Last-Modified => false removes the header.
        require_unhooked(ctx, "nocache_headers")?;
        send_header(
            &mut headers,
            "Expires",
            "Wed, 11 Jan 1984 05:00:00 GMT".into(),
        );
        send_header(
            &mut headers,
            "Cache-Control",
            "no-cache, must-revalidate, max-age=0, no-store, private".into(),
        );
        headers.retain(|(name, _)| !name.eq_ignore_ascii_case("Last-Modified"));
    }
    // rest_pre_serve_request: rest_send_cors_headers, _oembed_rest_pre_serve_request.
    require_unhooked(ctx, "rest_pre_serve_request")?;
    // rest_send_cors_headers: get_http_origin() is the non-empty Origin
    // header through the http_origin filter.
    require_unhooked(ctx, "http_origin")?;
    match ctx.http_origin().filter(|origin| !origin.is_empty()) {
        Some(origin) => {
            // Requests from file:// and data: URLs send "Origin: null".
            let origin = if origin == b"null" {
                origin
            } else {
                match wprs_formatting::url::sanitize_url(ctx, Value::String(origin), Value::Null) {
                    Ok(Value::String(url)) => url,
                    Ok(_) => return unsupported("non-string sanitized REST origin"),
                    Err(error) => return unsupported(error.to_string()),
                }
            };
            send_header(
                &mut headers,
                "Access-Control-Allow-Origin",
                String::from_utf8_lossy(&origin).into_owned(),
            );
            send_header(
                &mut headers,
                "Access-Control-Allow-Methods",
                "OPTIONS, GET, POST, PUT, PATCH, DELETE".into(),
            );
            send_header(
                &mut headers,
                "Access-Control-Allow-Credentials",
                "true".into(),
            );
            headers.push(("Vary".into(), "Origin".into()));
        }
        None if !logged_in => headers.push(("Vary".into(), "Origin".into())),
        None => {}
    }
    let status = result.status;
    if head {
        // serve_request returns before response_to_data and the echo.
        return Ok(Response {
            status,
            headers,
            body: Vec::new(),
        });
    }
    let data = if enveloped {
        // The envelope has no links and `_fields` already applied.
        result.data
    } else {
        response_to_data(ctx, get, result)?
    };
    // _oembed_rest_pre_serve_request: the oEmbed route's XML format.
    if route == oembed::EMBED.as_bytes()
        && method == "GET"
        && matches!(get.get(&Key::from_bytes(b"format".to_vec())), Some(Value::String(f)) if f == b"xml")
    {
        let body = oembed::create_xml(ctx, &data)?;
        headers.retain(|(name, _)| !name.eq_ignore_ascii_case("Content-Type"));
        let charset = string_of(
            wprs_options::get(ctx, "blog_charset", None)?,
            "blog_charset",
        )?;
        send_header(
            &mut headers,
            "Content-Type",
            format!("text/xml; charset={}", String::from_utf8_lossy(&charset)),
        );
        return Ok(Response {
            status,
            headers,
            body,
        });
    }
    require_unhooked(ctx, "rest_pre_echo_response")?;
    let mut body = json::encode(&data)?;
    if let Some(Value::String(callback)) = &jsonp_callback {
        // Prepend '/**/' to mitigate possible JSONP Flash attacks.
        let mut wrapped = b"/**/".to_vec();
        wrapped.extend_from_slice(callback);
        wrapped.push(b'(');
        wrapped.append(&mut body);
        wrapped.push(b')');
        body = wrapped;
    }
    Ok(Response {
        status,
        headers,
        body,
    })
}

impl From<wprs_theme::ThemeError> for RestError {
    fn from(error: wprs_theme::ThemeError) -> Self {
        match error {
            wprs_theme::ThemeError::Query(wprs_query::QueryError::Database) => Self::Database,
            other => Self::Unsupported(other.to_string()),
        }
    }
}

/// rest_preload_api_request over block_editor_rest_api_preload's paths for
/// the current (already authenticated) user: each `(path, method)` is
/// dispatched internally (rest_do_request), passed through the
/// rest_post_dispatch defaults and WP_REST_Server::response_to_data, and
/// kept when its status is 200, keyed by path (OPTIONS ones under
/// `OPTIONS`). Returns the memo array.
pub fn preload<C: RestContext + 'static>(
    ctx: &mut C,
    paths: &[(String, &str)],
) -> Result<Value, RestError> {
    require_unhooked(ctx, "rest_post_dispatch")?;
    let mut memo = PhpArray::new();
    for (path, method) in paths {
        if path.is_empty() {
            continue;
        }
        let method = if matches!(*method, "GET" | "OPTIONS") {
            *method
        } else {
            "GET"
        };
        // untrailingslashit( $path ), then parse_url().
        let mut path = path.trim_end_matches(['/', '\\']).to_string();
        if path.is_empty() {
            path = "/".into();
        }
        if path.contains('#') || path.starts_with("//") || path.contains("://") {
            return unsupported("preload paths with fragments or authorities");
        }
        let (route, query) = match path.split_once('?') {
            Some((route, query)) => (route.to_string(), Some(query.to_string())),
            None => (path.clone(), None),
        };
        let route = if route != "/" {
            let trimmed = route.trim_end_matches(['/', '\\']).to_string();
            path = match &query {
                Some(query) => format!("{trimmed}?{query}"),
                None => trimmed.clone(),
            };
            trimmed
        } else {
            route
        };
        let get = match &query {
            Some(query) if !query.is_empty() => {
                wprs_php::functions::parse_str_arrays(query.as_bytes())
            }
            _ => PhpArray::new(),
        };
        let mut result = dispatch(ctx, route.as_bytes(), method, &get)?;
        if result.status != 200 {
            continue;
        }
        send_allow_header(ctx, route.as_bytes(), method, &get, None, &mut result)?;
        let mut headers = PhpArray::new();
        for (name, value) in &result.headers {
            // The collections pass (int) totals to WP_REST_Response::header.
            let value = if matches!(name.as_str(), "X-WP-Total" | "X-WP-TotalPages") {
                match value.parse::<i64>() {
                    Ok(n) => Value::Int(n),
                    Err(_) => text(value.as_bytes()),
                }
            } else {
                text(value.as_bytes())
            };
            headers.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
        }
        let data = match response_to_data(ctx, &get, result)? {
            // (array) $data.
            Value::Object { properties, .. } => Value::Array(properties),
            Value::Array(array) => Value::Array(array),
            _ => return unsupported("non-array preloaded REST data"),
        };
        let entry = assoc(vec![("body", data), ("headers", Value::Array(headers))]);
        let key = Key::from_bytes(path.into_bytes());
        if method == "OPTIONS" {
            let options = Key::from_bytes(b"OPTIONS".to_vec());
            let mut group = match memo.get(&options) {
                Some(Value::Array(group)) => group.clone(),
                _ => PhpArray::new(),
            };
            group.insert(key, entry);
            memo.insert(options, Value::Array(group));
        } else {
            memo.insert(key, entry);
        }
    }
    Ok(Value::Array(memo))
}
