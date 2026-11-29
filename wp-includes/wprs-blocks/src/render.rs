//! blocks.php::render_block/do_blocks and class-wp-block.php::WP_Block::render
//! for static blocks, with the core default render-hook callbacks.
//!
//! Dynamic render callbacks, block bindings values (see `bindings`), the
//! Interactivity API directive processor, and block-support branches that generate styles (layout,
//! typography, position, dimensions, duotone, background, states, presets,
//! viewport visibility, style variations) are not ported. Reaching one is an
//! explicit [`RenderError::Unsupported`], never silently skipped output.
use crate::Block;
use crate::registry::{self, BlockType, block_has_support, should_skip_serialization};
use std::fmt;
use wprs_hooks::{Callback, HookContext, Registry, StateMap, apply_filters};
use wprs_html::tag_processor::TagProcessor;
use wprs_php::{Key, PhpArray, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    Unsupported(String),
}
impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(part) => write!(f, "Block rendering is not implemented: {part}"),
        }
    }
}
impl std::error::Error for RenderError {}
fn unsupported<T>(part: impl Into<String>) -> Result<T, RenderError> {
    Err(RenderError::Unsupported(part.into()))
}

/// Request-owned rendering state.
#[derive(Debug, Default)]
pub struct RenderState {
    /// First failure raised inside a hook callback.
    pub error: Option<RenderError>,
    /// wp_enqueue_style() requests from rendered blocks, in order.
    pub enqueued_styles: Vec<String>,
    /// WP_Block::$available_context provided by ancestor blocks
    /// (providesContext), excluding the postId/postType of the global post.
    pub context: PhpArray,
    /// Style handles removed from a block type's style_handles during the
    /// request (render_block_core_query), as (block name, handle).
    pub removed_styles: Vec<(&'static str, String)>,
    /// Names of the blocks that reached the render_block filters, in first
    /// render order (wp_enqueue_block_style() callbacks key on them).
    pub rendered_blocks: Vec<String>,
    /// WP_Block::render's static $root_interactive_block is set: only the
    /// outermost interactive block processes directives.
    pub interactive_root: bool,
    /// Request state owned by one feature module (see [`StateMap`]): add
    /// new block-rendering state there, not as a field here.
    pub features: StateMap,
}

pub trait RenderContext: HookContext {
    fn render_state(&mut self) -> &mut RenderState;
    /// functions.php::wp_unique_id( $prefix ) with the request's counter.
    fn wp_unique_id(&mut self, _prefix: &[u8]) -> Result<Vec<u8>, RenderError> {
        unsupported("wp_unique_id without a request counter")
    }
    fn process_interactivity(
        &mut self,
        _block: &Block,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    /// The `render_block_core/image` filter at priority 15
    /// (block_core_image_render_lightbox), when an image's render callback
    /// registered it. None leaves the content unchanged.
    fn image_lightbox(
        &mut self,
        _block: &Block,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    /// Whether the active theme's functions.php registers this block
    /// bindings source (core's four are registered by core).
    fn theme_block_bindings_source(&mut self, _name: &[u8]) -> Result<bool, RenderError> {
        unsupported("block bindings sources of the active theme")
    }
    /// The get_value_callback of a source the active theme registers
    /// (`theme_block_bindings_source` returned true for `name`), called with
    /// the binding's args and the bound attribute. None is a null value.
    fn theme_block_bindings_value(
        &mut self,
        name: &[u8],
        _args: &PhpArray,
        _attribute: &str,
    ) -> Result<Option<Value>, RenderError> {
        unsupported(format!(
            "block bindings: {} values",
            String::from_utf8_lossy(name)
        ))
    }
    /// _block_bindings_post_data_get_value after its field and post ID
    /// checks: the date, modified date or permalink of `post_id`, or None
    /// when the post is not readable or password protected.
    fn post_data_value(
        &mut self,
        _post_id: &Value,
        _field: &[u8],
    ) -> Result<Option<Value>, RenderError> {
        unsupported("block bindings: core/post-data values")
    }
    /// _block_bindings_post_meta_get_value after its key, post ID,
    /// protected and registered-key checks: get_post_meta( $post_id, $key,
    /// true ), or None when the post is not readable or password protected.
    fn post_meta_value(
        &mut self,
        _post_id: &Value,
        _meta_key: &[u8],
    ) -> Result<Option<Value>, RenderError> {
        unsupported("block bindings: core/post-meta values")
    }
    /// _block_bindings_term_data_get_value after its field and identifier
    /// checks: the escaped field of get_term( $term_id, $taxonomy ), or None
    /// when the term is missing or not readable.
    fn term_data_value(
        &mut self,
        _term_id: &Value,
        _taxonomy: &Value,
        _field: &[u8],
    ) -> Result<Option<Value>, RenderError> {
        unsupported("block bindings: core/term-data values")
    }
    /// wp_kses_post( $data ).
    fn kses_post(&mut self, _data: &[u8]) -> Result<Vec<u8>, RenderError> {
        unsupported("wp_kses_post")
    }
    /// WP_HTML_Tag_Processor::set_attribute, with esc_url for URI attributes.
    fn set_html_attribute(
        &mut self,
        _processor: &mut wprs_html::tag_processor::TagProcessor,
        _name: &[u8],
        _value: wprs_html::tag_processor::AttributeValue,
    ) -> Result<bool, RenderError> {
        unsupported("WP_HTML_Tag_Processor::set_attribute with esc_url")
    }
    /// `global $post` (ID, post_type) for the top-level block context.
    fn current_post(&self) -> Option<(i64, Vec<u8>)> {
        None
    }
    /// Whether WP_Duotone::get_all_global_style_block_names() holds the
    /// block. None means the theme integration has not ported this query.
    fn global_duotone_enabled(&mut self, _block_name: &[u8]) -> Result<Option<bool>, RenderError> {
        Ok(None)
    }
    /// WP_Duotone::render_duotone_support for a block with a duotone
    /// attribute or a global-styles duotone preset. None keeps the branch
    /// explicit.
    fn render_duotone_support(
        &mut self,
        _block: &Value,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    /// Theme-aware layout support. None keeps unported branches explicit.
    fn render_layout_support(
        &mut self,
        _block: &Value,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    fn render_states_support(
        &mut self,
        _block: &Value,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    /// wp_render_block_visibility_support for a non-empty
    /// `metadata.blockVisibility.viewport` array. None keeps it explicit.
    fn render_block_visibility(
        &mut self,
        _viewport: &Value,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    /// navigation.php::block_core_navigation_add_support_classes_to_container
    /// for a non-empty core/navigation block. None keeps it explicit.
    fn navigation_container_classes(
        &mut self,
        _block: &Value,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    /// wp_render_block_style_variation_support_styles for a parsed block whose
    /// className names a style variation.
    fn block_style_variation(&mut self, _block: Value) -> Result<Value, RenderError> {
        unsupported("block style variation styles")
    }
    /// wp_render_typography_support for a block with a custom
    /// `style.typography.fontSize`. None keeps the branch explicit.
    fn render_typography_support(
        &mut self,
        _block: &Value,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    /// wp_theme_has_theme_json() for the active theme. The bundled block
    /// themes have one; a classic theme without theme.json does not.
    fn theme_has_theme_json(&mut self) -> bool {
        true
    }
    /// wp_render_background_support once the block has a serialized
    /// background image or gradient. None keeps the branch explicit.
    fn render_background_support(
        &mut self,
        _block: &Value,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    /// wp_render_position_support for a block with a non-empty
    /// `style.position`. None keeps the branch explicit.
    fn render_position_support(
        &mut self,
        _block: &Value,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
    /// wp_render_elements_support_styles for a registered block with
    /// non-empty `style.elements`.
    fn elements_support_styles(&mut self, _block: Value) -> Result<Value, RenderError> {
        unsupported("element styles")
    }
    /// wp_render_custom_css_support_styles for a registered block with a
    /// non-blank string `style.css` and customCSS support.
    fn custom_css_support_styles(&mut self, _block: Value) -> Result<Value, RenderError> {
        unsupported("custom CSS block support")
    }
    /// _wp_add_block_level_preset_styles for a block with
    /// `__experimentalSettings` support and non-empty `settings`: the scoped
    /// preset variables and classes, queued with
    /// wp_enqueue_block_support_styles. `class_name` has no leading dot.
    fn block_level_preset_styles(
        &mut self,
        _block: &Value,
        _class_name: &[u8],
    ) -> Result<(), RenderError> {
        unsupported("block-level preset styles")
    }
    /// A registered Rust dynamic callback. None means the callback is unported.
    fn render_dynamic_block(
        &mut self,
        _block: &Block,
        _content: &[u8],
    ) -> Result<Option<Vec<u8>>, RenderError> {
        Ok(None)
    }
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}
fn list(values: impl IntoIterator<Item = Value>) -> Value {
    let mut array = PhpArray::new();
    for (i, value) in values.into_iter().enumerate() {
        array.insert(Key::Int(i as i64), value);
    }
    Value::Array(array)
}

/// The PHP parsed-block array.
pub fn block_value(block: &Block) -> Value {
    stacker::maybe_grow(64 * 1024, 2 * 1024 * 1024, || {
        let mut fields = PhpArray::new();
        fields.insert(
            key("blockName"),
            block.name.clone().map_or(Value::Null, Value::String),
        );
        fields.insert(key("attrs"), block.attrs.clone());
        fields.insert(
            key("innerBlocks"),
            list(block.inner_blocks.iter().map(block_value)),
        );
        fields.insert(key("innerHTML"), Value::String(block.inner_html.clone()));
        fields.insert(
            key("innerContent"),
            list(
                block
                    .inner_content
                    .iter()
                    .map(|s| s.clone().map_or(Value::Null, Value::String)),
            ),
        );
        Value::Array(fields)
    })
}

/// Back from a (possibly filtered) parsed-block array.
pub fn block_from_value(value: &Value) -> Result<Block, RenderError> {
    let Value::Array(fields) = value else {
        return unsupported("non-array parsed block from render_block_data");
    };
    let name = match fields.get(&key("blockName")) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Null) | None => None,
        _ => return unsupported("non-string blockName"),
    };
    let attrs = fields
        .get(&key("attrs"))
        .cloned()
        .unwrap_or(Value::Array(PhpArray::new()));
    let mut block = Block::freeform(b"");
    block.name = name;
    block.attrs = attrs;
    block.inner_html = match fields.get(&key("innerHTML")) {
        Some(Value::String(s)) => s.clone(),
        _ => Vec::new(),
    };
    block.inner_content = match fields.get(&key("innerContent")) {
        Some(Value::Array(list)) => list
            .iter()
            .map(|(_, v)| match v {
                Value::String(s) => Ok(Some(s.clone())),
                Value::Null => Ok(None),
                _ => unsupported("non-string innerContent chunk"),
            })
            .collect::<Result<_, _>>()?,
        _ => Vec::new(),
    };
    block.inner_blocks = match fields.get(&key("innerBlocks")) {
        Some(Value::Array(list)) => list
            .iter()
            .map(|(_, v)| block_from_value(v))
            .collect::<Result<_, _>>()?,
        _ => Vec::new(),
    };
    Ok(block)
}

fn attr<'a>(block: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let Value::Array(fields) = block else {
        return None;
    };
    let Some(Value::Array(attrs)) = fields.get(&key("attrs")) else {
        return None;
    };
    registry::array_get(attrs, path)
}
fn block_name(block: &Value) -> Option<Vec<u8>> {
    match block {
        Value::Array(fields) => match fields.get(&key("blockName")) {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    }
}
fn block_type_of(block: &Value) -> Option<&'static BlockType> {
    block_name(block).and_then(|n| registry::get_registered(&n))
}
/// PHP empty().
fn empty(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty() || s == b"0",
        Some(v) => !v.to_bool(),
    }
}
fn bytes(value: &Value) -> Vec<u8> {
    match value {
        Value::String(s) => s.clone(),
        _ => Vec::new(),
    }
}

/// blocks.php::render_block.
pub fn render_block<C: RenderContext>(ctx: &mut C, parsed: &Block) -> Result<Vec<u8>, RenderError> {
    let value = block_value(parsed);
    let pre = apply_filters(
        ctx,
        "pre_render_block",
        Value::Null,
        &[value.clone(), Value::Null],
    );
    take_error(ctx)?;
    if !matches!(pre, Value::Null) {
        return Ok(bytes(&pre));
    }
    let filtered = apply_filters(
        ctx,
        "render_block_data",
        value.clone(),
        &[value, Value::Null],
    );
    take_error(ctx)?;
    let parsed = block_from_value(&filtered)?;
    let mut context = PhpArray::new();
    if let Some((id, post_type)) = ctx.current_post() {
        context.insert(key("postId"), Value::Int(id));
        context.insert(key("postType"), Value::String(post_type));
    }
    let context = apply_filters(
        ctx,
        "render_block_context",
        Value::Array(context),
        &[block_value(&parsed), Value::Null],
    );
    take_error(ctx)?;
    let Value::Array(context) = context else {
        return unsupported("block context providers");
    };
    let provided = provided_context(&context, &[b"postId", b"postType"])?;
    with_provided_context(ctx, provided, |ctx| {
        render_with_value(ctx, &parsed, filtered)
    })
}

/// Context keys a render_block_context callback added beyond `ignored`. Only
/// block_core_tabs_provide_context's keys are ported.
fn provided_context(
    context: &PhpArray,
    ignored: &[&[u8]],
) -> Result<Vec<(Key, Value)>, RenderError> {
    let mut provided = Vec::new();
    for (name, value) in context.iter() {
        match name {
            Key::String(n) if ignored.contains(&n.as_slice()) => {}
            Key::String(n)
                if n == b"core/tabs-list" || n == b"core/tabs-id" || n == b"galleryId" =>
            {
                provided.push((name.clone(), value.clone()));
            }
            _ => return unsupported("block context providers"),
        }
    }
    Ok(provided)
}

/// Renders with the filtered context visible to the block itself.
fn with_provided_context<C: RenderContext>(
    ctx: &mut C,
    provided: Vec<(Key, Value)>,
    render: impl FnOnce(&mut C) -> Result<Vec<u8>, RenderError>,
) -> Result<Vec<u8>, RenderError> {
    if provided.is_empty() {
        return render(ctx);
    }
    let saved = ctx.render_state().context.clone();
    for (name, value) in provided {
        ctx.render_state().context.insert(name, value);
    }
    let result = render(ctx);
    ctx.render_state().context = saved;
    result
}

fn take_error<C: RenderContext>(ctx: &mut C) -> Result<(), RenderError> {
    match ctx.render_state().error.take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

type ProvidedContext = Vec<(Key, Value)>;
type InnerContexts = Vec<(usize, ProvidedContext)>;

/// Per-parent stack of inner-block `render_block_context` additions captured
/// during `render_children`, so a dynamic block callback that re-renders
/// `$block->inner_blocks` (such as `core/widget-group`) preserves each inner
/// block's filtered context without re-running `render_block_context`.
#[derive(Debug, Default)]
struct InnerContextStack(Vec<InnerContexts>);

/// WP_Block::render with the default `dynamic => true` option.
pub fn render<C: RenderContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, RenderError> {
    render_with_value(ctx, block, block_value(block))
}

/// Re-renders an inner block from a dynamic block's `render_callback` (e.g.
/// `foreach ( $block->inner_blocks as $inner_block ) { $inner_block->render(); }`),
/// preserving any context added for that child by `render_block_context` on the
/// parent's first pass.
pub fn render_inner_block<C: RenderContext>(
    ctx: &mut C,
    index: usize,
    block: &Block,
) -> Result<Vec<u8>, RenderError> {
    let provided = ctx
        .render_state()
        .features
        .get_mut::<InnerContextStack>()
        .0
        .last()
        .and_then(|frame| {
            frame
                .iter()
                .find(|(i, _)| *i == index)
                .map(|(_, ctxs)| ctxs.clone())
        })
        .unwrap_or_default();
    with_provided_context(ctx, provided, |ctx| render(ctx, block))
}

/// WP_Block::render( array( 'dynamic' => false ) ): inner blocks render
/// (even for skip_inner_blocks types) and the render callback is not called;
/// style enqueueing and the render_block filters still run.
pub fn render_static<C: RenderContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, RenderError> {
    let value = block_value(block);
    stacker::maybe_grow(64 * 1024, 2 * 1024 * 1024, || {
        render_inner(ctx, block, value, false)
    })
}

fn render_with_value<C: RenderContext>(
    ctx: &mut C,
    block: &Block,
    value: Value,
) -> Result<Vec<u8>, RenderError> {
    stacker::maybe_grow(64 * 1024, 2 * 1024 * 1024, || {
        render_inner(ctx, block, value, true)
    })
}

type ChildrenResult = (Vec<u8>, Vec<(usize, Block)>, InnerContexts);

/// The inner-block loop of WP_Block::render.
/// Renders the inner content; `offsets` receives the byte offset in it at
/// which each inner block's output begins ($inner_block_offsets). Also returns
/// inner blocks modified by `render_block_data` and context additions from
/// `render_block_context` so `$this->inner_blocks` mutations persist into
/// `render_callback`.
fn render_children<C: RenderContext>(
    ctx: &mut C,
    block: &Block,
    value: &Value,
    offsets: &mut Vec<usize>,
) -> Result<ChildrenResult, RenderError> {
    let mut content = Vec::new();
    let mut updated_blocks = Vec::new();
    let mut inner_contexts = Vec::new();
    let mut index = 0;
    for chunk in &block.inner_content {
        match chunk {
            Some(text) => content.extend_from_slice(text),
            None => {
                offsets.push(content.len());
                let Some(inner) = block.inner_blocks.get(index) else {
                    return unsupported("innerContent without a matching inner block");
                };
                let inner_value = block_value(inner);
                let parent = Value::Object {
                    class: "WP_Block".into(),
                    properties: {
                        let mut p = PhpArray::new();
                        p.insert(
                            key("name"),
                            block.name.clone().map_or(Value::Null, Value::String),
                        );
                        p.insert(key("parsed_block"), value.clone());
                        p
                    },
                };
                let pre = apply_filters(
                    ctx,
                    "pre_render_block",
                    Value::Null,
                    &[inner_value.clone(), parent.clone()],
                );
                take_error(ctx)?;
                if !matches!(pre, Value::Null) {
                    content.extend_from_slice(&bytes(&pre));
                } else {
                    let filtered = apply_filters(
                        ctx,
                        "render_block_data",
                        inner_value.clone(),
                        &[inner_value.clone(), parent.clone()],
                    );
                    take_error(ctx)?;
                    let inner = block_from_value(&filtered)?;
                    if filtered != inner_value {
                        updated_blocks.push((index, inner.clone()));
                    }
                    let context = apply_filters(
                        ctx,
                        "render_block_context",
                        Value::Array(PhpArray::new()),
                        &[block_value(&inner), parent],
                    );
                    take_error(ctx)?;
                    let Value::Array(context) = context else {
                        return unsupported("block context providers");
                    };
                    let provided = provided_context(&context, &[])?;
                    if !provided.is_empty() {
                        inner_contexts.push((index, provided.clone()));
                    }
                    content.extend(with_provided_context(ctx, provided, |ctx| {
                        render_with_value(ctx, &inner, filtered)
                    })?);
                }
                index += 1;
            }
        }
    }
    Ok((content, updated_blocks, inner_contexts))
}

fn render_inner<C: RenderContext>(
    ctx: &mut C,
    block: &Block,
    value: Value,
    dynamic: bool,
) -> Result<Vec<u8>, RenderError> {
    let block_type = block.name.as_deref().and_then(registry::get_registered);
    let mut interactive = false;
    if let Some(t) = block_type {
        let interactivity = registry::array_get(&t.supports, &["interactivity"]);
        interactive = matches!(interactivity, Some(Value::Bool(true)))
            || registry::array_get(&t.supports, &["interactivity", "interactive"])
                .is_some_and(|v| !empty(Some(v)));
    }
    let mut computed = None;
    if let Some(Value::Array(attrs)) = match &value {
        Value::Array(fields) => fields.get(&key("attrs")),
        _ => None,
    } && attr(&value, &["metadata", "bindings"]).is_some()
    {
        // WP_Block::$available_context: ancestors' provided context over
        // the global post's postId/postType.
        let mut context = ctx.render_state().context.clone();
        if let Some((id, post_type)) = ctx.current_post() {
            if context.get(&key("postId")).is_none() {
                context.insert(key("postId"), Value::Int(id));
            }
            if context.get(&key("postType")).is_none() {
                context.insert(key("postType"), Value::String(post_type));
            }
        }
        computed = Some(crate::bindings::process(ctx, block_type, attrs, &context)?);
        let computed = computed.as_ref().expect("just set");
        // The expanded metadata only reaches $this->attributes, which a
        // static block's markup never reads; of the dynamic blocks, the
        // core/paragraph, core/heading and core/button callbacks read no
        // bindings and render_block_core_image reads the expanded `id`
        // binding.
        if computed.metadata.is_some()
            && dynamic
            && block_type.is_some_and(|t| {
                t.dynamic
                    && !matches!(
                        t.name,
                        "core/paragraph" | "core/heading" | "core/button" | "core/image"
                    )
            })
        {
            return unsupported(
                "block bindings: expanded pattern overrides metadata for dynamic blocks",
            );
        }
    }
    let directives_enabled = apply_filters(
        ctx,
        "interactivity_process_directives",
        Value::Bool(true),
        &[],
    )
    .to_bool();
    let root = directives_enabled && interactive && !ctx.render_state().interactive_root;
    if root {
        ctx.render_state().interactive_root = true;
    }
    let result = render_rest(ctx, block, value, dynamic, block_type, root, computed);
    if root {
        ctx.render_state().interactive_root = false;
    }
    result
}

fn render_rest<C: RenderContext>(
    ctx: &mut C,
    block: &Block,
    value: Value,
    dynamic: bool,
    block_type: Option<&'static registry::BlockType>,
    interactive: bool,
    computed: Option<crate::bindings::Computed>,
) -> Result<Vec<u8>, RenderError> {
    // WP_Block::__construct: children see the available context plus the
    // attributes (with block.json defaults) this block type provides.
    let saved_context = match block_type {
        Some(t) if !t.provides_context.is_empty() => {
            let mut child = ctx.render_state().context.clone();
            for (name, attribute) in &t.provides_context {
                let given = match &block.attrs {
                    Value::Array(attrs) => attrs.get(&key(attribute)).cloned(),
                    _ => None,
                };
                if let Some(value) =
                    given.or_else(|| t.attribute_defaults.get(&key(attribute)).cloned())
                {
                    child.insert(key(name), value);
                }
            }
            Some(std::mem::replace(&mut ctx.render_state().context, child))
        }
        _ => None,
    };
    // WP_Block::render captures the style queue before inner blocks render.
    let before = ctx.render_state().enqueued_styles.len();
    // Dynamic blocks registered with skip_inner_blocks render their own inner
    // blocks from the render callback.
    let skip_inner = dynamic
        && block_type.is_some_and(|t| {
            t.dynamic
                && matches!(
                    t.name,
                    "core/post-template"
                        | "core/comment-template"
                        | "core/comments"
                        | "core/post-comments"
                )
        });
    let mut offsets = Vec::new();
    let (children, updated_blocks, inner_contexts) = if skip_inner {
        (Ok(Vec::new()), Vec::new(), Vec::new())
    } else {
        match render_children(ctx, block, &value, &mut offsets) {
            Ok((html, updated, contexts)) => (Ok(html), updated, contexts),
            Err(error) => (Err(error), Vec::new(), Vec::new()),
        }
    };
    if let Some(saved) = saved_context {
        ctx.render_state().context = saved;
    }
    let mut content = children?;
    // WP_Block::render: $this->attributes = array_merge( $this->attributes,
    // $computed_attributes ) (the expanded `metadata` first, then the
    // values), which only the render callback reads.
    let mut callback_block = None;
    if let Some(computed) = computed.as_ref().filter(|c| !c.is_empty()) {
        let mut merged = match &block.attrs {
            Value::Array(attrs) => attrs.clone(),
            _ => PhpArray::new(),
        };
        if let Some(metadata) = &computed.metadata {
            merged.insert(key("metadata"), metadata.clone());
        }
        for (attribute, value) in &computed.values {
            merged.insert(key(attribute), value.clone());
        }
        let mut bound = block.clone();
        bound.attrs = Value::Array(merged);
        callback_block = Some(bound);
    }
    if !updated_blocks.is_empty() {
        let bound = callback_block.get_or_insert_with(|| block.clone());
        for (index, updated) in updated_blocks {
            if let Some(slot) = bound.inner_blocks.get_mut(index) {
                *slot = updated;
            }
        }
    }
    if let Some(t) = block_type
        && let Some(computed) = computed.as_ref().filter(|c| !c.is_empty())
        && !content.is_empty()
    {
        // The computed `metadata` attribute has no HTML source, so it leaves
        // the content (and the offsets) as they are.
        for (attribute, source_value) in &computed.values {
            let updated =
                crate::bindings::replace_html(ctx, t, &content, attribute, source_value, &offsets)?;
            if updated != content {
                offsets.clear();
            }
            content = updated;
        }
    }
    if dynamic
        && let Some(t) = block_type
        && t.dynamic
    {
        let callback_block = callback_block.as_ref().unwrap_or(block);
        ctx.render_state()
            .features
            .get_mut::<InnerContextStack>()
            .0
            .push(inner_contexts);
        let rendered = ctx.render_dynamic_block(callback_block, &content);
        ctx.render_state()
            .features
            .get_mut::<InnerContextStack>()
            .0
            .pop();
        content = rendered?.ok_or_else(|| {
            RenderError::Unsupported(format!("dynamic render callback for {}", t.name))
        })?;
    }
    if let Some(t) = block_type {
        for handle in &t.style_handles {
            let removed = ctx
                .render_state()
                .removed_styles
                .iter()
                .any(|(name, h)| *name == t.name && h == handle);
            if !removed && !ctx.render_state().enqueued_styles.contains(handle) {
                ctx.render_state().enqueued_styles.push(handle.clone());
            }
        }
    }
    let wp_block = Value::Object {
        class: "WP_Block".into(),
        properties: {
            let mut p = PhpArray::new();
            p.insert(
                key("name"),
                block.name.clone().map_or(Value::Null, Value::String),
            );
            p
        },
    };
    if let Some(name) = block.name.as_deref() {
        let name = String::from_utf8_lossy(name).into_owned();
        if !ctx.render_state().rendered_blocks.contains(&name) {
            ctx.render_state().rendered_blocks.push(name);
        }
    }
    let content = apply_filters(
        ctx,
        "render_block",
        Value::String(content),
        &[value.clone(), wp_block.clone()],
    );
    take_error(ctx)?;
    let hook = format!(
        "render_block_{}",
        block
            .name
            .as_deref()
            .map(String::from_utf8_lossy)
            .unwrap_or_default()
    );
    let content = apply_filters(ctx, &hook, content, &[value, wp_block]);
    take_error(ctx)?;
    let mut content = match content {
        Value::String(s) => s,
        Value::Null | Value::Bool(false) => Vec::new(),
        _ => return unsupported("non-string render_block result"),
    };
    if block.name.as_deref() == Some(b"core/image")
        && let Some(lightbox) = ctx.image_lightbox(block, &content)?
    {
        content = lightbox;
    }
    // Assets enqueued for blocks that rendered nothing are dequeued again.
    let state = ctx.render_state();
    if state.enqueued_styles.len() > before && content.iter().all(|c| b" \t\n\r\0\x0b".contains(c))
    {
        let block_name = block
            .name
            .as_deref()
            .map(|n| Value::String(n.to_vec()))
            .unwrap_or(Value::Null);
        let dequeue = !apply_filters(
            ctx,
            "enqueue_empty_block_content_assets",
            Value::Bool(false),
            &[block_name],
        )
        .to_bool();
        if dequeue {
            ctx.render_state().enqueued_styles.truncate(before);
        }
    }
    if interactive {
        let mut tags = TagProcessor::new(content.as_slice());
        let mut directives = false;
        while tags.next_tag(None) {
            if tags
                .get_attribute_names_with_prefix(b"data-wp-")
                .is_some_and(|attributes| !attributes.is_empty())
            {
                directives = true;
                break;
            }
        }
        if directives {
            content = ctx.process_interactivity(block, &content)?.ok_or_else(|| {
                RenderError::Unsupported(format!(
                    "Interactivity API directives ({})",
                    String::from_utf8_lossy(block.name.as_deref().unwrap_or_default())
                ))
            })?;
        }
    }
    Ok(content)
}

/// blocks.php::do_blocks. The caller restores wpautop when it reports that
/// blocks were present (`_restore_wpautop_hook`).
pub fn do_blocks<C: RenderContext>(
    ctx: &mut C,
    content: &[u8],
) -> Result<(Vec<u8>, bool), RenderError> {
    let blocks =
        crate::parse_blocks(ctx, content).map_err(|e| RenderError::Unsupported(e.into()))?;
    let mut output = Vec::new();
    for block in &blocks {
        output.extend(render_block(ctx, block)?);
    }
    Ok((output, has_blocks(content)))
}

/// blocks.php::has_blocks for a content string.
pub fn has_blocks(content: &[u8]) -> bool {
    content.windows(8).any(|w| w == b"<!-- wp:")
}

type Hook<C> = fn(&mut C, &[Value]) -> Result<Value, RenderError>;
fn add<C: RenderContext + 'static>(
    registry: &mut Registry<C>,
    hook: &str,
    id: &str,
    priority: i64,
    args: i64,
    f: Hook<C>,
) {
    registry.add(
        hook,
        id,
        priority,
        Callback {
            accepted_args: args,
            function: std::sync::Arc::new(move |ctx: &mut C, values| match f(ctx, values) {
                Ok(value) => value,
                Err(error) => {
                    ctx.render_state().error.get_or_insert(error);
                    values.first().cloned().unwrap_or(Value::Null)
                }
            }),
        },
    );
}

/// block-supports/layout.php::wp_restore_image_outer_container.
fn restore_image_outer_container<C: RenderContext>(
    ctx: &mut C,
    a: &[Value],
) -> Result<Value, RenderError> {
    let content = content_of(a);
    if ctx.theme_has_theme_json() {
        return Ok(Value::String(content));
    }
    let mut figure = TagProcessor::new(content.clone());
    let query = wprs_html::tag_processor::Query {
        tag_name: Some(b"FIGURE".to_vec()),
        match_offset: 1,
        ..Default::default()
    };
    let aligned = |figure: &mut TagProcessor| {
        [b"alignleft".as_slice(), b"aligncenter", b"alignright"]
            .iter()
            .any(|class| figure.has_class(class) == Some(true))
    };
    if !figure.next_tag(Some(&query))
        || figure.has_class(b"wp-block-image") != Some(true)
        || !aligned(&mut figure)
    {
        return Ok(Value::String(content));
    }
    let class = match attr(block_of(a), &["className"]) {
        Some(Value::String(extra)) => [b"wp-block-image ".as_slice(), extra].concat(),
        _ => b"wp-block-image".to_vec(),
    };
    let mut wrapper = TagProcessor::new(b"<div>".to_vec());
    wrapper.next_token();
    wrapper.set_attribute(
        b"class",
        wprs_html::tag_processor::AttributeValue::Text(class.clone()),
    );
    figure.remove_class(b"wp-block-image");
    // $wrapper_processor->class_list(): the classes just set.
    for class_name in class
        .split(|c| b" \t\x0c\r\n".contains(c))
        .filter(|c| !c.is_empty())
    {
        if class_name.contains(&b'&') {
            return unsupported("image className with character references");
        }
        figure.remove_class(class_name);
    }
    Ok(Value::String(
        [
            wrapper.get_updated_html(),
            figure.get_updated_html(),
            b"</div>".to_vec(),
        ]
        .concat(),
    ))
}

/// class-wp-duotone.php::WP_Duotone::restore_image_outer_container: in a
/// classic theme, moves the first wp-duotone class of the tag after the
/// restored `div.wp-block-image` wrapper up to that wrapper.
fn restore_duotone_image_outer_container<C: RenderContext>(
    ctx: &mut C,
    a: &[Value],
) -> Result<Value, RenderError> {
    let content = content_of(a);
    if ctx.theme_has_theme_json() {
        return Ok(Value::String(content));
    }
    let mut tags = TagProcessor::new(content.clone());
    let wrapper_query = wprs_html::tag_processor::Query {
        tag_name: Some(b"div".to_vec()),
        class_name: Some(b"wp-block-image".to_vec()),
        match_offset: 1,
        ..Default::default()
    };
    if !tags.next_tag(Some(&wrapper_query)) {
        return Ok(Value::String(content));
    }
    tags.set_bookmark(b"wrapper-div");
    tags.next_tag(None);
    for class_name in tags.class_list() {
        if class_name.starts_with(b"wp-duotone") {
            tags.remove_class(&class_name);
            tags.seek(b"wrapper-div");
            tags.add_class(&class_name);
            break;
        }
    }
    Ok(Value::String(tags.get_updated_html()))
}

/// block-supports/layout.php::wp_restore_group_inner_container.
fn restore_group_inner_container<C: RenderContext>(
    ctx: &mut C,
    a: &[Value],
) -> Result<Value, RenderError> {
    let content = content_of(a);
    let block = block_of(a);
    let tag_name = match attr(block, &["tagName"]) {
        Some(Value::String(tag)) => tag.clone(),
        Some(Value::Null) | None => b"div".to_vec(),
        Some(_) => return unsupported("non-string group tagName"),
    };
    let tag = wprs_php::pcre::preg_quote(&tag_name, Some(b'/'));
    let with_inner_container = [
        b"/(^\\s*<".as_slice(),
        &tag,
        b"\\b[^>]*wp-block-group(\\s|\")[^>]*>)(\\s*<div\\b[^>]*wp-block-group__inner-container(\\s|\")[^>]*>)((.|\\S|\\s)*)/U",
    ]
    .concat();
    let layout = attr(block, &["layout", "type"]);
    if ctx.theme_has_theme_json()
        || wprs_php::pcre::preg_match(&with_inner_container, &content)
            .map_err(|e| RenderError::Unsupported(format!("{e:?}")))?
            .is_some()
        || matches!(layout, Some(Value::String(t)) if t == b"flex" || t == b"grid")
    {
        return Ok(Value::String(content));
    }
    let mut layout_classes = Vec::new();
    let mut processor = TagProcessor::new(content.clone());
    let query = wprs_html::tag_processor::Query {
        class_name: Some(b"wp-block-group".to_vec()),
        match_offset: 1,
        ..Default::default()
    };
    if processor.next_tag(Some(&query)) {
        for class_name in processor.class_list() {
            if class_name.windows(10).any(|w| w == b"is-layout-") {
                processor.remove_class(&class_name);
                layout_classes.push(class_name);
            }
        }
    }
    let without_layout_classes = processor.get_updated_html();
    let replace = [
        b"/(^\\s*<".as_slice(),
        &tag,
        b"\\b[^>]*wp-block-group[^>]*>)(.*)(<\\/",
        &tag,
        b">\\s*$)/ms",
    ]
    .concat();
    let (mut updated, _) = wprs_php::pcre::preg_replace_callback(
        &replace,
        &without_layout_classes,
        None,
        |subject, groups, out| {
            let group = |i: usize| groups[i].map_or(&[][..], |(s, e)| &subject[s..e]);
            out.extend_from_slice(group(1));
            out.extend_from_slice(b"<div class=\"wp-block-group__inner-container\">");
            out.extend_from_slice(group(2));
            out.extend_from_slice(b"</div>");
            out.extend_from_slice(group(3));
        },
    )
    .map_err(|e| RenderError::Unsupported(format!("{e:?}")))?;
    if !layout_classes.is_empty() {
        let mut processor = TagProcessor::new(updated);
        let query = wprs_html::tag_processor::Query {
            class_name: Some(b"wp-block-group__inner-container".to_vec()),
            match_offset: 1,
            ..Default::default()
        };
        if processor.next_tag(Some(&query)) {
            for class_name in &layout_classes {
                processor.add_class(class_name);
            }
        }
        updated = processor.get_updated_html();
    }
    Ok(Value::String(updated))
}

fn content_of(args: &[Value]) -> Vec<u8> {
    args.first().map(bytes).unwrap_or_default()
}
/// settings.php::_wp_get_presets_class_name: md5( serialize( $block ) ).
fn presets_class_name(block: &Value) -> Result<Vec<u8>, RenderError> {
    let serialized = wprs_php::storage::php_serialize(block)
        .map_err(|error| RenderError::Unsupported(format!("serialize: {error:?}")))?;
    Ok(format!("wp-settings-{}", wprs_php::functions::md5_hex(&serialized)).into_bytes())
}

fn block_of(args: &[Value]) -> &Value {
    args.get(1).unwrap_or(&Value::Null)
}
/// Add a class to the first tag (the processor's next_tag()/add_class).
fn add_first_class(content: &[u8], class: &[u8]) -> Value {
    let mut tags = TagProcessor::new(content.to_vec());
    if tags.next_tag(None) {
        tags.add_class(class);
    }
    Value::String(tags.get_updated_html())
}
/// strtok over " \t\f\r\n" for the first class token with a prefix.
fn class_with_prefix(block: &Value, prefix: &[u8]) -> Option<Vec<u8>> {
    let Some(Value::String(class)) = attr(block, &["className"]) else {
        return None;
    };
    if !class.windows(prefix.len()).any(|w| w == prefix) {
        return None;
    }
    class
        .split(|c| b" \t\x0c\r\n".contains(c))
        .filter(|t| !t.is_empty())
        .find(|t| t.starts_with(prefix))
        .map(<[u8]>::to_vec)
}

/// default-filters.php / block-supports registrations on the render hooks,
/// in the pinned order (priority, then registration).
pub fn register_defaults<C: RenderContext + 'static>(registry: &mut Registry<C>) {
    add(
        registry,
        "render_block_core/group",
        "wp_restore_group_inner_container",
        10,
        2,
        restore_group_inner_container,
    );
    add(
        registry,
        "render_block_core/image",
        "wp_restore_image_outer_container",
        10,
        2,
        restore_image_outer_container,
    );
    // blocks/details.php: closed Details blocks load their images late.
    add(
        registry,
        "render_block_core/details",
        "block_core_details_set_img_fetchpriority_low",
        10,
        2,
        |_, a| {
            let content = match a.first() {
                Some(Value::String(content)) => content.clone(),
                _ => return Ok(Value::String(Vec::new())),
            };
            if attr(block_of(a), &["showContent"]).is_some_and(Value::to_bool) {
                return Ok(Value::String(content));
            }
            let mut tags = TagProcessor::new(content);
            let query = wprs_html::tag_processor::Query {
                tag_name: Some(b"IMG".to_vec()),
                ..Default::default()
            };
            while tags.next_tag(Some(&query)) {
                tags.set_attribute(
                    b"fetchpriority",
                    wprs_html::tag_processor::AttributeValue::Text(b"low".to_vec()),
                );
            }
            Ok(Value::String(tags.get_updated_html()))
        },
    );
    // block-supports/duotone.php, loaded after layout.php.
    add(
        registry,
        "render_block_core/image",
        "WP_Duotone::restore_image_outer_container",
        10,
        1,
        restore_duotone_image_outer_container,
    );
    add(
        registry,
        "render_block",
        "wp_render_typography_support",
        10,
        2,
        |ctx, a| {
            let block = block_of(a);
            if !empty(attr(block, &["fitText"]))
                || attr(block, &["style", "typography", "fontSize"])
                    .is_some_and(|v| !matches!(v, Value::Null))
            {
                let block = block.clone();
                if let Some(content) = ctx.render_typography_support(&block, &content_of(a))? {
                    return Ok(Value::String(content));
                }
                return unsupported("typography font size support");
            }
            Ok(Value::String(content_of(a)))
        },
    );
    add(
        registry,
        "render_block",
        "wp_strip_inline_note_markers",
        10,
        1,
        |_, a| Ok(Value::String(wp_strip_inline_note_markers(content_of(a)))),
    );
    add(
        registry,
        "render_block",
        "_wp_add_block_level_presets_class",
        10,
        2,
        |_, a| {
            let content = content_of(a);
            let block = block_of(a);
            if empty(Some(&Value::String(content.clone())))
                || !block_has_support(block_type_of(block), &["__experimentalSettings"], false)
                || empty(attr(block, &["settings"]))
            {
                return Ok(Value::String(content));
            }
            Ok(add_first_class(&content, &presets_class_name(block)?))
        },
    );
    add(
        registry,
        "render_block",
        "wp_render_elements_class_name",
        10,
        2,
        |_, a| {
            let content = content_of(a);
            match class_with_prefix(block_of(a), b"wp-elements-") {
                None => Ok(Value::String(content)),
                Some(class) => Ok(add_first_class(&content, &class)),
            }
        },
    );
    add(
        registry,
        "render_block",
        "wp_render_layout_support_flag",
        10,
        2,
        |ctx, a| {
            let block = block_of(a);
            let t = block_type_of(block);
            let supports = block_has_support(t, &["layout"], false)
                || block_has_support(t, &["__experimentalLayout"], false);
            if !supports && empty(attr(block, &["style"])) {
                return Ok(Value::String(content_of(a)));
            }
            if let Some(content) = ctx.render_layout_support(block, &content_of(a))? {
                return Ok(Value::String(content));
            }
            unsupported("layout block support")
        },
    );
    add(
        registry,
        "render_block",
        "wp_render_position_support",
        10,
        2,
        |ctx, a| {
            let block = block_of(a);
            if !block_has_support(block_type_of(block), &["position"], false)
                || empty(attr(block, &["style", "position"]))
            {
                return Ok(Value::String(content_of(a)));
            }
            let block = block.clone();
            if let Some(content) = ctx.render_position_support(&block, &content_of(a))? {
                return Ok(Value::String(content));
            }
            unsupported("position block support")
        },
    );
    add(
        registry,
        "render_block",
        "wp_render_dimensions_support",
        10,
        2,
        |_, a| {
            let t = block_type_of(block_of(a));
            if !block_has_support(t, &["dimensions", "aspectRatio"], false)
                || should_skip_serialization(t, "dimensions", Some("aspectRatio"))
            {
                return Ok(Value::String(content_of(a)));
            }
            dimensions_support(block_of(a), content_of(a))
        },
    );
    add(
        registry,
        "render_block",
        "WP_Duotone::render_duotone_support",
        10,
        3,
        |ctx, a| {
            let block = block_of(a);
            if block_name(block).is_none()
                || !block_has_support(block_type_of(block), &["filter", "duotone"], false)
            {
                return Ok(Value::String(content_of(a)));
            }
            let has_attribute = attr(block, &["style", "color", "duotone"])
                .is_some_and(|v| !matches!(v, Value::Null));
            let name = block_name(block).unwrap_or_default();
            if !has_attribute && ctx.global_duotone_enabled(&name)? == Some(false) {
                return Ok(Value::String(content_of(a)));
            }
            if let Some(output) = ctx.render_duotone_support(block, &content_of(a))? {
                return Ok(Value::String(output));
            }
            unsupported("duotone block support")
        },
    );
    add(
        registry,
        "render_block",
        "wp_render_background_support",
        10,
        2,
        |ctx, a| {
            let block = block_of(a);
            let t = block_type_of(block);
            let image = block_has_support(t, &["background", "backgroundImage"], false);
            let gradient = block_has_support(t, &["background", "gradient"], false);
            if (!image && !gradient)
                || attr(block, &["style", "background"]).is_none_or(|v| matches!(v, Value::Null))
            {
                return Ok(Value::String(content_of(a)));
            }
            let skip_image =
                !image || should_skip_serialization(t, "background", Some("backgroundImage"));
            let skip_gradient =
                !gradient || should_skip_serialization(t, "background", Some("gradient"));
            if skip_image && skip_gradient {
                return Ok(Value::String(content_of(a)));
            }
            let block = block.clone();
            if let Some(content) = ctx.render_background_support(&block, &content_of(a))? {
                return Ok(Value::String(content));
            }
            unsupported("background block support")
        },
    );
    add(
        registry,
        "render_block",
        "wp_render_block_style_variation_class_name",
        10,
        2,
        |_, a| {
            let content = content_of(a);
            let block = block_of(a);
            if empty(Some(&Value::String(content.clone()))) || empty(attr(block, &["className"])) {
                return Ok(Value::String(content));
            }
            let Some(Value::String(class)) = attr(block, &["className"]) else {
                return Ok(Value::String(content));
            };
            let found = wprs_php::pcre::preg_match(b"/\\bis-style-(\\S+?--\\d+)\\b/", class)
                .map_err(|e| RenderError::Unsupported(format!("{e:?}")))?;
            let Some(Some((start, end))) = found.and_then(|groups| groups.first().copied()) else {
                return Ok(Value::String(content));
            };
            let mut tags = wprs_html::tag_processor::TagProcessor::new(content);
            if tags.next_tag(None) {
                tags.add_class(&class[start..end]);
            }
            Ok(Value::String(tags.get_updated_html()))
        },
    );
    add(
        registry,
        "render_block",
        "wp_render_block_visibility_support",
        10,
        2,
        |ctx, a| {
            let content = content_of(a);
            let block = block_of(a);
            let Some(t) = block_type_of(block) else {
                return Ok(Value::String(content));
            };
            let visibility = attr(block, &["metadata", "blockVisibility"]);
            if matches!(visibility, Some(Value::Bool(false))) {
                return Ok(Value::String(Vec::new()));
            }
            if !block_has_support(Some(t), &["visibility"], true) {
                return Ok(Value::String(content));
            }
            if let Some(Value::Array(config)) = visibility
                && !config.is_empty()
            {
                let viewport = registry::array_get(config, &["viewport"]);
                let Some(viewport @ Value::Array(v)) = viewport else {
                    return Ok(Value::String(content));
                };
                if v.is_empty() {
                    return Ok(Value::String(content));
                }
                if let Some(content) = ctx.render_block_visibility(viewport, &content)? {
                    return Ok(Value::String(content));
                }
                return unsupported("viewport block visibility");
            }
            Ok(Value::String(content))
        },
    );
    add(
        registry,
        "render_block",
        "wp_render_custom_css_class_name",
        10,
        2,
        |_, a| {
            let content = content_of(a);
            match class_with_prefix(block_of(a), b"wp-custom-css-") {
                None => Ok(Value::String(content)),
                Some(class) => {
                    let mut tags = TagProcessor::new(content);
                    if tags.next_tag(None) {
                        tags.add_class(b"has-custom-css");
                        tags.add_class(&class);
                    }
                    Ok(Value::String(tags.get_updated_html()))
                }
            }
        },
    );
    add(
        registry,
        "render_block",
        "wp_render_block_states_support",
        10,
        2,
        |ctx, a| {
            let content = content_of(a);
            let block = block_of(a);
            if block_name(block).is_none() || content.is_empty() || content == b"0" {
                return Ok(Value::String(content));
            }
            let style = attr(block, &["style"]);
            if !matches!(style, Some(Value::Array(s)) if !s.is_empty())
                || block_type_of(block).is_none()
            {
                return Ok(Value::String(content));
            }
            if let Some(content) = ctx.render_states_support(block, &content)? {
                return Ok(Value::String(content));
            }
            unsupported("block pseudo-state and responsive styles")
        },
    );
    add(
        registry,
        "render_block",
        "block_core_navigation_add_support_classes_to_container",
        11,
        2,
        |ctx, a| {
            if block_name(block_of(a)).as_deref() != Some(b"core/navigation") || empty(a.first()) {
                return Ok(Value::String(content_of(a)));
            }
            let block = block_of(a);
            let content = content_of(a);
            if let Some(content) = ctx.navigation_container_classes(block, &content)? {
                return Ok(Value::String(content));
            }
            if !content.windows(10).any(|w| w == b"wp-states-")
                && empty(attr(block, &["style", "@mobile", "layout"]))
                && empty(attr(block, &["style", "@tablet", "layout"]))
            {
                return Ok(Value::String(content_of(a)));
            }
            unsupported("navigation container support classes")
        },
    );
    add(
        registry,
        "render_block_core/paragraph",
        "block_core_paragraph_add_class",
        10,
        1,
        |_, a| {
            let content = content_of(a);
            if empty(Some(&Value::String(content.clone()))) {
                return Ok(a.first().cloned().unwrap_or(Value::Null));
            }
            let mut processor = TagProcessor::new(content);
            let query = wprs_html::tag_processor::Query {
                tag_name: Some(b"p".to_vec()),
                ..Default::default()
            };
            if processor.next_tag(Some(&query)) {
                processor.add_class(b"wp-block-paragraph");
            }
            Ok(Value::String(processor.get_updated_html()))
        },
    );

    // render_block_data.
    add(
        registry,
        "render_block_data",
        "block_core_gallery_data_id_backcompatibility",
        10,
        1,
        |_, a| {
            let mut block = a.first().cloned().unwrap_or(Value::Null);
            if block_name(&block).as_deref() == Some(b"core/gallery")
                && let Value::Array(fields) = &mut block
                && let Some(Value::Array(inner)) = fields.get_mut(&key("innerBlocks"))
            {
                let children: Vec<(Key, Value)> =
                    inner.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                for (index, mut child) in children {
                    let child = &mut child;
                    if block_name(child).as_deref() != Some(b"core/image")
                        || attr(child, &["data-id"]).is_some_and(|v| !matches!(v, Value::Null))
                    {
                        continue;
                    }
                    // esc_attr( $inner_block['attrs']['id'] ).
                    let id = match attr(child, &["id"]) {
                        None | Some(Value::Null) => continue,
                        Some(Value::Int(id)) => id.to_string().into_bytes(),
                        Some(Value::String(id))
                            if !id.iter().any(|c| b"<>&\"'".contains(c)) && id.is_ascii() =>
                        {
                            id.clone()
                        }
                        Some(_) => return unsupported("gallery image data-id escaping"),
                    };
                    if let Value::Array(fields) = child {
                        match fields.get_mut(&key("attrs")) {
                            Some(Value::Array(attrs)) => {
                                attrs.insert(key("data-id"), Value::String(id));
                            }
                            _ => return unsupported("gallery image without an attrs array"),
                        }
                    }
                    inner.insert(index, child.clone());
                }
            }
            Ok(block)
        },
    );
    add(
        registry,
        "render_block_data",
        "block_core_latest_posts_migrate_categories",
        10,
        1,
        |_, a| {
            let block = a.first().cloned().unwrap_or(Value::Null);
            if block_name(&block).as_deref() == Some(b"core/latest-posts")
                && !empty(attr(&block, &["categories"]))
                && matches!(attr(&block, &["categories"]), Some(Value::String(_)))
            {
                // array( array( 'id' => absint( $categories ) ) ).
                let mut block = block;
                if let Value::Array(fields) = &mut block
                    && let Some(Value::Array(attrs)) = fields.get(&key("attrs")).cloned()
                {
                    let id = attrs
                        .get(&key("categories"))
                        .map_or(0, Value::to_int)
                        .unsigned_abs() as i64;
                    let mut item = PhpArray::new();
                    item.insert(key("id"), Value::Int(id));
                    let mut list = PhpArray::new();
                    list.insert(Key::Int(0), Value::Array(item));
                    let mut attrs = attrs;
                    attrs.insert(key("categories"), Value::Array(list));
                    fields.insert(key("attrs"), Value::Array(attrs));
                }
                return Ok(block);
            }
            Ok(block)
        },
    );
    add(
        registry,
        "render_block_data",
        "block_core_navigation_typographic_presets_backcompatibility",
        10,
        1,
        |_, a| {
            let mut block = a.first().cloned().unwrap_or(Value::Null);
            if block_name(&block).as_deref() == Some(b"core/navigation") {
                for (property, prefix) in [
                    ("fontStyle", b"var:preset|font-style|".as_slice()),
                    ("fontWeight", b"var:preset|font-weight|"),
                    ("textDecoration", b"var:preset|text-decoration|"),
                    ("textTransform", b"var:preset|text-transform|"),
                ] {
                    let value = attr(&block, &["style", "typography", property]);
                    if empty(value) {
                        continue;
                    }
                    let updated = match value {
                        Some(Value::String(v)) => {
                            let stripped = v.strip_prefix(prefix).unwrap_or(v.as_slice());
                            let final_val =
                                if property == "textDecoration" && stripped == b"strikethrough" {
                                    b"line-through".as_slice()
                                } else {
                                    stripped
                                };
                            (final_val != v.as_slice()).then(|| final_val.to_vec())
                        }
                        _ => return unsupported("navigation typographic preset migration"),
                    };
                    if let Some(new_val) = updated
                        && let Value::Array(fields) = &mut block
                        && let Some(Value::Array(attrs)) = fields.get_mut(&key("attrs"))
                        && let Some(Value::Array(style)) = attrs.get_mut(&key("style"))
                        && let Some(Value::Array(typography)) = style.get_mut(&key("typography"))
                    {
                        typography.insert(key(property), Value::String(new_val));
                    }
                }
            }
            Ok(block)
        },
    );
    add(
        registry,
        "render_block_data",
        "block_core_query_disable_enhanced_pagination",
        10,
        1,
        |_, a| {
            let block = a.first().cloned().unwrap_or(Value::Null);
            // The enhanced-query stack is only ever non-empty below a core/query
            // block with enhanced pagination, which is not ported.
            let enhanced = matches!(
                attr(&block, &["enhancedPagination"]),
                Some(Value::Bool(true))
            ) && attr(&block, &["queryId"])
                .is_some_and(|v| !matches!(v, Value::Null));
            if block_name(&block).as_deref() == Some(b"core/query") && enhanced {
                return unsupported("query enhanced pagination");
            }
            Ok(block)
        },
    );
    add(
        registry,
        "render_block_data",
        "wp_render_elements_support_styles",
        10,
        1,
        |ctx, a| {
            let block = a.first().cloned().unwrap_or(Value::Null);
            if block_type_of(&block).is_none() || empty(attr(&block, &["style", "elements"])) {
                return Ok(block);
            }
            ctx.elements_support_styles(block)
        },
    );
    add(
        registry,
        "render_block_data",
        "wp_add_parent_layout_to_parsed_block",
        10,
        3,
        |_, a| {
            let mut block = a.first().cloned().unwrap_or(Value::Null);
            if let Some(Value::Object { properties, .. }) = a.get(2)
                && let Some(parent) = properties.get(&key("parsed_block"))
                && let Some(layout) =
                    attr(parent, &["layout"]).filter(|v| !matches!(v, Value::Null))
                && let Value::Array(fields) = &mut block
            {
                fields.insert(key("parentLayout"), layout.clone());
            }
            Ok(block)
        },
    );
    add(
        registry,
        "render_block_data",
        "wp_render_block_style_variation_support_styles",
        10,
        1,
        |ctx, a| {
            let block = a.first().cloned().unwrap_or(Value::Null);
            if let Some(Value::String(class)) = attr(&block, &["className"])
                && class.windows(9).any(|w| w == b"is-style-")
            {
                return ctx.block_style_variation(block);
            }
            Ok(block)
        },
    );
    add(
        registry,
        "render_block_data",
        "wp_render_custom_css_support_styles",
        10,
        1,
        |ctx, a| {
            let block = a.first().cloned().unwrap_or(Value::Null);
            if let Some(Value::String(css)) = attr(&block, &["style", "css"])
                && css.iter().any(|c| !b" \t\n\r\0\x0b".contains(c))
                && block_has_support(block_type_of(&block), &["customCSS"], true)
            {
                return ctx.custom_css_support_styles(block);
            }
            Ok(block)
        },
    );

    // pre_render_block and render_block_context.
    add(
        registry,
        "pre_render_block",
        "_wp_add_block_level_preset_styles",
        10,
        2,
        |ctx, a| {
            let block = block_of(a);
            if !block_has_support(block_type_of(block), &["__experimentalSettings"], false)
                || empty(attr(block, &["settings"]))
            {
                return Ok(Value::Null);
            }
            let class_name = presets_class_name(block)?;
            ctx.block_level_preset_styles(block, &class_name)?;
            Ok(Value::Null)
        },
    );
    add(
        registry,
        "render_block_context",
        "_block_template_render_without_post_block_context",
        10,
        1,
        |_, a| {
            let mut context = match a.first() {
                Some(Value::Array(c)) => c.clone(),
                _ => PhpArray::new(),
            };
            if matches!(context.get(&key("postType")), Some(Value::String(t)) if t == b"wp_template")
            {
                context.remove(&key("postId"));
                context.remove(&key("postType"));
            }
            Ok(Value::Array(context))
        },
    );
    add(
        registry,
        "render_block_context",
        "block_core_gallery_render_context",
        10,
        2,
        |_, a| {
            let context = a.first().cloned().unwrap_or(Value::Null);
            let parsed_block = a.get(1).cloned().unwrap_or(Value::Null);
            Ok(block_core_gallery_render_context(&context, &parsed_block))
        },
    );
    add(
        registry,
        "render_block_context",
        "block_core_tabs_provide_context",
        10,
        2,
        |ctx, a| {
            let block = block_of(a);
            if block_name(block).as_deref() != Some(b"core/tabs") {
                return Ok(a.first().cloned().unwrap_or(Value::Null));
            }
            let tabs_id = match attr(block, &["anchor"]) {
                None | Some(Value::Null) => ctx.wp_unique_id(b"tabs_")?,
                Some(Value::String(anchor)) => anchor.clone(),
                Some(_) => return unsupported("non-string tabs anchor"),
            };
            // block_core_tabs_generate_tabs_list(): the first tab-panels
            // block's tab-panel children, by anchor or position.
            let mut list = PhpArray::new();
            let inner = match block {
                Value::Array(fields) => match fields.get(&key("innerBlocks")) {
                    Some(Value::Array(inner)) => inner.clone(),
                    _ => PhpArray::new(),
                },
                _ => PhpArray::new(),
            };
            for (_, panels) in inner.iter() {
                if block_name(panels).as_deref() != Some(b"core/tab-panels") {
                    continue;
                }
                let tabs = match panels {
                    Value::Array(fields) => match fields.get(&key("innerBlocks")) {
                        Some(Value::Array(tabs)) => tabs.clone(),
                        _ => PhpArray::new(),
                    },
                    _ => PhpArray::new(),
                };
                let mut index = 0;
                for (_, tab) in tabs.iter() {
                    if block_name(tab).as_deref() != Some(b"core/tab-panel") {
                        continue;
                    }
                    let anchor = attr(tab, &["anchor"]).filter(|v| v.to_bool());
                    let id = match anchor {
                        Some(Value::String(a)) => a.clone(),
                        Some(_) => return unsupported("non-string tab panel anchor"),
                        None if !tabs_id.is_empty() && tabs_id != b"0" => {
                            [tabs_id.as_slice(), format!("-tab-{index}").as_bytes()].concat()
                        }
                        None => format!("tab-{index}").into_bytes(),
                    };
                    // esc_attr( $tab_id ).
                    if id.iter().any(|c| b"&<>\"'".contains(c)) {
                        return unsupported("tab ids changed by esc_attr");
                    }
                    list.insert(Key::Int(index), Value::String(id));
                    index += 1;
                }
                break;
            }
            let tabs_id = Value::String(tabs_id);
            let mut context = match a.first() {
                Some(Value::Array(c)) => c.clone(),
                _ => PhpArray::new(),
            };
            context.insert(key("core/tabs-list"), Value::Array(list));
            context.insert(key("core/tabs-id"), tabs_id);
            Ok(Value::Array(context))
        },
    );
}

/// dimensions.php::wp_is_explicit_aspect_ratio_value.
fn is_explicit_aspect_ratio(value: Option<&Value>) -> bool {
    let text = match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Int(n)) => n.to_string().into_bytes(),
        // A float's string form is never empty or "auto".
        Some(Value::Float(_)) => return true,
        _ => return false,
    };
    let trimmed = String::from_utf8_lossy(&text)
        .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
        .to_ascii_lowercase();
    !trimmed.is_empty() && trimmed != "auto"
}

/// dimensions.php::wp_render_dimensions_support for blocks with aspect-ratio
/// support. Values outside a plain CSS token set refuse explicitly rather
/// than guessing the style engine's sanitization.
fn dimensions_support(block: &Value, content: Vec<u8>) -> Result<Value, RenderError> {
    let ratio = attr(block, &["style", "dimensions", "aspectRatio"])
        .filter(|v| !matches!(v, Value::Null))
        .cloned();
    let mut declarations: Vec<(&str, Vec<u8>)> = Vec::new();
    let mut ratio_value = match &ratio {
        None => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => return unsupported("non-string aspect ratio"),
    };
    let explicit = is_explicit_aspect_ratio(ratio.as_ref());
    let (mut min_height, mut height) = (None, None);
    if explicit {
        min_height = Some(b"unset".to_vec());
        height = Some(b"unset".to_vec());
    } else if attr(block, &["style", "dimensions", "minHeight"])
        .is_some_and(|v| !matches!(v, Value::Null))
        || attr(block, &["minHeight"]).is_some_and(|v| !matches!(v, Value::Null))
    {
        ratio_value = Some(b"unset".to_vec());
    }
    // WP_Style_Engine definition order: aspectRatio, height, minHeight.
    for (property, value) in [
        ("aspect-ratio", &ratio_value),
        ("height", &height),
        ("min-height", &min_height),
    ] {
        if let Some(value) = value {
            if value.is_empty() {
                continue;
            }
            if !value
                .iter()
                .all(|c| c.is_ascii_alphanumeric() || b" ./%-".contains(c))
            {
                return unsupported("aspect-ratio values outside plain CSS tokens");
            }
            declarations.push((property, value.clone()));
        }
    }
    if declarations.is_empty() {
        return Ok(Value::String(content));
    }
    let css: Vec<u8> = declarations
        .iter()
        .flat_map(|(p, v)| [p.as_bytes(), b":", v, b";"].concat())
        .collect();
    let mut tags = TagProcessor::new(content);
    if tags.next_tag(None) {
        let mut style = match tags.get_attribute(b"style") {
            Some(wprs_html::tag_processor::Attribute::Value(existing))
                if !existing.is_empty() && existing != b"0" =>
            {
                let mut existing = existing;
                if !existing.ends_with(b";") {
                    existing.push(b';');
                }
                existing
            }
            _ => Vec::new(),
        };
        style.extend(css);
        tags.set_attribute(
            b"style",
            wprs_html::tag_processor::AttributeValue::Text(style),
        );
        if ratio_value.as_ref().is_some_and(|v| !v.is_empty()) && explicit {
            tags.add_class(b"has-aspect-ratio");
        }
    }
    Ok(Value::String(tags.get_updated_html()))
}

/// comment.php::wp_strip_inline_note_markers( $block_content ): unwraps the
/// `<mark class="wp-note">` markers (opener and matching closer), keeping the
/// text they wrap.
pub fn wp_strip_inline_note_markers(content: Vec<u8>) -> Vec<u8> {
    if !content.windows(7).any(|w| w == b"wp-note") {
        return content;
    }
    let mut processor = TagProcessor::new(content);
    let query = wprs_html::tag_processor::Query {
        tag_name: Some(b"MARK".to_vec()),
        visit_closers: true,
        ..Default::default()
    };
    let mut stack: Vec<bool> = Vec::new();
    while processor.next_tag(Some(&query)) {
        let is_note = if processor.is_tag_closer() {
            stack.pop().unwrap_or(false)
        } else {
            let is_note = processor.has_class(b"wp-note") == Some(true);
            stack.push(is_note);
            is_note
        };
        if is_note {
            processor.remove_current_token();
        }
    }
    processor.get_updated_html()
}

/// `wp-includes/blocks/gallery.php::block_core_gallery_render_context( $context, $parsed_block )`:
/// adds a unique `galleryId` (PHP `uniqid()` format: 8 hex seconds + 5 hex microseconds)
/// to the block context when rendering a `core/gallery` block.
pub fn block_core_gallery_render_context(context: &Value, parsed_block: &Value) -> Value {
    if block_name(parsed_block).as_deref() == Some(b"core/gallery") {
        let mut out = match context {
            Value::Array(c) => c.clone(),
            _ => PhpArray::new(),
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros() as u64;
        static LAST_UNIQID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let mut micros = now;
        loop {
            let prev = LAST_UNIQID.load(std::sync::atomic::Ordering::Relaxed);
            if micros <= prev {
                micros = prev + 1;
            }
            if LAST_UNIQID
                .compare_exchange(
                    prev,
                    micros,
                    std::sync::atomic::Ordering::Relaxed,
                    std::sync::atomic::Ordering::Relaxed,
                )
                .is_ok()
            {
                break;
            }
        }
        let id = format!("{:08x}{:05x}", micros / 1_000_000, micros % 1_000_000);
        out.insert(key("galleryId"), Value::String(id.into_bytes()));
        return Value::Array(out);
    }
    context.clone()
}
