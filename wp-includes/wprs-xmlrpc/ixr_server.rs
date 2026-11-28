//! Port of `wp-includes/IXR/class-IXR-server.php`: XML-RPC message parsing,
//! response/fault encoding, HTTP output formatting, and `system.*` callbacks.

use crate::Ctx;
use wprs_feeds::Response;
use wprs_http_client::ixr_classes::{
    Message, error_get_xml, htmlspecialchars, new_error, new_value, value_get_xml,
};
use wprs_php::{Key, PhpArray, Value};

/// An `IXR_Error` instance (`code`, `message` — note `message` is stored
/// already escaped by `htmlspecialchars`, matching `IXR_Error::__construct`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IxrError {
    pub code: i64,
    pub message: Vec<u8>,
}

impl IxrError {
    /// `new IXR_Error( $code, $message )`.
    pub fn new(code: i64, message: impl AsRef<[u8]>) -> Self {
        Self {
            code,
            message: htmlspecialchars(message.as_ref()),
        }
    }

    /// `IXR_Error::getXml()`.
    pub fn get_xml(&self) -> Result<Vec<u8>, String> {
        // Construct the exact IXR_Error object with the already-escaped message
        // (matching IXR_Error::__construct -> getXml without double-escaping).
        let mut props = PhpArray::new();
        props.insert(Key::from_bytes(b"code".to_vec()), Value::Int(self.code));
        props.insert(
            Key::from_bytes(b"message".to_vec()),
            Value::String(self.message.clone()),
        );
        let obj = Value::Object {
            class: "IXR_Error".into(),
            properties: props,
        };
        let xml = error_get_xml(&obj).map_err(|e| format!("{}: {}", e.class, e.message))?;
        Ok(xml.to_string_bytes())
    }
}

/// Outcome of dispatching a single XML-RPC method call.
pub enum CallOutcome {
    Value(Value),
    Fault(IxrError),
    Unsupported(String),
}

pub fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

pub fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

/// `IXR_Server::serve()` request parsing step: parse raw XML-RPC bytes into
/// `(methodName, params)` or an XML-RPC fault (`-32700` / `-32600`).
pub fn parse_request(data: &[u8]) -> Result<(Vec<u8>, PhpArray), IxrError> {
    let mut message = Message::new(&Value::String(data.to_vec()));
    let ok = message
        .parse()
        .map_err(|_| IxrError::new(-32700, "parse error. not well formed"))?;
    if !ok {
        return Err(IxrError::new(-32700, "parse error. not well formed"));
    }
    if message.message_type != Value::String(b"methodCall".to_vec()) {
        return Err(IxrError::new(
            -32600,
            "server error. invalid xml-rpc. not conforming to spec. Request must be a methodCall",
        ));
    }
    Ok((message.method_name, message.params))
}

/// `IXR_Server::call()` argument-unwrapping rule:
/// when `count($args) == 1`, pass `$args[0]` directly instead of the array.
pub fn unwrap_single_arg(params: PhpArray) -> Value {
    if params.iter().count() == 1
        && let Some(first) = params.get(&Key::Int(0)).cloned()
    {
        return first;
    }
    Value::Array(params)
}

/// `IXR_Server::setCapabilities()` / `getCapabilities()`.
pub fn capabilities() -> Value {
    let mut xmlrpc = PhpArray::new();
    xmlrpc.insert(key("specUrl"), text("https://xmlrpc.com/spec.md"));
    xmlrpc.insert(key("specVersion"), Value::Int(1));

    let mut faults = PhpArray::new();
    faults.insert(
        key("specUrl"),
        text(
            "https://web.archive.org/web/20240416231938/https://xmlrpc-epi.sourceforge.net/specs/rfc.fault_codes.php",
        ),
    );
    faults.insert(key("specVersion"), Value::Int(20010516));

    let mut multicall = PhpArray::new();
    multicall.insert(
        key("specUrl"),
        text(
            "https://web.archive.org/web/20060624230303/http://www.xmlrpc.com/discuss/msgReader$1208?mode=topic",
        ),
    );
    multicall.insert(key("specVersion"), Value::Int(1));

    let mut caps = PhpArray::new();
    caps.insert(key("xmlrpc"), Value::Array(xmlrpc));
    caps.insert(key("faults_interop"), Value::Array(faults));
    caps.insert(key("system.multicall"), Value::Array(multicall));
    Value::Array(caps)
}

