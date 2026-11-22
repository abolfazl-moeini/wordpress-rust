//! WP_oEmbed_Controller's embed endpoint and the proxy's local URL shortcut.
//! Both use get_oembed_response_data with the default rich response filter.
//!
//! Local resolution supports plain-permalink URLs and public posts and pages
//! without a featured image.
use crate::{
    Outcome, RestContext, RestError, RestErrorResponse, RestResponse, assoc, require_unhooked,
    text, unsupported,
};
use wprs_feeds::content;
use wprs_php::{Key, PhpArray, Value};

pub(crate) const EMBED: &str = "/oembed/1.0/embed";
pub(crate) const PROXY: &str = "/oembed/1.0/proxy";

fn get<'a>(args: &'a PhpArray, name: &str) -> Option<&'a Value> {
    args.get(&Key::from_bytes(name.as_bytes().to_vec()))
}

pub(crate) fn missing_proxy_url(args: &PhpArray) -> bool {
    matches!(get(args, "url"), None | Some(Value::Null))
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

/// The default rich response of get_oembed_response_data().
pub struct ResponseData {
    pub blogname: Vec<u8>,
    pub home: Vec<u8>,
    pub author_name: Vec<u8>,
    pub author_url: Vec<u8>,
    pub title: Vec<u8>,
    pub width: i64,
    pub height: i64,
    pub html: Vec<u8>,
}

/// get_oembed_response_data_for_url( $url, array( 'width' => $width ) ):
/// None where it returns false (no local post, or one that is not publicly
/// viewable).
pub fn response_data_for_url<C: RestContext>(
    ctx: &mut C,
    url: &[u8],
    width: i64,
) -> Result<Option<ResponseData>, RestError> {
    for hook in [
        "oembed_request_post_id",
        "oembed_min_max_width",
        "oembed_response_data",
        "is_post_embeddable",
        "embed_html",
        "post_embed_url",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let post_id = url_to_postid(ctx, url)?;
    let Some(post) = crate::posts::get_post(ctx, post_id)? else {
        return Ok(None);
    };
    // is_post_publicly_viewable() and is_post_embeddable().
    let post_type = content::field(&post, "post_type");
    if !matches!(post_type.as_slice(), b"post" | b"page") {
        return unsupported("oEmbed data of other post types");
    }
    if content::field(&post, "post_status") != b"publish" {
        return Ok(None);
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
    let width = width.abs().clamp(200, 600);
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
    Ok(Some(ResponseData {
        blogname,
        home,
        author_name,
        author_url,
        title,
        width,
        height,
        html,
    }))
}

fn local_response<C: RestContext + 'static>(ctx: &mut C, args: &PhpArray, proxy: bool) -> Outcome {
    for hook in ["oembed_default_width", "rest_pre_serve_request"] {
        require_unhooked(ctx, hook)?;
    }
    let mut url = match get(args, "url") {
        Some(Value::String(url)) => url.clone(),
        _ => return unsupported("non-string oEmbed URLs"),
    };
    if proxy {
        let sanitized = wprs_formatting::url::sanitize_url(ctx, Value::String(url), Value::Null)
            .map_err(|error| RestError::Unsupported(error.to_string()))?;
        url = crate::string_of(sanitized, "oEmbed proxy URL")?;
    }
    // maxwidth: absint, default apply_filters( 'oembed_default_width', 600 ).
    let width = match get(args, "maxwidth") {
        Some(v) => wprs_php::absint(v).to_int(),
        None => 600,
    };
    let Some(data) = response_data_for_url(ctx, &url, width)? else {
        if proxy {
            // The proxy falls through to provider lookup when the URL does
            // not yield local embed data.
            return unsupported("oEmbed proxy provider lookup and discovery");
        }
        return Ok(Err(RestErrorResponse {
            code: "oembed_invalid_url",
            message: "Not Found",
            status: 404,
        }));
    };
    Ok(Ok(RestResponse::new(assoc(vec![
        ("version", text(b"1.0")),
        ("provider_name", text(&data.blogname)),
        ("provider_url", text(&data.home)),
        ("author_name", text(&data.author_name)),
        ("author_url", text(&data.author_url)),
        ("title", text(&data.title)),
        ("type", text(b"rich")),
        ("width", Value::Int(data.width)),
        ("height", Value::Int(data.height)),
        ("html", text(&data.html)),
    ]))))
}

/// esc_html() and then SimpleXMLElement::addChild()'s text: the escaped
/// value's predefined and numeric entities are decoded into the text node,
/// which asXML() escapes again (`&`, `<`, `>`).
fn xml_text<C: RestContext>(ctx: &mut C, value: &[u8]) -> Result<Vec<u8>, RestError> {
    let escaped = match wprs_formatting::escaping::esc_html(ctx, value) {
        Ok(Value::String(s)) => s,
        Ok(_) => return unsupported("non-string esc_html"),
        Err(e) => return unsupported(e.to_string()),
    };
    let mut decoded = Vec::new();
    let mut i = 0;
    while i < escaped.len() {
        if escaped[i] == b'&'
            && let Some(end) = escaped[i..].iter().position(|b| *b == b';')
        {
            let entity = &escaped[i + 1..i + end];
            let ch = match entity {
                b"amp" => Some('&'),
                b"lt" => Some('<'),
                b"gt" => Some('>'),
                b"quot" => Some('"'),
                b"apos" => Some('\''),
                _ if entity.first() == Some(&b'#') => {
                    let digits = std::str::from_utf8(&entity[1..]).unwrap_or("");
                    let code = match digits.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => digits.parse::<u32>().ok(),
                    };
                    code.and_then(char::from_u32)
                }
                _ => return unsupported("oEmbed XML values with named HTML entities"),
            };
            if let Some(ch) = ch {
                let mut buf = [0u8; 4];
                decoded.extend(ch.encode_utf8(&mut buf).as_bytes());
                i += end + 1;
                continue;
            }
        }
        decoded.push(escaped[i]);
        i += 1;
    }
    let mut out = Vec::new();
    for b in decoded {
        match b {
            b'&' => out.extend(b"&amp;"),
            b'<' => out.extend(b"&lt;"),
            b'>' => out.extend(b"&gt;"),
            other => out.push(other),
        }
    }
    Ok(out)
}

fn xml_children<C: RestContext>(
    ctx: &mut C,
    data: &PhpArray,
    out: &mut Vec<u8>,
) -> Result<(), RestError> {
    for (key, value) in data.iter() {
        let name = match key {
            Key::Int(_) => b"oembed".to_vec(),
            Key::String(s) if Value::String(s.clone()).numeric_value().is_some() => {
                b"oembed".to_vec()
            }
            Key::String(s) => s.clone(),
        };
        if !name
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
        {
            return unsupported("oEmbed XML element names");
        }
        out.push(b'<');
        out.extend(&name);
        match value {
            Value::Array(items) => {
                out.push(b'>');
                xml_children(ctx, items, out)?;
            }
            other => {
                let text_value = match other {
                    Value::String(s) => s.clone(),
                    Value::Int(n) => n.to_string().into_bytes(),
                    Value::Bool(true) => b"1".to_vec(),
                    Value::Bool(false) | Value::Null => Vec::new(),
                    _ => return unsupported("oEmbed XML values of other types"),
                };
                let text_value = xml_text(ctx, &text_value)?;
                if text_value.is_empty() {
                    out.extend(b"/>");
                    continue;
                }
                out.push(b'>');
                out.extend(text_value);
            }
        }
        out.extend(b"</");
        out.extend(&name);
        out.push(b'>');
    }
    Ok(())
}

/// _oembed_create_xml( $data ): SimpleXMLElement's asXML() output.
pub(crate) fn create_xml<C: RestContext>(ctx: &mut C, data: &Value) -> Result<Vec<u8>, RestError> {
    let Value::Array(data) = data else {
        return unsupported("oEmbed XML for non-array data");
    };
    if data.is_empty() {
        return unsupported("oEmbed XML for empty data (501)");
    }
    let mut out = b"<?xml version=\"1.0\"?>\n<oembed>".to_vec();
    xml_children(ctx, data, &mut out)?;
    out.extend(b"</oembed>\n");
    Ok(out)
}

/// This module's REST handlers (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<crate::handlers::Handler<C>> {
    use crate::handlers::{Handler, READABLE};
    vec![
        Handler::new(EMBED, READABLE, |ctx, c| local_response(ctx, c.args, false)),
        // get_oembed_response_data_for_url returns JSON data even for format=xml.
        Handler::new(PROXY, READABLE, |ctx, c| local_response(ctx, c.args, true)),
    ]
}

