//! The outgoing half of the IXR XML-RPC library: `IXR_Request` serialisation,
//! `WP_HTTP_IXR_Client::__construct` and `::query`, and the part of
//! `IXR_Message::parse` that decides whether a reply is accepted (preamble
//! stripping, root tag check, element limit, well-formedness, fault detection).
use crate::{HttpContext, RequestArgs, wp_remote_retrieve_body, wp_remote_retrieve_response_code};
use wprs_formatting::url_parse::php_parse_url;
use wprs_php::{Key, Value};

/// One IXR parameter as `IXR_Value::calculateType` sees it.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Str(Vec<u8>),
    Bool(bool),
    Int(i64),
}

impl Param {
    /// `IXR_Value::getXml()` for a scalar.
    fn xml(&self) -> Vec<u8> {
        match self {
            Param::Bool(b) => format!("<boolean>{}</boolean>", u8::from(*b)).into_bytes(),
            Param::Int(i) => format!("<int>{i}</int>").into_bytes(),
            Param::Str(bytes) => {
                let mut out = b"<string>".to_vec();
                // htmlspecialchars( $data ): ENT_QUOTES | ENT_SUBSTITUTE.
                for ch in String::from_utf8_lossy(bytes).chars() {
                    match ch {
                        '&' => out.extend(b"&amp;"),
                        '<' => out.extend(b"&lt;"),
                        '>' => out.extend(b"&gt;"),
                        '"' => out.extend(b"&quot;"),
                        '\'' => out.extend(b"&#039;"),
                        c => out.extend(c.to_string().as_bytes()),
                    }
                }
                out.extend(b"</string>");
                out
            }
        }
    }
}

/// `new IXR_Request( $method, $args )->getXml()`.
pub fn request_xml(method: &str, params: &[Param]) -> Vec<u8> {
    let mut xml = format!(
        "<?xml version=\"1.0\"?>\n<methodCall>\n<methodName>{method}</methodName>\n<params>\n"
    )
    .into_bytes();
    for param in params {
        xml.extend(b"<param><value>");
        xml.extend(param.xml());
        xml.extend(b"</value></param>\n");
    }
    xml.extend(b"</params></methodCall>");
    xml
}

fn php_trim(bytes: &[u8]) -> &[u8] {
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = bytes
        .iter()
        .position(|b| !is_space(b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !is_space(b))
        .map_or(start, |i| i + 1);
    &bytes[start..end]
}

/// `preg_replace( '/<\?xml.*?\?>/s', '', $head, 1 )` on the first 100 bytes.
fn strip_xml_declaration(head: &[u8]) -> Vec<u8> {
    let Some(start) = head.windows(5).position(|w| w == b"<?xml") else {
        return head.to_vec();
    };
    let Some(close) = head[start + 5..].windows(2).position(|w| w == b"?>") else {
        return head.to_vec();
    };
    let end = start + 5 + close + 2;
    [&head[..start], &head[end..]].concat()
}

/// `preg_replace( '/^<!DOCTYPE[^>]*+>/i', '', $head, 1 )` on the first 200 bytes.
fn strip_doctype(head: &[u8]) -> Vec<u8> {
    if head.len() >= 9
        && head[..9].eq_ignore_ascii_case(b"<!DOCTYPE")
        && let Some(close) = head[9..].iter().position(|b| *b == b'>')
    {
        return head[9 + close + 1..].to_vec();
    }
    head.to_vec()
}

/// What `IXR_Message::parse()` made of a body.
#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    /// `parse()` returned false.
    Rejected,
    /// `parse()` returned true; the flag is `messageType == 'fault'`.
    Accepted { fault: bool },
}

