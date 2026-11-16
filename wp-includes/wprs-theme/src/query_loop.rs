//! blocks/query.php, post-template.php, query-no-results.php and the
//! query-pagination blocks for queries that inherit the main query.
use crate::blocks::{attribute, wrap, wrapper};
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::{Row, wp_query::post_id};

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

/// `$block->context[$name]`.
fn context<C: ThemeContext>(ctx: &mut C, name: &str) -> Option<Value> {
    ctx.render_state().context.get(&key(name)).cloned()
}

/// `$block->context['query']['inherit']` as PHP truthiness.
fn inherits<C: ThemeContext>(ctx: &mut C) -> bool {
    match context(ctx, "query") {
        Some(Value::Array(query)) => query.get(&key("inherit")).is_some_and(Value::to_bool),
        _ => false,
    }
}

fn require_unhooked<C: ThemeContext>(ctx: &mut C, hook: &str) -> Result<(), ThemeError> {
    if ctx.hooks().has(hook, None, None).to_bool() {
        return unsupported(&format!("{hook} callbacks"));
    }
    Ok(())
}

fn main_query<C: ThemeContext>(ctx: &mut C) -> Result<wprs_query::wp_query::WpQuery, ThemeError> {
    match ctx.theme_state().main.clone() {
        Some(main) => Ok(main),
        None => unsupported("query blocks without a main query"),
    }
}

/// render_block_core_query.
pub fn query<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    inner: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    let interactive = matches!(
        attribute(block, &["enhancedPagination"]),
        Some(Value::Bool(true))
    ) && attribute(block, &["queryId"])
        .is_some_and(|v| !matches!(v, Value::Null));
    if interactive {
        return unsupported("enhanced query pagination");
    }
    // A non-interactive query drops wp-block-query from the block type's
    // style handles unless the style is already enqueued.
    let handle = "wp-block-query".to_string();
    let state = ctx.render_state();
    if !state.enqueued_styles.contains(&handle)
        && !state
            .removed_styles
            .iter()
            .any(|(n, h)| *n == "core/query" && *h == handle)
    {
        state.removed_styles.push(("core/query", handle));
    }
    Ok(inner.to_vec())
}

fn list(values: Vec<Value>) -> PhpArray {
    let mut out = PhpArray::new();
    for (i, v) in values.into_iter().enumerate() {
        out.insert(Key::Int(i as i64), v);
    }
    out
}

/// PHP string conversion for the scalar attribute values used here.
fn strval(value: &Value) -> Vec<u8> {
    match value {
        Value::String(s) => s.clone(),
        Value::Int(i) => i.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        Value::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => {
            (*f as i64).to_string().into_bytes()
        }
        _ => Vec::new(),
    }
}

fn has_link_color(block: &Block) -> bool {
    attribute(block, &["style", "elements", "link", "color", "text"]).is_some()
}

/// get_the_terms rows (name ASC) for a post and taxonomy.
fn terms<C: ThemeContext>(ctx: &mut C, id: i64, taxonomy: &str) -> Result<Vec<Row>, ThemeError> {
    let p = ctx.table_prefix();
    Ok(ctx.query_rows(&format!("SELECT t.term_id, t.slug FROM {p}terms t INNER JOIN {p}term_taxonomy tt ON t.term_id = tt.term_id INNER JOIN {p}term_relationships tr ON tt.term_taxonomy_id = tr.term_taxonomy_id WHERE tr.object_id = {id} AND tt.taxonomy = '{taxonomy}' ORDER BY t.name ASC"))?)
}

fn field(row: &Row, name: &str) -> Vec<u8> {
    content::field(row, name)
}

