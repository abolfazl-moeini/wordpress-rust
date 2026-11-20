//! block-supports/layout.php container layout and request-owned CSS rules.
use crate::{ThemeContext, ThemeError, global_styles};
use md5::{Digest, Md5};
use serde_json::{Map, Value as Json};
use wprs_blocks::{Block, registry};
use wprs_html::tag_processor::{Attribute, Query, TagProcessor};
use wprs_php::{Key, Value};

/// WP_Style_Engine_CSS_Rules_Store entries in insertion order: the store
/// key (`"$rules_group $selector"` or the selector), the rules group, the
/// selector and the declarations.
/// WP_Theme_JSON::get_viewport_media_queries() for the default
/// DEFAULT_VIEWPORT_BREAKPOINTS (mobile 480px, tablet 782px), which apply
/// while `settings.viewport` is unset (custom viewports refuse).
pub(crate) const VIEWPORT_MEDIA_QUERIES: [(&str, &str); 2] = [
    ("@mobile", "@media (width <= 480px)"),
    ("@tablet", "@media (480px < width <= 782px)"),
];

#[derive(Debug, Default)]
pub struct StyleStore(Vec<StoredRule>);

#[derive(Debug)]
struct StoredRule {
    key: String,
    group: String,
    selector: String,
    declarations: Vec<(String, String)>,
}

impl StyleStore {
    pub(crate) fn add(&mut self, selector: String, declarations: Vec<(String, String)>) {
        self.add_grouped(selector, String::new(), declarations);
    }

    /// add_rule( $selector, $rules_group )->add_declarations(): selector and
    /// group are trimmed, and a grouped rule is keyed by both.
    pub(crate) fn add_grouped(
        &mut self,
        selector: String,
        group: String,
        declarations: Vec<(String, String)>,
    ) {
        if declarations.is_empty() {
            return;
        }
        let selector = selector.trim().to_string();
        let group = group.trim().to_string();
        let key = if group.is_empty() {
            selector.clone()
        } else {
            format!("{group} {selector}")
        };
        if let Some(rule) = self.0.iter_mut().find(|rule| rule.key == key) {
            for (property, value) in declarations {
                if let Some((_, previous)) = rule
                    .declarations
                    .iter_mut()
                    .find(|(existing, _)| existing == &property)
                {
                    *previous = value;
                } else {
                    rule.declarations.push((property, value));
                }
            }
        } else {
            self.0.push(StoredRule {
                key,
                group,
                selector,
                declarations,
            });
        }
    }

    /// WP_Style_Engine_CSS_Rule::get_css without prettifying.
    pub fn css(&self) -> String {
        self.0
            .iter()
            .map(|rule| {
                let declarations: String = rule
                    .declarations
                    .iter()
                    .map(|(property, value)| format!("{property}:{value};"))
                    .collect();
                if rule.group.is_empty() {
                    format!("{}{{{declarations}}}", rule.selector)
                } else {
                    format!("{}{{{}{{{declarations}}}}}", rule.group, rule.selector)
                }
            })
            .collect()
    }
}

fn json(value: &Value) -> Result<Json, ThemeError> {
    Ok(match value {
        Value::Null => Json::Null,
        Value::Bool(value) => Json::Bool(*value),
        Value::Int(value) => Json::from(*value),
        Value::String(value) if value.is_ascii() => {
            Json::String(String::from_utf8_lossy(value).into_owned())
        }
        Value::Array(values)
            if values
                .iter()
                .enumerate()
                .all(|(index, (key, _))| key == &Key::Int(index as i64)) =>
        {
            Json::Array(
                values
                    .iter()
                    .map(|(_, value)| json(value))
                    .collect::<Result<_, _>>()?,
            )
        }
        Value::Array(values) => {
            let mut result = Map::new();
            for (key, value) in values.iter() {
                let key = match key {
                    Key::String(value) if value.is_ascii() => {
                        String::from_utf8_lossy(value).into_owned()
                    }
                    Key::Int(value) => value.to_string(),
                    _ => return Err(ThemeError::Unsupported("non-ASCII layout key".into())),
                };
                result.insert(key, json(value)?);
            }
            Json::Object(result)
        }
        _ => return Err(ThemeError::Unsupported("layout value JSON encoding".into())),
    })
}

