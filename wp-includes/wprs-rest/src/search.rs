//! WP_REST_Search_Controller::get_items with WP_REST_Post_Search_Handler
//! (rest-api/endpoints/class-wp-rest-search-controller.php,
//! rest-api/search/class-wp-rest-post-search-handler.php).
//!
//! The term and post-format handlers and the `subtype` parameter are not
//! ported and refuse explicitly.
use crate::posts::check_read_permission;
use crate::url::{add_query_arg, rest_url};
use crate::{
    Links, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link, assoc,
    for_collection, list, require_unhooked, text, unsupported,
};
use std::sync::Arc;
use wprs_feeds::content;
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;
use wprs_query::wp_query::{WpQuery, post_field, post_id};

/// WP_REST_Post_Search_Handler's subtypes: public, show_in_rest post types
/// other than attachments, in registration order.
const POST_SUBTYPES: &[&str] = &["post", "page"];

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

/// WP_REST_Post_Search_Handler::protected_title_format around get_the_title.
fn title_format_override<C: RestContext + 'static>(ctx: &mut C, add: bool) {
    for hook in ["protected_title_format", "private_title_format"] {
        if add {
            ctx.hooks().add(
                hook,
                "WP_REST_Post_Search_Handler::protected_title_format",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, _| text(b"%s")),
                },
            );
        } else {
            ctx.hooks().remove(
                hook,
                "WP_REST_Post_Search_Handler::protected_title_format",
                10,
            );
        }
    }
}

/// WP_REST_Search_Controller::prepare_item_for_response with the post handler.
fn prepare_item<C: RestContext + 'static>(
    ctx: &mut C,
    post: &Row,
) -> Result<RestResponse, RestError> {
    let id = post_id(post);
    let post_type = post_field(post, "post_type").unwrap_or_default().to_vec();
    if !POST_SUBTYPES.iter().any(|t| t.as_bytes() == post_type) {
        return unsupported("search results outside the core post types");
    }
    // Both core subtypes support titles.
    title_format_override(ctx, true);
    let title = content::get_the_title(ctx, post);
    title_format_override(ctx, false);
    let title = title?;
    let url = content::get_permalink(ctx, post)?;
    let data = assoc(vec![
        ("id", Value::Int(id)),
        ("title", text(&title)),
        ("url", text(&url)),
        ("type", text(b"post")),
        ("subtype", text(&post_type)),
    ]);
    let mut response = RestResponse::new(data);
    // prepare_item_links, then the controller's collection link.
    require_unhooked(ctx, "rest_route_for_post")?;
    let rest_base = if post_type == b"page" {
        "pages"
    } else {
        "posts"
    };
    let mut links = Links::new();
    let self_url = rest_url(ctx, format!("/wp/v2/{rest_base}/{id}").as_bytes())?;
    add_link(
        &mut links,
        "self",
        self_url,
        vec![("embeddable".into(), Value::Bool(true))],
    );
    let about = rest_url(
        ctx,
        format!("wp/v2/types/{}", String::from_utf8_lossy(&post_type)).as_bytes(),
    )?;
    add_link(&mut links, "about", about, Vec::new());
    let collection = rest_url(ctx, b"wp/v2/search")?;
    add_link(&mut links, "collection", collection, Vec::new());
    response.links = links;
    Ok(response)
}

/// WP_REST_Search_Controller::get_items.
pub(crate) fn get_items<C: RestContext + 'static>(
    ctx: &mut C,
    q: &crate::params::Query,
) -> Outcome {
    match q.string("type").unwrap_or(b"post") {
        b"post" => {}
        _ => return unsupported("term and post-format REST search handlers"),
    }
    // WP_REST_Post_Search_Handler::search_items with subtype `any`.
    let mut args: Vec<(&str, Value)> = vec![
        (
            "post_type",
            list(POST_SUBTYPES.iter().map(|t| text(t.as_bytes())).collect()),
        ),
        ("post_status", text(b"publish")),
        ("paged", Value::Int(q.page)),
        ("posts_per_page", Value::Int(q.per_page)),
        ("ignore_sticky_posts", Value::Bool(true)),
    ];
    if let Some(search) = q.string("search") {
        // The collection `search` argument's sanitize_text_field.
        let search = wprs_formatting::text::sanitize_text_field(ctx, text(search))
            .map_err(|e| RestError::Unsupported(e.to_string()))?;
        if search.to_bool() {
            args.push(("s", search));
        }
    }
    for (name, var) in [("exclude", "post__not_in"), ("include", "post__in")] {
        if let Some(ids) = q.ints(name)
            && !ids.is_empty()
        {
            args.push((var, list(ids.iter().map(|id| Value::Int(*id)).collect())));
        }
    }
    require_unhooked(ctx, "rest_post_search_query")?;
    let mut vars = PhpArray::new();
    for (name, value) in args {
        vars.insert(key(name), value);
    }
    let mut query = WpQuery::default();
    query.query(ctx, vars)?;
    let mut items = Vec::new();
    for post in query.posts.clone() {
        // Published core posts are always readable; anything else would need
        // the posts controller's visibility rules, which search does not apply.
        if !check_read_permission(ctx, &post)? {
            return unsupported("unreadable REST search results");
        }
        let response = prepare_item(ctx, &post)?;
        items.push(for_collection(ctx, response)?);
    }
    let total = query.found_posts;
    let page = q.page;
    let max_pages = (total + q.per_page - 1) / q.per_page;
    if page > max_pages && total > 0 {
        return Ok(Err(RestErrorResponse {
            code: "rest_search_invalid_page_number",
            message: "The page number requested is larger than the number of pages available.",
            status: 400,
        }));
    }
    let mut response = RestResponse::new(list(items));
    response.header("X-WP-Total", total.to_string(), true);
    response.header("X-WP-TotalPages", max_pages.to_string(), true);
    // $base = add_query_arg( urlencode_deep( $request_params ), rest_url( 'wp/v2/search' ) ).
    let collection = rest_url(ctx, b"wp/v2/search")?;
    let encoded: Vec<(Vec<u8>, Value)> = crate::url::urlencode_flat(&q.raw)?
        .iter()
        .map(|(k, v)| {
            let name = match k {
                Key::Int(n) => n.to_string().into_bytes(),
                Key::String(s) => s.clone(),
            };
            (name, v.clone())
        })
        .collect();
    let base = add_query_arg(ctx, &encoded, &collection)?;
    if page > 1 {
        let prev = add_query_arg(ctx, &[(b"page".to_vec(), Value::Int(page - 1))], &base)?;
        response.link_header("prev", &prev, &[]);
    }
    if page < max_pages {
        let next = add_query_arg(ctx, &[(b"page".to_vec(), Value::Int(page + 1))], &base)?;
        response.link_header("next", &next, &[]);
    }
    Ok(Ok(response))
}
