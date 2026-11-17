//! kses.php::safecss_filter_attr with its default `safe_style_css` list and the
//! `safecss_filter_attr_allow_css` filter. The PCRE expressions of the source are
//! translated into byte scanners that reproduce their (deterministic) matches.
use crate::protocols::{self, ProtocolContext, ProtocolError};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};

/// The default list passed to the `safe_style_css` filter, in source order.
pub const SAFE_STYLE_CSS: &[&str] = &[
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

const URL_DATA_TYPES: &[&[u8]] = &[
    b"background",
    b"background-image",
    b"cursor",
    b"filter",
    b"list-style",
    b"list-style-image",
    b"clip-path",
    b"fill",
    b"marker",
    b"marker-end",
    b"marker-mid",
    b"marker-start",
    b"mask",
    b"stroke",
];
const GRADIENT_DATA_TYPES: &[&[u8]] = &[b"background", b"background-image"];

/// Function names stripped (with balanced arguments) before the unsafe-byte test,
/// in the source alternation order.
const CSS_FUNCTIONS: &[&[u8]] = &[
    b"var",
    b"calc",
    b"min",
    b"max",
    b"minmax",
    b"clamp",
    b"repeat",
    b"matrix",
    b"matrix3d",
    b"perspective",
    b"rotate",
    b"rotate3d",
    b"rotateX",
    b"rotateY",
    b"rotateZ",
    b"scale",
    b"scale3d",
    b"scaleX",
    b"scaleY",
    b"scaleZ",
    b"skew",
    b"skewX",
    b"skewY",
    b"translate",
    b"translate3d",
    b"translateX",
    b"translateY",
    b"translateZ",
    b"circle",
    b"ellipse",
    b"inset",
    b"path",
    b"polygon",
    b"rect",
    b"shape",
    b"xywh",
];

/// Nesting beyond this is refused rather than guessing where PCRE's recursion
/// or JIT stack limit would make preg_replace return null.
const MAX_FUNCTION_DEPTH: usize = 1000;

fn default_list() -> PhpArray {
    let mut array = PhpArray::new();
    for (index, name) in SAFE_STYLE_CSS.iter().enumerate() {
        array.insert(
            Key::Int(index as i64),
            Value::String(name.as_bytes().to_vec()),
        );
    }
    array
}

/// in_array( $needle, $haystack, true ) for a string needle.
fn contains(list: &[Vec<u8>], needle: &[u8]) -> bool {
    list.iter().any(|item| item == needle)
}

fn split_first(bytes: &[u8], separator: u8) -> Option<(&[u8], &[u8])> {
    let at = bytes.iter().position(|b| *b == separator)?;
    Some((&bytes[..at], &bytes[at + 1..]))
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn str_replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    protocols::replace_all(subject, search, replace)
}

/// `/^--[a-zA-Z0-9-_]+$/` (newlines were already removed from the input).
fn custom_property(selector: &[u8]) -> bool {
    selector.len() > 2
        && selector.starts_with(b"--")
        && selector[2..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// preg_match_all( '/url\([^)]+\)/', $subject ).
fn url_matches(subject: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 <= subject.len() {
        if &subject[i..i + 4] == b"url(" {
            let body = i + 4;
            if let Some(close) = subject[body..].iter().position(|b| *b == b')')
                && close > 0
            {
                let end = body + close + 1;
                out.push(&subject[i..end]);
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// PCRE `\s` without UTF/UCP: space, \t, \n, \v, \f, \r.
fn pcre_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// Group 2 of `/^url\(\s*(['"]?)(.*)(\g1)\s*\)$/` applied to one url() match.
fn url_piece(url_match: &[u8]) -> Option<&[u8]> {
    let inner = url_match.strip_prefix(b"url(")?.strip_suffix(b")")?;
    // `.` never matches LF; `$` would allow one trailing LF, which cannot occur
    // because the url match ends with `)`.
    if inner.contains(&b'\n') {
        return None;
    }
    let start = inner
        .iter()
        .position(|b| !pcre_space(*b))
        .unwrap_or(inner.len());
    let rest = &inner[start..];
    if let Some(&quote) = rest.first()
        && matches!(quote, b'\'' | b'"')
    {
        // Greedy `.*`: the last closing quote followed only by whitespace.
        let body = &rest[1..];
        for end in (0..body.len()).rev() {
            if body[end] == quote && body[end + 1..].iter().all(|b| pcre_space(*b)) {
                return Some(&body[..end]);
            }
        }
    }
    // Empty quote branch: `.*` consumes everything, `\s*` matches nothing.
    Some(rest)
}

fn php_empty(bytes: &[u8]) -> bool {
    bytes.is_empty() || bytes == b"0"
}

/// Length of `(?:repeating-)?(?:linear|radial|conic)-gradient\((?:[^()]|\([^()]*\))*\)`
/// matched at the start of `subject`.
fn gradient_at(subject: &[u8]) -> Option<usize> {
    let mut i = 0;
    if subject.starts_with(b"repeating-") {
        i = 10;
    }
    let name = [b"linear".as_slice(), b"radial", b"conic"]
        .into_iter()
        .find(|name| subject[i..].starts_with(name))?;
    i += name.len();
    if !subject[i..].starts_with(b"-gradient(") {
        return None;
    }
    i += 10;
    loop {
        match subject.get(i)? {
            b')' => return Some(i + 1),
            b'(' => {
                let close = subject[i + 1..]
                    .iter()
                    .position(|b| matches!(b, b'(' | b')'))?;
                if subject[i + 1 + close] != b')' {
                    return None;
                }
                i += close + 2;
            }
            _ => i += 1,
        }
    }
}

/// preg_match_all of the gradient expression, leftmost non-overlapping matches.
fn gradient_matches(subject: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < subject.len() {
        if let Some(len) = gradient_at(&subject[i..]) {
            out.push(subject[i..i + len].to_vec());
            i += len;
        } else {
            i += 1;
        }
    }
    out
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Length of a balanced `\((?:[^()]|(?1))*\)` group starting at `subject[0]`.
fn balanced(subject: &[u8]) -> Result<Option<usize>, ProtocolError> {
    let mut depth = 0usize;
    for (i, b) in subject.iter().enumerate() {
        match b {
            b'(' => {
                depth += 1;
                if depth > MAX_FUNCTION_DEPTH {
                    return Err(ProtocolError(
                        "safecss_filter_attr PCRE recursion limit for deeply nested functions",
                    ));
                }
            }
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(Some(i + 1));
                }
            }
            _ => {}
        }
    }
    Ok(None)
}

/// preg_replace of `\b(?:var|calc|...)(\((?:[^()]|(?1))*\))` with ''.
fn strip_functions(subject: &[u8]) -> Result<Vec<u8>, ProtocolError> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        let boundary = word(subject[i]) && (i == 0 || !word(subject[i - 1]));
        if boundary {
            let mut matched = None;
            for name in CSS_FUNCTIONS {
                let open = i + name.len();
                if subject[i..].starts_with(name)
                    && subject.get(open) == Some(&b'(')
                    && let Some(len) = balanced(&subject[open..])?
                {
                    matched = Some(open + len);
                    break;
                }
            }
            if let Some(end) = matched {
                i = end;
                continue;
            }
        }
        out.push(subject[i]);
        i += 1;
    }
    Ok(out)
}

/// `%[\\\(&=}]|/\*%`
fn unsafe_css(test: &[u8]) -> bool {
    test.iter()
        .any(|b| matches!(b, b'\\' | b'(' | b'&' | b'=' | b'}'))
        || test.windows(2).any(|w| w == b"/*")
}

/// kses.php::safecss_filter_attr( $css ). The deprecated second argument is not
/// accepted; callers in core never pass it.
pub fn safecss_filter_attr<C: ProtocolContext>(
    ctx: &mut C,
    css: &[u8],
) -> Result<Vec<u8>, ProtocolError> {
    let css = protocols::no_null(css, true);
    let css: Vec<u8> = css
        .into_iter()
        .filter(|b| !matches!(b, b'\n' | b'\r' | b'\t'))
        .collect();
    let allowed_protocols = protocols::allowed_protocols(ctx)?;
    let css_array: Vec<Vec<u8>> = protocols::trim(&css)
        .split(|b| *b == b';')
        .map(<[u8]>::to_vec)
        .collect();
    let filtered = apply_filters(ctx, "safe_style_css", Value::Array(default_list()), &[]);
    if !filtered.to_bool() {
        return Ok(css);
    }
    let Value::Array(filtered) = filtered else {
        return Err(ProtocolError(
            "safe_style_css non-array in_array TypeError adapter",
        ));
    };
    // Only string entries can be strictly equal to a string selector.
    let mut allowed_attr: Vec<Vec<u8>> = filtered
        .iter()
        .filter_map(|(_, value)| match value {
            Value::String(bytes) => Some(bytes.clone()),
            _ => None,
        })
        .collect();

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
        let mut value: &[u8] = b"";

        match split_first(&css_item, b':') {
            None => found = true,
            Some((selector, rest)) => {
                value = rest;
                let selector = protocols::trim(selector);
                let mut is_custom_var = false;
                if contains(&allowed_attr, b"--*") && custom_property(selector) {
                    allowed_attr.push(selector.to_vec());
                    is_custom_var = true;
                }
                if contains(&allowed_attr, selector) {
                    found = true;
                    url_attr = URL_DATA_TYPES.contains(&selector);
                    gradient_attr = GRADIENT_DATA_TYPES.contains(&selector);
                }
                if is_custom_var {
                    let css_value = protocols::trim(rest);
                    url_attr = css_value.starts_with(b"url(");
                    gradient_attr = find(css_value, b"-gradient(").is_some();
                }
            }
        }

        if found && url_attr {
            for url_match in url_matches(value) {
                let piece = url_piece(url_match);
                let Some(piece) = piece.filter(|p| !php_empty(p)) else {
                    found = false;
                    break;
                };
                let url = protocols::trim(piece);
                if php_empty(url) || protocols::bad_protocol(url, &allowed_protocols)? != url {
                    found = false;
                    break;
                }
                css_test_string = str_replace(&css_test_string, url_match, b"");
            }
        }

        if found && gradient_attr {
            for gradient in gradient_matches(&css_test_string) {
                css_test_string = str_replace(&css_test_string, &gradient, b"");
            }
        }

        if found {
            let css_test_string = strip_functions(&css_test_string)?;
            let allow_css = !unsafe_css(&css_test_string);
            let allow_css = apply_filters(
                ctx,
                "safecss_filter_attr_allow_css",
                Value::Bool(allow_css),
                &[Value::String(css_test_string)],
            );
            if allow_css.to_bool() {
                if !out.is_empty() {
                    out.push(b';');
                }
                out.extend(&css_item);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocols::ProtocolState;
    use wprs_hooks::{HookContext, Hooks};

    #[derive(Default)]
    struct Context {
        hooks: Hooks<Self>,
        protocols: ProtocolState,
    }
    impl HookContext for Context {
        fn hooks(&mut self) -> &mut Hooks<Self> {
            &mut self.hooks
        }
    }
    impl ProtocolContext for Context {
        fn protocol_state(&mut self) -> &mut ProtocolState {
            &mut self.protocols
        }
    }

    /// Expected values produced by the pinned kses.php under PHP 8.3 with
    /// identity filters and the default protocol list.
    #[test]
    fn matches_pinned_php() {
        let cases: &[(&[u8], &[u8])] = &[
            (
                b"height:clamp(15vw, 30vh, 400px)",
                b"height:clamp(15vw, 30vh, 400px)",
            ),
            (b"width:100%", b"width:100%"),
            (b"object-fit:cover", b"object-fit:cover"),
            (b"aspect-ratio:16/9", b"aspect-ratio:16/9"),
            (b"", b""),
            (b" ; ;color:red", b"color:red"),
            (
                b"color: red;\n background:url('http://x/a.png') no-repeat;",
                b"color: red;background:url('http://x/a.png') no-repeat",
            ),
            (b"background-image:url(javascript:alert(1))", b""),
            (
                b"background:linear-gradient(red, rgb(0,0,0)) , url(\"https://a/b\")",
                b"background:linear-gradient(red, rgb(0,0,0)) , url(\"https://a/b\")",
            ),
            (b"--foo: url(http://x)", b"--foo: url(http://x)"),
            (b"--foo:calc(1px + var(--b))", b"--foo:calc(1px + var(--b))"),
            (b"color:expression(alert(1))", b""),
            (b"margin:0;foo:bar;padding: 1px", b"margin:0;padding: 1px"),
            (b"width:calc((1px)", b""),
            (b"color", b"color"),
            (
                b"background-image: repeating-radial-gradient(a,b)",
                b"background-image: repeating-radial-gradient(a,b)",
            ),
            (
                b"grid-template-columns:repeat(2, minmax(0, 1fr))",
                b"grid-template-columns:repeat(2, minmax(0, 1fr))",
            ),
            (b"color:red/*x*/", b""),
            (
                b"background-color: var(--wp--preset--color--contrast)",
                b"background-color: var(--wp--preset--color--contrast)",
            ),
            (b"\\0color:red", b"color:red"),
            (b"background:url()", b""),
            (b"background:url( \"a b\" )x", b"background:url( \"a b\" )x"),
        ];
        for (input, expected) in cases {
            let mut ctx = Context::default();
            assert_eq!(
                safecss_filter_attr(&mut ctx, input).unwrap(),
                expected.to_vec(),
                "{}",
                String::from_utf8_lossy(input)
            );
        }
    }

    #[test]
    fn scanners_match_pcre() {
        assert_eq!(
            url_matches(b" url(a) url() url(b)x"),
            vec![b"url(a)".as_slice(), b"url(b)"]
        );
        assert_eq!(url_piece(b"url( 'a' )"), Some(b"a".as_slice()));
        assert_eq!(url_piece(b"url(\"a\" b\")"), Some(b"a\" b".as_slice()));
        assert_eq!(url_piece(b"url('a)"), Some(b"'a".as_slice()));
        assert_eq!(
            gradient_matches(b"repeating-linear-gradient(red, rgb(0,0,0)) x"),
            vec![b"repeating-linear-gradient(red, rgb(0,0,0))".to_vec()]
        );
        assert!(gradient_matches(b"linear-gradient(a(b(c)))").is_empty());
        assert_eq!(
            strip_functions(b"calc(1px + var(--a)) avar(x) minmax(1px,2px)").unwrap(),
            b" avar(x) ".to_vec()
        );
        assert_eq!(
            strip_functions(b"calc((1px)").unwrap(),
            b"calc((1px)".to_vec()
        );
    }
}
