//! class-wp-rest-menu-items-controller.php create_item (with its permission
//! check, prepare_item_for_database and prepare_item_for_response) and
//! nav-menu.php wp_update_nav_menu_item / wp_setup_nav_menu_item, for
//! custom-link menu items. Items of the post_type, post_type_archive and
//! taxonomy types are not ported yet and fail with 501.
use crate::post_save::{self, Prepared};
use crate::post_writes::{model_error, param};
use crate::url::{add_query_arg, rest_url};
use crate::{
    Links, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link, assoc, list,
    posts, require_unhooked, text, unsupported,
};
use wprs_db::Field;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;

pub(crate) const COLLECTION: &str = "/wp/v2/menu-items";
pub(crate) const ITEM: &str = r"/wp/v2/menu-items/(?P<id>[\d]+)";

/// The request fields create_item reads; anything else that changes the
/// result (meta, author, sticky) is not ported.
const FIELDS: &[&str] = &[
    "title",
    "type",
    "status",
    "parent",
    "attr_title",
    "classes",
    "description",
    "menu_order",
    "object",
    "object_id",
    "target",
    "url",
    "xfn",
    "menus",
    "id",
];

fn error(code: &'static str, message: &'static str, status: u16) -> RestErrorResponse {
    RestErrorResponse {
        code,
        message,
        status,
    }
}

fn filled(args: &PhpArray, name: &str) -> bool {
    param(args, name).is_some_and(|value| !matches!(value, Value::Null) && value.to_bool())
}

/// An integer argument (JSON number or numeric query string) at or above
/// `minimum`; other values would fail rest_validate_value_from_schema.
fn int_arg(args: &PhpArray, name: &str, minimum: i64) -> Result<Option<i64>, RestError> {
    let value = match param(args, name) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Int(value)) => *value,
        Some(Value::String(bytes))
            if !bytes.is_empty()
                && bytes.len() < 18
                && bytes.iter().all(|c| c.is_ascii_digit()) =>
        {
            Value::String(bytes.clone()).to_int()
        }
        Some(_) => return unsupported(format!("menu item {name} values that are not integers")),
    };
    if value < minimum {
        return unsupported(format!("menu item {name} values below the schema minimum"));
    }
    Ok(Some(value))
}

fn string_param(args: &PhpArray, name: &str) -> Result<Option<Vec<u8>>, RestError> {
    match param(args, name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => unsupported(format!("menu item {name} values that are not strings")),
    }
}

fn sanitize_text<C: RestContext>(ctx: &mut C, value: Vec<u8>) -> Result<Vec<u8>, RestError> {
    match wprs_formatting::text::sanitize_text_field(ctx, Value::String(value)) {
        Ok(Value::String(value)) => Ok(value),
        Ok(_) => unsupported("non-string sanitize_text_field results"),
        Err(error) => unsupported(format!("sanitize_text_field: {error:?}")),
    }
}

fn sanitize_url<C: RestContext>(ctx: &mut C, url: &[u8]) -> Result<Vec<u8>, RestError> {
    match wprs_formatting::url::sanitize_url(ctx, Value::String(url.to_vec()), Value::Null) {
        Ok(Value::String(url)) => Ok(url),
        Ok(_) => unsupported("non-string sanitize_url results"),
        Err(error) => unsupported(format!("sanitize_url: {error:?}")),
    }
}

/// The classes/xfn sanitize_callback: array_map( 'sanitize_html_class',
/// wp_parse_list( $value ) ).
fn class_list<C: RestContext>(
    ctx: &mut C,
    args: &PhpArray,
    name: &str,
) -> Result<Option<Vec<Vec<u8>>>, RestError> {
    let items: Vec<Vec<u8>> = match param(args, name) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(value)) => value
            .split(|c| matches!(c, b' ' | b',' | b'\t' | b'\n' | b'\r' | b'\x0c'))
            .filter(|part| !part.is_empty())
            .map(<[u8]>::to_vec)
            .collect(),
        Some(Value::Array(items))
            if items
                .iter()
                .enumerate()
                .all(|(i, (key, _))| *key == Key::Int(i as i64)) =>
        {
            let mut out = Vec::new();
            for (_, item) in items.iter() {
                let Value::String(item) = item else {
                    return unsupported(format!("menu item {name} entries that are not strings"));
                };
                out.push(item.clone());
            }
            out
        }
        Some(_) => return unsupported(format!("menu item {name} values of other types")),
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(posts::sanitize_html_class(ctx, &item, b"")?);
    }
    Ok(Some(out))
}

