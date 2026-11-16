//! Rust dynamic callbacks used by block-theme templates. Returned markup still
//! passes through WP_Block's normal render filters and asset enqueue/dequeue.
use crate::{ThemeContext, ThemeError};
use wprs_blocks::{Block, registry};
use wprs_feeds::content;
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::wp_query::post_id;

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}
fn attribute<'a>(block: &'a Block, path: &[&str]) -> Option<&'a Value> {
    let Value::Array(attrs) = &block.attrs else {
        return None;
    };
    registry::array_get(attrs, path)
}
fn string(block: &Block, name: &str) -> Option<Vec<u8>> {
    match attribute(block, &[name]) {
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}
fn boolean(block: &Block, name: &str, default: bool) -> bool {
    match attribute(block, &[name]) {
        Some(Value::Bool(b)) => *b,
        _ => default,
    }
}
fn tag(block: &Block, default: i64) -> String {
    let n = match attribute(block, &["level"]) {
        Some(Value::Int(n)) => *n,
        _ => default,
    };
    if n == 0 { "p".into() } else { format!("h{n}") }
}
fn escaped<C: ThemeContext>(ctx: &mut C, input: &[u8]) -> Result<Vec<u8>, ThemeError> {
    Ok(content::esc_attr(ctx, input)?)
}
fn escape_html<C: ThemeContext>(ctx: &mut C, input: &[u8]) -> Result<Vec<u8>, ThemeError> {
    match wprs_formatting::escaping::esc_html(ctx, input)
        .map_err(|error| ThemeError::Unsupported(format!("HTML escaping: {error:?}")))?
    {
        Value::String(s) => Ok(s),
        _ => unsupported("esc_html filter string coercion"),
    }
}
fn wrapper<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    extra: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    // Implemented support branches only. Preserve explicit failures for style
    // generation until the corresponding source support callback is ported.
    for name in [
        "style",
        "backgroundColor",
        "textColor",
        "gradient",
        "borderColor",
        "fitText",
    ] {
        if attribute(block, &[name]).is_some_and(Value::to_bool) {
            return unsupported(format!("dynamic wrapper {name} support"));
        }
    }
    let name = block.name.as_deref().unwrap_or_default();
    let block_type = registry::get_registered(name);
    let mut classes = Vec::<Vec<u8>>::new();
    if !extra.is_empty() {
        classes.push(extra.to_vec());
    }
    if registry::block_has_support(block_type, &["align"], false)
        && let Some(align) = string(block, "align")
    {
        classes.push([b"align".as_slice(), &align].concat());
    }
    if registry::block_has_support(block_type, &["customClassName"], true)
        && let Some(class) = string(block, "className")
    {
        classes.push(class);
    }
    if registry::block_has_support(block_type, &["className"], true) {
        let generated = format!(
            "wp-block-{}",
            String::from_utf8_lossy(name).trim_start_matches("core/")
        );
        match apply_filters(
            ctx,
            "block_default_classname",
            Value::String(generated.into_bytes()),
            &[Value::String(name.to_vec())],
        ) {
            Value::String(s) if !s.is_empty() => classes.push(s),
            Value::String(_) | Value::Null | Value::Bool(false) => (),
            _ => return unsupported("block_default_classname coercion"),
        }
    }
    if registry::block_has_support(block_type, &["typography", "fontSize"], false)
        && let Some(size) = string(block, "fontSize")
    {
        classes.push([b"has-".as_slice(), &size, b"-font-size"].concat());
    }
    if registry::block_has_support(
        block_type,
        &["typography", "__experimentalFontFamily"],
        false,
    ) && let Some(family) = string(block, "fontFamily")
    {
        classes.push([b"has-".as_slice(), &family, b"-font-family"].concat());
    }
    let joined = classes.join(&b' ');
    let mut classes = Vec::<Vec<u8>>::new();
    for class in joined
        .split(|b| b" \t\n\r\x0b\x0c".contains(b))
        .filter(|s| !s.is_empty())
    {
        if !classes.iter().any(|existing| existing == class) {
            classes.push(class.to_vec());
        }
    }
    let classes = classes.join(&b' ');
    let mut out = [b"class=\"".as_slice(), &escaped(ctx, &classes)?, b"\""].concat();
    if registry::block_has_support(block_type, &["anchor"], false)
        && let Some(anchor) = string(block, "anchor")
    {
        out.extend([b" id=\"".as_slice(), &escaped(ctx, &anchor)?, b"\""].concat());
    }
    Ok(out)
}
fn align_class(block: &Block) -> Vec<u8> {
    string(block, "textAlign").map_or_else(Vec::new, |align| {
        [b"has-text-align-".as_slice(), &align].concat()
    })
}
fn wrap(tag: &str, attrs: &[u8], content: &[u8]) -> Vec<u8> {
    [
        b"<".as_slice(),
        tag.as_bytes(),
        b" ",
        attrs,
        b">",
        content,
        b"</",
        tag.as_bytes(),
        b">",
    ]
    .concat()
}

