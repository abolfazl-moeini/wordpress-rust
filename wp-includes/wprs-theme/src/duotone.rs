//! class-wp-duotone.php::render_duotone_support for blocks with a
//! `style.color.duotone` attribute: custom color pairs (an SVG filter in the
//! footer plus block-supports CSS) and plain CSS values such as `unset`.
//!
//! Preset references (`var:preset|duotone|…`) and global-styles block duotone
//! presets resolve through the merged settings' duotone presets. Non-hex
//! colors refuse.
use crate::{ThemeContext, ThemeError};
use wprs_html::tag_processor::TagProcessor;
use wprs_php::{Key, Value};

/// WP_Duotone's static request state.
#[derive(Debug, Default)]
pub struct DuotoneState {
    /// self::$block_css_declarations: (selector, filter value).
    block_css: Vec<(String, Vec<u8>)>,
    /// self::$used_svg_filter_data: filter id => colors, in insertion order.
    /// self::$used_svg_filter_data: the filter id and its colors (None for
    /// a CSS string, which get_filter_svg() cannot iterate).
    svg_filters: Vec<(String, Option<Vec<Vec<u8>>>)>,
    /// self::$used_global_styles_presets: filter id => (slug, colors).
    used_presets: Vec<(String, Preset)>,
    /// self::$global_styles_presets: filter id => preset, once computed.
    presets: Option<std::sync::Arc<Vec<(String, Preset)>>>,
}

/// A settings.color.duotone preset: its slug and colors (a CSS string or
/// a list of colors).
#[derive(Debug, Clone)]
struct Preset {
    slug: String,
    colors: PresetColors,
}

#[derive(Debug, Clone)]
enum PresetColors {
    Css(String),
    List(Vec<Vec<u8>>),
}

/// WP_Duotone::get_all_global_styles_presets: every settings.color.duotone
/// preset by origin, keyed by 'wp-duotone-' . _wp_to_kebab_case( slug ).
fn all_presets<C: ThemeContext>(
    ctx: &mut C,
) -> Result<std::sync::Arc<Vec<(String, Preset)>>, ThemeError> {
    if let Some(presets) = &ctx.theme_state().duotone.presets {
        return Ok(presets.clone());
    }
    let data = crate::global_styles::data(ctx)?;
    let mut presets: Vec<(String, Preset)> = Vec::new();
    if let Some(origins) = data["settings"]["color"]["duotone"].as_object() {
        for list in origins.values() {
            for preset in list.as_array().into_iter().flatten() {
                let Some(slug) = preset["slug"].as_str() else {
                    return unsupported("duotone presets without a string slug");
                };
                let colors = match &preset["colors"] {
                    serde_json::Value::String(css) => PresetColors::Css(css.clone()),
                    serde_json::Value::Array(list) => {
                        let mut colors = Vec::new();
                        for color in list {
                            match color.as_str() {
                                Some(color) => colors.push(color.as_bytes().to_vec()),
                                None => return unsupported("non-string duotone preset colors"),
                            }
                        }
                        PresetColors::List(colors)
                    }
                    _ => return unsupported("duotone presets without colors"),
                };
                let id = format!("wp-duotone-{}", crate::stylesheet::kebab_case(slug)?);
                let preset = Preset {
                    slug: slug.to_owned(),
                    colors,
                };
                match presets.iter_mut().find(|(key, _)| *key == id) {
                    Some(existing) => existing.1 = preset,
                    None => presets.push((id, preset)),
                }
            }
        }
    }
    let presets = std::sync::Arc::new(presets);
    ctx.theme_state().duotone.presets = Some(presets.clone());
    Ok(presets)
}

/// WP_Duotone::get_slug_from_attribute.
fn slug_from_attribute(attr: &[u8]) -> Result<Vec<u8>, ThemeError> {
    let groups = wprs_php::pcre::preg_match(
        br"/(?|var:preset\|duotone\|(\S+)|var\(--wp--preset--duotone--(\S+)\))/",
        attr,
    )
    .map_err(|e| ThemeError::Unsupported(format!("{e:?}")))?;
    Ok(groups
        .and_then(|groups| groups.get(1).copied().flatten())
        .map(|(start, end)| attr[start..end].to_vec())
        .unwrap_or_default())
}

