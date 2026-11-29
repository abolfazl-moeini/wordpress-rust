//! Parsed feed state from `wp-includes/SimplePie/src/SimplePie.php`.

use super::item::NAMESPACE_RDF;
use super::misc::{transcode_to_utf8, xml_encoding};
use super::parser::Parser;
use super::source::{
    NAMESPACE_ATOM_03, NAMESPACE_ATOM_10, NAMESPACE_RSS_10, NAMESPACE_RSS_20, NAMESPACE_RSS_090,
};
use super::strings::truthy;
use crate::requests::Thrown;
use wprs_php::functions::trim_default;
use wprs_php::{Key, PhpArray, Value};

pub const TYPE_NONE: i64 = 0;
const TYPE_RSS_090: i64 = 1;
const TYPE_RSS_091_NETSCAPE: i64 = 2;
const TYPE_RSS_091_USERLAND: i64 = 4;
const TYPE_RSS_091: i64 = 6;
const TYPE_RSS_092: i64 = 8;
const TYPE_RSS_093: i64 = 16;
const TYPE_RSS_094: i64 = 32;
const TYPE_RSS_10: i64 = 64;
const TYPE_RSS_20: i64 = 128;
const TYPE_RSS_RDF: i64 = 65;
const TYPE_RSS_SYNDICATION: i64 = 190;
const TYPE_RSS_ALL: i64 = 255;
const TYPE_ATOM_03: i64 = 256;
const TYPE_ATOM_10: i64 = 512;
const TYPE_ATOM_ALL: i64 = 768;
const TYPE_ALL: i64 = 1023;

#[derive(Debug, Default)]
pub struct SimplePie {
    pub data: PhpArray,
    raw_data: Option<Vec<u8>>,
    input_encoding: Option<Vec<u8>>,
    error: Option<Vec<u8>>,
}

fn array(value: &Value) -> Option<&PhpArray> {
    match value {
        Value::Array(array) => Some(array),
        _ => None,
    }
}

fn array_at<'a>(mut root: &'a PhpArray, path: &[&[u8]]) -> Option<&'a PhpArray> {
    for key in path {
        root = root.get_bytes(key).and_then(array)?;
    }
    Some(root)
}

fn tags<'a>(root: &'a PhpArray, namespace: &[u8], tag: &[u8]) -> Option<&'a PhpArray> {
    array_at(root, &[b"child", namespace, tag])
}

fn first(elements: &PhpArray) -> Option<&PhpArray> {
    elements.get(&Key::Int(0)).and_then(array)
}

const FEED_ELEMENTS: &[(i64, &[u8], &[u8])] = &[
    (TYPE_ATOM_10, NAMESPACE_ATOM_10, b"feed"),
    (TYPE_ATOM_03, NAMESPACE_ATOM_03, b"feed"),
    (TYPE_RSS_RDF, NAMESPACE_RDF, b"RDF"),
    (TYPE_RSS_SYNDICATION, NAMESPACE_RSS_20, b"rss"),
];

const RSS_ELEMENTS: &[(i64, &[u8])] = &[
    (TYPE_RSS_10, NAMESPACE_RSS_10),
    (TYPE_RSS_090, NAMESPACE_RSS_090),
    (TYPE_RSS_SYNDICATION, NAMESPACE_RSS_20),
];

impl SimplePie {
    pub fn from_parsed_data(data: PhpArray) -> Self {
        Self {
            data,
            ..Self::default()
        }
    }

    /// `SimplePie::get_type()` caches the result in the public feed data.
    pub fn get_type(&mut self) -> i64 {
        if let Some(Value::Int(feed_type)) = self.data.get_bytes(b"type") {
            return *feed_type;
        }
        let feed_type = self.detect_type();
        self.data
            .insert(Key::from_bytes(b"type".to_vec()), Value::Int(feed_type));
        feed_type
    }

