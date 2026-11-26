//! Ports of pure helpers of the core block render files:
//! - `blocks/search.php`: the class/style helpers
//! - `blocks/social-link.php`: colours, icon, name and the services table
//! - `blocks/home-link.php`, `blocks/navigation-link.php`: `*_build_css_colors`
//! - `blocks/gallery.php`: `block_core_gallery_get_column_gap_value`, `..._data_id_backcompatibility`
//! - `blocks/page-list.php`: `block_core_page_list_get_submenu_visibility`, `..._nest_pages`

use wprs_formatting::escaping::{EscapeContext, esc_attr_value};
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::functions_php::_wp_to_kebab_case;
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn s(v: &str) -> Value {
    Value::String(v.as_bytes().to_vec())
}

fn php_empty(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.is_empty(),
        other => !other.to_bool(),
    }
}

/// `$value[ $a ][ $b ]...` as `isset()` reads it: `None` when any step is missing or null.
fn get<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = v;
    for step in path {
        let Value::Array(a) = current else {
            return None;
        };
        current = a.get(&key(step))?;
    }
    (*current != Value::Null).then_some(current)
}

fn not_empty(v: &Value, path: &[&str]) -> bool {
    get(v, path).is_some_and(|x| !php_empty(x))
}

fn text(v: &Value, path: &[&str]) -> Vec<u8> {
    get(v, path).map_or_else(Vec::new, Value::to_string_bytes)
}

fn has_key(v: &Value, name: &str) -> bool {
    matches!(v, Value::Array(a) if a.get(&key(name)).is_some())
}

