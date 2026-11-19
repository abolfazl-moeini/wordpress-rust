//! wp-includes/feed-rss2.php with WP::send_headers' feed branch,
//! rest_output_link_header and do_feed_rss2, for the non-comment RSS2 feed.
//! Comment feeds, singular feed headers and redirect_canonical are not ported.
use crate::content::{
    self, esc_url, field, get_permalink, get_the_content_feed, get_the_title_rss, home_url,
    post_value,
};
use crate::{FeedContext, FeedError, unsupported};
use wprs_hooks::{apply_filters, do_action};
use wprs_php::{Value, date};
use wprs_query::Row;
use wprs_query::wp::Wp;
use wprs_query::wp_query::{WpQuery, post_id};

pub use crate::Response;

fn text(v: &[u8]) -> Value {
    Value::String(v.to_vec())
}
fn bytes(v: &Value) -> Vec<u8> {
    match v {
        Value::String(s) => s.clone(),
        Value::Int(n) => n.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        _ => Vec::new(),
    }
}
fn option<C: FeedContext>(ctx: &mut C, name: &str) -> Result<Vec<u8>, FeedError> {
    Ok(bytes(&wprs_options::get(ctx, name, None)?))
}
fn take_error<C: FeedContext>(ctx: &mut C) -> Result<(), FeedError> {
    if let Some(error) = ctx.feed_state().error.take() {
        return Err(error);
    }
    Ok(())
}
fn strip_convert<C: FeedContext>(_ctx: &mut C, value: &[u8]) -> Result<Vec<u8>, FeedError> {
    let stripped = wprs_php::tags::strip_tags(value);
    Ok(wprs_formatting::chars::convert_chars(&stripped)?)
}