/// `IXR_Server::listMethods()`: user-defined methods plus the three `system.*`
/// callbacks, reversed so server callbacks come first and user methods follow
/// in reverse registration order (exact PHP `array_reverse(array_keys($callbacks))`).
pub fn list_methods(user_methods: &[&str]) -> Value {
    let mut names: Vec<&str> = Vec::with_capacity(user_methods.len() + 3);
    names.extend_from_slice(user_methods);
    names.push("system.getCapabilities");
    names.push("system.listMethods");
    names.push("system.multicall");
    names.reverse();
    let mut out = PhpArray::new();
    for (i, name) in names.into_iter().enumerate() {
        out.insert(Key::Int(i as i64), text(name));
    }
    Value::Array(out)
}

/// Encode a successful XML-RPC method return value using `IXR_Value::getXml()`.
pub fn encode_response_xml(value: &Value) -> Result<Vec<u8>, String> {
    let wrapped = new_value(value, None).map_err(|e| format!("{}: {}", e.class, e.message))?;
    let result_xml = value_get_xml(&wrapped)
        .map_err(|e| format!("{}: {}", e.class, e.message))?
        .to_string_bytes();
    let mut out = b"<methodResponse>\n  <params>\n    <param>\n      <value>\n      ".to_vec();
    out.extend_from_slice(&result_xml);
    out.extend_from_slice(b"\n      </value>\n    </param>\n  </params>\n</methodResponse>\n");
    Ok(out)
}

/// `IXR_Server::output($xml)` with HTTP status override for `wp_xmlrpc_server::error()`.
pub fn output(ctx: &mut Ctx, xml: &[u8], status: u16) -> Result<Response, String> {
    let charset = match wprs_options::get(ctx, "blog_charset", None).map_err(|e| e.to_string())? {
        Value::String(v) => v,
        Value::Null | Value::Bool(false) => Vec::new(),
        other => other.to_string_bytes(),
    };
    let charset_text = String::from_utf8_lossy(&charset).into_owned();
    let mut body = if charset_text.is_empty() {
        b"<?xml version=\"1.0\"?>\n".to_vec()
    } else {
        format!("<?xml version=\"1.0\" encoding=\"{charset_text}\"?>\n").into_bytes()
    };
    body.extend_from_slice(xml);

    let content_type = if charset_text.is_empty() {
        "text/xml".to_string()
    } else {
        format!("text/xml; charset={charset_text}")
    };

    Ok(Response {
        status,
        headers: vec![
            ("Connection".into(), "close".into()),
            ("Content-Type".into(), content_type),
        ],
        body,
    })
}

/// Helper used by tests / callers that construct an `IXR_Error` directly via `ixr_classes`.
#[allow(dead_code)]
pub fn error_from_value(code: i64, msg: &str) -> Result<Vec<u8>, String> {
    let err = new_error(&Value::Int(code), &text(msg))
        .map_err(|e| format!("{}: {}", e.class, e.message))?;
    let xml = error_get_xml(&err).map_err(|e| format!("{}: {}", e.class, e.message))?;
    Ok(xml.to_string_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_method_call() {
        let xml = b"<?xml version=\"1.0\"?>\n<methodCall><methodName>demo.sayHello</methodName><params></params></methodCall>";
        let (name, params) = parse_request(xml).expect("valid call");
        assert_eq!(name, b"demo.sayHello");
        assert!(params.is_empty());
    }

    #[test]
    fn parse_empty_or_bad_xml_faults_32700() {
        let err = parse_request(b"").unwrap_err();
        assert_eq!(err.code, -32700);
        assert_eq!(err.message, b"parse error. not well formed");
    }

    #[test]
    fn parse_method_response_faults_32600() {
        let err = parse_request(b"<methodResponse><params></params></methodResponse>").unwrap_err();
        assert_eq!(err.code, -32600);
    }

    #[test]
    fn list_methods_reverses_registration_order() {
        let Value::Array(list) = list_methods(&["wp.getUsersBlogs", "demo.addTwoNumbers"]) else {
            panic!("expected array");
        };
        let names: Vec<Vec<u8>> = list.iter().map(|(_, v)| v.to_string_bytes()).collect();
        assert_eq!(
            names,
            vec![
                b"system.multicall".to_vec(),
                b"system.listMethods".to_vec(),
                b"system.getCapabilities".to_vec(),
                b"demo.addTwoNumbers".to_vec(),
                b"wp.getUsersBlogs".to_vec(),
            ]
        );
    }
}
