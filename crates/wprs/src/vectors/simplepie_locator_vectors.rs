//! wprs: auto-vector

use serde_json::{Value, json};
use std::path::Path;
use wprs_http_client::simplepie::http::client::FeedResponse;
use wprs_http_client::simplepie::locator;
use wprs_http_client::{CaseInsensitiveHeaders, HttpResponse, ResponseStatus};

pub const NAMES: &[&str] = &["SimplePie\\Locator::is_feed"];

pub fn replay(_: &str, input: Value) -> Result<Value, Box<dyn std::error::Error>> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../harness/php");
    let fixture = directory.join("simplepie-locator-golden.php");
    let uri = match input["uri"].as_str() {
        Some("remote") => "http://127.0.0.1/feed".to_owned(),
        Some("file") => fixture.to_string_lossy().into_owned(),
        Some("directory") => directory.to_string_lossy().into_owned(),
        Some("missing") => fixture.join("missing").to_string_lossy().into_owned(),
        _ => return Err("expected fixture URI".into()),
    };
    let mut headers = CaseInsensitiveHeaders::default();
    if let Some(mime) = input["content_type"].as_str() {
        headers.insert("content-type", mime.to_owned());
    }
    let body = input["body"].as_str().ok_or("expected response body")?.as_bytes().to_vec();
    let file = FeedResponse {
        http: HttpResponse {
            headers,
            body,
            response: ResponseStatus { code: 200, message: "OK".into() },
            cookies: Vec::new(),
            filename: None,
        },
        permanent_uri: uri.clone(),
        requested_uri: uri,
    };
    Ok(json!({
        "default": locator::is_feed(&file, file.requested_uri.as_bytes(), false),
        "include_html": locator::is_feed(&file, file.requested_uri.as_bytes(), true),
    }))
}