/// The argument check of each endpoint: `url` is required.
pub(crate) fn validators<C: RestContext>() -> Vec<crate::handlers::Validator<C>> {
    use crate::handlers::{READABLE, Validator, missing_params_response};
    vec![
        Validator::new(EMBED, READABLE, |_, v| {
            Ok(get(v.args, "url")
                .is_none()
                .then(|| missing_params_response(&["url"])))
        }),
        Validator::new(PROXY, READABLE, |_, v| {
            Ok(missing_proxy_url(v.args).then(|| missing_params_response(&["url"])))
        }),
    ]
}

/// The permission_callback of each endpoint.
pub(crate) fn permissions<C: RestContext>() -> Vec<crate::handlers::Permission<C>> {
    use crate::handlers::{Permission, READABLE};
    vec![
        // WP_oEmbed_Controller: permission_callback __return_true.
        Permission::new(EMBED, READABLE, |_, _| Ok(Ok(()))),
        Permission::new(PROXY, READABLE, |ctx, _| {
            if crate::can(ctx, b"edit_posts", &[])? {
                return Ok(Ok(()));
            }
            Ok(Err(RestErrorResponse {
                code: "rest_forbidden",
                message: "Sorry, you are not allowed to make proxied oEmbed requests.",
                status: crate::auth_required_code(ctx),
            }))
        }),
    ]
}
