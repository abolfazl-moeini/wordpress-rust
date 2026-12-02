//! wprs: auto-vector
//! Differential golden vectors for `wp-includes/ID3/getid3.php` and tag modules
//! (`module.tag.apetag.php`, `module.tag.lyrics3.php`, `module.tag.id3v1.php`,
//! `module.tag.id3v2.php`).

use serde_json::{Value as J, json};
use std::fs;
use wprs_media::getid3_core::{
    GetId3, GetId3ApeTag, GetId3Id3v1, GetId3Id3v2, GetId3Lyrics3,
};
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &[
    "getID3::analyze",
    "getid3_apetag::Analyze",
    "getid3_lyrics3::Analyze",
    "getid3_id3v1::Analyze",
    "getid3_id3v2::Analyze",
];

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
            // Check if sequential 0..n int keys (JSON array) vs associative (JSON object)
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

fn json_to_php(j: &J) -> Value {
    match j {
        J::Null => Value::Null,
        J::Bool(b) => Value::Bool(*b),
        J::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        J::String(s) => Value::String(s.as_bytes().to_vec()),
        J::Array(arr) => {
            let mut a = PhpArray::new();
            for (i, v) in arr.iter().enumerate() {
                a.insert(Key::Int(i as i64), json_to_php(v));
            }
            Value::Array(a)
        }
        J::Object(map) => {
            if map.len() == 1
                && let Some(J::String(h)) = map.get("__hex")
            {
                return Value::String(hex_decode(h));
            }
            let mut a = PhpArray::new();
            for (k, v) in map {
                a.insert(Key::from_bytes(k.as_bytes().to_vec()), json_to_php(v));
            }
            Value::Array(a)
        }
    }
}

fn write_temp_file(tag: &str, bytes: &[u8]) -> String {
    let pid = std::process::id();
    let p = std::env::temp_dir().join(format!("wprs_getid3_{tag}_{pid}.bin"));
    let _ = fs::write(&p, bytes);
    p.to_string_lossy().into_owned()
}

pub fn replay(function: &str, input: J) -> Result<J, Box<dyn std::error::Error>> {
    match function {
        "getID3::analyze" => replay_getid3_core(&input),
        "getid3_apetag::Analyze" => replay_apetag(&input),
        "getid3_lyrics3::Analyze" => replay_lyrics3(&input),
        "getid3_id3v1::Analyze" => replay_id3v1(&input),
        "getid3_id3v2::Analyze" => replay_id3v2(&input),
        other => Err(format!("unknown vector function {other}").into()),
    }
}

