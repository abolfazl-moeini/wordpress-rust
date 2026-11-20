//! style-engine/class-wp-style-engine.php and style-engine.php: block style
//! parsing into classnames and declarations, and declaration compilation
//! through WP_Style_Engine_CSS_Declarations (sanitize_key, wp_strip_all_tags
//! and safecss_filter_attr).
use crate::{ThemeContext, ThemeError};
use wprs_hooks::apply_filters;
use wprs_php::{Key, Value, pcre};

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

#[derive(Clone, Copy)]
enum ValueFunc {
    Individual,
    UrlOrValue,
}

struct Definition {
    key: &'static str,
    default: Option<&'static str>,
    individual: Option<&'static str>,
    path: &'static [&'static str],
    css_vars: &'static [(&'static str, &'static str)],
    /// (classname, property key); None stands for `true`.
    classnames: &'static [(&'static str, Option<&'static str>)],
    value_func: Option<ValueFunc>,
}

const fn def(
    key: &'static str,
    default: Option<&'static str>,
    individual: Option<&'static str>,
    path: &'static [&'static str],
    css_vars: &'static [(&'static str, &'static str)],
    classnames: &'static [(&'static str, Option<&'static str>)],
    value_func: Option<ValueFunc>,
) -> Definition {
    Definition {
        key,
        default,
        individual,
        path,
        css_vars,
        classnames,
        value_func,
    }
}

const COLOR_VAR: &[(&str, &str)] = &[("color", "--wp--preset--color--$slug")];
const GRADIENT_VAR: &[(&str, &str)] = &[("gradient", "--wp--preset--gradient--$slug")];
const DIMENSION_VAR: &[(&str, &str)] = &[("dimension", "--wp--preset--dimension--$slug")];
const SPACING_VAR: &[(&str, &str)] = &[("spacing", "--wp--preset--spacing--$slug")];

