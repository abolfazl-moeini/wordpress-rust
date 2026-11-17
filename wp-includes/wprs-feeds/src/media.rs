//! wp-includes/media.php: wp_filter_content_tags and the image/iframe
//! loading-optimization helpers it calls. Attachment images whose
//! `_wp_attachment_metadata` exists (width/height/srcset from metadata) are
//! not ported and refuse explicitly; images without metadata follow the
//! source, which adds neither dimensions nor srcset.
use crate::content::{esc_attr, replace};
use crate::{FeedContext, FeedError, unsupported};
use wprs_hooks::apply_filters;
use wprs_html::tag_processor::{Attribute, AttributeValue, Query, TagProcessor};
use wprs_php::{Key, PhpArray, Value, pcre};

/// Request-level state behind the function statics of
/// wp_increase_content_media_count, wp_high_priority_element_flag and
/// wp_omit_loading_attr_threshold, plus `$wp_query->in_the_loop` for the
/// main query.
#[derive(Debug, Clone)]
pub struct MediaState {
    pub content_media_count: i64,
    pub high_priority_element: bool,
    pub omit_threshold: Option<Value>,
    /// in_the_loop() for the main query.
    pub in_the_loop: bool,
}
impl Default for MediaState {
    fn default() -> Self {
        Self {
            content_media_count: 0,
            high_priority_element: true,
            omit_threshold: None,
            in_the_loop: false,
        }
    }
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}
fn text(v: &[u8]) -> Value {
    Value::String(v.to_vec())
}
fn get<'a>(array: &'a PhpArray, name: &str) -> Option<&'a Value> {
    array.get(&key(name)).filter(|v| !matches!(v, Value::Null))
}
fn is_str(value: Option<&Value>, s: &[u8]) -> bool {
    matches!(value, Some(Value::String(v)) if v == s)
}

/// media.php::wp_lazy_loading_enabled.
pub fn wp_lazy_loading_enabled<C: FeedContext>(
    ctx: &mut C,
    tag_name: &str,
    context: &Value,
) -> bool {
    let default = matches!(tag_name, "img" | "iframe");
    apply_filters(
        ctx,
        "wp_lazy_loading_enabled",
        Value::Bool(default),
        &[text(tag_name.as_bytes()), context.clone()],
    )
    .to_bool()
}

/// media.php::wp_increase_content_media_count.
fn increase_content_media_count<C: FeedContext>(ctx: &mut C, amount: i64) -> i64 {
    let state = &mut ctx.feed_state().media;
    state.content_media_count += amount;
    state.content_media_count
}

/// media.php::wp_omit_loading_attr_threshold (run once per request).
fn omit_loading_attr_threshold<C: FeedContext>(ctx: &mut C) -> Value {
    if let Some(value) = ctx.feed_state().media.omit_threshold.clone() {
        return value;
    }
    let value = apply_filters(ctx, "wp_omit_loading_attr_threshold", Value::Int(3), &[]);
    ctx.feed_state().media.omit_threshold = Some(value.clone());
    value
}

/// `$a < $b` / `$a <= $b` for the integer values these helpers compare.
fn int_value(value: &Value, what: &str) -> Result<i64, FeedError> {
    match value {
        Value::Int(n) => Ok(*n),
        Value::Bool(b) => Ok(i64::from(*b)),
        _ => unsupported(format!("non-integer {what}")),
    }
}

fn min_priority_img_pixels<C: FeedContext>(ctx: &mut C) -> Result<i64, FeedError> {
    let value = apply_filters(ctx, "wp_min_priority_img_pixels", Value::Int(50000), &[]);
    int_value(&value, "wp_min_priority_img_pixels")
}

/// `$attr['width'] * $attr['height']` for the integer dimensions used here.
fn pixels(attr: &PhpArray) -> Result<i64, FeedError> {
    let dim = |name| match get(attr, name) {
        Some(Value::Int(n)) => Ok(*n),
        _ => unsupported("non-integer image dimensions"),
    };
    Ok(dim("width")?.saturating_mul(dim("height")?))
}

