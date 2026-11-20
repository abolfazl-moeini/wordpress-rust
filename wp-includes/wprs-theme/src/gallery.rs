//! blocks/gallery.php::block_core_gallery_render for galleries of inner
//! image blocks: the unique gallery class and the
//! `--wp--style--unstable-gallery-gap` block-supports rule.
//!
//! Viewport (`@mobile`/`@tablet`) gaps follow `settings.viewport`; dynamic
//! galleries (`dynamicContent`) and lightbox state refuse.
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
    // WP_Theme_JSON::get_viewport_media_queries( $global_settings['viewport'] ).
    let queries = crate::theme_json::viewport_media_queries(&data["settings"]["viewport"], false);
    let mut rules = vec![(String::new(), gap)];
    for (breakpoint, media_query) in queries.iter().map(|(b, q)| (*b, q.as_str())) {
        let viewport_style = style.get(&Key::from_bytes(breakpoint.as_bytes().to_vec()));
        let global_viewport = global[breakpoint]["spacing"].is_object()
            && global[breakpoint]["spacing"].get("blockGap").is_some();
        let viewport_gap = if has_block_gap(viewport_style) {
            match viewport_style {
                Some(Value::Array(viewport)) => registry_get(viewport, &["spacing", "blockGap"]),
                _ => Value::Null,
            }
        } else if !block_has_gap && global_viewport {
            php(&global[breakpoint]["spacing"]["blockGap"])
        } else {
            continue;
        };
        if matches!(viewport_gap, Value::Null) {
            continue;
        }
        rules.push((media_query.to_string(), column_gap(&viewport_gap)?));
    }
    for (rules_group, gap) in rules {
        crate::style_engine::store_grouped_rule(
            ctx,
            &format!(".wp-block-gallery.{class}"),
            &rules_group,
            &[(b"--wp--style--unstable-gallery-gap".to_vec(), gap)],
        )?;
    }
    let mut updated = tags.get_updated_html();
    if attribute(block, &["randomOrder"]).is_some_and(|v| !matches!(v, Value::Null) && v.to_bool())
    {
        // The image figures (not the gallery's own figure), shuffle()d and
        // put back in match order: '/<figure[^>]*\bwp-block-image\b[^>]*>.*?<\/figure>/s'.
        static FIGURE: std::sync::OnceLock<regex::bytes::Regex> = std::sync::OnceLock::new();
        let figure = FIGURE.get_or_init(|| {
            regex::bytes::Regex::new(r"(?s-u)<figure[^>]*\bwp-block-image\b[^>]*>.*?</figure>")
                .expect("gallery figure pattern")
        });
        let mut images: Vec<Vec<u8>> = figure
            .find_iter(&updated)
            .map(|m| m.as_bytes().to_vec())
            .collect();
        // shuffle(): uniform Fisher-Yates from the system CSPRNG.
        for i in (1..images.len()).rev() {
            let mut bytes = [0u8; 8];
            getrandom::fill(&mut bytes).map_err(|_| {
                ThemeError::Unsupported("no random source for gallery shuffle".into())
            })?;
            let bound = (i + 1) as u64;
            let zone = u64::MAX - u64::MAX % bound;
            let mut value = u64::from_le_bytes(bytes);
            while value >= zone {
                getrandom::fill(&mut bytes).map_err(|_| {
                    ThemeError::Unsupported("no random source for gallery shuffle".into())
                })?;
                value = u64::from_le_bytes(bytes);
            }
            images.swap(i, (value % bound) as usize);
        }
        let mut next = images.into_iter();
        updated = figure
            .replace_all(&updated, |_: &regex::bytes::Captures| {
                next.next().unwrap_or_default()
            })
            .into_owned();
    }
    Ok(updated)
}

fn registry_get(array: &PhpArray, path: &[&str]) -> Value {
    wprs_blocks::registry::array_get(array, path)
        .cloned()
        .unwrap_or(Value::Null)
}

/// The dynamic blocks this module renders (their render_callback).
pub(crate) fn renderers<C: crate::ThemeContext>() -> Vec<crate::blocks::Renderer<C>> {
    use crate::blocks::Renderer;
    vec![Renderer::new(b"core/gallery", render)]
}
