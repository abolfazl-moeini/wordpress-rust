//! wprs: auto-vector
//! Differential golden vectors for `getid3_quicktime` and `getid3_matroska`
//! (`wp-includes/ID3/module.audio-video.{quicktime,matroska}.php`, 34 symbols).

use serde_json::{Value as J, json};
use std::fs;
use wprs_media::getid3_containers::{GetId3Matroska, GetId3Quicktime};
use wprs_media::getid3_core::GetId3;
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &["getid3_quicktime::Analyze", "getid3_matroska::Analyze"];

fn hex_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len() / 2);
    let mut i = 0;
    while i + 1 < b.len() {
        if let Ok(byte) = u8::from_str_radix(&s[i..i + 2], 16) {
            out.push(byte);
        }
        i += 2;
    }
    out
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn php_to_json(v: &Value) -> J {
    match v {
        Value::Null => J::Null,
        Value::Bool(b) => J::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => {
            if !f.is_finite() {
                J::Null
            } else if f.fract() == 0.0 && *f >= i64::MIN as f64 && *f <= i64::MAX as f64 {
                json!(*f as i64)
            } else {
                json!(f)
            }
        }
        Value::String(b) => match std::str::from_utf8(b) {
            Ok(s) => J::String(s.to_string()),
            Err(_) => json!({ "__hex": hex_encode(b) }),
        },
        Value::Array(a) => {
            let is_list = a
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, Key::Int(n) if *n == i as i64));
            if is_list {
                J::Array(a.iter().map(|(_, v)| php_to_json(v)).collect())
            } else {
                let mut m = serde_json::Map::new();
                for (k, val) in a.iter() {
                    let ks = match k {
                        Key::Int(i) => i.to_string(),
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    };
                    m.insert(ks, php_to_json(val));
                }
                J::Object(m)
            }
        }
        Value::Object { .. } => J::Null,
    }
}

fn write_tmp(tag: &str, bytes: &[u8]) -> String {
    let pid = std::process::id();
    let p = std::env::temp_dir().join(format!("wprs_getid3_cnt_{tag}_{pid}.bin"));
    let _ = fs::write(&p, bytes);
    p.to_string_lossy().into_owned()
}

fn pick(info: &PhpArray, key: &str) -> J {
    php_to_json(
        info.get(&Key::String(key.as_bytes().to_vec()))
            .unwrap_or(&Value::Null),
    )
}

