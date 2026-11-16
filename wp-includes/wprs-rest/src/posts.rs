//! WP_REST_Posts_Controller view-context reads of the `post` type for a
//! logged-out request: get_items with default collection parameters and
//! get_item, including prepare_item_for_response and prepare_links.
use crate::url::{add_query_arg, rest_url};
use crate::{
    Links, Matched, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link,
    assoc, for_collection, list, require_unhooked, string_of, text, unsupported,
};
use std::sync::Arc;
use wprs_feeds::content;
use wprs_hooks::{Callback, apply_filters};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;
use wprs_query::wp_query::{WpQuery, post_field, post_id};

fn field(row: &Row, name: &str) -> Vec<u8> {
    post_field(row, name).unwrap_or_default().to_vec()
}
fn int(bytes: &[u8]) -> i64 {
    Value::String(bytes.to_vec()).to_int()
}

/// A term attached to a post, in wp_get_object_terms name order.
struct Term {
    id: i64,
    slug: Vec<u8>,
    taxonomy: Vec<u8>,
    object: i64,
}

/// update_object_term_cache / get_the_terms for the category, post_tag and
/// post_format taxonomies of the given posts.
fn object_terms<C: RestContext>(ctx: &mut C, ids: &[i64]) -> Result<Vec<Term>, RestError> {
    for name in [
        "get_object_terms",
        "wp_get_object_terms",
        "get_the_terms",
        "wp_get_object_terms_args",
    ] {
        require_unhooked(ctx, name)?;
    }
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let prefix = ctx.table_prefix();
    let joined = ids
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let rows = ctx.query_rows(&format!(
        "SELECT DISTINCT t.term_id, tr.object_id, t.slug, tt.taxonomy FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id INNER JOIN {prefix}term_relationships AS tr ON tr.term_taxonomy_id = tt.term_taxonomy_id WHERE tt.taxonomy IN ('category', 'post_tag', 'post_format') AND tr.object_id IN ({joined}) ORDER BY t.name ASC"
    ))?;
    Ok(rows
        .iter()
        .map(|row| Term {
            id: int(&field(row, "term_id")),
            slug: field(row, "slug"),
            taxonomy: field(row, "taxonomy"),
            object: int(&field(row, "object_id")),
        })
        .collect())
}

/// Request-local data for one post: its meta and terms.
struct PostData {
    meta: Vec<(Vec<u8>, Vec<u8>)>,
    terms: Vec<Term>,
}
impl PostData {
    fn meta(&self, key: &[u8]) -> Option<&[u8]> {
        self.meta
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_slice())
    }
    fn terms(&self, taxonomy: &[u8]) -> impl Iterator<Item = &Term> {
        self.terms.iter().filter(move |t| t.taxonomy == taxonomy)
    }
}

fn post_data<C: RestContext>(
    ctx: &mut C,
    id: i64,
    terms: Vec<Term>,
) -> Result<PostData, RestError> {
    require_unhooked(ctx, "get_post_metadata")?;
    let prefix = ctx.table_prefix();
    let rows = ctx.query_rows(&format!(
        "SELECT meta_key, meta_value FROM {prefix}postmeta WHERE post_id = {id} ORDER BY meta_id ASC"
    ))?;
    Ok(PostData {
        meta: rows
            .iter()
            .map(|r| (field(r, "meta_key"), field(r, "meta_value")))
            .collect(),
        terms,
    })
}

fn get_post<C: RestContext>(ctx: &mut C, id: i64) -> Result<Option<Row>, RestError> {
    let prefix = ctx.table_prefix();
    Ok(ctx
        .query_rows(&format!(
            "SELECT * FROM {prefix}posts WHERE ID = {id} LIMIT 1"
        ))?
        .into_iter()
        .next())
}

/// WP_REST_Posts_Controller::check_read_permission for a logged-out user.
fn check_read_permission<C: RestContext>(ctx: &mut C, post: &Row) -> Result<bool, RestError> {
    match field(post, "post_status").as_slice() {
        b"publish" => Ok(true),
        b"inherit" => {
            let parent = int(&field(post, "post_parent"));
            if parent > 0
                && let Some(parent) = get_post(ctx, parent)?
            {
                return check_read_permission(ctx, &parent);
            }
            Ok(true)
        }
        // future, draft, pending, private and trash are not public statuses
        // and read_post requires a capability a logged-out user lacks.
        b"future" | b"draft" | b"pending" | b"private" | b"trash" | b"auto-draft" => Ok(false),
        _ => unsupported("custom post statuses"),
    }
}

