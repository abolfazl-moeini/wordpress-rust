//! The feed branch of a front-end request: WP::send_headers' feed headers
//! and the `wp` action, template_redirect (redirect_canonical,
//! rest_output_link_header, wp_shortlink_header), then template-loader.php's
//! do_feed() with the posts templates (wprs_feeds) or the comment templates
//! here: wp-includes/feed-rss2-comments.php and feed-atom-comments.php, for
//! singular, site-wide and search comment feeds and anonymous visitors.
use crate::comments::{
    comment_author, comment_author_url, comment_link, comment_value, field, filter, filter_string,
    get_comment, get_post, int, require_supported_visitor, require_unhooked, text,
};
use crate::{ThemeContext, ThemeError};
use wprs_feeds::{Response, content, feed, rss2};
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

/// printf( ent2ncr( $format ), ...$args ) for the `%s` / `%n$s`
/// conversions the comment feed strings use.
fn printf<C: ThemeContext>(
    ctx: &mut C,
    format: &[u8],
    args: &[&[u8]],
) -> Result<Vec<u8>, ThemeError> {
    // Every format here is a translated string (__()); translations are not
    // loaded yet, so only the en_US output is exact.
    match wprs_options::get(ctx, "WPLANG", None)? {
        Value::Bool(false) => {}
        Value::String(locale) if locale.is_empty() || locale == b"en_US" => {}
        _ => return unsupported("localized comment feed strings"),
    }
    let format = wprs_formatting::chars::ent2ncr(ctx, format);
    let mut out = Vec::new();
    let mut next = 0;
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            out.push(format[i]);
            i += 1;
            continue;
        }
        let rest = &format[i + 1..];
        if rest.first() == Some(&b'%') {
            out.push(b'%');
            i += 2;
        } else if rest.first() == Some(&b's') {
            let Some(arg) = args.get(next) else {
                return unsupported("printf arguments");
            };
            out.extend_from_slice(arg);
            next += 1;
            i += 2;
        } else if rest.len() >= 3 && rest[0].is_ascii_digit() && rest[1] == b'$' && rest[2] == b's'
        {
            let n = usize::from(rest[0] - b'0');
            let Some(arg) = n.checked_sub(1).and_then(|n| args.get(n)) else {
                return unsupported("printf arguments");
            };
            out.extend_from_slice(arg);
            i += 4;
        } else {
            return unsupported("printf conversions in translated feed strings");
        }
    }
    Ok(out)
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

/// comment_link() output: esc_url of the filtered get_comment_link.
fn comment_link_output<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, ThemeError> {
    let link = comment_link(ctx, comment)?;
    let link = filter_string(ctx, "comment_link", &link, &[])?;
    Ok(content::esc_url(ctx, &link)?)
}

/// comment_guid() output for `comment`.
fn comment_guid<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<Vec<u8>, ThemeError> {
    let Some(post) = get_post(ctx, int(&field(comment, "comment_post_ID")))? else {
        return unsupported("comment GUIDs without a post");
    };
    let guid = filter_string(
        ctx,
        "get_the_guid",
        &field(&post, "guid"),
        &[Value::Int(post_id(&post))],
    )?;
    let guid = [guid, b"#comment-".to_vec(), field(comment, "comment_ID")].concat();
    Ok(content::esc_url(ctx, &guid)?)
}

/// get_comment_time( 'Y-m-d H:i:s', true, false ) through mysql2date.
fn comment_time<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
    format: &str,
) -> Result<Vec<u8>, ThemeError> {
    let time = filter_string(
        ctx,
        "get_comment_time",
        &field(comment, "comment_date_gmt"),
        &[
            text(b"Y-m-d H:i:s"),
            Value::Bool(true),
            Value::Bool(false),
            comment_value(comment),
        ],
    )?;
    Ok(gmt(&time, format)?.into_bytes())
}

/// The `<title>` of a comment feed item.
fn item_title<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    comment: &Row,
    post: &Row,
) -> Result<Vec<u8>, ThemeError> {
    if !main.flags.is_singular {
        let title = content::get_the_title_rss(ctx, post)?;
        let author = author_rss(ctx, comment)?;
        printf(
            ctx,
            b"Comment on %1$s by %2$s",
            &[title.as_slice(), author.as_slice()],
        )
    } else {
        let author = author_rss(ctx, comment)?;
        printf(ctx, b"By: %s", &[author.as_slice()])
    }
}

