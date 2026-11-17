//! wp-includes/feed-rss2-comments.php for a single post's comments feed
//! (`?feed=rss2&p=N`), with WP::send_headers' comment-feed branch, for
//! anonymous visitors. Site-wide/search comment feeds and
//! password-protected posts refuse explicitly.
use crate::comments::{
    comment_author, comment_link, comment_value, field, filter, filter_string, get_comment,
    get_post, int, option_bytes, require_supported_visitor, require_unhooked, text,
};
use crate::{ThemeContext, ThemeError};
use wprs_feeds::{Response, content, rss2};
use wprs_hooks::{apply_filters, do_action};
use wprs_php::{PhpArray, Value, date};
use wprs_query::Row;
use wprs_query::wp::Wp;
use wprs_query::wp_query::{WpQuery, post_id};

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn gmt(value: &[u8], format: &str) -> Result<String, ThemeError> {
    date::parse_mysql_gmt(value)
        .and_then(|ts| date::gmdate(format, ts))
        .ok_or_else(|| ThemeError::Unsupported("unparseable GMT dates in comment feeds".into()))
}

/// get_comment_text inside a comment feed: replies are prefixed with a link
/// to their parent.
fn comment_text_raw<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, ThemeError> {
    let mut body = field(comment, "comment_content");
    let parent = int(&field(comment, "comment_parent"));
    if parent != 0
        && let Some(parent) = get_comment(ctx, parent)?
    {
        let link = comment_link(ctx, &parent)?;
        let link = content::esc_url(ctx, &link)?;
        let name = comment_author(ctx, &parent)?;
        let format = wprs_formatting::chars::ent2ncr(ctx, b"In reply to %s.");
        let anchor = [b"<a href=\"".as_slice(), &link, b"\">", &name, b"</a>"].concat();
        let Some(at) = format.windows(2).position(|w| w == b"%s") else {
            return unsupported("translated reply prefixes");
        };
        body = [
            &format[..at],
            anchor.as_slice(),
            &format[at + 2..],
            b"\n\n",
            &body,
        ]
        .concat();
    }
    let value = filter(
        ctx,
        "get_comment_text",
        text(&body),
        &[comment_value(comment), Value::Array(PhpArray::new())],
    )?;
    crate::comments::string(value, "get_comment_text")
}

/// get_comment_author_rss.
fn author_rss<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, ThemeError> {
    let author = comment_author(ctx, comment)?;
    filter_string(ctx, "comment_author_rss", &author, &[])
}

fn item<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, ThemeError> {
    let post_id_value = int(&field(comment, "comment_post_ID"));
    let Some(post) = get_post(ctx, post_id_value)? else {
        return unsupported("comment feed items without a post");
    };
    ctx.feed_state().post = Some(post.clone());
    let mut out = b"\t<item>\n\t\t<title>\n\t\tBy: ".to_vec();
    let author = author_rss(ctx, comment)?;
    out.extend(&author);
    out.extend(b"\t\t</title>\n\t\t<link>");
    let link = comment_link(ctx, comment)?;
    let link = filter_string(ctx, "comment_link", &link, &[])?;
    out.extend(content::esc_url(ctx, &link)?);
    out.extend(b"</link>\n\n\t\t<dc:creator><![CDATA[");
    out.extend(&author);
    out.extend(b"]]></dc:creator>\n\t\t<pubDate>");
    let gmt_date = field(comment, "comment_date_gmt");
    let time = filter_string(
        ctx,
        "get_comment_time",
        &gmt_date,
        &[
            text(b"Y-m-d H:i:s"),
            Value::Bool(true),
            Value::Bool(false),
            comment_value(comment),
        ],
    )?;
    out.extend(gmt(&time, "D, d M Y H:i:s +0000")?.as_bytes());
    out.extend(b"</pubDate>\n\t\t<guid isPermaLink=\"false\">");
    let guid = filter_string(
        ctx,
        "get_the_guid",
        &field(&post, "guid"),
        &[Value::Int(post_id(&post))],
    )?;
    let guid = [guid, b"#comment-".to_vec(), field(comment, "comment_ID")].concat();
    out.extend(content::esc_url(ctx, &guid)?);
    out.extend(b"</guid>\n\n\t\t");
    if content::post_password_required(ctx, &post) {
        return unsupported("comment feeds of password-protected posts");
    }
    let raw = comment_text_raw(ctx, comment)?;
    let rss = filter_string(ctx, "comment_text_rss", &raw, &[])?;
    out.extend(b"\t\t\t<description><![CDATA[");
    out.extend(rss);
    out.extend(b"]]></description>\n\t\t\t<content:encoded><![CDATA[");
    let raw = comment_text_raw(ctx, comment)?;
    out.extend(content::comment_text(ctx, &raw, comment_value(comment))?);
    out.extend(b"]]></content:encoded>\n\t\t\n\t\t\t</item>\n\t");
    Ok(out)
}

