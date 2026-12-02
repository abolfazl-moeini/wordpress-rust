//! wprs: auto-vector
//! Differential golden vectors for 8 `wp-includes/ID3/module.audio*.php` modules (44 symbols):
//! `ac3`, `dts`, `flac`, `ogg`, `flv`, `mp3`, `riff`, `asf`.

use serde_json::{Value as J, json};
use std::fs;
use wprs_media::getid3_av::{
    GetId3Ac3, GetId3Asf, GetId3Dts, GetId3Flac, GetId3Flv, GetId3Mp3, GetId3Ogg, GetId3Riff,
};
use wprs_media::getid3_core::GetId3;
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &[
    "getid3_ac3::Analyze",
    "getid3_dts::Analyze",
    "getid3_flac::Analyze",
    "getid3_ogg::Analyze",
    "getid3_flv::Analyze",
    "getid3_mp3::Analyze",
    "getid3_riff::Analyze",
    "getid3_asf::Analyze",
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
    let p = std::env::temp_dir().join(format!("wprs_getid3_av_{tag}_{pid}.bin"));
    let _ = fs::write(&p, bytes);
    p.to_string_lossy().into_owned()
}

fn pick(info: &PhpArray, key: &str) -> J {
    php_to_json(info.get(&Key::String(key.as_bytes().to_vec())).unwrap_or(&Value::Null))
}