/// media.php::wp_maybe_add_fetchpriority_high_attr.
fn maybe_add_fetchpriority_high_attr<C: FeedContext>(
    ctx: &mut C,
    mut loading_attrs: PhpArray,
    tag_name: &str,
    attr: &PhpArray,
) -> Result<PhpArray, FeedError> {
    if tag_name != "img" {
        return Ok(loading_attrs);
    }
    let existing = get(attr, "fetchpriority");
    if existing.is_some() && !is_str(existing, b"auto") {
        if is_str(existing, b"high") {
            loading_attrs.insert(key("fetchpriority"), text(b"high"));
            ctx.feed_state().media.high_priority_element = false;
        }
        return Ok(loading_attrs);
    }
    if is_str(loading_attrs.get(&key("loading")), b"lazy") {
        return Ok(loading_attrs);
    }
    if !ctx.feed_state().media.high_priority_element {
        return Ok(loading_attrs);
    }
    if min_priority_img_pixels(ctx)? <= pixels(attr)? {
        if !is_str(existing, b"auto") {
            loading_attrs.insert(key("fetchpriority"), text(b"high"));
        }
        ctx.feed_state().media.high_priority_element = false;
    }
    Ok(loading_attrs)
}

fn finish<C: FeedContext>(
    ctx: &mut C,
    loading_attrs: PhpArray,
    tag_name: &str,
    attr: &PhpArray,
    context: &Value,
) -> Result<PhpArray, FeedError> {
    match apply_filters(
        ctx,
        "wp_get_loading_optimization_attributes",
        Value::Array(loading_attrs),
        &[
            text(tag_name.as_bytes()),
            Value::Array(attr.clone()),
            context.clone(),
        ],
    ) {
        Value::Array(attrs) => Ok(attrs),
        _ => unsupported("non-array wp_get_loading_optimization_attributes result"),
    }
}

/// media.php::wp_get_loading_optimization_attributes for front-end requests
/// (is_admin() is false).
pub fn wp_get_loading_optimization_attributes<C: FeedContext>(
    ctx: &mut C,
    tag_name: &str,
    attr: &PhpArray,
    context: &Value,
) -> Result<PhpArray, FeedError> {
    let pre = apply_filters(
        ctx,
        "pre_wp_get_loading_optimization_attributes",
        Value::Bool(false),
        &[
            text(tag_name.as_bytes()),
            Value::Array(attr.clone()),
            context.clone(),
        ],
    );
    if let Value::Array(attrs) = pre {
        return Ok(attrs);
    }
    let mut loading_attrs = PhpArray::new();
    let is_context = |name: &[u8]| matches!(context, Value::String(c) if c == name);
    if is_context(b"template") || !matches!(tag_name, "img" | "iframe") {
        return finish(ctx, loading_attrs, tag_name, attr, context);
    }
    for filter in ["the_content", "widget_text_content", "widget_block_content"] {
        if !is_context(filter.as_bytes()) && ctx.hooks().doing(Some(filter)) {
            return finish(ctx, loading_attrs, tag_name, attr, context);
        }
    }
    if tag_name == "img" {
        let decoding = get(attr, "decoding")
            .cloned()
            .unwrap_or_else(|| text(b"async"));
        loading_attrs.insert(key("decoding"), decoding);
    }
    if get(attr, "width").is_none() || get(attr, "height").is_none() {
        return finish(ctx, loading_attrs, tag_name, attr, context);
    }
    let mut maybe_in_viewport: Option<bool> = None;
    let mut increase_count = false;
    let mut maybe_increase_count = false;
    if let Some(loading) = get(attr, "loading") {
        maybe_in_viewport = Some(!matches!(loading, Value::String(l) if l == b"lazy"));
    }
    let existing = get(attr, "fetchpriority").cloned();
    let existing = existing.as_ref();
    let is_low = is_str(existing, b"low");
    if is_str(existing, b"high") {
        if maybe_in_viewport == Some(false) {
            return unsupported("lazy-loaded images marked as high priority");
        }
        maybe_in_viewport = Some(true);
    } else if is_low {
        maybe_in_viewport = Some(false);
        loading_attrs.insert(key("fetchpriority"), text(b"low"));
    } else if is_str(existing, b"auto") {
        loading_attrs.insert(key("fetchpriority"), text(b"auto"));
    }
    if maybe_in_viewport.is_none() {
        let mut header = PhpArray::new();
        header.insert(key("template_part_header"), Value::Bool(true));
        header.insert(key("get_header_image_tag"), Value::Bool(true));
        let header = apply_filters(
            ctx,
            "wp_loading_optimization_force_header_contexts",
            Value::Array(header),
            &[],
        );
        let Value::Array(header) = header else {
            return unsupported("non-array wp_loading_optimization_force_header_contexts");
        };
        let enforced = match context {
            Value::String(c) => get(&header, &String::from_utf8_lossy(c)).is_some(),
            _ => false,
        };
        if enforced {
            maybe_in_viewport = Some(true);
            maybe_increase_count = true;
        } else if ctx.feed_state().media.in_the_loop {
            let count = increase_content_media_count(ctx, 0);
            increase_count = true;
            let threshold = omit_loading_attr_threshold(ctx);
            maybe_in_viewport =
                Some(count < int_value(&threshold, "wp_omit_loading_attr_threshold")?);
        } else if ctx.hooks().did_action("get_header") > 0 {
            return unsupported("loading optimization before the main loop in classic templates");
        }
    }
    if maybe_in_viewport == Some(true) {
        loading_attrs = maybe_add_fetchpriority_high_attr(ctx, loading_attrs, tag_name, attr)?;
    } else if !is_low && wp_lazy_loading_enabled(ctx, tag_name, context) {
        loading_attrs.insert(key("loading"), text(b"lazy"));
    }
    // The pixel threshold filter only runs for header-enforced contexts.
    if !is_str(existing, b"auto")
        && (increase_count
            || (maybe_increase_count && min_priority_img_pixels(ctx)? <= pixels(attr)?))
    {
        increase_content_media_count(ctx, 1);
    }
    finish(ctx, loading_attrs, tag_name, attr, context)
}

