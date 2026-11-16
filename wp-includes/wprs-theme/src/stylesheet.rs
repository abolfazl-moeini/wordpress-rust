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
