//! Disk-backed public assets (SPEC §4.3). Only public file types within the
//! shipped asset directories and uploads are eligible; sources stay private.
use axum::{body::Body, http::StatusCode, response::Response};
use std::{fs, path::Path};

fn mime(extension: &str) -> Option<&'static str> {
    Some(match extension {
        "js" => "application/javascript",
        "css" => "text/css; charset=UTF-8",
        "json" | "map" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/vnd.microsoft.icon",
        "svg" => "image/svg+xml",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "eot" => "application/vnd.ms-fontobject",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "webm" => "video/webm",
        "pdf" => "application/pdf",
        "txt" => "text/plain; charset=UTF-8",
        "vtt" => "text/vtt; charset=UTF-8",
        _ => return None,
    })
}

fn decode(path: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut input = path.as_bytes().iter().copied();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let high = (input.next()? as char).to_digit(16)?;
            let low = (input.next()? as char).to_digit(16)?;
            bytes.push((high * 16 + low) as u8);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

fn namespace(path: &str) -> bool {
    path.starts_with("/wp-includes/")
        || path.starts_with("/wp-content/")
        || ["/wp-admin/js/", "/wp-admin/css/", "/wp-admin/images/"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
}

fn public(path: &str) -> bool {
    [
        "/wp-includes/js/",
        "/wp-includes/css/",
        "/wp-includes/images/",
        "/wp-includes/fonts/",
        "/wp-includes/blocks/",
        "/wp-includes/build/pages/",
        "/wp-includes/build/routes/",
        "/wp-admin/js/",
        "/wp-admin/css/",
        "/wp-admin/images/",
        "/wp-content/uploads/",
        "/wp-content/themes/twentytwentyfive/assets/",
        "/wp-content/themes/twentytwentythree/assets/",
        "/wp-content/themes/twentytwentyfour/assets/",
        "/wp-content/themes/twentytwentyone/assets/",
    ]
    .iter()
    .any(|prefix| path.starts_with(prefix))
        || matches!(
            path,
            "/wp-content/themes/twentytwentyfive/style.css"
                | "/wp-content/themes/twentytwentyfive/screenshot.png"
                | "/wp-content/themes/twentytwentythree/style.css"
                | "/wp-content/themes/twentytwentythree/screenshot.png"
                | "/wp-content/themes/twentytwentyfour/style.css"
                | "/wp-content/themes/twentytwentyfour/screenshot.png"
                | "/wp-content/themes/twentytwentyone/style.css"
                | "/wp-content/themes/twentytwentyone/style-rtl.css"
                | "/wp-content/themes/twentytwentyone/screenshot.png"
        )
        || discovered_extension_asset(path)
}

/// Allow public static assets under discovered plugins (`/wp-content/plugins/<slug>/`)
/// and themes (`/wp-content/themes/<slug>/`), excluding Rust source/build folders.
/// File extension filtering in `mime()` still blocks `.rs`, `.toml`, `.lock`, `.php`, etc.
fn discovered_extension_asset(path: &str) -> bool {
    if let Some(rest) = path.strip_prefix("/wp-content/plugins/")
        && let Some((slug, rel)) = rest.split_once('/')
    {
        return !rel.is_empty()
            && !rel.starts_with("src/")
            && !rel.starts_with("target/")
            && crate::auto_extensions::DISCOVERED_PLUGINS
                .iter()
                .any(|ext| ext.slug == slug);
    }
    if let Some(rest) = path.strip_prefix("/wp-content/themes/")
        && let Some((slug, rel)) = rest.split_once('/')
    {
        return (rel.starts_with("assets/")
            || matches!(
                rel,
                "style.css" | "style-rtl.css" | "screenshot.png" | "block.json"
            ))
            && crate::auto_extensions::DISCOVERED_THEMES
                .iter()
                .any(|ext| ext.slug == slug);
    }
    false
}

fn empty(status: StatusCode) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert("content-length", "0".parse().unwrap());
    response
}

/// `serve` for a server without a front controller (setup-config mode,
/// where WordPress would redirect every other path): a path in the asset
/// namespace that is not a served file answers an empty 404, which is what
/// harness/assets_check.py expects.
pub fn serve_assets_only(
    root: &Path,
    method: &str,
    raw_path: &str,
    query: &str,
    etag: Option<&[u8]>,
) -> Option<Response> {
    match serve(root, method, raw_path, query, etag, None) {
        None if decode(raw_path).is_some_and(|path| namespace(&path)) => {
            Some(empty(StatusCode::NOT_FOUND))
        }
        other => other,
    }
}

enum ParsedRange {
    /// Satisfiable inclusive byte range `(start, end)`.
    Satisfiable(usize, usize),
    /// Syntactically valid range that does not overlap the representation.
    Unsatisfiable,
    /// Not a single byte range (ignore the Range header per RFC 9110 §14.2).
    Ignore,
}

/// Parses a single RFC 9110 byte-range header value (`bytes=start-end`,
/// `bytes=start-`, or `bytes=-suffix`).
fn parse_byte_range(header: &[u8], total: usize) -> ParsedRange {
    let Ok(text) = std::str::from_utf8(header) else {
        return ParsedRange::Ignore;
    };
    let trimmed = text.trim();
    if trimmed.len() < 6 || !trimmed[..6].eq_ignore_ascii_case("bytes=") {
        return ParsedRange::Ignore;
    }
    let spec = trimmed[6..].trim();
    // Multi-range requests fall back to the full 200 response.
    if spec.is_empty() || spec.contains(',') {
        return ParsedRange::Ignore;
    }
    let Some((start_str, end_str)) = spec.split_once('-') else {
        return ParsedRange::Ignore;
    };
    let start_str = start_str.trim();
    let end_str = end_str.trim();
    if start_str.is_empty() {
        let Ok(suffix) = end_str.parse::<usize>() else {
            return ParsedRange::Ignore;
        };
        if total == 0 || suffix == 0 {
            return ParsedRange::Unsatisfiable;
        }
        let start = total.saturating_sub(suffix);
        return ParsedRange::Satisfiable(start, total - 1);
    }
    let Ok(start) = start_str.parse::<usize>() else {
        return ParsedRange::Ignore;
    };
    if end_str.is_empty() {
        if start >= total {
            return ParsedRange::Unsatisfiable;
        }
        return ParsedRange::Satisfiable(start, total - 1);
    }
    let Ok(end) = end_str.parse::<usize>() else {
        return ParsedRange::Ignore;
    };
    if start > end {
        return ParsedRange::Ignore;
    }
    if start >= total {
        return ParsedRange::Unsatisfiable;
    }
    ParsedRange::Satisfiable(start, end.min(total - 1))
}

/// Called on the blocking request pool before any database checkout. Query
/// strings (including WordPress's ver= cache keys) never enter filesystem paths.
pub fn serve(
    root: &Path,
    method: &str,
    raw_path: &str,
    query: &str,
    etag: Option<&[u8]>,
    range: Option<&[u8]>,
) -> Option<Response> {
    let path = match decode(raw_path) {
        Some(path) => path,
        None if namespace(raw_path) => return Some(empty(StatusCode::NOT_FOUND)),
        None => return None,
    };
    if matches!(
        path.as_str(),
        "/wp-admin/load-scripts.php" | "/wp-admin/load-styles.php"
    ) {
        return Some(combined(root, method, &path, query, etag));
    }
    if !namespace(&path) {
        return None;
    }
    let denied = || Some(empty(StatusCode::NOT_FOUND));
    if path.contains(['\\', '\0', ':']) || path[1..].split('/').any(str::is_empty) {
        return denied();
    }
    // A path that is not a file is not served by the web server: its rewrite
    // rules send it to index.php (harness/native-router.php), where WordPress
    // answers a canonical redirect or its 404 page. That covers a missing
    // file, a directory and a dot-segment path such as
    // /wp-content/../wprs.toml. A file that exists but is not public stays an
    // empty 404 here.
    let relative = Path::new(&path[1..]);
    if path[1..].split('/').any(|part| part.starts_with('.')) {
        return None;
    }
    let mut file = root.to_path_buf();
    for component in relative.components() {
        file.push(component);
        match fs::symlink_metadata(&file) {
            Ok(metadata) if !metadata.file_type().is_symlink() => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
            _ => return denied(),
        }
    }
    if !file.is_file() {
        return if file.is_dir() { None } else { denied() };
    }
    if !public(&path) {
        return denied();
    }
    let content_type = match relative
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(|extension| mime(&extension.to_ascii_lowercase()))
    {
        Some(content_type) => content_type,
        None => return denied(),
    };
    if !matches!(method, "GET" | "HEAD") {
        let mut response = empty(StatusCode::METHOD_NOT_ALLOWED);
        response
            .headers_mut()
            .insert("allow", "GET, HEAD".parse().unwrap());
        return Some(response);
    }
    let bytes = match fs::read(&file) {
        Ok(bytes) => bytes,
        Err(_) => return denied(),
    };
    let length = bytes.len();
    if let Some(range_header) = range {
        match parse_byte_range(range_header, length) {
            ParsedRange::Satisfiable(start, end) => {
                let slice_len = end - start + 1;
                let mut response = Response::new(if method == "HEAD" {
                    Body::empty()
                } else {
                    Body::from(bytes[start..=end].to_vec())
                });
                *response.status_mut() = StatusCode::PARTIAL_CONTENT;
                response
                    .headers_mut()
                    .insert("content-type", content_type.parse().unwrap());
                response
                    .headers_mut()
                    .insert("content-length", slice_len.into());
                response.headers_mut().insert(
                    "content-range",
                    format!("bytes {start}-{end}/{length}").parse().unwrap(),
                );
                response
                    .headers_mut()
                    .insert("accept-ranges", "bytes".parse().unwrap());
                response
                    .headers_mut()
                    .insert("x-content-type-options", "nosniff".parse().unwrap());
                return Some(response);
            }
            ParsedRange::Unsatisfiable => {
                let mut response = empty(StatusCode::RANGE_NOT_SATISFIABLE);
                response.headers_mut().insert(
                    "content-range",
                    format!("bytes */{length}").parse().unwrap(),
                );
                response
                    .headers_mut()
                    .insert("accept-ranges", "bytes".parse().unwrap());
                return Some(response);
            }
            ParsedRange::Ignore => {}
        }
    }
    let mut response = Response::new(if method == "HEAD" {
        Body::empty()
    } else {
        Body::from(bytes)
    });
    response
        .headers_mut()
        .insert("content-type", content_type.parse().unwrap());
    response
        .headers_mut()
        .insert("content-length", length.into());
    response
        .headers_mut()
        .insert("accept-ranges", "bytes".parse().unwrap());
    response
        .headers_mut()
        .insert("x-content-type-options", "nosniff".parse().unwrap());
    Some(response)
}

fn registry() -> &'static serde_json::Value {
    static REGISTRY: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(|| {
        serde_json::from_str(wprs_scripts::defaults::ASSET_REGISTRY_JSON)
            .expect("pinned asset registry")
    })
}

