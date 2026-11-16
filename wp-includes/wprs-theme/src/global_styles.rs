//! Request-cached resolved style hierarchy for block support rendering.
use crate::{ThemeContext, ThemeError};
use serde_json::Value;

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
    let mut user_data = Value::Null;
    let p = ctx.table_prefix();
    let rows = ctx.query_column(&format!("SELECT p.post_content FROM {p}posts p WHERE p.post_type = 'wp_global_styles' AND p.post_status = 'publish' AND p.ID IN (SELECT tr.object_id FROM {p}term_relationships tr INNER JOIN {p}term_taxonomy tt ON tr.term_taxonomy_id = tt.term_taxonomy_id INNER JOIN {p}terms t ON tt.term_id = t.term_id WHERE tt.taxonomy = 'wp_theme' AND t.name = 'twentytwentyfive') ORDER BY p.post_date DESC LIMIT 1"))?;
    if let Some(content) = rows.first() {
        let user: Value = serde_json::from_slice(content)
            .map_err(|_| ThemeError::Unsupported("invalid user global styles JSON".into()))?;
        if user["isGlobalStylesUserThemeJSON"] == Value::Bool(true) {
            user_data = user;
        }
    }
    let data = crate::theme_json::resolve(user_data)?["merged"].take();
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

/// WP_Theme_JSON_Resolver::get_merged_data()->get_raw_data() for the active
/// bundled theme, with the published wp_global_styles user data.
pub fn merged<C: ThemeContext>(ctx: &mut C) -> Result<Value, ThemeError> {
    if let Some(merged) = &ctx.theme_state().merged_data {
        return Ok(merged.clone());
    }
    if !matches!(wprs_options::get(ctx, "stylesheet", None)?, wprs_php::Value::String(s) if s == b"twentytwentyfive")
        || !matches!(wprs_options::get(ctx, "template", None)?, wprs_php::Value::String(s) if s == b"twentytwentyfive")
    {
        return Err(ThemeError::Unsupported(
            "global styles for unbundled or child theme".into(),
        ));
    }
    for hook in [
        "wp_theme_json_data_default",
        "wp_theme_json_data_blocks",
        "wp_theme_json_data_theme",
        "wp_theme_json_data_user",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return Err(ThemeError::Unsupported(format!("{hook} callbacks")));
        }
    }
    let p = ctx.table_prefix();
    let rows = ctx.query_column(&format!("SELECT p.post_content FROM {p}posts p WHERE p.post_type = 'wp_global_styles' AND p.post_status = 'publish' AND p.ID IN (SELECT tr.object_id FROM {p}term_relationships tr INNER JOIN {p}term_taxonomy tt ON tr.term_taxonomy_id = tt.term_taxonomy_id INNER JOIN {p}terms t ON tt.term_id = t.term_id WHERE tt.taxonomy = 'wp_theme' AND t.name = 'twentytwentyfive') ORDER BY p.post_date DESC LIMIT 1"))?;
    let mut user = Value::Null;
    if let Some(content) = rows.first() {
        let decoded: Value = serde_json::from_slice(content)
            .map_err(|_| ThemeError::Unsupported("invalid user global styles JSON".into()))?;
        if decoded["isGlobalStylesUserThemeJSON"].as_bool() == Some(true) {
            let mut decoded = decoded;
            decoded
                .as_object_mut()
                .map(|m| m.remove("isGlobalStylesUserThemeJSON"));
            user = decoded;
        }
    }
    let merged = crate::theme_json::resolve(user)?["merged"].clone();
    ctx.theme_state().merged_data = Some(merged.clone());
    Ok(merged)
}