/// formatting.php::sanitize_html_class.
fn sanitize_html_class<C: ThemeContext>(
    ctx: &mut C,
    class: &[u8],
    fallback: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    let stripped = wprs_php::pcre::preg_replace(b"|%[a-fA-F0-9][a-fA-F0-9]|", b"", class, None)
        .map_err(|e| ThemeError::Unsupported(format!("{e:?}")))?
        .0;
    let sanitized: Vec<u8> = stripped
        .into_iter()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        .collect();
    if sanitized.is_empty() && !fallback.is_empty() && fallback != b"0" {
        return sanitize_html_class(ctx, fallback, b"");
    }
    match apply_filters(
        ctx,
        "sanitize_html_class",
        Value::String(sanitized),
        &[
            Value::String(class.to_vec()),
            Value::String(fallback.to_vec()),
        ],
    ) {
        Value::String(s) => Ok(s),
        _ => unsupported("non-string sanitize_html_class result"),
    }
}

/// post-template.php::get_post_class('wp-block-post', $post) on the front end.
fn post_class<C: ThemeContext>(
    ctx: &mut C,
    post: &Row,
    main: &wprs_query::wp_query::WpQuery,
) -> Result<Vec<u8>, ThemeError> {
    let id = post_id(post);
    let post_type = field(post, "post_type");
    if !matches!(post_type.as_slice(), b"post" | b"page") {
        return unsupported("post classes for other post types");
    }
    let mut classes: Vec<Vec<u8>> = vec![
        b"wp-block-post".to_vec(),
        format!("post-{id}").into_bytes(),
        post_type.clone(),
        [b"type-".as_slice(), &post_type].concat(),
        [b"status-".as_slice(), &field(post, "post_status")].concat(),
    ];
    let formats = if post_type == b"post" {
        terms(ctx, id, "post_format")?
    } else {
        Vec::new()
    };
    if post_type == b"post" {
        match formats.first().map(|t| field(t, "slug")) {
            Some(slug) => {
                let format = content::replace(&slug, b"post-format-", b"");
                let class = sanitize_html_class(ctx, &format, b"")?;
                classes.push([b"format-".as_slice(), &class].concat());
            }
            None => classes.push(b"format-standard".to_vec()),
        }
    }
    let password_required = content::post_password_required(ctx, post);
    if password_required {
        classes.push(b"post-password-required".to_vec());
    } else if !field(post, "post_password").is_empty() {
        classes.push(b"post-password-protected".to_vec());
    }
    let prefix = ctx.table_prefix();
    let thumbnail = ctx.query_column(&format!("SELECT meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = '_thumbnail_id' ORDER BY meta_id ASC LIMIT 1"))?;
    let thumbnail = thumbnail
        .first()
        .map_or(0, |v| Value::String(v.clone()).to_int());
    let thumbnail = apply_filters(
        ctx,
        "post_thumbnail_id",
        Value::Int(thumbnail),
        &[content::post_value(post)],
    )
    .to_int();
    if thumbnail != 0 {
        return unsupported("post classes for posts with thumbnails");
    }
    require_unhooked(ctx, "has_post_thumbnail")?;
    let sticky = match wprs_options::get(ctx, "sticky_posts", None)? {
        Value::Array(ids) => ids.iter().any(|(_, v)| v.to_int() == id),
        _ => false,
    };
    let sticky = apply_filters(ctx, "is_sticky", Value::Bool(sticky), &[Value::Int(id)]).to_bool();
    if sticky && main.flags.is_home && !main.flags.is_paged {
        classes.push(b"sticky".to_vec());
    }
    classes.push(b"hentry".to_vec());
    require_unhooked(ctx, "post_class_taxonomies")?;
    let taxonomies: &[&str] = if post_type == b"post" {
        &["category", "post_tag", "post_format"]
    } else {
        &[]
    };
    for taxonomy in taxonomies {
        let rows = if *taxonomy == "post_format" {
            formats.clone()
        } else {
            terms(ctx, id, taxonomy)?
        };
        for row in rows {
            let slug = field(&row, "slug");
            if slug.is_empty() || slug == b"0" {
                continue;
            }
            let term_id = field(&row, "term_id");
            let mut term_class = sanitize_html_class(ctx, &slug, &term_id)?;
            if Value::String(term_class.clone()).numeric_value().is_some()
                || term_class.iter().all(|c| *c == b'-')
            {
                term_class = term_id.clone();
            }
            if *taxonomy == "post_tag" {
                classes.push([b"tag-".as_slice(), &term_class].concat());
            } else {
                let class = [taxonomy.as_bytes(), b"-", &term_class].concat();
                let fallback = [taxonomy.as_bytes(), b"-", &term_id].concat();
                classes.push(sanitize_html_class(ctx, &class, &fallback)?);
            }
        }
    }
    let mut escaped = Vec::new();
    for class in classes {
        escaped.push(Value::String(content::esc_attr(ctx, &class)?));
    }
    let css_class = Value::Array(list(vec![Value::String(b"wp-block-post".to_vec())]));
    let filtered = apply_filters(
        ctx,
        "post_class",
        Value::Array(list(escaped)),
        &[css_class, Value::Int(id)],
    );
    let Value::Array(filtered) = filtered else {
        return unsupported("non-array post_class filter result");
    };
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for (_, value) in filtered.iter() {
        let Value::String(s) = value else {
            return unsupported("non-string post classes");
        };
        if !seen.contains(s) {
            seen.push(s.clone());
        }
    }
    Ok(content::esc_attr(ctx, &seen.join(&b' '))?)
}

