//! WP_Interactivity_API::process_directives() for an interactive root.
//!
//! The PHP pass restricted to the stores the port renders: core/accordion
//! (whose only state is the item's derived `isOpen` closure),
//! core/navigation (no server state, so every state reference is null) and
//! core/tabs (state keyed by tabs id).
//! data-wp-interactive, data-wp-context (objects), data-wp-bind and
//! data-wp-class run; the style, text, each and router-region directives,
//! other namespaces and other state refuse. Event, init and watch
//! directives have no server processor.
use crate::{ThemeContext, ThemeError};
use serde_json::Value as Json;
use wprs_html::tag_processor::{Attribute, AttributeValue, Query, TagProcessor};
use wprs_php::{Key, Value};

fn unsupported<T>(what: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(what.into()))
}

const NAMESPACES: &[&str] = &["core/accordion", "core/navigation", "core/tabs"];

const VOID: &[&[u8]] = &[
    b"AREA",
    b"BASE",
    b"BASEFONT",
    b"BGSOUND",
    b"BR",
    b"COL",
    b"EMBED",
    b"FRAME",
    b"HR",
    b"IMG",
    b"INPUT",
    b"KEYGEN",
    b"LINK",
    b"META",
    b"PARAM",
    b"SOURCE",
    b"TRACK",
    b"WBR",
];
const NO_CLOSER_VISIT: &[&[u8]] = &[
    b"SCRIPT",
    b"IFRAME",
    b"NOEMBED",
    b"NOFRAMES",
    b"STYLE",
    b"TEXTAREA",
    b"TITLE",
    b"XMP",
];

/// parse_directive_name(): ( prefix, suffix, unique_id ).
fn parse_name(name: &[u8]) -> Option<(String, Option<String>, Option<String>)> {
    let name = std::str::from_utf8(name.get(8..)?).ok()?;
    if name.is_empty()
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return None;
    }
    let Some(at) = name.find("--") else {
        return Some((name.to_string(), None, None));
    };
    if at == 0 || name.starts_with('-') {
        return None;
    }
    let prefix = name[..at].to_string();
    let remaining = &name[at..];
    if remaining.bytes().take_while(|c| *c == b'-').count() == 3 {
        let id = &remaining[3..];
        return Some((prefix, None, (!id.is_empty()).then(|| id.to_string())));
    }
    let suffix = &remaining[2..];
    if let Some(u) = suffix.find("---")
        && suffix.as_bytes().get(u + 3) != Some(&b'-')
    {
        let id = &suffix[u + 3..];
        let s = &suffix[..u];
        return Some((
            prefix,
            (!s.is_empty()).then(|| s.to_string()),
            (!id.is_empty()).then(|| id.to_string()),
        ));
    }
    Some((
        prefix,
        (!suffix.is_empty()).then(|| suffix.to_string()),
        None,
    ))
}

fn truthy(value: &Json) -> bool {
    match value {
        Json::Null => false,
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Json::String(s) => !s.is_empty() && s != "0",
        Json::Array(a) => !a.is_empty(),
        Json::Object(o) => !o.is_empty(),
    }
}