/// create_item_permissions_check (WP_REST_Posts_Controller) for nav_menu_item.
pub(crate) fn create_permission<C: RestContext>(
    ctx: &mut C,
    args: &PhpArray,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if filled(args, "id") {
        return Ok(Err(error(
            "rest_post_exists",
            "Cannot create existing post.",
            400,
        )));
    }
    if param(args, "author").is_some() || param(args, "sticky").is_some() {
        return unsupported("menu item author or sticky arguments");
    }
    // check_assign_terms_permission: assign_term maps to the nav_menu
    // assign_terms cap, edit_theme_options, the same as create_posts.
    posts::create_permission(ctx, &posts::NAV_MENU_ITEM)
}

/// get_items_permissions_check: the posts controller's check, then
/// check_has_read_only_access. Only the Allow header uses it so far; the GET
/// handler is not ported.
pub(crate) fn get_items_permission<C: RestContext>(
    ctx: &mut C,
    q: &crate::params::Query,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if let Err(denied) = posts::get_items_permission(ctx, &posts::NAV_MENU_ITEM, q)? {
        return Ok(Err(denied));
    }
    read_only_access(ctx)
}

/// get_item_permissions_check: the posts controller's check, then
/// check_has_read_only_access (the self link's targetHints use it).
pub(crate) fn get_item_permission<C: RestContext>(
    ctx: &mut C,
    matched: &crate::Matched,
    q: &crate::params::Query,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if let Err(denied) = posts::get_item_permission(ctx, &posts::NAV_MENU_ITEM, matched, q)? {
        return Ok(Err(denied));
    }
    read_only_access(ctx)
}

/// check_has_read_only_access.
fn read_only_access<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    require_unhooked(ctx, "rest_menu_read_access")?;
    // edit_theme_options, edit_posts, then each REST post type's edit_posts
    // capability (edit_pages is the only one not already checked).
    for cap in [&b"edit_theme_options"[..], b"edit_posts", b"edit_pages"] {
        if crate::can(ctx, cap, &[])? {
            return Ok(Ok(()));
        }
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_view",
        message: "Sorry, you are not allowed to view menu items.",
        status: crate::auth_required_code(ctx),
    }))
}

/// A wp_update_nav_menu_item argument array (the `menu-item-*` keys).
struct NavItem {
    menu_id: i64,
    parent_id: i64,
    position: i64,
    title: Vec<u8>,
    url: Vec<u8>,
    description: Vec<u8>,
    attr_title: Vec<u8>,
    target: Vec<u8>,
    classes: Vec<u8>,
    xfn: Vec<u8>,
    status: Vec<u8>,
}