/// WP_Style_Engine::BLOCK_STYLE_DEFINITIONS_METADATA, in source order.
const DEFINITIONS: &[(&str, &[Definition])] = &[
    (
        "background",
        &[
            def(
                "backgroundImage",
                Some("background-image"),
                None,
                &["background", "backgroundImage"],
                &[],
                &[],
                Some(ValueFunc::UrlOrValue),
            ),
            def(
                "backgroundPosition",
                Some("background-position"),
                None,
                &["background", "backgroundPosition"],
                &[],
                &[],
                None,
            ),
            def(
                "backgroundRepeat",
                Some("background-repeat"),
                None,
                &["background", "backgroundRepeat"],
                &[],
                &[],
                None,
            ),
            def(
                "backgroundSize",
                Some("background-size"),
                None,
                &["background", "backgroundSize"],
                &[],
                &[],
                None,
            ),
            def(
                "backgroundAttachment",
                Some("background-attachment"),
                None,
                &["background", "backgroundAttachment"],
                &[],
                &[],
                None,
            ),
            def(
                "gradient",
                Some("background-image"),
                None,
                &["background", "gradient"],
                GRADIENT_VAR,
                &[("has-background", None)],
                None,
            ),
        ],
    ),
    (
        "color",
        &[
            def(
                "text",
                Some("color"),
                None,
                &["color", "text"],
                COLOR_VAR,
                &[("has-text-color", None), ("has-$slug-color", Some("color"))],
                None,
            ),
            def(
                "background",
                Some("background-color"),
                None,
                &["color", "background"],
                COLOR_VAR,
                &[
                    ("has-background", None),
                    ("has-$slug-background-color", Some("color")),
                ],
                None,
            ),
            def(
                "gradient",
                Some("background"),
                None,
                &["color", "gradient"],
                GRADIENT_VAR,
                &[
                    ("has-background", None),
                    ("has-$slug-gradient-background", Some("gradient")),
                ],
                None,
            ),
        ],
    ),
    (
        "border",
        &[
            def(
                "color",
                Some("border-color"),
                Some("border-%s-color"),
                &["border", "color"],
                &[],
                &[
                    ("has-border-color", None),
                    ("has-$slug-border-color", Some("color")),
                ],
                None,
            ),
            def(
                "radius",
                Some("border-radius"),
                Some("border-%s-radius"),
                &["border", "radius"],
                &[("border-radius", "--wp--preset--border-radius--$slug")],
                &[],
                None,
            ),
            def(
                "style",
                Some("border-style"),
                Some("border-%s-style"),
                &["border", "style"],
                &[],
                &[],
                None,
            ),
            def(
                "width",
                Some("border-width"),
                Some("border-%s-width"),
                &["border", "width"],
                &[],
                &[],
                None,
            ),
            def(
                "top",
                None,
                None,
                &["border", "top"],
                COLOR_VAR,
                &[],
                Some(ValueFunc::Individual),
            ),
            def(
                "right",
                None,
                None,
                &["border", "right"],
                COLOR_VAR,
                &[],
                Some(ValueFunc::Individual),
            ),
            def(
                "bottom",
                None,
                None,
                &["border", "bottom"],
                COLOR_VAR,
                &[],
                Some(ValueFunc::Individual),
            ),
            def(
                "left",
                None,
                None,
                &["border", "left"],
                COLOR_VAR,
                &[],
                Some(ValueFunc::Individual),
            ),
        ],
    ),
    (
        "shadow",
        &[def(
            "shadow",
            Some("box-shadow"),
            None,
            &["shadow"],
            &[("shadow", "--wp--preset--shadow--$slug")],
            &[],
            None,
        )],
    ),
    (
        "dimensions",
        &[
            def(
                "aspectRatio",
                Some("aspect-ratio"),
                None,
                &["dimensions", "aspectRatio"],
                &[],
                &[("has-aspect-ratio", None)],
                None,
            ),
            def(
                "height",
                Some("height"),
                None,
                &["dimensions", "height"],
                DIMENSION_VAR,
                &[],
                None,
            ),
            def(
                "minHeight",
                Some("min-height"),
                None,
                &["dimensions", "minHeight"],
                DIMENSION_VAR,
                &[],
                None,
            ),
            def(
                "minWidth",
                Some("min-width"),
                None,
                &["dimensions", "minWidth"],
                DIMENSION_VAR,
                &[],
                None,
            ),
            def(
                "objectFit",
                Some("object-fit"),
                None,
                &["dimensions", "objectFit"],
                &[],
                &[],
                None,
            ),
            def(
                "width",
                Some("width"),
                None,
                &["dimensions", "width"],
                DIMENSION_VAR,
                &[],
                None,
            ),
        ],
    ),
    (
        "spacing",
        &[
            def(
                "padding",
                Some("padding"),
                Some("padding-%s"),
                &["spacing", "padding"],
                SPACING_VAR,
                &[],
                None,
            ),
            def(
                "margin",
                Some("margin"),
                Some("margin-%s"),
                &["spacing", "margin"],
                SPACING_VAR,
                &[],
                None,
            ),
        ],
    ),
    (
        "typography",
        &[
            def(
                "fontSize",
                Some("font-size"),
                None,
                &["typography", "fontSize"],
                &[("font-size", "--wp--preset--font-size--$slug")],
                &[("has-$slug-font-size", Some("font-size"))],
                None,
            ),
            def(
                "fontFamily",
                Some("font-family"),
                None,
                &["typography", "fontFamily"],
                &[("font-family", "--wp--preset--font-family--$slug")],
                &[("has-$slug-font-family", Some("font-family"))],
                None,
            ),
            def(
                "fontStyle",
                Some("font-style"),
                None,
                &["typography", "fontStyle"],
                &[],
                &[],
                None,
            ),
            def(
                "fontWeight",
                Some("font-weight"),
                None,
                &["typography", "fontWeight"],
                &[],
                &[],
                None,
            ),
            def(
                "lineHeight",
                Some("line-height"),
                None,
                &["typography", "lineHeight"],
                &[],
                &[],
                None,
            ),
            def(
                "textColumns",
                Some("column-count"),
                None,
                &["typography", "textColumns"],
                &[],
                &[],
                None,
            ),
            def(
                "textDecoration",
                Some("text-decoration"),
                None,
                &["typography", "textDecoration"],
                &[],
                &[],
                None,
            ),
            def(
                "textIndent",
                Some("text-indent"),
                None,
                &["typography", "textIndent"],
                &[],
                &[],
                None,
            ),
            def(
                "textTransform",
                Some("text-transform"),
                None,
                &["typography", "textTransform"],
                &[],
                &[],
                None,
            ),
            def(
                "letterSpacing",
                Some("letter-spacing"),
                None,
                &["typography", "letterSpacing"],
                &[],
                &[],
                None,
            ),
            def(
                "writingMode",
                Some("writing-mode"),
                None,
                &["typography", "writingMode"],
                &[],
                &[],
                None,
            ),
        ],
    ),
];