/// The channel/feed title of a comment feed: `singular` is the
/// translated "Comments on" format.
fn feed_title<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    singular: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if main.flags.is_singular {
        let Some(post) = ctx.feed_state().post.clone() else {
            return unsupported("singular comment feeds without a post");
        };
        let title = content::get_the_title_rss(ctx, &post)?;
        printf(ctx, singular, &[title.as_slice()])
    } else if main.flags.is_search {
        let name = feed::get_bloginfo_rss(ctx, "name")?;
        let search = crate::page::search_query(ctx, main, true)?;
        printf(
            ctx,
            b"Comments for %1$s searching on %2$s",
            &[name.as_slice(), search.as_slice()],
        )
    } else {
        let title = rss2::get_wp_title_rss(ctx, main)?;
        printf(ctx, b"Comments for %s", &[title.as_slice()])
    }
}

fn rss2_item<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    comment: &Row,
) -> Result<Vec<u8>, ThemeError> {
    let Some(post) = get_post(ctx, int(&field(comment, "comment_post_ID")))? else {
        return unsupported("comment feed items without a post");
    };
    ctx.feed_state().post = Some(post.clone());
    let mut out = b"\t<item>\n\t\t<title>\n\t\t".to_vec();
    out.extend(item_title(ctx, main, comment, &post)?);
    out.extend(b"\t\t</title>\n\t\t<link>");
    out.extend(comment_link_output(ctx, comment)?);
    out.extend(b"</link>\n\n\t\t<dc:creator><![CDATA[");
    out.extend(author_rss(ctx, comment)?);
    out.extend(b"]]></dc:creator>\n\t\t<pubDate>");
    out.extend(comment_time(ctx, comment, "D, d M Y H:i:s +0000")?);
    out.extend(b"</pubDate>\n\t\t<guid isPermaLink=\"false\">");
    out.extend(comment_guid(ctx, comment)?);
    out.extend(b"</guid>\n\n\t\t");
    if content::post_password_required(ctx, &post) {
        out.extend(b"\t\t\t<description>");
        out.extend(wprs_formatting::chars::ent2ncr(
            ctx,
            b"Protected Comments: Please enter your password to view comments.",
        ));
        out.extend(b"</description>\n\t\t\t<content:encoded><![CDATA[");
        out.extend(content::password_form(ctx, &post)?);
        out.extend(b"]]></content:encoded>\n\t\t");
    } else {
        let raw = comment_text_raw(ctx, comment)?;
        let rss = filter_string(ctx, "comment_text_rss", &raw, &[])?;
        out.extend(b"\t\t\t<description><![CDATA[");
        out.extend(rss);
        out.extend(b"]]></description>\n\t\t\t<content:encoded><![CDATA[");
        let raw = comment_text_raw(ctx, comment)?;
        out.extend(content::comment_text(ctx, &raw, comment_value(comment))?);
        out.extend(b"]]></content:encoded>\n\t\t");
    }
    out.extend(b"\n\t\t\t</item>\n\t");
    Ok(out)
}