/// render_block_core_post_template for a query that inherits the main query.
pub fn post_template<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    if !inherits(ctx) {
        return unsupported("post-template with a custom query");
    }
    if context(ctx, "enhancedPagination").is_some_and(|v| v.to_bool()) {
        return unsupported("post-template with enhanced pagination");
    }
    let main = main_query(ctx)?;
    if main.posts.is_empty() {
        return Ok(Vec::new());
    }
    for hook in ["loop_start", "the_post", "loop_end"] {
        require_unhooked(ctx, hook)?;
    }
    let mut classnames = Vec::<u8>::new();
    if let (Some(Value::Array(layout)), Some(_)) =
        (context(ctx, "displayLayout"), context(ctx, "query"))
        && let Some(Value::String(t)) = layout.get(&key("type"))
        && t == b"flex"
    {
        let columns = layout.get(&key("columns")).map(strval).unwrap_or_default();
        classnames.extend(b"is-flex-container columns-");
        classnames.extend(columns);
    }
    if has_link_color(block) {
        classnames.extend(b" has-link-color");
    }
    let grid =
        matches!(attribute(block, &["layout", "type"]), Some(Value::String(t)) if t == b"grid");
    let columns = attribute(block, &["layout", "columnCount"])
        .filter(|v| v.to_bool())
        .cloned();
    if grid && let Some(columns) = &columns {
        let title = [b"columns-".as_slice(), &strval(columns)].concat();
        let class =
            wprs_formatting::slug::sanitize_title::<C, std::convert::Infallible>(ctx, &title, b"")
                .map_err(|e| ThemeError::Unsupported(format!("{e:?}")))?;
        classnames.push(b' ');
        classnames.extend(class);
        if attribute(block, &["layout", "minimumColumnWidth"]).is_some_and(Value::to_bool) {
            classnames.extend(b" has-native-responsive-grid");
        }
    }
    let trimmed = String::from_utf8_lossy(&classnames)
        .trim()
        .as_bytes()
        .to_vec();
    let attributes = wrapper(ctx, block, &trimmed)?;
    let saved_post = ctx.feed_state().post.clone();
    let saved_context = std::mem::take(&mut ctx.render_state().context);
    let result = (|| -> Result<Vec<u8>, ThemeError> {
        let mut out = Vec::new();
        for post in &main.posts {
            ctx.feed_state().post = Some(post.clone());
            let mut instance = block.clone();
            instance.name = Some(b"core/null".to_vec());
            let html = wprs_blocks::render::render(ctx, &instance)
                .map_err(|e| ThemeError::Unsupported(e.to_string()))?;
            let classes = post_class(ctx, post, &main)?;
            out.extend(b"<li class=\"");
            out.extend(classes);
            out.extend(b"\">");
            out.extend(html);
            out.extend(b"</li>");
        }
        Ok(out)
    })();
    ctx.render_state().context = saved_context;
    // wp_reset_postdata restores the main query's first post.
    ctx.feed_state().post = saved_post.or_else(|| main.posts.first().cloned());
    let content = result?;
    Ok([b"<ul ".as_slice(), &attributes, b">", &content, b"</ul>"].concat())
}