fn definition(group: &str, key: &str) -> Option<&'static Definition> {
    DEFINITIONS
        .iter()
        .find(|(name, _)| *name == group)
        .and_then(|(_, defs)| defs.iter().find(|def| def.key == key))
}

/// functions.php::_wp_array_get over a PHP value.
pub(crate) fn array_get<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = value;
    for segment in path {
        let Value::Array(array) = current else {
            return None;
        };
        current = array.get(&Key::from_bytes(segment.as_bytes().to_vec()))?;
    }
    Some(current)
}

fn empty(value: Option<&Value>) -> bool {
    !value.is_some_and(Value::to_bool)
}

/// WP_Style_Engine::is_valid_style_value.
fn is_valid(value: &Value) -> bool {
    matches!(value, Value::String(s) if s == b"0") || value.to_bool()
}

/// PHP string conversion for scalar style values.
pub(crate) fn php_string(value: &Value) -> Result<Vec<u8>, ThemeError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Null | Value::Bool(false) => Ok(Vec::new()),
        Value::Bool(true) => Ok(b"1".to_vec()),
        Value::Int(_) | Value::Float(_) => wprs_php::encode_stored(value)
            .map_err(|_| ThemeError::Unsupported("style value string conversion".into())),
        _ => unsupported("array to string conversion in style value"),
    }
}

/// functions.php::_wp_to_kebab_case.
pub(crate) fn kebab_case(input: &[u8]) -> Result<Vec<u8>, ThemeError> {
    if !input.is_ascii() {
        return unsupported("non-ASCII _wp_to_kebab_case input");
    }
    const LOWER: &str = r"a-z\xdf-\xf6\xf8-\xff";
    const NON_CHAR: &str = r"\x00-\x2f\x3a-\x40\x5b-\x60\x7b-\xbf";
    const PUNCTUATION: &str = r"\x{2000}-\x{206f}";
    const SPACE: &str = r" \t\x0b\f\xa0\x{feff}\n\r\x{2028}\x{2029}\x{1680}\x{180e}\x{2000}\x{2001}\x{2002}\x{2003}\x{2004}\x{2005}\x{2006}\x{2007}\x{2008}\x{2009}\x{200a}\x{202f}\x{205f}\x{3000}";
    const UPPER: &str = r"A-Z\xc0-\xd6\xd8-\xde";
    let break_range = format!("{NON_CHAR}{PUNCTUATION}{SPACE}");
    let rs_break = format!("[{break_range}]");
    let digits = r"\d+";
    let lower = format!("[{LOWER}]");
    let misc = format!("[^{break_range}{digits}{LOWER}{UPPER}]");
    let upper = format!("[{UPPER}]");
    let misc_lower = format!("(?:{lower}|{misc})");
    let misc_upper = format!("(?:{upper}|{misc})");
    let ord_lower = r"\d*(?:1st|2nd|3rd|(?![123])\dth)(?=\b|[A-Z_])";
    let ord_upper = r"\d*(?:1ST|2ND|3RD|(?![123])\dTH)(?=\b|[a-z_])";
    let regexp = format!(
        "/{}/u",
        [
            format!("{upper}?{lower}+(?={rs_break}|{upper}|$)"),
            format!("{misc_upper}+(?={rs_break}|{upper}{misc_lower}|$)"),
            format!("{upper}?{misc_lower}+"),
            format!("{upper}+"),
            ord_upper.to_string(),
            ord_lower.to_string(),
            digits.to_string(),
        ]
        .join("|")
    );
    let input: Vec<u8> = input.iter().copied().filter(|b| *b != b'\'').collect();
    let matches = pcre::preg_match_all(regexp.as_bytes(), &input)
        .map_err(|e| ThemeError::Unsupported(format!("_wp_to_kebab_case: {e}")))?;
    let words: Vec<&[u8]> = matches
        .iter()
        .filter_map(|groups| groups[0].map(|(s, e)| &input[s..e]))
        .collect();
    Ok(words.join(&b'-').to_ascii_lowercase())
}

