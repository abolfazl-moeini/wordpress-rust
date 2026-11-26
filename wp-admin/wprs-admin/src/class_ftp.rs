//! Transport-independent command handling from PemFTP (class-ftp.php).

pub const AUTO_ASCII: i64 = -1;
pub const ASCII: i64 = 0;
pub const BINARY: i64 = 1;

pub struct Reply {
    pub code: i64,
    pub message: String,
}

/// The control and data operations supplied by PemFTP's transport subclasses.
pub trait Transport {
    fn execute(&mut self, command: &str, action: &str) -> Option<Reply>;
    fn read_reply(&mut self, action: &str) -> Option<Reply>;
    fn prepare_data(&mut self) -> bool;
    fn read_data(&mut self) -> Option<String>;
    fn close_data(&mut self);
    fn close(&mut self);
    fn set_timeout(&mut self, seconds: i64) -> bool;
    fn message(&mut self, text: &str);
    fn timestamp(&self) -> i64;
}

pub struct FtpError {
    pub time: i64,
    pub action: String,
    pub message: String,
    pub description: Option<String>,
}

pub enum Listing {
    Immediate,
    Lines(Vec<String>),
}

pub struct FtpBase<T> {
    pub transport: T,
    pub connected: bool,
    pub ready: bool,
    pub verbose: bool,
    pub passive: bool,
    pub transfer_type: i64,
    pub current_type: Option<i64>,
    pub timeout: i64,
    pub reply: Reply,
    pub features: Vec<(String, Vec<String>)>,
    pub errors: Vec<FtpError>,
    port_available: bool,
}

impl<T: Transport> FtpBase<T> {
    pub fn new(transport: T, port_available: bool) -> Self {
        Self {
            transport,
            connected: false,
            ready: false,
            verbose: false,
            passive: !port_available,
            transfer_type: AUTO_ASCII,
            current_type: None,
            timeout: 30,
            reply: Reply {
                code: 0,
                message: String::new(),
            },
            features: Vec::new(),
            errors: Vec::new(),
            port_available,
        }
    }

    pub fn send_msg(&mut self, message: &str, crlf: bool) -> bool {
        if self.verbose {
            let ending = if crlf { "\r\n" } else { "" };
            self.transport.message(&format!("{message}{ending}"));
        }
        true
    }

    pub fn set_type(&mut self, mode: i64) -> bool {
        let label = match mode {
            BINARY => "binary",
            ASCII => "ASCII",
            AUTO_ASCII => "auto ASCII",
            _ => {
                self.send_msg("Wrong type", true);
                return false;
            }
        };
        self.transfer_type = mode;
        self.send_msg(&format!("Transfer type: {label}"), true)
    }

    pub fn set_current_type(&mut self, mode: i64) -> bool {
        if !self.ready {
            return false;
        }
        let (mode, command) = if mode == BINARY {
            (BINARY, "TYPE I")
        } else {
            (ASCII, "TYPE A")
        };
        if self.current_type != Some(mode) {
            if !self.execute(command, "SetType") {
                return false;
            }
            self.current_type = Some(mode);
        }
        true
    }

    pub fn set_passive(&mut self, passive: Option<bool>) -> bool {
        self.passive = passive.unwrap_or(!self.passive);
        if !self.port_available && !self.passive {
            self.send_msg("Only passive connections available!", true);
            self.passive = true;
            return false;
        }
        self.send_msg(
            if self.passive {
                "Passive mode on"
            } else {
                "Passive mode off"
            },
            true,
        )
    }

    pub fn set_timeout(&mut self, seconds: i64) -> bool {
        self.timeout = seconds;
        self.send_msg(&format!("Timeout {seconds}"), true);
        !self.connected || self.transport.set_timeout(seconds)
    }

    pub fn quit(&mut self, force: bool) -> bool {
        if self.ready {
            if !self.command("QUIT", "_exec") && !force {
                return false;
            }
            self.ready = false;
            self.send_msg("Session finished", true);
        }
        if self.connected {
            self.transport.close();
            self.connected = false;
            self.send_msg("Socket closed", true);
        }
        true
    }

