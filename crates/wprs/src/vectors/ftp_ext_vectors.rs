//! Differential vectors for remaining `ftp_base`, `ftp_pure`, and `ftp_sockets` methods.

use std::collections::{BTreeMap, VecDeque};
use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value, json};
use wprs_admin::class_ftp::{
    ASCII, FtpBase, FtpError, ListingEntry, ListingVal, OS_UNIX, ParseListingResult, Reply,
    Transport,
};
use wprs_admin::class_ftp_transports::{FtpPure, FtpSockets};

const NOW: i64 = 1_700_000_000;
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct ExtScript {
    replies: VecDeque<Value>,
    data: Value,
    data_queue: VecDeque<Value>,
    prepare: bool,
    connect_ok: bool,
    write_ok: bool,
    timeout_ok: bool,
    events: Vec<Value>,
    output: String,
    year_utc: i32,
}

impl ExtScript {
    fn next_reply(&mut self) -> Option<Reply> {
        let reply = self
            .replies
            .pop_front()
            .expect("missing scripted FTP reply");
        Some(Reply {
            code: reply.get(0)?.as_i64()?,
            message: reply[1].as_str().unwrap_or_default().into(),
        })
    }

    fn next_data(&mut self) -> Option<String> {
        let v = self
            .data_queue
            .pop_front()
            .unwrap_or_else(|| self.data.clone());
        v.as_str().map(str::to_owned)
    }
}

impl Transport for ExtScript {
    fn execute(&mut self, command: &str, action: &str) -> Option<Reply> {
        self.events.push(json!(["execute", command, action]));
        self.next_reply()
    }

    fn read_reply(&mut self, action: &str) -> Option<Reply> {
        self.events.push(json!(["read", action]));
        self.next_reply()
    }

    fn prepare_data(&mut self) -> bool {
        self.events.push(json!(["prepare", ASCII]));
        self.prepare
    }

    fn prepare_data_mode(&mut self, mode: i64) -> bool {
        self.events.push(json!(["prepare", mode]));
        self.prepare
    }

    fn read_data(&mut self) -> Option<String> {
        self.events.push(json!(["data_read", ASCII]));
        self.next_data()
    }

    fn read_data_to_writer(&mut self, mode: i64, writer: &mut dyn Write) -> Option<usize> {
        self.events.push(json!(["data_read", mode]));
        let data = self.next_data()?;
        writer.write_all(data.as_bytes()).ok()?;
        Some(data.len())
    }

    fn write_data_from_reader(&mut self, mode: i64, reader: &mut dyn Read) -> bool {
        let mut buf = String::new();
        let _ = reader.read_to_string(&mut buf);
        self.events.push(json!(["data_write", mode, buf]));
        self.write_ok
    }

    fn close_data(&mut self) {
        self.events.push(json!(["close_data"]));
    }

    fn close(&mut self) {
        self.events.push(json!(["close"]));
    }

    fn set_timeout(&mut self, seconds: i64) -> bool {
        self.events.push(json!(["timeout", seconds]));
        self.timeout_ok
    }

    fn message(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn timestamp(&self) -> i64 {
        NOW
    }

    fn connect(&mut self, host: &str, port: i64) -> bool {
        self.events.push(json!(["connect", host, port]));
        self.connect_ok
    }

    fn current_year_utc(&self) -> i32 {
        self.year_utc
    }
}

fn current_utc_year() -> i32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(NOW);
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2)) as i32
}

fn ftp_error_json(error: FtpError) -> Value {
    json!({
        "time": error.time == NOW,
        "fctname": error.action,
        "msg": error.message,
        "desc": error.description.map_or(json!(false), |v| json!(v)),
    })
}

fn listing_entry_json(entry: ListingEntry) -> Value {
    let mut map = Map::new();
    for (k, v) in entry {
        let jv = match v {
            ListingVal::Bool(b) => json!(b),
            ListingVal::Int(n) => json!(n),
            ListingVal::Str(s) => json!(s),
            ListingVal::Null => Value::Null,
        };
        map.insert(k, jv);
    }
    Value::Object(map)
}

fn parse_listing_json(res: ParseListingResult) -> Value {
    match res {
        ParseListingResult::Null => Value::Null,
        ParseListingResult::Empty => json!(""),
        ParseListingResult::Entry(e) => listing_entry_json(e),
    }
}

