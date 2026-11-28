//! Differential vector replay for PclZip core utilities, option/descriptor parsing, headers, and archive creation/listing.

use std::fs;
use std::io::Cursor;
use std::io::{Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value as Json, json};
use wprs_media::pclzip_archive::{
    PCLZIP_ATT_FILE_COMMENT, PCLZIP_ATT_FILE_CONTENT, PCLZIP_ATT_FILE_MTIME, PCLZIP_ATT_FILE_NAME,
    PCLZIP_OPT_COMMENT, PCLZIP_OPT_NO_COMPRESSION, PclZipArchive, util_copy_block, util_rename,
};
use wprs_php::{Key, PhpArray, Value};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn make_tmpdir() -> String {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = format!(
        "{}/wprs_pz_rs_{pid}_{seq}",
        std::env::temp_dir().to_string_lossy().trim_end_matches('/')
    );
    let _ = fs::create_dir_all(&dir);
    dir
}

fn norm_json(v: Json, dir: &str) -> Json {
    match v {
        Json::String(s) => Json::String(s.replace(dir, "<TMP>")),
        Json::Array(a) => Json::Array(a.into_iter().map(|x| norm_json(x, dir)).collect()),
        Json::Object(m) => {
            Json::Object(m.into_iter().map(|(k, x)| (k, norm_json(x, dir))).collect())
        }
        other => other,
    }
}

fn json_to_php(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Array(items) => {
            let mut arr = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                arr.insert(Key::Int(i as i64), json_to_php(item));
            }
            Value::Array(arr)
        }
        Json::Object(map) => {
            let mut arr = PhpArray::new();
            for (k, val) in map {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), json_to_php(val));
            }
            Value::Array(arr)
        }
    }
}

fn json_int_map_to_php(v: &Json) -> PhpArray {
    let mut arr = PhpArray::new();
    if let Some(map) = v.as_object() {
        for (k, val) in map {
            if let Ok(ki) = k.parse::<i64>() {
                arr.insert(Key::Int(ki), json_to_php(val));
            } else {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), json_to_php(val));
            }
        }
    }
    arr
}

fn php_to_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(bytes) => Json::String(String::from_utf8_lossy(bytes).into_owned()),
        Value::Array(arr) => {
            let is_list = arr
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, Key::Int(n) if *n == i as i64));
            if is_list {
                Json::Array(arr.iter().map(|(_, val)| php_to_json(val)).collect())
            } else {
                let mut m = Map::new();
                for (k, val) in arr.iter() {
                    let ks = match k {
                        Key::Int(n) => n.to_string(),
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    };
                    m.insert(ks, php_to_json(val));
                }
                Json::Object(m)
            }
        }
        Value::Object { class, .. } => Json::String(class.clone()),
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn make_test_zip(zip_path: &str, files: &Json, comment: &str) {
    let mut pz = PclZipArchive::new(zip_path);
    let mut entries = PhpArray::new();
    if let Some(arr) = files.as_array() {
        for (i, f) in arr.iter().enumerate() {
            let mut e = PhpArray::new();
            e.insert(
                Key::Int(PCLZIP_ATT_FILE_NAME),
                Value::String(f["name"].as_str().unwrap_or("").as_bytes().to_vec()),
            );
            e.insert(
                Key::Int(PCLZIP_ATT_FILE_CONTENT),
                Value::String(f["content"].as_str().unwrap_or("").as_bytes().to_vec()),
            );
            e.insert(
                Key::Int(PCLZIP_ATT_FILE_MTIME),
                Value::Int(f["mtime"].as_i64().unwrap_or(0)),
            );
            entries.insert(Key::Int(i as i64), Value::Array(e));
        }
    }
    let mut extra = vec![Value::Int(PCLZIP_OPT_NO_COMPRESSION)];
    if !comment.is_empty() {
        extra.push(Value::Int(PCLZIP_OPT_COMMENT));
        extra.push(Value::String(comment.as_bytes().to_vec()));
    }
    let _ = pz.create(&Value::Array(entries), &extra);
}

fn key(s: &str) -> Key {
    Key::String(s.as_bytes().to_vec())
}

pub fn replay(function: &str, prog: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let dir = make_tmpdir();
    let out = replay_in_dir(function, &prog, &dir);
    let _ = fs::remove_dir_all(&dir);
    Ok(out)
}

