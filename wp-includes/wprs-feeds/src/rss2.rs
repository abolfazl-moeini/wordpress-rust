//! wp-includes/feed-rss2.php (the posts RSS2 template) and the feed.php
//! title, self-link and last-modified helpers the other feed templates share.
use crate::content::{self, esc_url, get_permalink, get_the_content_feed, get_the_title_rss};
use crate::{FeedContext, FeedError, feed, unsupported};
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::Row;
use wprs_query::wp_query::WpQuery;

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

/// feed.php::bloginfo_rss output.
pub fn bloginfo_rss<C: FeedContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, FeedError> {
    crate::feed::bloginfo_rss(ctx, show)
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
    let name = crate::feed::bloginfo_raw(ctx, "name")?;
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
    crate::feed::the_generator(ctx, "rss2")
}

pub fn md5_hex(data: &[u8]) -> String {
    wprs_php::functions::md5_hex(data)
}

/// feed.php::get_wp_title_rss for the main query.
pub fn get_wp_title_rss<C: FeedContext>(
    ctx: &mut C,
    query: &WpQuery,
) -> Result<Vec<u8>, FeedError> {
    let title = document_title(ctx, query)?;
    let out = apply_filters(ctx, "get_wp_title_rss", text(&title), &[text(b"&#8211;")]);
    take_error(ctx)?;
    Ok(bytes(&out))
}
/// feed.php::wp_title_rss output.
pub fn wp_title_rss<C: FeedContext>(ctx: &mut C, query: &WpQuery) -> Result<Vec<u8>, FeedError> {
    let title = get_wp_title_rss(ctx, query)?;
    let out = apply_filters(ctx, "wp_title_rss", text(&title), &[text(b"&#8211;")]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// wp-includes/feed-rss2.php.
pub fn render<C: FeedContext>(
    ctx: &mut C,
    query: &WpQuery,
    charset: &[u8],
    comment_dates: &[Vec<u8>],
) -> Result<Vec<u8>, FeedError> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"<?xml version=\"1.0\" encoding=\"");
    out.extend_from_slice(charset);
    out.extend_from_slice(b"\"?>");
    // rss2_head's callbacks are written inline below.
    feed::require_unhooked(ctx, &["rss_tag_pre", "rss2_ns", "rss2_item"])?;
    out.extend_from_slice(b"<rss version=\"2.0\"\n\txmlns:content=\"http://purl.org/rss/1.0/modules/content/\"\n\txmlns:wfw=\"http://wellformedweb.org/CommentAPI/\"\n\txmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\txmlns:atom=\"http://www.w3.org/2005/Atom\"\n\txmlns:sy=\"http://purl.org/rss/1.0/modules/syndication/\"\n\txmlns:slash=\"http://purl.org/rss/1.0/modules/slash/\"\n\t>\n\n<channel>\n\t<title>");
    out.extend(wp_title_rss(ctx, query)?);
    out.extend_from_slice(b"</title>\n\t<atom:link href=\"");
    out.extend(self_link(ctx)?);
    out.extend_from_slice(b"\" rel=\"self\" type=\"application/rss+xml\" />\n\t<link>");
    out.extend(bloginfo_rss(ctx, "url")?);
    out.extend_from_slice(b"</link>\n\t<description>");
    out.extend(bloginfo_rss(ctx, "description")?);
    out.extend_from_slice(b"</description>\n\t<lastBuildDate>");
    out.extend(feed::get_feed_build_date(ctx, query, comment_dates, "r")?);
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
    feed::require_no_site_icon(ctx)?;
    // while ( have_posts() ) : the_post();
    for post in &query.posts {
        ctx.feed_state().post = Some(post.clone());
        crate::content::setup_postdata(ctx, query, post);
        out.extend(item(ctx, post)?);
        out.push(b'\t');
    }
    out.extend_from_slice(b"</channel>\n</rss>\n");
    Ok(out)
}

