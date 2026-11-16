//! Anonymous auth_redirect gate for the covered single-site admin screens.
use crate::{Ctx, login};
use wprs_feeds::Response;
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::Value;

fn text(value: &[u8]) -> Value {
    Value::String(value.to_vec())
}

pub fn serve(ctx: &mut Ctx, path: &str) -> Result<Option<Response>, String> {
    if !matches!(
        path,
        "/wp-admin/"
            | "/wp-admin/index.php"
            | "/wp-admin/edit.php"
            | "/wp-admin/post.php"
            | "/wp-admin/profile.php"
            | "/wp-admin/options-general.php"
    ) {
        return Ok(None);
    }
    if ctx.method != "GET" {
        return Ok(None);
    }
    if let Some(constant) = ctx.unported_login_constant {
        return Err(format!("admin auth redirect with {constant}"));
    }
    if ctx
        .cookies
        .iter()
        .any(|(name, _)| name.starts_with(b"wordpress_") && name != b"wordpress_test_cookie")
    {
        return Err(
            "admin auth-cookie validation and authenticated screens are not implemented".into(),
        );
    }
    if wprs_options::get(ctx, "db_upgraded", None)
        .map_err(|e| e.to_string())?
        .to_bool()
    {
        return Err("admin bootstrap after a database upgrade".into());
    }
    if ctx.hooks().has("nocache_headers", None, None).to_bool() {
        return Err("admin nocache_headers filter".into());
    }
    match wprs_options::get(ctx, "siteurl", None).map_err(|e| e.to_string())? {
        Value::String(url) if url.starts_with(b"http://") => (),
        _ => return Err("admin redirect for HTTPS or non-string site URLs".into()),
    };
    let headers = vec![
        ("Content-Type".into(), "text/html; charset=UTF-8".into()),
        ("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()),
        (
            "Cache-Control".into(),
            "no-cache, must-revalidate, max-age=0, no-store, private".into(),
        ),
    ];
    let host = ctx.request_host.clone();
    let uri = ctx.request_uri.clone();
    let secure = apply_filters(ctx, "secure_auth_redirect", Value::Bool(false), &[]).to_bool();
    if secure {
        return login::redirect(
            ctx,
            headers,
            [b"https://".as_slice(), &host, &uri].concat(),
            302,
        )
        .map(Some);
    }
    let scheme = apply_filters(ctx, "auth_redirect_scheme", text(b""), &[]);
    if !matches!(scheme,Value::String(ref scheme) if scheme.is_empty() || scheme == b"auth") {
        return Err("admin auth_redirect_scheme override".into());
    }
    let redirect = [b"http://".as_slice(), &host, &uri].concat();
    let redirect = login::set_url_scheme(ctx, &redirect, None)?;
    let mut url = login::site_url(ctx, "wp-login.php", Some("login"))?;
    url = wprs_formatting::query_arg::add_query_arg(
        ctx,
        &[
            (
                b"redirect_to".to_vec(),
                text(&wprs_formatting::query_arg::urlencode(&redirect)),
            ),
            (b"reauth".to_vec(), text(b"1")),
        ],
        &url,
    )
    .map_err(|e| e.0.to_string())?;
    let url = match apply_filters(
        ctx,
        "login_url",
        text(&url),
        &[text(&redirect), Value::Bool(true)],
    ) {
        Value::String(url) => url,
        _ => return Err("non-string login_url result".into()),
    };
    login::redirect(ctx, headers, url, 302).map(Some)
}