/// wp-includes/feed-rss2-comments.php.
fn rss2_comments<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    comments: &[Row],
    dates: &[Vec<u8>],
    charset: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(
        ctx,
        &[
            "rss_tag_pre",
            "rss2_ns",
            "rss2_comments_ns",
            "commentrss2_item",
        ],
    )?;
    let mut out = [
        b"<?xml version=\"1.0\" encoding=\"".as_slice(),
        charset,
        b"\"?><rss version=\"2.0\"\n\txmlns:content=\"http://purl.org/rss/1.0/modules/content/\"\n\txmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\txmlns:atom=\"http://www.w3.org/2005/Atom\"\n\txmlns:sy=\"http://purl.org/rss/1.0/modules/syndication/\"\n\t\n\t>\n<channel>\n\t<title>\n\t",
    ]
    .concat();
    out.extend(feed_title(ctx, main, b"Comments on: %s")?);
    out.extend(b"\t</title>\n\t<atom:link href=\"");
    out.extend(rss2::self_link(ctx)?);
    out.extend(b"\" rel=\"self\" type=\"application/rss+xml\" />\n\t<link>");
    if main.flags.is_single {
        let Some(post) = ctx.feed_state().post.clone() else {
            return unsupported("singular comment feeds without a post");
        };
        out.extend(feed::the_permalink_rss(ctx, &post)?);
    } else {
        out.extend(rss2::bloginfo_rss(ctx, "url")?);
    }
    out.extend(b"</link>\n\t<description>");
    out.extend(rss2::bloginfo_rss(ctx, "description")?);
    out.extend(b"</description>\n\t<lastBuildDate>");
    out.extend(feed::get_feed_build_date(ctx, main, dates, "r")?);
    out.extend(b"</lastBuildDate>\n\t<sy:updatePeriod>\n\t");
    out.extend(filter_string(ctx, "rss_update_period", b"hourly", &[])?);
    out.extend(b"\t</sy:updatePeriod>\n\t<sy:updateFrequency>\n\t");
    out.extend(filter_string(ctx, "rss_update_frequency", b"1", &[])?);
    out.extend(b"\t</sy:updateFrequency>\n\t");
    // commentsrss2_head: the_generator.
    out.extend(rss2::the_generator(ctx)?);
    for comment in comments {
        out.extend(rss2_item(ctx, main, comment)?);
    }
    out.extend(b"</channel>\n</rss>\n");
    Ok(out)
}

fn atom_entry<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    comment: &Row,
) -> Result<Vec<u8>, ThemeError> {
    let Some(post) = get_post(ctx, int(&field(comment, "comment_post_ID")))? else {
        return unsupported("comment feed items without a post");
    };
    ctx.feed_state().post = Some(post.clone());
    let mut out = b"\t<entry>\n\t\t<title>\n\t\t".to_vec();
    out.extend(item_title(ctx, main, comment, &post)?);
    out.extend(b"\t\t</title>\n\t\t<link rel=\"alternate\" href=\"");
    out.extend(comment_link_output(ctx, comment)?);
    out.extend(b"\" type=\"");
    out.extend(feed::bloginfo_rss(ctx, "html_type")?);
    out.extend(b"\" />\n\n\t\t<author>\n\t\t\t<name>");
    out.extend(author_rss(ctx, comment)?);
    out.extend(b"</name>\n\t\t\t");
    if !comment_author_url(ctx, comment)?.is_empty() {
        out.extend(b"<uri>");
        out.extend(comment_author_url(ctx, comment)?);
        out.extend(b"</uri>");
    }
    out.extend(b"\n\t\t</author>\n\n\t\t<id>");
    out.extend(comment_guid(ctx, comment)?);
    out.extend(b"</id>\n\t\t<updated>");
    out.extend(comment_time(ctx, comment, "Y-m-d\\TH:i:s\\Z")?);
    out.extend(b"</updated>\n\t\t<published>");
    out.extend(comment_time(ctx, comment, "Y-m-d\\TH:i:s\\Z")?);
    out.extend(b"</published>\n\n\t\t");
    out.extend(b"\t\t\t<content type=\"html\" xml:base=\"");
    out.extend(comment_link_output(ctx, comment)?);
    out.extend(b"\"><![CDATA[");
    if content::post_password_required(ctx, &post) {
        out.extend(content::password_form(ctx, &post)?);
    } else {
        let raw = comment_text_raw(ctx, comment)?;
        out.extend(content::comment_text(ctx, &raw, comment_value(comment))?);
    }
    out.extend(b"]]></content>\n\t\t");
    out.extend(b"\n\t\t");
    // '0' === $comment->comment_parent.
    if field(comment, "comment_parent") == b"0" {
        out.extend(b"\t\t\t<thr:in-reply-to ref=\"");
        out.extend(feed::the_guid(ctx, &post)?);
        out.extend(b"\" href=\"");
        out.extend(feed::the_permalink_rss(ctx, &post)?);
    } else {
        let Some(parent) = get_comment(ctx, int(&field(comment, "comment_parent")))? else {
            return unsupported("Atom replies to missing comments");
        };
        out.extend(b"\t\t\t<thr:in-reply-to ref=\"");
        out.extend(comment_guid(ctx, &parent)?);
        out.extend(b"\" href=\"");
        out.extend(comment_link(ctx, &parent)?);
    }
    out.extend(b"\" type=\"");
    out.extend(feed::bloginfo_rss(ctx, "html_type")?);
    out.extend(b"\" />\n\t\t\t\t</entry>\n\t");
    Ok(out)
}

