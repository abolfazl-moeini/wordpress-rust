//! wprs: auto-vector

use crate::comment_api_vectors::hex_out;
use serde_json::{Value as Json, json};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use wprs_http_client::simplepie::cache::{
    CacheFile, base::{Base, TYPE_FEED, TYPE_IMAGE}, set_file_mtime,
};
use wprs_php::storage::php_serialize;
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &["SimplePie\\Cache\\Base::save"];

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn replay(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "wprs-simplepie-cache-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&root)?;
    let scratch = Scratch(root);
    let mut data = PhpArray::new();
    data.insert(Key::from_bytes(b"title".to_vec()),
        Value::String(input["title"].as_str().ok_or("expected title")?.as_bytes().to_vec()));
    data.insert(Key::from_bytes(b"binary".to_vec()), Value::String(vec![0, 0xff]));
    let data = Value::Array(data);
    let data = if input["feed"] == true {
        let mut properties = PhpArray::new();
        properties.insert(Key::from_bytes(b"data".to_vec()), data);
        Value::Object { class: "SimplePie\\SimplePie".to_owned(), properties }
    } else {
        data
    };
    let cache_type = match input["type"].as_str() {
        Some("spc") => TYPE_FEED,
        Some("spi") => TYPE_IMAGE,
        _ => return Err("expected feed or image cache type".into()),
    };
    let cache = <CacheFile as Base>::new(
        scratch.0.as_os_str().as_encoded_bytes().to_vec(),
        b"item".to_vec(),
        Value::String(cache_type.to_vec()),
    );
    let before = Base::load(&cache).to_bool();
    let saved = Base::save(&cache, &data);
    let loaded = Base::load(&cache);
    let bytes = fs::read(scratch.0.join(format!("item.{}", input["type"].as_str().unwrap())))?;
    if !set_file_mtime(&cache.name, 1700000000) {
        return Err("could not set fixture mtime".into());
    }
    let mtime = Base::mtime(&cache);
    let touched = Base::touch(&cache);
    let updated = matches!(Base::mtime(&cache), Value::Int(timestamp) if timestamp > 1700000000);
    let removed = Base::unlink(&cache);
    Ok(json!({
        "before": before,
        "saved": saved,
        "loaded": hex_out(&php_serialize(&loaded)?),
        "bytes": hex_out(&bytes),
        "mtime": match mtime { Value::Int(timestamp) => Some(timestamp), _ => None },
        "touched": touched,
        "updated": updated,
        "removed": removed,
        "after": Base::load(&cache).to_bool(),
        "missing_mtime": Base::mtime(&cache).to_bool(),
    }))
}