/// render_block_core_query_no_results.
pub fn no_results<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    inner: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if String::from_utf8_lossy(inner).trim().is_empty() {
        return Ok(Vec::new());
    }
    if !inherits(ctx) {
        return unsupported("query-no-results with a custom query");
    }
    if main_query(ctx)?.post_count > 0 {
        return Ok(Vec::new());
    }
    let class: &[u8] = if has_link_color(block) {
        b"has-link-color"
    } else {
        b""
    };
    Ok(wrap("div", &wrapper(ctx, block, class)?, inner))
}

/// render_block_core_query_pagination.
pub fn pagination<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    inner: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if String::from_utf8_lossy(inner).trim().is_empty() {
        return Ok(Vec::new());
    }
    let class: &[u8] = if has_link_color(block) {
        b"has-link-color"
    } else {
        b""
    };
    let attributes = crate::blocks::wrapper_with_aria(ctx, block, class, Some(b"Pagination"))?;
    Ok(wrap("nav", &attributes, inner))
}

fn query_arg_error(e: wprs_formatting::query_arg::QueryArgError) -> ThemeError {
    ThemeError::Unsupported(e.0.into())
}

fn add_query_arg<C: ThemeContext>(
    ctx: &mut C,
    args: &[(Vec<u8>, Value)],
    uri: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    wprs_formatting::query_arg::add_query_arg(ctx, args, uri).map_err(query_arg_error)
}

fn trailingslashit(url: &[u8]) -> Vec<u8> {
    let mut url = url.to_vec();
    while matches!(url.last(), Some(b'/' | b'\\')) {
        url.pop();
    }
    url.push(b'/');
    url
}

/// get_pagenum_link($pagenum, false) on plain permalinks, before escaping.
fn pagenum_url<C: ThemeContext>(ctx: &mut C, pagenum: i64) -> Result<Vec<u8>, ThemeError> {
    if !matches!(wprs_options::get(ctx, "permalink_structure", None)?, Value::String(s) if s.is_empty())
    {
        return unsupported("pagination links on pretty permalinks");
    }
    let uri = ctx.request_uri();
    // remove_query_arg('paged') on REQUEST_URI.
    let request = add_query_arg(ctx, &[(b"paged".to_vec(), Value::Bool(false))], &uri)?;
    let home = content::home_url(ctx, b"")?;
    let without_scheme = home.strip_prefix(b"http://").unwrap_or(&home);
    let home_root = without_scheme
        .iter()
        .position(|c| *c == b'/')
        .map_or(Vec::new(), |at| without_scheme[at..].to_vec());
    let request = if !home_root.is_empty()
        && request.len() >= home_root.len()
        && request[..home_root.len()].eq_ignore_ascii_case(&home_root)
    {
        request[home_root.len()..].to_vec()
    } else {
        request
    };
    let start = request
        .iter()
        .position(|c| *c != b'/')
        .unwrap_or(request.len());
    let url = [trailingslashit(&home).as_slice(), &request[start..]].concat();
    let url = if pagenum > 1 {
        add_query_arg(ctx, &[(b"paged".to_vec(), Value::Int(pagenum))], &url)?
    } else {
        url
    };
    match apply_filters(
        ctx,
        "get_pagenum_link",
        Value::String(url),
        &[Value::Int(pagenum)],
    ) {
        Value::String(s) => Ok(s),
        _ => unsupported("non-string get_pagenum_link result"),
    }
}