pub fn render<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    _inner: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    let result = match block.name.as_deref() {
        Some(b"core/post-title") => {
            let Some(post) = ctx.feed_state().post.clone() else {
                return Ok(Some(Vec::new()));
            };
            let mut title = content::get_the_title(ctx, &post)?;
            if title.is_empty() || title == b"0" {
                return Ok(Some(Vec::new()));
            }
            if boolean(block, "isLink", false) {
                let link = content::get_permalink(ctx, &post)?;
                let link = content::esc_url(ctx, &link)?;
                let target = escaped(
                    ctx,
                    &string(block, "linkTarget").unwrap_or_else(|| b"_self".to_vec()),
                )?;
                let rel = match string(block, "rel") {
                    Some(rel) if !rel.is_empty() && rel != b"0" => {
                        [b"rel=\"".as_slice(), &escaped(ctx, &rel)?, b"\""].concat()
                    }
                    _ => Vec::new(),
                };
                title = [
                    b"<a href=\"".as_slice(),
                    &link,
                    b"\" target=\"",
                    &target,
                    b"\" ",
                    &rel,
                    b">",
                    &title,
                    b"</a>",
                ]
                .concat();
            }
            wrap(
                &tag(block, 2),
                &wrapper(ctx, block, &align_class(block))?,
                &title,
            )
        }
        Some(b"core/site-title") => {
            let mut title = match wprs_options::get(ctx, "blogname", None)? {
                Value::String(s) => s,
                _ => return unsupported("non-string blogname"),
            };
            title = match apply_filters(
                ctx,
                "bloginfo",
                Value::String(title),
                &[Value::String(b"name".to_vec())],
            ) {
                Value::String(s) => s,
                _ => return unsupported("non-string bloginfo name"),
            };
            if title.iter().all(|b| b" \t\n\r\0\x0b".contains(b)) {
                return Ok(Some(Vec::new()));
            }
            title = escape_html(ctx, &title)?;
            if boolean(block, "isLink", true) {
                let home = content::home_url(ctx, b"")?;
                let home = content::esc_url(ctx, &home)?;
                let current = ctx
                    .theme_state()
                    .main
                    .as_ref()
                    .is_some_and(|main| main.flags.is_home && !main.flags.is_paged);
                let aria = if current {
                    b" aria-current=\"page\"".as_slice()
                } else {
                    b""
                };
                let target = string(block, "linkTarget")
                    .filter(|s| !s.is_empty() && s != b"0")
                    .unwrap_or_else(|| b"_self".to_vec());
                let target = escaped(ctx, &target)?;
                title = [
                    b"<a href=\"".as_slice(),
                    &home,
                    b"\" target=\"",
                    &target,
                    b"\" rel=\"home\"",
                    aria,
                    b">",
                    &title,
                    b"</a>",
                ]
                .concat();
            }
            wrap(
                &tag(block, 1),
                &wrapper(ctx, block, &align_class(block))?,
                &title,
            )
        }
        Some(b"core/site-tagline") => {
            let tagline = match wprs_options::get(ctx, "blogdescription", None)? {
                Value::String(s) => s,
                _ => return unsupported("non-string blogdescription"),
            };
            let tagline = match apply_filters(
                ctx,
                "bloginfo",
                Value::String(tagline),
                &[Value::String(b"description".to_vec())],
            ) {
                Value::String(s) => s,
                _ => return unsupported("non-string bloginfo description"),
            };
            if tagline.is_empty() || tagline == b"0" {
                return Ok(Some(Vec::new()));
            }
            wrap(
                &tag(block, 0),
                &wrapper(ctx, block, &align_class(block))?,
                &tagline,
            )
        }
        Some(b"core/post-content") => {
            let Some(post) = ctx.feed_state().post.clone() else {
                return Ok(Some(Vec::new()));
            };
            let id = post_id(&post);
            if ctx.theme_state().rendering_content.contains(&id) {
                return Ok(Some(Vec::new()));
            }
            ctx.theme_state().rendering_content.push(id);
            let result = (|| {
                let raw = content::get_the_content(ctx, &post)?;
                let raw = content::replace(&raw, b"]]>", b"]]&gt;");
                content::the_content(ctx, &raw)
            })();
            ctx.theme_state().rendering_content.pop();
            let content = result?;
            if content.is_empty() || content == b"0" {
                return Ok(Some(Vec::new()));
            }
            let name = string(block, "tagName")
                .map(|s| String::from_utf8_lossy(&s).to_ascii_lowercase())
                .filter(|s| matches!(s.as_str(), "div" | "main" | "section" | "article"))
                .unwrap_or_else(|| "div".into());
            wrap(&name, &wrapper(ctx, block, b"entry-content")?, &content)
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}

/// The no-custom-style flow branch of wp_render_layout_support_flag. Layouts
/// requiring style engine output remain unsupported. Even an empty block must
/// pass through this callback without gaining wrapper markup.
pub fn layout<C: ThemeContext>(
    _ctx: &mut C,
    value: &Value,
    content: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    let block = wprs_blocks::render::block_from_value(value)
        .map_err(|error| ThemeError::Unsupported(error.to_string()))?;
    let block_type = block.name.as_deref().and_then(registry::get_registered);
    let supports = registry::block_has_support(block_type, &["layout"], false)
        || registry::block_has_support(block_type, &["__experimentalLayout"], false);
    if attribute(&block, &["style", "layout"]).is_some_and(Value::to_bool) {
        return Ok(None);
    }
    if !supports {
        return Ok(Some(content.to_vec()));
    }
    let mut processor = wprs_html::tag_processor::TagProcessor::new(content);
    if !processor.next_tag(None) {
        return Ok(Some(content.to_vec()));
    }
    if attribute(&block, &["style", "spacing", "blockGap"]).is_some() {
        return Ok(None);
    }
    let fallback = block_type.and_then(|t| {
        registry::array_get(&t.supports, &["layout", "default"])
            .or_else(|| registry::array_get(&t.supports, &["__experimentalLayout", "default"]))
    });
    let used = attribute(&block, &["layout"]).or(fallback);
    if let Some(used) = used {
        let Value::Array(props) = used else {
            return Ok(None);
        };
        if props.iter().any(|(key, value)| !matches!(key, wprs_php::Key::String(name) if name == b"type" && matches!(value, Value::String(s) if s == b"default"))) {
            return Ok(None);
        }
    }
    processor.add_class(b"is-layout-flow");
    let name = block.name.as_deref().unwrap_or_default();
    let name = String::from_utf8_lossy(name).replace('/', "-");
    processor.add_class(
        format!(
            "wp-block-{}-is-layout-flow",
            name.trim_start_matches("core-")
        )
        .as_bytes(),
    );
    Ok(Some(processor.get_updated_html()))
}
