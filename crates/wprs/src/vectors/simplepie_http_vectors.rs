//! wprs: auto-vector

use crate::comment_api_vectors::hex_out;
use serde_json::{Value as Json, json};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use wprs_hooks::{HookContext, Hooks};
use wprs_http_client::simplepie::cache::{DummyPsr16, Psr16Cache, data_cache::DataCache};
use wprs_http_client::simplepie::http::client::WordPressClient;
use wprs_http_client::simplepie::simple_pie::SimplePie;
use wprs_http_client::{HttpConfig, HttpContext};
use wprs_php::{Value, storage::php_serialize};

pub const NAMES: &[&str] = &["SimplePie\\SimplePie::fetch_data"];

struct Fixture(Child);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Fixture {
    fn start() -> Result<(Self, String), Box<dyn std::error::Error>> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../harness/simplepie_http_fixture.py");
        let mut fixture = Self(Command::new("python3").arg(path).stdout(Stdio::piped()).spawn()?);
        let stdout = fixture.0.stdout.take().ok_or("fixture stdout unavailable")?;
        let mut line = String::new();
        BufReader::new(stdout).read_line(&mut line)?;
        let port = line.trim().parse::<u16>()?;
        Ok((fixture, format!("http://127.0.0.1:{port}")))
    }
}

struct FixtureContext {
    hooks: Hooks<Self>,
    origin: String,
}
impl HookContext for FixtureContext {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}
impl HttpContext for FixtureContext {
    fn home_url(&mut self) -> String {
        self.origin.clone()
    }
    fn site_url(&mut self) -> String {
        self.origin.clone()
    }
    fn wp_version(&self) -> &str {
        "7.1.4"
    }
    fn http_config(&self) -> HttpConfig {
        HttpConfig::default()
    }
    fn temp_dir(&self) -> PathBuf {
        std::env::temp_dir()
    }
}

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let (_fixture, origin) = Fixture::start()?;
    let path = input["path"].as_str().ok_or("expected fixture path")?;
    if !path.starts_with('/') || path.starts_with("//") {
        return Err("fixture path must be relative to the loopback origin".into());
    }
    let url = format!("{origin}{path}");
    let mut context = FixtureContext { hooks: Hooks::default(), origin };
    let mut client = WordPressClient::new(&mut context, 5.0);
    let mut cache = Psr16Cache { cache: DummyPsr16::default() };
    let mut results = Vec::new();
    for step in input["steps"].as_array().ok_or("expected request steps")? {
        let now = 1764000000 + step[0].as_i64().ok_or("expected time offset")?;
        let build = step[1].as_i64().ok_or("expected build number")?;
        let mut feed = SimplePie::default();
        feed.cache_duration = 60;
        feed.set_feed_url(url.as_bytes()).map_err(|error| error.message)?;
        let backend = (input["cache"] == true).then_some(&mut cache as &mut dyn DataCache);
        let success = feed.init(&mut client, backend, now, build).map_err(|error| error.message)?;
        let raw = match feed.get_raw_data() {
            Value::String(bytes) => hex_out(bytes),
            Value::Bool(value) => json!(value),
            _ => Json::Null,
        };
        results.push(json!({
            "success": success,
            "status": feed.status_code(),
            "conditional": feed.checked_modified(),
            "raw": raw,
            "error": feed.error().map(String::from_utf8_lossy),
            "data": hex_out(&php_serialize(&Value::Array(feed.data))?),
        }));
    }
    Ok(json!(results))
}