/// get_pagenum_link($pagenum) (escaped).
fn pagenum_link<C: ThemeContext>(ctx: &mut C, pagenum: i64) -> Result<Vec<u8>, ThemeError> {
    let url = pagenum_url(ctx, pagenum)?;
    Ok(content::esc_url(ctx, &url)?)
}

/// html_entity_decode for the entities esc_url produces.
fn decode_esc_url(url: &[u8]) -> Result<Vec<u8>, ThemeError> {
    let decoded = content::replace(
        &content::replace(&content::replace(url, b"&#038;", b"&"), b"&amp;", b"&"),
        b"&#039;",
        b"'",
    );
    if decoded
        .windows(2)
        .any(|w| w[0] == b'&' && (w[1] == b'#' || w[1].is_ascii_alphabetic()))
        && decoded.contains(&b';')
    {
        return unsupported("html_entity_decode of other entities in pagination URLs");
    }
    Ok(decoded)
}

/// get_query_pagination_arrow.
fn arrow<C: ThemeContext>(ctx: &mut C, next: bool) -> Option<Vec<u8>> {
    let kind = match context(ctx, "paginationArrow") {
        Some(Value::String(s)) => s,
        _ => return None,
    };
    let symbol = match (kind.as_slice(), next) {
        (b"arrow", true) => "→",
        (b"arrow", false) => "←",
        (b"chevron", true) => "»",
        (b"chevron", false) => "«",
        _ => return None,
    };
    let direction = if next { "next" } else { "previous" };
    let kind = String::from_utf8_lossy(&kind);
    Some(
        format!("<span class='wp-block-query-pagination-{direction}-arrow is-arrow-{kind}' aria-hidden='true'>{symbol}</span>")
            .into_bytes(),
    )
}

/// The `&` escaping get_{next,previous}_posts_link applies to labels.
fn escape_label(label: &[u8]) -> Result<Vec<u8>, ThemeError> {
    Ok(
        wprs_php::pcre::preg_replace(b"/&([^#])(?![a-z]{1,8};)/i", b"&#038;$1", label, None)
            .map_err(|e| ThemeError::Unsupported(format!("{e:?}")))?
            .0,
    )
}