/// array_replace_recursive for decoded JSON objects.
fn replace(base: &mut Json, with: &Json) {
    match (base, with) {
        (Json::Object(b), Json::Object(w)) => {
            for (k, v) in w {
                match b.get_mut(k) {
                    Some(existing @ Json::Object(_)) if v.is_object() => replace(existing, v),
                    _ => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (b, w) => *b = w.clone(),
    }
}

struct Pass<'a, C: ThemeContext> {
    ctx: &'a mut C,
    namespaces: Vec<String>,
    contexts: Vec<Json>,
}

impl<C: ThemeContext> Pass<'_, C> {
    /// Directive entries for a prefix, sorted by suffix then unique id.
    #[allow(clippy::type_complexity)]
    fn entries(
        &self,
        p: &mut TagProcessor,
        prefix: &str,
    ) -> Result<Vec<(String, Json, Option<String>, Option<String>)>, ThemeError> {
        let names = p
            .get_attribute_names_with_prefix(format!("data-wp-{prefix}").as_bytes())
            .unwrap_or_default();
        let mut entries = Vec::new();
        for name in names {
            let Some((attr_prefix, suffix, unique)) = parse_name(&name) else {
                continue;
            };
            if attr_prefix != prefix {
                continue;
            }
            let raw = match p.get_attribute(&name) {
                Some(Attribute::Value(v)) => v,
                Some(_) => return unsupported("boolean interactivity directive"),
                None => continue,
            };
            let namespace = self.namespaces.last().cloned().unwrap_or_default();
            let raw = String::from_utf8(raw)
                .map_err(|_| ThemeError::Unsupported("non-UTF-8 directive value".into()))?;
            if raw.contains("::") {
                return unsupported("namespaced directive values");
            }
            let value = match serde_json::from_str::<Json>(&raw) {
                Ok(json) => json,
                Err(_) => Json::String(raw),
            };
            entries.push((namespace, value, suffix, unique));
        }
        entries.sort_by(|a, b| {
            (
                a.2.clone().unwrap_or_default(),
                a.3.clone().unwrap_or_default(),
            )
                .cmp(&(
                    b.2.clone().unwrap_or_default(),
                    b.3.clone().unwrap_or_default(),
                ))
        });
        Ok(entries)
    }

    /// WP_Interactivity_API::evaluate for the accordion store.
    fn evaluate(&mut self, namespace: &str, value: &Json) -> Result<Json, ThemeError> {
        let Json::String(path) = value else {
            return unsupported("non-string directive reference");
        };
        if !NAMESPACES.contains(&namespace) {
            return unsupported("interactivity namespaces the port does not render");
        }
        let (negate, path) = match path.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, path.as_str()),
        };
        let segments: Vec<&str> = path.split('.').collect();
        let result = match segments.as_slice() {
            ["state", "isOpen"] if namespace == "core/accordion" => {
                // The closure: wp_interactivity_get_context()['openByDefault'].
                let context = self
                    .contexts
                    .last()
                    .and_then(|c| c.get(namespace))
                    .cloned()
                    .unwrap_or(Json::Null);
                let derived = self.ctx.theme_state().interactivity_derived.clone();
                if !derived
                    .iter()
                    .any(|(ns, p)| ns == namespace && p == "state.isOpen")
                {
                    self.ctx
                        .theme_state()
                        .interactivity_derived
                        .push((namespace.to_string(), "state.isOpen".to_string()));
                }
                match context.get("openByDefault") {
                    Some(v) => v.clone(),
                    None => return unsupported("accordion item without openByDefault context"),
                }
            }
            ["state", name] => {
                let state = self
                    .ctx
                    .theme_state()
                    .interactivity_state
                    .get(&Key::from_bytes(namespace.as_bytes().to_vec()))
                    .cloned();
                match state {
                    Some(Value::Array(s))
                        if s.get(&Key::from_bytes(name.as_bytes().to_vec())).is_some() =>
                    {
                        return unsupported("server state the directive pass does not evaluate");
                    }
                    _ => Json::Null,
                }
            }
            ["context", rest @ ..] => {
                let mut current = self
                    .contexts
                    .last()
                    .and_then(|c| c.get(namespace))
                    .cloned()
                    .unwrap_or(Json::Null);
                for segment in rest {
                    if *segment == "length" {
                        return unsupported("length in directive paths");
                    }
                    current = current.get(*segment).cloned().unwrap_or(Json::Null);
                }
                current
            }
            _ => Json::Null,
        };
        Ok(if negate {
            Json::Bool(!truthy(&result))
        } else {
            result
        })
    }

    fn enter(&mut self, p: &mut TagProcessor, prefixes: &[String]) -> Result<(), ThemeError> {
        for prefix in ["interactive", "context", "bind", "class"] {
            if !prefixes.iter().any(|x| x == prefix) {
                continue;
            }
            match prefix {
                "interactive" => {
                    let value = match p.get_attribute(b"data-wp-interactive") {
                        Some(Attribute::Value(v)) => String::from_utf8_lossy(&v).into_owned(),
                        _ => return unsupported("empty data-wp-interactive"),
                    };
                    if !NAMESPACES.contains(&value.as_str()) {
                        return unsupported("interactivity namespaces the port does not render");
                    }
                    self.namespaces.push(value);
                }
                "context" => {
                    let mut context = self
                        .contexts
                        .last()
                        .cloned()
                        .unwrap_or(Json::Object(Default::default()));
                    for (namespace, value, suffix, _) in self.entries(p, "context")? {
                        if suffix.is_some() || namespace.is_empty() {
                            continue;
                        }
                        let value = if value.is_object() {
                            value
                        } else {
                            return unsupported("non-object directive context");
                        };
                        let mut wrapper = serde_json::Map::new();
                        wrapper.insert(namespace, value);
                        replace(&mut context, &Json::Object(wrapper));
                    }
                    self.contexts.push(context);
                }
                "bind" => {
                    for (namespace, value, suffix, unique) in self.entries(p, "bind")? {
                        let Some(suffix) = suffix else { continue };
                        if unique.is_some() {
                            continue;
                        }
                        if suffix.starts_with("on") || p.get_tag().as_deref() == Some(b"OBJECT") {
                            return unsupported("bind directives on event handlers or objects");
                        }
                        let result = self.evaluate(&namespace, &value)?;
                        let dashed = suffix.len() > 5 && suffix.as_bytes()[4] == b'-';
                        let text = match &result {
                            Json::Null => None,
                            Json::Bool(false) if !dashed => None,
                            Json::Bool(b) if dashed => Some(if *b {
                                "true".to_string()
                            } else {
                                "false".to_string()
                            }),
                            Json::Bool(true) => {
                                p.set_attribute(suffix.as_bytes(), AttributeValue::Bool(true));
                                continue;
                            }
                            Json::String(s) => Some(s.clone()),
                            _ => return unsupported("non-string bound directive values"),
                        };
                        match text {
                            Some(t) => {
                                p.set_attribute(
                                    suffix.as_bytes(),
                                    AttributeValue::Text(t.into_bytes()),
                                );
                            }
                            None => {
                                p.remove_attribute(suffix.as_bytes());
                            }
                        }
                    }
                }
                "class" => {
                    for (namespace, value, suffix, unique) in self.entries(p, "class")? {
                        let Some(suffix) = suffix else { continue };
                        let class = match unique {
                            Some(u) => format!("{suffix}---{u}"),
                            None => suffix,
                        };
                        if truthy(&self.evaluate(&namespace, &value)?) {
                            p.add_class(class.as_bytes());
                        } else {
                            p.remove_class(class.as_bytes());
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
        Ok(())
    }

    fn exit(&mut self, prefixes: &[String]) {
        // Reversed processor order; only interactive and context keep stacks.
        if prefixes.iter().any(|x| x == "context") {
            self.contexts.pop();
        }
        if prefixes.iter().any(|x| x == "interactive") {
            self.namespaces.pop();
        }
    }
}

/// WP_Interactivity_API::process_directives for the root's output.
pub fn process<C: ThemeContext>(ctx: &mut C, html: &[u8]) -> Result<Vec<u8>, ThemeError> {
    if !html.windows(8).any(|w| w == b"data-wp-") {
        return Ok(html.to_vec());
    }
    let mut pass = Pass {
        ctx,
        namespaces: Vec::new(),
        contexts: Vec::new(),
    };
    let mut p = TagProcessor::new(html.to_vec());
    let mut stack: Vec<(Vec<u8>, Vec<String>)> = Vec::new();
    let query = Query {
        tag_name: None,
        class_name: None,
        match_offset: 0,
        visit_closers: true,
    };
    while p.next_tag(Some(&query)) {
        let Some(tag) = p.get_tag() else { continue };
        if tag == b"SVG" || tag == b"MATH" {
            // skip_to_tag_closer(): directives inside are ignored (with a
            // _doing_it_wrong notice when the tag itself carries any).
            let named = Query {
                tag_name: Some(tag.clone()),
                class_name: None,
                match_offset: 0,
                visit_closers: true,
            };
            let mut depth: i64 = 1;
            while depth > 0 && p.next_tag(Some(&named)) {
                if p.has_self_closing_flag() {
                    continue;
                }
                depth += if p.is_tag_closer() { -1 } else { 1 };
            }
            continue;
        }
        let closer = p.is_tag_closer();
        let prefixes = if closer {
            match stack.last() {
                Some((name, prefixes)) if *name == tag => {
                    let prefixes = prefixes.clone();
                    stack.pop();
                    prefixes
                }
                // Unbalanced markup: process_directives returns the input.
                _ => return Ok(html.to_vec()),
            }
        } else {
            let names = p
                .get_attribute_names_with_prefix(b"data-wp-")
                .unwrap_or_default();
            if names.iter().any(|n| n.starts_with(b"data-wp-each-child")) {
                return unsupported("data-wp-each-child");
            }
            let mut prefixes = Vec::new();
            for name in &names {
                let Some((prefix, _, _)) = parse_name(name) else {
                    continue;
                };
                match prefix.as_str() {
                    "interactive" | "context" | "bind" | "class" => prefixes.push(prefix),
                    "router-region" | "style" | "text" | "each" => {
                        return unsupported("interactivity directives other than accordion's");
                    }
                    _ => {}
                }
            }
            let visits_closer =
                !VOID.contains(&tag.as_slice()) && !NO_CLOSER_VISIT.contains(&tag.as_slice());
            if visits_closer {
                stack.push((tag.clone(), prefixes.clone()));
            }
            prefixes
        };
        if prefixes.is_empty() {
            continue;
        }
        let visits_closer =
            !VOID.contains(&tag.as_slice()) && !NO_CLOSER_VISIT.contains(&tag.as_slice());
        if !closer {
            pass.enter(&mut p, &prefixes)?;
        }
        if closer || !visits_closer {
            pass.exit(&prefixes);
        }
    }
    if !stack.is_empty() {
        return Ok(html.to_vec());
    }
    Ok(p.get_updated_html())
}