fn replace_tmp(v: &Value, tmp: &str) -> Value {
    match v {
        Value::String(s) => Value::String(s.replace("$TMP", tmp)),
        Value::Array(arr) => Value::Array(arr.iter().map(|x| replace_tmp(x, tmp)).collect()),
        other => other.clone(),
    }
}

fn norm_tmp(v: Value, tmp: &str, real_tmp: &str) -> Value {
    match v {
        Value::String(mut s) => {
            if !real_tmp.is_empty() && real_tmp != tmp {
                s = s.replace(real_tmp, "<TMP>");
            }
            Value::String(s.replace(tmp, "<TMP>"))
        }
        Value::Array(arr) => Value::Array(
            arr.into_iter()
                .map(|x| norm_tmp(x, tmp, real_tmp))
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, x)| (k, norm_tmp(x, tmp, real_tmp)))
                .collect(),
        ),
        other => other,
    }
}

fn snapshot_dir(base: &Path, rel: &str, out: &mut BTreeMap<String, Value>) {
    let dir = if rel.is_empty() {
        base.to_path_buf()
    } else {
        base.join(rel)
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    for name in names {
        let r = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let full = base.join(&r);
        if full.is_dir() {
            out.insert(r.clone(), Value::Null);
            snapshot_dir(base, &r, out);
        } else if let Ok(bytes) = std::fs::read(&full) {
            out.insert(
                r,
                Value::String(String::from_utf8_lossy(&bytes).into_owned()),
            );
        }
    }
}

fn replay_base(method: &str, input: Value) -> Value {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = std::env::temp_dir().join(format!("wprs-ftp-rs-{}-{seq}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp_path);
    let tmp = tmp_path.to_string_lossy().into_owned();
    let real_tmp = std::fs::canonicalize(&tmp_path)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    if let Some(files) = input.get("files").and_then(Value::as_object) {
        for (rel, content) in files {
            let full = tmp_path.join(rel);
            if content.is_null() {
                let _ = std::fs::create_dir_all(&full);
            } else if let Some(text) = content.as_str() {
                if let Some(parent) = full.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&full, text);
            }
        }
    }

    let script = ExtScript {
        replies: input["replies"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into(),
        data: input["data"].clone(),
        data_queue: input["data_queue"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into(),
        prepare: input["prepare"].as_bool().unwrap_or(true),
        connect_ok: input["connect_ok"].as_bool().unwrap_or(false),
        write_ok: input["write_ok"].as_bool().unwrap_or(true),
        timeout_ok: input["timeout_ok"].as_bool().unwrap_or(true),
        events: Vec::new(),
        output: String::new(),
        year_utc: current_utc_year(),
    };

    let mut fp_contents: Option<String> = None;
    let calls = input["calls"].as_array().cloned().unwrap_or_default();
    let mut results = Vec::new();

    let ftp = if method == "__construct" || method == "ftp_base" {
        let args = calls.first().and_then(Value::as_array);
        let port_mode = args
            .and_then(|a| a.first())
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let verb = args
            .and_then(|a| a.get(1))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let le = args
            .and_then(|a| a.get(2))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        results.push(json!(true));
        if method == "__construct" {
            FtpBase::construct(script, port_mode, verb, le)
        } else {
            FtpBase::ftp_base_legacy(script, port_mode)
        }
    } else {
        let mut ftp = FtpBase::new(script, input["port_available"].as_bool().unwrap_or(false));
        ftp.connected = input["connected"].as_bool().unwrap_or(false);
        ftp.ready = input["ready"].as_bool().unwrap_or(false);
        ftp.reply.code = input["code"].as_i64().unwrap_or(0);
        ftp.can_restore = input["can_restore"].as_bool().unwrap_or(false);
        ftp.os_remote = input["os_remote"].as_str().unwrap_or(OS_UNIX).to_owned();
        if let Some(h) = input["host"].as_str() {
            ftp.host = h.to_owned();
        }
        if let Some(fh) = input["fullhost"].as_str() {
            ftp.fullhost = fh.to_owned();
        }
        if let Some(p) = input["port"].as_i64() {
            ftp.port = p;
        }
        ftp.current_type = input["current_type"].as_i64();
        if let Some(features) = input["features"].as_array() {
            ftp.features = serde_json::from_value(json!(features)).expect("features");
        }
        ftp.verbose = input["verbose"].as_bool().unwrap_or(true);

        for raw_args in calls {
            let args = replace_tmp(&raw_args, &tmp);
            let a0 = args[0].as_str().unwrap_or_default();
            let a1 = args[1].as_str().unwrap_or_default();
            let val = match method {
                "SetUmask" => json!(ftp.set_umask(args[0].as_i64().unwrap_or(0o22))),
                "SetServer" => {
                    let port = if args.get(1).is_none() {
                        Some(21)
                    } else {
                        args[1].as_i64()
                    };
                    let reconnect = args.get(2).and_then(Value::as_bool).unwrap_or(true);
                    json!(ftp.set_server(a0, port, reconnect))
                }
                "connect" => json!(ftp.connect(args[0].as_str())),
                "parselisting" => parse_listing_json(ftp.parselisting(a0)),
                "mdtm" => ftp.mdtm(a0).map_or(json!(false), |t| json!(t)),
                "fget" => {
                    let init = input["initial_fp"]
                        .as_str()
                        .unwrap_or_default()
                        .as_bytes()
                        .to_vec();
                    let mut cur = Cursor::new(init);
                    let rest = args[1].as_i64().unwrap_or(0);
                    let out = ftp.fget(&mut cur, a0, rest);
                    fp_contents = Some(String::from_utf8_lossy(cur.get_ref()).into_owned());
                    out.map_or(json!(false), |n| json!(n))
                }
                "get" => {
                    let rest = args[2].as_i64().unwrap_or(0);
                    ftp.get(a0, args[1].as_str(), rest)
                        .map_or(json!(false), |n| json!(n))
                }
                "fput" => {
                    let init = input["initial_fp"]
                        .as_str()
                        .unwrap_or_default()
                        .as_bytes()
                        .to_vec();
                    let mut cur = Cursor::new(init);
                    let rest = args[1].as_i64().unwrap_or(0);
                    json!(ftp.fput(a0, &mut cur, rest))
                }
                "put" => {
                    let rest = args[2].as_i64().unwrap_or(0);
                    json!(ftp.put(a0, args[1].as_str(), rest))
                }
                "mput" => {
                    let cont = args[2].as_bool().unwrap_or(false);
                    json!(ftp.mput(a0, args[1].as_str(), cont))
                }
                "mget" => {
                    let local = args[1].as_str().unwrap_or(".");
                    let cont = args[2].as_bool().unwrap_or(false);
                    json!(ftp.mget(a0, local, cont))
                }
                "mdel" => {
                    let cont = args[1].as_bool().unwrap_or(false);
                    json!(ftp.mdel(a0, cont))
                }
                "mmkdir" => {
                    let mode = args[1].as_i64().unwrap_or(0o777);
                    json!(ftp.mmkdir(a0, mode))
                }
                "dirlist" => match ftp.dirlist(a0) {
                    None => json!(false),
                    Some(entries) => {
                        let mut m = Map::new();
                        for (name, e) in entries {
                            m.insert(name, listing_entry_json(e));
                        }
                        Value::Object(m)
                    }
                },
                "glob_regexp" => json!(ftp.glob_regexp(a0, a1)),
                "glob_pattern_match" => json!(ftp.glob_pattern_match(a0, a1)),
                "glob" => {
                    let handle: Option<Vec<String>> = args[1].as_array().map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    });
                    ftp.glob(a0, handle.as_deref())
                        .map_or(json!(false), |v| json!(v))
                }
                _ => unreachable!("unknown ftp_base method: {method}"),
            };
            results.push(val);
        }
        ftp
    };

    assert!(
        ftp.transport.replies.is_empty(),
        "unused scripted FTP replies"
    );

    let mut files_after = BTreeMap::new();
    snapshot_dir(&tmp_path, "", &mut files_after);
    let _ = std::fs::remove_dir_all(&tmp_path);

    let files_json = if files_after.is_empty() {
        json!([])
    } else {
        json!(files_after)
    };

    let mut out = json!({
        "results": norm_tmp(json!(results), &tmp, &real_tmp),
        "events": norm_tmp(json!(ftp.transport.events), &tmp, &real_tmp),
        "output": norm_tmp(json!(ftp.transport.output), &tmp, &real_tmp),
        "code": ftp.reply.code,
        "message": ftp.reply.message,
        "features": ftp.features,
        "errors": norm_tmp(json!(ftp.errors.into_iter().map(ftp_error_json).collect::<Vec<_>>()), &tmp, &real_tmp),
        "passive": ftp.passive,
        "type": ftp.transfer_type,
        "current_type": ftp.current_type,
        "timeout": ftp.timeout,
        "umask": ftp.umask,
        "host": ftp.host,
        "fullhost": ftp.fullhost,
        "port": ftp.port,
        "dataport": ftp.dataport,
        "os_remote": ftp.os_remote,
        "connected": ftp.connected,
        "ready": ftp.ready,
        "files": files_json,
    });
    if let Some(fp) = fp_contents {
        out.as_object_mut().unwrap().insert("fp".into(), json!(fp));
    }
    out
}

fn unused_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
    listener.local_addr().unwrap().port()
}

fn norm_ports(mut text: String, ports: &[u16]) -> String {
    for p in ports {
        text = text.replace(&format!(":{p}"), ":<PORT>");
    }
    let (out, _) = wprs_php::pcre::preg_replace(
        br"/socket connect failed \([^\r\n]+\)/",
        b"socket connect failed (<ERR>)",
        text.as_bytes(),
        None,
    )
    .expect("connect err norm");
    String::from_utf8_lossy(&out).into_owned()
}

fn norm_pasv_msg(msg: &str) -> String {
    let (out, _) = wprs_php::pcre::preg_replace(
        br"/\((127,0,0,1),\d+,\d+\)/",
        b"($1,<HI>,<LO>)",
        msg.as_bytes(),
        None,
    )
    .expect("pasv norm");
    String::from_utf8_lossy(&out).into_owned()
}

fn norm_transport_errors(errors: Vec<FtpError>) -> Vec<Value> {
    errors
        .into_iter()
        .map(|e| {
            let mut j = ftp_error_json(e);
            if j["fctname"] == "_connect" && j["msg"] == "socket connect failed" {
                let has_desc = j["desc"].as_str().is_some_and(|s| !s.is_empty());
                j["desc"] = json!(has_desc);
            }
            j
        })
        .collect()
}

fn replay_pure(input: Value) -> Value {
    let op = input["op"].as_str().unwrap_or_default();
    let mut ports_to_norm = Vec::new();
    let mut peer_received = String::new();

    if op == "__construct" {
        let args = input["args"].as_array();
        let verb = args
            .and_then(|a| a.first())
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let le = args
            .and_then(|a| a.get(1))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let ftp = FtpPure::new(verb, le, NOW);
        return json!({
            "result": {
                "port_available": ftp.state.port_available,
                "passive": ftp.state.passive,
                "verbose": ftp.state.verbose,
                "local_echo": ftp.state.local_echo,
            },
            "output": ftp.state.output,
            "code": ftp.state.code,
            "message": ftp.state.message,
            "connected": ftp.state.connected,
            "errors": norm_transport_errors(ftp.state.errors),
            "peer_received": "",
        });
    }

    let mut ftp = FtpPure::new(true, input["local_echo"].as_bool().unwrap_or(false), NOW);
    ftp.state.output.clear();
    ftp.state.timeout = input["timeout"].as_i64().unwrap_or(30);
    if let Some(p) = input["passive"].as_bool() {
        ftp.state.passive = p;
    }
    if let Some(ct) = input["current_type"].as_i64() {
        ftp.state.current_type = Some(ct);
    }

    let result: Value = match op {
        "_settimeout" => {
            let srv = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = srv.local_addr().unwrap().port();
            ftp.connect_transport("127.0.0.1", port);
            ftp.state.output.clear();
            let _peer = srv.accept().unwrap();
            json!(ftp.set_timeout_sock())
        }
        "_connect" => {
            if input["server"] == "listen" {
                let srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let port = srv.local_addr().unwrap().port();
                ports_to_norm.push(port);
                json!(ftp.connect_transport("127.0.0.1", port))
            } else {
                let port = unused_port();
                ports_to_norm.push(port);
                json!(ftp.connect_transport("127.0.0.1", port))
            }
        }
        "_readmsg" => {
            let action = input["action"].as_str().unwrap_or("_readmsg");
            if input["connected"].as_bool().unwrap_or(false) {
                let srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let port = srv.local_addr().unwrap().port();
                ftp.connect_transport("127.0.0.1", port);
                ftp.state.output.clear();
                let (mut peer, _) = srv.accept().unwrap();
                let wire = input["wire"].as_str().unwrap_or_default();
                if !wire.is_empty() {
                    let _ = peer.write_all(wire.as_bytes());
                }
                drop(peer);
                json!(ftp.readmsg(action))
            } else {
                ftp.state.connected = false;
                json!(ftp.readmsg(action))
            }
        }
        "_exec" => {
            let cmd = input["cmd"].as_str().unwrap_or_default();
            let action = input["action"].as_str().unwrap_or("_exec");
            if input["ready"].as_bool().unwrap_or(false) {
                let srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let port = srv.local_addr().unwrap().port();
                ftp.connect_transport("127.0.0.1", port);
                ftp.state.output.clear();
                ftp.state.ready = true;
                let (mut peer, _) = srv.accept().unwrap();
                let _ = peer.write_all(input["wire"].as_str().unwrap_or_default().as_bytes());
                let ok = ftp.exec(cmd, action);
                let _ = peer.set_nonblocking(true);
                let mut buf = [0u8; 4096];
                if let Ok(n) = peer.read(&mut buf) {
                    peer_received = String::from_utf8_lossy(&buf[..n]).into_owned();
                }
                json!(ok)
            } else {
                ftp.state.ready = false;
                json!(ftp.exec(cmd, action))
            }
        }
        "_data_prepare" => {
            ftp.state.ready = input["ready"].as_bool().unwrap_or(false);
            let mode = input["mode"].as_i64().unwrap_or(ASCII);
            if !ftp.state.ready || !ftp.state.passive {
                json!(ftp.data_prepare(mode))
            } else {
                let ctrl_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let cport = ctrl_srv.local_addr().unwrap().port();
                ftp.connect_transport("127.0.0.1", cport);
                ftp.state.output.clear();
                let (mut ctrl_peer, _) = ctrl_srv.accept().unwrap();
                if input["pasv"] == "ok" {
                    let data_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                    let dport = data_srv.local_addr().unwrap().port();
                    ports_to_norm.push(dport);
                    let _ = ctrl_peer.write_all(
                        format!(
                            "227 Entering Passive Mode (127,0,0,1,{},{}).\r\n",
                            dport >> 8,
                            dport & 255
                        )
                        .as_bytes(),
                    );
                    json!(ftp.data_prepare(mode))
                } else {
                    let _ = ctrl_peer.write_all(b"500 PASV failed\r\n");
                    json!(ftp.data_prepare(mode))
                }
            }
        }
        "_data_read" => {
            let mode = input["mode"].as_i64().unwrap_or(ASCII);
            if !ftp.state.passive {
                ftp.data_read(mode)
                    .map_or(json!(false), |b| json!(String::from_utf8_lossy(&b)))
            } else {
                let ctrl_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let cport = ctrl_srv.local_addr().unwrap().port();
                ftp.connect_transport("127.0.0.1", cport);
                ftp.state.ready = true;
                ftp.state.current_type = Some(mode);
                let (mut ctrl_peer, _) = ctrl_srv.accept().unwrap();
                let data_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let dport = data_srv.local_addr().unwrap().port();
                let _ = ctrl_peer.write_all(
                    format!(
                        "227 Entering Passive Mode (127,0,0,1,{},{}).\r\n",
                        dport >> 8,
                        dport & 255
                    )
                    .as_bytes(),
                );
                assert!(ftp.data_prepare(mode));
                ftp.state.connected = false;
                ftp.state.output.clear();
                ftp.state.code = 0;
                ftp.state.message.clear();
                let (mut data_peer, _) = data_srv.accept().unwrap();
                let _ =
                    data_peer.write_all(input["payload"].as_str().unwrap_or_default().as_bytes());
                drop(data_peer);
                ftp.data_read(mode)
                    .map_or(json!(false), |b| json!(String::from_utf8_lossy(&b)))
            }
        }
        "_data_write" | "_data_write_block" => {
            let mode = input["mode"].as_i64().unwrap_or(ASCII);
            let payload = input["payload"].as_str().unwrap_or_default().as_bytes();
            if op == "_data_write" && !ftp.state.passive {
                json!(ftp.data_write(mode, payload))
            } else {
                let ctrl_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let cport = ctrl_srv.local_addr().unwrap().port();
                ftp.connect_transport("127.0.0.1", cport);
                ftp.state.ready = true;
                ftp.state.current_type = Some(mode);
                let (mut ctrl_peer, _) = ctrl_srv.accept().unwrap();
                let data_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let dport = data_srv.local_addr().unwrap().port();
                let _ = ctrl_peer.write_all(
                    format!(
                        "227 Entering Passive Mode (127,0,0,1,{},{}).\r\n",
                        dport >> 8,
                        dport & 255
                    )
                    .as_bytes(),
                );
                assert!(ftp.data_prepare(mode));
                ftp.state.connected = false;
                ftp.state.output.clear();
                ftp.state.code = 0;
                ftp.state.message.clear();
                let (mut data_peer, _) = data_srv.accept().unwrap();
                let ok = if op == "_data_write" {
                    ftp.data_write(mode, payload)
                } else {
                    ftp.data_write_block(mode, payload)
                };
                ftp.data_close();
                ftp.state.output.clear();
                let mut got = Vec::new();
                let _ = data_peer.read_to_end(&mut got);
                peer_received = String::from_utf8_lossy(&got).into_owned();
                json!(ok)
            }
        }
        "_data_close" => json!(ftp.data_close()),
        "_quit" => {
            if input["connected"].as_bool().unwrap_or(false) {
                ftp.state.connected = true;
            }
            ftp.quit_transport(input["force"].as_bool().unwrap_or(false));
            json!(!ftp.state.connected)
        }
        _ => unreachable!("unknown ftp_pure op: {op}"),
    };

    let msg = if ports_to_norm.is_empty() {
        ftp.state.message
    } else {
        norm_pasv_msg(&ftp.state.message)
    };
    json!({
        "result": result,
        "output": norm_ports(ftp.state.output, &ports_to_norm),
        "code": ftp.state.code,
        "message": msg,
        "connected": ftp.state.connected,
        "errors": norm_transport_errors(ftp.state.errors),
        "peer_received": peer_received,
    })
}

fn replay_sockets(input: Value) -> Value {
    let op = input["op"].as_str().unwrap_or_default();
    let mut ports_to_norm = Vec::new();
    let mut peer_received = String::new();

    if op == "__construct" {
        let args = input["args"].as_array();
        let verb = args
            .and_then(|a| a.first())
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let le = args
            .and_then(|a| a.get(1))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let ftp = FtpSockets::new(verb, le, NOW);
        return json!({
            "result": {
                "port_available": ftp.state.port_available,
                "passive": ftp.state.passive,
                "verbose": ftp.state.verbose,
                "local_echo": ftp.state.local_echo,
            },
            "output": ftp.state.output,
            "code": ftp.state.code,
            "message": ftp.state.message,
            "connected": ftp.state.connected,
            "errors": norm_transport_errors(ftp.state.errors),
            "peer_received": "",
        });
    }

    let mut ftp = FtpSockets::new(true, input["local_echo"].as_bool().unwrap_or(false), NOW);
    ftp.state.output.clear();
    ftp.state.timeout = input["timeout"].as_i64().unwrap_or(30);
    if let Some(p) = input["passive"].as_bool() {
        ftp.state.passive = p;
    }
    if let Some(ct) = input["current_type"].as_i64() {
        ftp.state.current_type = Some(ct);
    }

    let result: Value = match op {
        "_settimeout" => {
            let srv = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = srv.local_addr().unwrap().port();
            ftp.connect_transport("127.0.0.1", port);
            ftp.state.connected = false;
            ftp.state.output.clear();
            let _peer = srv.accept().unwrap();
            json!(ftp.set_timeout_sock())
        }
        "_connect" => {
            if input["server"] == "listen" {
                let srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let port = srv.local_addr().unwrap().port();
                ports_to_norm.push(port);
                json!(ftp.connect_transport("127.0.0.1", port))
            } else {
                let port = unused_port();
                ports_to_norm.push(port);
                json!(ftp.connect_transport("127.0.0.1", port))
            }
        }
        "_readmsg" => {
            let action = input["action"].as_str().unwrap_or("_readmsg");
            if input["connected"].as_bool().unwrap_or(false) {
                let srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let port = srv.local_addr().unwrap().port();
                ftp.connect_transport("127.0.0.1", port);
                ftp.state.output.clear();
                let (mut peer, _) = srv.accept().unwrap();
                let _ = peer.write_all(input["wire"].as_str().unwrap_or_default().as_bytes());
                drop(peer);
                json!(ftp.readmsg(action))
            } else {
                ftp.state.connected = false;
                json!(ftp.readmsg(action))
            }
        }
        "_exec" => {
            let cmd = input["cmd"].as_str().unwrap_or_default();
            let action = input["action"].as_str().unwrap_or("_exec");
            if input["ready"].as_bool().unwrap_or(false) {
                let srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let port = srv.local_addr().unwrap().port();
                ftp.connect_transport("127.0.0.1", port);
                ftp.state.output.clear();
                ftp.state.ready = true;
                let (mut peer, _) = srv.accept().unwrap();
                let _ = peer.write_all(input["wire"].as_str().unwrap_or_default().as_bytes());
                let ok = ftp.exec(cmd, action);
                let _ = peer.set_nonblocking(true);
                let mut buf = [0u8; 4096];
                if let Ok(n) = peer.read(&mut buf) {
                    peer_received = String::from_utf8_lossy(&buf[..n]).into_owned();
                }
                json!(ok)
            } else {
                ftp.state.ready = false;
                json!(ftp.exec(cmd, action))
            }
        }
        "_data_prepare" => {
            ftp.state.ready = input["ready"].as_bool().unwrap_or(false);
            let mode = input["mode"].as_i64().unwrap_or(ASCII);
            if !ftp.state.ready {
                json!(ftp.data_prepare(mode))
            } else {
                let ctrl_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let cport = ctrl_srv.local_addr().unwrap().port();
                ftp.connect_transport("127.0.0.1", cport);
                ftp.state.output.clear();
                let (mut ctrl_peer, _) = ctrl_srv.accept().unwrap();
                if ftp.state.passive {
                    if input["pasv"] == "ok" {
                        let data_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                        let dport = data_srv.local_addr().unwrap().port();
                        ports_to_norm.push(dport);
                        let _ = ctrl_peer.write_all(
                            format!(
                                "227 Entering Passive Mode (127,0,0,1,{},{}).\r\n",
                                dport >> 8,
                                dport & 255
                            )
                            .as_bytes(),
                        );
                        json!(ftp.data_prepare(mode))
                    } else {
                        let _ = ctrl_peer.write_all(b"500 PASV failed\r\n");
                        json!(ftp.data_prepare(mode))
                    }
                } else {
                    let _ = ctrl_peer
                        .write_all(input["port_reply"].as_str().unwrap_or_default().as_bytes());
                    let ok = ftp.data_prepare(mode);
                    let _ = ctrl_peer.set_read_timeout(Some(std::time::Duration::from_millis(200)));
                    let mut buf = [0u8; 4096];
                    if let Ok(n) = ctrl_peer.read(&mut buf) {
                        let raw = String::from_utf8_lossy(&buf[..n]);
                        let (norm, _) = wprs_php::pcre::preg_replace(
                            br"/PORT 127,0,0,1,\d+,\d+/",
                            b"PORT 127,0,0,1,<HI>,<LO>",
                            raw.as_bytes(),
                            None,
                        )
                        .expect("port norm");
                        peer_received = String::from_utf8_lossy(&norm).into_owned();
                    }
                    json!(ok)
                }
            }
        }
        "_data_read" => {
            let mode = input["mode"].as_i64().unwrap_or(ASCII);
            let ctrl_srv = TcpListener::bind("127.0.0.1:0").unwrap();
            let cport = ctrl_srv.local_addr().unwrap().port();
            ftp.connect_transport("127.0.0.1", cport);
            ftp.state.ready = true;
            ftp.state.current_type = Some(mode);
            let (mut ctrl_peer, _) = ctrl_srv.accept().unwrap();
            if ftp.state.passive {
                let data_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let dport = data_srv.local_addr().unwrap().port();
                let _ = ctrl_peer.write_all(
                    format!(
                        "227 Entering Passive Mode (127,0,0,1,{},{}).\r\n",
                        dport >> 8,
                        dport & 255
                    )
                    .as_bytes(),
                );
                assert!(ftp.data_prepare(mode));
                ftp.state.connected = false;
                ftp.state.output.clear();
                ftp.state.code = 0;
                ftp.state.message.clear();
                let (mut data_peer, _) = data_srv.accept().unwrap();
                let _ =
                    data_peer.write_all(input["payload"].as_str().unwrap_or_default().as_bytes());
                drop(data_peer);
            } else {
                let _ = ctrl_peer.write_all(b"200 PORT ok\r\n");
                assert!(ftp.data_prepare(mode));
                ports_to_norm.push(ftp.state.dataport);
                ftp.state.connected = false;
                ftp.state.output.clear();
                ftp.state.code = 0;
                ftp.state.message.clear();
                let mut data_peer =
                    TcpStream::connect(format!("127.0.0.1:{}", ftp.state.dataport)).unwrap();
                let _ =
                    data_peer.write_all(input["payload"].as_str().unwrap_or_default().as_bytes());
                drop(data_peer);
            }
            ftp.data_read(mode)
                .map_or(json!(false), |b| json!(String::from_utf8_lossy(&b)))
        }
        "_data_write" | "_data_write_block" => {
            let mode = input["mode"].as_i64().unwrap_or(ASCII);
            let payload = input["payload"].as_str().unwrap_or_default().as_bytes();
            let ctrl_srv = TcpListener::bind("127.0.0.1:0").unwrap();
            let cport = ctrl_srv.local_addr().unwrap().port();
            ftp.connect_transport("127.0.0.1", cport);
            ftp.state.ready = true;
            ftp.state.current_type = Some(mode);
            let (mut ctrl_peer, _) = ctrl_srv.accept().unwrap();
            let mut data_peer = if ftp.state.passive || op == "_data_write_block" {
                let data_srv = TcpListener::bind("127.0.0.1:0").unwrap();
                let dport = data_srv.local_addr().unwrap().port();
                let _ = ctrl_peer.write_all(
                    format!(
                        "227 Entering Passive Mode (127,0,0,1,{},{}).\r\n",
                        dport >> 8,
                        dport & 255
                    )
                    .as_bytes(),
                );
                let orig_passive = ftp.state.passive;
                ftp.state.passive = true;
                assert!(ftp.data_prepare(mode));
                ftp.state.passive = orig_passive;
                ftp.state.connected = false;
                ftp.state.output.clear();
                ftp.state.code = 0;
                ftp.state.message.clear();
                data_srv.accept().unwrap().0
            } else {
                let _ = ctrl_peer.write_all(b"200 PORT ok\r\n");
                assert!(ftp.data_prepare(mode));
                ports_to_norm.push(ftp.state.dataport);
                ftp.state.connected = false;
                ftp.state.output.clear();
                ftp.state.code = 0;
                ftp.state.message.clear();
                TcpStream::connect(format!("127.0.0.1:{}", ftp.state.dataport)).unwrap()
            };
            let ok = if op == "_data_write" {
                ftp.data_write(mode, payload)
            } else {
                ftp.data_write_block(mode, payload)
            };
            let saved_out = ftp.state.output.clone();
            ftp.data_close();
            ftp.state.output = saved_out;
            let mut got = Vec::new();
            let _ = data_peer.read_to_end(&mut got);
            peer_received = String::from_utf8_lossy(&got).into_owned();
            json!(ok)
        }
        "_data_close" => json!(ftp.data_close()),
        "_quit" => {
            if input["connected"].as_bool().unwrap_or(false) {
                ftp.state.connected = true;
            }
            ftp.quit_transport();
            json!(!ftp.state.connected)
        }
        _ => unreachable!("unknown ftp_sockets op: {op}"),
    };

    let msg = if ports_to_norm.is_empty() {
        ftp.state.message
    } else {
        norm_pasv_msg(&ftp.state.message)
    };
    json!({
        "result": result,
        "output": norm_ports(ftp.state.output, &ports_to_norm),
        "code": ftp.state.code,
        "message": msg,
        "connected": ftp.state.connected,
        "errors": norm_transport_errors(ftp.state.errors),
        "peer_received": peer_received,
    })
}

pub(crate) fn replay(function: &str, input: Value) -> Value {
    let (cls, method) = function.split_once("::").expect("class::method");
    match cls {
        "ftp_base" => replay_base(method, input),
        "ftp_pure" => replay_pure(input),
        "ftp_sockets" => replay_sockets(input),
        _ => unreachable!("unknown FTP class: {cls}"),
    }
}