pub fn replay(function: &str, input: J) -> Result<J, Box<dyn std::error::Error>> {
    match function {
        "getid3_ac3::Analyze" => {
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_tmp("ac3", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            let mut ac3 = GetId3Ac3::new();
            let ok = ac3.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "fileformat": pick(&g.info, "fileformat"),
                "audio": pick(&g.info, "audio"),
                "ac3": pick(&g.info, "ac3"),
                "warning": pick(&g.info, "warning"),
                "error": pick(&g.info, "error"),
            }))
        }
        "getid3_dts::Analyze" => {
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_tmp("dts", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            let mut dts = GetId3Dts::new();
            let ok = dts.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "fileformat": pick(&g.info, "fileformat"),
                "audio": pick(&g.info, "audio"),
                "dts": pick(&g.info, "dts"),
                "playtime_seconds": pick(&g.info, "playtime_seconds"),
                "error": pick(&g.info, "error"),
            }))
        }
        "getid3_flac::Analyze" => {
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_tmp("flac", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            let mut flac = GetId3Flac::new();
            let ok = flac.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "fileformat": pick(&g.info, "fileformat"),
                "audio": pick(&g.info, "audio"),
                "flac": pick(&g.info, "flac"),
                "md5_data_source": pick(&g.info, "md5_data_source"),
                "playtime_seconds": pick(&g.info, "playtime_seconds"),
                "replay_gain": pick(&g.info, "replay_gain"),
                "warning": pick(&g.info, "warning"),
                "error": pick(&g.info, "error"),
            }))
        }
        "getid3_ogg::Analyze" => {
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_tmp("ogg", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            let mut ogg = GetId3Ogg::new();
            let ok = ogg.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "fileformat": pick(&g.info, "fileformat"),
                "mime_type": pick(&g.info, "mime_type"),
                "audio": pick(&g.info, "audio"),
                "ogg": pick(&g.info, "ogg"),
                "opus": pick(&g.info, "opus"),
                "playtime_seconds": pick(&g.info, "playtime_seconds"),
                "replay_gain": pick(&g.info, "replay_gain"),
                "warning": pick(&g.info, "warning"),
                "error": pick(&g.info, "error"),
            }))
        }
        "getid3_flv::Analyze" => {
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_tmp("flv", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            let mut flv = GetId3Flv::new();
            let ok = flv.analyze(&mut g);
            let _ = fs::remove_file(&path);
            Ok(json!({
                "ok": ok,
                "fileformat": pick(&g.info, "fileformat"),
                "audio": pick(&g.info, "audio"),
                "video": pick(&g.info, "video"),
                "flv": pick(&g.info, "flv"),
                "playtime_seconds": pick(&g.info, "playtime_seconds"),
                "bitrate": pick(&g.info, "bitrate"),
                "error": pick(&g.info, "error"),
            }))
        }
        "getid3_mp3::Analyze" => {
            let op = input["op"].as_str().unwrap_or("analyze");
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let path = write_tmp("mp3", &bytes);
            let mut g = GetId3::new();
            g.openfile(&path, None);
            let mut mp3 = GetId3Mp3::new();
            let out = match op {
                "bruteforce" => {
                    let ok = mp3.get_only_mpeg_audio_info_brute_force(&mut g);
                    json!({
                        "ok": ok,
                        "fileformat": pick(&g.info, "fileformat"),
                        "audio": pick(&g.info, "audio"),
                        "mpeg": pick(&g.info, "mpeg"),
                        "error": pick(&g.info, "error"),
                    })
                }
                "freeformat" => {
                    let fl = mp3.free_format_frame_length(&mut g, 0, true);
                    json!({
                        "fl": fl,
                        "error": pick(&g.info, "error"),
                    })
                }
                _ => {
                    let ok = mp3.analyze(&mut g);
                    json!({
                        "ok": ok,
                        "fileformat": pick(&g.info, "fileformat"),
                        "mime_type": pick(&g.info, "mime_type"),
                        "audio": pick(&g.info, "audio"),
                        "mpeg": pick(&g.info, "mpeg"),
                        "playtime_seconds": pick(&g.info, "playtime_seconds"),
                        "warning": pick(&g.info, "warning"),
                        "error": pick(&g.info, "error"),
                    })
                }
            };
            let _ = fs::remove_file(&path);
            Ok(out)
        }
        "getid3_riff::Analyze" => {
            let op = input["op"].as_str().unwrap_or("analyze");
            let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
            let mut riff = GetId3Riff::new();
            match op {
                "amv" => {
                    let path = write_tmp("amv", &bytes);
                    let mut g = GetId3::new();
                    g.openfile(&path, None);
                    let parsed = riff.parse_riff_amv(&mut g, 0, bytes.len() as i64);
                    let _ = fs::remove_file(&path);
                    Ok(json!({
                        "amv": match parsed {
                            Ok(a) => php_to_json(&Value::Array(a)),
                            Err(e) => json!({"err": e}),
                        },
                        "audio": pick(&g.info, "audio"),
                        "video": pick(&g.info, "video"),
                        "playtime_seconds": pick(&g.info, "playtime_seconds"),
                    }))
                }
                "wavpack" => {
                    let mut g = GetId3::new();
                    let ok = riff.parse_wavpack_header(&mut g, &bytes);
                    Ok(json!({
                        "ok": ok,
                        "wavpack": pick(&g.info, "wavpack"),
                    }))
                }
                "riffdata" => {
                    let mut g = GetId3::new();
                    g.info.insert(Key::String(b"filenamepath".to_vec()), Value::String(b"/tmp/virtual.wav".to_vec()));
                    g.info.insert(Key::String(b"tags".to_vec()), Value::Array(PhpArray::new()));
                    g.info.insert(Key::String(b"warning".to_vec()), Value::Array(PhpArray::new()));
                    g.info.insert(Key::String(b"error".to_vec()), Value::Array(PhpArray::new()));
                    g.info.insert(Key::String(b"comments".to_vec()), Value::Array(PhpArray::new()));
                    let mut data = bytes;
                    let ret = riff.parse_riff_data(&mut g, &mut data);
                    Ok(json!({
                        "ret": ret,
                        "riff_header_size": g.info.get(&Key::String(b"riff".to_vec()))
                            .and_then(|v| match v { Value::Array(a) => a.get(&Key::String(b"header_size".to_vec())), _ => None })
                            .map(php_to_json)
                            .unwrap_or(J::Null),
                        "error": pick(&g.info, "error"),
                    }))
                }
                _ => {
                    let path = write_tmp("riff", &bytes);
                    let mut g = GetId3::new();
                    g.openfile(&path, None);
                    let ok = riff.analyze(&mut g);
                    let _ = fs::remove_file(&path);
                    Ok(json!({
                        "ok": ok,
                        "fileformat": pick(&g.info, "fileformat"),
                        "audio": pick(&g.info, "audio"),
                        "riff": pick(&g.info, "riff"),
                        "playtime_seconds": pick(&g.info, "playtime_seconds"),
                        "warning": pick(&g.info, "warning"),
                        "error": pick(&g.info, "error"),
                    }))
                }
            }
        }
        "getid3_asf::Analyze" => {
            let op = input["op"].as_str().unwrap_or("analyze");
            let mut asf = GetId3Asf::new();
            match op {
                "helpers" => {
                    let trim_in = hex_decode(input["trim_hex"].as_str().unwrap_or(""));
                    let trim_out = String::from_utf8_lossy(&GetId3Asf::trim_convert(&trim_in)).into_owned();
                    let pic_in = hex_decode(input["wmpic_hex"].as_str().unwrap_or(""));
                    let mut g = GetId3::new();
                    let pic_out = asf.asf_wm_picture(&mut g, &pic_in);
                    Ok(json!({
                        "trim_out": trim_out,
                        "pic_out": php_to_json(&Value::Array(pic_out)),
                    }))
                }
                _ => {
                    let bytes = hex_decode(input["hex"].as_str().unwrap_or(""));
                    let path = write_tmp("asf", &bytes);
                    let mut g = GetId3::new();
                    g.openfile(&path, None);
                    let ok = asf.analyze(&mut g);
                    let _ = fs::remove_file(&path);
                    Ok(json!({
                        "ok": ok,
                        "fileformat": pick(&g.info, "fileformat"),
                        "audio": pick(&g.info, "audio"),
                        "asf": pick(&g.info, "asf"),
                        "playtime_seconds": pick(&g.info, "playtime_seconds"),
                        "bitrate": pick(&g.info, "bitrate"),
                        "error": pick(&g.info, "error"),
                    }))
                }
            }
        }
        other => Err(format!("unknown vector function {other}").into()),
    }
}