    pub fn login(&mut self, user: Option<&str>, password: Option<&str>) -> bool {
        let user = user.unwrap_or("anonymous");
        let password = password.unwrap_or("anon@anon.com");
        if !self.command(&format!("USER {user}"), "login") {
            return false;
        }
        if self.reply.code != 230 {
            let verb = if self.reply.code == 331 {
                "PASS"
            } else {
                "ACCT"
            };
            if !self.command(&format!("{verb} {password}"), "login") {
                return false;
            }
        }
        self.send_msg("Authentication succeeded", true);
        if self.features.is_empty() {
            if self.read_features() {
                let names: Vec<_> = self
                    .features
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect();
                self.send_msg(&format!("Supported features: {}", names.join(", ")), true);
            } else {
                self.send_msg("Cannot get features list. All supported - disabled", true);
            }
        }
        true
    }

    pub fn pwd(&mut self) -> Option<&str> {
        self.command("PWD", "pwd").then(|| {
            let message = self.reply.message.as_str();
            reply_prefix(message)
                .and_then(|prefix| message[prefix.len()..].strip_prefix('"'))
                .and_then(|value| value.rsplit_once('"'))
                .filter(|(path, _)| !path.is_empty())
                .map_or(message, |(path, _)| path)
        })
    }

    pub fn cdup(&mut self) -> bool {
        self.command("CDUP", "cdup")
    }

    pub fn chdir(&mut self, path: &str) -> bool {
        self.command(&format!("CWD {path}"), "chdir")
    }

    pub fn rmdir(&mut self, path: &str) -> bool {
        self.command(&format!("RMD {path}"), "rmdir")
    }

