//! class-wp-duotone.php::render_duotone_support for blocks with a
//! `style.color.duotone` attribute: custom color pairs (an SVG filter in the
//! footer plus block-supports CSS) and plain CSS values such as `unset`.
//!
//! Preset references (`var:preset|duotone|…`), global-styles block duotone
//! and non-hex colors refuse.
use crate::{ThemeContext, ThemeError};
use wprs_html::tag_processor::TagProcessor;
use wprs_php::{Key, Value};

/// WP_Duotone's static request state.
#[derive(Debug, Default)]
pub struct DuotoneState {
    /// self::$block_css_declarations: (selector, filter value).
    block_css: Vec<(String, Vec<u8>)>,
    /// self::$used_svg_filter_data: filter id => colors, in insertion order.
    svg_filters: Vec<(String, Vec<Vec<u8>>)>,
}

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn get<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = value;
    for name in path {
        match current {
            Value::Array(array) => {
                current = array.get(&Key::from_bytes(name.as_bytes().to_vec()))?
            }
            _ => return None,
        }
    }
    Some(current)
}

/// WP_Duotone::get_selector: every core block with filter.duotone support
/// declares a selectors.filter.duotone selector.
fn selector(name: &str) -> Result<Option<String>, ThemeError> {
    let Some(metadata) = wprs_blocks::registry::metadata(name) else {
        return Ok(None);
    };
    let support = &metadata["supports"]["filter"]["duotone"];
    if support.is_null() || support == &serde_json::Value::Bool(false) {
        return Ok(None);
    }
    if !metadata["supports"]["color"]["__experimentalDuotone"].is_null() {
        return unsupported("__experimentalDuotone selectors");
    }
    match metadata["selectors"]["filter"]["duotone"].as_str() {
        Some(selector) => Ok(Some(selector.to_owned())),
        None => unsupported("duotone selectors without the selectors API"),
    }
}

/// WP_Duotone::colord_parse_hex for `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`.
fn parse_hex(input: &[u8]) -> Option<[String; 4]> {
    let hex = input.strip_prefix(b"#")?;
    if !(3..=8).contains(&hex.len()) || !hex.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
    let (r, g, b, a) = if hex.len() <= 4 {
        let double = |c: u8| byte(&[c, c]);
        (
            double(hex[0])?,
            double(hex[1])?,
            double(hex[2])?,
            if hex.len() == 4 {
                Some(double(hex[3])?)
            } else {
                None
            },
        )
    } else if hex.len() == 6 || hex.len() == 8 {
        (
            byte(&hex[0..2])?,
            byte(&hex[2..4])?,
            byte(&hex[4..6])?,
            if hex.len() == 8 {
                Some(byte(&hex[6..8])?)
            } else {
                None
            },
        )
    } else {
        return None;
    };
    // $color['r'] / 255: an int when evenly divisible, else a float.
    let channel = |v: u8| {
        if v.is_multiple_of(255) {
            (v / 255).to_string()
        } else {
            wprs_php::storage::php_float_string(f64::from(v) / 255.0)
        }
    };
    // round( $a / 255, 2 ), or the int 1.
    let alpha = match a {
        None => "1".to_owned(),
        Some(a) => wprs_php::storage::php_float_string(php_round2(f64::from(a) / 255.0)),
    };
    Some([channel(r), channel(g), channel(b), alpha])
}

/// PHP round( $value, 2 ) (pre-rounding to 15 significant digits).
fn php_round2(value: f64) -> f64 {
    let scaled = format!("{:.15e}", value * 100.0)
        .parse::<f64>()
        .unwrap_or(value * 100.0);
    scaled.round() / 100.0
}

/// WP_Duotone::get_filter_svg with SCRIPT_DEBUG off.
fn filter_svg<C: ThemeContext>(
    ctx: &mut C,
    filter_id: &str,
    colors: &[Vec<u8>],
) -> Result<Vec<u8>, ThemeError> {
    let mut channels: [Vec<String>; 4] = Default::default();
    for color in colors {
        let Some(parsed) = parse_hex(color) else {
            return unsupported("duotone colors other than hex strings");
        };
        for (list, value) in channels.iter_mut().zip(parsed) {
            list.push(value);
        }
    }
    let esc = |ctx: &mut C, value: &str| crate::blocks::escaped(ctx, value.as_bytes());
    let id = esc(ctx, filter_id)?;
    let mut tables = Vec::new();
    for list in &channels {
        tables.push(esc(ctx, &list.join(" "))?);
    }
    Ok([
        b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 0 0\" width=\"0\" height=\"0\" focusable=\"false\" role=\"none\" style=\"visibility: hidden; position: absolute; left: -9999px; overflow: hidden;\" ><defs><filter id=\"".as_slice(),
        &id,
        b"\"><feColorMatrix color-interpolation-filters=\"sRGB\" type=\"matrix\" values=\" .299 .587 .114 0 0 .299 .587 .114 0 0 .299 .587 .114 0 0 .299 .587 .114 0 0 \" /><feComponentTransfer color-interpolation-filters=\"sRGB\" ><feFuncR type=\"table\" tableValues=\"",
        &tables[0],
        b"\" /><feFuncG type=\"table\" tableValues=\"",
        &tables[1],
        b"\" /><feFuncB type=\"table\" tableValues=\"",
        &tables[2],
        b"\" /><feFuncA type=\"table\" tableValues=\"",
        &tables[3],
        b"\" /></feComponentTransfer><feComposite in2=\"SourceGraphic\" operator=\"in\" /></filter></defs></svg>",
    ]
    .concat())
}