fn invalid_id() -> RestErrorResponse {
    RestErrorResponse {
        code: "rest_post_invalid_id",
        message: "Invalid post ID.",
        status: 404,
    }
}

/// WP_REST_Posts_Controller::get_post.
fn controller_post<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
) -> Result<Option<Row>, RestError> {
    let id = int(matched.param("id").unwrap_or_default());
    if id <= 0 {
        return Ok(None);
    }
    Ok(get_post(ctx, id)?.filter(|p| field(p, "post_type") == b"post"))
}

pub(crate) fn get_item_permission<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    let Some(post) = controller_post(ctx, matched)? else {
        return Ok(Err(invalid_id()));
    };
    if check_read_permission(ctx, &post)? {
        Ok(Ok(()))
    } else {
        Ok(Err(crate::forbidden()))
    }
}

/// is_sticky.
fn is_sticky<C: RestContext>(ctx: &mut C, id: i64) -> Result<bool, RestError> {
    let sticky = match wprs_options::get(ctx, "sticky_posts", None)? {
        Value::Array(ids) => ids.iter().any(|(_, v)| v.to_int() == id),
        _ => false,
    };
    Ok(apply_filters(ctx, "is_sticky", Value::Bool(sticky), &[Value::Int(id)]).to_bool())
}

/// get_post_thumbnail_id.
fn thumbnail_id<C: RestContext>(
    ctx: &mut C,
    post: &Row,
    data: &PostData,
) -> Result<i64, RestError> {
    let id = data.meta(b"_thumbnail_id").map_or(0, int);
    Ok(apply_filters(
        ctx,
        "post_thumbnail_id",
        Value::Int(id),
        &[content::post_value(post)],
    )
    .to_int())
}

/// get_post_format (false when the post has no post_format term).
fn post_format(data: &PostData) -> Option<Vec<u8>> {
    data.terms(b"post_format").next().map(|t| {
        let slug = &t.slug;
        crate::url::replace_all(slug, b"post-format-", b"")
    })
}

/// formatting.php::sanitize_html_class.
fn sanitize_html_class<C: RestContext>(
    ctx: &mut C,
    class: &[u8],
    fallback: &[u8],
) -> Result<Vec<u8>, RestError> {
    let stripped = wprs_php::pcre::preg_replace(b"|%[a-fA-F0-9][a-fA-F0-9]|", b"", class, None)?.0;
    let sanitized: Vec<u8> = stripped
        .into_iter()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        .collect();
    if sanitized.is_empty() && !fallback.is_empty() && fallback != b"0" {
        return sanitize_html_class(ctx, fallback, b"");
    }
    string_of(
        apply_filters(
            ctx,
            "sanitize_html_class",
            text(&sanitized),
            &[text(class), text(fallback)],
        ),
        "sanitize_html_class",
    )
}

/// post-template.php::get_post_class(array(), $post_id) outside the admin,
/// with is_home() false (the main query has not run on REST requests).
fn post_class<C: RestContext>(
    ctx: &mut C,
    post: &Row,
    data: &PostData,
) -> Result<Value, RestError> {
    let id = post_id(post);
    let post_type = field(post, "post_type");
    let mut classes: Vec<Vec<u8>> = vec![
        format!("post-{id}").into_bytes(),
        post_type.clone(),
        [b"type-".as_slice(), &post_type].concat(),
        [b"status-".as_slice(), &field(post, "post_status")].concat(),
    ];
    match post_format(data) {
        Some(format) if !format.is_empty() && format != b"0" => {
            let class = sanitize_html_class(ctx, &format, b"")?;
            classes.push([b"format-".as_slice(), &class].concat());
        }
        _ => classes.push(b"format-standard".to_vec()),
    }
    let password_required = content::post_password_required(ctx, post);
    if password_required {
        classes.push(b"post-password-required".to_vec());
    } else if !field(post, "post_password").is_empty() {
        classes.push(b"post-password-protected".to_vec());
    }
    if thumbnail_id(ctx, post, data)? != 0 {
        return unsupported("post classes for posts with thumbnails");
    }
    // is_sticky only adds a class on the home page or in the admin.
    let _ = is_sticky(ctx, id)?;
    classes.push(b"hentry".to_vec());
    require_unhooked(ctx, "post_class_taxonomies")?;
    for taxonomy in [b"category".as_slice(), b"post_tag", b"post_format"] {
        let terms: Vec<(i64, Vec<u8>)> = data
            .terms(taxonomy)
            .map(|t| (t.id, t.slug.clone()))
            .collect();
        for (term_id, slug) in terms {
            if slug.is_empty() || slug == b"0" {
                continue;
            }
            let mut term_class = sanitize_html_class(ctx, &slug, term_id.to_string().as_bytes())?;
            let dashless = term_class.iter().any(|c| *c != b'-');
            if Value::String(term_class.clone()).numeric_value().is_some() || !dashless {
                term_class = term_id.to_string().into_bytes();
            }
            if taxonomy == b"post_tag" {
                classes.push([b"tag-".as_slice(), &term_class].concat());
            } else {
                let class = [taxonomy, b"-", &term_class].concat();
                let fallback = [taxonomy, b"-", term_id.to_string().as_bytes()].concat();
                classes.push(sanitize_html_class(ctx, &class, &fallback)?);
            }
        }
    }
    let mut escaped = Vec::new();
    for class in classes {
        escaped.push(text(&content::esc_attr(ctx, &class)?));
    }
    let filtered = apply_filters(
        ctx,
        "post_class",
        list(escaped),
        &[list(Vec::new()), Value::Int(id)],
    );
    let Value::Array(filtered) = filtered else {
        return unsupported("non-array post_class filter result");
    };
    // array_unique keeps first occurrences and their keys.
    let mut seen: Vec<Vec<u8>> = Vec::new();
    let mut out = PhpArray::new();
    for (key, value) in filtered.iter() {
        let Value::String(s) = value else {
            return unsupported("non-string post classes");
        };
        if !seen.contains(s) {
            seen.push(s.clone());
            out.insert(key.clone(), value.clone());
        }
    }
    Ok(Value::Array(out))
}

