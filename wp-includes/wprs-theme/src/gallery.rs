//! blocks/gallery.php::block_core_gallery_render for galleries of inner
//! image blocks: the unique gallery class and the
//! `--wp--style--unstable-gallery-gap` block-supports rule.
//!
//! Dynamic galleries (`dynamicContent`), `randomOrder` (shuffle()),
//! viewport (`@mobile`/`@tablet`) gaps and lightbox state refuse.
use crate::blocks::attribute;
use crate::widgets::unsupported;
use crate::{ThemeContext, ThemeError};
use serde_json::Value as Json;
use wprs_blocks::Block;
use wprs_html::tag_processor::TagProcessor;
use wprs_php::{Key, PhpArray, Value};

const FALLBACK_GAP: &str = "var( --wp--style--gallery-gap-default, var( --gallery-block--gutter-size, var( --wp--style--block-gap, 0.5em ) ) )";

/// serde_json to PHP for the global styles values read here.
fn php(value: &Json) -> Value {
    match value {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap_or(0.0)), Value::Int),
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Array(items) => {
            let mut array = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                array.insert(Key::Int(i as i64), php(item));
            }
            Value::Array(array)
        }
        Json::Object(map) => {
            let mut array = PhpArray::new();
            for (k, v) in map {
                array.insert(Key::from_bytes(k.as_bytes().to_vec()), php(v));
            }
            Value::Array(array)
        }
    }
}

/// block_core_gallery_get_column_gap_value.
fn column_gap(gap: &Value) -> Result<Vec<u8>, ThemeError> {
    let gap = match gap {
        Value::Array(gap) => gap
            .get(&Key::from_bytes(b"left".to_vec()))
            .filter(|v| !matches!(v, Value::Null))
            .cloned()
            .unwrap_or_else(|| Value::String(FALLBACK_GAP.as_bytes().to_vec())),
        other => other.clone(),
    };
    let gap = match gap {
        Value::String(s) => s,
        _ => Vec::new(),
    };
    // preg_match( '%[\\\(&=}]|/\*%', $gap ).
    let unsafe_value =
        gap.iter().any(|c| b"\\(&=}".contains(c)) || gap.windows(2).any(|w| w == b"/*");
    let mut gap = if Value::String(gap.clone()).to_bool() && unsafe_value {
        None
    } else {
        Some(gap)
    };
    if let Some(value) = &gap
        && let Some(at) = value.windows(19).position(|w| w == b"var:preset|spacing|")
    {
        let _ = at;
        let index = value.iter().rposition(|c| *c == b'|').map_or(0, |i| i + 1);
        let slug = crate::style_engine::kebab_case(&value[index..])?;
        gap = Some([b"var(--wp--preset--spacing--".as_slice(), &slug, b")"].concat());
    }
    let column = match gap {
        Some(value) if !value.is_empty() => value,
        _ => FALLBACK_GAP.as_bytes().to_vec(),
    };
    Ok(if column == b"0" {
        b"0px".to_vec()
    } else {
        column
    })
}

fn has_block_gap(style: Option<&Value>) -> bool {
    match style {
        Some(Value::Array(style)) => matches!(
            style.get(&Key::from_bytes(b"spacing".to_vec())),
            Some(Value::Array(spacing)) if spacing.get(&Key::from_bytes(b"blockGap".to_vec())).is_some()
        ),
        _ => false,
    }
}

pub fn render<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    content: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if attribute(block, &["dynamicContent"])
        .is_some_and(|v| !matches!(v, Value::Null) && v.to_bool())
    {
        return unsupported("dynamic gallery content");
    }
    let style = match attribute(block, &["style"]) {
        Some(Value::Array(style)) => style.clone(),
        _ => PhpArray::new(),
    };
    ctx.theme_state().unique_id += 1;
    let class = format!("wp-block-gallery-{}", ctx.theme_state().unique_id);
    let mut tags = TagProcessor::new(content.to_vec());
    tags.next_tag(None);
    tags.add_class(class.as_bytes());

    let data = crate::global_styles::data(ctx)?;
    let global = &data["styles"]["blocks"]["core/gallery"];
    let global_gap = match global["spacing"].get("blockGap") {
        Some(gap) => php(gap),
        None => Value::String(FALLBACK_GAP.as_bytes().to_vec()),
    };
    let block_has_gap = has_block_gap(Some(&Value::Array(style.clone())));
    let gap = if block_has_gap {
        registry_get(&style, &["spacing", "blockGap"])
    } else {
        global_gap
    };
    let gap = column_gap(&gap)?;
    if !data["settings"]["viewport"].is_null() {
        return unsupported("gallery viewport settings");
    }
    for breakpoint in ["@mobile", "@tablet"] {
        let viewport = style.get(&Key::from_bytes(breakpoint.as_bytes().to_vec()));
        let global_viewport = global[breakpoint]["spacing"].is_object()
            && global[breakpoint]["spacing"].get("blockGap").is_some();
        if has_block_gap(viewport) || (!block_has_gap && global_viewport) {
            return unsupported("gallery viewport gaps");
        }
    }
    crate::style_engine::store_rule(
        ctx,
        &format!(".wp-block-gallery.{class}"),
        &[(b"--wp--style--unstable-gallery-gap".to_vec(), gap)],
    )?;
    let updated = tags.get_updated_html();
    if attribute(block, &["randomOrder"]).is_some_and(|v| !matches!(v, Value::Null) && v.to_bool())
    {
        return unsupported("gallery randomOrder (shuffle)");
    }
    Ok(updated)
}

fn registry_get(array: &PhpArray, path: &[&str]) -> Value {
    wprs_blocks::registry::array_get(array, path)
        .cloned()
        .unwrap_or(Value::Null)
}