/// render_block_core_query_pagination_{previous,next,numbers} for a query
/// that inherits the main query, on plain permalinks.
pub fn pagination_link<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    if !inherits(ctx) {
        return unsupported("query pagination with a custom query");
    }
    if context(ctx, "enhancedPagination").is_some_and(|v| v.to_bool()) {
        return unsupported("query pagination with enhanced pagination");
    }
    let main = main_query(ctx)?;
    let paged = main.vars.get(&key("paged")).map_or(0, Value::to_int);
    let max_page = match context(ctx, "query") {
        Some(Value::Array(q)) => q.get(&key("pages")).map_or(0, Value::to_int),
        _ => 0,
    };
    let name = block.name.as_deref().unwrap_or_default().to_vec();
    if name == b"core/query-pagination-numbers" {
        let total = if max_page == 0 || max_page > main.max_num_pages {
            main.max_num_pages
        } else {
            max_page
        };
        if total < 2 {
            return Ok(Vec::new());
        }
        require_unhooked(ctx, "paginate_links")?;
        require_unhooked(ctx, "paginate_links_output")?;
        let mid = match attribute(block, &["midSize"]) {
            Some(v) => v.to_int(),
            None => 2,
        };
        let mid = if mid < 0 { 2 } else { mid };
        let end = 1;
        let current = if paged != 0 { paged } else { 1 };
        // paginate_links defaults on plain permalinks.
        let first = decode_esc_url(&pagenum_link(ctx, 1)?)?;
        let mut url_parts = first.split(|c| *c == b'?');
        let base_url = url_parts.next().unwrap_or_default().to_vec();
        let query = url_parts.next().map(<[u8]>::to_vec);
        let base = [trailingslashit(&base_url).as_slice(), b"%_%"].concat();
        let mut add_args: Vec<(Vec<u8>, Value)> = Vec::new();
        if let Some(query) = query {
            if ctx.hooks().has("wp_parse_str", None, None).to_bool() {
                return unsupported("wp_parse_str filter callbacks");
            }
            let Some(mut parsed) = wprs_php::functions::parse_str(&query) else {
                return unsupported("unparseable pagination query string");
            };
            parsed.remove(&key("paged"));
            let encoded =
                wprs_formatting::query_arg::urlencode_flat(&parsed).map_err(query_arg_error)?;
            for (k, v) in encoded.iter() {
                let k = match k {
                    Key::String(s) => s.clone(),
                    Key::Int(n) => n.to_string().into_bytes(),
                };
                add_args.push((k, v.clone()));
            }
        }
        let mut links: Vec<Vec<u8>> = Vec::new();
        let mut dots = false;
        for n in 1..=total {
            if n == current {
                links.push(
                    format!(
                        "<span aria-current=\"page\" class=\"page-numbers current\">{n}</span>"
                    )
                    .into_bytes(),
                );
                dots = true;
            } else if n <= end || (n >= current - mid && n <= current + mid) || n > total - end {
                let link = if n == 1 {
                    content::replace(&base, b"%_%", b"")
                } else {
                    content::replace(
                        &content::replace(&base, b"%_%", b"?paged=%#%"),
                        b"%#%",
                        n.to_string().as_bytes(),
                    )
                };
                let link = if add_args.is_empty() {
                    link
                } else {
                    add_query_arg(ctx, &add_args, &link)?
                };
                let href = content::esc_url(ctx, &link)?;
                links.push(
                    [
                        b"<a class=\"page-numbers\" href=\"".as_slice(),
                        &href,
                        b"\">",
                        n.to_string().as_bytes(),
                        b"</a>",
                    ]
                    .concat(),
                );
                dots = true;
            } else if dots {
                links.push(b"<span class=\"page-numbers dots\">&hellip;</span>".to_vec());
                dots = false;
            }
        }
        let attributes = wrapper(ctx, block, b"")?;
        return Ok(wrap("div", &attributes, &links.join(&b'\n')));
    }
    let next = name == b"core/query-pagination-next";
    let mut attributes = wrapper(ctx, block, b"")?;
    let show_label = context(ctx, "showLabel").is_none_or(|v| v.to_bool());
    let label_text = match attribute(block, &["label"]) {
        Some(Value::String(s)) if !s.is_empty() && s != b"0" => crate::blocks::escaped(ctx, s)?,
        _ if next => b"Next Page".to_vec(),
        _ => b"Previous Page".to_vec(),
    };
    let mut label = if show_label {
        label_text.clone()
    } else {
        Vec::new()
    };
    if label.is_empty() {
        attributes.extend([b" aria-label=\"".as_slice(), &label_text, b"\""].concat());
    }
    if let Some(arrow) = arrow(ctx, next) {
        label = if next {
            [label, arrow].concat()
        } else {
            [arrow, label].concat()
        };
    }
    if main.flags.is_single {
        return Ok(Vec::new());
    }
    let current = paged.max(1);
    let target = if next {
        let max = if max_page > main.max_num_pages {
            main.max_num_pages
        } else {
            max_page
        };
        let max = if max == 0 { main.max_num_pages } else { max };
        if current + 1 > max {
            return Ok(Vec::new());
        }
        current + 1
    } else {
        if paged <= 1 {
            return Ok(Vec::new());
        }
        (paged - 1).max(1)
    };
    let hook = if next {
        "next_posts_link_attributes"
    } else {
        "previous_posts_link_attributes"
    };
    require_unhooked(ctx, hook)?;
    let href = pagenum_link(ctx, target)?;
    let href = content::esc_url(ctx, &href)?;
    Ok([
        b"<a href=\"".as_slice(),
        &href,
        b"\" ",
        &attributes,
        b">",
        &escape_label(&label)?,
        b"</a>",
    ]
    .concat())
}

