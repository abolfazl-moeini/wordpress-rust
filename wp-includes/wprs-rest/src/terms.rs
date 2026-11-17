//! WP_REST_Terms_Controller view-context reads of the category and post_tag
//! taxonomies for a logged-out request with default collection parameters,
//! including get_terms/wp_count_terms and get_term_link on plain permalinks.
use crate::url::{add_query_arg, rest_url};
use crate::{
    Links, Matched, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link,
    assoc, for_collection, list, require_unhooked, string_of, text,
};
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::Row;
use wprs_query::wp_query::post_field;

/// The registration facts of a core taxonomy that its controller reads.
pub(crate) struct Taxonomy {
    pub name: &'static str,
    pub rest_base: &'static str,
    pub hierarchical: bool,
    /// The query_var used by get_term_link on plain permalinks ('' for `cat`).
    pub query_var: &'static str,
    /// object_type with each type's REST collection route.
    pub object_types: &'static [&'static str],
}
pub(crate) const CATEGORY: Taxonomy = Taxonomy {
    name: "category",
    rest_base: "categories",
    hierarchical: true,
    query_var: "category_name",
    object_types: &["/wp/v2/posts"],
};
pub(crate) const POST_TAG: Taxonomy = Taxonomy {
    name: "post_tag",
    rest_base: "tags",
    hierarchical: false,
    query_var: "tag",
    object_types: &["/wp/v2/posts"],
};

fn field(row: &Row, name: &str) -> Vec<u8> {
    post_field(row, name).unwrap_or_default().to_vec()
}
fn int(bytes: &[u8]) -> i64 {
    Value::String(bytes.to_vec()).to_int()
}

fn invalid() -> RestErrorResponse {
    RestErrorResponse {
        code: "rest_term_invalid",
        message: "Term does not exist.",
        status: 404,
    }
}

fn require_term_filters_unhooked<C: RestContext>(
    ctx: &mut C,
    tax: &Taxonomy,
) -> Result<(), RestError> {
    for name in [
        "get_term",
        &format!("get_{}", tax.name),
        "get_terms",
        "get_terms_args",
        "get_terms_defaults",
        "get_terms_orderby",
        "get_terms_fields",
        "terms_clauses",
        "terms_pre_query",
        "pre_get_terms",
        "parse_term_query",
        "get_terms_sql",
        "list_terms_exclusions",
        "wp_count_terms",
    ] {
        require_unhooked(ctx, name)?;
    }
    Ok(())
}

/// get_term((int) $id, $taxonomy) restricted to the taxonomy.
fn get_term<C: RestContext>(
    ctx: &mut C,
    tax: &Taxonomy,
    id: i64,
) -> Result<Option<Row>, RestError> {
    if id <= 0 {
        return Ok(None);
    }
    require_term_filters_unhooked(ctx, tax)?;
    let prefix = ctx.table_prefix();
    let row = ctx
        .query_rows(&format!(
            "SELECT t.*, tt.* FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE t.term_id = {id}"
        ))?
        .into_iter()
        .find(|row| field(row, "taxonomy") == tax.name.as_bytes());
    Ok(row)
}

pub(crate) fn get_item_permission<C: RestContext>(
    ctx: &mut C,
    tax: &Taxonomy,
    matched: &Matched,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let id = int(matched.param("id").unwrap_or_default());
    Ok(match get_term(ctx, tax, id)? {
        Some(_) => Ok(()),
        None => Err(invalid()),
    })
}

/// taxonomy.php::get_term_link on plain permalinks.
fn term_link<C: RestContext>(
    ctx: &mut C,
    tax: &Taxonomy,
    term: &Row,
) -> Result<Vec<u8>, RestError> {
    if wprs_options::get(ctx, "permalink_structure", None)?.to_bool() {
        return Ok(wprs_feeds::permalinks::get_term_link(ctx, term)?);
    }
    require_unhooked(ctx, "pre_term_link")?;
    let id = int(&field(term, "term_id"));
    let path = if tax.name == "category" {
        format!("?cat={id}").into_bytes()
    } else {
        [
            format!("?{}=", tax.query_var).as_bytes(),
            &field(term, "slug"),
        ]
        .concat()
    };
    let link = wprs_feeds::links::home_url(ctx, &path, Value::Null)?;
    let compat = match tax.name {
        "post_tag" => Some("tag_link"),
        "category" => Some("category_link"),
        _ => None,
    };
    let mut link = text(&link);
    if let Some(filter) = compat {
        link = apply_filters(ctx, filter, link, &[Value::Int(id)]);
    }
    let term_value = crate::posts::row_object(term, "WP_Term");
    string_of(
        apply_filters(
            ctx,
            "term_link",
            link,
            &[term_value, text(tax.name.as_bytes())],
        ),
        "term_link",
    )
}