/// general-template.php::get_bloginfo with the 'raw' filter for the fields the
/// feed reads.
fn bloginfo_raw<C: FeedContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, FeedError> {
    Ok(match show {
        "url" => home_url(ctx, b"")?,
        "name" => option(ctx, "blogname")?,
        "description" => option(ctx, "blogdescription")?,
        "version" => ctx.version().as_bytes().to_vec(),
        "language" => b"en-US".to_vec(),
        _ => return unsupported(format!("get_bloginfo('{show}')")),
    })
}
/// feed.php::get_bloginfo_rss.
fn get_bloginfo_rss<C: FeedContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, FeedError> {
    let info = bloginfo_raw(ctx, show)?;
    let info = strip_convert(ctx, &info)?;
    Ok(bytes(&apply_filters(
        ctx,
        "get_bloginfo_rss",
        text(&info),
        &[text(show.as_bytes())],
    )))
}
/// feed.php::bloginfo_rss output.
pub fn bloginfo_rss<C: FeedContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, FeedError> {
    let info = get_bloginfo_rss(ctx, show)?;
    let out = apply_filters(ctx, "bloginfo_rss", text(&info), &[text(show.as_bytes())]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// general-template.php::wp_get_document_title for a feed of the posts list.
fn document_title<C: FeedContext>(ctx: &mut C, query: &WpQuery) -> Result<Vec<u8>, FeedError> {
    let pre = bytes(&apply_filters(
        ctx,
        "pre_get_document_title",
        text(b""),
        &[],
    ));
    if !pre.is_empty() && pre != b"0" {
        return Ok(pre);
    }
    let f = query.flags;
    if f.is_404
        || f.is_search
        || f.is_home
        || f.is_singular
        || f.is_archive
        || f.is_post_type_archive
        || f.is_tax
    {
        return match ctx.feed_state().document_title.clone() {
            Some(title) => Ok(title),
            None => unsupported("document titles for archives, searches and singular feeds"),
        };
    }
    let paged = query
        .vars
        .get(&wprs_php::Key::from_bytes(b"paged".to_vec()))
        .map_or(0, Value::to_int);
    if paged >= 2 {
        return unsupported("paged document titles");
    }
    let name = bloginfo_raw(ctx, "name")?;
    let site = bytes(&apply_filters(
        ctx,
        "bloginfo",
        text(&name),
        &[text(b"name")],
    ));
    take_error(ctx)?;
    let sep = bytes(&apply_filters(
        ctx,
        "document_title_separator",
        text(b"-"),
        &[],
    ));
    let mut parts = wprs_php::PhpArray::new();
    parts.insert(wprs_php::Key::from_bytes(b"title".to_vec()), text(b""));
    parts.insert(wprs_php::Key::from_bytes(b"site".to_vec()), text(&site));
    let parts = match apply_filters(ctx, "document_title_parts", Value::Array(parts), &[]) {
        Value::Array(p) => p,
        _ => return unsupported("non-array document_title_parts"),
    };
    let joined: Vec<Vec<u8>> = parts
        .iter()
        .map(|(_, v)| bytes(v))
        .filter(|v| !v.is_empty() && v != b"0")
        .collect();
    let title = joined.join(&[b" ".as_slice(), &sep, b" "].concat()[..]);
    let out = apply_filters(ctx, "document_title", text(&title), &[]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// post.php::get_lastpostmodified('GMT') for the public post types.
pub fn last_post_modified<C: FeedContext>(ctx: &mut C) -> Result<Vec<u8>, FeedError> {
    let prefix = ctx.table_prefix();
    let mut best = Vec::new();
    for column in ["post_modified_gmt", "post_date_gmt"] {
        let rows = ctx.query_column(&format!(
            "SELECT {column} FROM {prefix}posts WHERE post_status = 'publish' AND post_type IN ('post', 'page', 'attachment') ORDER BY {column} DESC LIMIT 1"
        ))?;
        if let Some(value) = rows.into_iter().next()
            && value > best
        {
            best = value;
        }
    }
    Ok(bytes(&apply_filters(
        ctx,
        "get_lastpostmodified",
        text(&best),
        &[text(b"GMT"), text(b"any")],
    )))
}

/// The feed request's response for the non-comment RSS2 feed.
pub fn serve<C: FeedContext>(ctx: &mut C, wp: &Wp, query: &WpQuery) -> Result<Response, FeedError> {
    let f = query.flags;
    let feed = query
        .vars
        .get(&wprs_php::Key::from_bytes(b"feed".to_vec()))
        .map(bytes)
        .unwrap_or_default();
    if !f.is_feed || f.is_comment_feed || f.is_404 || !(feed == b"rss2" || feed == b"feed") {
        return unsupported("feeds other than the posts RSS2 feed");
    }
    if f.is_singular {
        return unsupported("singular feed headers");
    }
    // WP::send_headers, feed branch without the comment-modified case.
    let qv = |name: &str| {
        wp.query_vars
            .get(&wprs_php::Key::from_bytes(name.as_bytes().to_vec()))
            .cloned()
    };
    let empty = |v: Option<Value>| v.is_none_or(|v| !v.to_bool() || v == text(b"0"));
    if !empty(qv("withcomments"))
        || feed.windows(9).any(|w| w == b"comments-")
        || [
            "p",
            "name",
            "page_id",
            "pagename",
            "attachment",
            "attachment_id",
        ]
        .iter()
        .any(|n| !empty(qv(n)))
            && empty(qv("withoutcomments"))
    {
        return unsupported("comment last-modified headers");
    }
    let modified = last_post_modified(ctx)?;
    let last_modified =
        match date::parse_mysql_gmt(&modified).and_then(|ts| date::gmdate("D, d M Y H:i:s", ts)) {
            Some(s) => s,
            None => return unsupported("feeds without a last-modified post"),
        };
    let last_modified = format!("{last_modified} GMT");
    let etag = format!("\"{}\"", md5_hex(last_modified.as_bytes()));
    let mut headers: Vec<(String, String)> = vec![
        ("Last-Modified".into(), last_modified),
        ("ETag".into(), etag),
    ];
    let filtered = apply_filters(
        ctx,
        "wp_headers",
        Value::Array(wprs_php::PhpArray::new()),
        &[],
    );
    if !matches!(&filtered, Value::Array(a) if a.is_empty()) {
        return unsupported("wp_headers filter adapters");
    }
    do_action(ctx, "send_headers", &[]);
    do_action(ctx, "wp", &[]);
    // template_redirect: rest_output_link_header (and wp_shortlink_header).
    match ctx.feed_state().link_headers.clone() {
        Some(links) => headers.extend(links),
        None => {
            // rest_output_link_header (non-singular).
            if let Some(header) = crate::links::rest_link_header(ctx)? {
                headers.push(header);
                // rest_get_queried_resource_route() for a non-singular feed.
                if ctx
                    .hooks()
                    .has("rest_queried_resource_route", None, None)
                    .to_bool()
                {
                    return unsupported("rest_queried_resource_route callbacks");
                }
                let route = if f.is_category || f.is_tag || f.is_tax {
                    // rest_get_route_for_term( get_queried_object() ).
                    let (queried, _) = wprs_query::wp_query::get_queried_object(ctx, query)
                        .map_err(|e| FeedError::Unsupported(e.to_string()))?;
                    match queried {
                        Some(wprs_query::wp_query::QueriedObject::Term(term)) => {
                            if ctx.hooks().has("rest_route_for_term", None, None).to_bool() {
                                return unsupported("rest_route_for_term callbacks");
                            }
                            let field = |name: &str| {
                                term.iter()
                                    .find(|(n, _)| n == name)
                                    .and_then(|(_, v)| v.clone())
                                    .unwrap_or_default()
                            };
                            let base = match field("taxonomy").as_slice() {
                                b"category" => "categories",
                                b"post_tag" => "tags",
                                _ => return unsupported("REST routes for other taxonomies"),
                            };
                            let id = Value::String(field("term_id")).to_int();
                            format!("/wp/v2/{base}/{id}")
                        }
                        _ => String::new(),
                    }
                } else if f.is_author {
                    let (_, id) = wprs_query::wp_query::get_queried_object(ctx, query)
                        .map_err(|e| FeedError::Unsupported(e.to_string()))?;
                    format!("/wp/v2/users/{id}")
                } else {
                    String::new()
                };
                if !route.is_empty() {
                    let href = crate::permalinks::rest_url(ctx, &route)?;
                    let href = bytes(
                        &wprs_formatting::url::sanitize_url(ctx, text(&href), Value::Null)
                            .map_err(|error| FeedError::Unsupported(error.to_string()))?,
                    );
                    headers.push((
                        "Link".into(),
                        format!(
                            "<{}>; rel=\"alternate\"; title=\"JSON\"; type=\"application/json\"",
                            String::from_utf8_lossy(&href)
                        ),
                    ));
                }
            }
        }
    }
    let content_type = bytes(&apply_filters(
        ctx,
        "feed_content_type",
        text(b"application/rss+xml"),
        &[text(b"rss2")],
    ));
    let charset = option(ctx, "blog_charset")?;
    headers.push((
        "Content-Type".into(),
        format!(
            "{}; charset={}",
            String::from_utf8_lossy(&content_type),
            String::from_utf8_lossy(&charset)
        ),
    ));
    let body = render(ctx, query, &charset)?;
    Ok(Response {
        status: wp.status,
        headers,
        body,
    })
}

/// feed.php::self_link output (escaped) for an http home URL.
pub fn self_link<C: FeedContext>(ctx: &mut C) -> Result<Vec<u8>, FeedError> {
    let home = option(ctx, "home")?;
    let domain = home.strip_prefix(b"http://").map(|rest| {
        rest.split(|c| *c == b'/')
            .next()
            .unwrap_or_default()
            .to_vec()
    });
    let Some(domain) = domain else {
        return unsupported("self links for https or relative home URLs");
    };
    let link = [b"http://".as_slice(), &domain, &ctx.request_uri()].concat();
    let link = bytes(&apply_filters(ctx, "self_link", text(&link), &[]));
    esc_url(ctx, &link)
}

/// general-template.php::the_generator('rss2') output, with its newline.
pub fn the_generator<C: FeedContext>(ctx: &mut C) -> Result<Vec<u8>, FeedError> {
    let version = get_bloginfo_rss(ctx, "version")?;
    let generator_url = match wprs_formatting::url::sanitize_url(
        ctx,
        text(&[b"https://wordpress.org/?v=".as_slice(), &version].concat()),
        Value::Null,
    ) {
        Ok(v) => bytes(&v),
        Err(e) => return unsupported(e.to_string()),
    };
    let generator = [b"<generator>".as_slice(), &generator_url, b"</generator>"].concat();
    let generator = bytes(&apply_filters(
        ctx,
        "get_the_generator_rss2",
        text(&generator),
        &[text(b"rss2")],
    ));
    let mut out = bytes(&apply_filters(
        ctx,
        "the_generator",
        text(&generator),
        &[text(b"rss2")],
    ));
    out.push(b'\n');
    Ok(out)
}

pub fn md5_hex(data: &[u8]) -> String {
    wprs_php::functions::md5_hex(data)
}

fn render<C: FeedContext>(
    ctx: &mut C,
    query: &WpQuery,
    charset: &[u8],
) -> Result<Vec<u8>, FeedError> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"<?xml version=\"1.0\" encoding=\"");
    out.extend_from_slice(charset);
    out.extend_from_slice(b"\"?>");
    for hook in ["rss_tag_pre", "rss2_ns", "rss2_head", "rss2_item"] {
        if hook != "rss2_head" && ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} feed actions"));
        }
    }
    out.extend_from_slice(b"<rss version=\"2.0\"\n\txmlns:content=\"http://purl.org/rss/1.0/modules/content/\"\n\txmlns:wfw=\"http://wellformedweb.org/CommentAPI/\"\n\txmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\txmlns:atom=\"http://www.w3.org/2005/Atom\"\n\txmlns:sy=\"http://purl.org/rss/1.0/modules/syndication/\"\n\txmlns:slash=\"http://purl.org/rss/1.0/modules/slash/\"\n\t>\n\n<channel>\n\t<title>");
    let title = document_title(ctx, query)?;
    let title = bytes(&apply_filters(
        ctx,
        "get_wp_title_rss",
        text(&title),
        &[text(b"&#8211;")],
    ));
    let title = bytes(&apply_filters(
        ctx,
        "wp_title_rss",
        text(&title),
        &[text(b"&#8211;")],
    ));
    out.extend_from_slice(&title);
    out.extend_from_slice(b"</title>\n\t<atom:link href=\"");
    out.extend(self_link(ctx)?);
    out.extend_from_slice(b"\" rel=\"self\" type=\"application/rss+xml\" />\n\t<link>");
    out.extend(bloginfo_rss(ctx, "url")?);
    out.extend_from_slice(b"</link>\n\t<description>");
    out.extend(bloginfo_rss(ctx, "description")?);
    out.extend_from_slice(b"</description>\n\t<lastBuildDate>");
    let modified = query
        .posts
        .iter()
        .map(|p| field(p, "post_modified_gmt"))
        .max();
    let build = match modified {
        Some(m) => date::parse_mysql_gmt(&m)
            .and_then(|ts| date::gmdate("r", ts))
            .map(String::into_bytes),
        None => return unsupported("empty feeds"),
    };
    let build = bytes(&apply_filters(
        ctx,
        "get_feed_build_date",
        build.map_or(Value::Bool(false), Value::String),
        &[text(b"r")],
    ));
    out.extend_from_slice(&build);
    out.extend_from_slice(b"</lastBuildDate>\n\t<language>");
    out.extend(bloginfo_rss(ctx, "language")?);
    out.extend_from_slice(b"</language>\n\t<sy:updatePeriod>\n\t");
    out.extend(bytes(&apply_filters(
        ctx,
        "rss_update_period",
        text(b"hourly"),
        &[],
    )));
    out.extend_from_slice(b"\t</sy:updatePeriod>\n\t<sy:updateFrequency>\n\t");
    out.extend(bytes(&apply_filters(
        ctx,
        "rss_update_frequency",
        text(b"1"),
        &[],
    )));
    out.extend_from_slice(b"\t</sy:updateFrequency>\n\t");
    // rss2_head: the_generator('rss2') then rss2_site_icon.
    out.extend(the_generator(ctx)?);
    if wprs_options::get(ctx, "site_icon", None)?.to_int() != 0 {
        return unsupported("RSS2 site icons");
    }
    ctx.feed_state().wp_query = Some(std::sync::Arc::new(query.clone()));
    // The feed query's update_post_caches() primed its posts' terms.
    crate::terms::prime_post_terms(ctx, &query.posts)?;
    // while ( have_posts() ) : the_post();
    for post in &query.posts {
        ctx.feed_state().post = Some(post.clone());
        crate::content::setup_postdata(ctx, query, post);
        out.extend(item(ctx, post)?);
        out.push(b'\t');
    }
    ctx.feed_state().post = None;
    out.extend_from_slice(b"</channel>\n</rss>\n");
    Ok(out)
}