/// WP_Style_Engine::get_slug_from_preset_value.
fn slug_from_preset(value: &Value, property_key: &str) -> Result<Vec<u8>, ThemeError> {
    let Value::String(value) = value else {
        return Ok(Vec::new());
    };
    let needle = format!("var:preset|{property_key}|");
    if !value
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
    {
        return Ok(Vec::new());
    }
    let index = value.iter().rposition(|b| *b == b'|').map_or(0, |i| i + 1);
    kebab_case(&value[index..])
}

/// WP_Style_Engine::get_css_var_value.
fn css_var_value(value: &Value, css_vars: &[(&str, &str)]) -> Result<Vec<u8>, ThemeError> {
    for (property_key, pattern) in css_vars {
        let slug = slug_from_preset(value, property_key)?;
        if is_valid(&Value::String(slug.clone())) {
            let var = pattern.replace("$slug", &String::from_utf8_lossy(&slug));
            return Ok(format!("var({var})").into_bytes());
        }
    }
    Ok(Vec::new())
}

fn contains_var(value: &Value) -> bool {
    matches!(value, Value::String(s) if s.windows(4).any(|w| w == b"var:"))
}

/// A sanitized (property, value) pair.
pub type Declaration = (Vec<u8>, Vec<u8>);

/// Declarations keyed by property, with PHP array_merge semantics.
#[derive(Debug, Default, Clone)]
pub struct Declarations(pub Vec<(Vec<u8>, Value)>);

impl Declarations {
    fn set(&mut self, property: Vec<u8>, value: Value) {
        if let Some((_, existing)) = self.0.iter_mut().find(|(p, _)| *p == property) {
            *existing = value;
        } else {
            self.0.push((property, value));
        }
    }
    fn get(&self, property: &[u8]) -> Option<&Value> {
        self.0.iter().find(|(p, _)| p == property).map(|(_, v)| v)
    }
}

#[derive(Debug, Default)]
pub struct Parsed {
    pub classnames: Vec<Vec<u8>>,
    pub declarations: Declarations,
}