fn read_public(root: &Path, path: &str) -> Vec<u8> {
    if !public(path) || path.contains(['\\', '\0', ':']) {
        return Vec::new();
    }
    let mut file = root.to_path_buf();
    for part in path.trim_start_matches('/').split('/') {
        if part.is_empty() || part.starts_with('.') {
            return Vec::new();
        }
        file.push(part);
        if !fs::symlink_metadata(&file).is_ok_and(|m| !m.file_type().is_symlink()) {
            return Vec::new();
        }
    }
    fs::read(file).unwrap_or_default()
}

fn replace_bytes(source: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(source.len());
    let mut rest = source.as_slice();
    while let Some(at) = rest.windows(from.len()).position(|v| v == from) {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(to);
        rest = &rest[at + from.len()..];
    }
    out.extend_from_slice(rest);
    out
}

// The concatenation URLs use load[chunk_0], unlike front-controller scalar
// query arguments. Keep this array parser scoped to the standalone endpoints.
fn loader_query(query: &str) -> (wprs_php::Value, bool) {
    use wprs_php::{Key, PhpArray, Value};
    let mut load = Value::Null;
    let mut rtl = false;
    for pair in query
        .as_bytes()
        .split(|b| *b == b'&')
        .filter(|v| !v.is_empty())
        .take(1000)
    {
        let at = pair.iter().position(|b| *b == b'=').unwrap_or(pair.len());
        let name = wprs_php::functions::urldecode(&pair[..at]);
        let name = name.split(|b| *b == 0).next().unwrap_or_default();
        let name = name.trim_ascii_start();
        let value = wprs_php::functions::urldecode(pair.get(at + 1..).unwrap_or_default());
        if name == b"load" {
            load = Value::String(value);
        } else if let Some(index) = name.strip_prefix(b"load[") {
            let Some(end) = index.iter().position(|b| *b == b']') else {
                continue;
            };
            if !matches!(load, Value::Array(_)) {
                load = Value::Array(PhpArray::new());
            }
            let Value::Array(array) = &mut load else {
                unreachable!()
            };
            let key = if end == 0 {
                let next = array
                    .iter()
                    .filter_map(|(k, _)| match k {
                        Key::Int(i) => Some(*i),
                        _ => None,
                    })
                    .max()
                    .unwrap_or(-1)
                    .saturating_add(1)
                    .max(0);
                Key::Int(next)
            } else {
                Key::from_bytes(index[..end].to_vec())
            };
            let value = if index.get(end + 1) == Some(&b'[') {
                Value::Array(PhpArray::new())
            } else {
                Value::String(value)
            };
            array.insert(key, value);
        } else if name == b"dir" {
            rtl = value == b"rtl";
        } else if name.starts_with(b"dir[") {
            rtl = false;
        }
    }
    (load, rtl)
}