    fn detect_type(&self) -> i64 {
        if tags(&self.data, NAMESPACE_ATOM_10, b"feed").is_some() {
            return TYPE_ATOM_10;
        }
        if tags(&self.data, NAMESPACE_ATOM_03, b"feed").is_some() {
            return TYPE_ATOM_03;
        }
        if let Some(rdf) = tags(&self.data, NAMESPACE_RDF, b"RDF") {
            let mut feed_type = TYPE_ALL;
            if let Some(node) = first(rdf) {
                for (kind, ns) in [
                    (TYPE_RSS_10, NAMESPACE_RSS_10),
                    (TYPE_RSS_090, NAMESPACE_RSS_090),
                ] {
                    if [b"channel".as_slice(), b"image", b"item", b"textinput"]
                        .iter()
                        .any(|tag| tags(node, ns, tag).is_some())
                    {
                        feed_type &= kind;
                    }
                }
            }
            return feed_type;
        }
        let Some(rss) = tags(&self.data, NAMESPACE_RSS_20, b"rss") else {
            return TYPE_NONE;
        };
        let Some(node) = first(rss) else {
            return TYPE_RSS_ALL;
        };
        match array_at(node, &[b"attribs", b""])
            .and_then(|attributes| attributes.get_bytes(b"version"))
        {
            Some(Value::String(version)) => {
                let version = Value::String(trim_default(version).to_vec());
                let feed_type = [
                    (&b"0.91"[..], TYPE_RSS_091),
                    (b"0.92", TYPE_RSS_092),
                    (b"0.93", TYPE_RSS_093),
                    (b"0.94", TYPE_RSS_094),
                    (b"2.0", TYPE_RSS_20),
                ]
                .into_iter()
                .find_map(|(text, kind)| {
                    version
                        .loose_eq(&Value::String(text.to_vec()))
                        .then_some(kind)
                })
                .unwrap_or(TYPE_RSS_ALL);
                if feed_type != TYPE_RSS_091 {
                    return feed_type;
                }
                match array_at(node, &[b"child", b"", b"skiphours", b"hour", b"0"])
                    .and_then(|hour| hour.get_bytes(b"data"))
                {
                    Some(Value::String(hour)) => {
                        let hour = Value::String(trim_default(hour).to_vec());
                        if hour.loose_eq(&Value::String(b"0".to_vec())) {
                            TYPE_RSS_091_NETSCAPE
                        } else if hour.loose_eq(&Value::String(b"24".to_vec())) {
                            TYPE_RSS_091_USERLAND
                        } else {
                            TYPE_RSS_091
                        }
                    }
                    _ => TYPE_RSS_091,
                }
            }
            _ => TYPE_RSS_ALL,
        }
    }

    /// `SimplePie::get_feed_tags()` finds children of the outer feed element.
    pub fn get_feed_tags(&mut self, namespace: &[u8], tag: &[u8]) -> Option<&PhpArray> {
        let feed_type = self.get_type();
        FEED_ELEMENTS.iter().find_map(|&(kind, root_ns, root_tag)| {
            if feed_type & kind == 0 {
                return None;
            }
            let feed = first(tags(&self.data, root_ns, root_tag)?)?;
            tags(feed, namespace, tag)
        })
    }

    /// `SimplePie::get_channel_tags()` also searches within each RSS channel.
    pub fn get_channel_tags(&mut self, namespace: &[u8], tag: &[u8]) -> Option<PhpArray> {
        let feed_type = self.get_type();
        if feed_type & TYPE_ATOM_ALL != 0
            && let Some(value) = self.get_feed_tags(namespace, tag)
            && !value.is_empty()
        {
            return Some(value.clone());
        }
        for &(kind, ns) in RSS_ELEMENTS {
            if feed_type & kind != 0
                && let Some(channel) = self.get_feed_tags(ns, b"channel").and_then(first)
                && let Some(value) = tags(channel, namespace, tag)
            {
                return Some(value.clone());
            }
        }
        None
    }