fn capture(pattern: &[u8], subject: &[u8]) -> Result<Option<Vec<u8>>, FeedError> {
    Ok(pcre::preg_match(pattern, subject)?
        .and_then(|groups| groups.get(1).copied().flatten())
        .map(|(s, e)| subject[s..e].to_vec()))
}

fn optional(value: Option<Vec<u8>>) -> Value {
    value.map_or(Value::Null, Value::String)
}

/// `(int)` of the digit captures used for width/height.
fn digits(value: Option<Vec<u8>>) -> Value {
    value.map_or(Value::Null, |v| Value::Int(Value::String(v).to_int()))
}

/// media.php::wp_img_tag_add_loading_optimization_attrs.
pub fn wp_img_tag_add_loading_optimization_attrs<C: FeedContext>(
    ctx: &mut C,
    image: &[u8],
    context: &Value,
) -> Result<Vec<u8>, FeedError> {
    let src = capture(b"/ src=[\"']?([^\"']*)/i", image)?;
    let width = capture(b"/ width=[\"']([0-9]+)[\"']/", image)?;
    let height = capture(b"/ height=[\"']([0-9]+)[\"']/", image)?;
    let loading = capture(b"/ loading=[\"']([A-Za-z]+)[\"']/", image)?;
    let fetchpriority = capture(b"/ fetchpriority=[\"']([A-Za-z]+)[\"']/", image)?;
    let decoding = capture(b"/ decoding=[\"']([A-Za-z]+)[\"']/", image)?;
    let mut attr = PhpArray::new();
    attr.insert(key("src"), optional(src));
    attr.insert(key("width"), digits(width));
    attr.insert(key("height"), digits(height));
    attr.insert(key("loading"), optional(loading.clone()));
    attr.insert(key("fetchpriority"), optional(fetchpriority.clone()));
    attr.insert(key("decoding"), optional(decoding.clone()));
    let mut attrs = wp_get_loading_optimization_attributes(ctx, "img", &attr, context)?;
    let mut image = image.to_vec();
    let contains = |image: &[u8], needle: &[u8]| image.windows(needle.len()).any(|w| w == needle);
    if !contains(&image, b" src=\"") {
        return Ok(image);
    }
    let empty = |v: &Option<Vec<u8>>| v.as_ref().is_none_or(|v| v.is_empty() || v == b"0");
    if empty(&decoding) {
        let current = attrs.get(&key("decoding")).cloned();
        let filtered = apply_filters(
            ctx,
            "wp_img_tag_add_decoding_attr",
            current
                .clone()
                .filter(|v| !matches!(v, Value::Null))
                .unwrap_or(Value::Bool(false)),
            &[text(&image), context.clone()],
        );
        if current.is_some_and(|v| !matches!(v, Value::Null)) && !filtered.to_bool() {
            attrs.remove(&key("decoding"));
        } else if matches!(&filtered, Value::String(v) if [b"async".as_slice(), b"sync", b"auto"].contains(&v.as_slice()))
        {
            attrs.insert(key("decoding"), filtered);
        }
        if let Some(value) = attrs.get(&key("decoding")).filter(|v| v.to_bool()) {
            let value = attr_text(value)?;
            let attribute = [
                b"<img decoding=\"".as_slice(),
                &esc_attr(ctx, &value)?,
                b"\"",
            ]
            .concat();
            image = replace(&image, b"<img", &attribute);
        }
    }
    if !contains(&image, b" width=\"") || !contains(&image, b" height=\"") {
        return Ok(image);
    }
    let enabled = wp_lazy_loading_enabled(ctx, "img", context);
    if empty(&loading) && enabled {
        let current = attrs.get(&key("loading")).cloned();
        let filtered = apply_filters(
            ctx,
            "wp_img_tag_add_loading_attr",
            current
                .clone()
                .filter(|v| !matches!(v, Value::Null))
                .unwrap_or(Value::Bool(false)),
            &[text(&image), context.clone()],
        );
        if current.is_some_and(|v| !matches!(v, Value::Null)) && !filtered.to_bool() {
            attrs.remove(&key("loading"));
        } else if matches!(&filtered, Value::String(v) if v == b"lazy" || v == b"eager") {
            let high = is_str(attrs.get(&key("fetchpriority")), b"high");
            let unchanged = attrs.get(&key("loading")) == Some(&filtered);
            if high && !unchanged && is_str(Some(&filtered), b"lazy") {
                return unsupported("lazy-loaded images marked as high priority");
            }
            attrs.insert(key("loading"), filtered);
        }
        if let Some(value) = attrs.get(&key("loading")).filter(|v| v.to_bool()) {
            let value = attr_text(value)?;
            let attribute = [
                b"<img loading=\"".as_slice(),
                &esc_attr(ctx, &value)?,
                b"\"",
            ]
            .concat();
            image = replace(&image, b"<img", &attribute);
        }
    }
    if empty(&fetchpriority)
        && let Some(value) = attrs.get(&key("fetchpriority")).filter(|v| v.to_bool())
    {
        let value = attr_text(value)?;
        let attribute = [
            b"<img fetchpriority=\"".as_slice(),
            &esc_attr(ctx, &value)?,
            b"\"",
        ]
        .concat();
        image = replace(&image, b"<img", &attribute);
    }
    Ok(image)
}

