//! The state and pure helpers of `PHPMailer\PHPMailer\SMTP`
//! (`wp-includes/PHPMailer/SMTP.php`): debug/VERP/timeout properties, error records, EHLO
//! capability parsing, transaction-id detection, CRAM-MD5 HMAC, line splitting and `edebug`.
//!
//! The socket methods (`connect`, `hello`, `mail`, ...) are not ported here: delivery goes through
//! `transport.rs`. `edebug` appends to `output` instead of echoing.

use hmac::{Hmac, Mac};
use md5::Md5;
use wprs_php::pcre;
use wprs_php::{Key, PhpArray, Value};

pub const DEBUG_CONNECTION: i64 = 3;

/// `$smtp_transaction_id_patterns`
const TRANSACTION_ID_PATTERNS: &[&str] = &[
    r"/[\d]{3} OK id=(.*)/",
    r"/[\d]{3} 2\.0\.0 (.*) Message/",
    r"/[\d]{3} 2\.0\.0 Ok: queued as (.*)/",
    r"/[0-9]{3} 2\.[\d]\.0 (.*)@(?:.*) Queued mail for delivery/",
    r"/[\d]{3} Ok (.*)/",
    r"/[\d]{3} Ok: queued as (.*)/",
    r"/[\d]{3} 2\.0\.0 OK:([a-zA-Z\d]{48})/",
    r"/[\d]{3} Message Queued \((.*)\)/",
    r"/[\d]{3} Message queued as (.*)/",
    r"/[\d]{3} OK queued as (.*)/",
    r"/[\d]{3} 2\.0\.0 OK (.*) - gsmtp/",
];

/// An `SMTP` object's property state.
#[derive(Debug, Clone)]
pub struct Smtp {
    pub do_debug: Value,
    pub debugoutput: Value,
    pub do_verp: Value,
    pub do_smtputf8: Value,
    pub timeout: Value,
    pub timelimit: Value,
    pub last_smtp_transaction_id: Value,
    pub error: Value,
    pub helo_rply: Value,
    pub server_caps: Value,
    pub last_reply: Value,
    /// Everything `edebug` echoed.
    pub output: Vec<u8>,
}

impl Default for Smtp {
    fn default() -> Self {
        Self::new()
    }
}

fn s(text: &str) -> Value {
    Value::String(text.as_bytes().to_vec())
}

fn truthy(v: &Value) -> bool {
    v.to_bool()
}

fn php_trim(bytes: &[u8]) -> &[u8] {
    let is_ws = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = bytes.iter().position(|b| !is_ws(b)).unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !is_ws(b))
        .map_or(start, |i| i + 1);
    &bytes[start..end]
}