/// prepare_item_for_database for a new item; Err is the WP_Error response.
fn prepare_item<C: RestContext>(
    ctx: &mut C,
    args: &PhpArray,
) -> Result<Result<NavItem, RestErrorResponse>, RestError> {
    for (key, _) in args.iter() {
        let key = match key {
            Key::String(key) => String::from_utf8_lossy(key).into_owned(),
            Key::Int(key) => key.to_string(),
        };
        if key == "meta" || (!FIELDS.contains(&key.as_str()) && !key.starts_with('_')) {
            if matches!(key.as_str(), "context" | "rest_route") {
                continue;
            }
            return unsupported(format!("menu item argument {key}"));
        }
    }
    let item_type = string_param(args, "type")?.unwrap_or_else(|| b"custom".to_vec());
    match item_type.as_slice() {
        b"custom" => {}
        b"taxonomy" | b"post_type" | b"post_type_archive" => {
            return unsupported("menu items of the taxonomy and post type types");
        }
        _ => return unsupported("menu item type values outside the schema enum"),
    }
    let status = string_param(args, "status")?.unwrap_or_else(|| b"publish".to_vec());
    if !matches!(
        status.as_slice(),
        b"publish" | b"future" | b"draft" | b"pending" | b"private"
    ) {
        return unsupported("menu item status values outside the schema enum");
    }
    let target = string_param(args, "target")?.unwrap_or_default();
    if !matches!(target.as_slice(), b"" | b"_blank") {
        return unsupported("menu item target values outside the schema enum");
    }
    let url = match string_param(args, "url")? {
        None => Vec::new(),
        Some(url) if url.is_empty() => url,
        // The validate_callback accepts what sanitize_url keeps; the default
        // sanitize_callback (format uri) is sanitize_url.
        Some(url) => {
            let sanitized = sanitize_url(ctx, &url)?;
            if sanitized.is_empty() {
                return unsupported("menu item urls that sanitize_url empties");
            }
            sanitized
        }
    };
    let title = match param(args, "title") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::String(title)) => title.clone(),
        Some(Value::Array(title)) => match title.get(&Key::from_bytes(b"raw".to_vec())) {
            Some(Value::String(raw)) => raw.clone(),
            None => Vec::new(),
            Some(_) => return unsupported("menu item title.raw values that are not strings"),
        },
        Some(_) => return unsupported("menu item title values of other types"),
    };
    let attr_title = match string_param(args, "attr_title")? {
        Some(value) => sanitize_text(ctx, value)?,
        None => Vec::new(),
    };
    let description = match string_param(args, "description")? {
        Some(value) => sanitize_text(ctx, value)?,
        None => Vec::new(),
    };
    // object and object_id (sanitize_key, absint): a custom item's become
    // 'custom' and its own ID on save.
    string_param(args, "object")?;
    let classes = class_list(ctx, args, "classes")?.unwrap_or_default();
    let xfn = class_list(ctx, args, "xfn")?.unwrap_or_default();
    // The schema defaults: parent 0, menu_order 1, object_id 0.
    let parent_id = int_arg(args, "parent", 0)?.unwrap_or(0);
    let position = int_arg(args, "menu_order", 1)?.unwrap_or(1);
    int_arg(args, "object_id", 0)?;
    // ! empty( $request['menus'] ): absint.
    let menu_id = int_arg(args, "menus", 0)?.unwrap_or(0);
    // The custom type requires a title and a url.
    let mut errors = Vec::new();
    if title.is_empty() {
        errors.push(error(
            "rest_title_required",
            "The title is required when using a custom menu item type.",
            400,
        ));
    }
    if url.is_empty() || url == b"0" {
        errors.push(error(
            "rest_url_required",
            "The url is required when using a custom menu item type.",
            400,
        ));
    }
    match errors.len() {
        0 => {}
        1 => return Ok(Err(errors.remove(0))),
        _ => return unsupported("menu item WP_Error responses with several errors"),
    }
    require_unhooked(ctx, "rest_pre_insert_nav_menu_item")?;
    Ok(Ok(NavItem {
        menu_id,
        parent_id,
        position,
        title,
        url,
        description,
        attr_title,
        target,
        classes: classes.join(&b' '),
        xfn: xfn.join(&b' '),
        // Only draft / publish are valid post statuses for menu items.
        status: if status == b"publish" {
            status
        } else {
            b"draft".to_vec()
        },
    }))
}

/// wp_get_nav_menu_object( $menu_id ): whether the nav_menu term exists.
fn menu_exists<C: RestContext>(ctx: &mut C, menu_id: i64) -> Result<bool, RestError> {
    let prefix = ctx.table_prefix();
    Ok(!ctx
        .query_column(&format!(
            "SELECT tt.term_id FROM {prefix}term_taxonomy AS tt WHERE tt.term_id = {menu_id} AND tt.taxonomy = 'nav_menu' LIMIT 1"
        ))?
        .is_empty())
}

/// update_post_meta for a new item's array value (stored like maybe_serialize).
fn add_array_meta<C: RestContext>(
    ctx: &mut C,
    id: i64,
    key: &str,
    values: &[Vec<u8>],
) -> Result<(), RestError> {
    let value = list(values.iter().map(|v| text(v)).collect());
    let stored = wprs_php::encode_stored(&value)
        .map_err(|_| RestError::Unsupported("post meta encoding".into()))?;
    for hook in [
        "add_post_metadata",
        "update_post_metadata",
        "add_post_meta",
        "added_post_meta",
    ] {
        require_unhooked(ctx, hook)?;
    }
    ctx.insert_row(
        "postmeta",
        &[
            ("post_id", Field::Int(id)),
            ("meta_key", Field::text(key)),
            ("meta_value", Field::Text(stored)),
        ],
    )
    .map_err(model_error)?;
    Ok(())
}