/// WP_Duotone::enqueue_global_styles_preset. A filter id that is not a
/// registered preset is _doing_it_wrong() and enqueues nothing.
fn enqueue_global_styles_preset<C: ThemeContext>(
    ctx: &mut C,
    filter_id: &str,
    duotone_selector: &str,
    filter_value: Vec<u8>,
) -> Result<(), ThemeError> {
    let presets = all_presets(ctx)?;
    let Some((_, preset)) = presets.iter().find(|(id, _)| id == filter_id) else {
        let message =
            format!("The duotone id \"{filter_id}\" is not registered in theme.json settings");
        doing_it_wrong(ctx, message.into_bytes());
        return crate::classic::take_hook_error(ctx);
    };
    // A CSS string preset (`"colors": "unset"`) reaches get_filter_svg()
    // as a string: its foreach warns and yields no colors.
    let colors = match &preset.colors {
        PresetColors::List(colors) => Some(colors.clone()),
        PresetColors::Css(_) => None,
    };
    let state = &mut ctx.theme_state().duotone;
    match state
        .used_presets
        .iter_mut()
        .find(|(id, _)| id == filter_id)
    {
        Some(existing) => existing.1 = preset.clone(),
        None => state
            .used_presets
            .push((filter_id.to_owned(), preset.clone())),
    }
    enqueue_custom_filter(ctx, filter_id, duotone_selector, filter_value, colors);
    Ok(())
}

/// WP_Duotone::enqueue_custom_filter.
fn enqueue_custom_filter<C: ThemeContext>(
    ctx: &mut C,
    filter_id: &str,
    duotone_selector: &str,
    filter_value: Vec<u8>,
    colors: Option<Vec<Vec<u8>>>,
) {
    let state = &mut ctx.theme_state().duotone.svg_filters;
    match state.iter_mut().find(|(id, _)| id == filter_id) {
        Some(existing) => existing.1 = colors,
        None => state.push((filter_id.to_owned(), colors)),
    }
    enqueue_block_css(ctx, filter_id, duotone_selector, filter_value);
}

/// WP_Duotone::enqueue_block_css.
fn enqueue_block_css<C: ThemeContext>(
    ctx: &mut C,
    filter_id: &str,
    duotone_selector: &str,
    filter_value: Vec<u8>,
) {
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
}

/// functions.php::_doing_it_wrong with WP_DEBUG off (the served
/// configuration defines no WP_DEBUG): only the action runs.
fn doing_it_wrong<C: ThemeContext>(ctx: &mut C, message: Vec<u8>) {
    wprs_hooks::do_action(
        ctx,
        "doing_it_wrong_run",
        &[
            Value::String(b"WP_Duotone::enqueue_global_styles_preset".to_vec()),
            Value::String(message),
            Value::String(b"6.3.0".to_vec()),
        ],
    );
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
        None | Some(Value::Null) => None,
        Some(attr) => Some(attr.clone()),
    };
    // get_all_global_style_block_names() (cached, read only when the block
    // has no duotone attribute, the one case that uses it).
    let global_slug = match attr {
        Some(_) => None,
        None => crate::global_styles::duotone_block_names(ctx)?
            .iter()
            .find(|(block_name, _)| *block_name == name)
            .map(|(_, slug)| slug.clone()),
    };
    let filter_id = match (&attr, global_slug) {
        (None, None) => return Ok(Some(content.to_vec())),
        (Some(Value::String(css)), _) => {
            // is_preset(): the slug's filter id names a registered preset.
            let slug = slug_from_attribute(css)?;
            let preset_id = format!("wp-duotone-{}", String::from_utf8_lossy(&slug));
            let is_preset = all_presets(ctx)?.iter().any(|(id, _)| *id == preset_id);
            if is_preset {
                let value = format!(
                    "var(--wp--preset--duotone--{})",
                    String::from_utf8_lossy(&slug)
                );
                enqueue_global_styles_preset(
                    ctx,
                    &preset_id,
                    &duotone_selector,
                    value.into_bytes(),
                )?;
                preset_id
            } else {
                // $is_css: wp_unique_id( sanitize_key( $duotone_attr . '-' ) ).
                let key = crate::style_engine::sanitize_key(ctx, &[css.as_slice(), b"-"].concat())?;
                ctx.theme_state().unique_id += 1;
                let filter_id = format!(
                    "wp-duotone-{}{}",
                    String::from_utf8_lossy(&key),
                    ctx.theme_state().unique_id
                );
                enqueue_block_css(ctx, &filter_id, &duotone_selector, css.clone());
                filter_id
            }
        }
        (Some(Value::Array(colors)), _) => {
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
            let filter_id = format!(
                "wp-duotone-{}{}",
                String::from_utf8_lossy(&key),
                ctx.theme_state().unique_id
            );
            let url = format!("url(#{filter_id})").into_bytes();
            enqueue_custom_filter(ctx, &filter_id, &duotone_selector, url, Some(list));
            filter_id
        }
        (Some(_), _) => return unsupported("non-string, non-array duotone attributes"),
        (None, Some(slug)) => {
            let filter_id = format!("wp-duotone-{slug}");
            let value = format!("var(--wp--preset--duotone--{slug})").into_bytes();
            enqueue_global_styles_preset(ctx, &filter_id, &duotone_selector, value)?;
            filter_id
        }
    };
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
    // get_svg_definitions() builds every SVG before the echo, so the
    // warnings print first.
    let mut out = Vec::new();
    let mut svgs = Vec::new();
    for (id, colors) in &filters {
        let colors = match colors {
            Some(colors) => colors.as_slice(),
            None => {
                // class-wp-duotone.php line 676, display_errors on.
                let Some(root) = ctx.install_root() else {
                    return unsupported("the duotone foreach warning without ABSPATH");
                };
                out.extend_from_slice(b"<br />\n<b>Warning</b>:  foreach() argument must be of type array|object, string given in <b>");
                out.extend_from_slice(&root);
                out.extend_from_slice(
                    b"wp-includes/class-wp-duotone.php</b> on line <b>676</b><br />\n",
                );
                &[]
            }
        };
        svgs.extend(filter_svg(ctx, id, colors)?);
    }
    out.extend(svgs);
    Ok(out)
}