/// WP_Style_Engine::parse_block_styles.
pub fn parse_block_styles(block_styles: &Value, convert_vars: bool) -> Result<Parsed, ThemeError> {
    let mut parsed = Parsed::default();
    if !matches!(block_styles, Value::Array(array) if !array.is_empty()) {
        return Ok(parsed);
    }
    for (group, definitions) in DEFINITIONS {
        if empty(array_get(block_styles, &[group])) {
            continue;
        }
        for definition in *definitions {
            let Some(style_value) = array_get(block_styles, definition.path) else {
                continue;
            };
            if !is_valid(style_value) {
                continue;
            }
            parsed
                .classnames
                .extend(classnames(style_value, definition)?);
            let declarations = css_declarations(style_value, definition, convert_vars)?;
            for (property, value) in declarations.0 {
                let value = if property == b"background-image"
                    && let Some(previous) = parsed.declarations.get(b"background-image")
                {
                    Value::String(
                        [php_string(&value)?, b", ".to_vec(), php_string(previous)?].concat(),
                    )
                } else {
                    value
                };
                parsed.declarations.set(property, value);
            }
        }
    }
    Ok(parsed)
}

/// WP_Style_Engine::get_classnames.
fn classnames(value: &Value, definition: &Definition) -> Result<Vec<Vec<u8>>, ThemeError> {
    if !value.to_bool() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (classname, property_key) in definition.classnames {
        let Some(property_key) = property_key else {
            out.push(classname.as_bytes().to_vec());
            continue;
        };
        let slug = slug_from_preset(value, property_key)?;
        if Value::String(slug.clone()).to_bool() {
            out.push(
                classname
                    .replace("$slug", &String::from_utf8_lossy(&slug))
                    .into_bytes(),
            );
        }
    }
    Ok(out)
}

/// WP_Style_Engine::get_css_declarations.
fn css_declarations(
    value: &Value,
    definition: &Definition,
    convert_vars: bool,
) -> Result<Declarations, ThemeError> {
    let mut out = Declarations::default();
    match definition.value_func {
        Some(ValueFunc::Individual) => {
            return individual_declarations(value, definition, convert_vars);
        }
        Some(ValueFunc::UrlOrValue) => {
            if !value.to_bool() {
                return Ok(out);
            }
            if let Some(default) = definition.default {
                if let Some(url) = array_get(value, &["url"]).filter(|url| url.to_bool()) {
                    let url = [b"url('".to_vec(), php_string(url)?, b"')".to_vec()].concat();
                    out.set(default.as_bytes().to_vec(), Value::String(url));
                } else if let Value::String(_) = value {
                    out.set(default.as_bytes().to_vec(), value.clone());
                }
            }
            return Ok(out);
        }
        None => {}
    }
    let default = definition.default.unwrap_or_default().as_bytes().to_vec();
    if contains_var(value) {
        if !convert_vars && !definition.css_vars.is_empty() {
            let css_var = css_var_value(value, definition.css_vars)?;
            if is_valid(&Value::String(css_var.clone())) {
                out.set(default, Value::String(css_var));
            }
        }
        return Ok(out);
    }
    if let Value::Array(values) = value {
        let Some(individual) = definition.individual else {
            return Ok(out);
        };
        for (key, item) in values.iter() {
            let mut item = item.clone();
            if contains_var(&item) && !convert_vars && !definition.css_vars.is_empty() {
                item = Value::String(css_var_value(&item, definition.css_vars)?);
            }
            let key = match key {
                Key::String(s) => s.clone(),
                Key::Int(i) => i.to_string().into_bytes(),
            };
            let property = individual
                .replace("%s", &String::from_utf8_lossy(&kebab_case(&key)?))
                .into_bytes();
            if !property.is_empty() && is_valid(&item) {
                out.set(property, item);
            }
        }
        return Ok(out);
    }
    out.set(default, value.clone());
    Ok(out)
}

