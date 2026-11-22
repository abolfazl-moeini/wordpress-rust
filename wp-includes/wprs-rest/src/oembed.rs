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
use wprs_http_client::oembed::{OEmbedArgs, WpOEmbed};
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

struct LocalOEmbedData {
    provider_name: Vec<u8>,
    provider_url: Vec<u8>,
    author_name: Vec<u8>,
    author_url: Vec<u8>,
    title: Vec<u8>,
    width: i64,
    height: i64,
    html: Vec<u8>,
}

fn local_oembed_data<C: RestContext>(
    ctx: &mut C,
    url: &[u8],
    requested_width: i64,
) -> Result<Option<LocalOEmbedData>, RestError> {
    for hook in [
        "oembed_request_post_id",
        "oembed_min_max_width",
        "oembed_response_data",
        "oembed_default_width",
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
    let width = if requested_width <= 0 {
        600
    } else {
        requested_width
    }
    .clamp(200, 600);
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
    Ok(Some(LocalOEmbedData {
        provider_name: blogname,
        provider_url: home,
        author_name,
        author_url,
        title,
        width,
        height,
        html,
    }))
}

/// `wp_filter_pre_oembed_result( $result, $url, $args )`.
pub fn wp_filter_pre_oembed_result<C: RestContext + wprs_http_client::HttpContext>(
    ctx: &mut C,
    url: &str,
    args: &OEmbedArgs,
) -> Result<Option<String>, RestError> {
    let Some(local) = local_oembed_data(ctx, url.as_bytes(), args.width.unwrap_or(0))? else {
        return Ok(None);
    };
    let mut data = wprs_http_client::oembed::OEmbedData::new();
    data.insert(
        "version".to_string(),
        serde_json::Value::String("1.0".to_string()),
    );
    data.insert(
        "provider_name".to_string(),
        serde_json::Value::String(String::from_utf8_lossy(&local.provider_name).into_owned()),
    );
    data.insert(
        "provider_url".to_string(),
        serde_json::Value::String(String::from_utf8_lossy(&local.provider_url).into_owned()),
    );
    data.insert(
        "author_name".to_string(),
        serde_json::Value::String(String::from_utf8_lossy(&local.author_name).into_owned()),
    );
    data.insert(
        "author_url".to_string(),
        serde_json::Value::String(String::from_utf8_lossy(&local.author_url).into_owned()),
    );
    data.insert(
        "title".to_string(),
        serde_json::Value::String(String::from_utf8_lossy(&local.title).into_owned()),
    );
    data.insert(
        "type".to_string(),
        serde_json::Value::String("rich".to_string()),
    );
    data.insert(
        "width".to_string(),
        serde_json::Value::Number(local.width.into()),
    );
    data.insert(
        "height".to_string(),
        serde_json::Value::Number(local.height.into()),
    );
    data.insert(
        "html".to_string(),
        serde_json::Value::String(String::from_utf8_lossy(&local.html).into_owned()),
    );
    let client = WpOEmbed::new(ctx);
    Ok(client.data2html(ctx, &data, url))
}

fn local_response<C: RestContext + 'static>(ctx: &mut C, args: &PhpArray, proxy: bool) -> Outcome {
    require_unhooked(ctx, "rest_pre_serve_request")?;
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
    let not_found = || {
        if proxy {
            // The proxy falls through to provider lookup when the URL does
            // not yield local embed data.
            return unsupported("oEmbed proxy provider lookup and discovery");
        }
        Ok(Err(RestErrorResponse {
            code: "oembed_invalid_url",
            message: "Not Found",
            status: 404,
        }))
    };
    if proxy {
        let mut cache_args = args.clone();
        cache_args.remove(&Key::from_bytes(b"_wpnonce".to_vec()));
        let serialized = wprs_php::php_serialize(&Value::Array(cache_args))
            .map_err(|e| RestError::Unsupported(e.to_string()))?;
        let cache_key = format!("oembed_{}", wprs_php::functions::md5_hex(&serialized));
        if let Value::Array(cached) = wprs_options::transients::get(ctx, &cache_key)?
            && !cached.is_empty()
        {
            return Ok(Ok(RestResponse::new(Value::Array(cached))));
        }
    }
    let Some(local) = local_oembed_data(ctx, &url, width)? else {
        if proxy {
            return proxy_remote(ctx, args, &url, width);
        }
        return not_found();
    };
    Ok(Ok(RestResponse::new(assoc(vec![
        ("version", text(b"1.0")),
        ("provider_name", text(&local.provider_name)),
        ("provider_url", text(&local.provider_url)),
        ("author_name", text(&local.author_name)),
        ("author_url", text(&local.author_url)),
        ("title", text(&local.title)),
        ("type", text(b"rich")),
        ("width", Value::Int(local.width)),
        ("height", Value::Int(local.height)),
        ("html", text(&local.html)),
    ]))))
}

fn json_to_php(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else if let Some(f) = n.as_f64() {
                Value::Float(f)
            } else {
                Value::String(n.to_string().into_bytes())
            }
        }
        serde_json::Value::String(s) => Value::String(s.as_bytes().to_vec()),
        serde_json::Value::Array(arr) => {
            let mut out = PhpArray::new();
            for (idx, item) in arr.iter().enumerate() {
                out.insert(Key::Int(idx as i64), json_to_php(item));
            }
            Value::Array(out)
        }
        serde_json::Value::Object(map) => {
            let mut out = PhpArray::new();
            for (k, val) in map {
                out.insert(Key::String(k.as_bytes().to_vec()), json_to_php(val));
            }
            Value::Array(out)
        }
    }
}

fn proxy_remote<C: RestContext + 'static>(
    ctx: &mut C,
    args: &PhpArray,
    url: &[u8],
    width: i64,
) -> Outcome {
    for hook in ["oembed_result", "rest_oembed_ttl"] {
        require_unhooked(ctx, hook)?;
    }
    let url_str = String::from_utf8_lossy(url).into_owned();
    let maxheight = get(args, "maxheight").map(|v| wprs_php::absint(v).to_int());
    let discover = get(args, "discover").map(|v| v.to_bool()).unwrap_or(true);
    let oembed_args = OEmbedArgs {
        width: Some(width),
        height: maxheight,
        discover,
    };
    let client = WpOEmbed::new(ctx);
    let Some(mut data) = client.get_data(ctx, &url_str, &oembed_args) else {
        return Ok(Err(RestErrorResponse {
            code: "oembed_invalid_url",
            message: "Not Found",
            status: 404,
        }));
    };
    let html_val = match client.data2html(ctx, &data, &url_str) {
        Some(h) => serde_json::Value::String(h),
        None => serde_json::Value::Bool(false),
    };
    data.insert("html".to_string(), html_val);

    let mut out = PhpArray::new();
    for (k, v) in &data {
        out.insert(Key::String(k.as_bytes().to_vec()), json_to_php(v));
    }

    let mut cache_args = args.clone();
    cache_args.remove(&Key::from_bytes(b"_wpnonce".to_vec()));
    let serialized = wprs_php::php_serialize(&Value::Array(cache_args))
        .map_err(|e| RestError::Unsupported(e.to_string()))?;
    let cache_key = format!("oembed_{}", wprs_php::functions::md5_hex(&serialized));
    wprs_options::transients::set(
        ctx,
        &cache_key,
        Value::Array(out.clone()),
        &Value::Int(86_400),
    )?;

    Ok(Ok(RestResponse::new(Value::Array(out))))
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
