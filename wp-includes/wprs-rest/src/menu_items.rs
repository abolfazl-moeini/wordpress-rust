//! WP_REST_Menu_Items_Controller::prepare_item_for_response and
//! prepare_links (rest-api/endpoints/class-wp-rest-menu-items-controller.php)
//! over wp_setup_nav_menu_item() (shared with the front-end menu walker).
use crate::posts::{self, PostType};
use crate::url::rest_url;
use crate::{
    Links, RestContext, RestError, RestResponse, add_link, assoc, list, require_unhooked,
    string_of, text,
};
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::Row;

fn int(bytes: &[u8]) -> i64 {
    Value::String(bytes.to_vec()).to_int()
}

/// rest_get_route_for_term: the REST route of a term in a public taxonomy
/// (`/wp/v2/<rest_base>/<id>`), with the term's taxonomy; None for a
/// missing term or a taxonomy outside REST.
fn term_route<C: RestContext>(
    ctx: &mut C,
    term_id: i64,
) -> Result<Option<(String, Vec<u8>)>, RestError> {
    let prefix = ctx.table_prefix();
    let rows = ctx.query_column(&format!(
        "SELECT taxonomy FROM {prefix}term_taxonomy WHERE term_id = {term_id} ORDER BY term_taxonomy_id ASC LIMIT 1"
    ))?;
    let Some(taxonomy) = rows.into_iter().next() else {
        return Ok(None);
    };
    let base = match taxonomy.as_slice() {
        b"category" => "categories",
        b"post_tag" => "tags",
        b"nav_menu" => "menus",
        b"wp_pattern_category" => "wp_pattern_category",
        _ => return Ok(None),
    };
    require_unhooked(ctx, "rest_route_for_term")?;
    Ok(Some((format!("/wp/v2/{base}/{term_id}"), taxonomy)))
}

/// prepare_links: the posts controller's links plus the linked object.
fn prepare_links<C: RestContext>(
    ctx: &mut C,
    ty: &PostType,
    post: &Row,
    kind: &[u8],
    object_id: i64,
) -> Result<Links, RestError> {
    let mut links = posts::prepare_links(ctx, ty, post, 0)?;
    if object_id == 0 {
        return Ok(links);
    }
    let linked = match kind {
        b"post_type" => {
            let route = crate::discovery::route_for_post(ctx, object_id)?;
            let object = posts::get_post(ctx, object_id)?;
            let object_type = object.map(|p| wprs_feeds::content::field(&p, "post_type"));
            match object_type {
                Some(object_type) if !route.is_empty() && !object_type.is_empty() => {
                    Some((route, object_type))
                }
                _ => None,
            }
        }
        b"taxonomy" => term_route(ctx, object_id)?
            .map(|(route, taxonomy)| (route.into_bytes(), taxonomy))
            .filter(|(_, taxonomy)| !taxonomy.is_empty()),
        _ => None,
    };
    if let Some((route, object_type)) = linked {
        let href = rest_url(ctx, &route)?;
        add_link(
            &mut links,
            "https://api.w.org/menu-item-object",
            href,
            vec![
                (
                    String::from_utf8_lossy(kind).into_owned(),
                    text(&object_type),
                ),
                ("embeddable".into(), Value::Bool(true)),
            ],
        );
    }
    Ok(links)
}

/// The response for one menu item. `menus` is its nav_menu term IDs in
/// get_the_terms order; `edit` and `embed` select the context.
pub(crate) fn prepare<C: RestContext + 'static>(
    ctx: &mut C,
    ty: &PostType,
    post: &Row,
    menus: &[i64],
    edit: bool,
    embed: bool,
) -> Result<RestResponse, RestError> {
    for name in [
        "rest_prepare_nav_menu_item",
        "pre_wp_setup_nav_menu_item",
        "wp_setup_nav_menu_item",
    ] {
        require_unhooked(ctx, name)?;
    }
    let item = wprs_theme::classic::nav_menu::setup(ctx, post.clone())?;
    let id = item.id;
    // apply_filters( 'the_title', $menu_item->title, $menu_item->ID ).
    let rendered = string_of(
        apply_filters(ctx, "the_title", text(&item.title), &[Value::Int(id)]),
        "the_title",
    )?;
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
            text(&wprs_feeds::content::field(post, "post_status")),
        ),
        ("url", text(&item.url)),
        ("attr_title", text(&item.attr_title)),
        ("description", text(&item.description)),
        ("type", text(&item.kind)),
        ("type_label", text(&item.type_label)),
        ("object", text(&item.object)),
        ("object_id", Value::Int(item.object_id.abs())),
        ("parent", Value::Int(item.menu_item_parent)),
        (
            "menu_order",
            Value::Int(int(&wprs_feeds::content::field(post, "menu_order"))),
        ),
        ("target", text(&item.target)),
        (
            "classes",
            list(item.classes.iter().map(|c| text(c)).collect()),
        ),
        ("xfn", list(xfn)),
        ("invalid", Value::Bool(item.invalid)),
    ];
    if !embed {
        // No meta is registered for nav_menu_item posts.
        fields.push(("meta", list(Vec::new())));
        // get_the_terms() is false without terms: the key is absent.
        if let Some(menu) = menus.first() {
            fields.push(("menus", Value::Int(*menu)));
        }
    }
    let mut response = RestResponse::new(assoc(fields));
    response.links = prepare_links(ctx, ty, post, &item.kind, item.object_id)?;
    if edit {
        let self_href = response.links["self"][0].0.clone();
        for rel in posts::available_actions(ctx, ty)? {
            add_link(&mut response.links, &rel, self_href.clone(), Vec::new());
        }
    }
    Ok(response)
}