/// WP_REST_Terms_Controller::prepare_item_for_response in view context.
fn prepare_item<C: RestContext>(
    ctx: &mut C,
    tax: &Taxonomy,
    term: &Row,
) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, &format!("rest_prepare_{}", tax.name))?;
    let id = int(&field(term, "term_id"));
    let mut fields = vec![
        ("id", Value::Int(id)),
        ("count", Value::Int(int(&field(term, "count")))),
        ("description", text(&field(term, "description"))),
        ("link", text(&term_link(ctx, tax, term)?)),
        ("name", text(&field(term, "name"))),
        ("slug", text(&field(term, "slug"))),
        ("taxonomy", text(tax.name.as_bytes())),
    ];
    if tax.hierarchical {
        fields.push(("parent", Value::Int(int(&field(term, "parent")))));
    }
    // No term meta is registered for these taxonomies.
    fields.push(("meta", list(Vec::new())));
    let mut response = RestResponse::new(assoc(fields));
    response.links = prepare_links(ctx, tax, term)?;
    Ok(response)
}

fn prepare_links<C: RestContext>(
    ctx: &mut C,
    tax: &Taxonomy,
    term: &Row,
) -> Result<Links, RestError> {
    let id = int(&field(term, "term_id"));
    let base = format!("/wp/v2/{}", tax.rest_base);
    let mut links = Links::new();
    let href = rest_url(ctx, format!("{base}/{id}").as_bytes())?;
    add_link(&mut links, "self", href, Vec::new());
    let href = rest_url(ctx, base.as_bytes())?;
    add_link(&mut links, "collection", href, Vec::new());
    let href = rest_url(ctx, format!("wp/v2/taxonomies/{}", tax.name).as_bytes())?;
    add_link(&mut links, "about", href, Vec::new());
    let parent = int(&field(term, "parent"));
    if parent != 0
        && let Some(parent) = get_term(ctx, tax, parent)?
    {
        let parent_id = int(&field(&parent, "term_id"));
        let href = rest_url(ctx, format!("{base}/{parent_id}").as_bytes())?;
        add_link(
            &mut links,
            "up",
            href,
            vec![("embeddable".into(), Value::Bool(true))],
        );
    }
    for route in tax.object_types {
        let collection = rest_url(ctx, route.as_bytes())?;
        let href = add_query_arg(
            ctx,
            &[(tax.rest_base.as_bytes().to_vec(), Value::Int(id))],
            &collection,
        )?;
        add_link(&mut links, "https://api.w.org/post_type", href, Vec::new());
    }
    Ok(links)
}

/// Fields the terms controller keeps in the embed context.
const EMBED: &[(&str, &[&str])] = &[
    ("id", &[]),
    ("link", &[]),
    ("name", &[]),
    ("slug", &[]),
    ("taxonomy", &[]),
];

/// WP_REST_Terms_Controller::get_items_permissions_check (logged-out).
pub(crate) fn get_items_permission<C: RestContext>(
    ctx: &mut C,
    tax: &Taxonomy,
    q: &crate::params::Query,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let Some(&post_id) = q.post.as_ref().and_then(|p| p.first()) else {
        return Ok(Ok(()));
    };
    if post_id == 0 {
        return Ok(Ok(()));
    }
    let post = if post_id > 0 {
        crate::posts::get_post(ctx, post_id)?
    } else {
        None
    };
    let Some(post) = post else {
        return Ok(Err(RestErrorResponse {
            code: "rest_post_invalid_id",
            message: "Invalid post ID.",
            status: 400,
        }));
    };
    // check_read_terms_permission_for_post: the taxonomy must apply to the
    // post type and the post must be publicly viewable (read_post needs a
    // capability a logged-out user lacks).
    let in_taxonomy = field(&post, "post_type") == b"post";
    let viewable = field(&post, "post_status") == b"publish";
    if !(in_taxonomy && viewable) {
        return Ok(Err(RestErrorResponse {
            code: "rest_forbidden_context",
            message: "Sorry, you are not allowed to view terms for this post.",
            status: crate::UNAUTHORIZED,
        }));
    }
    let _ = tax;
    Ok(Ok(()))
}

