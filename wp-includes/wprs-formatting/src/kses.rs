//! KSES data policies, block attributes and request-owned default callbacks.
//! Post policies, CSS and restricted attribute values remain explicit gaps.
use crate::escaping::{EscapeContext, EscapeError};
use crate::protocols::{self, ProtocolError};
use std::sync::Arc;
use wprs_hooks::{Callback, Registry};
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::{Key, PhpArray, Value};

/// Pending callback failures belong to the request, preserving the original
/// database error across the value-only WordPress hook interface.
pub struct KsesState<E> {
    failure: Option<EscapeError<E>>,
}
impl<E> Default for KsesState<E> {
    fn default() -> Self {
        Self { failure: None }
    }
}
pub trait KsesContext: EscapeContext + crate::url::UrlContext {
    fn kses_state(&mut self) -> &mut KsesState<Self::Error>;
}
fn fail<C: KsesContext>(ctx: &mut C, error: EscapeError<C::Error>) -> Value {
    if ctx.kses_state().failure.is_none() {
        ctx.kses_state().failure = Some(error);
    }
    ctx.hooks().abort();
    Value::Null
}
/// formatting.php::wp_pre_kses_less_than default-filter adapter.
fn less_than_callback<C: KsesContext>() -> Callback<C> {
    Callback {
        accepted_args: 1,
        function: Arc::new(|ctx, args| {
            let Some(Value::String(text)) = args.first() else {
                return fail(
                    ctx,
                    EscapeError::Unsupported("KSES callback string coercion"),
                );
            };
            match crate::text::pre_kses_less_than(ctx, text) {
                Ok(text) => Value::String(text),
                Err(error) => fail(ctx, error),
            }
        }),
    }
}
/// formatting.php::wp_pre_kses_block_attributes, including remove/re-add order.
fn block_attributes_callback<C: KsesContext>() -> Callback<C> {
    Callback {
        accepted_args: 3,
        function: Arc::new(|ctx, args| {
            let [Value::String(text), context, Value::Array(allowed)] = args else {
                return fail(
                    ctx,
                    EscapeError::Unsupported("KSES block callback arguments"),
                );
            };
            ctx.hooks()
                .remove("pre_kses", "wp_pre_kses_block_attributes", 10);
            let result = filter_block_content(ctx, text, context, allowed);
            ctx.hooks().add(
                "pre_kses",
                "wp_pre_kses_block_attributes",
                10,
                block_attributes_callback(),
            );
            match result {
                Ok(text) => Value::String(text),
                Err(error) => fail(ctx, EscapeError::Unsupported(error.0)),
            }
        }),
    }
}
/// default-filters.php registrations, in pinned insertion order.
pub fn register_defaults<C: KsesContext + 'static>(registry: &mut Registry<C>) {
    registry.add(
        "pre_kses",
        "wp_pre_kses_less_than",
        10,
        less_than_callback(),
    );
    registry.add(
        "pre_kses",
        "wp_pre_kses_block_attributes",
        10,
        block_attributes_callback(),
    );
    registry.add(
        "wp_kses_allowed_html",
        "_wp_kses_allow_note_mention_span",
        10,
        note_mention_span_callback(),
    );
}
/// kses.php::_wp_kses_allow_note_mention_span: `span[class]` for the
/// pre_comment_content context; non-array policies become empty arrays.
fn note_mention_span_callback<C: KsesContext>() -> Callback<C> {
    Callback {
        accepted_args: 2,
        function: Arc::new(|_ctx, args| {
            let mut allowed = match args.first() {
                Some(Value::Array(allowed)) => allowed.clone(),
                _ => PhpArray::new(),
            };
            if !matches!(args.get(1), Some(Value::String(context)) if context == b"pre_comment_content")
            {
                return Value::Array(allowed);
            }
            let mut span = match allowed.get(&Key::String(b"span".to_vec())) {
                Some(Value::Array(span)) => span.clone(),
                _ => PhpArray::new(),
            };
            span.insert(Key::String(b"class".to_vec()), Value::Bool(true));
            allowed.insert(Key::String(b"span".to_vec()), Value::Array(span));
            Value::Array(allowed)
        }),
    }
}