/// wp_update_nav_menu_item( $menu_id, 0, $item, false ) for a new custom item.
fn insert_nav_menu_item<C: RestContext>(
    ctx: &mut C,
    item: &NavItem,
) -> Result<Result<i64, RestErrorResponse>, RestError> {
    if item.menu_id != 0 && !menu_exists(ctx, item.menu_id)? {
        return Ok(Err(error("invalid_menu_id", "Invalid menu ID.", 400)));
    }
    for hook in ["wp_add_nav_menu_item", "wp_update_nav_menu_item"] {
        require_unhooked(ctx, hook)?;
    }
    let position = if item.menu_id == 0 { 1 } else { item.position };
    let prepared: Prepared = vec![
        ("menu_order", position.to_string().into_bytes()),
        ("ping_status", Vec::new()),
        ("post_content", item.description.clone()),
        ("post_excerpt", item.attr_title.clone()),
        ("post_parent", b"0".to_vec()),
        ("post_title", item.title.clone()),
        ("post_type", b"nav_menu_item".to_vec()),
        ("post_status", item.status.clone()),
    ];
    let id = match post_save::insert_post_with(
        ctx,
        &posts::NAV_MENU_ITEM,
        None,
        &prepared,
        false,
        false,
    )? {
        Ok(id) => id,
        // wp_insert_post's WP_Error gets status 500 (db_insert_error) or 400.
        Err(error) => return Ok(Err(error)),
    };
    if item.menu_id != 0 {
        post_save::set_object_terms(ctx, id, &[item.menu_id], "nav_menu")?;
    }
    // A custom item points at itself.
    let parent = if item.parent_id == id {
        0
    } else {
        item.parent_id
    };
    post_save::update_post_meta(ctx, id, "_menu_item_type", b"custom")?;
    post_save::update_post_meta(
        ctx,
        id,
        "_menu_item_menu_item_parent",
        parent.to_string().as_bytes(),
    )?;
    post_save::update_post_meta(ctx, id, "_menu_item_object_id", id.to_string().as_bytes())?;
    post_save::update_post_meta(ctx, id, "_menu_item_object", b"custom")?;
    // sanitize_key( '_blank' | '' ) keeps the value.
    post_save::update_post_meta(ctx, id, "_menu_item_target", &item.target)?;
    let mut classes = Vec::new();
    for class in item.classes.split(|c| *c == b' ') {
        classes.push(posts::sanitize_html_class(ctx, class, b"")?);
    }
    let mut xfn = Vec::new();
    for class in item.xfn.split(|c| *c == b' ') {
        xfn.push(posts::sanitize_html_class(ctx, class, b"")?);
    }
    add_array_meta(ctx, id, "_menu_item_classes", &classes)?;
    post_save::update_post_meta(ctx, id, "_menu_item_xfn", &xfn.join(&b' '))?;
    let url = sanitize_url(ctx, item.url.trim_ascii())?;
    post_save::update_post_meta(ctx, id, "_menu_item_url", &url)?;
    if item.menu_id == 0 {
        let now = wprs_auth::cookie::AuthContext::now(ctx);
        post_save::update_post_meta(ctx, id, "_menu_item_orphaned", now.to_string().as_bytes())?;
    }
    Ok(Ok(id))
}

/// WP_REST_Menu_Items_Controller::create_item.
pub(crate) fn create_item<C: RestContext + 'static>(ctx: &mut C, args: &PhpArray) -> Outcome {
    if filled(args, "id") {
        return Ok(Err(error(
            "rest_post_exists",
            "Cannot create existing post.",
            400,
        )));
    }
    let item = match prepare_item(ctx, args)? {
        Ok(item) => item,
        Err(error) => return Ok(Err(error)),
    };
    let id = match insert_nav_menu_item(ctx, &item)? {
        Ok(id) => id,
        Err(error) => return Ok(Err(error)),
    };
    for hook in [
        "rest_insert_nav_menu_item",
        "rest_after_insert_nav_menu_item",
        "wp_after_insert_post",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let mut response = item_response(ctx, id, true)?;
    response.status = 201;
    response.header(
        "Location",
        String::from_utf8_lossy(&rest_url(ctx, format!("wp/v2/menu-items/{id}").as_bytes())?)
            .into_owned(),
        true,
    );
    Ok(Ok(response))
}