/// WP_Duotone::get_global_styles_presets( self::$used_global_styles_presets ):
/// the used presets' custom properties, or None when no preset was used
/// (output_global_styles adds it to `global-styles` at wp_enqueue_scripts
/// priority 11; a classic theme's output_footer_assets to its own style).
pub fn used_presets_css<C: ThemeContext>(ctx: &mut C) -> Option<String> {
    let used = &ctx.theme_state().duotone.used_presets;
    if used.is_empty() {
        return None;
    }
    let mut css = String::from(":root{");
    for (filter_id, preset) in used {
        let value = match &preset.colors {
            PresetColors::Css(css) => css.clone(),
            PresetColors::List(_) => format!("url(#{filter_id})"),
        };
        css.push_str(&format!("--wp--preset--duotone--{}:{value};", preset.slug));
    }
    css.push('}');
    Some(css)
}

/// The classic-theme stylesheet WP_Duotone::output_footer_assets builds with
/// wp_style_engine_get_stylesheet_from_css_rules( $block_css_declarations ).
pub fn block_stylesheet<C: ThemeContext>(ctx: &mut C) -> String {
    ctx.theme_state()
        .duotone
        .block_css
        .iter()
        .map(|(selector, value)| {
            format!("{selector}{{filter:{};}}", String::from_utf8_lossy(value))
        })
        .collect()
}

/// `WP_Duotone::get_filter_id_from_preset( $preset )`.
pub fn get_filter_id_from_preset(preset: &serde_json::Value) -> String {
    match preset.get("slug").and_then(serde_json::Value::as_str) {
        Some(slug) => format!("wp-duotone-{slug}"),
        None => String::new(),
    }
}

fn esc_attr_simple(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            _ => out.push(ch),
        }
    }
    out
}

/// `WP_Duotone::get_filter_svg_from_preset( $preset )` (pure, with SCRIPT_DEBUG off).
pub fn get_filter_svg_from_preset(preset: &serde_json::Value) -> Result<String, ThemeError> {
    let filter_id = get_filter_id_from_preset(preset);
    let colors = preset
        .get("colors")
        .and_then(serde_json::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut channels: [Vec<String>; 4] = Default::default();
    for color in colors {
        let Some(text) = color.as_str() else {
            return unsupported("duotone colors other than hex strings");
        };
        let Some(parsed) = parse_hex(text.as_bytes()) else {
            return unsupported("duotone colors other than hex strings");
        };
        for (list, value) in channels.iter_mut().zip(parsed) {
            list.push(value);
        }
    }
    let id = esc_attr_simple(&filter_id);
    let t0 = esc_attr_simple(&channels[0].join(" "));
    let t1 = esc_attr_simple(&channels[1].join(" "));
    let t2 = esc_attr_simple(&channels[2].join(" "));
    let t3 = esc_attr_simple(&channels[3].join(" "));
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 0 0\" width=\"0\" height=\"0\" focusable=\"false\" role=\"none\" style=\"visibility: hidden; position: absolute; left: -9999px; overflow: hidden;\" ><defs><filter id=\"{id}\"><feColorMatrix color-interpolation-filters=\"sRGB\" type=\"matrix\" values=\" .299 .587 .114 0 0 .299 .587 .114 0 0 .299 .587 .114 0 0 .299 .587 .114 0 0 \" /><feComponentTransfer color-interpolation-filters=\"sRGB\" ><feFuncR type=\"table\" tableValues=\"{t0}\" /><feFuncG type=\"table\" tableValues=\"{t1}\" /><feFuncB type=\"table\" tableValues=\"{t2}\" /><feFuncA type=\"table\" tableValues=\"{t3}\" /></feComponentTransfer><feComposite in2=\"SourceGraphic\" operator=\"in\" /></filter></defs></svg>"
    ))
}
