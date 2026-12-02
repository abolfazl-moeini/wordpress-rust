//! Differential vector replay for PclZip add, extract, delete, merge, and duplicate operations.

use std::collections::BTreeMap;
use std::fs::{self, FileTimes, OpenOptions};
use std::io::{Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use serde_json::{Map, Value as Json, json};
use wprs_media::pclzip_archive::{
    PCLZIP_ATT_FILE_CONTENT, PCLZIP_ATT_FILE_MTIME, PCLZIP_ATT_FILE_NAME, PCLZIP_OPT_ADD_COMMENT,
    PCLZIP_OPT_BY_INDEX, PCLZIP_OPT_BY_NAME, PCLZIP_OPT_BY_PREG, PCLZIP_OPT_COMMENT,
    PCLZIP_OPT_EXTRACT_AS_STRING, PCLZIP_OPT_EXTRACT_IN_OUTPUT, PCLZIP_OPT_NO_COMPRESSION,
    PCLZIP_OPT_PATH, PCLZIP_OPT_PREPEND_COMMENT, PCLZIP_OPT_REMOVE_ALL_PATH,
    PCLZIP_OPT_REPLACE_NEWER, PCLZIP_OPT_TEMP_FILE_ON, PclZipArchive,
};
use wprs_php::{Key, PhpArray, Value};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn make_tmpdir() -> String {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = format!(
        "{}/wprs_pzops_rs_{pid}_{seq}",
        std::env::temp_dir().to_string_lossy().trim_end_matches('/')
    );
    let _ = fs::create_dir_all(&dir);
    dir
}

fn norm_json(v: Json, dir: &str) -> Json {
    match v {
        Json::String(s) => Json::String(s.replace(dir, "<TMP>")),
        Json::Array(a) => Json::Array(a.into_iter().map(|x| norm_json(x, dir)).collect()),
        Json::Object(m) => Json::Object(
            m.into_iter()
                .map(|(k, x)| (k.replace(dir, "<TMP>"), norm_json(x, dir)))
                .collect(),
        ),
        other => other,
    }
}

fn key(s: &str) -> Key {
    Key::String(s.as_bytes().to_vec())
}

fn s(bytes: &[u8]) -> Value {
    Value::String(bytes.to_vec())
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
        Json::String(st) => Value::String(st.as_bytes().to_vec()),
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

fn make_zip(zip_path: &str, files: &Json, comment: &str, no_comp: bool) {
    let mut pz = PclZipArchive::new(zip_path);
    let mut entries = PhpArray::new();
    if let Some(arr) = files.as_array() {
        for (i, f) in arr.iter().enumerate() {
            let mut e = PhpArray::new();
            e.insert(
                Key::Int(PCLZIP_ATT_FILE_NAME),
                s(f["name"].as_str().unwrap_or("").as_bytes()),
            );
            e.insert(
                Key::Int(PCLZIP_ATT_FILE_CONTENT),
                s(f["content"].as_str().unwrap_or("").as_bytes()),
            );
            e.insert(
                Key::Int(PCLZIP_ATT_FILE_MTIME),
                Value::Int(f["mtime"].as_i64().unwrap_or(0)),
            );
            entries.insert(Key::Int(i as i64), Value::Array(e));
        }
    }
    let mut extra = Vec::new();
    if no_comp {
        extra.push(Value::Int(PCLZIP_OPT_NO_COMPRESSION));
    }
    if !comment.is_empty() {
        extra.push(Value::Int(PCLZIP_OPT_COMMENT));
        extra.push(s(comment.as_bytes()));
    }
    let _ = pz.create(&Value::Array(entries), &extra);
}

fn collect_files(root: &Path, cur: &Path, out: &mut BTreeMap<String, String>) {
    let Ok(rd) = fs::read_dir(cur) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_files(root, &p, out);
        } else if p.is_file() {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            let content = fs::read_to_string(&p).unwrap_or_default();
            out.insert(rel, content);
        }
    }
}

fn list_files_json(dir: &str) -> Json {
    let mut map = BTreeMap::new();
    collect_files(Path::new(dir), Path::new(dir), &mut map);
    if map.is_empty() {
        Json::Array(Vec::new())
    } else {
        let mut m = Map::new();
        for (k, v) in map {
            m.insert(k, Json::String(v));
        }
        Json::Object(m)
    }
}

fn vec_to_json(list: &[PhpArray]) -> Json {
    Json::Array(
        list.iter()
            .map(|a| php_to_json(&Value::Array(a.clone())))
            .collect(),
    )
}

pub fn replay(function: &str, prog: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let dir = make_tmpdir();
    let out = replay_in_dir(function, &prog, &dir);
    let _ = fs::remove_dir_all(&dir);
    Ok(out)
}