fn comments_number<C: FeedContext>(ctx: &mut C, post: &Row) -> i64 {
    let count = Value::String(field(post, "comment_count")).to_int();
    apply_filters(
        ctx,
        "get_comments_number",
        Value::Int(count),
        &[Value::Int(post_id(post))],
    )
    .to_int()
}
fn comments_open<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<bool, FeedError> {
    let open = field(post, "comment_status") == b"open";
    let out = apply_filters(
        ctx,
        "comments_open",
        Value::Bool(open),
        &[Value::Int(post_id(post))],
    )
    .to_bool();
    take_error(ctx)?;
    Ok(out)
}

fn categories<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let id = post_id(post);
    let mut names: Vec<Vec<u8>> = Vec::new();
    for taxonomy in ["category", "post_tag"] {
        // get_the_category() / get_the_tags(): get_the_terms from the cache.
        let rows = crate::terms::get_the_terms(ctx, id, taxonomy)?;
        for row in rows {
            let name = row
                .iter()
                .find(|(n, _)| n == "name")
                .and_then(|(_, v)| v.clone())
                .unwrap_or_default();
            // sanitize_term_field('name', ..., 'rss').
            let name = apply_filters(
                ctx,
                "term_name_rss",
                text(&name),
                &[text(taxonomy.as_bytes())],
            );
            let name = bytes(&apply_filters(
                ctx,
                &format!("{taxonomy}_name_rss"),
                name,
                &[],
            ));
            take_error(ctx)?;
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let mut list = Vec::new();
    for name in names {
        list.extend_from_slice(b"\t\t<category><![CDATA[");
        list.extend(html_entity_decode_compat(&name)?);
        list.extend_from_slice(b"]]></category>\n");
    }
    Ok(bytes(&apply_filters(
        ctx,
        "the_category_rss",
        text(&list),
        &[text(b"rss2")],
    )))
}

fn item<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\t<item>\n\t\t<title>");
    out.extend(get_the_title_rss(ctx, post)?);
    out.extend_from_slice(b"</title>\n\t\t<link>");
    let permalink = get_permalink(ctx, post)?;
    let permalink_rss = bytes(&apply_filters(
        ctx,
        "the_permalink_rss",
        text(&permalink),
        &[],
    ));
    out.extend(esc_url(ctx, &permalink_rss)?);
    out.extend_from_slice(b"</link>\n\t\t");
    let count = comments_number(ctx, post);
    let show_comments = count != 0 || comments_open(ctx, post)?;
    if show_comments {
        let hash: &[u8] = if count != 0 {
            b"#comments"
        } else {
            b"#respond"
        };
        let link = [permalink.as_slice(), hash].concat();
        let link = apply_filters(ctx, "get_comments_link", text(&link), &[post_value(post)]);
        let link = bytes(&apply_filters(ctx, "comments_link_feed", link, &[]));
        out.extend_from_slice(b"\t\t\t<comments>");
        out.extend(esc_url(ctx, &link)?);
        out.extend_from_slice(b"</comments>\n\t\t");
    }
    out.extend_from_slice(b"\n\t\t<dc:creator><![CDATA[");
    let prefix = ctx.table_prefix();
    let author = Value::String(field(post, "post_author")).to_int();
    let display = ctx.query_column(&format!(
        "SELECT display_name FROM {prefix}users WHERE ID = {author} LIMIT 1"
    ))?;
    let display = display.into_iter().next().unwrap_or_default();
    let display = bytes(&apply_filters(ctx, "the_author", text(&display), &[]));
    take_error(ctx)?;
    out.extend_from_slice(&display);
    out.extend_from_slice(b"]]></dc:creator>\n\t\t<pubDate>");
    let gmt = field(post, "post_date_gmt");
    if gmt == b"0000-00-00 00:00:00" {
        return unsupported("posts without a GMT date");
    }
    let gmt = bytes(&apply_filters(
        ctx,
        "get_post_time",
        text(&gmt),
        &[text(b"Y-m-d H:i:s"), Value::Bool(true)],
    ));
    let pub_date =
        date::parse_mysql_gmt(&gmt).and_then(|ts| date::gmdate("D, d M Y H:i:s +0000", ts));
    let Some(pub_date) = pub_date else {
        return unsupported("unparseable post dates");
    };
    out.extend_from_slice(pub_date.as_bytes());
    out.extend_from_slice(b"</pubDate>\n\t\t");
    out.extend(categories(ctx, post)?);
    out.extend_from_slice(b"\t\t<guid isPermaLink=\"false\">");
    let guid = apply_filters(
        ctx,
        "get_the_guid",
        text(&field(post, "guid")),
        &[Value::Int(post_id(post))],
    );
    let guid = bytes(&apply_filters(
        ctx,
        "the_guid",
        guid,
        &[Value::Int(post_id(post))],
    ));
    out.extend(esc_url(ctx, &guid)?);
    out.extend_from_slice(b"</guid>\n\n\t\t");
    if wprs_options::get(ctx, "rss_use_excerpt", None)?.to_bool() {
        return unsupported("rss_use_excerpt feeds");
    }
    let excerpt = content::the_excerpt_rss(ctx, post)?;
    out.extend_from_slice(b"\t\t\t<description><![CDATA[");
    out.extend_from_slice(&excerpt);
    out.extend_from_slice(b"]]></description>\n\t\t\t\t\t\t\t\t\t\t<content:encoded><![CDATA[");
    let feed_content = get_the_content_feed(ctx, post, b"rss2")?;
    if feed_content.is_empty() {
        out.extend(content::the_excerpt_rss(ctx, post)?);
    } else {
        out.extend_from_slice(&feed_content);
    }
    out.extend_from_slice(b"]]></content:encoded>\n\t\t\t\t\t\n\t\t");
    if show_comments {
        let url = crate::permalinks::get_post_comments_feed_link(ctx, post)?;
        out.extend_from_slice(b"\t\t\t<wfw:commentRss>");
        out.extend(esc_url(ctx, &url)?);
        out.extend_from_slice(b"</wfw:commentRss>\n\t\t\t<slash:comments>");
        out.extend_from_slice(count.to_string().as_bytes());
        out.extend_from_slice(b"</slash:comments>\n\t\t");
    }
    out.extend_from_slice(b"\n\t\t");
    // rss_enclosure: anonymous password posts print nothing; otherwise the
    // enclosure meta must be absent (enclosure output is not ported).
    if !content::post_password_required(ctx, post) {
        let id = post_id(post);
        let rows = ctx.query_column(&format!("SELECT meta_id FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = 'enclosure' LIMIT 1"))?;
        if !rows.is_empty() {
            return unsupported("RSS enclosures");
        }
    }
    out.extend_from_slice(b"\n\t\t\t</item>\n");
    Ok(out)
}