fn replace_all(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

impl Smtp {
    /// `new SMTP()`: the declared property defaults.
    pub fn new() -> Self {
        let mut error = PhpArray::new();
        for key in ["error", "detail", "smtp_code", "smtp_code_ex"] {
            error.insert(Key::String(key.as_bytes().to_vec()), s(""));
        }
        Self {
            do_debug: Value::Int(0),
            debugoutput: s("echo"),
            do_verp: Value::Bool(false),
            do_smtputf8: Value::Bool(false),
            timeout: Value::Int(300),
            timelimit: Value::Int(300),
            last_smtp_transaction_id: Value::Null,
            error: Value::Array(error),
            helo_rply: Value::Null,
            server_caps: Value::Null,
            last_reply: s(""),
            output: Vec::new(),
        }
    }

    pub fn set_debug_level(&mut self, level: Value) {
        self.do_debug = level;
    }

    pub fn get_debug_level(&self) -> Value {
        self.do_debug.clone()
    }

    pub fn set_debug_output(&mut self, method: Value) {
        self.debugoutput = method;
    }

    pub fn get_debug_output(&self) -> Value {
        self.debugoutput.clone()
    }

    pub fn set_verp(&mut self, enabled: Value) {
        self.do_verp = enabled;
    }

    pub fn get_verp(&self) -> Value {
        self.do_verp.clone()
    }

    pub fn set_smtputf8(&mut self, enabled: Value) {
        self.do_smtputf8 = enabled;
    }

    pub fn get_smtputf8(&self) -> Value {
        self.do_smtputf8.clone()
    }

    pub fn set_timeout(&mut self, timeout: Value) {
        self.timeout = timeout;
    }

    pub fn get_timeout(&self) -> Value {
        self.timeout.clone()
    }

    /// `setError($message, $detail, $smtp_code, $smtp_code_ex)`
    pub fn set_error(
        &mut self,
        message: Value,
        detail: Value,
        smtp_code: Value,
        smtp_code_ex: Value,
    ) {
        let mut error = PhpArray::new();
        error.insert(Key::String(b"error".to_vec()), message);
        error.insert(Key::String(b"detail".to_vec()), detail);
        error.insert(Key::String(b"smtp_code".to_vec()), smtp_code);
        error.insert(Key::String(b"smtp_code_ex".to_vec()), smtp_code_ex);
        self.error = Value::Array(error);
    }

    pub fn get_error(&self) -> Value {
        self.error.clone()
    }

    pub fn get_server_ext_list(&self) -> Value {
        self.server_caps.clone()
    }

    /// `getServerExt($name)`
    pub fn get_server_ext(&mut self, name: &Value) -> Value {
        let caps = match &self.server_caps {
            Value::Array(a) if truthy(&self.server_caps) => a.clone(),
            _ => {
                self.set_error(s("No HELO/EHLO was sent"), s(""), s(""), s(""));
                return Value::Null;
            }
        };
        let key = match name {
            Value::String(b) => Key::from_bytes(b.clone()),
            Value::Int(i) => Key::Int(*i),
            other => Key::from_bytes(other.to_string_bytes()),
        };
        match caps.get(&key) {
            Some(v) => v.clone(),
            None => {
                let ehlo = caps.get_bytes(b"EHLO");
                if matches!(name, Value::String(b) if b == b"HELO") {
                    return ehlo.cloned().unwrap_or(Value::Null);
                }
                if matches!(name, Value::String(b) if b == b"EHLO") || ehlo.is_some() {
                    return Value::Bool(false);
                }
                self.set_error(
                    s("HELO handshake was used; No information about server extensions available"),
                    s(""),
                    s(""),
                    s(""),
                );
                Value::Null
            }
        }
    }

    pub fn get_last_reply(&self) -> Value {
        self.last_reply.clone()
    }

    pub fn get_last_transaction_id(&self) -> Value {
        self.last_smtp_transaction_id.clone()
    }

    /// `recordLastTransactionID()`
    pub fn record_last_transaction_id(&mut self) -> Value {
        let reply = self.get_last_reply();
        let empty = match &reply {
            Value::String(b) => b.is_empty() || b == b"0",
            other => !truthy(other),
        };
        if empty {
            self.last_smtp_transaction_id = Value::Null;
        } else {
            self.last_smtp_transaction_id = Value::Bool(false);
            let reply = reply.to_string_bytes();
            for pattern in TRANSACTION_ID_PATTERNS {
                if let Ok(Some(groups)) = pcre::preg_match(pattern.as_bytes(), &reply)
                    && let Some(Some((start, end))) = groups.get(1)
                {
                    self.last_smtp_transaction_id =
                        Value::String(php_trim(&reply[*start..*end]).to_vec());
                    break;
                }
            }
        }
        self.last_smtp_transaction_id.clone()
    }

    /// `parseHelloFields($type)`
    pub fn parse_hello_fields(&mut self, kind: &Value) {
        let mut caps = PhpArray::new();
        let rply = self.helo_rply.to_string_bytes();
        for (n, line) in rply.split(|&b| b == b'\n').enumerate() {
            let rest = if line.len() > 4 { &line[4..] } else { &[][..] };
            let text = php_trim(rest);
            if text.is_empty() || text == b"0" {
                continue;
            }
            let mut fields: Vec<&[u8]> = text.split(|&b| b == b' ').collect();
            let (name, value): (Key, Value) = if n == 0 {
                let name = match kind {
                    Value::String(b) => Key::from_bytes(b.clone()),
                    Value::Int(i) => Key::Int(*i),
                    other => Key::from_bytes(other.to_string_bytes()),
                };
                (name, Value::String(fields[0].to_vec()))
            } else {
                let name_bytes = fields.remove(0);
                let value = match name_bytes {
                    b"SIZE" => {
                        if fields.is_empty() {
                            Value::Int(0)
                        } else {
                            Value::String(fields[0].to_vec())
                        }
                    }
                    b"AUTH" => {
                        let mut list = PhpArray::new();
                        for (i, f) in fields.iter().enumerate() {
                            list.insert(Key::Int(i as i64), Value::String(f.to_vec()));
                        }
                        Value::Array(list)
                    }
                    _ => Value::Bool(true),
                };
                (Key::from_bytes(name_bytes.to_vec()), value)
            };
            caps.insert(name, value);
        }
        self.server_caps = Value::Array(caps);
    }

    /// `hmac($data, $key)`: `hash_hmac('md5', ...)` as lowercase hex.
    pub fn hmac(data: &[u8], key: &[u8]) -> Vec<u8> {
        let mut mac = <Hmac<Md5> as Mac>::new_from_slice(key).expect("HMAC accepts any key length");
        mac.update(data);
        mac.finalize()
            .into_bytes()
            .iter()
            .flat_map(|b| format!("{b:02x}").into_bytes())
            .collect()
    }

    /// `iterateLines($s)` collected into a list.
    pub fn iterate_lines(s: &[u8]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let mut start = 0usize;
        let mut i = 0usize;
        while i < s.len() {
            let c = s[i];
            if c == b'\n' || c == b'\r' {
                out.push(s[start..i].to_vec());
                if c == b'\r' && i + 1 < s.len() && s[i + 1] == b'\n' {
                    i += 1;
                }
                start = i + 1;
            }
            i += 1;
        }
        out.push(s[start.min(s.len())..].to_vec());
        out
    }

    /// `errorHandler($errno, $errmsg, $errfile, $errline)`
    pub fn error_handler(
        &mut self,
        errno: &Value,
        errmsg: &Value,
        errfile: &Value,
        errline: &Value,
        now: i64,
    ) {
        let notice = "Connection failed.";
        self.set_error(
            s(notice),
            errmsg.clone(),
            Value::String(errno.to_string_bytes()),
            s(""),
        );
        let mut line = format!("{notice} Error #").into_bytes();
        line.extend_from_slice(&errno.to_string_bytes());
        line.extend_from_slice(b": ");
        line.extend_from_slice(&errmsg.to_string_bytes());
        line.extend_from_slice(b" [");
        line.extend_from_slice(&errfile.to_string_bytes());
        line.extend_from_slice(b" line ");
        line.extend_from_slice(&errline.to_string_bytes());
        line.push(b']');
        self.edebug(&line, DEBUG_CONNECTION, now);
    }

    /// `edebug($str, $level)` for the `echo` and `html` outputs (others write elsewhere).
    pub fn edebug(&mut self, text: &[u8], level: i64, now: i64) {
        if level > self.do_debug.to_int() {
            return;
        }
        let stamp = wprs_php::date::gmdate("Y-m-d H:i:s", now)
            .unwrap_or_default()
            .into_bytes();
        let html = matches!(&self.debugoutput, Value::String(b) if b == b"html");
        if html {
            let stripped: Vec<u8> = text
                .iter()
                .copied()
                .filter(|&b| b != b'\r' && b != b'\n')
                .collect();
            self.output.extend_from_slice(&stamp);
            self.output.push(b' ');
            self.output
                .extend_from_slice(&htmlentities_ascii(&stripped));
            self.output.extend_from_slice(b"<br>\n");
        } else if matches!(&self.debugoutput, Value::String(b) if b == b"error_log") {
            // error_log() goes to the PHP log, not to the output.
        } else {
            let normalized = replace_all(&replace_all(text, b"\r\n", b"\n"), b"\r", b"\n");
            let inner = replace_all(
                php_trim(&normalized),
                b"\n",
                b"\n                   \t                  ",
            );
            self.output.extend_from_slice(&stamp);
            self.output.push(b'\t');
            self.output.extend_from_slice(php_trim(&inner));
            self.output.push(b'\n');
        }
    }
}

/// `htmlentities($s, ENT_QUOTES, 'UTF-8')` for ASCII input.
fn htmlentities_ascii(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for &b in s {
        match b {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            b'"' => out.extend_from_slice(b"&quot;"),
            b'\'' => out.extend_from_slice(b"&#039;"),
            _ => out.push(b),
        }
    }
    out
}