/// `IXR_Message::parse()` with the default `xmlrpc_element_limit` (30000).
pub fn parse_message(message: &[u8]) -> Parsed {
    let head_len = message.len().min(100);
    let mut next = strip_xml_declaration(&message[..head_len]);
    next.extend(&message[head_len..]);
    let message = php_trim(&next).to_vec();
    if message.is_empty() {
        return Parsed::Rejected;
    }
    let head_len = message.len().min(200);
    let mut next = strip_doctype(&message[..head_len]);
    next.extend(&message[head_len..]);
    let message = php_trim(&next).to_vec();
    if message.is_empty() {
        return Parsed::Rejected;
    }
    let first = &message[..message.len().min(20)];
    let root_len = first
        .iter()
        .position(|b| matches!(b, b'>' | b' ' | b'\t' | b'\r' | b'\n'))
        .unwrap_or(first.len());
    let root = &message[..root_len];
    if !matches!(root, b"<methodCall" | b"<methodResponse" | b"<fault") {
        return Parsed::Rejected;
    }
    if 2 * 30_000 < message.iter().filter(|b| **b == b'<').count() {
        return Parsed::Rejected;
    }
    match xml_well_formed(&message) {
        Some(message_type) => Parsed::Accepted {
            fault: message_type == b"fault",
        },
        None => Parsed::Rejected,
    }
}

fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || (c >= ' ' && c != '\u{FFFE}' && c != '\u{FFFF}')
}

fn name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == ':' || (c as u32) >= 0xC0
}

fn name_char(c: char) -> bool {
    name_start(c) || c.is_ascii_digit() || c == '-' || c == '.' || c == '\u{B7}'
}

struct Scanner<'a> {
    text: &'a str,
    pos: usize,
}

