//! Request-cached theme and user data for block support resolution.
use crate::{ThemeContext, ThemeError};
use serde_json::Value;

fn merge(target: &mut Value, source: &Value) {
    if let (Some(target), Some(source)) = (target.as_object_mut(), source.as_object()) {
        for (key, value) in source {
            match target.get_mut(key) {
                Some(previous) if previous.is_object() && value.is_object() => {
                    merge(previous, value)
                }
                _ => {
                    target.insert(key.clone(), value.clone());
                }
            }
        }
    }
}

pub fn data<C: ThemeContext>(ctx: &mut C) -> Result<Value, ThemeError> {
    if let Some(data) = &ctx.theme_state().global_data {
        return Ok(data.clone());
    }
    if !matches!(wprs_options::get(ctx, "stylesheet", None)?, wprs_php::Value::String(s) if s == b"twentytwentyfive")
        || !matches!(wprs_options::get(ctx, "template", None)?, wprs_php::Value::String(s) if s == b"twentytwentyfive")
    {
        return Err(ThemeError::Unsupported(
            "global styles for unbundled or child theme".into(),
        ));
    }
    let mut data: Value = serde_json::from_str(include_str!(
        "../../../wp-content/themes/twentytwentyfive/theme.json"
    ))
    .expect("pinned non-PHP theme.json");
    let p = ctx.table_prefix();
    let rows = ctx.query_column(&format!("SELECT p.post_content FROM {p}posts p WHERE p.post_type = 'wp_global_styles' AND p.post_status = 'publish' AND p.ID IN (SELECT tr.object_id FROM {p}term_relationships tr INNER JOIN {p}term_taxonomy tt ON tr.term_taxonomy_id = tt.term_taxonomy_id INNER JOIN {p}terms t ON tt.term_id = t.term_id WHERE tt.taxonomy = 'wp_theme' AND t.name = 'twentytwentyfive') ORDER BY p.post_date DESC LIMIT 1"))?;
    if let Some(content) = rows.first() {
        let user: Value = serde_json::from_slice(content)
            .map_err(|_| ThemeError::Unsupported("invalid user global styles JSON".into()))?;
        if user["isGlobalStylesUserThemeJSON"] == Value::Bool(true) {
            merge(&mut data, &user);
        }
    }
    ctx.theme_state().global_data = Some(data.clone());
    Ok(data)
}

fn has_duotone(value: &Value) -> bool {
    match value {
        Value::Object(map) => map
            .iter()
            .any(|(key, value)| (key == "duotone" && !value.is_null()) || has_duotone(value)),
        Value::Array(values) => values.iter().any(has_duotone),
        _ => false,
    }
}

pub fn duotone_enabled<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    if let Some(enabled) = ctx.theme_state().duotone_enabled {
        return Ok(enabled);
    }
    let enabled = has_duotone(&data(ctx)?["styles"]);
    ctx.theme_state().duotone_enabled = Some(enabled);
    Ok(enabled)
}

pub fn root_padding_aware<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    Ok(data(ctx)?["settings"]["useRootPaddingAwareAlignments"]
        .as_bool()
        .unwrap_or(false))
}