fn field(v: &Value, name: &str) -> Value {
    match v {
        Value::Array(a) => a.get(&key(name)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn join(parts: &[Vec<u8>], sep: &[u8]) -> Vec<u8> {
    parts.join(sep)
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn esc<C: EscapeContext>(ctx: &mut C, v: &Value) -> Vec<u8> {
    esc_attr_value(ctx, v.clone())
        .map(|x| x.to_string_bytes())
        .unwrap_or_default()
}

// ---- search.php ----------------------------------------------------------

/// `get_border_color_classes_for_block_core_search( $attributes )`
pub fn get_border_color_classes_for_block_core_search<C: EscapeContext>(
    ctx: &mut C,
    attributes: &Value,
) -> Vec<u8> {
    let mut classes: Vec<Vec<u8>> = Vec::new();
    let custom = not_empty(attributes, &["style", "border", "color"]);
    let named = not_empty(attributes, &["borderColor"]);
    if custom || named {
        classes.push(b"has-border-color".to_vec());
    }
    if named {
        let color = esc(ctx, &field(attributes, "borderColor"));
        classes.push(cat(&[b"has-", &color, b"-border-color"]));
    }
    join(&classes, b" ")
}

/// `get_color_classes_for_block_core_search( $attributes )`
pub fn get_color_classes_for_block_core_search(attributes: &Value) -> Vec<u8> {
    let mut classes: Vec<Vec<u8>> = Vec::new();
    let named_text = not_empty(attributes, &["textColor"]);
    let custom_text = not_empty(attributes, &["style", "color", "text"]);
    if named_text {
        classes.push(cat(&[
            b"has-text-color has-",
            &text(attributes, &["textColor"]),
            b"-color",
        ]));
    } else if custom_text {
        classes.push(b"has-text-color".to_vec());
    }
    let named_bg = not_empty(attributes, &["backgroundColor"]);
    let custom_bg = not_empty(attributes, &["style", "color", "background"]);
    let named_gradient = not_empty(attributes, &["gradient"]);
    let custom_gradient = not_empty(attributes, &["style", "color", "gradient"]);
    if named_bg || custom_bg || named_gradient || custom_gradient {
        classes.push(b"has-background".to_vec());
    }
    if named_bg {
        classes.push(cat(&[
            b"has-",
            &text(attributes, &["backgroundColor"]),
            b"-background-color",
        ]));
    }
    if named_gradient {
        classes.push(cat(&[
            b"has-",
            &text(attributes, &["gradient"]),
            b"-gradient-background",
        ]));
    }
    join(&classes, b" ")
}

/// `get_typography_classes_for_block_core_search( $attributes )`
pub fn get_typography_classes_for_block_core_search<C: EscapeContext>(
    ctx: &mut C,
    attributes: &Value,
) -> Vec<u8> {
    let mut classes: Vec<Vec<u8>> = Vec::new();
    if not_empty(attributes, &["fontSize"]) {
        let size = esc(ctx, &field(attributes, "fontSize"));
        classes.push(cat(&[b"has-", &size, b"-font-size"]));
    }
    if not_empty(attributes, &["fontFamily"]) {
        let family = esc(ctx, &field(attributes, "fontFamily"));
        classes.push(cat(&[b"has-", &family, b"-font-family"]));
    }
    join(&classes, b" ")
}

/// The three style lists `apply_block_core_search_border_style()` appends to.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SearchStyles {
    pub wrapper: Vec<Vec<u8>>,
    pub button: Vec<Vec<u8>>,
    pub input: Vec<Vec<u8>>,
}

/// `apply_block_core_search_border_style( $attributes, $property, $side, &$wrapper_styles, &$button_styles, &$input_styles )`
pub fn apply_block_core_search_border_style<C: EscapeContext>(
    ctx: &mut C,
    attributes: &Value,
    property: &str,
    side: Option<&str>,
    styles: &mut SearchStyles,
) {
    let inside = get(attributes, &["buttonPosition"])
        .is_some_and(|v| v.to_string_bytes() == b"button-inside" && matches!(v, Value::String(_)));
    let mut path = vec!["style", "border"];
    if let Some(side) = side
        && !side.is_empty()
    {
        path.push(side);
    }
    path.push(property);
    // _wp_array_get( $attributes, $path, false ): a null leaf is a miss as well.
    let Some(value) = get(attributes, &path).cloned() else {
        return;
    };
    if php_empty(&value) {
        return;
    }
    let mut value_bytes = value.to_string_bytes();
    if property == "color" && side.is_some_and(|x| !x.is_empty()) {
        let needle = b"var:preset|color|";
        if value_bytes.windows(needle.len()).any(|w| w == needle) {
            let at = value_bytes
                .iter()
                .rposition(|b| *b == b'|')
                .map_or(0, |i| i + 1);
            let named = &value_bytes[at..];
            value_bytes = cat(&[b"var(--wp--preset--color--", named, b")"]);
        }
    }
    let suffix = match side {
        Some(side) if !side.is_empty() => format!("{side}-{property}"),
        _ => property.to_string(),
    };
    let escaped = esc(ctx, &Value::String(value_bytes));
    let declaration = cat(&[format!("border-{suffix}: ").as_bytes(), &escaped, b";"]);
    if inside {
        styles.wrapper.push(declaration);
    } else {
        styles.button.push(declaration.clone());
        styles.input.push(declaration);
    }
}

/// `apply_block_core_search_border_styles( $attributes, $property, &$wrapper_styles, &$button_styles, &$input_styles )`
pub fn apply_block_core_search_border_styles<C: EscapeContext>(
    ctx: &mut C,
    attributes: &Value,
    property: &str,
    styles: &mut SearchStyles,
) {
    for side in [
        None,
        Some("top"),
        Some("right"),
        Some("bottom"),
        Some("left"),
    ] {
        apply_block_core_search_border_style(ctx, attributes, property, side, styles);
    }
}

// ---- social-link.php -------------------------------------------------------

/// `block_core_social_link_get_color_classes( $context )`
pub fn block_core_social_link_get_color_classes(context: &Value) -> Vec<u8> {
    let mut classes: Vec<Vec<u8>> = Vec::new();
    if has_key(context, "iconColor") {
        classes.push(cat(&[
            b"has-",
            &field(context, "iconColor").to_string_bytes(),
            b"-color",
        ]));
    }
    if has_key(context, "iconBackgroundColor") {
        classes.push(cat(&[
            b"has-",
            &field(context, "iconBackgroundColor").to_string_bytes(),
            b"-background-color",
        ]));
    }
    cat(&[b" ", &join(&classes, b" ")])
}

/// `block_core_social_link_get_color_styles( $context )`
pub fn block_core_social_link_get_color_styles(context: &Value) -> Vec<u8> {
    let mut styles: Vec<Vec<u8>> = Vec::new();
    if has_key(context, "iconColorValue") {
        styles.push(cat(&[
            b"color:",
            &field(context, "iconColorValue").to_string_bytes(),
            b";",
        ]));
    }
    if has_key(context, "iconBackgroundColorValue") {
        styles.push(cat(&[
            b"background-color:",
            &field(context, "iconBackgroundColorValue").to_string_bytes(),
            b";",
        ]));
    }
    join(&styles, b"")
}

fn services_table() -> PhpArray {
    let parsed: serde_json::Value = serde_json::from_str(include_str!(
        "../wp-includes/wprs-theme/src/social_services.json"
    ))
    .expect("pinned social services");
    match Value::from_json(parsed) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

/// `block_core_social_link_services( $service = '', $field = '' )`
pub fn block_core_social_link_services<C: HookContext>(
    ctx: &mut C,
    service: &[u8],
    field_name: &[u8],
) -> Value {
    let data = apply_filters(
        ctx,
        "block_core_social_link_get_services",
        Value::Array(services_table()),
        &[],
    );
    let service_key = Key::from_bytes(service.to_vec());
    let entry = match &data {
        Value::Array(a) if !service.is_empty() && service != b"0" => a.get(&service_key).cloned(),
        _ => None,
    };
    let field_ok = !field_name.is_empty() && field_name != b"0";
    if let Some(entry) = entry {
        if field_ok && (field_name == b"icon" || field_name == b"name") {
            return field(&entry, &String::from_utf8_lossy(field_name));
        }
        return entry;
    }
    data
}

fn service_field<C: HookContext>(ctx: &mut C, service: &[u8], name: &str) -> Value {
    let services = block_core_social_link_services(ctx, b"", b"");
    let Value::Array(a) = &services else {
        return Value::Null;
    };
    if let Some(entry) = a.get(&Key::from_bytes(service.to_vec()))
        && let Some(v) = get(entry, &[name])
    {
        return v.clone();
    }
    a.get(&key("share")).map_or(Value::Null, |e| field(e, name))
}

/// `block_core_social_link_get_icon( $service )`
pub fn block_core_social_link_get_icon<C: HookContext>(ctx: &mut C, service: &[u8]) -> Value {
    service_field(ctx, service, "icon")
}

/// `block_core_social_link_get_name( $service )`
pub fn block_core_social_link_get_name<C: HookContext>(ctx: &mut C, service: &[u8]) -> Value {
    service_field(ctx, service, "name")
}

// ---- css colours -------------------------------------------------------------

/// The `array( 'css_classes' => ..., 'inline_styles' => ... )` of the navigation colour helpers.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CssColors {
    pub css_classes: Vec<Vec<u8>>,
    pub inline_styles: Vec<u8>,
}

/// `block_core_home_link_build_css_colors( $context )`
pub fn block_core_home_link_build_css_colors(context: &Value) -> CssColors {
    let mut colors = CssColors::default();
    let named_text = has_key(context, "textColor");
    let custom_text = get(context, &["style", "color", "text"]).is_some();
    if custom_text || named_text {
        colors.css_classes.push(b"has-text-color".to_vec());
    }
    if named_text {
        colors
            .css_classes
            .push(cat(&[b"has-", &text(context, &["textColor"]), b"-color"]));
    } else if custom_text {
        colors.inline_styles.extend(cat(&[
            b"color: ",
            &text(context, &["style", "color", "text"]),
            b";",
        ]));
    }
    let named_bg = has_key(context, "backgroundColor");
    let custom_bg = get(context, &["style", "color", "background"]).is_some();
    if custom_bg || named_bg {
        colors.css_classes.push(b"has-background".to_vec());
    }
    if named_bg {
        colors.css_classes.push(cat(&[
            b"has-",
            &text(context, &["backgroundColor"]),
            b"-background-color",
        ]));
    } else if custom_bg {
        colors.inline_styles.extend(cat(&[
            b"background-color: ",
            &text(context, &["style", "color", "background"]),
            b";",
        ]));
    }
    colors
}

/// `block_core_navigation_link_build_css_colors( $context, $attributes, $is_sub_menu = false )`
pub fn block_core_navigation_link_build_css_colors(
    context: &Value,
    is_sub_menu: bool,
) -> CssColors {
    let mut colors = CssColors::default();
    let mut named_text: Option<Value> = None;
    let mut custom_text: Option<Value> = None;
    if is_sub_menu && has_key(context, "customOverlayTextColor") {
        custom_text = Some(field(context, "customOverlayTextColor"));
    } else if is_sub_menu && has_key(context, "overlayTextColor") {
        named_text = Some(field(context, "overlayTextColor"));
    } else if has_key(context, "customTextColor") {
        custom_text = Some(field(context, "customTextColor"));
    } else if has_key(context, "textColor") {
        named_text = Some(field(context, "textColor"));
    } else if let Some(v) = get(context, &["style", "color", "text"]) {
        custom_text = Some(v.clone());
    }
    // is_null() checks: an array_key_exists() key holding null counts as null.
    let named_text = named_text.filter(|v| *v != Value::Null);
    let custom_text = custom_text.filter(|v| *v != Value::Null);
    if let Some(named) = named_text {
        colors.css_classes.push(b"has-text-color".to_vec());
        colors
            .css_classes
            .push(cat(&[b"has-", &named.to_string_bytes(), b"-color"]));
    } else if let Some(custom) = custom_text {
        colors.css_classes.push(b"has-text-color".to_vec());
        colors
            .inline_styles
            .extend(cat(&[b"color: ", &custom.to_string_bytes(), b";"]));
    }
    let mut named_bg: Option<Value> = None;
    let mut custom_bg: Option<Value> = None;
    if is_sub_menu && has_key(context, "customOverlayBackgroundColor") {
        custom_bg = Some(field(context, "customOverlayBackgroundColor"));
    } else if is_sub_menu && has_key(context, "overlayBackgroundColor") {
        named_bg = Some(field(context, "overlayBackgroundColor"));
    } else if has_key(context, "customBackgroundColor") {
        custom_bg = Some(field(context, "customBackgroundColor"));
    } else if has_key(context, "backgroundColor") {
        named_bg = Some(field(context, "backgroundColor"));
    } else if let Some(v) = get(context, &["style", "color", "background"]) {
        custom_bg = Some(v.clone());
    }
    let named_bg = named_bg.filter(|v| *v != Value::Null);
    let custom_bg = custom_bg.filter(|v| *v != Value::Null);
    if let Some(named) = named_bg {
        colors.css_classes.push(b"has-background".to_vec());
        colors.css_classes.push(cat(&[
            b"has-",
            &named.to_string_bytes(),
            b"-background-color",
        ]));
    } else if let Some(custom) = custom_bg {
        colors.css_classes.push(b"has-background".to_vec());
        colors.inline_styles.extend(cat(&[
            b"background-color: ",
            &custom.to_string_bytes(),
            b";",
        ]));
    }
    colors
}

// ---- gallery.php --------------------------------------------------------------

/// `block_core_gallery_get_column_gap_value( $gap, $fallback_gap )`
pub fn block_core_gallery_get_column_gap_value(gap: &Value, fallback_gap: &Value) -> Value {
    let mut gap = gap.clone();
    if let Value::Array(a) = &gap {
        gap = a
            .get(&key("left"))
            .filter(|v| **v != Value::Null)
            .cloned()
            .unwrap_or_else(|| fallback_gap.clone());
    }
    let mut gap_string: Option<Vec<u8>> = match &gap {
        Value::String(b) => Some(b.clone()),
        _ => Some(Vec::new()),
    };
    // $gap && preg_match( '%[\\\(&=}]|/\*%', $gap ) ? null : $gap
    if let Some(g) = &gap_string
        && !g.is_empty()
        && g.as_slice() != b"0"
        && (g
            .iter()
            .any(|b| matches!(b, b'\\' | b'(' | b'&' | b'=' | b'}'))
            || g.windows(2).any(|w| w == b"/*"))
    {
        gap_string = None;
    }
    if let Some(g) = &gap_string {
        let needle = b"var:preset|spacing|";
        if g.windows(needle.len()).any(|w| w == needle) {
            let at = g.iter().rposition(|b| *b == b'|').map_or(0, |i| i + 1);
            let slug = _wp_to_kebab_case(&g[at..]).unwrap_or_default();
            gap_string = Some(cat(&[b"var(--wp--preset--spacing--", &slug, b")"]));
        }
    }
    let column = match gap_string {
        Some(g) if !g.is_empty() => Value::String(g),
        _ => fallback_gap.clone(),
    };
    if column == s("0") { s("0px") } else { column }
}

/// `block_core_gallery_data_id_backcompatibility( $parsed_block )`
pub fn block_core_gallery_data_id_backcompatibility<C: EscapeContext>(
    ctx: &mut C,
    parsed_block: &Value,
) -> Value {
    if field(parsed_block, "blockName") != s("core/gallery") {
        return parsed_block.clone();
    }
    let Value::Array(block) = parsed_block else {
        return parsed_block.clone();
    };
    let mut block = block.clone();
    let Some(Value::Array(inner)) = block.get(&key("innerBlocks")).cloned() else {
        return Value::Array(block);
    };
    let mut inner = inner;
    let keys: Vec<Key> = inner.iter().map(|(k, _)| k.clone()).collect();
    for k in keys {
        let Some(inner_block) = inner.get(&k).cloned() else {
            continue;
        };
        if field(&inner_block, "blockName") != s("core/image") {
            continue;
        }
        if get(&inner_block, &["attrs", "data-id"]).is_none()
            && let Some(id) = get(&inner_block, &["attrs", "id"])
        {
            let escaped = esc(ctx, id);
            let Value::Array(mut updated) = inner_block.clone() else {
                continue;
            };
            let mut attrs = match updated.get(&key("attrs")) {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            attrs.insert(key("data-id"), Value::String(escaped));
            updated.insert(key("attrs"), Value::Array(attrs));
            inner.insert(k.clone(), Value::Array(updated));
        }
    }
    block.insert(key("innerBlocks"), Value::Array(inner));
    Value::Array(block)
}

// ---- page-list.php --------------------------------------------------------------

/// `block_core_page_list_get_submenu_visibility( $context )`
pub fn block_core_page_list_get_submenu_visibility(context: &Value) -> Value {
    let deprecated = get(context, &["openSubmenusOnClick"]);
    if let Some(v) = deprecated {
        return s(if php_empty(v) { "hover" } else { "click" });
    }
    get(context, &["submenuVisibility"])
        .cloned()
        .unwrap_or_else(|| s("hover"))
}

/// `block_core_page_list_nest_pages( $current_level, $children )`: `Null` for `return;`.
pub fn block_core_page_list_nest_pages(current_level: &Value, children: &Value) -> Value {
    if php_empty(current_level) {
        return Value::Null;
    }
    let Value::Array(level) = current_level else {
        return Value::Null;
    };
    let mut level = level.clone();
    let keys: Vec<Key> = level.iter().map(|(k, _)| k.clone()).collect();
    for k in keys {
        let child = match children {
            Value::Array(c) => c.get(&k).filter(|v| **v != Value::Null).cloned(),
            _ => None,
        };
        if let Some(child) = child
            && let Some(Value::Array(current)) = level.get(&k).cloned()
        {
            let mut current = current;
            current.insert(
                key("children"),
                block_core_page_list_nest_pages(&child, children),
            );
            level.insert(k, Value::Array(current));
        }
    }
    Value::Array(level)
}