/// String conversion of a filtered attribute value before esc_attr.
fn attr_text(value: &Value) -> Result<Vec<u8>, FeedError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(n) => Ok(n.to_string().into_bytes()),
        Value::Bool(true) => Ok(b"1".to_vec()),
        _ => unsupported("non-scalar loading optimization attribute"),
    }
}

/// media.php::wp_sizes_attribute_includes_valid_auto.
pub fn sizes_includes_valid_auto(sizes: &[u8]) -> bool {
    let first = sizes.split(|c| *c == b',').next().unwrap_or_default();
    trim_html_space(first).eq_ignore_ascii_case(b"auto")
}

fn trim_html_space(value: &[u8]) -> &[u8] {
    let space = |c: &u8| matches!(c, b' ' | b'\t' | 0x0c | b'\r' | b'\n');
    let start = value.iter().position(|c| !space(c)).unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|c| !space(c))
        .map_or(start, |i| i + 1);
    &value[start..end]
}

/// media.php::wp_img_tag_add_auto_sizes.
pub fn wp_img_tag_add_auto_sizes<C: FeedContext>(
    ctx: &mut C,
    image: &[u8],
) -> Result<Vec<u8>, FeedError> {
    if !apply_filters(ctx, "wp_img_tag_add_auto_sizes", Value::Bool(true), &[]).to_bool() {
        return Ok(image.to_vec());
    }
    let mut processor = TagProcessor::new(image.to_vec());
    let query = Query {
        tag_name: Some(b"IMG".to_vec()),
        ..Query::default()
    };
    if !processor.next_tag(Some(&query)) {
        return Ok(image.to_vec());
    }
    match processor.get_attribute(b"loading") {
        Some(Attribute::Value(loading))
            if trim_html_space(&loading).eq_ignore_ascii_case(b"lazy") => {}
        _ => return Ok(image.to_vec()),
    }
    match processor.get_attribute(b"width") {
        Some(Attribute::Value(width)) if !width.is_empty() => {}
        _ => return Ok(image.to_vec()),
    }
    let Some(Attribute::Value(sizes)) = processor.get_attribute(b"sizes") else {
        return Ok(image.to_vec());
    };
    if sizes_includes_valid_auto(&sizes) {
        return Ok(image.to_vec());
    }
    processor.set_attribute(
        b"sizes",
        AttributeValue::Text([b"auto, ".as_slice(), &sizes].concat()),
    );
    Ok(processor.get_updated_html())
}

