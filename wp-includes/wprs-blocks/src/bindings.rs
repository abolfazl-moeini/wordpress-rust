//! class-wp-block.php::WP_Block::process_block_bindings and the core block
//! bindings sources (wp-includes/block-bindings/*.php).
//!
//! Every path on which a source returns null is ported: the block then
//! renders as if it had no binding, as WP_Block::render does when the
//! computed attributes are empty. A source value that would be spliced into
//! the markup (WP_Block::replace_html) is not ported yet and stays an
//! explicit [`RenderError::Unsupported`].
use crate::registry::{self, BlockType};
use crate::render::{RenderContext, RenderError};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}
fn unsupported<T>(part: impl Into<String>) -> Result<T, RenderError> {
    Err(RenderError::Unsupported(part.into()))
}
/// PHP empty().
fn empty(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty() || s == b"0",
        Some(v) => !v.to_bool(),
    }
}
fn require_unhooked<C: RenderContext>(ctx: &mut C, hook: &str) -> Result<(), RenderError> {
    if ctx.hooks().has(hook, None, None).to_bool() {
        return unsupported(format!("block bindings with a {hook} callback"));
    }
    Ok(())
}

/// block-bindings.php::get_block_bindings_supported_attributes.
fn supported_attributes<C: RenderContext>(
    ctx: &mut C,
    block_name: &[u8],
) -> Result<&'static [&'static str], RenderError> {
    require_unhooked(ctx, "block_bindings_supported_attributes")?;
    let name = String::from_utf8_lossy(block_name);
    require_unhooked(ctx, &format!("block_bindings_supported_attributes_{name}"))?;
    Ok(match block_name {
        b"core/paragraph" | b"core/heading" | b"core/list-item" => &["content"],
        b"core/image" => &["id", "url", "title", "alt", "caption"],
        b"core/button" => &["url", "text", "linkTarget", "rel"],
        b"core/post-date" => &["datetime"],
        b"core/navigation-link" | b"core/navigation-submenu" => &["url"],
        _ => &[],
    })
}

/// The registered sources: core's four (registered on init) plus those of
/// the active theme's functions.php.
enum Source {
    PatternOverrides,
    PostMeta,
    PostData,
    TermData,
    Theme,
}

/// What WP_Block::process_block_bindings computed.
pub(crate) struct Computed {
    /// The `metadata` attribute with a pattern overrides `__default` binding
    /// expanded to every supported attribute.
    pub metadata: Option<Value>,
}

/// WP_Block::process_block_bindings. `attrs` are the parsed block's
/// attributes; `context` is the block's available context.
pub(crate) fn process<C: RenderContext>(
    ctx: &mut C,
    block_type: Option<&'static BlockType>,
    attrs: &PhpArray,
    context: &PhpArray,
) -> Result<Computed, RenderError> {
    let mut computed = Computed { metadata: None };
    let Some(Value::Array(bindings)) = registry::array_get(attrs, &["metadata", "bindings"]) else {
        return Ok(computed);
    };
    if bindings.is_empty() {
        return Ok(computed);
    }
    let Some(block_type) = block_type else {
        // get_block_bindings_supported_attributes( null ) is empty.
        return Ok(computed);
    };
    let supported = supported_attributes(ctx, block_type.name.as_bytes())?;
    if supported.is_empty() {
        return Ok(computed);
    }
    let mut bindings = bindings.clone();
    if matches!(
        registry::array_get(&bindings, &["__default", "source"]),
        Some(Value::String(s)) if s == b"core/pattern-overrides"
    ) {
        let mut updated = PhpArray::new();
        for attribute in supported {
            let binding = bindings.get(&key(attribute)).cloned().unwrap_or_else(|| {
                let mut binding = PhpArray::new();
                binding.insert(
                    key("source"),
                    Value::String(b"core/pattern-overrides".to_vec()),
                );
                Value::Array(binding)
            });
            updated.insert(key(attribute), binding);
        }
        bindings = updated;
        let mut metadata = match registry::array_get(attrs, &["metadata"]) {
            Some(Value::Array(metadata)) => metadata.clone(),
            _ => PhpArray::new(),
        };
        metadata.insert(key("bindings"), Value::Array(bindings.clone()));
        computed.metadata = Some(Value::Array(metadata));
    }
    for (attribute, binding) in bindings.iter() {
        let Key::String(attribute) = attribute else {
            continue;
        };
        let Some(attribute) = supported
            .iter()
            .find(|name| name.as_bytes() == attribute.as_slice())
        else {
            continue;
        };
        let Value::Array(binding) = binding else {
            continue;
        };
        let Some(Value::String(name)) = binding.get(&key("source")) else {
            continue;
        };
        let source = match name.as_slice() {
            b"core/pattern-overrides" => Source::PatternOverrides,
            b"core/post-meta" => Source::PostMeta,
            b"core/post-data" => Source::PostData,
            b"core/term-data" => Source::TermData,
            other => {
                if !ctx.theme_block_bindings_source(other)? {
                    continue;
                }
                Source::Theme
            }
        };
        let args = match binding.get(&key("args")) {
            Some(Value::Array(args)) if !args.is_empty() => args.clone(),
            _ => PhpArray::new(),
        };
        let found = match source {
            Source::PatternOverrides => {
                pattern_overrides(attrs, computed.metadata.as_ref(), context, attribute)
            }
            Source::PostMeta => post_meta(ctx, &args, context)?,
            Source::PostData => post_data(block_type, &args, attrs, context),
            Source::TermData => term_data(block_type, &args, attrs, context),
            Source::Theme => true,
        };
        // WP_Block_Bindings_Source::get_value filters every value.
        require_unhooked(ctx, "block_bindings_source_value")?;
        if found {
            return unsupported(format!(
                "block bindings: {} values for {}",
                String::from_utf8_lossy(name),
                block_type.name
            ));
        }
    }
    Ok(computed)
}

