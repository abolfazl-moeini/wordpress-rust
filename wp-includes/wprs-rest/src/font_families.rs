//! WP_REST_Font_Families_Controller and WP_REST_Font_Faces_Controller reads:
//! the font library of the site editor's typography styles. Both extend the
//! posts controller over the wp_font_family / wp_font_face post types (every
//! capability edit_theme_options). Writes (font installs and uploads) refuse.
use crate::url::rest_url;
use crate::{
    Links, Matched, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link,
    assoc, for_collection, list, require_unhooked, text,
};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;
use wprs_query::wp_query::{WpQuery, post_field};

/// LATEST_THEME_JSON_VERSION_SUPPORTED.
const THEME_JSON_VERSION: i64 = 3;

/// The font_face_settings properties of the faces schema, in order.
const FACE_SETTINGS: &[&str] = &[
    "fontFamily",
    "fontStyle",
    "fontWeight",
    "fontDisplay",
    "src",
    "fontStretch",
    "ascentOverride",
    "descentOverride",
    "fontVariant",
    "fontFeatureSettings",
    "fontVariationSettings",
    "lineGapOverride",
    "sizeAdjust",
    "unicodeRange",
    "preview",
];

pub(crate) const FAMILIES: &str = "/wp/v2/font-families";
pub(crate) const FAMILY: &str = r"/wp/v2/font-families/(?P<id>[\d]+)";
pub(crate) const FACES: &str = r"/wp/v2/font-families/(?P<font_family_id>[\d]+)/font-faces";
pub(crate) const FACE: &str =
    r"/wp/v2/font-families/(?P<font_family_id>[\d]+)/font-faces/(?P<id>[\d]+)";

fn field(row: &Row, name: &str) -> Vec<u8> {
    post_field(row, name).unwrap_or_default().to_vec()
}
fn int(bytes: &[u8]) -> i64 {
    Value::String(bytes.to_vec()).to_int()
}
fn id_of(row: &Row) -> i64 {
    int(&field(row, "ID"))
}

/// get_items_permissions_check: the post type's `read` capability.
pub(crate) fn get_items_permission<C: RestContext>(
    ctx: &mut C,
    faces: bool,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if crate::can(ctx, b"edit_theme_options", &[])? {
        return Ok(Ok(()));
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_read",
        message: if faces {
            "Sorry, you are not allowed to access font faces."
        } else {
            "Sorry, you are not allowed to access font families."
        },
        status: crate::auth_required_code(ctx),
    }))
}

/// WP_REST_Posts_Controller::get_post for the controller's post type.
fn get_post<C: RestContext>(
    ctx: &mut C,
    id: i64,
    post_type: &[u8],
) -> Result<Result<Row, RestErrorResponse>, RestError> {
    let invalid = RestErrorResponse {
        code: "rest_post_invalid_id",
        message: "Invalid post ID.",
        status: 404,
    };
    if id <= 0 {
        return Ok(Err(invalid));
    }
    match crate::posts::get_post(ctx, id)? {
        Some(post) if id_of(&post) != 0 && field(&post, "post_type") == post_type => Ok(Ok(post)),
        _ => Ok(Err(invalid)),
    }
}

/// get_item_permissions_check: the post exists and read_post.
pub(crate) fn get_item_permission<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    faces: bool,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let id = int(matched.param("id").unwrap_or_default());
    let post_type: &[u8] = if faces {
        b"wp_font_face"
    } else {
        b"wp_font_family"
    };
    let post = match get_post(ctx, id, post_type)? {
        Ok(post) => post,
        Err(error) => return Ok(Err(error)),
    };
    if crate::can(ctx, b"read_post", &[Value::Int(id_of(&post))])? {
        return Ok(Ok(()));
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_read",
        message: if faces {
            "Sorry, you are not allowed to access this font face."
        } else {
            "Sorry, you are not allowed to access this font family."
        },
        status: crate::auth_required_code(ctx),
    }))
}

/// rest_is_field_included against `_fields`.
fn included(requested: Option<&[Vec<u8>]>, name: &[u8]) -> bool {
    requested.is_none_or(|f| crate::index::field_included(name, f))
}

