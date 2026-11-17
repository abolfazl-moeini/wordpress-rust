//! kses.php::safecss_filter_attr, translated with its filters and the
//! recursive function-stripping test.
use crate::protocols::{self, ProtocolContext, ProtocolError};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value, pcre};

const SAFE_STYLE_CSS: &[&str] = &[
    "background",
    "background-color",
    "background-image",
    "background-position",
    "background-repeat",
    "background-size",
    "background-attachment",
    "background-blend-mode",
    "border",
    "border-radius",
    "border-width",
    "border-color",
    "border-style",
    "border-right",
    "border-right-color",
    "border-right-style",
    "border-right-width",
    "border-bottom",
    "border-bottom-color",
    "border-bottom-left-radius",
    "border-bottom-right-radius",
    "border-bottom-style",
    "border-bottom-width",
    "border-bottom-right-radius",
    "border-bottom-left-radius",
    "border-left",
    "border-left-color",
    "border-left-style",
    "border-left-width",
    "border-top",
    "border-top-color",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-top-style",
    "border-top-width",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-spacing",
    "border-collapse",
    "caption-side",
    "columns",
    "column-count",
    "column-fill",
    "column-gap",
    "column-rule",
    "column-span",
    "column-width",
    "display",
    "color",
    "filter",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-variant",
    "font-weight",
    "letter-spacing",
    "line-height",
    "text-align",
    "text-decoration",
    "text-indent",
    "text-transform",
    "white-space",
    "height",
    "min-height",
    "max-height",
    "width",
    "min-width",
    "max-width",
    "margin",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "margin-top",
    "margin-block-start",
    "margin-block-end",
    "margin-inline-start",
    "margin-inline-end",
    "padding",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "padding-top",
    "padding-block-start",
    "padding-block-end",
    "padding-inline-start",
    "padding-inline-end",
    "flex",
    "flex-basis",
    "flex-direction",
    "flex-flow",
    "flex-grow",
    "flex-shrink",
    "flex-wrap",
    "gap",
    "column-gap",
    "row-gap",
    "grid-template-columns",
    "grid-auto-columns",
    "grid-column-start",
    "grid-column-end",
    "grid-column",
    "grid-column-gap",
    "grid-template-rows",
    "grid-auto-rows",
    "grid-row-start",
    "grid-row-end",
    "grid-row",
    "grid-row-gap",
    "grid-gap",
    "justify-content",
    "justify-items",
    "justify-self",
    "align-content",
    "align-items",
    "align-self",
    "clear",
    "cursor",
    "direction",
    "float",
    "list-style-type",
    "object-fit",
    "object-position",
    "opacity",
    "overflow",
    "vertical-align",
    "writing-mode",
    "position",
    "top",
    "right",
    "bottom",
    "left",
    "z-index",
    "box-shadow",
    "aspect-ratio",
    "container-type",
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "color-interpolation",
    "color-interpolation-filters",
    "paint-order",
    "stop-color",
    "stop-opacity",
    "flood-color",
    "flood-opacity",
    "lighting-color",
    "marker",
    "marker-end",
    "marker-mid",
    "marker-start",
    "clip-path",
    "clip-rule",
    "mask",
    "mask-type",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "x",
    "y",
    "d",
    "alignment-baseline",
    "baseline-shift",
    "dominant-baseline",
    "glyph-orientation-horizontal",
    "glyph-orientation-vertical",
    "text-anchor",
    "unicode-bidi",
    "word-spacing",
    "font-size-adjust",
    "font-stretch",
    "color-rendering",
    "image-rendering",
    "shape-rendering",
    "text-rendering",
    "vector-effect",
    "transform",
    "transform-origin",
    "pointer-events",
    "visibility",
    // Custom CSS properties.
    "--*",
];

const URL_DATA_TYPES: &[&str] = &[
    "background",
    "background-image",
    "cursor",
    "filter",
    "list-style",
    "list-style-image",
    "clip-path",
    "fill",
    "marker",
    "marker-end",
    "marker-mid",
    "marker-start",
    "mask",
    "stroke",
];

const GRADIENT_DATA_TYPES: &[&str] = &["background", "background-image"];

const FUNCTIONS: &[u8] = b"/\\b(?:var|calc|min|max|minmax|clamp|repeat|matrix|matrix3d|perspective|rotate|rotate3d|rotateX|rotateY|rotateZ|scale|scale3d|scaleX|scaleY|scaleZ|skew|skewX|skewY|translate|translate3d|translateX|translateY|translateZ|circle|ellipse|inset|path|polygon|rect|shape|xywh)(\\((?:[^()]|(?1))*\\))/";

fn pcre_error(_: pcre::PcreError) -> ProtocolError {
    ProtocolError("safecss_filter_attr PCRE failure")
}

fn list(values: &[&str]) -> PhpArray {
    let mut array = PhpArray::new();
    for (index, value) in values.iter().enumerate() {
        array.insert(
            Key::Int(index as i64),
            Value::String(value.as_bytes().to_vec()),
        );
    }
    array
}