fn context_value<'a>(context: &'a PhpArray, name: &str) -> Option<&'a Value> {
    context.get(&key(name))
}

/// _block_bindings_pattern_overrides_get_value: whether a value exists.
fn pattern_overrides(
    attrs: &PhpArray,
    metadata: Option<&Value>,
    context: &PhpArray,
    attribute: &str,
) -> bool {
    // $block_instance->attributes already holds the computed metadata.
    let name = match metadata {
        Some(Value::Array(metadata)) => metadata.get(&key("name")),
        _ => registry::array_get(attrs, &["metadata", "name"]),
    };
    if empty(name) {
        return false;
    }
    let Some(Value::Array(overrides)) = context_value(context, "pattern/overrides") else {
        return false;
    };
    let Some(Value::Array(block)) = name.and_then(php_key).and_then(|k| overrides.get(&k)) else {
        return false;
    };
    !matches!(block.get(&key(attribute)), None | Some(Value::Null))
}

/// The array key PHP makes of a metadata name (a string or an integer in
/// practice; other scalars count as no override).
fn php_key(value: &Value) -> Option<Key> {
    match value {
        Value::Int(i) => Some(Key::Int(*i)),
        Value::String(s) => Some(Key::from_bytes(s.clone())),
        _ => None,
    }
}

/// _block_bindings_post_meta_get_value up to its first database read.
/// True when it would read the post.
fn post_meta<C: RenderContext>(
    ctx: &mut C,
    args: &PhpArray,
    context: &PhpArray,
) -> Result<bool, RenderError> {
    let meta_key = match args.get(&key("key")) {
        v if empty(v) => return Ok(false),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Int(i)) => i.to_string().into_bytes(),
        _ => return unsupported("block bindings: non-string post meta keys"),
    };
    if empty(context_value(context, "postId")) {
        return Ok(false);
    }
    // The post visibility check only ever returns null, so it can follow
    // the checks that need no database.
    if is_protected_meta(ctx, &meta_key)? {
        return Ok(false);
    }
    // get_registered_meta_keys(): core registers `footnotes` (post types
    // with editor, custom-fields and revisions support) and
    // `wp_pattern_sync_status` (wp_block), both shown in REST. wprs runs no
    // plugins, so no other post meta is registered.
    Ok(matches!(
        meta_key.as_slice(),
        b"footnotes" | b"wp_pattern_sync_status"
    ))
}

/// meta.php::is_protected_meta( $key, 'post' ).
fn is_protected_meta<C: RenderContext>(ctx: &mut C, meta_key: &[u8]) -> Result<bool, RenderError> {
    let (sanitized, _) = wprs_php::pcre::preg_replace(b"/[^\x20-\x7E\\p{L}]/", b"", meta_key, None)
        .map_err(|_| RenderError::Unsupported("is_protected_meta PCRE failure".into()))?;
    let protected = sanitized.first() == Some(&b'_');
    Ok(apply_filters(
        ctx,
        "is_protected_meta",
        Value::Bool(protected),
        &[
            Value::String(meta_key.to_vec()),
            Value::String(b"post".to_vec()),
        ],
    )
    .to_bool())
}

fn is_navigation(block_type: &BlockType) -> bool {
    matches!(
        block_type.name,
        "core/navigation-link" | "core/navigation-submenu"
    )
}

/// _block_bindings_post_data_get_value: whether it would read a post.
fn post_data(
    block_type: &BlockType,
    args: &PhpArray,
    attrs: &PhpArray,
    context: &PhpArray,
) -> bool {
    let field = if empty(args.get(&key("field"))) {
        match args.get(&key("key")) {
            v if empty(v) => return false,
            v => v,
        }
    } else {
        args.get(&key("field"))
    };
    let post_id = if is_navigation(block_type) {
        attrs.get(&key("id"))
    } else {
        context_value(context, "postId")
    };
    if empty(post_id) {
        return false;
    }
    // Other fields fall through to an implicit null.
    matches!(field, Some(Value::String(f)) if matches!(f.as_slice(), b"date" | b"modified" | b"link"))
}

/// _block_bindings_term_data_get_value: whether it would read a term.
fn term_data(
    block_type: &BlockType,
    args: &PhpArray,
    attrs: &PhpArray,
    context: &PhpArray,
) -> bool {
    let Some(field) = args.get(&key("field")).filter(|v| !empty(Some(v))) else {
        return false;
    };
    let (term_id, taxonomy) = if is_navigation(block_type) {
        let taxonomy = match attrs.get(&key("type")) {
            Some(Value::String(t)) if t == b"tag" => Some(Value::String(b"post_tag".to_vec())),
            other => other.cloned(),
        };
        (attrs.get(&key("id")), taxonomy)
    } else {
        (
            context_value(context, "termId"),
            context_value(context, "taxonomy").cloned(),
        )
    };
    if empty(term_id) || empty(taxonomy.as_ref()) {
        return false;
    }
    matches!(field, Value::String(f) if matches!(
        f.as_slice(),
        b"id" | b"name" | b"link" | b"slug" | b"description" | b"parent" | b"count"
    ))
}
