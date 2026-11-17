//! wp-includes/feed-atom.php: the posts Atom feed template.
use crate::content::{self, esc_url, get_the_content_feed, get_the_title_rss};
use crate::feed::{self, bloginfo_rss, html_type_rss};
use crate::{FeedContext, FeedError};
use wprs_query::Row;
use wprs_query::wp_query::WpQuery;

pub fn render<C: FeedContext>(
    ctx: &mut C,
    query: &WpQuery,
    charset: &[u8],
    comment_dates: &[Vec<u8>],
) -> Result<Vec<u8>, FeedError> {
    feed::require_unhooked(
        ctx,
        &[
            "rss_tag_pre",
            "atom_ns",
            "atom_head",
            "atom_author",
            "atom_entry",
        ],
    )?;
    let mut out = [
        b"<?xml version=\"1.0\" encoding=\"".as_slice(),
        charset,
        b"\"?>",
    ]
    .concat();
    out.extend_from_slice(b"<feed\n\txmlns=\"http://www.w3.org/2005/Atom\"\n\txmlns:thr=\"http://purl.org/syndication/thread/1.0\"\n\txml:lang=\"");
    out.extend(bloginfo_rss(ctx, "language")?);
    out.extend_from_slice(b"\"\n\t>\n\t<title type=\"text\">");
    out.extend(crate::rss2::wp_title_rss(ctx, query)?);
    out.extend_from_slice(b"</title>\n\t<subtitle type=\"text\">");
    out.extend(bloginfo_rss(ctx, "description")?);
    out.extend_from_slice(b"</subtitle>\n\n\t<updated>");
    out.extend(feed::get_feed_build_date(
        ctx,
        query,
        comment_dates,
        "Y-m-d\\TH:i:s\\Z",
    )?);
    out.extend_from_slice(b"</updated>\n\n\t<link rel=\"alternate\" type=\"");
    out.extend(bloginfo_rss(ctx, "html_type")?);
    out.extend_from_slice(b"\" href=\"");
    out.extend(bloginfo_rss(ctx, "url")?);
    out.extend_from_slice(b"\" />\n\t<id>");
    out.extend(feed::bloginfo(ctx, "atom_url")?);
    out.extend_from_slice(b"</id>\n\t<link rel=\"self\" type=\"application/atom+xml\" href=\"");
    out.extend(crate::rss2::self_link(ctx)?);
    out.extend_from_slice(b"\" />\n\n\t");
    // atom_head: the_generator() then atom_site_icon.
    out.extend(feed::the_generator(ctx, "atom")?);
    feed::require_no_site_icon(ctx)?;
    // while ( have_posts() ) : the_post();
    for post in &query.posts {
        ctx.feed_state().post = Some(post.clone());
        content::setup_postdata(ctx, query, post);
        out.extend(entry(ctx, post)?);
    }
    out.extend_from_slice(b"</feed>\n");
    Ok(out)
}

fn entry<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let mut out = b"\t<entry>\n\t\t<author>\n\t\t\t<name>".to_vec();
    out.extend(feed::the_author(ctx, post)?);
    out.extend_from_slice(b"</name>\n\t\t\t");
    let author_url = feed::get_the_author_url(ctx, post)?;
    if !author_url.is_empty() && author_url != b"0" {
        out.extend_from_slice(b"\t\t\t\t<uri>");
        out.extend(feed::the_author_url(ctx, post)?);
        out.extend_from_slice(b"</uri>\n\t\t\t\t");
    }
    out.extend_from_slice(b"\t\t</author>\n\n\t\t<title type=\"");
    out.extend_from_slice(html_type_rss(ctx)?);
    out.extend_from_slice(b"\"><![CDATA[");
    out.extend(get_the_title_rss(ctx, post)?);
    out.extend_from_slice(b"]]></title>\n\t\t<link rel=\"alternate\" type=\"");
    out.extend(bloginfo_rss(ctx, "html_type")?);
    out.extend_from_slice(b"\" href=\"");
    out.extend(feed::the_permalink_rss(ctx, post)?);
    out.extend_from_slice(b"\" />\n\n\t\t<id>");
    out.extend(feed::the_guid(ctx, post)?);
    out.extend_from_slice(b"</id>\n\t\t<updated>");
    out.extend(feed::get_post_time(
        ctx,
        post,
        "modified",
        "Y-m-d\\TH:i:s\\Z",
    )?);
    out.extend_from_slice(b"</updated>\n\t\t<published>");
    out.extend(feed::get_post_time(ctx, post, "date", "Y-m-d\\TH:i:s\\Z")?);
    out.extend_from_slice(b"</published>\n\t\t");
    out.extend(feed::get_the_category_rss(ctx, post, "atom")?);
    out.extend_from_slice(b"\n\t\t<summary type=\"");
    out.extend_from_slice(html_type_rss(ctx)?);
    out.extend_from_slice(b"\"><![CDATA[");
    out.extend(content::the_excerpt_rss(ctx, post)?);
    out.extend_from_slice(b"]]></summary>\n\n\t\t");
    if !wprs_options::get(ctx, "rss_use_excerpt", None)?.to_bool() {
        out.extend_from_slice(b"\t\t\t<content type=\"");
        out.extend_from_slice(html_type_rss(ctx)?);
        out.extend_from_slice(b"\" xml:base=\"");
        out.extend(feed::the_permalink_rss(ctx, post)?);
        out.extend_from_slice(b"\"><![CDATA[");
        out.extend(get_the_content_feed(ctx, post, b"atom")?);
        out.extend_from_slice(b"]]></content>\n\t\t");
    }
    out.extend_from_slice(b"\n\t\t");
    out.extend(feed::atom_enclosure(ctx, post)?);
    if feed::get_comments_number(ctx, post)? != 0 || feed::comments_open(ctx, post)? {
        out.extend_from_slice(b"\t\t\t<link rel=\"replies\" type=\"");
        out.extend(bloginfo_rss(ctx, "html_type")?);
        out.extend_from_slice(b"\" href=\"");
        out.extend(feed::the_permalink_rss(ctx, post)?);
        out.extend_from_slice(b"#comments\" thr:count=\"");
        out.extend_from_slice(feed::get_comments_number(ctx, post)?.to_string().as_bytes());
        out.extend_from_slice(
            b"\" />\n\t\t\t<link rel=\"replies\" type=\"application/atom+xml\" href=\"",
        );
        let url = crate::permalinks::get_post_comments_feed_link_for(ctx, post, b"atom")?;
        out.extend(esc_url(ctx, &url)?);
        out.extend_from_slice(b"\" thr:count=\"");
        out.extend_from_slice(feed::get_comments_number(ctx, post)?.to_string().as_bytes());
        out.extend_from_slice(b"\" />\n\t\t\t<thr:total>");
        out.extend_from_slice(feed::get_comments_number(ctx, post)?.to_string().as_bytes());
        out.extend_from_slice(b"</thr:total>\n\t\t");
    }
    out.extend_from_slice(b"\t</entry>\n\t");
    Ok(out)
}