pub(crate) fn get_item<C: RestContext>(
    ctx: &mut C,
    tax: &Taxonomy,
    matched: &Matched,
    q: &crate::params::Query,
) -> Outcome {
    let id = int(matched.param("id").unwrap_or_default());
    let Some(term) = get_term(ctx, tax, id)? else {
        return Ok(Err(invalid()));
    };
    let mut response = prepare_item(ctx, tax, &term)?;
    if q.embed {
        response.data = crate::embed_view(response.data, EMBED);
    }
    Ok(Ok(response))
}

/// WP_REST_Terms_Controller::get_items with default parameters
/// (get_terms ordered by name, hide_empty false, ten per page).
pub(crate) fn get_items<C: RestContext>(
    ctx: &mut C,
    tax: &Taxonomy,
    q: &crate::params::Query,
) -> Outcome {
    require_unhooked(ctx, &format!("rest_{}_query", tax.name))?;
    require_term_filters_unhooked(ctx, tax)?;
    let prefix = ctx.table_prefix();
    let per_page = q.per_page;
    let offset = (q.page - 1) * per_page;
    // wp_get_object_terms for a `post` filter (object_ids in WP_Term_Query).
    let object = q
        .post
        .as_ref()
        .and_then(|p| p.first())
        .copied()
        .filter(|id| *id != 0);
    let object_join = if object.is_some() {
        format!(
            " INNER JOIN {prefix}term_relationships AS tr ON tr.term_taxonomy_id = tt.term_taxonomy_id"
        )
    } else {
        String::new()
    };
    let object_where = object.map_or(String::new(), |id| format!(" AND tr.object_id IN ({id})"));
    // WP_Term_Query only applies LIMIT when it need not walk the hierarchy;
    // hierarchical results are sliced after the query.
    let limit = if tax.hierarchical {
        String::new()
    } else if offset != 0 {
        format!(" LIMIT {offset},{per_page}")
    } else {
        format!(" LIMIT {per_page}")
    };
    let ids = ctx.query_column(&format!(
        "SELECT DISTINCT t.term_id FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id{object_join} WHERE tt.taxonomy IN ('{}'){object_where} ORDER BY t.name ASC{limit}",
        tax.name
    ))?;
    let mut ids: Vec<i64> = ids.iter().map(|id| int(id)).collect();
    // Hierarchical queries are not limited, so offset/number apply now.
    if tax.hierarchical {
        ids = ids
            .into_iter()
            .skip(offset as usize)
            .take(per_page as usize)
            .collect();
    }
    let total = ctx
        .query_column(&format!(
            "SELECT COUNT(DISTINCT t.term_id) FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id{object_join} WHERE tt.taxonomy IN ('{}'){object_where}",
            tax.name
        ))?
        .first()
        .map_or(0, |n| int(n));
    let mut items = Vec::new();
    if !ids.is_empty() {
        let joined = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        let rows = ctx.query_rows(&format!(
            "SELECT t.*, tt.* FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE t.term_id IN ({joined})"
        ))?;
        for id in &ids {
            if let Some(term) = rows.iter().find(|r| int(&field(r, "term_id")) == *id) {
                let mut response = prepare_item(ctx, tax, term)?;
                if q.embed {
                    response.data = crate::embed_view(response.data, EMBED);
                }
                items.push(for_collection(ctx, response)?);
            }
        }
    }
    let mut response = RestResponse::new(list(items));
    response.header("X-WP-Total", total.to_string(), true);
    let max_pages = (total + per_page - 1) / per_page;
    response.header("X-WP-TotalPages", max_pages.to_string(), true);
    let page = (offset as f64 / per_page as f64 + 1.0).ceil() as i64;
    let route = format!("/wp/v2/{}", tax.rest_base);
    crate::pagination_links(ctx, &mut response, q, route.as_bytes(), page, max_pages)?;
    Ok(Ok(response))
}