/// WP_Duotone::render_duotone_support for a block with a duotone attribute.
/// None when the block has no duotone attribute (the caller decides).
pub fn render<C: ThemeContext>(
    ctx: &mut C,
    block: &Value,
    content: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    let Some(Value::String(name)) = get(block, &["blockName"]) else {
        return Ok(Some(content.to_vec()));
    };
    let name = String::from_utf8_lossy(name).into_owned();
    let Some(duotone_selector) = selector(&name)? else {
        return Ok(Some(content.to_vec()));
    };
    let attr = match get(block, &["attrs", "style", "color", "duotone"]) {
        None | Some(Value::Null) => return Ok(None),
        Some(attr) => attr.clone(),
    };
    let (filter_id, filter_value) = match &attr {
        Value::String(css) => {
            // get_slug_from_attribute(): a preset reference has a slug.
            let preset = wprs_php::pcre::preg_match(
                br"/(?|var:preset\|duotone\|(\S+)|var\(--wp--preset--duotone--(\S+)\))/",
                css,
            )
            .map_err(|e| ThemeError::Unsupported(format!("{e:?}")))?
            .is_some();
            if preset {
                return unsupported("duotone preset references");
            }
            // $is_css: wp_unique_id( sanitize_key( $duotone_attr . '-' ) ).
            let key = crate::style_engine::sanitize_key(ctx, &[css.as_slice(), b"-"].concat())?;
            ctx.theme_state().unique_id += 1;
            let slug = format!(
                "{}{}",
                String::from_utf8_lossy(&key),
                ctx.theme_state().unique_id
            );
            (format!("wp-duotone-{slug}"), css.clone())
        }
        Value::Array(colors) => {
            let mut list = Vec::new();
            for (_, color) in colors.iter() {
                match color {
                    Value::String(s) => list.push(s.clone()),
                    _ => return unsupported("non-string duotone colors"),
                }
            }
            let joined = [list.join(&b'-').as_slice(), b"-"].concat();
            let key = crate::style_engine::sanitize_key(ctx, &joined)?;
            ctx.theme_state().unique_id += 1;
            let slug = format!(
                "{}{}",
                String::from_utf8_lossy(&key),
                ctx.theme_state().unique_id
            );
            let filter_id = format!("wp-duotone-{slug}");
            let state = &mut ctx.theme_state().duotone.svg_filters;
            match state.iter_mut().find(|(id, _)| id == &filter_id) {
                Some(existing) => existing.1 = list,
                None => state.push((filter_id.clone(), list)),
            }
            let url = format!("url(#{filter_id})").into_bytes();
            (filter_id, url)
        }
        _ => return unsupported("non-string, non-array duotone attributes"),
    };
    // enqueue_block_css().
    let scoped: Vec<String> = duotone_selector
        .split(',')
        .map(|part| {
            format!(
                ".{filter_id}{}",
                part.trim_matches(|c| " \t\n\r\0\x0b".contains(c))
            )
        })
        .collect();
    ctx.theme_state()
        .duotone
        .block_css
        .push((scoped.join(", "), filter_value));
    let mut tags = TagProcessor::new(content);
    if tags.next_tag(None) {
        tags.add_class(filter_id.as_bytes());
    }
    Ok(Some(tags.get_updated_html()))
}

/// WP_Duotone::output_block_styles (wp_enqueue_scripts, priority 9): the
/// block CSS joins the block-supports store.
pub fn output_block_styles<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let rules = std::mem::take(&mut ctx.theme_state().duotone.block_css);
    for (selector, value) in rules {
        crate::style_engine::store_rule(ctx, &selector, &[(b"filter".to_vec(), value)])?;
    }
    Ok(())
}

/// WP_Duotone::output_footer_assets (wp_footer, priority 10) for a block
/// theme: the SVG filter definitions.
pub fn output_footer_assets<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    let filters = std::mem::take(&mut ctx.theme_state().duotone.svg_filters);
    let mut out = Vec::new();
    for (id, colors) in &filters {
        out.extend(filter_svg(ctx, id, colors)?);
    }
    Ok(out)
}

/// wp_style_engine_get_stylesheet_from_css_rules() over
/// self::$block_css_declarations, for a classic theme's footer style. The
/// store is left for output_block_styles, which block themes run.
pub fn block_css_stylesheet<C: ThemeContext>(ctx: &mut C) -> Result<String, ThemeError> {
    let rules = ctx.theme_state().duotone.block_css.clone();
    let mut css = String::new();
    for (selector, value) in rules {
        let filtered = crate::style_engine::filter_declaration(ctx, b"filter", &value)?;
        if filtered.is_empty() {
            continue;
        }
        if filtered != [b"filter:".as_slice(), &value].concat() {
            return unsupported("duotone declaration changed by safecss");
        }
        css.push_str(&format!(
            "{selector}{{filter:{};}}",
            String::from_utf8_lossy(&value)
        ));
    }
    Ok(css)
}