/// WP_Style_Engine::get_individual_property_css_declarations.
fn individual_declarations(
    value: &Value,
    definition: &Definition,
    convert_vars: bool,
) -> Result<Declarations, ThemeError> {
    let mut out = Declarations::default();
    let Value::Array(values) = value else {
        return Ok(out);
    };
    if values.is_empty() {
        return Ok(out);
    }
    let group = definition.path[0];
    let side = definition.path[1];
    for (css_property, item) in values.iter() {
        if !item.to_bool() {
            continue;
        }
        let Key::String(css_property) = css_property else {
            continue;
        };
        let Some(style_definition) = definition_by_bytes(group, css_property) else {
            continue;
        };
        let Some(individual) = style_definition.individual else {
            continue;
        };
        let mut item = item.clone();
        if contains_var(&item) && !convert_vars && !definition.css_vars.is_empty() {
            item = Value::String(css_var_value(&item, definition.css_vars)?);
        }
        out.set(individual.replace("%s", side).into_bytes(), item);
    }
    Ok(out)
}

fn definition_by_bytes(group: &str, key: &[u8]) -> Option<&'static Definition> {
    std::str::from_utf8(key)
        .ok()
        .and_then(|key| definition(group, key))
}

/// formatting.php::sanitize_key.
pub(crate) fn sanitize_key<C: ThemeContext>(
    ctx: &mut C,
    key: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    let sanitized: Vec<u8> = key
        .to_ascii_lowercase()
        .into_iter()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        .collect();
    match apply_filters(
        ctx,
        "sanitize_key",
        Value::String(sanitized),
        &[Value::String(key.to_vec())],
    ) {
        Value::String(s) => Ok(s),
        _ => unsupported("non-string sanitize_key result"),
    }
}

/// WP_Style_Engine_CSS_Declarations::add_declarations: sanitized properties
/// with trimmed, non-empty string values.
pub fn declarations_object<C: ThemeContext>(
    ctx: &mut C,
    declarations: &Declarations,
) -> Result<Vec<Declaration>, ThemeError> {
    let mut out: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for (property, value) in &declarations.0 {
        let property = sanitize_key(ctx, property)?;
        if property.is_empty() || property == b"0" {
            continue;
        }
        let Value::String(value) = value else {
            continue;
        };
        let value = wprs_formatting::protocols::trim(value).to_vec();
        if value.is_empty() {
            continue;
        }
        if let Some((_, existing)) = out.iter_mut().find(|(p, _)| *p == property) {
            *existing = value;
        } else {
            out.push((property, value));
        }
    }
    Ok(out)
}

/// WP_Style_Engine_CSS_Declarations::filter_declaration (no spacer, no options).
pub fn filter_declaration<C: ThemeContext>(
    ctx: &mut C,
    property: &[u8],
    value: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    let filtered =
        wprs_formatting::text::strip_all_tags::<()>(&Value::String(value.to_vec()), true)
            .map_err(|_| ThemeError::Unsupported("wp_strip_all_tags in style engine".into()))?;
    if filtered.is_empty() {
        return Ok(Vec::new());
    }
    safecss(ctx, &[property, b":", &filtered].concat())
}

pub fn safecss<C: ThemeContext>(ctx: &mut C, css: &[u8]) -> Result<Vec<u8>, ThemeError> {
    wprs_formatting::css::safecss_filter_attr(ctx, css)
        .map_err(|error| ThemeError::Unsupported(error.to_string()))
}

/// WP_Style_Engine_CSS_Declarations::get_declarations_string (not prettified).
pub fn declarations_string<C: ThemeContext>(
    ctx: &mut C,
    declarations: &[(Vec<u8>, Vec<u8>)],
) -> Result<Vec<u8>, ThemeError> {
    let mut out = Vec::new();
    for (property, value) in declarations {
        let filtered = filter_declaration(ctx, property, value)?;
        if Value::String(filtered.clone()).to_bool() {
            out.extend(filtered);
            out.push(b';');
        }
    }
    while out.last().is_some_and(|b| b" \t\n\r\0\x0b".contains(b)) {
        out.pop();
    }
    Ok(out)
}

/// wp_style_engine_get_styles output.
#[derive(Debug, Default)]
pub struct Styles {
    pub css: Vec<u8>,
    pub classnames: Vec<u8>,
}

