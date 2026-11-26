//! Ports of pure parts of `wp-includes/embed.php` and `wp-includes/class-wp-embed.php`:
//! `wp_embed_defaults`, the audio/video embed handlers, handler (un)registration, the handler
//! lookup of `WP_Embed::get_embed_handler_html()` and `WP_Embed::maybe_make_link()`.
//!
//! A handler callback is one of the [`HandlerCallback`] shapes the corpus exercises; the PHP
//! callable it stands for is named next to each.

use wprs_formatting::escaping::{EscapeContext, esc_html};
use wprs_formatting::query_arg::wp_parse_args;
use wprs_formatting::url::{UrlContext, esc_url};
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn s(v: &[u8]) -> Value {
    Value::String(v.to_vec())
}

fn php_empty(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.is_empty(),
        other => !other.to_bool(),
    }
}

/// `wp_embed_defaults( $url = '' )` over `$GLOBALS['content_width']`.
pub fn wp_embed_defaults<C: HookContext>(
    ctx: &mut C,
    url: &[u8],
    content_width: &Value,
) -> PhpArray {
    let mut width = if php_empty(content_width) {
        0
    } else {
        content_width.to_int()
    };
    if width == 0 {
        width = 500;
    }
    let height = (((width as f64) * 1.5).ceil() as i64).min(1000);
    let mut defaults = PhpArray::new();
    defaults.insert(key("width"), Value::Int(width));
    defaults.insert(key("height"), Value::Int(height));
    match apply_filters(
        ctx,
        "embed_defaults",
        Value::Array(defaults.clone()),
        &[s(url)],
    ) {
        Value::Array(a) => a,
        _ => defaults,
    }
}

fn esc_url_display<C: UrlContext>(ctx: &mut C, url: &[u8]) -> Vec<u8> {
    esc_url(ctx, s(url), Value::Null, s(b"display"))
        .map(|v| v.to_string_bytes())
        .unwrap_or_default()
}

/// `wp_embed_handler_audio( $matches, $attr, $url, $rawattr )`
pub fn wp_embed_handler_audio<C: HookContext + UrlContext>(
    ctx: &mut C,
    attr: &Value,
    url: &[u8],
    rawattr: &Value,
) -> Value {
    let audio = [
        b"[audio src=\"".as_slice(),
        &esc_url_display(ctx, url),
        b"\" /]",
    ]
    .concat();
    apply_filters(
        ctx,
        "wp_embed_handler_audio",
        Value::String(audio),
        &[attr.clone(), s(url), rawattr.clone()],
    )
}