/// html_entity_decode( $text, ENT_COMPAT, 'UTF-8' ): `&amp;`, `&lt;`,
/// `&gt;`, `&quot;` and numeric references to printable ASCII other than
/// the single quote, which ENT_COMPAT leaves encoded. Other references in
/// the HTML 4.01 table refuse.
fn html_entity_decode_compat(text: &[u8]) -> Result<Vec<u8>, FeedError> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i] != b'&' {
            out.push(text[i]);
            i += 1;
            continue;
        }
        let Some(len) = text[i + 1..].iter().position(|c| *c == b';') else {
            out.extend_from_slice(&text[i..]);
            break;
        };
        let name = &text[i + 1..i + 1 + len];
        let decoded = match name {
            b"amp" => Some(b'&'),
            b"lt" => Some(b'<'),
            b"gt" => Some(b'>'),
            b"quot" => Some(b'"'),
            [b'#', rest @ ..] if !rest.is_empty() => {
                let code = match rest {
                    [b'x' | b'X', hex @ ..]
                        if !hex.is_empty() && hex.iter().all(u8::is_ascii_hexdigit) =>
                    {
                        u32::from_str_radix(std::str::from_utf8(hex).unwrap_or(""), 16).ok()
                    }
                    digits if digits.iter().all(u8::is_ascii_digit) => std::str::from_utf8(digits)
                        .ok()
                        .and_then(|d| d.parse().ok()),
                    _ => None,
                };
                match code {
                    Some(0x27) => None,
                    Some(code @ 0x20..=0x7e) => Some(code as u8),
                    Some(_) => {
                        return unsupported("html_entity_decode of non-ASCII numeric references");
                    }
                    None => None,
                }
            }
            name if !name.is_empty() && name.iter().all(u8::is_ascii_alphanumeric) => {
                return unsupported("html_entity_decode of named references beyond the XML set");
            }
            _ => None,
        };
        match decoded {
            Some(byte) => {
                out.push(byte);
                i += len + 2;
            }
            None => {
                out.push(b'&');
                i += 1;
            }
        }
    }
    Ok(out)
}