/// mysql_to_rfc3339 for a well-formed MySQL datetime.
fn rfc3339(date: &[u8]) -> Result<Value, RestError> {
    let valid = date.len() == 19
        && date.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b' ',
            13 | 16 => *c == b':',
            _ => c.is_ascii_digit(),
        });
    if !valid || date.starts_with(b"0000") {
        return unsupported("mysql_to_rfc3339 of zero or malformed dates");
    }
    let mut out = date.to_vec();
    out[10] = b'T';
    Ok(text(&out))
}

/// WP_REST_Posts_Controller::prepare_date_response for a GMT column.
fn gmt_date(gmt: &[u8]) -> Result<Value, RestError> {
    if gmt == b"0000-00-00 00:00:00" {
        return unsupported("GMT dates derived from local dates");
    }
    rfc3339(gmt)
}

fn the_title_format_override<C: RestContext + 'static>(ctx: &mut C, add: bool) {
    for hook in ["protected_title_format", "private_title_format"] {
        if add {
            ctx.hooks().add(
                hook,
                "WP_REST_Posts_Controller::protected_title_format",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, _| text(b"%s")),
                },
            );
        } else {
            ctx.hooks()
                .remove(hook, "WP_REST_Posts_Controller::protected_title_format", 10);
        }
    }
}