/// media.php::wp_iframe_tag_add_loading_attr.
pub fn wp_iframe_tag_add_loading_attr<C: FeedContext>(
    ctx: &mut C,
    iframe: &[u8],
    context: &Value,
) -> Result<Vec<u8>, FeedError> {
    let contains = |needle: &[u8]| iframe.windows(needle.len()).any(|w| w == needle);
    let dimension = |present: bool| {
        if present {
            Value::Int(100)
        } else {
            Value::Null
        }
    };
    let mut attr = PhpArray::new();
    attr.insert(key("width"), dimension(contains(b" width=\"")));
    attr.insert(key("height"), dimension(contains(b" height=\"")));
    attr.insert(key("loading"), Value::Null);
    let attrs = wp_get_loading_optimization_attributes(ctx, "iframe", &attr, context)?;
    if !contains(b" src=\"") || !contains(b" width=\"") || !contains(b" height=\"") {
        return Ok(iframe.to_vec());
    }
    let value = attrs
        .get(&key("loading"))
        .filter(|v| !matches!(v, Value::Null))
        .cloned()
        .unwrap_or(Value::Bool(false));
    let value = apply_filters(
        ctx,
        "wp_iframe_tag_add_loading_attr",
        value,
        &[text(iframe), context.clone()],
    );
    if !value.to_bool() {
        return Ok(iframe.to_vec());
    }
    let value = match value {
        Value::String(v) if v == b"lazy" || v == b"eager" => v,
        _ => b"lazy".to_vec(),
    };
    let attribute = [
        b"<iframe loading=\"".as_slice(),
        &esc_attr(ctx, &value)?,
        b"\"",
    ]
    .concat();
    Ok(replace(iframe, b"<iframe", &attribute))
}

/// wp_get_attachment_metadata for the paths ported here: attachments
/// without stored metadata return false; stored metadata refuses.
fn require_no_attachment_metadata<C: FeedContext>(
    ctx: &mut C,
    attachment_id: i64,
) -> Result<(), FeedError> {
    let prefix = ctx.table_prefix();
    let rows = ctx.query_column(&format!(
        "SELECT meta_value FROM {prefix}postmeta WHERE post_id = {attachment_id} AND meta_key = '_wp_attachment_metadata' ORDER BY meta_id ASC LIMIT 1"
    ))?;
    let value = rows
        .first()
        .map_or(Value::Bool(false), |v| wprs_php::storage::decode_stored(v));
    if matches!(&value, Value::Array(a) if !a.is_empty()) {
        return unsupported("attachment image metadata (dimensions and srcset)");
    }
    Ok(())
}

/// wp_img_tag_add_width_and_height_attr / wp_img_tag_add_srcset_and_sizes_attr
/// for an attachment without metadata: both leave the tag unchanged once
/// their filters allow the default path.
fn attachment_without_metadata<C: FeedContext>(
    ctx: &mut C,
    image: &[u8],
    context: &Value,
    attachment_id: i64,
    filter: &str,
    needs_src: bool,
) -> Result<(), FeedError> {
    if needs_src {
        let src = capture(b"/src=\"([^\"]+)\"/", image)?.unwrap_or_default();
        let src = src.split(|c| *c == b'?').next().unwrap_or_default();
        if src.is_empty() || src == b"0" {
            return Ok(());
        }
    }
    let add = apply_filters(
        ctx,
        filter,
        Value::Bool(true),
        &[text(image), context.clone(), Value::Int(attachment_id)],
    );
    if add != Value::Bool(true) {
        return Ok(());
    }
    require_no_attachment_metadata(ctx, attachment_id)?;
    if needs_src
        && ctx
            .hooks()
            .has("wp_image_src_get_dimensions", None, None)
            .to_bool()
    {
        return unsupported("wp_image_src_get_dimensions callbacks");
    }
    Ok(())
}