/// wp-includes/feed-atom-comments.php.
fn atom_comments<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    comments: &[Row],
    dates: &[Vec<u8>],
    charset: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(
        ctx,
        &[
            "rss_tag_pre",
            "atom_ns",
            "atom_comments_ns",
            "comments_atom_head",
            "comment_atom_entry",
        ],
    )?;
    let mut out = [
        b"<?xml version=\"1.0\" encoding=\"".as_slice(),
        charset,
        b"\" ?><feed\n\txmlns=\"http://www.w3.org/2005/Atom\"\n\txml:lang=\"",
    ]
    .concat();
    out.extend(feed::bloginfo_rss(ctx, "language")?);
    out.extend(b"\"\n\txmlns:thr=\"http://purl.org/syndication/thread/1.0\"\n\t>\n\t<title type=\"text\">\n\t");
    out.extend(feed_title(ctx, main, b"Comments on %s")?);
    out.extend(b"\t</title>\n\t<subtitle type=\"text\">");
    out.extend(feed::bloginfo_rss(ctx, "description")?);
    out.extend(b"</subtitle>\n\n\t<updated>");
    out.extend(feed::get_feed_build_date(
        ctx,
        main,
        dates,
        "Y-m-d\\TH:i:s\\Z",
    )?);
    out.extend(b"</updated>\n\n\t<link rel=\"alternate\" type=\"");
    out.extend(feed::bloginfo_rss(ctx, "html_type")?);
    out.extend(b"\" href=\"");
    if main.flags.is_singular {
        let Some(post) = ctx.feed_state().post.clone() else {
            return unsupported("singular comment feeds without a post");
        };
        // comments_link_feed(): get_comments_link().
        let hash: &[u8] = if feed::get_comments_number(ctx, &post)? != 0 {
            b"#comments"
        } else {
            b"#respond"
        };
        let link = [content::get_permalink(ctx, &post)?.as_slice(), hash].concat();
        let link = filter_string(ctx, "get_comments_link", &link, &[Value::Int(0)])?;
        let link = filter_string(ctx, "comments_link_feed", &link, &[])?;
        out.extend(content::esc_url(ctx, &link)?);
        out.extend(b"\" />\n\t<link rel=\"self\" type=\"application/atom+xml\" href=\"");
        let url = wprs_feeds::permalinks::get_post_comments_feed_link_for(ctx, &post, b"atom")?;
        out.extend(content::esc_url(ctx, &url)?);
        out.extend(b"\" />\n\t<id>");
        let url = wprs_feeds::permalinks::get_post_comments_feed_link_for(ctx, &post, b"atom")?;
        out.extend(content::esc_url(ctx, &url)?);
    } else if main.flags.is_search {
        out.extend(wprs_feeds::links::home_url(ctx, b"", Value::Null)?);
        out.extend(b"?s=");
        out.extend(crate::page::search_query(ctx, main, true)?);
        out.extend(b"\" />\n\t<link rel=\"self\" type=\"application/atom+xml\" href=\"");
        let search = crate::page::search_query(ctx, main, false)?;
        out.extend(wprs_feeds::permalinks::get_search_comments_feed_link(
            ctx, &search, "atom",
        )?);
        out.extend(b"\" />\n\t<id>");
        let search = crate::page::search_query(ctx, main, false)?;
        out.extend(wprs_feeds::permalinks::get_search_comments_feed_link(
            ctx, &search, "atom",
        )?);
    } else {
        out.extend(feed::bloginfo_rss(ctx, "url")?);
        out.extend(b"\" />\n\t<link rel=\"self\" type=\"application/atom+xml\" href=\"");
        out.extend(feed::bloginfo_rss(ctx, "comments_atom_url")?);
        out.extend(b"\" />\n\t<id>");
        out.extend(feed::bloginfo_rss(ctx, "comments_atom_url")?);
    }
    out.extend(b"</id>\n");
    // comments_atom_head: the_generator.
    out.extend(feed::the_generator(ctx, "atom")?);
    for comment in comments {
        out.extend(atom_entry(ctx, main, comment)?);
    }
    out.extend(b"</feed>\n");
    Ok(out)
}