/// WP_REST_Posts_Controller::prepare_item_for_response in view context.
fn prepare_item<C: RestContext + 'static>(
    ctx: &mut C,
    post: &Row,
    data: &PostData,
) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_prepare_post")?;
    require_unhooked(ctx, "rest_block_hooks_post_types")?;
    // setup_postdata: the loop's global $post.
    ctx.feed_state().post = Some(post.clone());
    let id = post_id(post);
    let guid = apply_filters(
        ctx,
        "get_the_guid",
        text(&field(post, "guid")),
        &[Value::Int(id)],
    );
    let link = content::get_permalink(ctx, post)?;
    the_title_format_override(ctx, true);
    let title = content::get_the_title(ctx, post);
    the_title_format_override(ctx, false);
    let title = title?;
    let protected = !field(post, "post_password").is_empty();
    let rendered_content = if content::post_password_required(ctx, post) {
        Vec::new()
    } else {
        content::the_content(ctx, &field(post, "post_content"))?
    };
    let excerpt = content::filter_raw_excerpt(ctx, post)?;
    let excerpt = content::the_excerpt(ctx, &excerpt)?;
    let excerpt = if content::post_password_required(ctx, post) {
        Vec::new()
    } else {
        excerpt
    };
    let featured = thumbnail_id(ctx, post, data)?;
    let sticky = is_sticky(ctx, id)?;
    let template = match data.meta(b"_wp_page_template") {
        Some(t) if !t.is_empty() && t != b"0" && t != b"default" => t.to_vec(),
        _ => Vec::new(),
    };
    let format = post_format(data)
        .filter(|f| !f.is_empty() && f != b"0")
        .unwrap_or_else(|| b"standard".to_vec());
    require_unhooked(ctx, "default_post_metadata")?;
    let footnotes = data.meta(b"footnotes").unwrap_or_default().to_vec();
    let term_ids = |taxonomy: &[u8]| list(data.terms(taxonomy).map(|t| Value::Int(t.id)).collect());
    let categories = term_ids(b"category");
    let tags = term_ids(b"post_tag");
    let class_list = post_class(ctx, post, data)?;
    let fields = assoc(vec![
        ("id", Value::Int(id)),
        ("date", rfc3339(&field(post, "post_date"))?),
        ("date_gmt", gmt_date(&field(post, "post_date_gmt"))?),
        ("guid", assoc(vec![("rendered", guid)])),
        ("modified", rfc3339(&field(post, "post_modified"))?),
        ("modified_gmt", gmt_date(&field(post, "post_modified_gmt"))?),
        ("slug", text(&field(post, "post_name"))),
        ("status", text(&field(post, "post_status"))),
        ("type", text(&field(post, "post_type"))),
        ("link", text(&link)),
        ("title", assoc(vec![("rendered", text(&title))])),
        (
            "content",
            assoc(vec![
                ("rendered", text(&rendered_content)),
                ("protected", Value::Bool(protected)),
            ]),
        ),
        (
            "excerpt",
            assoc(vec![
                ("rendered", text(&excerpt)),
                ("protected", Value::Bool(protected)),
            ]),
        ),
        ("author", Value::Int(int(&field(post, "post_author")))),
        ("featured_media", Value::Int(featured)),
        ("comment_status", text(&field(post, "comment_status"))),
        ("ping_status", text(&field(post, "ping_status"))),
        ("sticky", Value::Bool(sticky)),
        ("template", text(&template)),
        ("format", text(&format)),
        ("meta", assoc(vec![("footnotes", text(&footnotes))])),
        ("categories", categories),
        ("tags", tags),
        ("class_list", class_list),
    ]);
    let mut response = RestResponse::new(fields);
    response.links = prepare_links(ctx, post, featured)?;
    Ok(response)
}

/// wp_get_latest_revision_id_and_total_count.
fn latest_revision<C: RestContext>(ctx: &mut C, id: i64) -> Result<(i64, i64), RestError> {
    let prefix = ctx.table_prefix();
    let latest = ctx.query_column(&format!(
        "SELECT SQL_CALC_FOUND_ROWS {prefix}posts.ID FROM {prefix}posts WHERE 1=1 AND {prefix}posts.post_parent = {id} AND {prefix}posts.post_type = 'revision' AND (({prefix}posts.post_status = 'inherit')) ORDER BY {prefix}posts.post_date DESC, {prefix}posts.ID DESC LIMIT 0, 1"
    ))?;
    let count = ctx
        .query_column("SELECT FOUND_ROWS()")?
        .first()
        .map_or(0, |n| int(n));
    Ok((latest.first().map_or(0, |n| int(n)), count))
}

/// WP_REST_Posts_Controller::prepare_links for the post type.
fn prepare_links<C: RestContext>(
    ctx: &mut C,
    post: &Row,
    featured: i64,
) -> Result<Links, RestError> {
    let id = post_id(post);
    let mut links = Links::new();
    let self_url = rest_url(ctx, format!("/wp/v2/posts/{id}").as_bytes())?;
    add_link(&mut links, "self", self_url, Vec::new());
    let collection = rest_url(ctx, b"/wp/v2/posts")?;
    add_link(&mut links, "collection", collection, Vec::new());
    let about = rest_url(ctx, b"wp/v2/types/post")?;
    add_link(&mut links, "about", about, Vec::new());
    let author = int(&field(post, "post_author"));
    if author != 0 {
        let href = rest_url(ctx, format!("wp/v2/users/{author}").as_bytes())?;
        add_link(
            &mut links,
            "author",
            href,
            vec![("embeddable".into(), Value::Bool(true))],
        );
    }
    let comments = rest_url(ctx, b"wp/v2/comments")?;
    let replies = add_query_arg(ctx, &[(b"post".to_vec(), Value::Int(id))], &comments)?;
    add_link(
        &mut links,
        "replies",
        replies,
        vec![("embeddable".into(), Value::Bool(true))],
    );
    let (latest, count) = latest_revision(ctx, id)?;
    let history = rest_url(ctx, format!("/wp/v2/posts/{id}/revisions").as_bytes())?;
    add_link(
        &mut links,
        "version-history",
        history,
        vec![("count".into(), Value::Int(count))],
    );
    if count > 0 {
        let href = rest_url(
            ctx,
            format!("/wp/v2/posts/{id}/revisions/{latest}").as_bytes(),
        )?;
        add_link(
            &mut links,
            "predecessor-version",
            href,
            vec![("id".into(), Value::Int(latest))],
        );
    }
    if featured != 0 {
        return unsupported("featured media links");
    }
    let media = rest_url(ctx, b"/wp/v2/media")?;
    let attachments = add_query_arg(ctx, &[(b"parent".to_vec(), Value::Int(id))], &media)?;
    add_link(
        &mut links,
        "https://api.w.org/attachment",
        attachments,
        Vec::new(),
    );
    for (taxonomy, route) in [
        ("category", "/wp/v2/categories"),
        ("post_tag", "/wp/v2/tags"),
    ] {
        let base = rest_url(ctx, route.as_bytes())?;
        let href = add_query_arg(ctx, &[(b"post".to_vec(), Value::Int(id))], &base)?;
        add_link(
            &mut links,
            "https://api.w.org/term",
            href,
            vec![
                ("taxonomy".into(), text(taxonomy.as_bytes())),
                ("embeddable".into(), Value::Bool(true)),
            ],
        );
    }
    // get_available_actions only reports actions in the edit context.
    Ok(links)
}

