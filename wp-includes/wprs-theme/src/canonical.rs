//! redirect_canonical's 404 numeric post-ID recovery on plain permalinks.
use crate::ThemeError;
use wprs_feeds::{FeedContext, Response, content};
use wprs_hooks::apply_filters;
use wprs_php::{Key, Value};
use wprs_query::wp_query::{WpQuery, post_field};

fn text(value: &[u8]) -> Value {
    Value::String(value.to_vec())
}
fn string(value: Value) -> Result<Vec<u8>, ThemeError> {
    match value {
        Value::String(s) => Ok(s),
        Value::Bool(false) | Value::Null => Ok(Vec::new()),
        _ => Err(ThemeError::Unsupported(
            "canonical filter string coercion".into(),
        )),
    }
}
pub fn recover_numeric<C: FeedContext>(
    ctx: &mut C,
    main: &WpQuery,
) -> Result<Option<Response>, ThemeError> {
    if !main.flags.is_404 {
        return Ok(None);
    }
    let id = ["p", "page_id", "attachment_id"]
        .iter()
        .filter_map(|name| {
            main.vars
                .get(&Key::from_bytes(name.as_bytes().to_vec()))
                .map(Value::to_int)
        })
        .max()
        .unwrap_or(0);
    if id <= 0 {
        return Ok(None);
    }
    let p = ctx.table_prefix();
    let rows = ctx.query_rows(&format!("SELECT * FROM {p}posts WHERE ID = {id} LIMIT 1"))?;
    let Some(post) = rows.first() else {
        return Ok(None);
    };
    // Anonymous visitors cannot recover private/draft/future URLs.
    if post_field(post, "post_status") != Some(b"publish") {
        return Ok(None);
    }
    if !matches!(post_field(post, "post_type"), Some(b"post" | b"page")) {
        return Err(ThemeError::Unsupported(
            "canonical recovery for other post types".into(),
        ));
    }
    let target = content::get_permalink(ctx, post)?;
    let uri = ctx.request_uri();
    let host = ctx.request_host();
    let requested = [b"http://".as_slice(), &host, &uri].concat();
    if target == requested {
        return Ok(None);
    }
    let query = uri.split(|b| *b == b'?').nth(1).unwrap_or_default();
    let Some(args) = wprs_php::functions::parse_str(query) else {
        return Err(ThemeError::Unsupported(
            "canonical array query arguments".into(),
        ));
    };
    if args.iter().any(|(key, _)| !matches!(key, Key::String(s) if matches!(s.as_slice(), b"p" | b"page_id" | b"attachment_id" | b"pagename" | b"name" | b"post_type"))) {
        return Err(ThemeError::Unsupported("canonical recovery with retained query arguments".into()));
    }
    let filtered = string(apply_filters(
        ctx,
        "redirect_canonical",
        text(&target),
        &[text(&requested)],
    ))?;
    if filtered.is_empty() || filtered == requested {
        return Ok(None);
    }
    if filtered != target {
        return Err(ThemeError::Unsupported(
            "filtered canonical chain check".into(),
        ));
    }
    redirect_response(ctx, main, &target)
}

/// wp_redirect() with status 301 after redirect_canonical chose `target`.
pub fn redirect_response<C: FeedContext>(
    ctx: &mut C,
    main: &WpQuery,
    target: &[u8],
) -> Result<Option<Response>, ThemeError> {
    let location = string(apply_filters(
        ctx,
        "wp_redirect",
        text(target),
        &[Value::Int(301)],
    ))?;
    let status = apply_filters(
        ctx,
        "wp_redirect_status",
        Value::Int(301),
        &[text(&location)],
    )
    .to_int();
    if location.is_empty() || location == b"0" {
        return Ok(None);
    }
    if !(300..400).contains(&status)
        || location != target
        || location.iter().any(|b| matches!(b, b'\r' | b'\n' | 0))
    {
        return Err(ThemeError::Unsupported(
            "filtered redirect sanitization/status".into(),
        ));
    }
    let charset = string(wprs_options::get(ctx, "blog_charset", None)?)?;
    let mime = string(wprs_options::get(ctx, "html_type", None)?)?;
    let mut headers = vec![(
        "Content-Type".into(),
        format!(
            "{}; charset={}",
            String::from_utf8_lossy(&mime),
            String::from_utf8_lossy(&charset)
        ),
    )];
    if main.flags.is_404 {
        headers.push(("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()));
        headers.push((
            "Cache-Control".into(),
            "no-cache, must-revalidate, max-age=0, no-store, private".into(),
        ));
    }
    headers.push((
        "Location".into(),
        String::from_utf8_lossy(&location).into_owned(),
    ));
    if let Value::String(by) = apply_filters(
        ctx,
        "x_redirect_by",
        text(b"WordPress"),
        &[Value::Int(status), text(&location)],
    ) {
        headers.push((
            "X-Redirect-By".into(),
            String::from_utf8_lossy(&by).into_owned(),
        ));
    }
    Ok(Some(Response {
        status: status as u16,
        headers,
        body: Vec::new(),
    }))
}
