//! WP_oEmbed_Controller::get_item: GET /oembed/1.0/embed returns the
//! oEmbed data of one of this site's posts (get_oembed_response_data with
//! the default get_oembed_response_data_rich filter).
//!
//! The JSON format, plain-permalink URLs (url_to_postid's p/page_id/
//! attachment_id query) and posts and pages without a featured image are
//! ported; the XML format, pretty permalinks and the filters below refuse.
use crate::{
    Outcome, RestContext, RestError, RestErrorResponse, RestResponse, assoc, require_unhooked,
    text, unsupported,
};
use wprs_feeds::content;
use wprs_php::{Key, PhpArray, Value};

pub(crate) const EMBED: &str = "/oembed/1.0/embed";

fn get<'a>(args: &'a PhpArray, name: &str) -> Option<&'a Value> {
    args.get(&Key::from_bytes(name.as_bytes().to_vec()))
}

fn host(url: &[u8]) -> Option<Vec<u8>> {
    let rest = url.split(|b| *b == b'/').nth(2)?;
    let host = rest.split(|b| *b == b':').next()?.to_ascii_lowercase();
    // url_to_postid() compares hosts without a leading "www.".
    Some(
        host.strip_prefix(b"www.")
            .map(<[u8]>::to_vec)
            .unwrap_or(host),
    )
}

/// url_to_postid( $url ) with plain permalinks.
fn url_to_postid<C: RestContext>(ctx: &mut C, url: &[u8]) -> Result<i64, RestError> {
    require_unhooked(ctx, "url_to_postid")?;
    let home = crate::string_of(wprs_options::get(ctx, "home", None)?, "home")?;
    if let Some(url_host) = host(url)
        && Some(url_host) != host(&home)
    {
        return Ok(0);
    }
    if let Some(groups) = wprs_php::pcre::preg_match(b"#[?&](p|page_id|attachment_id)=(\\d+)#", url)
        .map_err(|e| RestError::Unsupported(e.to_string()))?
        && let Some((a, b)) = groups.get(2).copied().flatten()
    {
        let id = Value::String(url[a..b].to_vec()).to_int().abs();
        if id != 0 {
            return Ok(id);
        }
    }
    if !wprs_options::get(ctx, "permalink_structure", None)?.to_bool() {
        // Without rewrite rules nothing else matches.
        return Ok(0);
    }
    unsupported("url_to_postid with pretty permalinks")
}

pub(crate) fn get_item<C: RestContext + 'static>(ctx: &mut C, args: &PhpArray) -> Outcome {
    for hook in [
        "oembed_request_post_id",
        "oembed_min_max_width",
        "oembed_response_data",
        "oembed_default_width",
        "is_post_embeddable",
        "embed_html",
        "post_embed_url",
        "rest_pre_serve_request",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let url = match get(args, "url") {
        Some(Value::String(url)) => url.clone(),
        _ => return unsupported("non-string oEmbed URLs"),
    };
    if matches!(get(args, "format"), Some(Value::String(f)) if f == b"xml") {
        return unsupported("the oEmbed XML format");
    }
    // maxwidth: absint, default apply_filters( 'oembed_default_width', 600 ).
    let width = match get(args, "maxwidth") {
        Some(v) => v.to_int().abs(),
        None => 600,
    };
    let not_found = || {
        Ok(Err(RestErrorResponse {
            code: "oembed_invalid_url",
            message: "Not Found",
            status: 404,
        }))
    };
    let post_id = url_to_postid(ctx, &url)?;
    let Some(post) = crate::posts::get_post(ctx, post_id)? else {
        return not_found();
    };
    // is_post_publicly_viewable() and is_post_embeddable().
    let post_type = content::field(&post, "post_type");
    if !matches!(post_type.as_slice(), b"post" | b"page") {
        return unsupported("oEmbed data of other post types");
    }
    if content::field(&post, "post_status") != b"publish" {
        return not_found();
    }
    if !content::field(&post, "post_password").is_empty() {
        return unsupported("oEmbed data of protected posts");
    }
    let prefix = ctx.table_prefix();
    if !ctx
        .query_column(&format!(
            "SELECT meta_id FROM {prefix}postmeta WHERE post_id = {post_id} AND meta_key = '_thumbnail_id' LIMIT 1"
        ))?
        .is_empty()
    {
        return unsupported("oEmbed thumbnails");
    }
    let width = width.clamp(200, 600);
    let height = ((width as f64 / 16.0 * 9.0).ceil() as i64).max(200);
    let blogname = crate::string_of(wprs_options::get(ctx, "blogname", None)?, "blogname")?;
    let home = crate::string_of(wprs_options::get(ctx, "home", None)?, "home")?;
    let title = content::get_the_title(ctx, &post)?;
    let author_id = Value::String(content::field(&post, "post_author")).to_int();
    // get_userdata( $post->post_author ).
    let users = ctx.query_rows(&format!(
        "SELECT display_name, user_nicename FROM {prefix}users WHERE ID = {author_id}"
    ))?;
    let (author_name, author_url) = match users.into_iter().next() {
        Some(user) => {
            let nicename = content::field(&user, "user_nicename");
            let url = wprs_feeds::permalinks::get_author_posts_url(ctx, author_id, &nicename)?;
            (content::field(&user, "display_name"), url)
        }
        None => (blogname.clone(), home.clone()),
    };
    let html = wprs_theme::page::post_embed_html_for(ctx, &post, width, height)
        .map_err(|e| RestError::Unsupported(e.to_string()))?;
    Ok(Ok(RestResponse::new(assoc(vec![
        ("version", text(b"1.0")),
        ("provider_name", text(&blogname)),
        ("provider_url", text(&home)),
        ("author_name", text(&author_name)),
        ("author_url", text(&author_url)),
        ("title", text(&title)),
        ("type", text(b"rich")),
        ("width", Value::Int(width)),
        ("height", Value::Int(height)),
        ("html", text(&html)),
    ]))))
}