/// kses.php::safecss_filter_attr.
pub fn safecss_filter_attr<C: ProtocolContext>(
    ctx: &mut C,
    css: &[u8],
) -> Result<Vec<u8>, ProtocolError> {
    let css = protocols::no_null(css, true);
    let css: Vec<u8> = css
        .into_iter()
        .filter(|byte| !matches!(byte, b'\n' | b'\r' | b'\t'))
        .collect();
    let allowed_protocols = protocols::allowed_protocols(ctx)?;
    let css_array: Vec<Vec<u8>> = protocols::trim(&css)
        .split(|byte| *byte == b';')
        .map(<[u8]>::to_vec)
        .collect();
    let allowed = apply_filters(
        ctx,
        "safe_style_css",
        Value::Array(list(SAFE_STYLE_CSS)),
        &[],
    );
    let mut allowed_attr: Vec<Vec<u8>> = match allowed {
        Value::Array(values) => {
            let mut out = Vec::new();
            for (_, value) in values.iter() {
                match value {
                    Value::String(value) => out.push(value.clone()),
                    _ => return Err(ProtocolError("non-string safe_style_css entry")),
                }
            }
            out
        }
        Value::Null | Value::Bool(false) => Vec::new(),
        _ => return Err(ProtocolError("non-array safe_style_css result")),
    };
    if allowed_attr.is_empty() {
        return Ok(css);
    }
    let contains = |list: &[&str], name: &[u8]| list.iter().any(|item| item.as_bytes() == name);
    let mut out = Vec::new();
    for css_item in css_array {
        if css_item.is_empty() {
            continue;
        }
        let css_item = protocols::trim(&css_item).to_vec();
        let mut css_test_string = css_item.clone();
        let mut found = false;
        let mut url_attr = false;
        let mut gradient_attr = false;
        let mut is_custom_var = false;
        let mut value_part: &[u8] = b"";
        if let Some(colon) = css_item.iter().position(|byte| *byte == b':') {
            let selector = protocols::trim(&css_item[..colon]).to_vec();
            value_part = &css_item[colon + 1..];
            let has_wildcard = allowed_attr.iter().any(|item| item == b"--*");
            if has_wildcard
                && selector.len() > 2
                && selector.starts_with(b"--")
                && selector[2..]
                    .iter()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            {
                allowed_attr.push(selector.clone());
                is_custom_var = true;
            }
            if allowed_attr.iter().any(|item| item == &selector) {
                found = true;
                url_attr = contains(URL_DATA_TYPES, &selector);
                gradient_attr = contains(GRADIENT_DATA_TYPES, &selector);
            }
            if is_custom_var {
                let css_value = protocols::trim(value_part);
                url_attr = css_value.starts_with(b"url(");
                gradient_attr = css_value.windows(10).any(|window| window == b"-gradient(");
            }
        } else {
            found = true;
        }
        if found && url_attr {
            let matches =
                pcre::preg_match_all(b"/url\\([^)]+\\)/", value_part).map_err(pcre_error)?;
            for groups in matches {
                let Some((start, end)) = groups[0] else {
                    continue;
                };
                let url_match = &value_part[start..end];
                let pieces =
                    pcre::preg_match(b"/^url\\(\\s*(['\"]?)(.*)(\\g1)\\s*\\)$/", url_match)
                        .map_err(pcre_error)?;
                let inner = pieces
                    .as_ref()
                    .and_then(|groups| groups.get(2).copied().flatten())
                    .map(|(s, e)| &url_match[s..e])
                    .unwrap_or_default();
                if inner.is_empty() || inner == b"0" {
                    found = false;
                    break;
                }
                let url = protocols::trim(inner);
                if url.is_empty()
                    || url == b"0"
                    || protocols::bad_protocol(url, &allowed_protocols)? != url
                {
                    found = false;
                    break;
                }
                css_test_string = replace_all(&css_test_string, url_match, b"");
            }
        }
        if found && gradient_attr {
            let matches = pcre::preg_match_all(
                b"/(?:repeating-)?(?:linear|radial|conic)-gradient\\((?:[^()]|\\([^()]*\\))*\\)/",
                &css_test_string,
            )
            .map_err(pcre_error)?;
            let found_matches: Vec<Vec<u8>> = matches
                .iter()
                .filter_map(|groups| groups[0].map(|(s, e)| css_test_string[s..e].to_vec()))
                .collect();
            for gradient in found_matches {
                css_test_string = replace_all(&css_test_string, &gradient, b"");
            }
        }
        if found {
            let Ok((stripped, _)) = pcre::preg_replace(FUNCTIONS, b"", &css_test_string, None)
            else {
                continue;
            };
            let allow = pcre::preg_match(b"%[\\\\(&=}]|/\\*%", &stripped)
                .map_err(pcre_error)?
                .is_none();
            let allow = apply_filters(
                ctx,
                "safecss_filter_attr_allow_css",
                Value::Bool(allow),
                &[Value::String(stripped)],
            );
            if allow.to_bool() {
                if !out.is_empty() {
                    out.push(b';');
                }
                out.extend_from_slice(&css_item);
            }
        }
    }
    Ok(out)
}

/// PHP str_replace with a single non-empty search string.
fn replace_all(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut at = 0;
    while at < subject.len() {
        if subject[at..].starts_with(search) {
            out.extend_from_slice(replace);
            at += search.len();
        } else {
            out.push(subject[at]);
            at += 1;
        }
    }
    out
}