pub fn uri_attributes<C: HookContext>(ctx: &mut C) -> Value {
    let mut names = PhpArray::new();
    for (index, name) in [
        "action",
        "archive",
        "background",
        "cite",
        "classid",
        "codebase",
        "data",
        "formaction",
        "href",
        "icon",
        "longdesc",
        "manifest",
        "poster",
        "profile",
        "src",
        "usemap",
        "xmlns",
    ]
    .iter()
    .enumerate()
    {
        names.insert(
            Key::Int(index as i64),
            Value::String(name.as_bytes().to_vec()),
        );
    }
    apply_filters(ctx, "wp_kses_uri_attributes", Value::Array(names), &[])
}
fn recode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &byte in bytes {
        out.extend_from_slice(match byte {
            b'&' => b"&amp;",
            b'<' => b"&lt;",
            b'>' => b"&gt;",
            b'\'' => b"&apos;",
            b'"' => b"&quot;",
            _ => {
                out.push(byte);
                continue;
            }
        });
    }
    out
}
/// kses.php::wp_kses_hair, including first-duplicate retention, HTML5 value
/// decoding, URI-list filtering, protocol cleanup and normalized reconstruction.
pub fn hair<C: HookContext>(
    ctx: &mut C,
    input: &[u8],
    allowed: &PhpArray,
) -> Result<PhpArray, ProtocolError> {
    let uris = uri_attributes(ctx);
    let mut fragment = b"<wp ".to_vec();
    fragment.extend_from_slice(input);
    fragment.push(b'>');
    let mut out = PhpArray::new();
    let Some(attributes) = wprs_html::attributes::parse_opening_attributes(&fragment, 4) else {
        return Ok(out);
    };
    for attr in attributes {
        let key = Key::from_bytes(attr.name.clone());
        let name_value = match &key {
            Key::Int(n) => Value::Int(*n),
            Key::String(s) => Value::String(s.clone()),
        };
        let is_bool = attr.value.is_none();
        let mut value = attr.value.unwrap_or_default();
        if !is_bool {
            let Value::Array(uris) = &uris else {
                return Err(ProtocolError("URI attributes filter must return an array"));
            };
            if uris.iter().any(|(_, uri)| uri == &name_value) {
                value = protocols::bad_protocol(&value, allowed)?;
            }
        }
        let value = recode(&value);
        let mut whole = attr.name.clone();
        if !is_bool {
            whole.extend_from_slice(b"=\"");
            whole.extend_from_slice(&value);
            whole.push(b'"');
        }
        let mut fields = PhpArray::new();
        fields.insert(Key::String(b"name".to_vec()), name_value.clone());
        fields.insert(Key::String(b"value".to_vec()), Value::String(value));
        fields.insert(
            Key::String(b"whole".to_vec()),
            if is_bool {
                name_value
            } else {
                Value::String(whole)
            },
        );
        fields.insert(
            Key::String(b"vless".to_vec()),
            Value::String(if is_bool {
                b"y".to_vec()
            } else {
                b"n".to_vec()
            }),
        );
        out.insert(key, Value::Array(fields));
    }
    Ok(out)
}

