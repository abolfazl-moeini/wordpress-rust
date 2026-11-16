//! CSS custom properties from the resolved theme hierarchy.
use crate::{ThemeError, theme_json, typography};
use serde_json::Value;
use wprs_blocks::registry;

fn kebab(text: &str) -> Result<String, ThemeError> {
    if !text.is_ascii() {
        return Err(ThemeError::Unsupported(
            "non-ASCII CSS preset or custom property names".into(),
        ));
    }
    let chars: Vec<char> = text.chars().filter(|c| *c != '\'').collect();
    let mut result = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_ascii_alphanumeric() {
            if !result.is_empty() && !result.ends_with('-') {
                result.push('-');
            }
            continue;
        }
        let previous = i.checked_sub(1).map(|i| chars[i]);
        let next = chars.get(i + 1);
        let boundary = previous.is_some_and(|p| {
            p.is_ascii_alphanumeric()
                && (p.is_ascii_digit() != c.is_ascii_digit()
                    || (c.is_ascii_uppercase()
                        && (p.is_ascii_lowercase() || next.is_some_and(char::is_ascii_lowercase))))
        });
        if boundary && !result.is_empty() && !result.ends_with('-') {
            result.push('-');
        }
        result.push(c.to_ascii_lowercase());
    }
    Ok(result.trim_end_matches('-').to_owned())
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn selector(block: &str) -> String {
    let metadata = registry::metadata(block).unwrap_or(Value::Null);
    metadata
        .pointer("/selectors/root")
        .or_else(|| metadata.pointer("/supports/__experimentalSelector"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| format!(".wp-block-{}", block.replace("core/", "").replace('/', "-")))
}

fn feature_selector(block: &str, feature: &str, root: &str) -> Result<String, ThemeError> {
    let metadata = registry::metadata(block).unwrap_or(Value::Null);
    if let Some(features) = metadata.get("selectors") {
        return Ok(features[feature]
            .as_str()
            .or_else(|| features[feature]["root"].as_str())
            .unwrap_or(root)
            .to_owned());
    }
    if let Some(relative) = metadata["supports"][feature]["__experimentalSelector"].as_str() {
        // All current preset-bearing metadata uses the selectors API. Keep an
        // explicit boundary until complex legacy selector scoping is ported.
        if relative.contains(',') || root.contains(',') || relative.contains('&') {
            return Err(ThemeError::Unsupported(
                "complex experimental preset selector".into(),
            ));
        }
        return Ok(format!("{root} {relative}"));
    }
    Ok(root.to_owned())
}

fn custom_properties(
    tree: &Value,
    prefix: &str,
    output: &mut Vec<(String, String)>,
) -> Result<(), ThemeError> {
    let children: Vec<(String, &Value)> = match tree {
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), value))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
        _ => return Ok(()),
    };
    for (key, value) in children {
        let name = format!("{prefix}{}", kebab(&key)?);
        if value.is_object() || value.is_array() {
            custom_properties(value, &format!("{name}--"), output)?;
        } else if let Some(value) = scalar(value) {
            output.push((name, value));
        }
    }
    Ok(())
}

/// The variables portion of WP_Theme_JSON::get_stylesheet. Origin order is
/// significant: later presets override a slug while retaining its position.
pub fn variables(data: &Value) -> Result<String, ThemeError> {
    let c = theme_json::constants();
    let mut nodes = vec![(None, &data["settings"])];
    if let Some(blocks) = data["settings"]["blocks"].as_object() {
        nodes.extend(
            blocks
                .iter()
                .map(|(name, node)| (Some(name.as_str()), node)),
        );
    }
    let mut css = String::new();
    for (block, node) in nodes {
        let root = block.map(selector).unwrap_or_else(|| ":root".into());
        let mut rules: Vec<(String, Vec<(String, String)>)> = vec![(root.clone(), Vec::new())];
        for preset in c["PRESETS_METADATA"].as_array().unwrap() {
            let Some(template) = preset["css_vars"].as_str() else {
                continue;
            };
            let path = preset["path"].as_array().unwrap();
            let presets = path
                .iter()
                .fold(node, |value, key| &value[key.as_str().unwrap()]);
            let mut values: Vec<(String, String)> = Vec::new();
            for origin in c["VALID_ORIGINS"].as_array().unwrap() {
                if let Some(items) = presets[origin.as_str().unwrap()].as_array() {
                    for item in items {
                        let Some(slug) = scalar(&item["slug"]) else {
                            continue;
                        };
                        let slug = kebab(&slug)?;
                        let value = if let Some(key) = preset["value_key"].as_str() {
                            scalar(&item[key])
                        } else if preset["value_func"] == "wp_get_typography_font_size_value" {
                            typography::font_size(item, node, &data["settings"])
                        } else {
                            None
                        };
                        if let Some(value) = value {
                            if let Some((_, previous)) =
                                values.iter_mut().find(|(name, _)| *name == slug)
                            {
                                *previous = value;
                            } else {
                                values.push((slug, value));
                            }
                        }
                    }
                }
            }
            if values.is_empty() {
                continue;
            }
            let target = match block {
                Some(block) => feature_selector(block, path[0].as_str().unwrap(), &root)?,
                None => root.clone(),
            };
            let index = rules
                .iter()
                .position(|(selector, _)| *selector == target)
                .unwrap_or_else(|| {
                    rules.push((target, Vec::new()));
                    rules.len() - 1
                });
            rules[index].1.extend(
                values
                    .into_iter()
                    .map(|(slug, value)| (template.replace("$slug", &slug), value)),
            );
        }
        custom_properties(&node["custom"], "--wp--custom--", &mut rules[0].1)?;
        for (selector, declarations) in rules {
            if declarations.is_empty() {
                continue;
            }
            css.push_str(&selector);
            css.push('{');
            for (name, value) in declarations {
                css.push_str(&format!("{name}: {value};"));
            }
            css.push('}');
        }
    }
    Ok(css)
}