fn replay_in_dir(function: &str, prog: &Json, dir: &str) -> Json {
    let raw = match function {
        "PclZip::privAddFileUsingTempFile" => {
            let zip = format!("{dir}/t.zip");
            let mut pz = PclZipArchive::new(&zip);
            pz.priv_open_fd("wb");
            let name = prog["name"].as_str().unwrap_or("");
            let fpath = format!("{dir}/{name}");
            let missing = prog["missing"].as_bool().unwrap_or(false);
            let content = prog["content"].as_str().unwrap_or("");
            if !missing {
                let _ = fs::write(&fpath, content);
            }
            let mut descr = PhpArray::new();
            descr.insert(key("filename"), s(fpath.as_bytes()));
            descr.insert(key("stored_filename"), s(name.as_bytes()));
            descr.insert(key("type"), s(b"file"));

            let mut hdr = PhpArray::new();
            hdr.insert(key("version"), Value::Int(20));
            hdr.insert(key("version_extracted"), Value::Int(10));
            hdr.insert(key("flag"), Value::Int(0));
            hdr.insert(key("compression"), Value::Int(0));
            hdr.insert(key("crc"), Value::Int(0));
            hdr.insert(key("compressed_size"), Value::Int(0));
            hdr.insert(
                key("size"),
                Value::Int(if missing { 0 } else { content.len() as i64 }),
            );
            hdr.insert(key("filename_len"), Value::Int(name.len() as i64));
            hdr.insert(key("extra_len"), Value::Int(0));
            hdr.insert(key("comment_len"), Value::Int(0));
            hdr.insert(key("disk"), Value::Int(0));
            hdr.insert(key("internal"), Value::Int(0));
            hdr.insert(key("external"), Value::Int(0));
            hdr.insert(key("offset"), Value::Int(0));
            hdr.insert(key("filename"), s(fpath.as_bytes()));
            hdr.insert(key("stored_filename"), s(name.as_bytes()));
            hdr.insert(key("extra"), s(b""));
            hdr.insert(key("comment"), s(b""));
            hdr.insert(
                key("mtime"),
                Value::Int(prog["mtime"].as_i64().unwrap_or(0)),
            );
            hdr.insert(key("status"), s(b"ok"));
            hdr.insert(key("index"), Value::Int(-1));

            let opts = PhpArray::new();
            let ret = pz.priv_add_file_using_temp_file(&descr, &mut hdr, &opts);
            pz.priv_close_fd();
            json!({
                "ret": ret,
                "code": pz.error_code(),
                "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
                "compression": hdr.get(&key("compression")).map(Value::to_int).unwrap_or(0),
                "crc": hdr.get(&key("crc")).map(Value::to_int).unwrap_or(0),
                "has_comp": hdr.get(&key("compressed_size")).map(Value::to_int).unwrap_or(0) > 0,
            })
        }

        "PclZip::privAddFile" => {
            let zip = format!("{dir}/af.zip");
            let mut pz = PclZipArchive::new(&zip);
            pz.priv_open_fd("wb");
            let ty = prog["type"].as_str().unwrap_or("virtual_file");
            let raw_name = prog["name"].as_str().unwrap_or("");
            let fname = if ty == "file" {
                let p = format!("{dir}/{raw_name}");
                let _ = fs::write(&p, prog["content"].as_str().unwrap_or(""));
                p
            } else if ty == "folder" {
                let p = format!("{dir}/{raw_name}");
                let _ = fs::create_dir_all(&p);
                p
            } else {
                raw_name.to_owned()
            };
            let mut descr = PhpArray::new();
            descr.insert(key("filename"), s(fname.as_bytes()));
            descr.insert(
                key("stored_filename"),
                s(prog["stored"].as_str().unwrap_or("").as_bytes()),
            );
            descr.insert(key("type"), s(ty.as_bytes()));
            if ty == "virtual_file"
                && let Some(c) = prog.get("content").and_then(Json::as_str)
            {
                descr.insert(key("content"), s(c.as_bytes()));
            }
            if let Some(m) = prog.get("mtime").and_then(Json::as_i64) {
                descr.insert(key("mtime"), Value::Int(m));
            }
            let mut opts = PhpArray::new();
            if prog["no_comp"].as_bool().unwrap_or(false) {
                opts.insert(Key::Int(PCLZIP_OPT_NO_COMPRESSION), Value::Bool(true));
            }
            if prog["temp_on"].as_bool().unwrap_or(false) {
                opts.insert(Key::Int(PCLZIP_OPT_TEMP_FILE_ON), Value::Bool(true));
            }
            let mut hdr = PhpArray::new();
            let ret = pz.priv_add_file(&descr, &mut hdr, &opts);
            pz.priv_close_fd();
            json!({
                "ret": ret,
                "code": pz.error_code(),
                "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
                "status": hdr.get(&key("status")).map(php_to_json).unwrap_or(Json::Null),
                "stored_filename": hdr.get(&key("stored_filename")).map(php_to_json).unwrap_or(Json::Null),
                "size": hdr.get(&key("size")).map(php_to_json).unwrap_or(Json::Null),
                "compression": hdr.get(&key("compression")).map(php_to_json).unwrap_or(Json::Null),
                "crc": hdr.get(&key("crc")).map(php_to_json).unwrap_or(Json::Null),
            })
        }

        "PclZip::privAddFileList" => {
            let zip = format!("{dir}/afl.zip");
            let mut pz = PclZipArchive::new(&zip);
            pz.priv_open_fd("wb");
            let mut descrs = Vec::new();
            if let Some(m) = prog.get("missing_real").and_then(Json::as_str) {
                let mut d = PhpArray::new();
                d.insert(key("filename"), s(format!("{dir}/{m}").as_bytes()));
                d.insert(key("stored_filename"), s(m.as_bytes()));
                d.insert(key("type"), s(b"file"));
                descrs.push(d);
            } else if let Some(arr) = prog["files"].as_array() {
                for f in arr {
                    let mut d = PhpArray::new();
                    let name = f["name"].as_str().unwrap_or("");
                    d.insert(key("filename"), s(name.as_bytes()));
                    d.insert(key("stored_filename"), s(name.as_bytes()));
                    d.insert(key("type"), s(b"virtual_file"));
                    d.insert(
                        key("content"),
                        s(f["content"].as_str().unwrap_or("").as_bytes()),
                    );
                    d.insert(key("mtime"), Value::Int(f["mtime"].as_i64().unwrap_or(0)));
                    descrs.push(d);
                }
            }
            let mut opts = PhpArray::new();
            if prog["no_comp"].as_bool().unwrap_or(false) {
                opts.insert(Key::Int(PCLZIP_OPT_NO_COMPRESSION), Value::Bool(true));
            }
            let mut res_list = Vec::new();
            let ret = pz.priv_add_file_list(&descrs, &mut res_list, &opts);
            pz.priv_close_fd();
            let items: Vec<Json> = res_list
                .iter()
                .map(|h| {
                    json!({
                        "stored_filename": h.get(&key("stored_filename")).map(php_to_json).unwrap_or(Json::Null),
                        "size": h.get(&key("size")).map(php_to_json).unwrap_or(Json::Null),
                        "status": h.get(&key("status")).map(php_to_json).unwrap_or(Json::Null),
                    })
                })
                .collect();
            json!({
                "ret": ret,
                "code": pz.error_code(),
                "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
                "items": items,
            })
        }

        "PclZip::privAddList" => {
            let zip = format!("{dir}/al.zip");
            let mut pz = PclZipArchive::new(&zip);
            pz.priv_open_fd("wb");
            let mut descrs = Vec::new();
            if let Some(arr) = prog["files"].as_array() {
                for f in arr {
                    let mut d = PhpArray::new();
                    let name = f["name"].as_str().unwrap_or("");
                    d.insert(key("filename"), s(name.as_bytes()));
                    d.insert(key("stored_filename"), s(name.as_bytes()));
                    d.insert(key("type"), s(b"virtual_file"));
                    d.insert(
                        key("content"),
                        s(f["content"].as_str().unwrap_or("").as_bytes()),
                    );
                    d.insert(key("mtime"), Value::Int(f["mtime"].as_i64().unwrap_or(0)));
                    descrs.push(d);
                }
            }
            let mut opts = PhpArray::new();
            opts.insert(Key::Int(PCLZIP_OPT_NO_COMPRESSION), Value::Bool(true));
            if let Some(c) = prog.get("comment").and_then(Json::as_str)
                && !c.is_empty()
            {
                opts.insert(Key::Int(PCLZIP_OPT_COMMENT), s(c.as_bytes()));
            }
            let mut res_list = Vec::new();
            let ret = pz.priv_add_list(&descrs, &mut res_list, &opts);
            pz.priv_close_fd();
            json!({
                "ret": ret,
                "props": php_to_json(&pz.properties()),
                "list": php_to_json(&pz.list_content()),
            })
        }

        "PclZip::privAdd" => {
            let zip = format!("{dir}/pa.zip");
            if !prog["initial"].is_null() {
                make_zip(
                    &zip,
                    &prog["initial"],
                    prog["initial_comment"].as_str().unwrap_or(""),
                    true,
                );
            }
            let mut pz = PclZipArchive::new(&zip);
            let mut descrs = Vec::new();
            if let Some(arr) = prog["add"].as_array() {
                for f in arr {
                    let mut d = PhpArray::new();
                    let name = f["name"].as_str().unwrap_or("");
                    d.insert(key("filename"), s(name.as_bytes()));
                    d.insert(key("stored_filename"), s(name.as_bytes()));
                    d.insert(key("type"), s(b"virtual_file"));
                    d.insert(
                        key("content"),
                        s(f["content"].as_str().unwrap_or("").as_bytes()),
                    );
                    d.insert(key("mtime"), Value::Int(f["mtime"].as_i64().unwrap_or(0)));
                    descrs.push(d);
                }
            }
            let mut opts = PhpArray::new();
            opts.insert(Key::Int(PCLZIP_OPT_NO_COMPRESSION), Value::Bool(true));
            if let Some(c) = prog.get("add_comment").and_then(Json::as_str)
                && !c.is_empty()
            {
                opts.insert(Key::Int(PCLZIP_OPT_ADD_COMMENT), s(c.as_bytes()));
            }
            if let Some(c) = prog.get("comment").and_then(Json::as_str)
                && !c.is_empty()
            {
                opts.insert(Key::Int(PCLZIP_OPT_COMMENT), s(c.as_bytes()));
            }
            let mut res_list = Vec::new();
            let ret = pz.priv_add(&descrs, &mut res_list, &opts);
            json!({
                "ret": ret,
                "props": php_to_json(&pz.properties()),
                "list": php_to_json(&pz.list_content()),
            })
        }

        "PclZip::add" => {
            let zip = format!("{dir}/add.zip");
            if let Some(inv) = prog.get("invalid_filelist") {
                let mut pz = PclZipArchive::new(&zip);
                let ret = pz.add(&json_to_php(inv), &[]);
                return norm_json(
                    json!({
                        "ret": php_to_json(&ret),
                        "code": pz.error_code(),
                        "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
                    }),
                    dir,
                );
            }
            if !prog["initial"].is_null() {
                make_zip(&zip, &prog["initial"], "base", true);
            }
            let mut pz = PclZipArchive::new(&zip);
            let mut entries = PhpArray::new();
            if let Some(arr) = prog["add"].as_array() {
                for (i, f) in arr.iter().enumerate() {
                    let mut e = PhpArray::new();
                    e.insert(
                        Key::Int(PCLZIP_ATT_FILE_NAME),
                        s(f["name"].as_str().unwrap_or("").as_bytes()),
                    );
                    e.insert(
                        Key::Int(PCLZIP_ATT_FILE_CONTENT),
                        s(f["content"].as_str().unwrap_or("").as_bytes()),
                    );
                    e.insert(
                        Key::Int(PCLZIP_ATT_FILE_MTIME),
                        Value::Int(f["mtime"].as_i64().unwrap_or(0)),
                    );
                    entries.insert(Key::Int(i as i64), Value::Array(e));
                }
            }
            let mut extra = vec![Value::Int(PCLZIP_OPT_NO_COMPRESSION)];
            if let Some(c) = prog.get("prepend_comment").and_then(Json::as_str)
                && !c.is_empty()
            {
                extra.push(Value::Int(PCLZIP_OPT_PREPEND_COMMENT));
                extra.push(s(c.as_bytes()));
            }
            if let Some(c) = prog.get("comment").and_then(Json::as_str)
                && !c.is_empty()
            {
                extra.push(Value::Int(PCLZIP_OPT_COMMENT));
                extra.push(s(c.as_bytes()));
            }
            let ret = pz.add(&Value::Array(entries), &extra);
            let ret_count = match &ret {
                Value::Array(a) => json!(a.iter().count()),
                other => php_to_json(other),
            };
            json!({
                "ret_count": ret_count,
                "props": php_to_json(&pz.properties()),
                "list": php_to_json(&pz.list_content()),
            })
        }

        "PclZip::privExtractFileUsingTempFile" => {
            let zip = format!("{dir}/etf.zip");
            make_zip(&zip, &Json::Array(vec![prog.clone()]), "", false);
            let mut pz = PclZipArchive::new(&zip);
            pz.priv_open_fd("rb");
            let mut cdir = PhpArray::new();
            pz.priv_read_end_central_dir(&mut cdir);
            let cdir_off = cdir.get(&key("offset")).map(Value::to_int).unwrap_or(0) as u64;
            if let Some(fd) = pz.fd.as_mut() {
                let _ = fd.seek(SeekFrom::Start(cdir_off));
            }
            let mut hdr = PhpArray::new();
            pz.priv_read_central_file_header(&mut hdr);
            let f_off = hdr.get(&key("offset")).map(Value::to_int).unwrap_or(0) as u64;
            if let Some(fd) = pz.fd.as_mut() {
                let _ = fd.seek(SeekFrom::Start(f_off));
            }
            let mut lhdr = PhpArray::new();
            pz.priv_read_file_header(&mut lhdr);
            let dest = format!("{dir}/out.txt");
            hdr.insert(key("filename"), s(dest.as_bytes()));
            let opts = PhpArray::new();
            let ret = pz.priv_extract_file_using_temp_file(&mut hdr, &opts);
            pz.priv_close_fd();
            let content = fs::read_to_string(&dest)
                .ok()
                .map(Json::String)
                .unwrap_or(Json::Null);
            json!({
                "ret": ret,
                "status": hdr.get(&key("status")).map(php_to_json).unwrap_or(Json::Null),
                "content": content,
            })
        }

        "PclZip::privExtractFileInOutput" => {
            let zip = format!("{dir}/eio.zip");
            make_zip(
                &zip,
                &Json::Array(vec![prog.clone()]),
                "",
                prog["no_comp"].as_bool().unwrap_or(false),
            );
            let mut pz = PclZipArchive::new(&zip);
            pz.priv_open_fd("rb");
            let mut cdir = PhpArray::new();
            pz.priv_read_end_central_dir(&mut cdir);
            let cdir_off = cdir.get(&key("offset")).map(Value::to_int).unwrap_or(0) as u64;
            if let Some(fd) = pz.fd.as_mut() {
                let _ = fd.seek(SeekFrom::Start(cdir_off));
            }
            let mut hdr = PhpArray::new();
            pz.priv_read_central_file_header(&mut hdr);
            let f_off = hdr.get(&key("offset")).map(Value::to_int).unwrap_or(0) as u64;
            if let Some(fd) = pz.fd.as_mut() {
                let _ = fd.seek(SeekFrom::Start(f_off));
            }
            let opts = PhpArray::new();
            let mut out_bytes = Vec::new();
            let ret = pz.priv_extract_file_in_output(&mut hdr, &opts, &mut out_bytes);
            pz.priv_close_fd();
            json!({
                "ret": ret,
                "status": hdr.get(&key("status")).map(php_to_json).unwrap_or(Json::Null),
                "output": String::from_utf8_lossy(&out_bytes),
            })
        }

        "PclZip::privExtractFileAsString" => {
            let zip = format!("{dir}/eas.zip");
            make_zip(
                &zip,
                &Json::Array(vec![prog.clone()]),
                "",
                prog["no_comp"].as_bool().unwrap_or(false),
            );
            let mut pz = PclZipArchive::new(&zip);
            pz.priv_open_fd("rb");
            let mut cdir = PhpArray::new();
            pz.priv_read_end_central_dir(&mut cdir);
            let cdir_off = cdir.get(&key("offset")).map(Value::to_int).unwrap_or(0) as u64;
            if let Some(fd) = pz.fd.as_mut() {
                let _ = fd.seek(SeekFrom::Start(cdir_off));
            }
            let mut hdr = PhpArray::new();
            pz.priv_read_central_file_header(&mut hdr);
            let f_off = hdr.get(&key("offset")).map(Value::to_int).unwrap_or(0) as u64;
            if let Some(fd) = pz.fd.as_mut() {
                let _ = fd.seek(SeekFrom::Start(f_off));
            }
            let mut out_str = Vec::new();
            let opts = PhpArray::new();
            let ret = pz.priv_extract_file_as_string(&mut hdr, &mut out_str, &opts);
            pz.priv_close_fd();
            json!({
                "ret": ret,
                "status": hdr.get(&key("status")).map(php_to_json).unwrap_or(Json::Null),
                "content": String::from_utf8_lossy(&out_str),
            })
        }

        "PclZip::privExtractFile" => {
            let zip = format!("{dir}/ef.zip");
            make_zip(
                &zip,
                &Json::Array(vec![prog.clone()]),
                "",
                prog["no_comp"].as_bool().unwrap_or(false),
            );
            let out_dir = format!("{dir}/out");
            let _ = fs::create_dir_all(&out_dir);
            if prog["pre_existing_newer"].as_bool().unwrap_or(false) {
                let _ = fs::create_dir_all(format!("{out_dir}/sub"));
                let target = format!("{out_dir}/sub/doc.txt");
                let _ = fs::write(&target, "EXISTING NEWER");
                if let Ok(f) = OpenOptions::new().write(true).open(&target) {
                    let ts = UNIX_EPOCH
                        + Duration::from_secs((prog["mtime"].as_i64().unwrap_or(0) + 3600) as u64);
                    let _ = f.set_times(FileTimes::new().set_modified(ts));
                }
            }
            if prog["pre_existing_dir"].as_bool().unwrap_or(false) {
                let _ = fs::create_dir_all(format!("{out_dir}/sub/doc.txt"));
            }
            let mut pz = PclZipArchive::new(&zip);
            pz.priv_open_fd("rb");
            let mut cdir = PhpArray::new();
            pz.priv_read_end_central_dir(&mut cdir);
            let cdir_off = cdir.get(&key("offset")).map(Value::to_int).unwrap_or(0) as u64;
            if let Some(fd) = pz.fd.as_mut() {
                let _ = fd.seek(SeekFrom::Start(cdir_off));
            }
            let mut hdr = PhpArray::new();
            pz.priv_read_central_file_header(&mut hdr);
            let f_off = hdr.get(&key("offset")).map(Value::to_int).unwrap_or(0) as u64;
            if let Some(fd) = pz.fd.as_mut() {
                let _ = fd.seek(SeekFrom::Start(f_off));
            }
            let mut opts = PhpArray::new();
            if prog["replace_newer"].as_bool().unwrap_or(false) {
                opts.insert(Key::Int(PCLZIP_OPT_REPLACE_NEWER), Value::Bool(true));
            }
            let remove_path = prog["remove_path"].as_str().unwrap_or("");
            let remove_all = prog["remove_all"].as_bool().unwrap_or(false);
            let ret = pz.priv_extract_file(&mut hdr, &out_dir, remove_path, remove_all, &opts);
            pz.priv_close_fd();
            json!({
                "ret": ret,
                "status": hdr.get(&key("status")).map(php_to_json).unwrap_or(Json::Null),
                "filename": hdr.get(&key("filename")).map(php_to_json).unwrap_or(Json::Null),
                "files": list_files_json(&out_dir),
            })
        }

        "PclZip::privExtractByRule" => {
            let zip = format!("{dir}/ebr.zip");
            make_zip(&zip, &prog["files"], "", true);
            let out_dir = format!("{dir}/out");
            let _ = fs::create_dir_all(&out_dir);
            let mut pz = PclZipArchive::new(&zip);
            let mut opts = PhpArray::new();
            opts.insert(Key::Int(PCLZIP_OPT_EXTRACT_AS_STRING), Value::Bool(false));
            match prog["mode"].as_str().unwrap_or("all") {
                "by_name" => {
                    opts.insert(Key::Int(PCLZIP_OPT_BY_NAME), json_to_php(&prog["names"]));
                }
                "by_preg" => {
                    opts.insert(Key::Int(PCLZIP_OPT_BY_PREG), json_to_php(&prog["preg"]));
                }
                "by_index" => {
                    let mut req = PhpArray::new();
                    req.insert(Key::Int(PCLZIP_OPT_BY_INDEX), s(b"optional"));
                    let dummy = [Value::Int(PCLZIP_OPT_BY_INDEX), json_to_php(&prog["index"])];
                    pz.priv_parse_options(&dummy, &mut opts, Some(&req), &[]);
                }
                "as_string" => {
                    opts.insert(Key::Int(PCLZIP_OPT_EXTRACT_AS_STRING), Value::Bool(true));
                }
                "in_output" => {
                    opts.insert(Key::Int(PCLZIP_OPT_EXTRACT_IN_OUTPUT), Value::Bool(true));
                    opts.insert(Key::Int(PCLZIP_OPT_BY_NAME), json_to_php(&prog["names"]));
                }
                _ => {}
            }
            let mut list = Vec::new();
            let mut output = Vec::new();
            let ret = pz.priv_extract_by_rule(&mut list, &out_dir, "", false, &opts, &mut output);
            json!({
                "ret": ret,
                "list": vec_to_json(&list),
                "output": String::from_utf8_lossy(&output),
                "files": list_files_json(&out_dir),
            })
        }

        "PclZip::extract" => {
            let zip = format!("{dir}/ex.zip");
            if prog["missing"].as_bool().unwrap_or(false) {
                let mut pz = PclZipArchive::new(&zip);
                let mut out = Vec::new();
                let ret = pz.extract(&[], &mut out);
                return norm_json(
                    json!({ "ret": php_to_json(&ret), "code": pz.error_code() }),
                    dir,
                );
            }
            make_zip(&zip, &prog["files"], "", true);
            let out_dir = format!("{dir}/out");
            let _ = fs::create_dir_all(&out_dir);
            let mut pz = PclZipArchive::new(&zip);
            let mut output = Vec::new();
            let ret = match prog["args"].as_str().unwrap_or("") {
                "all_to_dir" => pz.extract(
                    &[Value::Int(PCLZIP_OPT_PATH), s(out_dir.as_bytes())],
                    &mut output,
                ),
                "as_string_by_name" => pz.extract(
                    &[
                        Value::Int(PCLZIP_OPT_BY_NAME),
                        s(prog["name"].as_str().unwrap_or("").as_bytes()),
                        Value::Int(PCLZIP_OPT_EXTRACT_AS_STRING),
                    ],
                    &mut output,
                ),
                "in_output_by_index" => pz.extract(
                    &[
                        Value::Int(PCLZIP_OPT_BY_INDEX),
                        json_to_php(&prog["index"]),
                        Value::Int(PCLZIP_OPT_EXTRACT_IN_OUTPUT),
                    ],
                    &mut output,
                ),
                "remove_all_path" => pz.extract(
                    &[
                        Value::Int(PCLZIP_OPT_PATH),
                        s(out_dir.as_bytes()),
                        Value::Int(PCLZIP_OPT_REMOVE_ALL_PATH),
                    ],
                    &mut output,
                ),
                _ => pz.extract(&[s(out_dir.as_bytes()), s(b"sub")], &mut output),
            };
            json!({
                "ret": php_to_json(&ret),
                "output": String::from_utf8_lossy(&output),
                "files": list_files_json(&out_dir),
            })
        }

        "PclZip::extractByIndex" => {
            let zip = format!("{dir}/ebi.zip");
            if prog["missing"].as_bool().unwrap_or(false) {
                let mut pz = PclZipArchive::new(&zip);
                let mut out = Vec::new();
                let ret = pz.extract_by_index(&Value::Int(0), &[], &mut out);
                return norm_json(
                    json!({ "ret": php_to_json(&ret), "code": pz.error_code() }),
                    dir,
                );
            }
            make_zip(&zip, &prog["files"], "", true);
            let out_dir = format!("{dir}/out");
            let _ = fs::create_dir_all(&out_dir);
            let mut pz = PclZipArchive::new(&zip);
            let mut output = Vec::new();
            let idx = json_to_php(&prog["index"]);
            let ret = if prog["as_string"].as_bool().unwrap_or(false) {
                pz.extract_by_index(
                    &idx,
                    &[Value::Int(PCLZIP_OPT_EXTRACT_AS_STRING)],
                    &mut output,
                )
            } else {
                pz.extract_by_index(
                    &idx,
                    &[Value::Int(PCLZIP_OPT_PATH), s(out_dir.as_bytes())],
                    &mut output,
                )
            };
            json!({
                "ret": php_to_json(&ret),
                "code": pz.error_code(),
                "files": list_files_json(&out_dir),
            })
        }

        "PclZip::privDeleteByRule" => {
            let zip = format!("{dir}/dbr.zip");
            make_zip(&zip, &prog["files"], "", true);
            let mut pz = PclZipArchive::new(&zip);
            let mut opts = PhpArray::new();
            match prog["mode"].as_str().unwrap_or("all") {
                "by_name" => {
                    opts.insert(Key::Int(PCLZIP_OPT_BY_NAME), json_to_php(&prog["names"]));
                }
                "by_preg" => {
                    opts.insert(Key::Int(PCLZIP_OPT_BY_PREG), json_to_php(&prog["preg"]));
                }
                "by_index" => {
                    let mut req = PhpArray::new();
                    req.insert(Key::Int(PCLZIP_OPT_BY_INDEX), s(b"optional"));
                    let dummy = [Value::Int(PCLZIP_OPT_BY_INDEX), json_to_php(&prog["index"])];
                    pz.priv_parse_options(&dummy, &mut opts, Some(&req), &[]);
                }
                _ => {}
            }
            let mut list = Vec::new();
            let ret = pz.priv_delete_by_rule(&mut list, &opts);
            json!({
                "ret": ret,
                "kept": vec_to_json(&list),
                "after": php_to_json(&pz.list_content()),
            })
        }

        "PclZip::delete" => {
            let zip = format!("{dir}/del.zip");
            if prog["missing"].as_bool().unwrap_or(false) {
                let mut pz = PclZipArchive::new(&zip);
                let ret = pz.delete(&[Value::Int(PCLZIP_OPT_BY_INDEX), Value::Int(0)]);
                return norm_json(
                    json!({ "ret": php_to_json(&ret), "code": pz.error_code() }),
                    dir,
                );
            }
            make_zip(&zip, &prog["files"], "", true);
            let mut pz = PclZipArchive::new(&zip);
            let ret = match prog["mode"].as_str().unwrap_or("all") {
                "by_name" => {
                    pz.delete(&[Value::Int(PCLZIP_OPT_BY_NAME), json_to_php(&prog["names"])])
                }
                "by_index" => {
                    pz.delete(&[Value::Int(PCLZIP_OPT_BY_INDEX), json_to_php(&prog["index"])])
                }
                _ => pz.delete(&[]),
            };
            json!({
                "ret": php_to_json(&ret),
                "after": php_to_json(&pz.list_content()),
            })
        }

        "PclZip::deleteByIndex" => {
            let zip = format!("{dir}/dbi.zip");
            make_zip(&zip, &prog["files"], "", true);
            let mut pz = PclZipArchive::new(&zip);
            let ret = pz.delete_by_index(&json_to_php(&prog["index"]));
            json!({
                "ret": php_to_json(&ret),
                "after": php_to_json(&pz.list_content()),
            })
        }

        "PclZip::privDuplicate" => {
            let src = format!("{dir}/src.zip");
            let dst = format!("{dir}/dst.zip");
            if prog["src_exists"].as_bool().unwrap_or(false) {
                make_zip(&src, &prog["files"], "dup", true);
            }
            let mut pz = PclZipArchive::new(&dst);
            let ret = pz.priv_duplicate(&src);
            let dst_exists = Path::new(&dst).is_file();
            json!({
                "ret": ret,
                "dst_exists": dst_exists,
                "props": if dst_exists { php_to_json(&pz.properties()) } else { Json::Null },
                "list": if dst_exists { php_to_json(&pz.list_content()) } else { Json::Null },
            })
        }

        "PclZip::duplicate" => {
            let src = format!("{dir}/src.zip");
            let dst = format!("{dir}/dst.zip");
            let mut pz = PclZipArchive::new(&dst);
            let ret = match prog["kind"].as_str().unwrap_or("") {
                "path" => {
                    make_zip(&src, &prog["files"], "", true);
                    pz.duplicate(&s(src.as_bytes()), false)
                }
                "object" => {
                    make_zip(&src, &prog["files"], "", true);
                    pz.duplicate(&s(src.as_bytes()), true)
                }
                "missing_path" => pz.duplicate(&s(src.as_bytes()), false),
                _ => pz.duplicate(&Value::Int(999), false),
            };
            let dst_exists = Path::new(&dst).is_file();
            json!({
                "ret": ret,
                "code": pz.error_code(),
                "err": String::from_utf8_lossy(&pz.inner.error_string.to_string_bytes()),
                "list": if dst_exists { php_to_json(&pz.list_content()) } else { Json::Null },
            })
        }

        "PclZip::privMerge" => {
            let base = format!("{dir}/base.zip");
            let add = format!("{dir}/add.zip");
            if !prog["base"].is_null() {
                make_zip(
                    &base,
                    &prog["base"],
                    prog["base_comment"].as_str().unwrap_or(""),
                    true,
                );
            }
            if !prog["add"].is_null() {
                make_zip(
                    &add,
                    &prog["add"],
                    prog["add_comment"].as_str().unwrap_or(""),
                    true,
                );
            }
            let mut pz1 = PclZipArchive::new(&base);
            let mut pz2 = PclZipArchive::new(&add);
            let ret = pz1.priv_merge(&mut pz2);
            json!({
                "ret": ret,
                "props": php_to_json(&pz1.properties()),
                "list": php_to_json(&pz1.list_content()),
            })
        }

        "PclZip::merge" => {
            let base = format!("{dir}/base.zip");
            let add = format!("{dir}/add.zip");
            make_zip(&base, &prog["base"], "b", true);
            let mut pz1 = PclZipArchive::new(&base);
            let ret = match prog["kind"].as_str().unwrap_or("") {
                "path" => {
                    make_zip(&add, &prog["add"], "a", true);
                    pz1.merge(&s(add.as_bytes()), false)
                }
                "object" => {
                    make_zip(&add, &prog["add"], "a", true);
                    pz1.merge(&s(add.as_bytes()), true)
                }
                _ => pz1.merge(&Value::Int(123), false),
            };
            json!({
                "ret": ret,
                "code": pz1.error_code(),
                "err": String::from_utf8_lossy(&pz1.inner.error_string.to_string_bytes()),
                "props": php_to_json(&pz1.properties()),
                "list": php_to_json(&pz1.list_content()),
            })
        }

        other => panic!("unexpected pclzip_ops vector function: {other}"),
    };
    norm_json(raw, dir)
}