fn lookup<'a>(array: &'a PhpArray, name: &[u8]) -> Option<&'a Value> {
    array
        .iter()
        .find(|(key, _)| **key == Key::from_bytes(name.to_vec()))
        .map(|(_, value)| value)
}
fn data_tags() -> PhpArray {
    let mut tags = PhpArray::new();
    for (tag, attrs) in [
        ("a", &["href", "title"][..]),
        ("abbr", &["title"][..]),
        ("acronym", &["title"][..]),
        ("b", &[][..]),
        ("blockquote", &["cite"][..]),
        ("cite", &[][..]),
        ("code", &[][..]),
        ("del", &["datetime"][..]),
        ("em", &[][..]),
        ("i", &[][..]),
        ("q", &["cite"][..]),
        ("s", &[][..]),
        ("strike", &[][..]),
        ("strong", &[][..]),
    ] {
        let mut allowed = PhpArray::new();
        for attr in attrs {
            allowed.insert(Key::String(attr.as_bytes().to_vec()), Value::Bool(true));
        }
        tags.insert(Key::String(tag.as_bytes().to_vec()), Value::Array(allowed));
    }
    tags
}
fn policy<C: HookContext>(ctx: &mut C, context: &Value) -> Result<PhpArray, ProtocolError> {
    let mut tags = data_tags();
    if let Value::String(name) = context {
        match name.as_slice() {
            b"post" | b"entities" => return Err(ProtocolError("post/entity KSES policy adapter")),
            b"strip" => tags = PhpArray::new(),
            b"user_description" | b"pre_term_description" | b"pre_user_description" => {
                let Value::Array(mut anchor) = lookup(&tags, b"a").expect("default anchor").clone()
                else {
                    unreachable!()
                };
                for attr in [b"rel".as_slice(), b"target"] {
                    anchor.insert(Key::String(attr.to_vec()), Value::Bool(true));
                }
                tags.insert(Key::String(b"a".to_vec()), Value::Array(anchor));
            }
            _ => (),
        }
    }
    let (tags, name) = match context {
        Value::Array(tags) => (tags.clone(), Value::String(b"explicit".to_vec())),
        name => (tags, name.clone()),
    };
    let Value::Array(tags) =
        apply_filters(ctx, "wp_kses_allowed_html", Value::Array(tags), &[name])
    else {
        return Err(ProtocolError(
            "KSES allowed HTML filter must return an array",
        ));
    };
    validate_policy(&tags)?;
    Ok(tags)
}
fn validate_policy(tags: &PhpArray) -> Result<(), ProtocolError> {
    // Value limits, style and directive binding depend on additional core APIs.
    // Fail explicitly rather than treating a restricted attribute as unrestricted.
    for (_, attrs) in tags.iter() {
        if let Value::Array(attrs) = attrs {
            for (name, value) in attrs.iter() {
                if matches!(value, Value::Array(_))
                    || matches!(name, Key::String(s) if s == b"style" || s.starts_with(b"data-wp-bind--"))
                {
                    return Err(ProtocolError(
                        "KSES attribute value limits/CSS/directive adapters",
                    ));
                }
            }
        } else if !matches!(attrs, Value::Bool(_) | Value::Null) {
            return Err(ProtocolError(
                "KSES non-array attribute policy diagnostic adapter",
            ));
        }
    }
    Ok(())
}
fn space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}
fn attributes<C: HookContext>(
    ctx: &mut C,
    name: &[u8],
    raw: &[u8],
    tags: &PhpArray,
    allowed: &PhpArray,
) -> Result<Vec<u8>, ProtocolError> {
    let slash = raw
        .iter()
        .rposition(|b| !space(*b))
        .is_some_and(|i| raw[i] == b'/');
    let mut out = Vec::from(b"<".as_slice());
    out.extend_from_slice(name);
    if let Some(Value::Array(attrs)) = lookup(tags, &name.to_ascii_lowercase())
        && !attrs.is_empty()
    {
        let parsed = hair(ctx, raw, allowed)?;
        for (_, fields) in parsed.iter() {
            let Value::Array(fields) = fields else {
                unreachable!()
            };
            let attr_name = match lookup(fields, b"name").expect("hair name") {
                Value::String(bytes) => bytes.clone(),
                Value::Int(n) => n.to_string().into_bytes(),
                _ => unreachable!(),
            };
            let direct = lookup(attrs, &attr_name);
            let wildcard = attr_name.starts_with(b"data-")
                && attr_name.len() > 5
                && attr_name[5..].iter().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-')
                })
                && lookup(attrs, b"data-*").is_some_and(Value::to_bool);
            let permitted = direct.is_some_and(|v| {
                !matches!(v, Value::Null) && !matches!(v,Value::String(s) if s.is_empty())
            }) || wildcard;
            if permitted {
                let Value::String(whole) = lookup(fields, b"whole").expect("hair whole") else {
                    // Numeric boolean attribute names stringify on concatenation.
                    out.push(b' ');
                    out.extend(
                        attr_name
                            .iter()
                            .copied()
                            .filter(|b| !matches!(b, b'<' | b'>')),
                    );
                    continue;
                };
                out.push(b' ');
                out.extend(whole.iter().copied().filter(|b| !matches!(b, b'<' | b'>')));
            }
        }
    }
    if slash {
        out.extend_from_slice(b" /");
    }
    out.push(b'>');
    Ok(out)
}
/// wp_kses_data using request-owned current-filter context and protocol state.
/// Post policies, CSS and restricted attribute-value policies return errors until
/// their dependencies are ported. Data defaults and boolean attribute maps work.
pub fn data<C: KsesContext>(ctx: &mut C, text: &[u8]) -> Result<Vec<u8>, EscapeError<C::Error>> {
    let context = ctx
        .hooks()
        .current()
        .map(|s| Value::String(s.as_bytes().to_vec()))
        .unwrap_or(Value::Bool(false));
    let result = protocols::allowed_protocols(ctx)
        .and_then(|allowed| content(ctx, text, &context, &allowed, 0));
    if let Some(error) = ctx.kses_state().failure.take() {
        ctx.hooks().resume();
        return Err(error);
    }
    result.map_err(|error| EscapeError::Unsupported(error.0))
}
/// kses.php::wp_kses( $content, $context ) for a named string context, as
/// wp_filter_kses passes current_filter() from a natively run default chain.
pub fn kses_context<C: KsesContext>(
    ctx: &mut C,
    text: &[u8],
    context: &[u8],
) -> Result<Vec<u8>, EscapeError<C::Error>> {
    let context = Value::String(context.to_vec());
    let result = protocols::allowed_protocols(ctx)
        .and_then(|allowed| content(ctx, text, &context, &allowed, 0));
    if let Some(error) = ctx.kses_state().failure.take() {
        ctx.hooks().resume();
        return Err(error);
    }
    result.map_err(|error| EscapeError::Unsupported(error.0))
}
fn content<C: crate::url::UrlContext>(
    ctx: &mut C,
    text: &[u8],
    context: &Value,
    allowed: &PhpArray,
    depth: usize,
) -> Result<Vec<u8>, ProtocolError> {
    if depth > 256 {
        return Err(ProtocolError("KSES recursive content limit"));
    }
    let normalized = crate::entities::normalize_entities(
        &protocols::no_null(text, false),
        b"html",
        ctx.url_entity_tables(),
    );
    let filtered = apply_filters(
        ctx,
        "pre_kses",
        Value::String(normalized),
        &[context.clone(), Value::Array(allowed.clone())],
    );
    if ctx.hooks().is_aborted() {
        return Err(ProtocolError("KSES callback failed"));
    }
    let Value::String(text) = filtered else {
        return Err(ProtocolError(
            "KSES non-string pre-filter diagnostic adapter",
        ));
    };
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        if text[at] == b'>' {
            out.extend_from_slice(b"&gt;");
            at += 1;
            continue;
        }
        if text[at] != b'<' {
            out.push(text[at]);
            at += 1;
            continue;
        }
        let rest = &text[at..];
        let mut end = rest
            .iter()
            .position(|b| *b == b'>')
            .map_or(rest.len(), |i| i + 1);
        if rest.starts_with(b"<!--") {
            let newline = rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
            if let Some(close) = rest
                .windows(3)
                .position(|s| s == b"-->")
                .filter(|i| i + 3 <= newline)
            {
                end = close + 3;
            } else if newline == rest.len() {
                end = rest.len();
            } else if newline + 1 == rest.len() {
                end = newline;
            }
        }
        out.extend(token(ctx, &rest[..end], context, allowed, depth)?);
        at += end;
    }
    Ok(out)
}
fn stable<C: crate::url::UrlContext>(
    ctx: &mut C,
    input: &[u8],
    context: &Value,
    allowed: &PhpArray,
    depth: usize,
) -> Result<Vec<u8>, ProtocolError> {
    let mut previous = input.to_vec();
    for _ in 0..256 {
        let next = content(ctx, &previous, context, allowed, depth + 1)?;
        if next == previous {
            return Ok(next);
        }
        previous = next;
    }
    Err(ProtocolError("KSES recursive filter stability limit"))
}
fn token<C: crate::url::UrlContext>(
    ctx: &mut C,
    input: &[u8],
    context: &Value,
    allowed: &PhpArray,
    depth: usize,
) -> Result<Vec<u8>, ProtocolError> {
    let text = protocols::replace_all(input, b"\\\"", b"\"");
    let bogus = text.ends_with(b">")
        && (text.starts_with(b"</") && text.get(2).is_some_and(|b| !b.is_ascii_alphabetic())
            || text.starts_with(b"<!") && text.get(2).is_some_and(u8::is_ascii_lowercase));
    if bogus {
        let inner = stable(ctx, &text[2..text.len() - 1], context, allowed, depth)?;
        let mut out = text[..2].to_vec();
        out.extend(inner);
        out.push(b'>');
        return Ok(out);
    }
    if text.starts_with(b"<!--") {
        let inner =
            protocols::replace_all(&protocols::replace_all(&text, b"<!--", b""), b"-->", b"");
        let inner = stable(ctx, &inner, context, allowed, depth)?;
        if inner.is_empty() {
            return Ok(Vec::new());
        }
        let mut cleaned = Vec::new();
        for byte in inner {
            if byte != b'-' || cleaned.last() != Some(&b'-') {
                cleaned.push(byte);
            }
        }
        if cleaned.last() == Some(&b'-') {
            cleaned.pop();
        }
        let mut out = b"<!--".to_vec();
        out.extend(cleaned);
        out.extend_from_slice(b"-->");
        return Ok(out);
    }
    let mut at = 1;
    while text.get(at).is_some_and(|b| space(*b)) {
        at += 1;
    }
    let closing = text.get(at) == Some(&b'/');
    if closing {
        at += 1;
        while text.get(at).is_some_and(|b| space(*b)) {
            at += 1;
        }
    }
    let start = at;
    while text
        .get(at)
        .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-')
    {
        at += 1;
    }
    if at == start {
        return Ok(Vec::new());
    }
    let name = &text[start..at];
    let raw = &text[at..];
    let raw = raw.strip_suffix(b">").unwrap_or(raw);
    if raw.contains(&b'>') {
        return Ok(Vec::new());
    }
    let tags = if let Value::Array(tags) = context {
        validate_policy(tags)?;
        tags.clone()
    } else {
        policy(ctx, context)?
    };
    if lookup(&tags, &name.to_ascii_lowercase()).is_none_or(|v| matches!(v, Value::Null)) {
        return Ok(Vec::new());
    }
    if closing {
        let mut out = b"</".to_vec();
        out.extend_from_slice(name);
        out.push(b'>');
        return Ok(out);
    }
    attributes(ctx, name, raw, &tags, allowed)
}