fn attr(block: &Block, path: &[&str]) -> Result<Json, ThemeError> {
    let Value::Array(attrs) = &block.attrs else {
        return Ok(Json::Null);
    };
    registry::array_get(attrs, path).map_or(Ok(Json::Null), json)
}

fn string<'a>(value: &'a Json, key: &str, default: &'a str) -> &'a str {
    value.get(key).and_then(Json::as_str).unwrap_or(default)
}

pub(crate) fn css_value(value: &Json) -> Result<String, ThemeError> {
    let Some(value) = value.as_str() else {
        return Err(ThemeError::Unsupported(
            "non-string layout CSS value".into(),
        ));
    };
    if let Some(slug) = value
        .strip_prefix("var(--wp--preset--spacing--")
        .and_then(|value| value.strip_suffix(')'))
        && !slug.is_empty()
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Ok(value.into());
    }
    if let Some(slug) = value.strip_prefix("var:preset|spacing|") {
        if !slug.is_empty()
            && slug
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Ok(format!(
                "var(--wp--preset--spacing--{})",
                slug.to_ascii_lowercase()
            ));
        }
    } else if !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b" .%+-".contains(&byte))
    {
        return Ok(value.into());
    }
    Err(ThemeError::Unsupported(
        "layout CSS value sanitization".into(),
    ))
}

fn sanitize_gap(value: Json) -> Json {
    match value {
        Json::String(ref text)
            if text.bytes().any(|byte| b"\\(&=}".contains(&byte)) || text.contains("/*") =>
        {
            Json::Null
        }
        Json::Object(values) => Json::Object(
            values
                .into_iter()
                .map(|(key, value)| {
                    let value = if value.is_array() || value.is_object() {
                        Json::Null
                    } else {
                        sanitize_gap(value)
                    };
                    (key, value)
                })
                .collect(),
        ),
        value => value,
    }
}

fn inner_wrapper(block: &Block) -> Option<Vec<u8>> {
    if block.inner_content.len() <= 1 {
        return None;
    }
    let first = block.inner_content.first()?.as_deref()?;
    let mut tags = TagProcessor::new(first);
    let mut stack = Vec::new();
    while tags.next_tag(Some(&Query {
        visit_closers: true,
        ..Default::default()
    })) {
        let name = tags.get_tag().unwrap_or_default();
        if tags.is_tag_closer() {
            stack.pop();
        } else if !matches!(
            name.as_slice(),
            b"AREA"
                | b"BASE"
                | b"BR"
                | b"COL"
                | b"EMBED"
                | b"HR"
                | b"IMG"
                | b"INPUT"
                | b"LINK"
                | b"META"
                | b"PARAM"
                | b"SOURCE"
                | b"TRACK"
                | b"WBR"
        ) {
            stack.push(tags.get_attribute(b"class"));
        }
    }
    stack.into_iter().rev().find_map(|value| match value {
        Some(Attribute::Value(value)) if !value.is_empty() => Some(value),
        _ => None,
    })
}

fn add_gap(store: &mut StyleStore, selector: &str, gap: &Json) -> Result<(), ThemeError> {
    let gap = if gap.is_object() { &gap["top"] } else { gap };
    if gap.is_null() {
        return Ok(());
    }
    let gap = css_value(gap)?;
    store.add(
        format!("{selector} > *"),
        vec![
            ("margin-block-start".into(), "0".into()),
            ("margin-block-end".into(), "0".into()),
        ],
    );
    store.add(
        format!("{selector} > * + *"),
        vec![
            ("margin-block-start".into(), gap),
            ("margin-block-end".into(), "0".into()),
        ],
    );
    Ok(())
}