/// The response for a singular post's RSS2 comments feed.
pub fn serve<C: ThemeContext>(
    ctx: &mut C,
    wp: &Wp,
    query: &WpQuery,
) -> Result<Response, ThemeError> {
    let f = query.flags;
    let feed = query
        .vars
        .get(&wprs_php::Key::from_bytes(b"feed".to_vec()))
        .map(|v| crate::comments::string(v.clone(), "feed"))
        .transpose()?
        .unwrap_or_default();
    if !f.is_feed || !f.is_comment_feed || f.is_404 || !(feed == b"rss2" || feed == b"feed") {
        return unsupported("comment feeds other than RSS2");
    }
    if !f.is_singular {
        return unsupported("site-wide and search comment feeds");
    }
    if !f.is_single && !f.is_page {
        return unsupported("attachment comment feeds");
    }
    // An empty singular query (no matching post) still renders the feed.
    let post = match query.posts.as_slice() {
        [post] => Some(post),
        [] => None,
        _ => return unsupported("singular comment feeds with more than one post"),
    };
    if ctx.current_user_id() != 0 {
        return unsupported("logged-in comment feeds");
    }
    require_supported_visitor(ctx)?;
    require_unhooked(
        ctx,
        &[
            "rss_tag_pre",
            "rss2_ns",
            "rss2_comments_ns",
            "commentrss2_item",
        ],
    )?;
    ctx.theme_state().main = Some(query.clone());
    ctx.feed_state().post = post.cloned();

    // WP::send_headers, feed branch with comments.
    let post_modified = rss2::last_post_modified(ctx)?;
    let prefix = ctx.table_prefix();
    let comment_modified = ctx
        .query_column(&format!(
            "SELECT comment_date_gmt FROM {prefix}comments WHERE comment_approved = '1' ORDER BY comment_date_gmt DESC LIMIT 1"
        ))?
        .into_iter()
        .next()
        .unwrap_or_default();
    let post_ts = date::parse_mysql_gmt(&post_modified);
    let comment_ts = date::parse_mysql_gmt(&comment_modified);
    let latest = match (post_ts, comment_ts) {
        (Some(p), Some(c)) => {
            if p > c {
                p
            } else {
                c
            }
        }
        (Some(p), None) => p,
        (None, Some(c)) => c,
        (None, None) => return unsupported("feeds without a last-modified date"),
    };
    let last_modified = date::gmdate("D, d M Y H:i:s", latest)
        .ok_or_else(|| ThemeError::Unsupported("last-modified formatting".into()))?;
    let last_modified = format!("{last_modified} GMT");
    let etag = format!("\"{}\"", rss2::md5_hex(last_modified.as_bytes()));
    let mut headers: Vec<(String, String)> = vec![
        ("Last-Modified".into(), last_modified),
        ("ETag".into(), etag),
    ];
    // is_singular: X-Pingback when the queried post allows pings.
    let pings = match post {
        Some(post) => {
            let open = content::field(post, "ping_status") == b"open";
            filter(
                ctx,
                "pings_open",
                Value::Bool(open),
                &[Value::Int(post_id(post))],
            )?
            .to_bool()
        }
        None => false,
    };
    if pings {
        let site = option_bytes(ctx, "siteurl")?;
        if !site.starts_with(b"http://") {
            return unsupported("non-HTTP siteurl for pingback URLs");
        }
        let url = [site.as_slice(), b"/xmlrpc.php"].concat();
        let url = filter_string(
            ctx,
            "site_url",
            &url,
            &[text(b"xmlrpc.php"), Value::Null, Value::Null],
        )?;
        let url = filter_string(ctx, "bloginfo_url", &url, &[text(b"pingback_url")])?;
        headers.push((
            "X-Pingback".into(),
            String::from_utf8_lossy(&url).into_owned(),
        ));
    }
    if post.is_some_and(|post| !content::field(post, "post_password").is_empty()) {
        return unsupported("comment feeds of password-protected posts");
    }
    let filtered = apply_filters(ctx, "wp_headers", Value::Array(PhpArray::new()), &[]);
    if !matches!(&filtered, Value::Array(a) if a.is_empty()) {
        return unsupported("wp_headers filter adapters");
    }
    do_action(ctx, "send_headers", &[]);
    do_action(ctx, "wp", &[]);
    // template_redirect: rest_output_link_header and wp_shortlink_header.
    headers.extend(crate::page::link_headers(ctx, query)?);
    let content_type = filter_string(
        ctx,
        "feed_content_type",
        b"application/rss+xml",
        &[text(b"rss2")],
    )?;
    let charset = option_bytes(ctx, "blog_charset")?;
    headers.push((
        "Content-Type".into(),
        format!(
            "{}; charset={}",
            String::from_utf8_lossy(&content_type),
            String::from_utf8_lossy(&charset)
        ),
    ));

    let mut out = [
        b"<?xml version=\"1.0\" encoding=\"".as_slice(),
        &charset,
        b"\"?><rss version=\"2.0\"\n\txmlns:content=\"http://purl.org/rss/1.0/modules/content/\"\n\txmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\txmlns:atom=\"http://www.w3.org/2005/Atom\"\n\txmlns:sy=\"http://purl.org/rss/1.0/modules/syndication/\"\n\t\n\t>\n<channel>\n\t<title>\n\t",
    ]
    .concat();
    let format = wprs_formatting::chars::ent2ncr(ctx, b"Comments on: %s");
    let Some(at) = format.windows(2).position(|w| w == b"%s") else {
        return unsupported("translated comment feed titles");
    };
    let title = match post {
        Some(post) => content::get_the_title_rss(ctx, post)?,
        // get_the_title_rss() without a global post: get_the_title() is ''.
        None => {
            let title = filter_string(ctx, "the_title", b"", &[Value::Int(0)])?;
            filter_string(ctx, "the_title_rss", &title, &[])?
        }
    };
    out.extend([&format[..at], title.as_slice(), &format[at + 2..]].concat());
    out.extend(b"\t</title>\n\t<atom:link href=\"");
    out.extend(rss2::self_link(ctx)?);
    out.extend(b"\" rel=\"self\" type=\"application/rss+xml\" />\n\t<link>");
    if f.is_single {
        // the_permalink_rss(): get_permalink() is false without a post.
        let permalink = match post {
            Some(post) => content::get_permalink(ctx, post)?,
            None => Vec::new(),
        };
        let permalink = filter_string(ctx, "the_permalink_rss", &permalink, &[])?;
        out.extend(content::esc_url(ctx, &permalink)?);
    } else {
        out.extend(rss2::bloginfo_rss(ctx, "url")?);
    }
    out.extend(b"</link>\n\t<description>");
    out.extend(rss2::bloginfo_rss(ctx, "description")?);
    out.extend(b"</description>\n\t<lastBuildDate>");
    let mut comments = Vec::new();
    for id in &query.comments {
        match get_comment(ctx, *id)? {
            Some(comment) => comments.push(comment),
            None => return unsupported("comment feed rows that disappeared"),
        }
    }
    // get_feed_build_date: the posts (and comments) when the query has
    // posts, else get_lastpostmodified( 'GMT' ).
    let modified = match post {
        Some(post) => std::iter::once(field(post, "post_modified_gmt"))
            .chain(comments.iter().map(|c| field(c, "comment_date_gmt")))
            .max()
            .unwrap_or_default(),
        None => post_modified.clone(),
    };
    let build = date::parse_mysql_gmt(&modified)
        .and_then(|ts| date::gmdate("r", ts))
        .map_or(Value::Bool(false), |s| Value::String(s.into_bytes()));
    let build = filter_string(
        ctx,
        "get_feed_build_date",
        &crate::comments::string(build, "get_feed_build_date")?,
        &[text(b"r")],
    )?;
    out.extend(build);
    out.extend(b"</lastBuildDate>\n\t<sy:updatePeriod>\n\t");
    out.extend(filter_string(ctx, "rss_update_period", b"hourly", &[])?);
    out.extend(b"\t</sy:updatePeriod>\n\t<sy:updateFrequency>\n\t");
    out.extend(filter_string(ctx, "rss_update_frequency", b"1", &[])?);
    out.extend(b"\t</sy:updateFrequency>\n\t");
    // commentsrss2_head: the_generator.
    out.extend(rss2::the_generator(ctx)?);
    let result = (|| -> Result<Vec<u8>, ThemeError> {
        let mut items = Vec::new();
        for comment in &comments {
            items.extend(item(ctx, comment)?);
        }
        Ok(items)
    })();
    ctx.feed_state().post = post.cloned();
    out.extend(result?);
    out.extend(b"</channel>\n</rss>\n");
    Ok(Response {
        status: wp.status,
        headers,
        body: out,
    })
}
