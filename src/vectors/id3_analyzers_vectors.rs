//! wprs: auto-vector
//! Differential vector replay for 5 getID3 audio/video analyzer modules:
//! - `getid3_dts`
//! - `getid3_ac3`
//! - `getid3_flac`
//! - `getid3_ogg`
//! - `getid3_flv`

use serde_json::{Value as Json, json};
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use wprs_media::getid3_audio_analyzers::{
    GetId3Ac3, GetId3Dts, GetId3Flac, GetId3Flv, GetId3Ogg,
};
use wprs_media::getid3_handler::{AttachmentMode, GetId3Handler, HandlerHost};
use wprs_php::{Key, PhpArray, Value};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn hex_decode(hex: &str) -> Result<Vec<u8>, String> {
    let b = hex.as_bytes();
    if !b.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    let mut out = Vec::with_capacity(b.len() / 2);
    let mut i = 0;
    while i < b.len() {
        let hi = (b[i] as char)
            .to_digit(16)
            .ok_or_else(|| "invalid hex".to_string())?;
        let lo = (b[i + 1] as char)
            .to_digit(16)
            .ok_or_else(|| "invalid hex".to_string())?;
        out.push(((hi << 4) | lo) as u8);
        i += 2;
    }
    Ok(out)
}

fn key(s: &str) -> Key {
    Key::String(s.as_bytes().to_vec())
}

fn key_transport(k: &Key) -> Json {
    match k {
        Key::Int(i) => json!(i),
        Key::String(b) => json!({"bytes": hex_encode(b)}),
    }
}

fn value_transport(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => {
            if !f.is_finite() {
                let s = if f.is_nan() {
                    "NAN"
                } else if *f < 0.0 {
                    "-INF"
                } else {
                    "INF"
                };
                json!({"float": s})
            } else {
                json!(f)
            }
        }
        Value::String(b) => json!({"bytes": hex_encode(b)}),
        Value::Array(arr) => {
            let pairs: Vec<Json> = arr
                .iter()
                .map(|(k, v)| Json::Array(vec![key_transport(k), value_transport(v)]))
                .collect();
            json!({"array": pairs})
        }
        Value::Object { .. } => Json::Null,
    }
}

struct TempFileGuard(Option<std::path::PathBuf>);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn setup_handler(input: &Json) -> Result<(GetId3Handler, Vec<u8>, TempFileGuard), String> {
    let bytes = match input.get("bytes").and_then(Json::as_str) {
        Some(h) => hex_decode(h)?,
        None => Vec::new(),
    };
    let len = bytes.len() as i64;
    let string_mode = input
        .get("string_mode")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let call_mod = input
        .get("call_module")
        .and_then(Json::as_str)
        .map(str::as_bytes);

    let mut host = HandlerHost::new();
    if let Some(sa) = input.get("save_attachments").and_then(Json::as_bool) {
        host.option_save_attachments = if sa {
            AttachmentMode::Inline
        } else {
            AttachmentMode::None
        };
    }

    let mut guard = TempFileGuard(None);
    if !string_mode {
        let id = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "wprs_id3_vec_{}_{}.bin",
            std::process::id(),
            id
        ));
        {
            let mut f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
            f.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        host.open_file(&path.to_string_lossy())
            .map_err(|e| e.to_string())?;
        guard = TempFileGuard(Some(path));
    }

    let minus = input
        .get("id3v1_avdataend_minus")
        .and_then(Json::as_i64)
        .unwrap_or(0);
    host.info = PhpArray::new();
    host.info.insert(key("filesize"), Value::Int(len));
    host.info.insert(key("avdataoffset"), Value::Int(0));
    host.info.insert(key("avdataend"), Value::Int(len - minus));

    if input
        .get("preset_illegal_tags")
        .and_then(Json::as_bool)
        .unwrap_or(false)
    {
        for tag in ["id3v2", "id3v1", "ape"] {
            let mut a = PhpArray::new();
            a.insert(key("present"), Value::Bool(true));
            host.info.insert(key(tag), Value::Array(a));
        }
    }

    let mut h = GetId3Handler::new(host, call_mod);
    if string_mode {
        h.set_string_mode(&bytes);
    }
    Ok((h, bytes, guard))
}

fn ret_info(ret: bool, info: PhpArray) -> Value {
    let mut out = PhpArray::new();
    out.insert(key("ret"), Value::Bool(ret));
    out.insert(key("info"), Value::Array(info));
    Value::Array(out)
}

pub const NAMES: &[&str] = &[
    "getid3_dts::Analyze",
    "getid3_ac3::Analyze",
    "getid3_flac::Analyze",
    "getid3_ogg::Analyze",
    "getid3_flv::Analyze",
];

pub fn replay(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let (mut h, _bytes, _guard) = setup_handler(&input)?;

    let out_val = match function {
        "getid3_dts::Analyze" => {
            let mut a = GetId3Dts::new();
            let ret = a.analyze(&mut h).map_err(|e| e.message)?;
            ret_info(ret, h.host.info)
        }
        "getid3_ac3::Analyze" => {
            let mut a = GetId3Ac3::new();
            let ret = a.analyze(&mut h).map_err(|e| e.message)?;
            ret_info(ret, h.host.info)
        }
        "getid3_flac::Analyze" => {
            let a = GetId3Flac;
            let ret = if input.get("method").and_then(Json::as_str) == Some("parseMETAdata") {
                a.parse_metadata(&mut h).map_err(|e| e.message)?
            } else {
                a.analyze(&mut h).map_err(|e| e.message)?
            };
            ret_info(ret, h.host.info)
        }
        "getid3_ogg::Analyze" => {
            let a = GetId3Ogg;
            let ret = a.analyze(&mut h).map_err(|e| e.message)?;
            ret_info(ret, h.host.info)
        }
        "getid3_flv::Analyze" => {
            let a = GetId3Flv::default();
            let ret = a.analyze(&mut h).map_err(|e| e.message)?;
            ret_info(ret, h.host.info)
        }
        _ => return Err(format!("unknown function: {function}").into()),
    };

    Ok(value_transport(&out_val))
}
