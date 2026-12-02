//! Differential vectors for PemFTP without opening a connection.

use std::collections::VecDeque;

use serde_json::{Value, json};
use wprs_admin::class_ftp::{ASCII, AUTO_ASCII, FtpBase, Listing, Reply, Transport};

const NOW: i64 = 1_700_000_000;

struct Script {
    replies: VecDeque<Value>,
    data: Value,
    prepare: bool,
    timeout_ok: bool,
    events: Vec<Value>,
    output: String,
}

impl Script {
    fn next_reply(&mut self) -> Option<Reply> {
        let reply = self
            .replies
            .pop_front()
            .expect("missing scripted FTP reply");
        Some(Reply {
            code: reply.get(0)?.as_i64()?,
            message: string(&reply[1]).into(),
        })
    }
}

impl Transport for Script {
    fn execute(&mut self, command: &str, action: &str) -> Option<Reply> {
        self.events.push(json!(["execute", command, action]));
        self.next_reply()
    }

    fn read_reply(&mut self, action: &str) -> Option<Reply> {
        self.events.push(json!(["read", action]));
        self.next_reply()
    }

    fn prepare_data(&mut self) -> bool {
        self.events.push(json!(["prepare"]));
        self.prepare
    }

    fn read_data(&mut self) -> Option<String> {
        self.events.push(json!(["data"]));
        self.data.as_str().map(str::to_owned)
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
}

fn string(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn listing(value: Option<Listing>) -> Value {
    match value {
        Some(Listing::Immediate) => json!(""),
        Some(Listing::Lines(lines)) => json!(lines),
        None => json!(false),
    }
}

fn ftp_error(error: wprs_admin::class_ftp::FtpError) -> Value {
    json!({
        "time": error.time == NOW,
        "fctname": error.action,
        "msg": error.message,
        "desc": error.description.map_or(json!(false), |value| json!(value)),
    })
}

pub(crate) fn replay(function: &str, input: Value) -> Value {
    let script = Script {
        replies: input["replies"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into(),
        data: input["data"].clone(),
        prepare: input["prepare"].as_bool().unwrap_or(true),
        timeout_ok: input["timeout_ok"].as_bool().unwrap_or(true),
        events: Vec::new(),
        output: String::new(),
    };
    let mut ftp = FtpBase::new(script, input["port_available"].as_bool().unwrap_or(false));
    ftp.connected = input["connected"].as_bool().unwrap_or(false);
    ftp.ready = input["ready"].as_bool().unwrap_or(false);
    ftp.reply.code = input["code"].as_i64().unwrap_or(0);
    ftp.current_type = input["current_type"].as_i64();
    if let Some(features) = input["features"].as_array() {
        ftp.features = serde_json::from_value(json!(features)).expect("scripted feature list");
    }
    if let Some(errors) = input["errors"].as_array() {
        for error in errors {
            ftp.push_error(string(&error[0]), string(&error[1]), error[2].as_str());
        }
    }
    ftp.verbose = input["verbose"].as_bool().unwrap_or(true);
    let calls = input["calls"].as_array().expect("FTP calls");
    let results: Vec<_> = calls
        .iter()
        .map(|args| {
            let first = string(&args[0]);
            let second = string(&args[1]);
            match function {
                "ftp_base::SendMSG" => {
                    json!(ftp.send_msg(first, args[1].as_bool().unwrap_or(true)))
                }
                "ftp_base::SetType" => json!(ftp.set_type(args[0].as_i64().unwrap_or(AUTO_ASCII))),
                "ftp_base::_settype" => {
                    json!(ftp.set_current_type(args[0].as_i64().unwrap_or(ASCII)))
                }
                "ftp_base::Passive" => json!(ftp.set_passive(args[0].as_bool())),
                "ftp_base::SetTimeout" => json!(ftp.set_timeout(args[0].as_i64().unwrap_or(30))),
                "ftp_base::quit" => json!(ftp.quit(args[0].as_bool().unwrap_or(false))),
                "ftp_base::login" => json!(ftp.login(args[0].as_str(), args[1].as_str())),
                "ftp_base::pwd" => ftp.pwd().map_or(json!(false), |path| json!(path)),
                "ftp_base::cdup" => json!(ftp.cdup()),
                "ftp_base::chdir" => json!(ftp.chdir(first)),
                "ftp_base::rmdir" => json!(ftp.rmdir(first)),
                "ftp_base::mkdir" => json!(ftp.mkdir(first)),
                "ftp_base::rename" => json!(ftp.rename(first, second)),
                "ftp_base::filesize" => {
                    ftp.filesize(first).map_or(json!(false), |size| json!(size))
                }
                "ftp_base::abort" => json!(ftp.abort()),
                "ftp_base::systype" => ftp.systype().map_or(json!(false), |fields| json!(fields)),
                "ftp_base::delete" => json!(ftp.delete(first)),
                "ftp_base::site" => json!(ftp.site(first, args[1].as_str().unwrap_or("site"))),
                "ftp_base::chmod" => json!(ftp.chmod(first, args[1].as_i64().expect("mode"))),
                "ftp_base::restore" => json!(ftp.restore(first)),
                "ftp_base::features" => json!(ftp.read_features()),
                "ftp_base::rawlist" => listing(ftp.rawlist(first, second)),
                "ftp_base::nlist" => listing(ftp.nlist(first, second)),
                "ftp_base::is_exists" => json!(ftp.is_exists(first)),
                "ftp_base::file_exists" => json!(ftp.file_exists(first)),
                "ftp_base::_checkCode" => json!(ftp.check_code()),
                "ftp_base::_list" => listing(ftp.list(
                    first,
                    args[1].as_str().unwrap_or("LIST"),
                    args[2].as_str().unwrap_or("_list"),
                )),
                "ftp_base::PushError" => json!(ftp.push_error(first, second, args[2].as_str())),
                "ftp_base::PopError" => ftp.pop_error().map_or(json!(false), ftp_error),
                _ => unreachable!("unregistered FTP vector"),
            }
        })
        .collect();
    assert!(
        ftp.transport.replies.is_empty(),
        "unused scripted FTP replies"
    );
    json!({
        "results": results,
        "events": ftp.transport.events,
        "output": ftp.transport.output,
        "code": ftp.reply.code,
        "message": ftp.reply.message,
        "features": ftp.features,
        "errors": ftp.errors.into_iter().map(ftp_error).collect::<Vec<_>>(),
        "passive": ftp.passive,
        "type": ftp.transfer_type,
        "current_type": ftp.current_type,
        "timeout": ftp.timeout,
        "connected": ftp.connected,
        "ready": ftp.ready,
    })
}