/// single_term_title('', false) for the queried category or tag.
fn single_term_title<C: ThemeContext>(
    ctx: &mut C,
    main: &wprs_query::wp_query::WpQuery,
) -> Result<Option<Vec<u8>>, ThemeError> {
    let (object, _) = wprs_query::wp_query::get_queried_object(ctx, main)?;
    let Some(wprs_query::wp_query::QueriedObject::Term(term)) = object else {
        return Ok(None);
    };
    let hook = if main.flags.is_category {
        "single_cat_title"
    } else if main.flags.is_tag {
        "single_tag_title"
    } else if main.flags.is_tax {
        "single_term_title"
    } else {
        return Ok(None);
    };
    let name = apply_filters(ctx, hook, Value::String(field(&term, "name")), &[]);
    let name = match name {
        Value::String(s) => s,
        Value::Null | Value::Bool(false) => Vec::new(),
        _ => return unsupported("non-string single term title"),
    };
    Ok((!name.is_empty() && name != b"0").then_some(name))
}

/// general-template.php::get_the_archive_title.
fn archive_title<C: ThemeContext>(
    ctx: &mut C,
    main: &wprs_query::wp_query::WpQuery,
    show_prefix: bool,
) -> Result<Vec<u8>, ThemeError> {
    let f = main.flags;
    let post = ctx.feed_state().post.clone();
    let post_date = |ctx: &mut C, pattern: &str| -> Result<Vec<u8>, ThemeError> {
        let Some(post) = post.clone() else {
            return Ok(Vec::new());
        };
        let date = crate::date::post_datetime(ctx, &field(&post, "post_date"))?;
        let formatted = crate::date::format(ctx, &date, pattern)?;
        match apply_filters(
            ctx,
            "get_the_date",
            Value::String(formatted.into_bytes()),
            &[
                Value::String(pattern.as_bytes().to_vec()),
                content::post_value(&post),
            ],
        ) {
            Value::String(s) => Ok(s),
            _ => unsupported("non-string get_the_date result"),
        }
    };
    let (title, prefix): (Vec<u8>, &[u8]) = if f.is_category {
        (
            single_term_title(ctx, main)?.unwrap_or_default(),
            b"Category:",
        )
    } else if f.is_tag {
        (single_term_title(ctx, main)?.unwrap_or_default(), b"Tag:")
    } else if f.is_author {
        // get_the_author(): $authordata from the global post.
        let name = match &post {
            Some(post) => {
                let author = Value::String(field(post, "post_author")).to_int();
                let prefix = ctx.table_prefix();
                ctx.query_column(&format!(
                    "SELECT display_name FROM {prefix}users WHERE ID = {author} LIMIT 1"
                ))?
                .into_iter()
                .next()
                .unwrap_or_default()
            }
            None => Vec::new(),
        };
        let name = match apply_filters(ctx, "the_author", Value::String(name), &[]) {
            Value::String(s) => s,
            _ => return unsupported("non-string the_author result"),
        };
        (name, b"Author:")
    } else if f.is_year {
        (post_date(ctx, "Y")?, b"Year:")
    } else if f.is_month {
        (post_date(ctx, "F Y")?, b"Month:")
    } else if f.is_day {
        (post_date(ctx, "F j, Y")?, b"Day:")
    } else if f.is_tax || f.is_post_type_archive {
        return unsupported("archive titles for taxonomies and post type archives");
    } else {
        (b"Archives".to_vec(), b"")
    };
    let original = title.clone();
    let prefix = if show_prefix {
        apply_filters(
            ctx,
            "get_the_archive_title_prefix",
            Value::String(prefix.to_vec()),
            &[],
        )
    } else {
        // __return_empty_string at priority 1 runs before other callbacks.
        apply_filters(
            ctx,
            "get_the_archive_title_prefix",
            Value::String(Vec::new()),
            &[],
        )
    };
    let prefix = match prefix {
        Value::String(s) => s,
        Value::Null | Value::Bool(false) => Vec::new(),
        _ => return unsupported("non-string archive title prefix"),
    };
    let title = if !prefix.is_empty() && prefix != b"0" {
        [prefix.as_slice(), b" <span>", &title, b"</span>"].concat()
    } else {
        title
    };
    match apply_filters(
        ctx,
        "get_the_archive_title",
        Value::String(title),
        &[Value::String(original), Value::String(prefix)],
    ) {
        Value::String(s) => Ok(s),
        _ => unsupported("non-string get_the_archive_title result"),
    }
}