pub fn replay(function: &str, input: J) -> Result<J, Box<dyn std::error::Error>> {
    match function {
        "getid3_quicktime::Analyze" => {
            let op = input["op"].as_str().unwrap_or("analyze");
            let mut qt = GetId3Quicktime::new();
            if op == "helpers" {
                let mut g = GetId3::new();
                let mut off = 0usize;
                let descr_in = hex_decode(input["descr_hex"].as_str().unwrap_or(""));
                let descr_len = qt.quicktime_read_mp4_descr_length(&descr_in, &mut off);

                let loci_in = hex_decode(input["loci_hex"].as_str().unwrap_or(""));
                let mut loci_cnt = 0usize;
                let loci_out = qt.loci_string(&loci_in, &mut loci_cnt);

                let nn = qt.no_null_string(&hex_decode(input["nonull_hex"].as_str().unwrap_or("")));
                let p2s =
                    qt.pascal2_string(&hex_decode(input["pascal_hex"].as_str().unwrap_or("")));
                let mp1 = qt.maybe_pascal2_string(&hex_decode(
                    input["maybe_pascal_hex"].as_str().unwrap_or(""),
                ));
                let mp2 = qt.maybe_pascal2_string(&hex_decode(
                    input["maybe_null_hex"].as_str().unwrap_or(""),
                ));
                let mp3 = qt.maybe_pascal2_string(&hex_decode(
                    input["maybe_plain_hex"].as_str().unwrap_or(""),
                ));

                qt.copy_to_appropriate_comments_section(
                    &mut g,
                    b"\xA9nam",
                    &Value::String(b"Test Song".to_vec()),
                    b"",
                );
                qt.copy_to_appropriate_comments_section(
                    &mut g,
                    b"\xA9gen",
                    &Value::String(b"Rock;Indie;Rock".to_vec()),
                    b"",
                );

                // Build synthetic moov structure for search_tag_by_key / search_tag_by_pair /
                // quicktime_time_to_sample_table / quicktime_bookmark_time_scale
                let mut row0 = PhpArray::new();
                row0.insert(Key::String(b"sample_count".to_vec()), Value::Int(1));
                row0.insert(Key::String(b"sample_duration".to_vec()), Value::Int(1000));
                let mut stts_tbl = PhpArray::new();
                stts_tbl.insert(Key::Int(0), Value::Array(row0));
                let mut stts = PhpArray::new();
                stts.insert(
                    Key::String(b"time_to_sample_table".to_vec()),
                    Value::Array(stts_tbl),
                );
                let mut stsd_entry = PhpArray::new();
                stsd_entry.insert(
                    Key::String(b"data_format".to_vec()),
                    Value::String(b"text".to_vec()),
                );
                let mut stbl_subs = PhpArray::new();
                stbl_subs.insert(Key::Int(0), Value::Array(stsd_entry));
                stbl_subs.insert(Key::Int(1), Value::Array(stts));
                let mut stbl = PhpArray::new();
                stbl.insert(
                    Key::String(b"name".to_vec()),
                    Value::String(b"stbl".to_vec()),
                );
                stbl.insert(Key::String(b"subatoms".to_vec()), Value::Array(stbl_subs));
                let mut mdhd = PhpArray::new();
                mdhd.insert(Key::String(b"time_scale".to_vec()), Value::Int(1000));
                let mut mdia_subs = PhpArray::new();
                mdia_subs.insert(Key::Int(0), Value::Array(mdhd));
                mdia_subs.insert(Key::Int(1), Value::Array(stbl));
                let mut moov = PhpArray::new();
                moov.insert(Key::String(b"subatoms".to_vec()), Value::Array(mdia_subs));
                let mut qt_arr = PhpArray::new();
                qt_arr.insert(Key::String(b"moov".to_vec()), Value::Array(moov));
                let mut fake_info = PhpArray::new();
                fake_info.insert(Key::String(b"quicktime".to_vec()), Value::Array(qt_arr));

                let tts = qt.quicktime_time_to_sample_table(&fake_info);
                let bts = qt.quicktime_bookmark_time_scale(&fake_info);

                return Ok(json!({
                    "descr_len": descr_len,
                    "descr_off": off,
                    "loci_out": String::from_utf8_lossy(&loci_out),
                    "loci_cnt": loci_cnt,
                    "nonull": String::from_utf8_lossy(&nn),
                    "pascal": String::from_utf8_lossy(&p2s),
                    "maybe_pascal": String::from_utf8_lossy(&mp1),
                    "maybe_null": String::from_utf8_lossy(&mp2),
                    "maybe_plain": String::from_utf8_lossy(&mp3),
                    "comments": pick(&g.info, "quicktime"),
                    "tts": php_to_json(&Value::Array(tts)),
                    "bts": php_to_json(&bts),
                }));
            }
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_tmp("qt", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            if input["return_atom_data"].as_bool().unwrap_or(false) {
                qt.return_atom_data = true;
            }
            let ok = qt.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "fileformat": pick(&g.info, "fileformat"),
                "mime_type": pick(&g.info, "mime_type"),
                "playtime_seconds": pick(&g.info, "playtime_seconds"),
                "bitrate": pick(&g.info, "bitrate"),
                "audio": pick(&g.info, "audio"),
                "video": pick(&g.info, "video"),
                "comments": pick(&g.info, "comments"),
                "quicktime": pick(&g.info, "quicktime"),
                "warning": pick(&g.info, "warning"),
                "error": pick(&g.info, "error"),
            }))
        }

        "getid3_matroska::Analyze" => {
            let op = input["op"].as_str().unwrap_or("analyze");
            let mut mkv = GetId3Matroska::new();
            if op == "helpers" {
                let e1 = GetId3Matroska::ebml2_int(&hex_decode(
                    input["ebml_hex1"].as_str().unwrap_or(""),
                ));
                let e2 = GetId3Matroska::ebml2_int(&hex_decode(
                    input["ebml_hex2"].as_str().unwrap_or(""),
                ));
                let unix =
                    GetId3Matroska::ebml_date2_unix(input["date_ns"].as_i64().unwrap_or(0));
                let name1 = GetId3Matroska::ebml_id_name(0x0A45DFA3);
                let name2 = GetId3Matroska::ebml_id_name(0x0549A966);
                let name_unk = GetId3Matroska::ebml_id_name(0x123456);
                return Ok(json!({
                    "e1": e1,
                    "e2": e2,
                    "unix": php_to_json(&unix),
                    "name1": name1,
                    "name2": name2,
                    "name_unk": name_unk,
                }));
            }
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_tmp("mkv", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            if let Some(hc) = input["hide_clusters"].as_bool() {
                mkv.hide_clusters = hc;
            }
            if let Some(pwf) = input["parse_whole_file"].as_bool() {
                mkv.parse_whole_file = pwf;
            }
            let ok = mkv.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "fileformat": pick(&g.info, "fileformat"),
                "mime_type": pick(&g.info, "mime_type"),
                "playtime_seconds": pick(&g.info, "playtime_seconds"),
                "audio": pick(&g.info, "audio"),
                "video": pick(&g.info, "video"),
                "matroska": pick(&g.info, "matroska"),
                "warning": pick(&g.info, "warning"),
                "error": pick(&g.info, "error"),
            }))
        }

        _ => Err(format!("unknown getid3_containers vector: {function}").into()),
    }
}