pub fn states<C: ThemeContext>(
    _ctx: &mut C,
    value: &Value,
    content: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    let block = wprs_blocks::render::block_from_value(value)
        .map_err(|error| ThemeError::Unsupported(error.to_string()))?;
    let style = attr(&block, &["style"])?;
    for (breakpoint, _) in VIEWPORT_MEDIA_QUERIES {
        // A viewport style of only layout and spacing.blockGap compiles to
        // no state declarations (wp_normalize_state_style_for_css_output()
        // drops layout); wp_render_layout_support_flag() emits both.
        let only_block_gap = |value: &Json| {
            value.as_object().is_some_and(|viewport| {
                viewport.iter().all(|(key, spacing)| {
                    key == "layout"
                        || key == "spacing"
                            && (spacing.as_array().is_some_and(Vec::is_empty)
                                || spacing.as_object().is_some_and(|spacing| {
                                    spacing.keys().all(|key| key == "blockGap")
                                }))
                })
            })
        };
        if style
            .get(breakpoint)
            .is_some_and(|value| !value.is_null() && !only_block_gap(value))
        {
            return Ok(None);
        }
    }
    if matches!(
        block.name.as_deref(),
        Some(b"core/button" | b"core/navigation-link")
    ) {
        for state in [":hover", ":focus", ":focus-visible", ":active"] {
            if style.get(state).is_some_and(|value| !value.is_null()) {
                return Ok(None);
            }
        }
    }
    Ok(Some(content.to_vec()))
}