/// `wp_embed_handler_video( $matches, $attr, $url, $rawattr )`
pub fn wp_embed_handler_video<C: HookContext + UrlContext>(
    ctx: &mut C,
    attr: &Value,
    url: &[u8],
    rawattr: &Value,
) -> Value {
    let mut dimensions = Vec::new();
    let dim = |name: &str| match rawattr {
        Value::Array(a) => a.get(&key(name)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    };
    if !php_empty(&dim("width")) && !php_empty(&dim("height")) {
        dimensions.extend(format!("width=\"{}\" ", dim("width").to_int()).into_bytes());
        dimensions.extend(format!("height=\"{}\" ", dim("height").to_int()).into_bytes());
    }
    let video = [
        b"[video ".as_slice(),
        &dimensions,
        b" src=\"",
        &esc_url_display(ctx, url),
        b"\" /]",
    ]
    .concat();
    apply_filters(
        ctx,
        "wp_embed_handler_video",
        Value::String(video),
        &[attr.clone(), s(url), rawattr.clone()],
    )
}

/// The callbacks of the corpus' handlers.
#[derive(Debug, Clone, PartialEq)]
pub enum HandlerCallback {
    /// `wp_embed_handler_audio`
    Audio,
    /// `wp_embed_handler_video`
    Video,
    /// A closure returning `false`.
    ReturnFalse,
    /// A closure returning a fixed string.
    ReturnHtml(Vec<u8>),
    /// A closure returning `$matches[$n]` of the regex.
    ReturnMatch(usize),
    /// A string that is not callable.
    NotCallable,
}

#[derive(Debug, Clone)]
pub struct Handler {
    pub id: Vec<u8>,
    pub regex: Vec<u8>,
    pub callback: HandlerCallback,
}

#[derive(Debug, Default)]
pub struct WpEmbed {
    /// `$handlers[ $priority ][ $id ]`
    pub handlers: std::collections::BTreeMap<i64, Vec<Handler>>,
    pub linkifunknown: bool,
    pub return_false_on_fail: bool,
}

impl WpEmbed {
    pub fn new() -> Self {
        Self {
            handlers: Default::default(),
            linkifunknown: true,
            return_false_on_fail: false,
        }
    }

    /// `register_handler( $id, $regex, $callback, $priority = 10 )`
    pub fn register_handler(
        &mut self,
        id: &[u8],
        regex: &[u8],
        callback: HandlerCallback,
        priority: i64,
    ) {
        let list = self.handlers.entry(priority).or_default();
        let handler = Handler {
            id: id.to_vec(),
            regex: regex.to_vec(),
            callback,
        };
        match list.iter_mut().find(|h| h.id == id) {
            Some(existing) => *existing = handler,
            None => list.push(handler),
        }
    }

    /// `unregister_handler( $id, $priority = 10 )`
    pub fn unregister_handler(&mut self, id: &[u8], priority: i64) {
        if let Some(list) = self.handlers.get_mut(&priority) {
            list.retain(|h| h.id != id);
            // `unset( $this->handlers[ $priority ][ $id ] )` leaves the (empty) priority array.
        }
    }

    /// `get_embed_handler_html( $attr, $url )`: `None` is `false`.
    pub fn get_embed_handler_html<C: HookContext + UrlContext>(
        &self,
        ctx: &mut C,
        attr: &Value,
        url: &[u8],
        content_width: &Value,
    ) -> Option<Value> {
        let rawattr = attr.clone();
        let defaults = wp_embed_defaults(ctx, url, content_width);
        let merged = Value::Array(wp_parse_args(ctx, attr, &Value::Array(defaults)));
        for handlers in self.handlers.values() {
            for handler in handlers {
                let Ok(Some(groups)) = wprs_php::pcre::preg_match(&handler.regex, url) else {
                    continue;
                };
                let matches: Vec<Vec<u8>> = groups
                    .iter()
                    .map(|g| g.map_or_else(Vec::new, |(a, b)| url[a..b].to_vec()))
                    .collect();
                let ret = match &handler.callback {
                    HandlerCallback::NotCallable => continue,
                    HandlerCallback::Audio => wp_embed_handler_audio(ctx, &merged, url, &rawattr),
                    HandlerCallback::Video => wp_embed_handler_video(ctx, &merged, url, &rawattr),
                    HandlerCallback::ReturnFalse => Value::Bool(false),
                    HandlerCallback::ReturnHtml(h) => Value::String(h.clone()),
                    HandlerCallback::ReturnMatch(n) => {
                        Value::String(matches.get(*n).cloned().unwrap_or_default())
                    }
                };
                if ret != Value::Bool(false) {
                    return Some(apply_filters(
                        ctx,
                        "embed_handler_html",
                        ret,
                        &[s(url), merged.clone()],
                    ));
                }
            }
        }
        None
    }

    /// `maybe_make_link( $url )`: `None` is `false`.
    pub fn maybe_make_link<C: HookContext + UrlContext + EscapeContext>(
        &self,
        ctx: &mut C,
        url: &[u8],
    ) -> Option<Value> {
        if self.return_false_on_fail {
            return None;
        }
        let output = if self.linkifunknown {
            let escaped = esc_html(ctx, url)
                .map(|v| v.to_string_bytes())
                .unwrap_or_default();
            [
                b"<a href=\"".as_slice(),
                &esc_url_display(ctx, url),
                b"\">",
                &escaped,
                b"</a>",
            ]
            .concat()
        } else {
            url.to_vec()
        };
        Some(apply_filters(
            ctx,
            "embed_maybe_make_link",
            Value::String(output),
            &[s(url)],
        ))
    }
}
