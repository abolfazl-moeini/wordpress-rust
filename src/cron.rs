//! wp-cron.php: the no-cache headers, the early exit for form posts, then
//! the due events under the `doing_cron` lock (wprs_rest::wp_cron).
use crate::Ctx;
use wprs_feeds::Response;
use wprs_php::{Key, Value};

type Result<T> = std::result::Result<T, String>;

/// microtime( true ) for this request.
fn microtime() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn response() -> Response {
    Response {
        status: 200,
        headers: vec![
            ("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()),
            (
                "Cache-Control".into(),
                "no-cache, must-revalidate, max-age=0".into(),
            ),
            ("Content-Type".into(), "text/html; charset=UTF-8".into()),
        ],
        body: Vec::new(),
    }
}

/// `! empty( $_POST )`: a form body with at least one field.
fn has_post_fields(ctx: &Ctx) -> Result<bool> {
    if ctx.method != "POST" {
        return Ok(false);
    }
    let content_type = ctx
        .rest_body
        .1
        .as_ref()
        .and_then(|v| {
            v.split(|b| *b == b';')
                .next()
                .map(|v| v.trim_ascii().to_ascii_lowercase())
        })
        .unwrap_or_default();
    if content_type == b"application/x-www-form-urlencoded" {
        return Ok(wprs_php::functions::parse_str(&ctx.rest_body.0)
            .is_none_or(|fields| !fields.is_empty()));
    }
    if content_type.starts_with(b"multipart/form-data") {
        return Err("wp-cron.php behavior is not implemented: multipart bodies".into());
    }
    Ok(false)
}

pub fn serve(ctx: &mut Ctx, query: &str) -> Result<Option<Response>> {
    if has_post_fields(ctx)? {
        return Ok(Some(response()));
    }
    let Some(get) = wprs_php::functions::parse_str(query.as_bytes()) else {
        return Err("wp-cron.php behavior is not implemented: array query arguments".into());
    };
    let doing = get
        .get(&Key::from_bytes(b"doing_wp_cron".to_vec()))
        .cloned();
    if matches!(doing, Some(Value::Array(_))) {
        return Err("wp-cron.php behavior is not implemented: an array doing_wp_cron".into());
    }
    wprs_rest::wp_cron(ctx, doing.as_ref(), microtime()).map_err(|e| e.to_string())?;
    Ok(Some(response()))
}