/// WP_Query( post_parent, post_type wp_font_face, 99 ids by ID ASC ).
fn font_face_ids<C: RestContext>(ctx: &mut C, family: i64) -> Result<Vec<i64>, RestError> {
    let mut vars = PhpArray::new();
    for (name, value) in [
        ("fields", text(b"ids")),
        ("post_parent", Value::Int(family)),
        ("post_type", text(b"wp_font_face")),
        ("posts_per_page", Value::Int(99)),
        ("order", text(b"ASC")),
        ("orderby", text(b"id")),
        ("update_post_meta_cache", Value::Bool(false)),
        ("update_post_term_cache", Value::Bool(false)),
    ] {
        vars.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    }
    let mut query = WpQuery::default();
    query.query(ctx, vars)?;
    Ok(query.posts.iter().map(id_of).collect())
}

/// WP_REST_Font_Families_Controller::prepare_item_for_response.
fn prepare_family<C: RestContext>(
    ctx: &mut C,
    post: &Row,
    requested: Option<&[Vec<u8>]>,
) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_prepare_wp_font_family")?;
    let id = id_of(post);
    let mut fields = Vec::new();
    if included(requested, b"id") {
        fields.push(("id", Value::Int(id)));
    }
    if included(requested, b"theme_json_version") {
        fields.push(("theme_json_version", Value::Int(THEME_JSON_VERSION)));
    }
    if included(requested, b"font_faces") {
        let faces = font_face_ids(ctx, id)?;
        fields.push((
            "font_faces",
            list(faces.into_iter().map(Value::Int).collect()),
        ));
    }
    if included(requested, b"font_family_settings") {
        fields.push(("font_family_settings", family_settings(post)));
    }
    let mut response = RestResponse::new(assoc(fields));
    if included(requested, b"_links") {
        let mut links = Links::new();
        let href = rest_url(ctx, format!("{FAMILIES}/{id}").as_bytes())?;
        add_link(&mut links, "self", href, Vec::new());
        let href = rest_url(ctx, FAMILIES.as_bytes())?;
        add_link(&mut links, "collection", href, Vec::new());
        // prepare_font_face_links; add_links() skips an empty relation.
        for face in font_face_ids(ctx, id)? {
            let href = rest_url(ctx, format!("{FAMILIES}/{id}/font-faces/{face}").as_bytes())?;
            add_link(
                &mut links,
                "font_faces",
                href,
                vec![("embeddable".into(), Value::Bool(true))],
            );
        }
        response.links = links;
    }
    Ok(response)
}

/// json_decode( $post->post_content, true ).
fn decoded_content(post: &Row) -> Option<Value> {
    serde_json::from_slice::<serde_json::Value>(&field(post, "post_content"))
        .ok()
        .map(Value::from_json)
}

/// get_settings_from_post for a font family.
fn family_settings(post: &Row) -> Value {
    let settings = match decoded_content(post) {
        Some(Value::Array(settings)) => settings,
        _ => PhpArray::new(),
    };
    let setting = |name: &str| match settings.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(value) if value.to_bool() => value.clone(),
        _ => text(b""),
    };
    let or_empty = |value: Vec<u8>| {
        if Value::String(value.clone()).to_bool() {
            text(&value)
        } else {
            text(b"")
        }
    };
    assoc(vec![
        ("name", or_empty(field(post, "post_title"))),
        ("slug", or_empty(field(post, "post_name"))),
        ("fontFamily", setting("fontFamily")),
        ("preview", setting("preview")),
    ])
}

/// get_settings_from_post for a font face: the schema's keys, in the
/// stored order (array_intersect_key).
fn face_settings(post: &Row) -> Result<Value, RestError> {
    let settings = match decoded_content(post) {
        // null === json_decode(...): the required properties, empty.
        None | Some(Value::Null) => {
            return Ok(assoc(vec![
                ("fontFamily", text(b"")),
                ("src", list(Vec::new())),
            ]));
        }
        Some(Value::Array(settings)) => settings,
        Some(_) => return crate::unsupported("scalar font face settings"),
    };
    let mut out = PhpArray::new();
    for (key, value) in settings.iter() {
        if matches!(key, Key::String(k) if FACE_SETTINGS.iter().any(|p| p.as_bytes() == k.as_slice()))
        {
            out.insert(key.clone(), value.clone());
        }
    }
    Ok(Value::Array(out))
}