fn replay_getid3_core(input: &J) -> Result<J, Box<dyn std::error::Error>> {
    let op = input["op"].as_str().unwrap_or("");
    match op {
        "basics" => {
            let mut g = GetId3::new();
            let v = g.version().to_string();
            let buf0 = g.fread_buffer_size();
            let empty_opt = g.set_option(&PhpArray::new());
            let mut opts = PhpArray::new();
            opts.insert(Key::String(b"option_fread_buffer_size".to_vec()), Value::Int(65536));
            opts.insert(Key::String(b"encoding".to_vec()), Value::String(b"UTF-8".to_vec()));
            opts.insert(Key::String(b"unknown_option".to_vec()), Value::Int(99));
            let set_ok = g.set_option(&opts);
            let buf1 = g.fread_buffer_size();
            let mod_ok = g.include_module("tag.id3v1").is_ok();
            let mod_err = g
                .include_module("nonexistent.fake")
                .err()
                .map(|e| e.message)
                .unwrap_or_default();
            let tmp = g.getid3_tempnam().unwrap_or_default();
            let tmp_exists = !tmp.is_empty() && std::path::Path::new(&tmp).exists();
            let tmp_writable = !tmp.is_empty() && GetId3::is_writable(&tmp);
            let tmp_prefix = std::path::Path::new(&tmp)
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with("gI3"));
            if !tmp.is_empty() {
                let _ = fs::remove_file(&tmp);
            }
            let missing_writable = GetId3::is_writable("/nonexistent/wprs/path/file.bin");
            Ok(json!({
                "version": v,
                "buf0": buf0,
                "empty_opt": empty_opt,
                "set_ok": set_ok,
                "buf1": buf1,
                "mod_ok": mod_ok,
                "mod_err": mod_err,
                "tmp_exists": tmp_exists,
                "tmp_writable": tmp_writable,
                "tmp_prefix": tmp_prefix,
                "missing_writable": missing_writable,
            }))
        }
        "openfile_errors" => {
            let mut g1 = GetId3::new();
            let r_http = g1.openfile("https://example.com/a.mp3", None);
            let e_http = php_to_json(g1.info.get(&Key::String(b"error".to_vec())).unwrap_or(&Value::Null));

            let mut g2 = GetId3::new();
            let r_miss = g2.openfile("/nonexistent/wprs_missing_12345.mp3", None);
            let e_miss = php_to_json(g2.info.get(&Key::String(b"error".to_vec())).unwrap_or(&Value::Null));

            Ok(json!({
                "r_http": r_http,
                "e_http": e_http,
                "r_miss": r_miss,
                "e_miss": e_miss,
            }))
        }
        "analyze_unknown_and_hash" => {
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_temp_file("core_unk", &bytes);
            let mut g = GetId3::new();
            let info_unk = g.analyze(&path, None, "");
            // Now test openfile + getHashdata + warning + error + CleanUp
            let mut g2 = GetId3::new();
            let opened = g2.openfile(&path, None);
            g2.info.insert(Key::String(b"fileformat".to_vec()), Value::String(b"raw".to_vec()));
            g2.info.insert(Key::String(b"avdataoffset".to_vec()), Value::Int(2));
            g2.info.insert(Key::String(b"avdataend".to_vec()), Value::Int((bytes.len() as i64) - 2));
            let h_md5 = g2.get_hashdata("md5");
            let h_sha1 = g2.get_hashdata("sha1");
            let h_bad = g2.get_hashdata("crc32");
            g2.warning(b"dup warn");
            g2.warning(b"dup warn");
            g2.warning(b"second warn");
            g2.clean_up();
            let _ = fs::remove_file(&path);
            Ok(json!({
                "unk_error": php_to_json(info_unk.get(&Key::String(b"error".to_vec())).unwrap_or(&Value::Null)),
                "unk_version": php_to_json(info_unk.get(&Key::String(b"GETID3_VERSION".to_vec())).unwrap_or(&Value::Null)),
                "unk_filesize": php_to_json(info_unk.get(&Key::String(b"filesize".to_vec())).unwrap_or(&Value::Null)),
                "unk_has_avoff": info_unk.get(&Key::String(b"avdataoffset".to_vec())).is_some(),
                "opened": opened,
                "h_md5_ret": php_to_json(&h_md5),
                "h_sha1_ret": php_to_json(&h_sha1),
                "md5_data": php_to_json(g2.info.get(&Key::String(b"md5_data".to_vec())).unwrap_or(&Value::Null)),
                "sha1_data": php_to_json(g2.info.get(&Key::String(b"sha1_data".to_vec())).unwrap_or(&Value::Null)),
                "bad_has_error": matches!(h_bad, Value::Array(ref a) if a.get(&Key::String(b"error".to_vec())).is_some()),
                "warnings": php_to_json(g2.info.get(&Key::String(b"warning".to_vec())).unwrap_or(&Value::Null)),
                "errors": php_to_json(g2.info.get(&Key::String(b"error".to_vec())).unwrap_or(&Value::Null)),
            }))
        }
        "tags_and_calculations" => {
            let mut g = GetId3::new();
            let Value::Array(init) = json_to_php(&input["info"]) else {
                return Err("info must be object".into());
            };
            g.info = init;
            // Test CharConvert directly on a small array
            let mut sample = PhpArray::new();
            sample.insert(Key::String(b"latin".to_vec()), Value::String(vec![b'c', b'a', b'f', 0xE9]));
            g.char_convert(&mut sample, b"ISO-8859-1");

            g.handle_all_tags();
            let mut copy_info = g.info.clone();
            let copy_ok = g
                .copy_tags_to_comments(&mut copy_info)
                .map_err(|e| format!("{}: {}", e.class, e.message))?;
            g.info = copy_info;
            g.channels_bitrate_playtime_calculations();
            let cv = g.calculate_compression_ratio_video();
            let ca = g.calculate_compression_ratio_audio();
            let rg = g.calculate_replay_gain();
            let ps = g.process_audio_streams();
            g.clean_up();
            Ok(json!({
                "char_convert": php_to_json(&Value::Array(sample)),
                "copy_ok": copy_ok,
                "cv": cv,
                "ca": ca,
                "rg": rg,
                "ps": ps,
                "info": php_to_json(&Value::Array(g.info)),
            }))
        }
        other => Err(format!("unknown getID3 op {other}").into()),
    }
}