fn item<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\t<item>\n\t\t<title>");
    out.extend(get_the_title_rss(ctx, post)?);
    out.extend_from_slice(b"</title>\n\t\t<link>");
    out.extend(feed::the_permalink_rss(ctx, post)?);
    out.extend_from_slice(b"</link>\n\t\t");
    let count = feed::get_comments_number(ctx, post)?;
    let show_comments = count != 0 || feed::comments_open(ctx, post)?;
    if show_comments {
        // comments_link_feed(): get_comments_link().
        let count = feed::get_comments_number(ctx, post)?;
        let hash: &[u8] = if count != 0 {
            b"#comments"
        } else {
            b"#respond"
        };
        let permalink = get_permalink(ctx, post)?;
        let link = [permalink.as_slice(), hash].concat();
        let link = apply_filters(ctx, "get_comments_link", text(&link), &[Value::Int(0)]);
        let link = bytes(&apply_filters(ctx, "comments_link_feed", link, &[]));
        take_error(ctx)?;
        out.extend_from_slice(b"\t\t\t<comments>");
        out.extend(esc_url(ctx, &link)?);
        out.extend_from_slice(b"</comments>\n\t\t");
    }
    out.extend_from_slice(b"\n\t\t<dc:creator><![CDATA[");
    out.extend(feed::the_author(ctx, post)?);
    out.extend_from_slice(b"]]></dc:creator>\n\t\t<pubDate>");
    let gmt = feed::get_post_time(ctx, post, "date", "Y-m-d H:i:s")?;
    out.extend(feed::mysql2date("D, d M Y H:i:s +0000", &gmt)?);
    out.extend_from_slice(b"</pubDate>\n\t\t");
    out.extend(feed::get_the_category_rss(ctx, post, "rss2")?);
    out.extend_from_slice(b"\t\t<guid isPermaLink=\"false\">");
    out.extend(feed::the_guid(ctx, post)?);
    out.extend_from_slice(b"</guid>\n\n\t\t");
    if wprs_options::get(ctx, "rss_use_excerpt", None)?.to_bool() {
        out.extend_from_slice(b"\t\t\t<description><![CDATA[");
        out.extend(content::the_excerpt_rss(ctx, post)?);
        out.extend_from_slice(b"]]></description>\n\t\t");
    } else {
        out.extend_from_slice(b"\t\t\t<description><![CDATA[");
        out.extend(content::the_excerpt_rss(ctx, post)?);
        out.extend_from_slice(b"]]></description>\n\t\t\t\t\t\t");
        let feed_content = get_the_content_feed(ctx, post, b"rss2")?;
        if feed_content.is_empty() {
            out.extend_from_slice(b"\t\t\t\t<content:encoded><![CDATA[");
            out.extend(content::the_excerpt_rss(ctx, post)?);
            out.extend_from_slice(b"]]></content:encoded>\n\t\t\t");
        } else {
            out.extend_from_slice(b"\t\t\t\t<content:encoded><![CDATA[");
            out.extend_from_slice(&feed_content);
            out.extend_from_slice(b"]]></content:encoded>\n\t\t\t");
        }
        out.extend_from_slice(b"\t\t");
    }
    out.extend_from_slice(b"\n\t\t");
    if feed::get_comments_number(ctx, post)? != 0 || feed::comments_open(ctx, post)? {
        let url = crate::permalinks::get_post_comments_feed_link_for(ctx, post, b"rss2")?;
        out.extend_from_slice(b"\t\t\t<wfw:commentRss>");
        out.extend(esc_url(ctx, &url)?);
        out.extend_from_slice(b"</wfw:commentRss>\n\t\t\t<slash:comments>");
        out.extend_from_slice(feed::get_comments_number(ctx, post)?.to_string().as_bytes());
        out.extend_from_slice(b"</slash:comments>\n\t\t");
    }
    out.extend_from_slice(b"\n\t\t");
    out.extend(feed::rss_enclosure(ctx, post)?);
    out.extend_from_slice(b"\n\t\t\t</item>\n");
    Ok(out)
}