/// style-engine.php::wp_style_engine_get_styles. A selector with a context
/// stores the rule in the request's block-supports store.
pub fn get_styles<C: ThemeContext>(
    ctx: &mut C,
    block_styles: &Value,
    selector: Option<&str>,
    store: bool,
    convert_vars: bool,
) -> Result<Styles, ThemeError> {
    let parsed = parse_block_styles(block_styles, convert_vars)?;
    let mut out = Styles::default();
    if !parsed.declarations.0.is_empty() {
        let declarations = declarations_object(ctx, &parsed.declarations)?;
        out.css = match selector {
            Some(selector) if !selector.is_empty() && selector != "0" => {
                let body = declarations_string(ctx, &declarations)?;
                if body.is_empty() {
                    Vec::new()
                } else {
                    [selector.as_bytes(), b"{", &body, b"}"].concat()
                }
            }
            _ => declarations_string(ctx, &declarations)?,
        };
        if store && let Some(selector) = selector.filter(|s| !s.is_empty() && *s != "0") {
            store_rule(ctx, selector, &declarations)?;
        }
    }
    if !parsed.classnames.is_empty() {
        let mut unique: Vec<Vec<u8>> = Vec::new();
        for class in parsed.classnames {
            if !unique.contains(&class) {
                unique.push(class);
            }
        }
        out.classnames = unique.join(&b' ');
    }
    Ok(out)
}

/// WP_Style_Engine::store_css_rule in the block-supports context, for
/// declarations already passed through WP_Style_Engine_CSS_Declarations.
/// The request store prints `property:value;`, so every declaration must
/// survive filter_declaration unchanged.
pub fn store_rule<C: ThemeContext>(
    ctx: &mut C,
    selector: &str,
    declarations: &[Declaration],
) -> Result<(), ThemeError> {
    store_grouped_rule(ctx, selector, "", declarations)
}

/// store_rule with a `rules_group` (a nested @rule such as a media query).
pub fn store_grouped_rule<C: ThemeContext>(
    ctx: &mut C,
    selector: &str,
    rules_group: &str,
    declarations: &[Declaration],
) -> Result<(), ThemeError> {
    store_rule_with(ctx, selector, rules_group, declarations, false)
}

/// store_grouped_rule for declarations added with `'important' => true`:
/// filter_declaration appends ` !important` to each printed declaration.
pub fn store_important_rule<C: ThemeContext>(
    ctx: &mut C,
    selector: &str,
    rules_group: &str,
    declarations: &[Declaration],
) -> Result<(), ThemeError> {
    store_rule_with(ctx, selector, rules_group, declarations, true)
}

fn store_rule_with<C: ThemeContext>(
    ctx: &mut C,
    selector: &str,
    rules_group: &str,
    declarations: &[Declaration],
    important: bool,
) -> Result<(), ThemeError> {
    let mut stored = Vec::new();
    for (property, value) in declarations {
        let filtered = filter_declaration(ctx, property, value)?;
        // get_declarations_string skips declarations safecss removes.
        if filtered.is_empty() {
            continue;
        }
        if filtered != [property.as_slice(), b":", value].concat() {
            return unsupported("stored style declaration changed by safecss");
        }
        let value = String::from_utf8_lossy(value).into_owned();
        stored.push((
            String::from_utf8_lossy(property).into_owned(),
            if important {
                format!("{value} !important")
            } else {
                value
            },
        ));
    }
    if !stored.is_empty() {
        ctx.theme_state().layout_styles.add_grouped(
            selector.to_string(),
            rules_group.to_string(),
            stored,
        );
    }
    Ok(())
}

/// Raw (property, value) pairs as WP_Style_Engine_CSS_Declarations keeps them.
pub fn declarations_from(pairs: Vec<(&str, Value)>) -> Declarations {
    Declarations(
        pairs
            .into_iter()
            .map(|(property, value)| (property.as_bytes().to_vec(), value))
            .collect(),
    )
}