fn replay_apetag(input: &J) -> Result<J, Box<dyn std::error::Error>> {
    let op = input["op"].as_str().unwrap_or("analyze");
    let mut ape = GetId3ApeTag::new();
    match op {
        "helpers" => {
            let flags_list: Vec<J> = input["flags"]
                .as_array()
                .unwrap_or(&vec![])
                .iter()
                .map(|v| php_to_json(&Value::Array(ape.parse_ape_tag_flags(v.as_i64().unwrap_or(0)))))
                .collect();
            let ctypes: Vec<&str> = input["ctypes"]
                .as_array()
                .unwrap_or(&vec![])
                .iter()
                .map(|v| ape.ape_content_type_flag_lookup(v.as_i64().unwrap_or(0)))
                .collect();
            let utf8_keys: Vec<bool> = input["keys"]
                .as_array()
                .unwrap_or(&vec![])
                .iter()
                .map(|v| ape.ape_tag_item_is_utf8_lookup(v.as_str().unwrap_or("")))
                .collect();
            let hf_hex = hex_decode(input["header_hex"].as_str().unwrap_or(""));
            let hf_parsed = match ape.parse_ape_header_footer(&hf_hex) {
                Some(a) => php_to_json(&Value::Array(a)),
                None => J::Bool(false),
            };
            let hf_bad = ape.parse_ape_header_footer(b"NOTAPE00").is_some();
            Ok(json!({
                "flags": flags_list,
                "ctypes": ctypes,
                "utf8_keys": utf8_keys,
                "hf_parsed": hf_parsed,
                "hf_bad": hf_bad,
            }))
        }
        "analyze" => {
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_temp_file("ape", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            if let Some(ov) = input["overrideendoffset"].as_i64() {
                ape.overrideendoffset = ov;
            }
            let ok = ape.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "avdataend": php_to_json(g.info.get(&Key::String(b"avdataend".to_vec())).unwrap_or(&Value::Null)),
                "ape": php_to_json(g.info.get(&Key::String(b"ape".to_vec())).unwrap_or(&Value::Null)),
                "replay_gain": php_to_json(g.info.get(&Key::String(b"replay_gain".to_vec())).unwrap_or(&Value::Null)),
                "warning": php_to_json(g.info.get(&Key::String(b"warning".to_vec())).unwrap_or(&Value::Null)),
                "error": php_to_json(g.info.get(&Key::String(b"error".to_vec())).unwrap_or(&Value::Null)),
            }))
        }
        other => Err(format!("unknown apetag op {other}").into()),
    }
}

fn replay_lyrics3(input: &J) -> Result<J, Box<dyn std::error::Error>> {
    let op = input["op"].as_str().unwrap_or("analyze");
    let mut l3 = GetId3Lyrics3::new();
    match op {
        "helpers" => {
            let ts: Vec<J> = input["timestamps"]
                .as_array()
                .unwrap_or(&vec![])
                .iter()
                .map(|v| php_to_json(&l3.lyrics3_timestamp2seconds(v.as_str().unwrap_or(""))))
                .collect();
            let bools: Vec<J> = input["bools"]
                .as_array()
                .unwrap_or(&vec![])
                .iter()
                .map(|v| php_to_json(&l3.int_string2bool(v.as_str().unwrap_or(""))))
                .collect();
            let mut data = PhpArray::new();
            let mut raw = PhpArray::new();
            raw.insert(
                Key::String(b"LYR".to_vec()),
                Value::String(input["lyr"].as_str().unwrap_or("").as_bytes().to_vec()),
            );
            data.insert(Key::String(b"raw".to_vec()), Value::Array(raw));
            let parsed_ok = l3.lyrics3_lyrics_timestamp_parse(&mut data);
            Ok(json!({
                "timestamps": ts,
                "bools": bools,
                "parsed_ok": parsed_ok,
                "comments": php_to_json(data.get(&Key::String(b"comments".to_vec())).unwrap_or(&Value::Null)),
            }))
        }
        "analyze" => {
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_temp_file("lyrics3", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            if input["run_ape_first"].as_bool().unwrap_or(false) {
                let mut ape = GetId3ApeTag::new();
                ape.analyze(&mut g);
            }
            let ok = l3.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "avdataend": php_to_json(g.info.get(&Key::String(b"avdataend".to_vec())).unwrap_or(&Value::Null)),
                "lyrics3": php_to_json(g.info.get(&Key::String(b"lyrics3".to_vec())).unwrap_or(&Value::Null)),
                "warning": php_to_json(g.info.get(&Key::String(b"warning".to_vec())).unwrap_or(&Value::Null)),
                "error": php_to_json(g.info.get(&Key::String(b"error".to_vec())).unwrap_or(&Value::Null)),
            }))
        }
        other => Err(format!("unknown lyrics3 op {other}").into()),
    }
}