fn meta_value<C: RestContext>(ctx: &mut C, id: i64, key: &str) -> Result<Vec<u8>, RestError> {
    Ok(post_save::meta_values(ctx, id, key)?
        .into_iter()
        .next()
        .unwrap_or_default())
}

/// wp_setup_nav_menu_item for a custom-link nav_menu_item post.
struct MenuItem {
    title: Vec<u8>,
    url: Vec<u8>,
    item_type: Vec<u8>,
    object: Vec<u8>,
    object_id: i64,
    parent: i64,
    target: Vec<u8>,
    attr_title: Vec<u8>,
    description: Vec<u8>,
    classes: Vec<Value>,
    xfn: Vec<u8>,
}

fn setup_nav_menu_item<C: RestContext>(
    ctx: &mut C,
    post: &Row,
    id: i64,
) -> Result<MenuItem, RestError> {
    for hook in [
        "pre_wp_setup_nav_menu_item",
        "wp_setup_nav_menu_item",
        "nav_menu_attr_title",
        "nav_menu_description",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let item_type = meta_value(ctx, id, "_menu_item_type")?;
    // Any type but post_type, post_type_archive and taxonomy (an empty one
    // too) takes the custom-link branch.
    if matches!(
        item_type.as_slice(),
        b"post_type" | b"post_type_archive" | b"taxonomy"
    ) {
        return unsupported("responses for menu items of the taxonomy and post type types");
    }
    let attr_title = crate::post_writes::field(post, "post_excerpt");
    let content = crate::post_writes::field(post, "post_content");
    // nav_menu_attr_title and nav_menu_description run wptexturize and
    // strip_tags, and the description goes through wp_trim_words first.
    if !attr_title.is_empty() || !content.is_empty() {
        return unsupported("menu item attr_title and description display filters");
    }
    // (array) get_post_meta( $id, '_menu_item_classes', true ): a missing or
    // empty value is array( '' ).
    let classes = match wprs_php::decode_stored(&meta_value(ctx, id, "_menu_item_classes")?) {
        Value::Array(items) => items.iter().map(|(_, v)| v.clone()).collect(),
        Value::Null => Vec::new(),
        other => vec![other],
    };
    Ok(MenuItem {
        title: crate::post_writes::field(post, "post_title"),
        url: meta_value(ctx, id, "_menu_item_url")?,
        object: meta_value(ctx, id, "_menu_item_object")?,
        object_id: Value::String(meta_value(ctx, id, "_menu_item_object_id")?).to_int(),
        parent: Value::String(meta_value(ctx, id, "_menu_item_menu_item_parent")?).to_int(),
        target: meta_value(ctx, id, "_menu_item_target")?,
        item_type,
        attr_title,
        description: Vec::new(),
        classes,
        xfn: meta_value(ctx, id, "_menu_item_xfn")?,
    })
}

/// get_the_terms( $item, 'nav_menu' ): the first menu's ID, None for none.
fn item_menu<C: RestContext>(ctx: &mut C, id: i64) -> Result<Option<i64>, RestError> {
    let prefix = ctx.table_prefix();
    // wp_get_object_terms orders by name.
    Ok(ctx
        .query_column(&format!(
            "SELECT t.term_id FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id INNER JOIN {prefix}term_relationships AS tr ON tr.term_taxonomy_id = tt.term_taxonomy_id WHERE tt.taxonomy = 'nav_menu' AND tr.object_id = {id} ORDER BY t.name ASC"
        ))?
        .first()
        .map(|term| Value::String(term.clone()).to_int()))
}

/// WP_REST_Menu_Items_Controller::prepare_item_for_response.
pub(crate) fn item_response<C: RestContext + 'static>(
    ctx: &mut C,
    id: i64,
    edit: bool,
) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_prepare_nav_menu_item")?;
    let post = posts::get_post(ctx, id)?.ok_or(RestError::Database)?;
    let item = setup_nav_menu_item(ctx, &post, id)?;
    // apply_filters( 'the_title', $menu_item->title, $menu_item->ID ).
    let mut title_row = post.clone();
    crate::post_writes::set(&mut title_row, "post_title", item.title.clone());
    crate::post_writes::set(&mut title_row, "post_password", Vec::new());
    crate::post_writes::set(&mut title_row, "post_status", b"publish".to_vec());
    let rendered = wprs_feeds::content::get_the_title(ctx, &title_row)?;
    let mut xfn = Vec::new();
    for class in item.xfn.split(|c| *c == b' ') {
        xfn.push(text(&posts::sanitize_html_class(ctx, class, b"")?));
    }
    let title = if edit {
        assoc(vec![
            ("raw", text(&item.title)),
            ("rendered", text(&rendered)),
        ])
    } else {
        assoc(vec![("rendered", text(&rendered))])
    };
    let mut fields = vec![
        ("id", Value::Int(id)),
        ("title", title),
        (
            "status",
            text(&crate::post_writes::field(&post, "post_status")),
        ),
        ("url", text(&item.url)),
        ("attr_title", text(&item.attr_title)),
        ("description", text(&item.description)),
        ("type", text(&item.item_type)),
        ("type_label", text(b"Custom Link")),
        ("object", text(&item.object)),
        ("object_id", Value::Int(item.object_id.abs())),
        ("parent", Value::Int(item.parent)),
        (
            "menu_order",
            Value::Int(Value::String(crate::post_writes::field(&post, "menu_order")).to_int()),
        ),
        ("target", text(&item.target)),
        ("classes", list(item.classes)),
        ("xfn", list(xfn)),
        ("invalid", Value::Bool(false)),
        ("meta", list(Vec::new())),
    ];
    let menu = item_menu(ctx, id)?;
    if let Some(menu) = menu {
        fields.push(("menus", Value::Int(menu)));
    }
    let mut response = RestResponse::new(assoc(fields));
    response.links = prepare_links(ctx, id)?;
    if edit {
        let self_href = response.links["self"][0].0.clone();
        for rel in available_actions(ctx)? {
            add_link(&mut response.links, rel, self_href.clone(), Vec::new());
        }
    }
    Ok(response)
}