/// WP_REST_Font_Faces_Controller::prepare_item_for_response.
fn prepare_face<C: RestContext>(
    ctx: &mut C,
    post: &Row,
    requested: Option<&[Vec<u8>]>,
) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_prepare_wp_font_face")?;
    let id = id_of(post);
    let parent = int(&field(post, "post_parent"));
    let mut fields = Vec::new();
    if included(requested, b"id") {
        fields.push(("id", Value::Int(id)));
    }
    if included(requested, b"theme_json_version") {
        fields.push(("theme_json_version", Value::Int(THEME_JSON_VERSION)));
    }
    if included(requested, b"parent") {
        fields.push(("parent", Value::Int(parent)));
    }
    if included(requested, b"font_face_settings") {
        fields.push(("font_face_settings", face_settings(post)?));
    }
    let mut response = RestResponse::new(assoc(fields));
    if included(requested, b"_links") || included(requested, b"_embedded") {
        let mut links = Links::new();
        let href = rest_url(
            ctx,
            format!("{FAMILIES}/{parent}/font-faces/{id}").as_bytes(),
        )?;
        add_link(&mut links, "self", href, Vec::new());
        let href = rest_url(ctx, format!("{FAMILIES}/{parent}/font-faces").as_bytes())?;
        add_link(&mut links, "collection", href, Vec::new());
        let href = rest_url(ctx, format!("{FAMILIES}/{parent}").as_bytes())?;
        add_link(&mut links, "parent", href, Vec::new());
        response.links = links;
    }
    Ok(response)
}

/// The posts controller's get_items over a font post type: the collection
/// parameters both font controllers keep (no status, search or dates;
/// orderby id or include).
fn query_items<C: RestContext + 'static>(
    ctx: &mut C,
    q: &crate::params::Query,
    post_type: &str,
    route: &str,
    faces: bool,
) -> Outcome {
    require_unhooked(ctx, &format!("rest_{post_type}_query"))?;
    let orderby = q.string("orderby").unwrap_or(b"id").to_vec();
    if orderby == b"include" && q.ints("include").is_none_or(<[i64]>::is_empty) {
        return Ok(Err(RestErrorResponse {
            code: "rest_orderby_include_missing_include",
            message: "You need to define an include parameter to order by include.",
            status: 400,
        }));
    }
    let ints = |name: &str| {
        q.ints(name).map_or_else(
            || Value::Array(PhpArray::new()),
            |ids| list(ids.iter().map(|id| Value::Int(*id)).collect()),
        )
    };
    let mut args: Vec<(&str, Value)> = vec![
        ("post__not_in", ints("exclude")),
        ("post__in", ints("include")),
    ];
    if let Some(offset) = q.ints("offset") {
        args.push(("offset", Value::Int(offset[0])));
    }
    let orderby: &[u8] = if orderby == b"include" {
        b"post__in"
    } else {
        b"ID"
    };
    args.extend([
        ("order", text(q.string("order").unwrap_or(b"desc"))),
        ("orderby", text(orderby)),
        ("paged", Value::Int(q.page)),
    ]);
    if let Some(slugs) = &q.slugs {
        args.push((
            "post_name__in",
            list(slugs.iter().map(|slug| text(slug)).collect()),
        ));
    }
    args.push(("posts_per_page", Value::Int(q.per_page)));
    args.push(("post_type", text(post_type.as_bytes())));
    args.push(("ignore_sticky_posts", Value::Bool(true)));
    for (name, _) in &args {
        require_unhooked(ctx, &format!("rest_query_var-{name}"))?;
    }
    let mut vars = PhpArray::new();
    for (name, value) in args {
        vars.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    }
    let mut query = WpQuery::default();
    query.query(ctx, vars.clone())?;
    let requested = crate::params::requested_fields(&q.raw)?;
    let mut items = Vec::new();
    for post in query.posts.clone() {
        if !crate::posts::check_read_permission(ctx, &post)? {
            continue;
        }
        let response = if faces {
            prepare_face(ctx, &post, requested.as_deref())?
        } else {
            prepare_family(ctx, &post, requested.as_deref())?
        };
        items.push(for_collection(ctx, response)?);
    }
    let mut total = query.found_posts;
    if total < 1 && q.page > 1 {
        vars.remove(&Key::from_bytes(b"paged".to_vec()));
        let mut count = WpQuery::default();
        count.query(ctx, vars)?;
        total = count.found_posts;
    }
    let max_pages = (total + q.per_page - 1) / q.per_page;
    if q.page > max_pages && total > 0 {
        return Ok(Err(RestErrorResponse {
            code: "rest_post_invalid_page_number",
            message: "The page number requested is larger than the number of pages available.",
            status: 400,
        }));
    }
    let mut response = RestResponse::new(list(items));
    response.header("X-WP-Total", total.to_string(), true);
    response.header("X-WP-TotalPages", max_pages.to_string(), true);
    crate::pagination_links(ctx, &mut response, q, route.as_bytes(), q.page, max_pages)?;
    Ok(Ok(response))
}