fn replay_id3v1(input: &J) -> Result<J, Box<dyn std::error::Error>> {
    let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
    let path = write_temp_file("id3v1", &bytes);
    let mut g = GetId3::new();
    g.openfile(&path, None);
    let mut v1 = GetId3Id3v1::new();
    let ok = v1.analyze(&mut g);
    let _ = fs::remove_file(&path);
    Ok(json!({
        "ok": ok,
        "avdataend": php_to_json(g.info.get(&Key::String(b"avdataend".to_vec())).unwrap_or(&Value::Null)),
        "id3v1": php_to_json(g.info.get(&Key::String(b"id3v1".to_vec())).unwrap_or(&Value::Null)),
        "warning": php_to_json(g.info.get(&Key::String(b"warning".to_vec())).unwrap_or(&Value::Null)),
        "error": php_to_json(g.info.get(&Key::String(b"error".to_vec())).unwrap_or(&Value::Null)),
    }))
}

fn replay_id3v2(input: &J) -> Result<J, Box<dyn std::error::Error>> {
    let op = input["op"].as_str().unwrap_or("analyze");
    let mut v2 = GetId3Id3v2::new();
    match op {
        "helpers" => {
            let mut g = GetId3::new();
            let mut id3v2_arr = PhpArray::new();
            id3v2_arr.insert(
                Key::String(b"majorversion".to_vec()),
                Value::Int(input["majorversion"].as_i64().unwrap_or(3)),
            );
            g.info
                .insert(Key::String(b"id3v2".to_vec()), Value::Array(id3v2_arr));
            let genres: Vec<J> = input["genres"]
                .as_array()
                .unwrap_or(&vec![])
                .iter()
                .map(|v| {
                    let bytes = if let Some(h) = v.get("__hex").and_then(J::as_str) {
                        hex_decode(h)
                    } else {
                        v.as_str().unwrap_or("").as_bytes().to_vec()
                    };
                    php_to_json(&Value::Array(v2.parse_id3v2_genre_string(&g, &bytes)))
                })
                .collect();
            let deunsynch_in = hex_decode(input["deunsynch_hex"].as_str().unwrap_or(""));
            let deunsynch_out = hex_encode(&v2.de_unsynchronise(&deunsynch_in));
            Ok(json!({
                "genres": genres,
                "deunsynch_out": deunsynch_out,
            }))
        }
        "analyze" => {
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_temp_file("id3v2", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            let ok = v2.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "avdataoffset": php_to_json(g.info.get(&Key::String(b"avdataoffset".to_vec())).unwrap_or(&Value::Null)),
                "id3v2": php_to_json(g.info.get(&Key::String(b"id3v2".to_vec())).unwrap_or(&Value::Null)),
                "replay_gain": php_to_json(g.info.get(&Key::String(b"replay_gain".to_vec())).unwrap_or(&Value::Null)),
                "warning": php_to_json(g.info.get(&Key::String(b"warning".to_vec())).unwrap_or(&Value::Null)),
                "error": php_to_json(g.info.get(&Key::String(b"error".to_vec())).unwrap_or(&Value::Null)),
            }))
        }
        other => Err(format!("unknown id3v2 op {other}").into()),
    }
}