/// Utility classes referencing the variables above. Block rules use :where()
/// so their specificity matches global preset classes in the pinned release.
pub fn presets(data: &Value) -> Result<String, ThemeError> {
    let c = theme_json::constants();
    let mut nodes = vec![(None, &data["settings"])];
    if let Some(blocks) = data["settings"]["blocks"].as_object() {
        nodes.extend(
            blocks
                .iter()
                .map(|(name, node)| (Some(name.as_str()), node)),
        );
    }
    let mut css = String::new();
    for (block, node) in nodes {
        let root = block.map(selector);
        for preset in c["PRESETS_METADATA"].as_array().unwrap() {
            let Some(classes) = preset["classes"].as_object() else {
                continue;
            };
            let path = preset["path"].as_array().unwrap();
            let values = path
                .iter()
                .fold(node, |value, key| &value[key.as_str().unwrap()]);
            let mut slugs = Vec::new();
            for origin in c["VALID_ORIGINS"].as_array().unwrap() {
                if let Some(items) = values[origin.as_str().unwrap()].as_array() {
                    for item in items {
                        if let Some(slug) = scalar(&item["slug"]) {
                            let slug = kebab(&slug)?;
                            if !slugs.contains(&slug) {
                                slugs.push(slug);
                            }
                        }
                    }
                }
            }
            for (class, property) in classes {
                for slug in &slugs {
                    let class = class.replace("$slug", slug);
                    let selector = root
                        .as_ref()
                        .map_or_else(|| class.clone(), |root| format!(":where({root}){class}"));
                    let variable = preset["css_vars"].as_str().unwrap().replace("$slug", slug);
                    css.push_str(&format!(
                        "{selector}{{{}: var({variable}) !important;}}",
                        property.as_str().unwrap()
                    ));
                }
            }
        }
    }
    Ok(css)
}

fn ruleset(selector: &str, declarations: &[(&str, String)]) -> String {
    if declarations.is_empty() {
        return String::new();
    }
    let declarations: String = declarations
        .iter()
        .map(|(name, value)| format!("{name}: {value};"))
        .collect();
    format!("{selector}{{{declarations}}}")
}