/// get_parent_font_family_post.
fn parent_family<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
) -> Result<Result<Row, RestErrorResponse>, RestError> {
    let invalid = RestErrorResponse {
        code: "rest_post_invalid_parent",
        message: "Invalid post parent ID.",
        status: 404,
    };
    let id = int(matched.param("font_family_id").unwrap_or_default());
    if id <= 0 {
        return Ok(Err(invalid));
    }
    match crate::posts::get_post(ctx, id)? {
        Some(post) if id_of(&post) != 0 && field(&post, "post_type") == b"wp_font_family" => {
            Ok(Ok(post))
        }
        _ => Ok(Err(invalid)),
    }
}

pub(crate) fn get_families<C: RestContext + 'static>(
    ctx: &mut C,
    q: &crate::params::Query,
) -> Outcome {
    query_items(ctx, q, "wp_font_family", FAMILIES, false)
}

pub(crate) fn get_family<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    q: &crate::params::Query,
) -> Outcome {
    let id = int(matched.param("id").unwrap_or_default());
    let post = match get_post(ctx, id, b"wp_font_family")? {
        Ok(post) => post,
        Err(error) => return Ok(Err(error)),
    };
    let requested = crate::params::requested_fields(&q.raw)?;
    Ok(Ok(prepare_family(ctx, &post, requested.as_deref())?))
}

/// WP_REST_Font_Faces_Controller::get_items: the parent must be a font
/// family, then the posts controller lists every font face (the post type
/// is not hierarchical, so the collection is not limited to the parent).
pub(crate) fn get_faces<C: RestContext + 'static>(
    ctx: &mut C,
    matched: &Matched,
    q: &crate::params::Query,
) -> Outcome {
    if let Err(error) = parent_family(ctx, matched)? {
        return Ok(Err(error));
    }
    let family = int(matched.param("font_family_id").unwrap_or_default());
    query_items(
        ctx,
        q,
        "wp_font_face",
        &format!("{FAMILIES}/{family}/font-faces"),
        true,
    )
}

pub(crate) fn get_face<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    q: &crate::params::Query,
) -> Outcome {
    let id = int(matched.param("id").unwrap_or_default());
    let post = match get_post(ctx, id, b"wp_font_face")? {
        Ok(post) => post,
        Err(error) => return Ok(Err(error)),
    };
    let family = match parent_family(ctx, matched)? {
        Ok(family) => family,
        Err(error) => return Ok(Err(error)),
    };
    let family_id = id_of(&family);
    if family_id != int(&field(&post, "post_parent")) {
        return Ok(Err(RestErrorResponse {
            code: "rest_font_face_parent_id_mismatch",
            message: crate::comments::interned(format!(
                "The font face does not belong to the specified font family with id of \"{family_id}\"."
            )),
            status: 404,
        }));
    }
    let requested = crate::params::requested_fields(&q.raw)?;
    Ok(Ok(prepare_face(ctx, &post, requested.as_deref())?))
}

/// The posts controller's write permission checks, which the self links'
/// targetHints read; the writes themselves (font installs) refuse.
pub(crate) fn create_permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    // $post_type->cap->create_posts.
    if crate::can(ctx, b"edit_theme_options", &[])? {
        return Ok(Ok(()));
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_create",
        message: "Sorry, you are not allowed to create posts as this user.",
        status: crate::auth_required_code(ctx),
    }))
}

/// update_item_permissions_check / delete_item_permissions_check for the
/// item `id` of the controller's post type.
pub(crate) fn write_permission<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    faces: bool,
    delete: bool,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let id = int(matched.param("id").unwrap_or_default());
    let post_type: &[u8] = if faces {
        b"wp_font_face"
    } else {
        b"wp_font_family"
    };
    let post = match get_post(ctx, id, post_type)? {
        Ok(post) => post,
        Err(error) => return Ok(Err(error)),
    };
    let (cap, code, message): (&[u8], _, _) = if delete {
        (
            b"delete_post",
            "rest_cannot_delete",
            "Sorry, you are not allowed to delete this post.",
        )
    } else {
        (
            b"edit_post",
            "rest_cannot_edit",
            "Sorry, you are not allowed to edit this post.",
        )
    };
    if crate::can(ctx, cap, &[Value::Int(id_of(&post))])? {
        return Ok(Ok(()));
    }
    Ok(Err(RestErrorResponse {
        code,
        message,
        status: crate::auth_required_code(ctx),
    }))
}
