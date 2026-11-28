//! `xmlrpc.php`: RSD discovery (`?rsd`), non-POST 405 refusal, and XML-RPC
//! request dispatch through [`server::WpXmlrpcServer`] (`class-wp-xmlrpc-server.php`)
//! and [`ixr_server`] (`wp-includes/IXR/class-IXR-server.php`).

mod comments;
mod ixr_server;
mod legacy;
mod media;
mod options;
mod pingback;
mod posts;
mod server;
mod terms;
mod types;
mod users;

use crate::{Ctx, login};
use wprs_feeds::Response;
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::{Key, Value};

type Result<T> = std::result::Result<T, String>;

fn text(value: &[u8]) -> Value {
    Value::String(value.to_vec())
}

fn string(value: Value, what: &str) -> Result<Vec<u8>> {
    match value {
        Value::String(v) => Ok(v),
        Value::Null | Value::Bool(false) => Ok(Vec::new()),
        _ => Err(format!("non-string {what} filter results")),
    }
}

pub fn serve(ctx: &mut Ctx, query: &str) -> Result<Option<Response>> {
    // xmlrpc.php: `$_COOKIE = array();` discards cookies before bootstrap.
    ctx.cookies.clear();
    ctx.current_user = 0;

    let Some(get) = wprs_php::functions::parse_str(query.as_bytes()) else {
        return Ok(None);
    };
    if get.get(&Key::from_bytes(b"rsd".to_vec())).is_some() {
        return rsd(ctx).map(Some);
    }
    for hook in ["wp_xmlrpc_server_class", "xmlrpc_methods", "status_header"] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return Err(format!("{hook} callbacks"));
        }
    }
    if ctx.method != "POST" {
        // IXR_Server::serve(): status_header( 405 ); header( 'Allow: POST' );
        // header( 'Content-Type: text/plain' ), to which PHP appends its default_charset.
        return Ok(Some(Response {
            status: 405,
            headers: vec![
                ("Allow".into(), "POST".into()),
                ("Content-Type".into(), "text/plain;charset=UTF-8".into()),
            ],
            body: b"XML-RPC server accepts POST requests only.".to_vec(),
        }));
    }

    let raw_body = ctx.rest_body.0.clone();
    server::serve_post(ctx, &raw_body).map(Some)
}

/// The `?rsd` branch of xmlrpc.php with rest_output_rsd on xmlrpc_rsd_apis.
fn rsd(ctx: &mut Ctx) -> Result<Response> {
    if ctx.hooks().has("xmlrpc_rsd_apis", None, None).to_bool() {
        return Err("xmlrpc_rsd_apis callbacks".into());
    }
    let charset = string(
        wprs_options::get(ctx, "blog_charset", None).map_err(|e| e.to_string())?,
        "blog_charset",
    )?;
    // bloginfo_rss( 'url' ): home_url(), strip_tags/convert_chars (no-ops on
    // a plain URL), then get_bloginfo_rss and bloginfo_rss.
    let home = login::home_url(ctx, "")?;
    if home.iter().any(|b| matches!(b, b'<' | b'>' | b'&')) {
        return Err("RSD home URLs needing tag stripping or character conversion".into());
    }
    let home = string(
        apply_filters(ctx, "get_bloginfo_rss", text(&home), &[text(b"url")]),
        "get_bloginfo_rss",
    )?;
    let home = string(
        apply_filters(ctx, "bloginfo_rss", text(&home), &[text(b"url")]),
        "bloginfo_rss",
    )?;
    let api = login::site_url(ctx, "xmlrpc.php", Some("rpc"))?;
    let rest = match wprs_feeds::links::rest_link_header(ctx).map_err(|e| e.to_string())? {
        // rest_output_rsd prints esc_url( get_rest_url() ).
        Some((_, value)) => {
            let url = value
                .strip_prefix('<')
                .and_then(|v| v.split_once('>'))
                .map(|(url, _)| url.to_string())
                .ok_or("REST discovery link")?;
            Some(wprs_feeds::content::esc_url(ctx, url.as_bytes()).map_err(|e| e.to_string())?)
        }
        None => None,
    };
    let charset_text = String::from_utf8_lossy(&charset).into_owned();
    let mut body = format!("<?xml version=\"1.0\" encoding=\"{charset_text}\"?>").into_bytes();
    body.extend(b"<rsd version=\"1.0\" xmlns=\"http://archipelago.phrasewise.com/rsd\">\n\t<service>\n\t\t<engineName>WordPress</engineName>\n\t\t<engineLink>https://wordpress.org/</engineLink>\n\t\t<homePageLink>");
    body.extend(&home);
    body.extend(b"</homePageLink>\n\t\t<apis>\n");
    for name in ["WordPress", "Movable Type", "MetaWeblog", "Blogger"] {
        let preferred = if name == "WordPress" { "true" } else { "false" };
        body.extend(
            format!("\t\t\t<api name=\"{name}\" blogID=\"1\" preferred=\"{preferred}\" apiLink=\"")
                .as_bytes(),
        );
        body.extend(&api);
        body.extend(b"\" />\n");
    }
    body.extend(b"\t\t\t");
    if let Some(rest) = rest {
        body.extend(b"\t<api name=\"WP-API\" blogID=\"1\" preferred=\"false\" apiLink=\"");
        body.extend(&rest);
        body.extend(b"\" />\n\t\t\t");
    }
    body.extend(b"</apis>\n\t</service>\n</rsd>\n\t");
    Ok(Response {
        status: 200,
        headers: vec![(
            "Content-Type".into(),
            format!("text/xml; charset={charset_text}"),
        )],
        body,
    })
}

/// `xmlrpc.php::logIO( $io, $msg )` (deprecated since 3.4.0).
///
/// Fires `deprecated_function_run` via `_deprecated_function` and, when
/// `xmlrpc_logging` is enabled, returns the formatted log line (`"{io} - {msg}"`)
/// that PHP passes to `error_log()`.
#[allow(dead_code)]
pub fn log_io(ctx: &mut Ctx, io: &[u8], msg: &[u8], xmlrpc_logging: bool) -> Option<Vec<u8>> {
    wprs_hooks::deprecated_function(ctx, b"logIO", b"3.4.0", b"error_log()", false);
    if xmlrpc_logging {
        let mut line = Vec::with_capacity(io.len() + 3 + msg.len());
        line.extend_from_slice(io);
        line.extend_from_slice(b" - ");
        line.extend_from_slice(msg);
        Some(line)
    } else {
        None
    }
}