    /// `SimplePie::get_image_tags()` looks in the RSS image element.
    pub fn get_image_tags(&mut self, namespace: &[u8], tag: &[u8]) -> Option<PhpArray> {
        let feed_type = self.get_type();
        for &(kind, ns) in RSS_ELEMENTS {
            if feed_type & kind == 0 {
                continue;
            }
            let image = if kind == TYPE_RSS_SYNDICATION {
                self.get_channel_tags(ns, b"image")
            } else {
                self.get_feed_tags(ns, b"image").cloned()
            };
            if let Some(value) = image
                .as_ref()
                .and_then(first)
                .and_then(|image| tags(image, namespace, tag))
            {
                return Some(value.clone());
            }
        }
        None
    }
}

impl SimplePie {
    /// `SimplePie::set_raw_data()`.
    pub fn set_raw_data(&mut self, data: Vec<u8>) {
        self.raw_data = Some(data);
    }

    /// `SimplePie::get_raw_data()`.
    pub fn get_raw_data(&self) -> Option<&[u8]> {
        self.raw_data.as_deref()
    }

    /// `SimplePie::set_input_encoding()`.
    pub fn set_input_encoding(&mut self, encoding: &Value) {
        self.input_encoding = encoding.to_bool().then(|| encoding.to_string_bytes());
    }

    /// `SimplePie::error()` for the single raw-data initialization path.
    pub fn error(&self) -> Option<&[u8]> {
        self.error.as_deref()
    }

    /// The raw-data path of `SimplePie::init()` without a configured feed URL.
    /// Cache metadata uses the request's clock and the caller's build timestamp.
    pub fn init_raw_data(&mut self, now: i64, build: i64) -> Result<bool, Thrown> {
        let Some(raw) = self.raw_data.as_deref() else {
            return Ok(false);
        };
        self.error = None;
        self.data = PhpArray::new();
        if !truthy(raw) {
            self.error = Some(b"A feed could not be found at ``. Empty body.".to_vec());
            return Ok(false);
        }

        let mut encodings = Vec::new();
        if let Some(input_encoding) = &self.input_encoding {
            encodings.push(input_encoding.to_ascii_uppercase());
        }
        encodings.extend(xml_encoding(raw));
        encodings.extend([b"UTF-8".to_vec(), b"ISO-8859-1".to_vec()]);
        let mut attempted = Vec::new();
        let mut last_parser = None;
        for encoding in encodings {
            if attempted.contains(&encoding) {
                continue;
            }
            let decoded = transcode_to_utf8(raw, &encoding);
            attempted.push(encoding);
            let Some(decoded) = decoded.filter(|data| truthy(data)) else {
                continue;
            };
            let mut parser = Parser::new();
            if !parser.parse(&[Value::String(decoded), Value::String(b"UTF-8".to_vec())])? {
                last_parser = Some(parser);
                continue;
            }
            self.data = parser.get_data();
            if self.get_type() == TYPE_NONE {
                self.error = Some(b"A feed could not be found at ``. This does not appear to be a valid RSS or Atom feed.".to_vec());
                return Ok(false);
            }
            self.data
                .insert(Key::from_bytes(b"build".to_vec()), Value::Int(build));
            self.data.insert(
                Key::from_bytes(b"cache_expiration_time".to_vec()),
                Value::Int(now + 3600),
            );
            return Ok(true);
        }

        self.error = Some(match last_parser {
            Some(parser) => {
                let mut error =
                    b" is invalid XML, likely due to invalid characters. XML error: ".to_vec();
                error.extend(parser.get_error_string().to_string_bytes());
                error.extend(b" at line ");
                error.extend(
                    parser
                        .get_current_line()
                        .numeric_value()
                        .unwrap_or(Value::Int(0))
                        .to_string_bytes(),
                );
                error.extend(b", column ");
                error.extend(
                    parser
                        .get_current_column()
                        .numeric_value()
                        .unwrap_or(Value::Int(0))
                        .to_string_bytes(),
                );
                error
            }
            None => {
                b"The data could not be converted to UTF-8. Try installing/enabling the  extension."
                    .to_vec()
            }
        });
        Ok(false)
    }
}
