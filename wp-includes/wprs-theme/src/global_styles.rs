//! Shared resolved style hierarchy, selected once per request from current user data.
use crate::{ThemeContext, ThemeError};
use serde_json::Value;
use std::sync::Arc;

pub fn data<C: ThemeContext>(ctx: &mut C) -> Result<Arc<Value>, ThemeError> {
    if let Some(data) = &ctx.theme_state().global_data {
        return Ok(data.clone());
    }
    let classic = crate::classic::loaded(ctx);
    let stylesheet = match classic {
        Some((stylesheet, _)) => stylesheet,
        None => {
            crate::bundled::active(ctx)
                .map_err(|_| {
                    ThemeError::Unsupported("global styles for unbundled or child theme".into())
                })?
                .stylesheet
        }
    };
    let mut user_data = Value::Null;
    let p = ctx.table_prefix();
    let rows = ctx.query_column(&format!("SELECT p.post_content FROM {p}posts p WHERE p.post_type = 'wp_global_styles' AND p.post_status = 'publish' AND p.ID IN (SELECT tr.object_id FROM {p}term_relationships tr INNER JOIN {p}term_taxonomy tt ON tr.term_taxonomy_id = tt.term_taxonomy_id INNER JOIN {p}terms t ON tt.term_id = t.term_id WHERE tt.taxonomy = 'wp_theme' AND t.name = '{stylesheet}') ORDER BY p.post_date DESC LIMIT 1"))?;
    if let Some(content) = rows.first() {
        let user: Value = serde_json::from_slice(content)
            .map_err(|_| ThemeError::Unsupported("invalid user global styles JSON".into()))?;
        if user["isGlobalStylesUserThemeJSON"] == Value::Bool(true) {
            user_data = user;
        }
    }
    // This marker is removed by theme.json normalization. Remove it before
    // keying the cache so both style readers share the same resolved tree.
    if let Some(object) = user_data.as_object_mut() {
        object.shift_remove("isGlobalStylesUserThemeJSON");
    }
    let data = match classic {
        Some(_) => {
            let supports = crate::classic::supports::theme_json_data(ctx)?;
            crate::theme_json::resolve_classic(supports, user_data)?
        }
        None => crate::theme_json::resolve_merged(crate::bundled::active(ctx)?, user_data)?,
    };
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
pub fn merged<C: ThemeContext>(ctx: &mut C) -> Result<Arc<Value>, ThemeError> {
    if let Some(merged) = &ctx.theme_state().merged_data {
        return Ok(merged.clone());
    }
    if crate::classic::loaded(ctx).is_none() {
        crate::bundled::active(ctx).map_err(|_| {
            ThemeError::Unsupported("global styles for unbundled or child theme".into())
        })?;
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
    let merged = data(ctx)?;
    ctx.theme_state().merged_data = Some(merged.clone());
    Ok(merged)
}
