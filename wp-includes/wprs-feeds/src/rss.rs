//! wp-includes/feed-rss.php: the RSS 0.92 posts feed template.
use crate::content::{self, get_the_title_rss};
use crate::feed::{self, bloginfo_rss};
use crate::{FeedContext, FeedError};
use wprs_query::wp_query::WpQuery;

pub fn render<C: FeedContext>(
    ctx: &mut C,
    query: &WpQuery,
    charset: &[u8],
    comment_dates: &[Vec<u8>],
) -> Result<Vec<u8>, FeedError> {
    feed::require_unhooked(ctx, &["rss_head", "rss_item"])?;
    let mut out = [
        b"<?xml version=\"1.0\" encoding=\"".as_slice(),
        charset,
        b"\"?>",
    ]
    .concat();
    out.extend_from_slice(b"<rss version=\"0.92\">\n<channel>\n\t<title>");
    out.extend(crate::rss2::wp_title_rss(ctx, query)?);
    out.extend_from_slice(b"</title>\n\t<link>");
    out.extend(bloginfo_rss(ctx, "url")?);
    out.extend_from_slice(b"</link>\n\t<description>");
    out.extend(bloginfo_rss(ctx, "description")?);
    out.extend_from_slice(b"</description>\n\t<lastBuildDate>");
    out.extend(feed::get_feed_build_date(
        ctx,
        query,
        comment_dates,
        "D, d M Y H:i:s +0000",
    )?);
    out.extend_from_slice(
        b"</lastBuildDate>\n\t<docs>http://backend.userland.com/rss092</docs>\n\t<language>",
    );
    out.extend(bloginfo_rss(ctx, "language")?);
    out.extend_from_slice(b"</language>\n\t");
    // rss_head: the_generator() with the 'comment' type.
    out.extend(feed::the_generator(ctx, "comment")?);
    out.push(b'\n');
    // while ( have_posts() ) : the_post();
    for post in &query.posts {
        ctx.feed_state().post = Some(post.clone());
        content::setup_postdata(ctx, query, post);
        out.extend_from_slice(b"\t<item>\n\t\t<title>");
        out.extend(get_the_title_rss(ctx, post)?);
        out.extend_from_slice(b"</title>\n\t\t<description><![CDATA[");
        out.extend(content::the_excerpt_rss(ctx, post)?);
        out.extend_from_slice(b"]]></description>\n\t\t<link>");
        out.extend(feed::the_permalink_rss(ctx, post)?);
        out.extend_from_slice(b"</link>\n\t\t\t</item>\n");
    }
    out.extend_from_slice(b"</channel>\n</rss>\n");
    Ok(out)
}