/// render_block_core_query_title.
pub fn query_title<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    let kind = match attribute(block, &["type"]) {
        Some(Value::String(s)) if !s.is_empty() && s != b"0" => s.clone(),
        _ => return Ok(Vec::new()),
    };
    let main = main_query(ctx)?;
    let (is_archive, is_search) = (main.flags.is_archive, main.flags.is_search);
    if kind == b"post-type" {
        return unsupported("post-type query titles");
    }
    if (kind == b"archive" && !is_archive) || (kind == b"search" && !is_search) {
        return Ok(Vec::new());
    }
    let mut title = Vec::new();
    if is_archive {
        let show_prefix = attribute(block, &["showPrefix"]).is_none_or(Value::to_bool);
        if !show_prefix
            && ctx
                .hooks()
                .has("get_the_archive_title_prefix", None, None)
                .to_bool()
        {
            return unsupported("get_the_archive_title_prefix callbacks with showPrefix false");
        }
        title = archive_title(ctx, &main, show_prefix)?;
    }
    if is_search {
        title = b"Search results".to_vec();
        if attribute(block, &["showSearchTerm"]).is_none_or(Value::to_bool) {
            // get_search_query(): esc_attr of the filtered `s` query var.
            let search = match main.vars.get(&key("s")) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Null) | None => Vec::new(),
                Some(_) => return unsupported("non-string search query var"),
            };
            let search = match apply_filters(ctx, "get_search_query", Value::String(search), &[]) {
                Value::String(s) => s,
                _ => return unsupported("non-string get_search_query result"),
            };
            let search = content::esc_attr(ctx, &search)?;
            title = [
                b"Search results for: &#8220;".as_slice(),
                &search,
                b"&#8221;",
            ]
            .concat();
        }
    }
    let level = attribute(block, &["level"]).map_or(1, Value::to_int);
    let tag = if level == 0 {
        "p".to_string()
    } else {
        format!("h{level}")
    };
    let align = match attribute(block, &["textAlign"]) {
        Some(Value::String(s)) if !s.is_empty() && s != b"0" => {
            [b"has-text-align-".as_slice(), s].concat()
        }
        _ => Vec::new(),
    };
    let attributes = wrapper(ctx, block, &align)?;
    Ok(wrap(&tag, &attributes, &title))
}

/// render_block_core_term_description for the queried term (term_description()).
pub fn term_description<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
) -> Result<Vec<u8>, ThemeError> {
    if context(ctx, "termId").is_some() && context(ctx, "taxonomy").is_some() {
        return unsupported("term-description with term context");
    }
    let main = main_query(ctx)?;
    if !(main.flags.is_category || main.flags.is_tag || main.flags.is_tax) {
        return Ok(Vec::new());
    }
    let (object, _) = wprs_query::wp_query::get_queried_object(ctx, &main)?;
    let Some(wprs_query::wp_query::QueriedObject::Term(term)) = object else {
        return Ok(Vec::new());
    };
    let taxonomy = String::from_utf8_lossy(&field(&term, "taxonomy")).into_owned();
    // sanitize_term_field('description', ..., 'display').
    for hook in [
        "term_description".to_string(),
        format!("{taxonomy}_description"),
    ] {
        require_unhooked(ctx, &hook)?;
    }
    let description = field(&term, "description");
    if !description.is_empty() {
        return unsupported("display filters for non-empty term descriptions");
    }
    let _ = block;
    Ok(Vec::new())
}
