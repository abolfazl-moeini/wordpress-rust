//! blocks/footnotes.php::render_block_core_footnotes.
//!
//! Footnote content that wp_kses_post() would have to filter (markup,
//! entities, backslashes or NUL bytes) refuses until KSES post rules land.
use crate::blocks::{escaped, wrap, wrapper};
use crate::widgets::{default_locale, key, unsupported};
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_php::Value;

/// `$block->context['postId']`: ancestor context or render_block()'s global post.
fn context_post_id<C: ThemeContext>(ctx: &mut C) -> i64 {
    match ctx.render_state().context.get(&key("postId")) {
        Some(value) if !matches!(value, Value::Null) => value.to_int(),
        _ => ctx.current_post().map_or(0, |(id, _)| id),
    }
}

pub fn render<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    let id = context_post_id(ctx);
    if id == 0 {
        return Ok(Vec::new());
    }
    let Some(post) = crate::comments::get_post(ctx, id)? else {
        return Ok(Vec::new());
    };
    if content::post_password_required(ctx, &post) {
        return Ok(Vec::new());
    }
    crate::widgets::require_unhooked(ctx, &["get_post_metadata", "default_post_metadata"])?;
    let prefix = ctx.table_prefix();
    let meta = ctx.query_column(&format!(
        "SELECT meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = 'footnotes' ORDER BY meta_id ASC LIMIT 1"
    ))?;
    let Some(meta) = meta.into_iter().next() else {
        return Ok(Vec::new());
    };
    // get_post_meta(): the stored value as PHP reads it (SPEC 5.3).
    let meta = match wprs_php::storage::decode_stored(&meta) {
        Value::String(text) => text,
        _ => return Err(ThemeError::Unsupported("non-string footnotes meta".into())),
    };
    if !Value::String(meta.clone()).to_bool() {
        return Ok(Vec::new());
    }
    let footnotes: serde_json::Value = match serde_json::from_slice(&meta) {
        Ok(value) => value,
        Err(_) => return Ok(Vec::new()),
    };
    let list: Vec<&serde_json::Value> = match &footnotes {
        serde_json::Value::Array(list) => list.iter().collect(),
        serde_json::Value::Object(map) => map.values().collect(),
        _ => return Ok(Vec::new()),
    };
    if list.is_empty() {
        return Ok(Vec::new());
    }
    default_locale(ctx)?;
    let attributes = wrapper(ctx, block, b"")?;
    let mut out = Vec::new();
    for (index, footnote) in list.iter().enumerate() {
        let (Some(id), Some(text)) = (
            footnote.get("id").and_then(|v| v.as_str()),
            footnote.get("content").and_then(|v| v.as_str()),
        ) else {
            return unsupported("footnotes without string id and content");
        };
        if text.bytes().any(|b| b"<>&\\\0".contains(&b)) {
            return unsupported("footnote content needing wp_kses_post");
        }
        let id = escaped(ctx, id.as_bytes())?;
        let label = format!("Jump to footnote reference {}", index + 1);
        out.extend(b"<li id=\"");
        out.extend(&id);
        out.extend(b"\">");
        out.extend(text.as_bytes());
        out.extend(b" <a href=\"#");
        out.extend(&id);
        out.extend(b"-link\" aria-label=\"");
        out.extend(escaped(ctx, label.as_bytes())?);
        out.extend("\">\u{21a9}\u{fe0e}</a></li>".as_bytes());
    }
    Ok(wrap("ol", &attributes, &out))
}

/// The dynamic blocks this module renders (their render_callback).
pub(crate) fn renderers<C: crate::ThemeContext>() -> Vec<crate::blocks::Renderer<C>> {
    use crate::blocks::Renderer;
    vec![Renderer::new(b"core/footnotes", |ctx, block, _| {
        render(ctx, block)
    })]
}
