//! wp-includes/feed-rdf.php: the RSS 1.0 (RDF) posts feed template.
use crate::content::{self, get_the_content_feed, get_the_title_rss};
use crate::feed::{self, bloginfo_rss};
use crate::{FeedContext, FeedError};
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::wp_query::WpQuery;

fn filtered<C: FeedContext>(ctx: &mut C, hook: &str, value: &[u8]) -> Result<Vec<u8>, FeedError> {
    let out = apply_filters(ctx, hook, Value::String(value.to_vec()), &[]);
    if let Some(error) = ctx.feed_state().error.take() {
        return Err(error);
    }
    Ok(match out {
        Value::String(s) => s,
        Value::Int(n) => n.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        _ => Vec::new(),
    })
}

pub fn render<C: FeedContext>(
    ctx: &mut C,
    query: &WpQuery,
    charset: &[u8],
    comment_dates: &[Vec<u8>],
) -> Result<Vec<u8>, FeedError> {
    feed::require_unhooked(ctx, &["rss_tag_pre", "rdf_ns", "rdf_header", "rdf_item"])?;
    let mut out = [
        b"<?xml version=\"1.0\" encoding=\"".as_slice(),
        charset,
        b"\"?>",
    ]
    .concat();
    out.extend_from_slice(b"<rdf:RDF\n\txmlns=\"http://purl.org/rss/1.0/\"\n\txmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"\n\txmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\txmlns:sy=\"http://purl.org/rss/1.0/modules/syndication/\"\n\txmlns:admin=\"http://webns.net/mvcb/\"\n\txmlns:content=\"http://purl.org/rss/1.0/modules/content/\"\n\t>\n<channel rdf:about=\"");
    out.extend(bloginfo_rss(ctx, "url")?);
    out.extend_from_slice(b"\">\n\t<title>");
    out.extend(crate::rss2::wp_title_rss(ctx, query)?);
    out.extend_from_slice(b"</title>\n\t<link>");
    out.extend(bloginfo_rss(ctx, "url")?);
    out.extend_from_slice(b"</link>\n\t<description>");
    out.extend(bloginfo_rss(ctx, "description")?);
    out.extend_from_slice(b"</description>\n\t<dc:date>");
    out.extend(feed::get_feed_build_date(
        ctx,
        query,
        comment_dates,
        "Y-m-d\\TH:i:s\\Z",
    )?);
    out.extend_from_slice(b"\t</dc:date>\n\t<sy:updatePeriod>\n\t");
    out.extend(filtered(ctx, "rss_update_period", b"hourly")?);
    out.extend_from_slice(b"\t</sy:updatePeriod>\n\t<sy:updateFrequency>\n\t");
    out.extend(filtered(ctx, "rss_update_frequency", b"1")?);
    out.extend_from_slice(
        b"\t</sy:updateFrequency>\n\t<sy:updateBase>2000-01-01T12:00+00:00</sy:updateBase>\n\t",
    );
    // rdf_header: the_generator() with the 'rdf' type.
    out.extend(feed::the_generator(ctx, "rdf")?);
    out.extend_from_slice(b"\t<items>\n\t\t<rdf:Seq>\n\t\t");
    // while ( have_posts() ) : the_post();
    for post in &query.posts {
        ctx.feed_state().post = Some(post.clone());
        content::setup_postdata(ctx, query, post);
        out.extend_from_slice(b"\t\t\t<rdf:li rdf:resource=\"");
        out.extend(feed::the_permalink_rss(ctx, post)?);
        out.extend_from_slice(b"\"/>\n\t\t");
    }
    out.extend_from_slice(b"\t\t</rdf:Seq>\n\t</items>\n</channel>\n");
    // rewind_posts(); while ( have_posts() ) : the_post();
    for post in &query.posts {
        ctx.feed_state().post = Some(post.clone());
        content::setup_postdata(ctx, query, post);
        out.extend_from_slice(b"<item rdf:about=\"");
        out.extend(feed::the_permalink_rss(ctx, post)?);
        out.extend_from_slice(b"\">\n\t<title>");
        out.extend(get_the_title_rss(ctx, post)?);
        out.extend_from_slice(b"</title>\n\t<link>");
        out.extend(feed::the_permalink_rss(ctx, post)?);
        out.extend_from_slice(b"</link>\n\n\t<dc:creator><![CDATA[");
        out.extend(feed::the_author(ctx, post)?);
        out.extend_from_slice(b"]]></dc:creator>\n\t<dc:date>");
        let gmt = content::field(post, "post_date_gmt");
        if gmt == b"0000-00-00 00:00:00" {
            return Err(FeedError::Unsupported(
                "mysql2date of zero GMT post dates".into(),
            ));
        }
        out.extend(feed::mysql2date("Y-m-d\\TH:i:s\\Z", &gmt)?);
        out.extend_from_slice(b"</dc:date>\n\t");
        out.extend(feed::get_the_category_rss(ctx, post, "rdf")?);
        out.extend_from_slice(b"\n\t");
        if wprs_options::get(ctx, "rss_use_excerpt", None)?.to_bool() {
            out.extend_from_slice(b"\t\t<description><![CDATA[");
            out.extend(content::the_excerpt_rss(ctx, post)?);
            out.extend_from_slice(b"]]></description>\n\t");
        } else {
            out.extend_from_slice(b"\t\t<description><![CDATA[");
            out.extend(content::the_excerpt_rss(ctx, post)?);
            out.extend_from_slice(b"]]></description>\n\t\t<content:encoded><![CDATA[");
            out.extend(get_the_content_feed(ctx, post, b"rdf")?);
            out.extend_from_slice(b"]]></content:encoded>\n\t");
        }
        out.extend_from_slice(b"\n\t</item>\n");
    }
    out.extend_from_slice(b"</rdf:RDF>\n");
    Ok(out)
}