/// Root layout rules for the block-theme canvas. Uses the same bounded CSS
/// values as block layout rendering; unsupported values refuse explicitly.
pub fn root_layout(data: &Value) -> Result<String, ThemeError> {
    let settings = &data["settings"];
    let styles = &data["styles"];
    let mut css = String::new();
    let layout = &settings["layout"];
    let content = layout.get("contentSize").filter(|v| !v.is_null());
    let wide = layout.get("wideSize").filter(|v| !v.is_null());
    if let Some(content) = content.or(wide) {
        let content = crate::layout::css_value(content)?;
        let wide = crate::layout::css_value(wide.unwrap_or(&layout["contentSize"]))?;
        css.push_str(&format!(":root {{ --wp--style--global--content-size: {content};--wp--style--global--wide-size: {wide}; }}"));
    }
    css.push_str(":where(body) { margin: 0; }");
    if settings["useRootPaddingAwareAlignments"] == true {
        css.push_str(".wp-site-blocks { padding-top: var(--wp--style--root--padding-top); padding-bottom: var(--wp--style--root--padding-bottom); }");
        css.push_str(".has-global-padding { padding-right: var(--wp--style--root--padding-right); padding-left: var(--wp--style--root--padding-left); }");
        css.push_str(".has-global-padding > .alignfull { margin-right: calc(var(--wp--style--root--padding-right) * -1); margin-left: calc(var(--wp--style--root--padding-left) * -1); }");
        css.push_str(".has-global-padding :where(:not(.alignfull.is-layout-flow) > .has-global-padding:not(.wp-block-block, .alignfull)) { padding-right: 0; padding-left: 0; }");
        css.push_str(".has-global-padding :where(:not(.alignfull.is-layout-flow) > .has-global-padding:not(.wp-block-block, .alignfull)) > .alignfull { margin-left: 0; margin-right: 0; }");
    }
    css.push_str(".wp-site-blocks > .alignleft { float: left; margin-right: 2em; }");
    css.push_str(".wp-site-blocks > .alignright { float: right; margin-left: 2em; }");
    css.push_str(".wp-site-blocks > .aligncenter { justify-content: center; margin-left: auto; margin-right: auto; }");
    let gap_support = !settings["spacing"]["blockGap"].is_null();
    let gap = &styles["spacing"]["blockGap"];
    if gap_support {
        let gap = scalar(gap).unwrap_or_default();
        crate::layout::css_value(&Value::String(gap.clone()))?;
        css.push_str(&format!(
            ":where(.wp-site-blocks) > * {{ margin-block-start: {gap}; margin-block-end: 0; }}"
        ));
        css.push_str(":where(.wp-site-blocks) > :first-child { margin-block-start: 0; }");
        css.push_str(":where(.wp-site-blocks) > :last-child { margin-block-end: 0; }");
        css.push_str(&format!(":root {{ --wp--style--block-gap: {gap}; }}"));
    }
    let gap = if gap_support {
        if gap.is_object() {
            match (gap.get("top"), gap.get("left")) {
                (Some(row), Some(column)) => {
                    let row = crate::layout::css_value(row)?;
                    let column = crate::layout::css_value(column)?;
                    Some(if row == column {
                        row
                    } else {
                        format!("{row} {column}")
                    })
                }
                _ => None,
            }
        } else {
            scalar(gap).filter(|v| !v.is_empty())
        }
    } else {
        Some("0.5em".into())
    };
    if let Some(gap) = gap {
        crate::layout::css_value(&Value::String(gap.clone()))?;
        for kind in ["flow", "constrained", "flex", "grid"] {
            if !gap_support && matches!(kind, "flow" | "constrained") {
                continue;
            }
            let prefix = if gap_support {
                format!(":root :where(.is-layout-{kind})")
            } else {
                format!(":where(.is-layout-{kind})")
            };
            if matches!(kind, "flow" | "constrained") {
                css.push_str(&ruleset(
                    &format!("{prefix} > :first-child"),
                    &[("margin-block-start", "0".into())],
                ));
                css.push_str(&ruleset(
                    &format!("{prefix} > :last-child"),
                    &[("margin-block-end", "0".into())],
                ));
                css.push_str(&ruleset(
                    &format!("{prefix} > *"),
                    &[
                        ("margin-block-start", gap.clone()),
                        ("margin-block-end", "0".into()),
                    ],
                ));
            } else {
                css.push_str(&ruleset(&prefix, &[("gap", gap.clone())]));
            }
        }
    }
    // Static base layout definitions from block-supports/layout.php.
    for kind in ["flow", "constrained"] {
        let prefix = format!(".is-layout-{kind}");
        for (suffix, values) in [
            (
                " > .alignleft",
                vec![
                    ("float", "left".into()),
                    ("margin-inline-start", "0".into()),
                    ("margin-inline-end", "2em".into()),
                ],
            ),
            (
                " > .alignright",
                vec![
                    ("float", "right".into()),
                    ("margin-inline-start", "2em".into()),
                    ("margin-inline-end", "0".into()),
                ],
            ),
            (
                " > .aligncenter",
                vec![
                    ("margin-left", "auto !important".into()),
                    ("margin-right", "auto !important".into()),
                ],
            ),
        ] {
            css.push_str(&ruleset(&format!("{prefix}{suffix}"), &values));
        }
        if kind == "constrained" && (content.is_some() || wide.is_some()) {
            css.push_str(&ruleset(
                &format!("{prefix} > :where(:not(.alignleft):not(.alignright):not(.alignfull))"),
                &[
                    ("max-width", "var(--wp--style--global--content-size)".into()),
                    ("margin-left", "auto !important".into()),
                    ("margin-right", "auto !important".into()),
                ],
            ));
            css.push_str(&ruleset(
                &format!("{prefix} > .alignwide"),
                &[("max-width", "var(--wp--style--global--wide-size)".into())],
            ));
        } else if kind == "constrained" {
            // Size declarations disappear, but the alignment rule remains.
            css.push_str(&ruleset(
                &format!("{prefix} > :where(:not(.alignleft):not(.alignright):not(.alignfull))"),
                &[
                    ("margin-left", "auto !important".into()),
                    ("margin-right", "auto !important".into()),
                ],
            ));
        }
    }
    css.push_str(&ruleset(
        "body .is-layout-flex",
        &[("display", "flex".into())],
    ));
    css.push_str(&ruleset(
        ".is-layout-flex",
        &[
            ("flex-wrap", "wrap".into()),
            ("align-items", "center".into()),
        ],
    ));
    css.push_str(&ruleset(
        ".is-layout-flex > :is(*, div)",
        &[("margin", "0".into())],
    ));
    css.push_str(&ruleset(
        "body .is-layout-grid",
        &[("display", "grid".into())],
    ));
    css.push_str(&ruleset(
        ".is-layout-grid > :is(*, div)",
        &[("margin", "0".into())],
    ));
    Ok(css)
}