pub fn render<C: ThemeContext>(
    ctx: &mut C,
    value: &Value,
    content: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    let block = wprs_blocks::render::block_from_value(value)
        .map_err(|error| ThemeError::Unsupported(error.to_string()))?;
    let block_type = block.name.as_deref().and_then(registry::get_registered);
    let supports = registry::block_has_support(block_type, &["layout"], false)
        || registry::block_has_support(block_type, &["__experimentalLayout"], false);
    let data = global_styles::data(ctx)?;
    if data["settings"].get("viewport").is_some() {
        return Ok(None);
    }
    for breakpoint in ["@mobile", "@tablet"] {
        let style = attr(&block, &["style", breakpoint])?;
        // Viewport child layouts (wp_get_child_layout_style_rules with
        // viewport overrides) are not ported yet.
        let layout = &style["layout"];
        if !(layout.is_null()
            || layout.as_array().is_some_and(Vec::is_empty)
            || layout.as_object().is_some_and(|layout| {
                !layout
                    .keys()
                    .any(|key| CHILD_LAYOUT_KEYS.contains(&key.as_str()))
            }))
            || !(style["spacing"].is_null()
                || style["spacing"].is_object()
                || style["spacing"].as_array().is_some_and(Vec::is_empty))
        {
            return Ok(None);
        }
    }
    // Child layout: the block's own flex/grid child sizing.
    let mut outer: Vec<String> = Vec::new();
    let child = attr(&block, &["style", "layout"])?;
    if !is_empty(Some(&child)) {
        let Some(child) = child.as_object() else {
            return Ok(None);
        };
        // wp_get_layout_child_values keeps the layout's own key order.
        let base: Map<String, Json> = child
            .iter()
            .filter(|(key, _)| {
                matches!(
                    key.as_str(),
                    "selfStretch"
                        | "flexSize"
                        | "columnStart"
                        | "columnSpan"
                        | "rowStart"
                        | "rowSpan"
                )
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        if ["columnStart", "columnSpan", "rowStart", "rowSpan"]
            .iter()
            .any(|key| !is_empty(base.get(*key)))
        {
            return Ok(None);
        }
        // wp_get_child_layout_style_rules without viewport overrides.
        let stretch = base.get("selfStretch").and_then(Json::as_str);
        let flex_size = base.get("flexSize").filter(|value| !value.is_null());
        let mut declarations: Vec<(String, String)> = Vec::new();
        if let (Some("fixed" | "fixedNoShrink"), Some(size)) = (stretch, flex_size) {
            declarations.push(("flex-basis".into(), php_string(size)?));
            if stretch == Some("fixedNoShrink") {
                declarations.push(("flex-shrink".into(), "0".into()));
            }
            declarations.push(("box-sizing".into(), "border-box".into()));
        } else if stretch == Some("fill") {
            declarations.push(("flex-grow".into(), "1".into()));
        }
        if !declarations.is_empty() {
            let input = serde_json::json!({"layout": base, "parentLayout": []});
            let input = serde_json::to_string(&input)
                .expect("layout JSON")
                .replace('/', "\\/");
            if !input.is_ascii() {
                return Ok(None);
            }
            let hash = format!("{:x}", Md5::digest(input.as_bytes()));
            let class = format!("wp-container-content-{}", &hash[..8]);
            let declarations: Vec<crate::style_engine::Declaration> = declarations
                .into_iter()
                .map(|(property, value)| (property.into_bytes(), value.into_bytes()))
                .collect();
            crate::style_engine::store_rule(ctx, &format!(".{class}"), &declarations)?;
            outer.push(class);
        }
    }
    let mut tags = TagProcessor::new(content);
    if !tags.next_tag(None) {
        return Ok(Some(content.to_vec()));
    }
    if !supports {
        for class in &outer {
            tags.add_class(class.as_bytes());
        }
        return Ok(Some(if outer.is_empty() {
            content.to_vec()
        } else {
            tags.get_updated_html()
        }));
    }
    for class in &outer {
        tags.add_class(class.as_bytes());
    }
    let explicit = attr(&block, &["layout"])?;
    let mut used = if explicit.is_null() {
        block_type
            .and_then(|block_type| {
                registry::array_get(&block_type.supports, &["layout", "default"]).or_else(|| {
                    registry::array_get(&block_type.supports, &["__experimentalLayout", "default"])
                })
            })
            .map_or(Ok(Json::Array(Vec::new())), json)?
    } else {
        explicit.clone()
    };
    // Keys the layout support does not read (such as the legacy
    // setCascadingProperties) only enter the container class hash.
    if used.as_object().is_none() && !used.as_array().is_some_and(Vec::is_empty) {
        return Ok(None);
    }
    if used["inherit"] == Json::Bool(true)
        || used["contentSize"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    {
        used["type"] = Json::String("constrained".into());
    }
    let kind = string(&used, "type", "default");
    let class = match kind {
        "default" => "is-layout-flow",
        "constrained" => "is-layout-constrained",
        "flex" => "is-layout-flex",
        "grid" => "is-layout-grid",
        _ => return Ok(None),
    };
    let mut classes = Vec::new();
    if kind == "constrained" && global_styles::root_padding_aware(ctx)? {
        classes.push("has-global-padding".to_string());
    }
    for (property, prefix) in [
        ("orientation", "is-"),
        ("justifyContent", "is-content-justification-"),
    ] {
        if let Some(value) = explicit
            .get(property)
            .and_then(Json::as_str)
            .filter(|value| !value.is_empty())
        {
            if !value
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
            {
                return Ok(None);
            }
            classes.push(format!("{prefix}{value}"));
        }
    }
    if explicit["flexWrap"] == "nowrap" {
        classes.push("is-nowrap".into());
    }
    classes.push(class.into());
    let gap = sanitize_gap(attr(&block, &["style", "spacing", "blockGap"])?);
    let spacing = attr(&block, &["style", "spacing"])?;
    let skip_gap = registry::should_skip_serialization(block_type, "spacing", Some("blockGap"));
    let has_gap = data["settings"]["spacing"]
        .get("blockGap")
        .map_or(data["settings"]["appearanceTools"] == true, |value| {
            !value.is_null()
        });
    let name = String::from_utf8_lossy(block.name.as_deref().unwrap_or_default());
    // `??` treats a null block-level blockGap as unset.
    let mut fallback = data["styles"]["blocks"][name.as_ref()]["spacing"]
        .get("blockGap")
        .filter(|value| !value.is_null())
        .or_else(|| {
            data["styles"]["spacing"]
                .get("blockGap")
                .filter(|value| !value.is_null())
        })
        .cloned()
        .unwrap_or(Json::String("0.5em".into()));
    if fallback
        .as_str()
        .is_some_and(|value| value.starts_with("var:preset|spacing|"))
    {
        fallback = Json::String(css_value(&fallback)?);
    } else if let Some(values) = fallback.as_object_mut() {
        for value in values.values_mut() {
            if value
                .as_str()
                .is_some_and(|value| value.starts_with("var:preset|spacing|"))
            {
                *value = Json::String(css_value(value)?);
            }
        }
    }
    let mut input = vec![
        used.clone(),
        Json::Bool(has_gap),
        gap.clone(),
        Json::Bool(skip_gap),
        fallback.clone(),
        spacing.clone(),
    ];
    // Viewport (`@mobile`/`@tablet`) container layout and blockGap
    // overrides under the default breakpoints.
    let mut viewports = Vec::new();
    for (breakpoint, media_query) in VIEWPORT_MEDIA_QUERIES {
        let style = attr(&block, &["style", breakpoint])?;
        if !(style.is_object() || style.is_array()) {
            continue;
        }
        let container = viewport_container(&style)?;
        if !container.is_empty() {
            input.push(serde_json::json!({"breakpoint": breakpoint, "layout": container}));
        }
        let viewport_gap = Some(&style["spacing"]["blockGap"])
            .filter(|value| !value.is_null())
            .map(|value| sanitize_gap(value.clone()));
        if let Some(value) = &viewport_gap {
            input.push(serde_json::json!({"breakpoint": breakpoint, "blockGap": value}));
        }
        if !container.is_empty() || viewport_gap.is_some() {
            viewports.push((media_query, container, viewport_gap));
        }
    }
    let input = Json::Array(input);
    let input = serde_json::to_string(&input)
        .expect("layout JSON")
        .replace('/', "\\/");
    let hash = format!("{:x}", Md5::digest(input.as_bytes()));
    let container = format!(
        "wp-container-{}-is-layout-{}",
        name.replace('/', "-"),
        &hash[..8]
    );
    let selector = format!(".{container}");
    let mut styles = StyleStore::default();
    layout_style(
        &mut styles,
        &selector,
        kind,
        &used,
        None,
        has_gap,
        &gap,
        skip_gap,
        &fallback,
        &spacing,
        false,
    )?;
    // The responsive container styles share the base selector, each in its
    // breakpoint's media query.
    for (media_query, container, viewport_gap) in viewports {
        let mut viewport = StyleStore::default();
        layout_style(
            &mut viewport,
            &selector,
            kind,
            &used,
            Some(&container),
            has_gap,
            viewport_gap.as_ref().unwrap_or(&gap),
            skip_gap,
            &fallback,
            &spacing,
            viewport_gap.is_some(),
        )?;
        for rule in viewport.0 {
            styles.add_grouped(rule.selector, media_query.to_string(), rule.declarations);
        }
    }
    if !styles.0.is_empty() {
        classes.push(container);
        for rule in styles.0 {
            ctx.theme_state().layout_styles.add_grouped(
                rule.selector,
                rule.group,
                rule.declarations,
            );
        }
    }
    classes.push(format!(
        "wp-block-{}-{class}",
        name.strip_prefix("core/")
            .unwrap_or(&name)
            .replace('/', "-")
    ));
    if let Some(wrapper) = inner_wrapper(&block) {
        loop {
            if matches!(tags.get_attribute(b"class"), Some(Attribute::Value(value)) if value.windows(wrapper.len()).any(|part| part == wrapper))
            {
                break;
            }
            if !tags.next_tag(None) {
                break;
            }
        }
    }
    for class in classes {
        tags.add_class(class.as_bytes());
    }
    Ok(Some(tags.get_updated_html()))
}

/// PHP string conversion of a scalar layout property.
fn php_string(value: &Json) -> Result<String, ThemeError> {
    match value {
        Json::String(text) => Ok(text.clone()),
        Json::Number(number) if number.is_i64() || number.is_u64() => Ok(number.to_string()),
        Json::Bool(true) => Ok("1".into()),
        Json::Bool(false) | Json::Null => Ok(String::new()),
        _ => Err(ThemeError::Unsupported(
            "non-scalar grid layout value".into(),
        )),
    }
}

/// PHP `empty()` for a layout property.
fn is_empty(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) | Some(Json::Bool(false)) => true,
        Some(Json::String(text)) => text.is_empty() || text == "0",
        Some(Json::Number(number)) => number.as_f64() == Some(0.0),
        Some(Json::Array(values)) => values.is_empty(),
        Some(Json::Object(values)) => values.is_empty(),
        Some(Json::Bool(true)) => false,
    }
}

/// The flex layout `gap` declaration: top and left of an object gap
/// (falling back per side), or the single value.
fn flex_gap(gap: &Json, fallback: &Json) -> Result<String, ThemeError> {
    Ok(if gap.is_object() {
        ["top", "left"]
            .iter()
            .map(|side| {
                css_value(
                    gap.get(side)
                        .filter(|value| !value.is_null())
                        .unwrap_or_else(|| {
                            fallback
                                .get(side)
                                .or_else(|| {
                                    fallback
                                        .as_object()
                                        .and_then(|values| values.values().next())
                                })
                                .unwrap_or(fallback)
                        }),
                )
            })
            .collect::<Result<Vec<_>, _>>()?
            .join(" ")
    } else {
        css_value(gap)?
    })
}

/// The child-layout keys wp_get_layout_child_values() keeps and
/// wp_get_layout_container_values() drops.
const CHILD_LAYOUT_KEYS: [&str; 6] = [
    "selfStretch",
    "flexSize",
    "columnStart",
    "columnSpan",
    "rowStart",
    "rowSpan",
];

/// layout.php::wp_get_layout_style. `overrides` is the viewport container
/// layout (`$options['viewport_overrides']`), `None` for the base styles;
/// `gap_override` is `$options['has_block_gap_override']`.
#[allow(clippy::too_many_arguments)]
fn layout_style(
    styles: &mut StyleStore,
    selector: &str,
    kind: &str,
    base: &Json,
    overrides: Option<&Map<String, Json>>,
    has_gap: bool,
    gap: &Json,
    skip_gap: bool,
    fallback: &Json,
    spacing: &Json,
    gap_override: bool,
) -> Result<(), ThemeError> {
    // array_replace( $base_layout, $viewport_overrides ).
    let mut merged = base.as_object().cloned().unwrap_or_default();
    for (key, value) in overrides.into_iter().flatten() {
        merged.insert(key.clone(), value.clone());
    }
    let layout = Json::Object(merged);
    let output_gap = overrides.is_none() || gap_override;
    let has = |property: &str| overrides.is_some_and(|values| values.contains_key(property));
    let truthy = |property: &str| Some(&layout[property]).filter(|value| !is_empty(Some(value)));
    match kind {
        "default" => {
            if has_gap && output_gap && !skip_gap {
                add_gap(styles, selector, gap)?;
            }
        }
        "constrained" => {
            let content_size = truthy("contentSize");
            let wide_size = truthy("wideSize");
            let justify = string(&layout, "justifyContent", "center");
            let has_justify = has("justifyContent");
            let has_content = has("contentSize");
            let has_wide = has("wideSize");
            let output_sizes = overrides.is_none() || has_content || has_wide;
            let resetting = overrides.is_some()
                && ((has_content && content_size.is_none()) || (has_wide && wide_size.is_none()));
            let margin_left = if justify == "left" {
                "0 !important"
            } else {
                "auto !important"
            };
            let margin_right = if justify == "right" {
                "0 !important"
            } else {
                "auto !important"
            };
            let inner =
                format!("{selector} > :where(:not(.alignleft):not(.alignright):not(.alignfull))");
            if output_sizes && (content_size.is_some() || wide_size.is_some() || resetting) {
                // A cleared viewport size resets to the global layout variable.
                let all_max = match (content_size, wide_size) {
                    (Some(size), _) => css_value(size)?,
                    (None, Some(size)) if !has_content => css_value(size)?,
                    _ => "var(--wp--style--global--content-size, none)".into(),
                };
                let wide_max = match (wide_size, content_size) {
                    (Some(size), _) => css_value(size)?,
                    (None, Some(size)) if !has_wide => css_value(size)?,
                    _ => "var(--wp--style--global--wide-size, none)".into(),
                };
                let mut declarations = vec![("max-width".to_string(), all_max)];
                if overrides.is_none() || has_justify {
                    declarations.push(("margin-left".into(), margin_left.into()));
                    declarations.push(("margin-right".into(), margin_right.into()));
                }
                styles.add(inner.clone(), declarations);
                styles.add(
                    format!("{selector} > .alignwide"),
                    vec![("max-width".into(), wide_max)],
                );
                styles.add(
                    format!("{selector} .alignfull"),
                    vec![("max-width".into(), "none".into())],
                );
            }
            if overrides.is_none() {
                let padding = &spacing["padding"];
                for side in ["right", "left"] {
                    let value = if padding.is_object() {
                        padding.get(side)
                    } else if padding.is_null() {
                        None
                    } else {
                        Some(padding)
                    };
                    if let Some(value) = value {
                        let mut value = css_value(value)?;
                        if value == "0" {
                            value = "0px".into();
                        }
                        styles.add(
                            format!("{selector} > .alignfull"),
                            vec![(format!("margin-{side}"), format!("calc({value} * -1)"))],
                        );
                    }
                }
            }
            if has_justify && !output_sizes {
                styles.add(
                    inner,
                    vec![
                        ("margin-left".into(), margin_left.into()),
                        ("margin-right".into(), margin_right.into()),
                    ],
                );
            } else if overrides.is_none() && matches!(justify, "left" | "right") {
                styles.add(
                    inner,
                    vec![(format!("margin-{justify}"), "0 !important".into())],
                );
            }
            if has_gap && output_gap && !skip_gap {
                add_gap(styles, selector, gap)?;
            }
        }
        "flex" => {
            let vertical = string(&layout, "orientation", "horizontal") != "horizontal";
            let output_wrap = overrides.is_none() || has("flexWrap");
            let output_orientation = overrides.is_none() || has("orientation");
            let output_justify = overrides.is_none() || has("justifyContent") || has("orientation");
            let output_align =
                overrides.is_none() || has("verticalAlignment") || has("orientation");
            let mut declarations = Vec::new();
            if output_wrap && layout["flexWrap"] == "nowrap" {
                declarations.push(("flex-wrap".into(), "nowrap".into()));
            }
            if has_gap && output_gap && !gap.is_null() && !skip_gap {
                declarations.push(("gap".into(), flex_gap(gap, fallback)?));
            }
            let justify = string(&layout, "justifyContent", "");
            let align = string(&layout, "verticalAlignment", "");
            let justify_value = match justify {
                "left" => Some("flex-start"),
                "right" => Some("flex-end"),
                "center" => Some("center"),
                "space-between" if !vertical => Some("space-between"),
                "stretch" if vertical => Some("stretch"),
                _ => None,
            };
            let align_value = match align {
                "top" => Some("flex-start"),
                "bottom" => Some("flex-end"),
                "center" => Some("center"),
                "stretch" if !vertical => Some("stretch"),
                "space-between" if vertical => Some("space-between"),
                _ => None,
            };
            if vertical {
                if output_orientation {
                    declarations.push(("flex-direction".into(), "column".into()));
                }
                if output_justify {
                    declarations.push((
                        "align-items".into(),
                        justify_value.unwrap_or("flex-start").into(),
                    ));
                }
                if let (true, Some(value)) = (output_align, align_value) {
                    declarations.push(("justify-content".into(), value.into()));
                }
            } else {
                if let (true, Some(value)) = (output_justify, justify_value) {
                    declarations.push(("justify-content".into(), value.into()));
                }
                if let (true, Some(value)) = (output_align, align_value) {
                    declarations.push(("align-items".into(), value.into()));
                }
            }
            styles.add(selector.to_string(), declarations);
        }
        "grid" => grid_styles(
            styles,
            selector,
            base,
            &layout,
            overrides,
            has_gap,
            skip_gap,
            gap,
            fallback,
            gap_override,
        )?,
        _ => unreachable!(),
    }
    Ok(())
}

/// wp_get_layout_container_values() of a viewport style's layout.
fn viewport_container(style: &Json) -> Result<Map<String, Json>, ThemeError> {
    match &style["layout"] {
        Json::Object(layout) => Ok(layout
            .iter()
            .filter(|(key, _)| !CHILD_LAYOUT_KEYS.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()),
        Json::Array(values) if !values.is_empty() => {
            Err(ThemeError::Unsupported("list viewport layout".into()))
        }
        _ => Ok(Map::new()),
    }
}

/// The `grid` branch of layout.php::wp_get_layout_style; `layout` is the
/// base layout with the viewport overrides applied.
#[allow(clippy::too_many_arguments)]
fn grid_styles(
    styles: &mut StyleStore,
    selector: &str,
    base: &Json,
    layout: &Json,
    overrides: Option<&Map<String, Json>>,
    has_gap: bool,
    skip_gap: bool,
    gap: &Json,
    fallback: &Json,
    gap_override: bool,
) -> Result<(), ThemeError> {
    let fallback_side = |side: &str| -> Json {
        match fallback {
            Json::Object(values) => values
                .get(side)
                .filter(|value| !value.is_null())
                .or_else(|| values.values().next())
                .cloned()
                .unwrap_or(Json::Null),
            other => other.clone(),
        }
    };
    let mut responsive = php_string(&fallback_side("left"))?;
    let mut gap_value = None;
    if has_gap && !gap.is_null() {
        let combined = if gap.is_object() {
            ["top", "left"]
                .iter()
                .map(|side| {
                    let value = gap
                        .get(side)
                        .filter(|value| !value.is_null())
                        .cloned()
                        .unwrap_or_else(|| fallback_side(side));
                    if value.is_string() {
                        css_value(&value)
                    } else {
                        php_string(&value)
                    }
                })
                .collect::<Result<Vec<_>, _>>()?
                .join(" ")
        } else {
            css_value(gap)?
        };
        let combined = combined.trim().to_string();
        responsive = combined.clone();
        gap_value = Some(combined);
    }
    if responsive == "0" {
        responsive = "0px".into();
    }
    let column_count = layout.get("columnCount");
    let minimum = layout.get("minimumColumnWidth");
    let placement = if is_empty(layout.get("autoFit")) {
        "auto-fill"
    } else {
        "auto-fit"
    };
    let columns = if !is_empty(column_count) && !is_empty(minimum) {
        let count = php_string(column_count.expect("column count"))?;
        let minimum = php_string(minimum.expect("minimum width"))?;
        format!(
            "repeat({placement}, minmax(max(min({minimum}, 100%), (100% - ({responsive} * ({count} - 1))) /{count}), 1fr))"
        )
    } else if !is_empty(column_count) {
        let count = php_string(column_count.expect("column count"))?;
        format!("repeat({count}, minmax(0, 1fr))")
    } else {
        let minimum = if is_empty(minimum) {
            "12rem".to_string()
        } else {
            php_string(minimum.expect("minimum width"))?
        };
        format!("repeat({placement}, minmax(min({minimum}, 100%), 1fr))")
    };
    let has = |property: &str| overrides.is_some_and(|values| values.contains_key(property));
    let uses_gap = !is_empty(column_count) && !is_empty(minimum);
    let output_columns = overrides.is_none()
        || has("minimumColumnWidth")
        || has("columnCount")
        || has("autoFit")
        || (gap_override && uses_gap);
    let output_rows = (overrides.is_none() || has("rowCount"))
        && !is_empty(column_count)
        && !is_empty(layout.get("rowCount"));
    if output_columns {
        let mut declarations = vec![("grid-template-columns".to_string(), columns)];
        let base_count = base.get("columnCount");
        let base_has_container_type =
            is_empty(base_count) || !is_empty(base.get("minimumColumnWidth"));
        if (is_empty(column_count) || !is_empty(minimum))
            && (overrides.is_none() || !base_has_container_type)
        {
            declarations.push(("container-type".into(), "inline-size".into()));
        }
        styles.add(selector.to_string(), declarations);
    }
    if output_rows {
        let rows = php_string(&layout["rowCount"])?;
        styles.add(
            selector.to_string(),
            vec![(
                "grid-template-rows".into(),
                format!("repeat({rows}, minmax(1rem, auto))"),
            )],
        );
    }
    if has_gap
        && (overrides.is_none() || gap_override)
        && !skip_gap
        && let Some(gap) = gap_value
    {
        styles.add(selector.to_string(), vec![("gap".into(), gap)]);
    }
    Ok(())
}
