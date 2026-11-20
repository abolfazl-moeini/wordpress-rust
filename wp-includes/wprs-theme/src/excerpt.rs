//! blocks/post-excerpt.php::render_block_core_post_excerpt. A `moreText`
//! with markup or entities needs wp_kses_post and refuses explicitly.
use crate::blocks::{attribute, wrapper};
use crate::{ThemeContext, ThemeError};
use std::sync::Arc;
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_hooks::Callback;
use wprs_php::Value;

const LENGTH_CALLBACK: &str = "block_core_post_excerpt_excerpt_length";
const MORE_CALLBACK: &str = "render_block_core_post_excerpt::filter_excerpt_more";

/// render_block_core_post_excerpt; `$block->context['postId']` is the
/// global post (render_block's default context and the post-template loop).
pub fn render<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    let Some(post) = ctx.feed_state().post.clone() else {
        return Ok(Vec::new());
    };
    let more_text = match attribute(block, &["moreText"]) {
        Some(value) if value.to_bool() => {
            let Value::String(text) = value else {
                return Err(ThemeError::Unsupported("non-string moreText".into()));
            };
            // wp_kses_post leaves text without tags, entities, NUL bytes or
            // backslashes (wp_kses_no_null) unchanged.
            if text
                .iter()
                .any(|c| matches!(c, b'<' | b'>' | b'&' | b'\\' | 0))
            {
                return Err(ThemeError::Unsupported(
                    "post-excerpt moreText markup (wp_kses_post)".into(),
                ));
            }
            let permalink = content::get_permalink(ctx, &post)?;
            [
                b"<a class=\"wp-block-post-excerpt__more-link\" href=\"".as_slice(),
                &content::esc_url(ctx, &permalink)?,
                b"\">",
                text,
                b"</a>",
            ]
            .concat()
        }
        _ => Vec::new(),
    };
    // $filter_excerpt_more at the default priority while the excerpt is
    // retrieved: a non-empty more text suppresses the excerpt_more string.
    let suppress_more = !more_text.is_empty();
    if suppress_more {
        ctx.hooks().add(
            "excerpt_more",
            MORE_CALLBACK,
            10,
            Callback {
                function: Arc::new(|_: &mut C, _: &[Value]| Value::String(Vec::new())),
                accepted_args: 1,
            },
        );
    }
    let length = match attribute(block, &["excerptLength"]) {
        None | Some(Value::Null) => 55,
        Some(value) => value.to_int(),
    };
    // block_core_post_excerpt_excerpt_length at PHP_INT_MAX while the
    // excerpt is retrieved.
    ctx.hooks().add(
        "excerpt_length",
        LENGTH_CALLBACK,
        i64::MAX,
        Callback {
            function: Arc::new(|_: &mut C, _: &[Value]| Value::Int(101)),
            accepted_args: 1,
        },
    );
    let excerpt = content::get_the_excerpt(ctx, &post);
    ctx.hooks()
        .remove("excerpt_length", LENGTH_CALLBACK, i64::MAX);
    if suppress_more {
        ctx.hooks().remove("excerpt_more", MORE_CALLBACK, 10);
    }
    let excerpt = wprs_formatting::chars::wp_trim_words(ctx, &excerpt?, length, None)
        .map_err(|e| ThemeError::Unsupported(format!("wp_trim_words: {e:?}")))?;
    let mut classes: Vec<Vec<u8>> = Vec::new();
    match attribute(block, &["textAlign"]) {
        None | Some(Value::Null) => {}
        Some(Value::String(align)) => {
            classes.push([b"has-text-align-".as_slice(), align].concat());
        }
        Some(_) => return Err(ThemeError::Unsupported("non-string textAlign".into())),
    }
    if attribute(block, &["style", "elements", "link", "color", "text"]).is_some() {
        classes.push(b"has-link-color".to_vec());
    }
    let attributes = wrapper(ctx, block, &classes.join(&b' '))?;
    let show_more_on_new_line = attribute(block, &["showMoreOnNewLine"])
        .is_none_or(|v| matches!(v, Value::Null) || v.to_bool());
    let mut html = [
        b"<p class=\"wp-block-post-excerpt__excerpt\">".as_slice(),
        &excerpt,
    ]
    .concat();
    if show_more_on_new_line && !more_text.is_empty() {
        html.extend(b"</p><p class=\"wp-block-post-excerpt__more-text\">");
        html.extend(&more_text);
        html.extend(b"</p>");
    } else {
        html.push(b' ');
        html.extend(&more_text);
        html.extend(b"</p>");
    }
    Ok(crate::blocks::wrap("div", &attributes, &html))
}

/// The dynamic blocks this module renders (their render_callback).
pub(crate) fn renderers<C: crate::ThemeContext>() -> Vec<crate::blocks::Renderer<C>> {
    use crate::blocks::Renderer;
    vec![Renderer::new(b"core/post-excerpt", |ctx, block, _| {
        render(ctx, block)
    })]
}
