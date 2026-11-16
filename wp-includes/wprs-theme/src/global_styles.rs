//! Scoped theme/user style lookup needed by the duotone render early exit.
//! CSS generation and the full WP_Theme_JSON resolver remain unported.
use crate::{ThemeContext, ThemeError};
use serde_json::Value;

pub fn root_padding_aware<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    duotone_enabled(ctx)?;
    let p = ctx.table_prefix();
    let rows = ctx.query_column(&format!("SELECT p.post_content FROM {p}posts p WHERE p.post_type = 'wp_global_styles' AND p.post_status = 'publish' AND p.ID IN (SELECT tr.object_id FROM {p}term_relationships tr INNER JOIN {p}term_taxonomy tt ON tr.term_taxonomy_id = tt.term_taxonomy_id INNER JOIN {p}terms t ON tt.term_id = t.term_id WHERE tt.taxonomy = 'wp_theme' AND t.name = 'twentytwentyfive') ORDER BY p.post_date DESC LIMIT 1"))?;
    if let Some(content) = rows.first() {
        let user: Value = serde_json::from_slice(content)
            .map_err(|_| ThemeError::Unsupported("invalid user global styles JSON".into()))?;
        if user["isGlobalStylesUserThemeJSON"] == Value::Bool(true)
            && let Some(setting) = user["settings"].get("useRootPaddingAwareAlignments")
        {
            return setting
                .as_bool()
                .ok_or_else(|| ThemeError::Unsupported("non-boolean root padding setting".into()));
        }
    }
    let theme: Value = serde_json::from_str(include_str!(
        "../../../wp-content/themes/twentytwentyfive/theme.json"
    ))
    .expect("pinned non-PHP theme.json");
    Ok(theme["settings"]["useRootPaddingAwareAlignments"]
        .as_bool()
        .unwrap_or(false))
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
/// Only return false after checking both theme and user style declarations.
/// Any duotone declaration conservatively keeps the unported branch explicit.
pub fn duotone_enabled<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    if let Some(enabled) = ctx.theme_state().duotone_enabled {
        return Ok(enabled);
    }
    if !matches!(wprs_options::get(ctx, "stylesheet", None)?, wprs_php::Value::String(s) if s == b"twentytwentyfive")
        || !matches!(wprs_options::get(ctx, "template", None)?, wprs_php::Value::String(s) if s == b"twentytwentyfive")
    {
        return Err(ThemeError::Unsupported(
            "global styles for unbundled or child theme".into(),
        ));
    }
    let theme: Value = serde_json::from_str(include_str!(
        "../../../wp-content/themes/twentytwentyfive/theme.json"
    ))
    .expect("pinned non-PHP theme.json");
    let mut enabled = has_duotone(&theme["styles"]);
    let p = ctx.table_prefix();
    let rows = ctx.query_column(&format!("SELECT p.post_content FROM {p}posts p WHERE p.post_type = 'wp_global_styles' AND p.post_status = 'publish' AND p.ID IN (SELECT tr.object_id FROM {p}term_relationships tr INNER JOIN {p}term_taxonomy tt ON tr.term_taxonomy_id = tt.term_taxonomy_id INNER JOIN {p}terms t ON tt.term_id = t.term_id WHERE tt.taxonomy = 'wp_theme' AND t.name = 'twentytwentyfive') ORDER BY p.post_date DESC LIMIT 1"))?;
    if let Some(content) = rows.first() {
        let user: Value = serde_json::from_slice(content)
            .map_err(|_| ThemeError::Unsupported("invalid user global styles JSON".into()))?;
        if user["isGlobalStylesUserThemeJSON"] == Value::Bool(true) {
            enabled |= has_duotone(&user["styles"]);
        }
    }
    ctx.theme_state().duotone_enabled = Some(enabled);
    Ok(enabled)
}