fn combined(
    root: &Path,
    method: &str,
    path: &str,
    query: &str,
    if_none_match: Option<&[u8]>,
) -> Response {
    use wprs_php::{Key, Value};
    let (load, rtl) = loader_query(query);
    let value = |value: &Value| match value {
        Value::String(text) => text.clone(),
        Value::Array(_) => b"Array".to_vec(),
        _ => Vec::new(),
    };
    let mut load = match &load {
        Value::Array(values) => {
            let key = |key: &Key| match key {
                Key::Int(v) => v.to_string().into_bytes(),
                Key::String(v) => v.clone(),
            };
            let mut values: Vec<_> = values.iter().collect();
            values.sort_by(|(a, _), (b, _)| {
                let (a, b) = (key(a), key(b));
                let numeric = |v: &[u8]| {
                    std::str::from_utf8(v)
                        .ok()
                        .and_then(|v| v.trim().parse::<f64>().ok())
                };
                match (numeric(&a), numeric(&b)) {
                    (Some(a), Some(b)) => a.total_cmp(&b),
                    _ => a.cmp(&b),
                }
            });
            values
                .into_iter()
                .flat_map(|(_, v)| value(v))
                .collect::<Vec<u8>>()
        }
        load => value(load),
    };
    load.retain(|v| v.is_ascii_alphanumeric() || b",_-".contains(v));
    let load = String::from_utf8(load).expect("ASCII handles");
    let mut handles = Vec::new();
    for handle in load.split(',') {
        if !handles.contains(&handle) {
            handles.push(handle);
        }
    }
    let styles = path == "/wp-admin/load-styles.php";
    let data = registry();
    let registered = &data[if styles { "styles" } else { "scripts" }];
    let version = data["version"].as_str().unwrap();
    let mut seed = format!("WP:{version};");
    for handle in &handles {
        if let Some(dependency) = registered.get(*handle) {
            let ver = match &dependency["ver"] {
                serde_json::Value::String(ver) => ver.as_str(),
                serde_json::Value::Null => version,
                _ => "",
            };
            seed.push_str(&format!("{handle}:{ver};"));
        }
    }
    let etag = format!("W/\"{}\"", wprs_php::functions::md5_hex(seed.as_bytes()));
    if let Some(header) = if_none_match {
        // stripslashes() in load-*.php, including escaped ETag quotes.
        let mut header = header.iter().copied();
        let mut plain = Vec::new();
        while let Some(byte) = header.next() {
            if byte == b'\\' {
                if let Some(next) = header.next() {
                    plain.push(if next == b'0' { 0 } else { next });
                }
            } else {
                plain.push(byte);
            }
        }
        if plain == etag.as_bytes() {
            let mut response = Response::new(Body::empty());
            *response.status_mut() = StatusCode::NOT_MODIFIED;
            return response;
        }
    }
    let mut out = Vec::new();
    for handle in handles {
        let Some(dependency) = registered.get(handle) else {
            continue;
        };
        let src = match &dependency["src"] {
            serde_json::Value::String(src) => src.clone(),
            serde_json::Value::Bool(true) => "1".into(),
            _ => String::new(),
        };
        if styles && src.is_empty() {
            continue;
        }
        let filename = if styles
            && rtl
            && dependency["extra"]
                .get("rtl")
                .is_some_and(|v| v != false && !v.is_null())
        {
            src.replace(".min.css", "-rtl.min.css")
        } else {
            src.to_owned()
        };
        let mut content = read_public(root, &filename);
        content.push(b'\n');
        if styles {
            if src.starts_with("/wp-includes/css/") {
                content = replace_bytes(content, b"../images/", b"../wp-includes/images/");
                content = replace_bytes(content, b"../js/tinymce/", b"../wp-includes/js/tinymce/");
                content = replace_bytes(content, b"../fonts/", b"../wp-includes/fonts/");
            } else {
                content = replace_bytes(content, b"../images/", b"images/");
            }
        }
        out.extend(content);
    }
    let length = out.len();
    let mut response = Response::new(if method == "HEAD" {
        Body::empty()
    } else {
        Body::from(out)
    });
    let headers = response.headers_mut();
    headers.insert(
        "content-type",
        if styles {
            "text/css; charset=UTF-8"
        } else {
            "application/javascript; charset=UTF-8"
        }
        .parse()
        .unwrap(),
    );
    headers.insert("etag", etag.parse().unwrap());
    headers.insert("cache-control", "public, max-age=31536000".parse().unwrap());
    let expires = std::time::SystemTime::now() + std::time::Duration::from_secs(31536000);
    headers.insert("expires", httpdate::fmt_http_date(expires).parse().unwrap());
    headers.insert("content-length", length.into());
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    fn serve(root: &Path, method: &str, path: &str) -> Option<Response> {
        super::serve(root, method, path, "", None, None)
    }
    struct Site(std::path::PathBuf);
    impl Site {
        fn new() -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let count = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "wprs-assets-{}-{nonce}-{count}",
                std::process::id()
            ));
            fs::create_dir_all(path.join("wp-includes/js")).unwrap();
            fs::write(
                path.join("wp-includes/js/example.js"),
                b"window.example = true;\n",
            )
            .unwrap();
            fs::write(path.join("wp-includes/js/private.php"), b"secret").unwrap();
            fs::create_dir_all(path.join("wp-includes/secret")).unwrap();
            fs::write(path.join("wp-includes/secret/Cargo.toml"), b"secret").unwrap();
            Self(path)
        }
    }
    impl Drop for Site {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[tokio::test]
    async fn public_get_and_head_have_identical_metadata() {
        let site = Site::new();
        let response = serve(&site.0, "GET", "/wp-includes/js/example.js").unwrap();
        let head = serve(&site.0, "HEAD", "/wp-includes/js/example.js").unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers(), head.headers());
        assert_eq!(response.headers()["content-type"], "application/javascript");
        assert_eq!(response.headers()["accept-ranges"], "bytes");
        assert_eq!(
            axum::body::to_bytes(response.into_body(), 1024)
                .await
                .unwrap(),
            b"window.example = true;\n"[..]
        );
        assert!(
            axum::body::to_bytes(head.into_body(), 1024)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn traversal_sources_and_missing_files_are_never_public() {
        let site = Site::new();
        for path in [
            "/wp-includes/js/private.php",
            "/wp-includes/js/example.js%00",
            "/wp-includes/js/example.js/extra",
            "/wp-includes/js/%GG.js",
            "/wp-includes/secret/Cargo.toml",
        ] {
            assert_eq!(
                serve(&site.0, "GET", path).unwrap().status(),
                StatusCode::NOT_FOUND,
                "{path}"
            );
        }
        // Not files, or dot-segment paths: the web server hands these to
        // index.php, which answers WordPress's 404 page or a redirect.
        for path in [
            "/wp-includes/js/../js/example.js",
            "/wp-includes/js/%2e%2e/js/example.js",
            "/wp-includes/js/.hidden.js",
            "/wp-includes/js/missing.js",
            "/wp-includes/js/%252e%252e/private.php",
            "/wp-content/plugins/unknown/main.js",
            "/wp-content/../wprs.toml",
            "/wp-content/uploads/none.png",
            "/wp-content/uploads/2026/none.png",
        ] {
            assert!(serve(&site.0, "GET", path).is_none(), "{path}");
        }
        assert!(serve(&site.0, "GET", "/").is_none());
        assert!(serve(&site.0, "GET", "/wp-admin/index.php").is_none());
        assert_eq!(
            serve(&site.0, "POST", "/wp-includes/js/example.js")
                .unwrap()
                .status(),
            StatusCode::METHOD_NOT_ALLOWED
        );
    }

    #[cfg(unix)]
    #[test]
    fn public_alias_cannot_expose_private_files() {
        let site = Site::new();
        fs::write(site.0.join("wprs.toml"), b"secret").unwrap();
        std::os::unix::fs::symlink(
            site.0.join("wprs.toml"),
            site.0.join("wp-includes/js/alias.css"),
        )
        .unwrap();
        assert_eq!(
            serve(&site.0, "GET", "/wp-includes/js/alias.css")
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn byte_range_requests_return_206_and_416() {
        let site = Site::new();
        // "window.example = true;\n" -> 23 bytes
        let partial = super::serve(
            &site.0,
            "GET",
            "/wp-includes/js/example.js",
            "",
            None,
            Some(b"bytes=7-13"),
        )
        .unwrap();
        assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(partial.headers()["content-range"], "bytes 7-13/23");
        assert_eq!(partial.headers()["content-length"], "7");
        assert_eq!(partial.headers()["accept-ranges"], "bytes");
        assert_eq!(
            axum::body::to_bytes(partial.into_body(), 1024)
                .await
                .unwrap()
                .as_ref(),
            b"example"
        );

        let suffix = super::serve(
            &site.0,
            "GET",
            "/wp-includes/js/example.js",
            "",
            None,
            Some(b"bytes=-6"),
        )
        .unwrap();
        assert_eq!(suffix.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(suffix.headers()["content-range"], "bytes 17-22/23");
        assert_eq!(
            axum::body::to_bytes(suffix.into_body(), 1024)
                .await
                .unwrap()
                .as_ref(),
            b"true;\n"
        );

        let oob = super::serve(
            &site.0,
            "GET",
            "/wp-includes/js/example.js",
            "",
            None,
            Some(b"bytes=100-200"),
        )
        .unwrap();
        assert_eq!(oob.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(oob.headers()["content-range"], "bytes */23");
    }
}
