//! blocks/post-excerpt.php::render_block_core_post_excerpt without a custom
//! `moreText` (which needs wp_kses_post and refuses explicitly).
use crate::blocks::{attribute, wrapper};
use crate::{ThemeContext, ThemeError};
use std::sync::Arc;
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_hooks::Callback;
use wprs_php::Value;

const LENGTH_CALLBACK: &str = "block_core_post_excerpt_excerpt_length";

/// render_block_core_post_excerpt; `$block->context['postId']` is the
/// global post (render_block's default context and the post-template loop).
pub fn render<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    let Some(post) = ctx.feed_state().post.clone() else {
        return Ok(Vec::new());
    };
    if attribute(block, &["moreText"]).is_some_and(Value::to_bool) {
        return Err(ThemeError::Unsupported(
            "post-excerpt moreText links".into(),
        ));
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
    // An empty $more_text always takes the same-line branch.
    let html = [
        b"<p class=\"wp-block-post-excerpt__excerpt\">".as_slice(),
        &excerpt,
        b" </p>",
    ]
    .concat();
    Ok(crate::blocks::wrap("div", &attributes, &html))
}