impl Scanner<'_> {
    fn rest(&self) -> &str {
        &self.text[self.pos..]
    }
    fn starts_with(&self, prefix: &str) -> bool {
        self.rest().starts_with(prefix)
    }
    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }
    fn skip_space(&mut self) -> bool {
        let before = self.pos;
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.pos += 1;
        }
        self.pos > before
    }
    fn name(&mut self) -> Option<&str> {
        let start = self.pos;
        let first = self.peek()?;
        if !name_start(first) {
            return None;
        }
        self.pos += first.len_utf8();
        while let Some(c) = self.peek() {
            if !name_char(c) {
                break;
            }
            self.pos += c.len_utf8();
        }
        Some(&self.text[start..self.pos])
    }
    /// A reference after `&`: `lt gt amp quot apos`, `#N`, `#xH`.
    fn reference(&mut self) -> bool {
        debug_assert!(self.starts_with("&"));
        self.pos += 1;
        let rest = self.rest();
        let Some(semi) = rest.find(';') else {
            return false;
        };
        let body = &rest[..semi];
        let ok = match body {
            "lt" | "gt" | "amp" | "quot" | "apos" => true,
            _ if body.starts_with("#x") => {
                !body[2..].is_empty()
                    && body[2..].chars().all(|c| c.is_ascii_hexdigit())
                    && u32::from_str_radix(&body[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                        .is_some_and(is_xml_char)
            }
            _ if body.starts_with('#') => {
                !body[1..].is_empty()
                    && body[1..].chars().all(|c| c.is_ascii_digit())
                    && body[1..]
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .is_some_and(is_xml_char)
            }
            _ => false,
        };
        self.pos += semi + 1;
        ok
    }
}

/// Whether `message` is a well-formed XML document the way expat reads it,
/// with no DTD (so only the five predefined entities exist). Returns the final
/// `messageType` (the last `methodCall`, `methodResponse` or `fault` element
/// opened) when it is.
fn xml_well_formed(message: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(message).ok()?;
    if !text.chars().all(is_xml_char) {
        return None;
    }
    let mut scan = Scanner { text, pos: 0 };
    let mut stack: Vec<String> = Vec::new();
    let mut message_type = Vec::new();
    let mut roots = 0;
    loop {
        if scan.pos >= text.len() {
            break;
        }
        if scan.starts_with("<!--") {
            let end = scan.rest()[4..].find("--")?;
            if !scan.rest()[4 + end..].starts_with("-->") {
                return None;
            }
            scan.pos += 4 + end + 3;
        } else if scan.starts_with("<![CDATA[") {
            if stack.is_empty() {
                return None;
            }
            let end = scan.rest().find("]]>")?;
            scan.pos += end + 3;
        } else if scan.starts_with("<?") {
            scan.pos += 2;
            let target = scan.name()?.to_owned();
            if target.eq_ignore_ascii_case("xml") {
                return None;
            }
            let end = scan.rest().find("?>")?;
            if !scan.rest()[..end].is_empty() && !scan.rest().starts_with([' ', '\t', '\r', '\n']) {
                return None;
            }
            scan.pos += end + 2;
        } else if scan.starts_with("</") {
            scan.pos += 2;
            let name = scan.name()?.to_owned();
            scan.skip_space();
            if !scan.starts_with(">") {
                return None;
            }
            scan.pos += 1;
            if stack.pop().as_deref() != Some(name.as_str()) {
                return None;
            }
        } else if scan.starts_with("<!") {
            return None;
        } else if scan.starts_with("<") {
            scan.pos += 1;
            let name = scan.name()?.to_owned();
            if stack.is_empty() {
                roots += 1;
                if roots > 1 {
                    return None;
                }
            }
            if matches!(name.as_str(), "methodCall" | "methodResponse" | "fault") {
                message_type = name.clone().into_bytes();
            }
            let mut seen: Vec<String> = Vec::new();
            loop {
                let spaced = scan.skip_space();
                if scan.starts_with("/>") {
                    scan.pos += 2;
                    break;
                }
                if scan.starts_with(">") {
                    scan.pos += 1;
                    stack.push(name);
                    break;
                }
                if !spaced {
                    return None;
                }
                let attr = scan.name()?.to_owned();
                if seen.contains(&attr) {
                    return None;
                }
                seen.push(attr);
                scan.skip_space();
                if !scan.starts_with("=") {
                    return None;
                }
                scan.pos += 1;
                scan.skip_space();
                let quote = scan.peek().filter(|c| matches!(c, '"' | '\''))?;
                scan.pos += 1;
                loop {
                    match scan.peek()? {
                        c if c == quote => {
                            scan.pos += 1;
                            break;
                        }
                        '<' => return None,
                        '&' => {
                            if !scan.reference() {
                                return None;
                            }
                        }
                        c => scan.pos += c.len_utf8(),
                    }
                }
            }
        } else {
            // Character data.
            let c = scan.peek()?;
            if stack.is_empty() {
                if matches!(c, ' ' | '\t' | '\n' | '\r') {
                    scan.pos += 1;
                    continue;
                }
                return None;
            }
            if scan.starts_with("]]>") {
                return None;
            }
            if c == '&' {
                if !scan.reference() {
                    return None;
                }
            } else {
                scan.pos += c.len_utf8();
            }
        }
    }
    if !stack.is_empty() || roots != 1 {
        return None;
    }
    Some(message_type)
}

/// `WP_HTTP_IXR_Client`.
#[derive(Debug, Clone)]
pub struct Client {
    pub scheme: String,
    pub server: String,
    pub port: Option<i64>,
    pub path: String,
    pub useragent: String,
    pub timeout: Option<f64>,
}

impl Client {
    /// `new WP_HTTP_IXR_Client( $server, $path )`; `path` is `false` when `None`.
    pub fn new(server: &str, path: Option<&str>) -> Self {
        let (scheme, host, port, path) = match path {
            Some(path) if !(path.is_empty() || path == "0") => {
                ("http".to_owned(), server.to_owned(), None, path.to_owned())
            }
            _ => {
                let bits = php_parse_url(server.as_bytes());
                let get = |name: &str| match &bits {
                    Value::Array(a) => a.get(&Key::String(name.as_bytes().to_vec())).cloned(),
                    _ => None,
                };
                let text = |name: &str| match get(name) {
                    Some(Value::String(s)) => String::from_utf8_lossy(&s).into_owned(),
                    _ => String::new(),
                };
                let port = match get("port") {
                    Some(Value::Int(p)) => Some(p),
                    _ => None,
                };
                let mut path = match get("path") {
                    Some(Value::String(s)) => String::from_utf8_lossy(&s).into_owned(),
                    _ => "/".to_owned(),
                };
                if path.is_empty() || path == "0" {
                    path = "/".to_owned();
                }
                let query = text("query");
                if !(query.is_empty() || query == "0") {
                    path.push('?');
                    path.push_str(&query);
                }
                (text("scheme"), text("host"), port, path)
            }
        };
        Client {
            scheme,
            server: host,
            port,
            path,
            useragent: "The Incutio XML-RPC PHP Library".to_owned(),
            timeout: Some(15.0),
        }
    }

    /// `WP_HTTP_IXR_Client::query( $method, ...$params )`.
    pub fn query<C: HttpContext>(&self, ctx: &mut C, method: &str, params: &[Param]) -> bool {
        let port = match self.port {
            Some(port) if port != 0 => format!(":{port}"),
            _ => String::new(),
        };
        let url = format!("{}://{}{}{}", self.scheme, self.server, port, self.path);
        let mut args = RequestArgs::default();
        args.headers
            .push(("Content-Type".to_owned(), "text/xml".to_owned()));
        args.user_agent = Some(self.useragent.clone());
        args.body = Some(request_xml(method, params));
        if let Some(timeout) = self.timeout {
            args.timeout = Some(timeout);
        }
        let Ok(response) = crate::wp_safe_remote_post(ctx, &url, args) else {
            return false;
        };
        if wp_remote_retrieve_response_code(&response) != 200 {
            return false;
        }
        matches!(
            parse_message(wp_remote_retrieve_body(&response)),
            Parsed::Accepted { fault: false }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_body_matches_ixr_request() {
        let xml = request_xml(
            "weblogUpdates.ping",
            &[Param::Str(b"A <&> \"b\" 'c'".to_vec()), Param::Bool(false)],
        );
        assert_eq!(
            String::from_utf8(xml).unwrap(),
            "<?xml version=\"1.0\"?>\n<methodCall>\n<methodName>weblogUpdates.ping</methodName>\n<params>\n\
             <param><value><string>A &lt;&amp;&gt; &quot;b&quot; &#039;c&#039;</string></value></param>\n\
             <param><value><boolean>0</boolean></value></param>\n</params></methodCall>"
        );
    }

    #[test]
    fn parse_accepts_and_rejects() {
        let ok = b"<?xml version=\"1.0\"?>\n<methodResponse><params/></methodResponse>\n";
        assert_eq!(parse_message(ok), Parsed::Accepted { fault: false });
        let fault = b"<methodResponse><fault><value/></fault></methodResponse>";
        assert_eq!(parse_message(fault), Parsed::Accepted { fault: true });
        for bad in [
            &b""[..],
            b"<response/>",
            b"<methodResponse><params>",
            b"<methodResponse/><methodResponse/>",
            b"<methodResponse>&nbsp;</methodResponse>",
            b"<!-- c --><methodResponse/>",
            b"<methodResponse/>junk",
        ] {
            assert_eq!(parse_message(bad), Parsed::Rejected, "{bad:?}");
        }
    }

    #[test]
    fn client_constructor_reads_urls() {
        let c = Client::new("https://h.example:8080/a/b?x=1", None);
        assert_eq!(
            (
                c.scheme.as_str(),
                c.server.as_str(),
                c.port,
                c.path.as_str()
            ),
            ("https", "h.example", Some(8080), "/a/b?x=1")
        );
        let c = Client::new("h.example", Some("/rpc"));
        assert_eq!(
            (c.scheme.as_str(), c.port, c.path.as_str()),
            ("http", None, "/rpc")
        );
    }
}