/// WP_REST_Menu_Items_Controller::prepare_links for a custom item: the
/// posts controller's links (no author, replies, revisions or attachments
/// for nav_menu_item) and no linked object.
fn prepare_links<C: RestContext>(ctx: &mut C, id: i64) -> Result<Links, RestError> {
    let mut links = Links::new();
    let self_url = rest_url(ctx, format!("{COLLECTION}/{id}").as_bytes())?;
    add_link(&mut links, "self", self_url, Vec::new());
    let collection = rest_url(ctx, COLLECTION.as_bytes())?;
    add_link(&mut links, "collection", collection, Vec::new());
    let about = rest_url(ctx, b"wp/v2/types/nav_menu_item")?;
    add_link(&mut links, "about", about, Vec::new());
    let menus = rest_url(ctx, b"/wp/v2/menus")?;
    let href = add_query_arg(ctx, &[(b"post".to_vec(), Value::Int(id))], &menus)?;
    add_link(
        &mut links,
        "https://api.w.org/term",
        href,
        vec![
            ("taxonomy".into(), text(b"nav_menu")),
            ("embeddable".into(), Value::Bool(true)),
        ],
    );
    Ok(links)
}

/// get_available_actions in the edit context: publish_posts and the nav_menu
/// term caps are all edit_theme_options.
fn available_actions<C: RestContext>(ctx: &mut C) -> Result<Vec<&'static str>, RestError> {
    let mut rels = Vec::new();
    let manage = crate::can(ctx, b"edit_theme_options", &[])?;
    if manage {
        rels.push("https://api.w.org/action-publish");
    }
    if crate::can(ctx, b"unfiltered_html", &[])? {
        rels.push("https://api.w.org/action-unfiltered-html");
    }
    if manage {
        rels.push("https://api.w.org/action-create-menus");
        rels.push("https://api.w.org/action-assign-menus");
    }
    Ok(rels)
}