/// The response for a feed request (`is_feed()`), from WP::send_headers
/// through do_feed().
pub fn serve<C: ThemeContext>(
    ctx: &mut C,
    wp: &Wp,
    main: &WpQuery,
) -> Result<Response, ThemeError> {
    let f = main.flags;
    if !f.is_feed {
        return unsupported("non-feed requests in the feed loader");
    }
    if f.is_404 {
        return unsupported("404 feeds");
    }
    // WP_Query::get_posts: update_post_caches() primed the query's terms.
    wprs_feeds::terms::prime_post_terms(ctx, &main.posts)?;
    // WP::register_globals: the global $post is the query's first post.
    ctx.feed_state().post = main.posts.first().cloned();
    ctx.feed_state().wp_query = Some(std::sync::Arc::new(main.clone()));
    let mut headers = feed::send_headers(ctx, wp, main)?;
    // template_redirect, priority 10: redirect_canonical. The headers
    // WP::send_headers already sent stay on the redirect.
    if let Some(redirect) = crate::redirect::redirect_canonical(ctx, main)? {
        headers.extend(
            redirect
                .headers
                .into_iter()
                .filter(|(name, _)| name != "Content-Type"),
        );
        return Ok(Response {
            status: redirect.status,
            headers,
            body: redirect.body,
        });
    }
    ctx.theme_state().main = Some(main.clone());
    // template_redirect, priority 11: rest_output_link_header and
    // wp_shortlink_header.
    headers.extend(crate::page::link_headers(ctx, main)?);
    let name = feed::do_feed_template(ctx, main)?;
    let comment_template = f.is_comment_feed && matches!(name, "rss2" | "atom");
    // wp_get_document_title(), read by get_wp_title_rss() in the posts
    // templates and in the site-wide comment feed titles.
    let reads_title = !comment_template || !(f.is_singular || f.is_search);
    if reads_title
        && (f.is_404
            || f.is_search
            || f.is_home
            || f.is_singular
            || f.is_archive
            || f.is_post_type_archive
            || f.is_tax)
    {
        let title = crate::page::feed_document_title(ctx, main)?;
        ctx.feed_state().document_title = Some(title);
    }
    if comment_template {
        if ctx.current_user_id() != 0 {
            return unsupported("logged-in comment feeds");
        }
        require_supported_visitor(ctx)?;
        if f.is_singular {
            if !f.is_single && !f.is_page {
                return unsupported("attachment comment feeds");
            }
            if main.posts.len() != 1 {
                return unsupported("singular comment feeds without exactly one post");
            }
        }
    }
    // $wp_query->comments for get_feed_build_date and the comment loop.
    let mut comments = Vec::new();
    if f.is_comment_feed {
        for id in &main.comments {
            match get_comment(ctx, *id)? {
                Some(comment) => comments.push(comment),
                None => return unsupported("comment feed rows that disappeared"),
            }
        }
    }
    let dates: Vec<Vec<u8>> = comments
        .iter()
        .map(|c| field(c, "comment_date_gmt"))
        .collect();
    let charset = crate::comments::option_bytes(ctx, "blog_charset")?;
    let body = if comment_template {
        ctx.feed_state().post = main.posts.first().cloned();
        let result = if name == "rss2" {
            rss2_comments(ctx, main, &comments, &dates, &charset)
        } else {
            atom_comments(ctx, main, &comments, &dates, &charset)
        };
        ctx.feed_state().post = main.posts.first().cloned();
        result?
    } else {
        feed::render_posts(ctx, name, main, &dates)?
    };
    feed::replace_content_type(ctx, &mut headers, name.as_bytes())?;
    Ok(Response {
        status: wp.status,
        headers,
        body,
    })
}