    pub fn mkdir(&mut self, path: &str) -> bool {
        self.command(&format!("MKD {path}"), "mkdir")
    }

    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        self.command(&format!("RNFR {from}"), "rename")
            && self.reply.code == 350
            && self.command(&format!("RNTO {to}"), "rename")
    }

    pub fn filesize(&mut self, path: &str) -> Option<&str> {
        if !self.has_feature("SIZE") {
            self.push_error("filesize", "not supported by server", None);
            return None;
        }
        self.command(&format!("SIZE {path}"), "filesize").then(|| {
            let message = self.reply.message.as_str();
            let Some(prefix) = reply_prefix(message) else {
                return message;
            };
            let value = &message[prefix.len()..];
            let digits = value.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 {
                message
            } else {
                &value[..digits]
            }
        })
    }

    pub fn abort(&mut self) -> bool {
        if !self.execute("ABOR", "abort") {
            return false;
        }
        self.check_code()
            || (self.reply.code == 426 && self.read_reply("abort") && self.check_code())
    }

    pub fn systype(&mut self) -> Option<[Option<&str>; 2]> {
        self.command("SYST", "systype").then(|| {
            let mut fields = self.reply.message.split(' ');
            [fields.nth(1), fields.nth(1)]
        })
    }

    pub fn delete(&mut self, path: &str) -> bool {
        self.command(&format!("DELE {path}"), "delete")
    }

    pub fn site(&mut self, command: &str, action: &str) -> bool {
        self.command(&format!("SITE {command}"), action)
    }

    pub fn chmod(&mut self, path: &str, mode: i64) -> bool {
        self.site(&format!("CHMOD {mode:o} {path}"), "chmod")
    }

    pub fn restore(&mut self, offset: &str) -> bool {
        if !self.has_feature("REST") {
            self.push_error("restore", "not supported by server", None);
            return false;
        }
        if self.current_type != Some(BINARY) {
            self.push_error("restore", "cannot restore in ASCII mode", None);
            return false;
        }
        self.command(&format!("REST {offset}"), "restore")
    }

    pub fn read_features(&mut self) -> bool {
        if !self.command("FEAT", "features") {
            return false;
        }
        let (message, _) = wprs_php::pcre::preg_replace(
            br"/[0-9]{3}[ -].*[\r\n]+/",
            b"",
            self.reply.message.as_bytes(),
            None,
        )
        .expect("constant FTP reply pattern");
        let message = String::from_utf8(message).expect("the pattern removes whole characters");
        let mut features: Vec<(String, Vec<String>)> = Vec::new();
        for line in message.split(['\r', '\n']).filter(|line| !line.is_empty()) {
            let mut fields = php_trim(line).split(' ');
            let name = fields.next().unwrap_or_default().to_owned();
            let arguments = fields.map(str::to_owned).collect();
            if let Some((_, old)) = features.iter_mut().find(|(key, _)| *key == name) {
                *old = arguments;
            } else {
                features.push((name, arguments));
            }
        }
        self.features = features;
        true
    }

    pub fn rawlist(&mut self, path: &str, arguments: &str) -> Option<Listing> {
        self.list(&list_arguments(path, arguments), "LIST", "rawlist")
    }

    pub fn nlist(&mut self, path: &str, arguments: &str) -> Option<Listing> {
        self.list(&list_arguments(path, arguments), "NLST", "nlist")
    }

    pub fn is_exists(&mut self, path: &str) -> bool {
        self.file_exists(path)
    }

    pub fn file_exists(&mut self, path: &str) -> bool {
        let mut exists = false;
        if self.execute(&format!("RNFR {path}"), "rename") {
            exists = self.check_code();
            self.abort();
        }
        let state = if exists { "exists" } else { "does not exist" };
        self.send_msg(&format!("Remote file {path} {state}"), true);
        exists
    }

    pub fn check_code(&self) -> bool {
        (1..400).contains(&self.reply.code)
    }

    pub fn list(&mut self, arguments: &str, command: &str, action: &str) -> Option<Listing> {
        if !self.transport.prepare_data() {
            return None;
        }
        if !self.command(&format!("{command}{arguments}"), action) {
            self.transport.close_data();
            return None;
        }
        if self.reply.code >= 200 {
            return Some(Listing::Immediate);
        }
        let data = self.transport.read_data();
        self.transport.close_data();
        if !self.read_reply("_readmsg") || !self.check_code() {
            return None;
        }
        data.map(|data| {
            Listing::Lines(
                data.split(['\r', '\n'])
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect(),
            )
        })
    }

    pub fn push_error(&mut self, action: &str, message: &str, description: Option<&str>) -> usize {
        self.errors.push(FtpError {
            time: self.transport.timestamp(),
            action: action.to_owned(),
            message: message.to_owned(),
            description: description.map(str::to_owned),
        });
        let suffix = description
            .filter(|text| php_truthy(text))
            .map_or_else(String::new, |text| format!(" ({text})"));
        self.send_msg(&format!("{action}: {message}{suffix}"), true);
        self.errors.len()
    }

    pub fn pop_error(&mut self) -> Option<FtpError> {
        self.errors.pop()
    }

    fn has_feature(&self, name: &str) -> bool {
        self.features.iter().any(|(feature, _)| feature == name)
    }

    fn execute(&mut self, command: &str, action: &str) -> bool {
        let reply = self.transport.execute(command, action);
        self.accept_reply(reply)
    }

    fn command(&mut self, command: &str, action: &str) -> bool {
        self.execute(command, action) && self.check_code()
    }

    fn read_reply(&mut self, action: &str) -> bool {
        let reply = self.transport.read_reply(action);
        self.accept_reply(reply)
    }

    fn accept_reply(&mut self, reply: Option<Reply>) -> bool {
        if let Some(reply) = reply {
            self.reply = reply;
            true
        } else {
            false
        }
    }
}

fn reply_prefix(message: &str) -> Option<&str> {
    let prefix = message.get(..4)?;
    let bytes = prefix.as_bytes();
    (bytes[..3].iter().all(u8::is_ascii_digit) && bytes[3] == b' ').then_some(prefix)
}

fn php_truthy(text: &str) -> bool {
    !text.is_empty() && text != "0"
}

fn php_trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
}

fn list_arguments(path: &str, arguments: &str) -> String {
    let mut result = String::new();
    for argument in [arguments, path]
        .into_iter()
        .filter(|text| php_truthy(text))
    {
        result.push(' ');
        result.push_str(argument);
    }
    result
}