/// media.php::wp_filter_content_tags. `context` None uses current_filter().
pub fn wp_filter_content_tags<C: FeedContext>(
    ctx: &mut C,
    content: &[u8],
    context: Option<&[u8]>,
) -> Result<Vec<u8>, FeedError> {
    let context = match context {
        Some(c) => text(c),
        None => ctx
            .hooks()
            .current()
            .map_or(Value::Bool(false), |c| text(c.as_bytes())),
    };
    let add_iframe_loading_attr = wp_lazy_loading_enabled(ctx, "iframe", &context);
    let matches = pcre::preg_match_all(b"/<(img|iframe)\\s[^>]+>/", content)?;
    if matches.is_empty() {
        return Ok(content.to_vec());
    }
    let span = |g: &pcre::Groups, i: usize| {
        g[i].map(|(s, e)| content[s..e].to_vec())
            .unwrap_or_default()
    };
    // Unique tags in order, mapped to their attachment IDs (images) or 0.
    let mut images: Vec<(Vec<u8>, i64)> = Vec::new();
    let mut iframes: Vec<Vec<u8>> = Vec::new();
    for groups in &matches {
        let tag = span(groups, 0);
        if span(groups, 1) == b"img" {
            let mut id = 0;
            if let Some(class_id) = capture(b"/wp-image-([0-9]+)/i", &tag)? {
                id = Value::String(class_id).to_int().abs();
            }
            match images.iter_mut().find(|(t, _)| *t == tag) {
                Some(slot) => slot.1 = id,
                None => images.push((tag, id)),
            }
        } else if !iframes.contains(&tag) {
            iframes.push(tag);
        }
    }
    let mut content = content.to_vec();
    for groups in &matches {
        let tag = span(groups, 0);
        if let Some(at) = images.iter().position(|(t, _)| *t == tag) {
            let (_, attachment_id) = images.remove(at);
            let mut filtered = tag.clone();
            let has =
                |image: &[u8], needle: &[u8]| image.windows(needle.len()).any(|w| w == needle);
            if attachment_id > 0 && !has(&filtered, b" width=") && !has(&filtered, b" height=") {
                attachment_without_metadata(
                    ctx,
                    &filtered,
                    &context,
                    attachment_id,
                    "wp_img_tag_add_width_and_height_attr",
                    true,
                )?;
            }
            if attachment_id > 0 && !has(&filtered, b" srcset=") {
                attachment_without_metadata(
                    ctx,
                    &filtered,
                    &context,
                    attachment_id,
                    "wp_img_tag_add_srcset_and_sizes_attr",
                    false,
                )?;
            }
            filtered = wp_img_tag_add_loading_optimization_attrs(ctx, &filtered, &context)?;
            filtered = wp_img_tag_add_auto_sizes(ctx, &filtered)?;
            let filtered = match apply_filters(
                ctx,
                "wp_content_img_tag",
                Value::String(filtered),
                &[context.clone(), Value::Int(attachment_id)],
            ) {
                Value::String(s) => s,
                _ => return unsupported("non-string wp_content_img_tag result"),
            };
            if filtered != tag {
                content = replace(&content, &tag, &filtered);
            }
        }
        if let Some(at) = iframes.iter().position(|t| *t == tag) {
            iframes.remove(at);
            let mut filtered = tag.clone();
            if add_iframe_loading_attr && !filtered.windows(9).any(|w| w == b" loading=") {
                filtered = wp_iframe_tag_add_loading_attr(ctx, &filtered, &context)?;
            }
            if filtered != tag {
                content = replace(&content, &tag, &filtered);
            }
        }
    }
    Ok(content)
}