/// WP_REST_Posts_Controller::get_item.
pub(crate) fn get_item<C: RestContext + 'static>(ctx: &mut C, matched: &Matched) -> Outcome {
    let Some(post) = controller_post(ctx, matched)? else {
        return Ok(Err(invalid_id()));
    };
    let id = post_id(&post);
    let terms = object_terms(ctx, &[id])?;
    let data = post_data(ctx, id, terms)?;
    let mut response = prepare_item(ctx, &post, &data)?;
    let link = content::get_permalink(ctx, &post)?;
    response.link_header("alternate", &link, &[("type", "text/html")]);
    Ok(Ok(response))
}

/// WP_REST_Posts_Controller::get_items with default parameters.
pub(crate) fn get_items<C: RestContext + 'static>(ctx: &mut C) -> Outcome {
    require_unhooked(ctx, "rest_post_query")?;
    let empty = || Value::Array(PhpArray::new());
    let mut vars = PhpArray::new();
    for (name, value) in [
        ("author__in", empty()),
        ("author__not_in", empty()),
        ("post__not_in", empty()),
        ("post__in", empty()),
        ("ignore_sticky_posts", Value::Bool(true)),
        ("order", text(b"desc")),
        ("orderby", text(b"date")),
        ("paged", Value::Int(1)),
        ("search_columns", empty()),
        ("post_status", crate::list(vec![text(b"publish")])),
        ("date_query", empty()),
        ("posts_per_page", Value::Int(10)),
        ("post_type", text(b"post")),
    ] {
        vars.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    }
    let mut query = WpQuery::default();
    query.query(ctx, vars)?;
    let ids: Vec<i64> = query.posts.iter().map(post_id).collect();
    let all_terms = object_terms(ctx, &ids)?;
    let mut items = Vec::new();
    for post in query.posts.clone() {
        if !check_read_permission(ctx, &post)? {
            continue;
        }
        let id = post_id(&post);
        let terms = all_terms
            .iter()
            .filter(|t| t.object == id)
            .map(|t| Term {
                id: t.id,
                slug: t.slug.clone(),
                taxonomy: t.taxonomy.clone(),
                object: t.object,
            })
            .collect();
        let data = post_data(ctx, id, terms)?;
        let response = prepare_item(ctx, &post, &data)?;
        items.push(for_collection(ctx, response)?);
    }
    let total = query.found_posts;
    let max_pages = (total + 9) / 10;
    let mut response = RestResponse::new(list(items));
    response.header("X-WP-Total", total.to_string(), true);
    response.header("X-WP-TotalPages", max_pages.to_string(), true);
    if max_pages > 1 {
        let collection = rest_url(ctx, b"/wp/v2/posts")?;
        let base = add_query_arg(
            ctx,
            &[(
                b"rest_route".to_vec(),
                text(&crate::url::urlencode(b"/wp/v2/posts")),
            )],
            &collection,
        )?;
        let next = add_query_arg(ctx, &[(b"page".to_vec(), Value::Int(2))], &base)?;
        response.link_header("next", &next, &[]);
    }
    Ok(Ok(response))
}
