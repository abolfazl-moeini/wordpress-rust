//! Small dynamic render callbacks: blocks/term-template.php,
//! blocks/block.php, blocks/media-text.php, blocks/file.php and
//! blocks/playlist.php. Only the branches that need no further subsystem are
//! ported; the rest refuse explicitly.
use crate::comments::{field, get_post};
use crate::{ThemeContext, ThemeError};
use wprs_blocks::{Block, registry};
use wprs_php::{Key, Value};

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

/// `$attributes[$name]` as WP_Block::$attributes sees it: the parsed value,
/// or the block.json default when the attribute is absent.
pub(crate) fn attr(block: &Block, name: &str) -> Option<Value> {
    crate::blocks::attribute(block, &[name])
        .cloned()
        .or_else(|| {
            block
                .name
                .as_deref()
                .and_then(registry::get_registered)
                .and_then(|t| t.attribute_defaults.get(&key(name)).cloned())
        })
}

/// PHP empty() for an optional value.
fn empty(value: Option<&Value>) -> bool {
    value.is_none_or(|value| !value.to_bool())
}

/// render_block_core_term_template: without a `termQuery` context the block
/// renders nothing. WP_Term_Query listings are not ported.
pub(crate) fn term_template<C: ThemeContext>(
    ctx: &mut C,
    _block: &Block,
) -> Result<Vec<u8>, ThemeError> {
    let query = ctx.render_state().context.get(&key("termQuery")).cloned();
    if empty(query.as_ref()) {
        return Ok(Vec::new());
    }
    unsupported("term-template WP_Term_Query listings")
}

/// render_block_core_block. Synced patterns that would render content
/// (wp_embed, block hooks and the $seen_refs recursion guard) refuse.
pub(crate) fn reusable_block<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
) -> Result<Vec<u8>, ThemeError> {
    let reference = crate::blocks::attribute(block, &["ref"]).cloned();
    if empty(reference.as_ref()) {
        return Ok(Vec::new());
    }
    let id = match reference {
        Some(value @ (Value::Int(_) | Value::Float(_) | Value::String(_) | Value::Bool(_))) => {
            value.to_int()
        }
        _ => return unsupported("non-scalar core/block ref"),
    };
    let Some(post) = get_post(ctx, id)? else {
        return Ok(Vec::new());
    };
    if field(&post, "post_type") != b"wp_block" {
        return Ok(Vec::new());
    }
    if field(&post, "post_status") != b"publish" || !field(&post, "post_password").is_empty() {
        return Ok(Vec::new());
    }
    unsupported("synced pattern (wp_block) content rendering")
}

/// render_block_core_media_text: only `useFeaturedImage === false` returns
/// the saved content unchanged.
pub(crate) fn media_text(block: &Block, content: &[u8]) -> Result<Vec<u8>, ThemeError> {
    if attr(block, "useFeaturedImage") == Some(Value::Bool(false)) {
        return Ok(content.to_vec());
    }
    unsupported("media-text featured image")
}

/// render_block_core_file: without `displayPreview` the saved content is
/// returned unchanged.
pub(crate) fn file(block: &Block, content: &[u8]) -> Result<Vec<u8>, ThemeError> {
    if empty(attr(block, "displayPreview").as_ref()) {
        return Ok(content.to_vec());
    }
    unsupported("file block PDF preview (script module and interactivity directives)")
}

/// render_block_core_playlist: wp_unique_id( 'playlist-' ) always advances
/// the counter; a playlist without tracks renders nothing.
pub(crate) fn playlist<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    ctx.theme_state().unique_id += 1;
    for inner in &block.inner_blocks {
        if inner.name.as_deref() == Some(b"core/playlist-track")
            && !empty(attr(inner, "id").as_ref())
        {
            return unsupported("playlist tracks (interactivity state and script module)");
        }
    }
    Ok(Vec::new())
}
