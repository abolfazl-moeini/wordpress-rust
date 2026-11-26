//! `PHPMailer\PHPMailer\POP3` (wp-includes/PHPMailer/POP3.php): its properties
//! and the methods that need no connection (error bookkeeping and input
//! cleaning). `connect`, `login`, `authorise` and the I/O methods stay unported.
use crate::phpmailer_lib::Thrown;
use wprs_php::{Key, PhpArray, Value};

type R<T> = Result<T, Thrown>;

/// A POP3 object.
#[derive(Debug, Clone)]
pub struct Pop3 {
    props: PhpArray,
}

fn key(name: &str) -> Key {
    Key::String(name.as_bytes().to_vec())
}

fn string_arg(builtin: &str, position: usize, name: &str, value: &Value) -> R<Vec<u8>> {
    match value {
        Value::Array(_) => Err(Thrown {
            class: "TypeError",
            message: format!(
                "{builtin}(): Argument #{position} (${name}) must be of type string, array given"
            ),
        }),
        other => Ok(other.to_string_bytes()),
    }
}

/// `POP3::stripControls( $string )`: `preg_replace( '/[\x00-\x1F\x7F]/u', '', $string )`,
/// which is null for a string that is not valid UTF-8; an array subject is
/// replaced element by element and the failed elements are dropped.
pub fn strip_controls(string: &Value) -> R<Value> {
    fn one(bytes: Vec<u8>) -> Option<Vec<u8>> {
        std::str::from_utf8(&bytes).ok()?;
        Some(
            bytes
                .into_iter()
                .filter(|b| *b >= 0x20 && *b != 0x7f)
                .collect(),
        )
    }
    match string {
        Value::Array(items) => {
            let mut out = PhpArray::new();
            for (k, v) in items.iter() {
                if let Some(text) = one(v.to_string_bytes()) {
                    out.insert(k.clone(), Value::String(text));
                }
            }
            Ok(Value::Array(out))
        }
        other => Ok(one(other.to_string_bytes()).map_or(Value::Null, Value::String)),
    }
}

impl Pop3 {
    /// `new POP3()`.
    pub fn new() -> Self {
        let mut props = PhpArray::new();
        props.insert(key("do_debug"), Value::Int(0));
        for name in ["host", "port", "tval", "username", "password", "pop_conn"] {
            props.insert(key(name), Value::Null);
        }
        props.insert(key("connected"), Value::Bool(false));
        props.insert(key("errors"), Value::Array(PhpArray::new()));
        Self { props }
    }

    /// Assigns a property from outside (the differential harness sets state).
    pub fn assign(&mut self, name: &str, value: Value) {
        self.props.insert(key(name), value);
    }

    /// The properties in declaration order.
    pub fn properties(&self) -> PhpArray {
        self.props.clone()
    }

    fn errors(&self) -> PhpArray {
        match self.props.get(&key("errors")) {
            Some(Value::Array(a)) => a.clone(),
            _ => PhpArray::new(),
        }
    }

    /// `setError( $error )` (debug output is not produced here).
    pub fn set_error(&mut self, error: &Value) -> R<()> {
        if self
            .props
            .get(&key("do_debug"))
            .is_some_and(|v| v.to_int() >= 1)
        {
            return Err(Thrown {
                class: "Error",
                message: "Unsupported: POP3 debug output".into(),
            });
        }
        let mut errors = self.errors();
        let next = errors
            .iter()
            .filter_map(|(k, _)| match k {
                Key::Int(i) => Some(*i),
                Key::String(_) => None,
            })
            .max()
            .map_or(0, |m| m + 1);
        errors.insert(Key::Int(next), error.clone());
        self.props.insert(key("errors"), Value::Array(errors));
        Ok(())
    }

    /// `checkResponse( $string )`.
    pub fn check_response(&mut self, string: &Value) -> R<Value> {
        let bytes = string_arg("strpos", 1, "haystack", string)?;
        if !bytes.starts_with(b"+OK") {
            let mut message = b"Server reported an error: ".to_vec();
            message.extend_from_slice(&bytes);
            self.set_error(&Value::String(message))?;
            return Ok(Value::Bool(false));
        }
        Ok(Value::Bool(true))
    }

    /// `catchWarning( $errno, $errstr, $errfile, $errline )`.
    pub fn catch_warning(
        &mut self,
        errno: &Value,
        errstr: &Value,
        errfile: &Value,
        errline: &Value,
    ) -> R<()> {
        let mut message = b"Connecting to the POP3 server raised a PHP warning:errno: ".to_vec();
        message.extend_from_slice(&errno.to_string_bytes());
        message.extend_from_slice(b" errstr: ");
        message.extend_from_slice(&errstr.to_string_bytes());
        message.extend_from_slice(b"; errfile: ");
        message.extend_from_slice(&errfile.to_string_bytes());
        message.extend_from_slice(b"; errline: ");
        message.extend_from_slice(&errline.to_string_bytes());
        self.set_error(&Value::String(message))
    }

    /// One method call by its PHP name.
    pub fn call(&mut self, method: &str, args: &[Value]) -> R<Value> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        match method {
            "setError" => self.set_error(&arg(0)).map(|()| Value::Null),
            "getErrors" => Ok(Value::Array(self.errors())),
            "checkResponse" => self.check_response(&arg(0)),
            "catchWarning" => self
                .catch_warning(&arg(0), &arg(1), &arg(2), &arg(3))
                .map(|()| Value::Null),
            "stripControls" => strip_controls(&arg(0)),
            other => Err(Thrown {
                class: "Error",
                message: format!("Unsupported POP3 method {other}"),
            }),
        }
    }
}

impl Default for Pop3 {
    fn default() -> Self {
        Self::new()
    }
}