/// blocks.php::_filter_block_content_callback and its caller's byte-regex pass.
/// Matches cannot cross a newline; rtrim removes every trailing dash.
fn repair_block_comments(input: &[u8]) -> Vec<u8> {
    if !input.windows(4).any(|s| s == b"--->") {
        return input.to_vec();
    }
    let mut out = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        if input[at..].starts_with(b"<!--") {
            let start = at + 4;
            let end = input[start..]
                .iter()
                .position(|b| *b == b'\n')
                .map_or(input.len(), |i| start + i);
            if let Some(close) = input[start..end].windows(4).position(|s| s == b"--->") {
                let mut content_end = start + close;
                while content_end > start && input[content_end - 1] == b'-' {
                    content_end -= 1;
                }
                out.extend_from_slice(b"<!--");
                out.extend_from_slice(&input[start..content_end]);
                out.extend_from_slice(b"-->");
                at = start + close + 4;
                continue;
            }
            let after = (end + 1).min(input.len());
            out.extend_from_slice(&input[at..after]);
            at = after;
            continue;
        }
        out.push(input[at]);
        at += 1;
    }
    out
}
/// blocks.php::filter_block_core_template_part_attributes. This rule applies to
/// nested values too, because the pinned recursive filter passes block context.
pub fn template_part_attribute<C: crate::url::UrlContext>(
    ctx: &mut C,
    value: Value,
    name: &Value,
    context: &Value,
) -> Result<Value, ProtocolError> {
    if !value.to_bool() || *name != Value::String(b"tagName".to_vec()) {
        return Ok(value);
    }
    let tags = if let Value::Array(tags) = context {
        tags.clone()
    } else {
        policy(ctx, context)?
    };
    let key = match &value {
        Value::String(bytes) => Key::from_bytes(bytes.clone()),
        Value::Int(n) => Key::Int(*n),
        Value::Bool(flag) => Key::Int(i64::from(*flag)),
        Value::Float(n)
            if n.is_finite()
                && n.fract() == 0.0
                && *n >= i64::MIN as f64
                && *n < -(i64::MIN as f64) =>
        {
            Key::Int(*n as i64)
        }
        _ => {
            return Err(ProtocolError(
                "template-part tagName array-key diagnostic adapter",
            ));
        }
    };
    if tags
        .iter()
        .any(|(candidate, allowed)| *candidate == key && !matches!(allowed, Value::Null))
    {
        Ok(value)
    } else {
        Ok(Value::String(Vec::new()))
    }
}
/// blocks.php::filter_block_kses_value. PHP foreach visits the original entries;
/// changed keys are removed and reinserted in order, with collisions preserved.
pub fn block_value<C: crate::url::UrlContext>(
    ctx: &mut C,
    value: Value,
    context: &Value,
    allowed: &PhpArray,
    block_name: Option<&[u8]>,
) -> Result<Value, ProtocolError> {
    stacker::maybe_grow(64 * 1024, 2 * 1024 * 1024, || match value {
        Value::Array(mut array) => {
            let entries: Vec<_> = array.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            for (key, value) in entries {
                let key_value = match &key {
                    Key::Int(n) => Value::Int(*n),
                    Key::String(s) => Value::String(s.clone()),
                };
                let filtered_key =
                    block_value(ctx, key_value.clone(), context, allowed, block_name)?;
                let mut filtered_value = block_value(ctx, value, context, allowed, block_name)?;
                if block_name == Some(b"core/template-part".as_slice()) {
                    filtered_value =
                        template_part_attribute(ctx, filtered_value, &filtered_key, context)?;
                }
                if filtered_key != key_value {
                    array.remove(&key);
                }
                let key = match filtered_key {
                    Value::Int(n) => Key::Int(n),
                    Value::String(s) => Key::from_bytes(s),
                    _ => unreachable!("array keys stay strings or integers"),
                };
                array.insert(key, filtered_value);
            }
            Ok(Value::Array(array))
        }
        Value::String(bytes) => {
            let protocols = if allowed.is_empty() {
                protocols::allowed_protocols(ctx)?
            } else {
                allowed.clone()
            };
            Ok(Value::String(content(ctx, &bytes, context, &protocols, 0)?))
        }
        scalar => Ok(scalar),
    })
}
/// blocks.php::filter_block_kses. The parser's saved HTML/content stays intact;
/// only attributes and nested blocks are filtered.
pub fn block<C: crate::url::UrlContext>(
    ctx: &mut C,
    mut block: wprs_blocks::Block,
    context: &Value,
    allowed: &PhpArray,
) -> Result<wprs_blocks::Block, ProtocolError> {
    stacker::maybe_grow(64 * 1024, 2 * 1024 * 1024, || {
        let attrs = std::mem::replace(&mut block.attrs, Value::Null);
        block.attrs = block_value(ctx, attrs, context, allowed, block.name.as_deref())?;
        let children = std::mem::take(&mut block.inner_blocks);
        block.inner_blocks = children
            .into_iter()
            .map(|child| self::block(ctx, child, context, allowed))
            .collect::<Result<_, _>>()?;
        Ok(block)
    })
}
/// blocks.php::filter_block_content; shared dependency of the default pre_kses
/// block callback. The callback's remove/re-add behavior is registered separately.
pub fn filter_block_content<C: crate::url::UrlContext>(
    ctx: &mut C,
    text: &[u8],
    context: &Value,
    allowed: &PhpArray,
) -> Result<Vec<u8>, ProtocolError> {
    let text = repair_block_comments(text);
    let blocks = wprs_blocks::parse_blocks(ctx, &text).map_err(ProtocolError)?;
    let blocks = blocks
        .into_iter()
        .map(|block| self::block(ctx, block, context, allowed))
        .collect::<Result<Vec<_>, _>>()?;
    wprs_blocks::serialize::blocks(&blocks)
        .map_err(|_| ProtocolError("block attribute JSON repair/serialization adapter"))
}