fn declarations(
    data: &Value,
    node: &Value,
    root: bool,
) -> Result<Vec<(String, String)>, ThemeError> {
    let constants = theme_json::constants();
    let padding = root && data["settings"]["useRootPaddingAwareAlignments"] == true;
    let mut declarations = Vec::new();
    for (property, path) in constants["PROPERTIES_METADATA"].as_object().unwrap() {
        let is_root = property.starts_with("--wp--style--root--");
        if is_root && !padding {
            continue;
        }
        if padding
            && matches!(
                property.as_str(),
                "padding" | "padding-top" | "padding-right" | "padding-bottom" | "padding-left"
            )
        {
            continue;
        }
        let mut value = path
            .as_array()
            .unwrap()
            .iter()
            .fold(node, |value, key| &value[key.as_str().unwrap()])
            .clone();
        if let Some(reference) = value["ref"].as_str() {
            let referenced = reference.split('.').fold(data, |value, key| &value[key]);
            if referenced.is_string() || referenced["url"].is_string() {
                value = referenced.clone();
            }
        }
        if property == "--wp--style--root--padding" && value.is_string() {
            continue;
        }
        if property == "background-image" {
            let gradient = node["background"]["gradient"]
                .as_str()
                .filter(|v| !v.is_empty());
            let image = if let Some(url) = value["url"].as_str().filter(|v| !v.is_empty()) {
                if url.contains(['\'', '\\', '\n', '\r']) {
                    return Err(ThemeError::Unsupported(
                        "background image CSS URL escaping".into(),
                    ));
                }
                Some(format!("url('{url}')"))
            } else {
                scalar(&value).filter(|v| !v.is_empty())
            };
            value = match (image, gradient) {
                (Some(image), Some(gradient)) => Value::String(format!("{image}, {gradient}")),
                (Some(image), None) => Value::String(image),
                (None, Some(gradient)) => Value::String(gradient.to_owned()),
                _ => Value::Null,
            };
        }
        let Some(mut value) = scalar(&value).filter(|v| !v.is_empty()) else {
            continue;
        };
        if property == "filter" {
            continue;
        } // A root node has no duotone selector.
        if property == "font-size" {
            value = typography::font_size(
                &serde_json::json!({"size":value}),
                &data["settings"],
                &data["settings"],
            )
            .unwrap_or(value);
        }
        if value.contains(['<', '>', '{', '}', ';', '\0']) {
            return Err(ThemeError::Unsupported(
                "CSS declaration sanitization".into(),
            ));
        }
        if property == "aspect-ratio" {
            declarations.push(("min-height".into(), "unset".into()));
        }
        declarations.push((property.clone(), value));
    }
    Ok(declarations)
}

/// Body declarations for the canvas, including root padding custom properties.
pub fn body(data: &Value) -> Result<String, ThemeError> {
    let declarations = declarations(data, &data["styles"], true)?;
    let mut css = String::new();
    if declarations
        .iter()
        .any(|(name, _)| matches!(name.as_str(), "background" | "background-image"))
    {
        css.push_str(&ruleset(
            "html",
            &[(
                "min-height",
                "calc(100% - var(--wp-admin--admin-bar--height, 0px))".into(),
            )],
        ));
    }
    let borrowed: Vec<(&str, String)> = declarations
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    css.push_str(&ruleset("body", &borrowed));
    Ok(css)
}