fn replay_in_dir(function: &str, prog: &Json, dir: &str) -> Json {
    match function {
        "PclZipUtilCopyBlock" => {
            let mut src = Cursor::new(prog["data"].as_str().unwrap_or("").as_bytes());
            let mut dst = Vec::new();
            let ret = util_copy_block(
                &mut src,
                &mut dst,
                prog["size"].as_u64().unwrap_or(0) as usize,
            );
            json!({
                "ret": ret,
                "copied": String::from_utf8_lossy(&dst),
            })
        }

        "PclZipUtilRename" => {
            let src = format!("{dir}/src.txt");
            let dst = format!("{dir}/dst.txt");
            if prog["exists"].as_bool().unwrap_or(false) {
                let _ = fs::write(&src, prog["content"].as_str().unwrap_or(""));
            }
            let ret = util_rename(&src, &dst);
            let dst_exists = Path::new(&dst).exists();
            let dst_content = if dst_exists {
                fs::read_to_string(&dst)
                    .ok()
                    .map(Json::String)
                    .unwrap_or(Json::Null)
            } else {
                Json::Null
            };
            json!({
                "ret": ret,
                "src_exists": Path::new(&src).exists(),
                "dst_exists": dst_exists,
                "dst_content": dst_content,
            })
        }

        "PclZip::privDisableMagicQuotes" => {
            let mut pz = PclZipArchive::new(&format!("{dir}/a.zip"));
            json!({"ret": pz.priv_disable_magic_quotes()})
        }

        "PclZip::privSwapBackMagicQuotes" => {
            let mut pz = PclZipArchive::new(&format!("{dir}/a.zip"));
            json!({"ret": pz.priv_swap_back_magic_quotes()})
        }

        "PclZip::privOpenFd" => {
            let path = format!("{dir}/test.zip");
            if prog["exists"].as_bool().unwrap_or(false) {
                let _ = fs::write(&path, "abc");
            }
            let mut pz = PclZipArchive::new(&path);
            if prog["already_open"].as_bool().unwrap_or(false) {
                pz.priv_open_fd("rb");
            }
            let ret = pz.priv_open_fd(prog["mode"].as_str().unwrap_or("rb"));
            let code = pz.error_code();
            let err = String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes())
                .replace(dir, "<TMP>");
            pz.priv_close_fd();
            json!({"ret": ret, "code": code, "err": err})
        }

        "PclZip::privCloseFd" => {
            let path = format!("{dir}/close.zip");
            let mut pz = PclZipArchive::new(&path);
            if prog["open_first"].as_bool().unwrap_or(false) {
                pz.priv_open_fd("wb");
            }
            let ret = pz.priv_close_fd();
            json!({"ret": ret, "fd": php_to_json(&pz.inner.zip_fd)})
        }

        "PclZip::privDirCheck" => {
            let mut pz = PclZipArchive::new(&format!("{dir}/d.zip"));
            let rel = prog["rel"].as_str().unwrap_or("");
            let target = if rel.is_empty() {
                String::new()
            } else {
                format!("{dir}/{rel}")
            };
            let ret = pz.priv_dir_check(&target, prog["is_dir"].as_bool().unwrap_or(false));
            let exists = if target.is_empty() {
                true
            } else {
                Path::new(target.trim_end_matches('/')).is_dir()
            };
            json!({"ret": ret, "exists": exists})
        }

        "PclZip::privParseOptions" => {
            let mut pz = PclZipArchive::new(&format!("{dir}/o.zip"));
            let args: Vec<Value> = prog["args"]
                .as_array()
                .map(|a| a.iter().map(json_to_php).collect())
                .unwrap_or_default();
            let req = json_int_map_to_php(&prog["req"]);
            let mut res = PhpArray::new();
            let ret = pz.priv_parse_options(&args, &mut res, Some(&req), &[]);
            json!({
                "ret": ret,
                "result": php_to_json(&Value::Array(res)),
                "code": pz.error_code(),
                "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
            })
        }

        "PclZip::privFileDescrParseAtt" => {
            let mut pz = PclZipArchive::new(&format!("{dir}/a.zip"));
            let atts = json_int_map_to_php(&prog["atts"]);
            let req = json_int_map_to_php(&prog["req"]);
            let mut descr = PhpArray::new();
            let ret = pz.priv_file_descr_parse_att(&atts, &mut descr, Some(&req));
            json!({
                "ret": ret,
                "descr": php_to_json(&Value::Array(descr)),
                "code": pz.error_code(),
                "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
            })
        }

        "PclZip::privFileDescrExpand" => {
            let mut pz = PclZipArchive::new(&format!("{dir}/e.zip"));
            let opts = json_int_map_to_php(&prog["options"]);
            let mut descrs: Vec<PhpArray> = Vec::new();
            if let Some(rf) = prog.get("real_file").and_then(Json::as_str) {
                let fp = format!("{dir}/{rf}");
                let _ = fs::write(&fp, prog["content"].as_str().unwrap_or(""));
                let mut d = PhpArray::new();
                d.insert(key("filename"), Value::String(fp.into_bytes()));
                descrs.push(d);
            } else if let Some(arr) = prog["descrs"].as_array() {
                for item in arr {
                    if let Value::Array(a) = json_to_php(item) {
                        descrs.push(a);
                    }
                }
            }
            let ret = pz.priv_file_descr_expand(&mut descrs, &opts);
            let descrs_json: Vec<Json> = descrs
                .iter()
                .map(|d| norm_json(php_to_json(&Value::Array(d.clone())), dir))
                .collect();
            let err = String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes())
                .replace(dir, "<TMP>");
            json!({
                "ret": ret,
                "descrs": descrs_json,
                "code": pz.error_code(),
                "err": err,
            })
        }

        "PclZip::privWriteFileHeader" => {
            let path = format!("{dir}/lh.zip");
            let mut pz = PclZipArchive::new(&path);
            pz.priv_open_fd("wb");
            let mut hdr = match json_to_php(prog) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let ret = pz.priv_write_file_header(&mut hdr);
            pz.priv_close_fd();
            let bytes = fs::read(&path).unwrap_or_default();
            json!({
                "ret": ret,
                "offset": hdr.get(&key("offset")).map(Value::to_int).unwrap_or(0),
                "hex": hex_encode(&bytes),
            })
        }

        "PclZip::privWriteCentralFileHeader" => {
            let path = format!("{dir}/cfh.zip");
            let mut pz = PclZipArchive::new(&path);
            pz.priv_open_fd("wb");
            let hdr = match json_to_php(prog) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let ret = pz.priv_write_central_file_header(&hdr);
            pz.priv_close_fd();
            let bytes = fs::read(&path).unwrap_or_default();
            json!({
                "ret": ret,
                "hex": hex_encode(&bytes),
            })
        }

        "PclZip::privWriteCentralHeader" => {
            let path = format!("{dir}/eocd.zip");
            let mut pz = PclZipArchive::new(&path);
            pz.priv_open_fd("wb");
            let ret = pz.priv_write_central_header(
                prog["nb"].as_u64().unwrap_or(0) as u16,
                prog["size"].as_u64().unwrap_or(0) as u32,
                prog["offset"].as_u64().unwrap_or(0) as u32,
                prog["comment"].as_str().unwrap_or("").as_bytes(),
            );
            pz.priv_close_fd();
            let bytes = fs::read(&path).unwrap_or_default();
            json!({
                "ret": ret,
                "hex": hex_encode(&bytes),
            })
        }

        "PclZip::privReadFileHeader" => {
            let path = format!("{dir}/rfh.zip");
            if prog["valid"].as_bool().unwrap_or(false) {
                make_test_zip(
                    &path,
                    &json!([{
                        "name": prog["stored_filename"],
                        "content": prog["content"],
                        "mtime": prog["mtime"],
                    }]),
                    "",
                );
            } else {
                let _ = fs::write(&path, prog["raw"].as_str().unwrap_or(""));
            }
            let mut pz = PclZipArchive::new(&path);
            pz.priv_open_fd("rb");
            let mut hdr = PhpArray::new();
            let ret = pz.priv_read_file_header(&mut hdr);
            pz.priv_close_fd();
            json!({
                "ret": ret,
                "header": php_to_json(&Value::Array(hdr)),
                "code": pz.error_code(),
                "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
            })
        }

        "PclZip::privReadCentralFileHeader" => {
            let path = format!("{dir}/rcfh.zip");
            let mut pz = if prog["valid"].as_bool().unwrap_or(false) {
                let mut pw = PclZipArchive::new(&path);
                let mut e = PhpArray::new();
                e.insert(
                    Key::Int(PCLZIP_ATT_FILE_NAME),
                    Value::String(
                        prog["stored_filename"]
                            .as_str()
                            .unwrap_or("")
                            .as_bytes()
                            .to_vec(),
                    ),
                );
                e.insert(
                    Key::Int(PCLZIP_ATT_FILE_CONTENT),
                    Value::String(prog["content"].as_str().unwrap_or("").as_bytes().to_vec()),
                );
                e.insert(
                    Key::Int(PCLZIP_ATT_FILE_MTIME),
                    Value::Int(prog["mtime"].as_i64().unwrap_or(0)),
                );
                e.insert(
                    Key::Int(PCLZIP_ATT_FILE_COMMENT),
                    Value::String(prog["comment"].as_str().unwrap_or("").as_bytes().to_vec()),
                );
                let mut entries = PhpArray::new();
                entries.insert(Key::Int(0), Value::Array(e));
                pw.create(
                    &Value::Array(entries),
                    &[Value::Int(PCLZIP_OPT_NO_COMPRESSION)],
                );
                let mut pr = PclZipArchive::new(&path);
                pr.priv_open_fd("rb");
                let mut cd = PhpArray::new();
                pr.priv_read_end_central_dir(&mut cd);
                let off = cd.get(&key("offset")).map(Value::to_int).unwrap_or(0) as u64;
                if let Some(fd) = pr.fd.as_mut() {
                    let _ = fd.seek(SeekFrom::Start(off));
                }
                pr
            } else {
                let _ = fs::write(&path, prog["raw"].as_str().unwrap_or(""));
                let mut pr = PclZipArchive::new(&path);
                pr.priv_open_fd("rb");
                pr
            };
            let mut hdr = PhpArray::new();
            let ret = pz.priv_read_central_file_header(&mut hdr);
            pz.priv_close_fd();
            json!({
                "ret": ret,
                "header": php_to_json(&Value::Array(hdr)),
                "code": pz.error_code(),
                "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
            })
        }

        "PclZip::privReadEndCentralDir" => {
            let path = format!("{dir}/reocd.zip");
            if prog["valid"].as_bool().unwrap_or(false) {
                make_test_zip(
                    &path,
                    &json!([{"name": "a.txt", "content": "hi", "mtime": prog["mtime"]}]),
                    prog["comment"].as_str().unwrap_or(""),
                );
            } else {
                let _ = fs::write(&path, prog["raw"].as_str().unwrap_or(""));
            }
            let mut pz = PclZipArchive::new(&path);
            pz.priv_open_fd("rb");
            let mut cd = PhpArray::new();
            let ret = pz.priv_read_end_central_dir(&mut cd);
            pz.priv_close_fd();
            json!({
                "ret": ret,
                "central_dir": php_to_json(&Value::Array(cd)),
                "code": pz.error_code(),
                "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
            })
        }

        "PclZip::privCheckFormat" => {
            let path = format!("{dir}/fmt.zip");
            if prog["exists"].as_bool().unwrap_or(false) {
                let _ = fs::write(&path, "zip");
            }
            let mut pz = PclZipArchive::new(&path);
            let ret = pz.priv_check_format(0);
            let err = String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes())
                .replace(dir, "<TMP>");
            json!({"ret": ret, "code": pz.error_code(), "err": err})
        }

        "PclZip::privCheckFileHeaders" => {
            let mut local = match json_to_php(&prog["local"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let central = match json_to_php(&prog["central"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let ret = PclZipArchive::priv_check_file_headers(&mut local, &central);
            json!({"ret": ret, "local": php_to_json(&Value::Array(local))})
        }

        "PclZip::privList" => {
            let path = format!("{dir}/list.zip");
            if !prog.get("missing").and_then(Json::as_bool).unwrap_or(false) {
                make_test_zip(&path, &prog["files"], "");
            }
            let mut pz = PclZipArchive::new(&path);
            let mut list = Vec::new();
            let ret = pz.priv_list(&mut list);
            let list_json: Vec<Json> = list
                .into_iter()
                .map(|a| php_to_json(&Value::Array(a)))
                .collect();
            let err = String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes())
                .replace(dir, "<TMP>");
            json!({"ret": ret, "list": list_json, "code": pz.error_code(), "err": err})
        }

        "PclZip::listContent" => {
            let path = format!("{dir}/lc.zip");
            if !prog.get("missing").and_then(Json::as_bool).unwrap_or(false) {
                make_test_zip(&path, &prog["files"], "");
            }
            let mut pz = PclZipArchive::new(&path);
            let res = pz.list_content();
            let err = String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes())
                .replace(dir, "<TMP>");
            json!({"result": php_to_json(&res), "code": pz.error_code(), "err": err})
        }

        "PclZip::properties" => {
            let path = format!("{dir}/prop.zip");
            if !prog.get("missing").and_then(Json::as_bool).unwrap_or(false) {
                make_test_zip(
                    &path,
                    &prog["files"],
                    prog["comment"].as_str().unwrap_or(""),
                );
            }
            let mut pz = PclZipArchive::new(&path);
            let res = pz.properties();
            let err = String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes())
                .replace(dir, "<TMP>");
            json!({"result": php_to_json(&res), "code": pz.error_code(), "err": err})
        }

        "PclZip::privCreate" => {
            let path = format!("{dir}/pcreate.zip");
            let mut pz = PclZipArchive::new(&path);
            let mut descrs = Vec::new();
            if let Some(arr) = prog["files"].as_array() {
                for f in arr {
                    let mut d = PhpArray::new();
                    let name = f["name"].as_str().unwrap_or("").as_bytes().to_vec();
                    d.insert(key("filename"), Value::String(name.clone()));
                    d.insert(key("stored_filename"), Value::String(name));
                    d.insert(key("type"), Value::String(b"virtual_file".to_vec()));
                    d.insert(
                        key("content"),
                        Value::String(f["content"].as_str().unwrap_or("").as_bytes().to_vec()),
                    );
                    d.insert(key("mtime"), Value::Int(f["mtime"].as_i64().unwrap_or(0)));
                    descrs.push(d);
                }
            }
            let mut opts = PhpArray::new();
            opts.insert(Key::Int(PCLZIP_OPT_NO_COMPRESSION), Value::Bool(true));
            let comment = prog["comment"].as_str().unwrap_or("");
            if !comment.is_empty() {
                opts.insert(
                    Key::Int(PCLZIP_OPT_COMMENT),
                    Value::String(comment.as_bytes().to_vec()),
                );
            }
            let mut res_list = Vec::new();
            let ret = pz.priv_create(&descrs, &mut res_list, &opts);
            let res_json: Vec<Json> = res_list
                .into_iter()
                .map(|a| php_to_json(&Value::Array(a)))
                .collect();
            let props = pz.properties();
            let list = pz.list_content();
            json!({
                "ret": ret,
                "result": res_json,
                "props": php_to_json(&props),
                "list": php_to_json(&list),
            })
        }

        "PclZip::create" => {
            let path = format!("{dir}/create.zip");
            let mut pz = PclZipArchive::new(&path);
            if let Some(bad) = prog.get("invalid_filelist") {
                let res = pz.create(&json_to_php(bad), &[]);
                return json!({
                    "result": php_to_json(&res),
                    "code": pz.error_code(),
                    "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
                });
            }
            let mut entries = PhpArray::new();
            if let Some(arr) = prog["files"].as_array() {
                for (i, f) in arr.iter().enumerate() {
                    let mut e = PhpArray::new();
                    e.insert(
                        Key::Int(PCLZIP_ATT_FILE_NAME),
                        Value::String(f["name"].as_str().unwrap_or("").as_bytes().to_vec()),
                    );
                    e.insert(
                        Key::Int(PCLZIP_ATT_FILE_CONTENT),
                        Value::String(f["content"].as_str().unwrap_or("").as_bytes().to_vec()),
                    );
                    e.insert(
                        Key::Int(PCLZIP_ATT_FILE_MTIME),
                        Value::Int(f["mtime"].as_i64().unwrap_or(0)),
                    );
                    entries.insert(Key::Int(i as i64), Value::Array(e));
                }
            }
            let mut extra = vec![Value::Int(PCLZIP_OPT_NO_COMPRESSION)];
            let comment = prog["comment"].as_str().unwrap_or("");
            if !comment.is_empty() {
                extra.push(Value::Int(PCLZIP_OPT_COMMENT));
                extra.push(Value::String(comment.as_bytes().to_vec()));
            }
            let res = pz.create(&Value::Array(entries), &extra);
            let props = pz.properties();
            let list = pz.list_content();
            json!({
                "result": php_to_json(&res),
                "props": php_to_json(&props),
                "list": php_to_json(&list),
            })
        }

        other => json!({"error": format!("Unknown function: {other}")}),
    }
}
