//! Shared resolved style hierarchy, selected once per request from current user data.
use crate::theme_json::ResolvedData;
use crate::{ThemeContext, ThemeError};
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Default)]
struct ResolvedState {
    data: Option<Arc<ResolvedData>>,
    merged: Option<Arc<ResolvedData>>,
}

pub(crate) fn resolved<C: ThemeContext>(ctx: &mut C) -> Result<Arc<ResolvedData>, ThemeError> {
    if let Some(data) = &ctx.theme_state().features.get_mut::<ResolvedState>().data {
        return Ok(Arc::clone(data));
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
    let resolved = match classic {
        Some(_) => {
            let supports = crate::classic::supports::theme_json_data(ctx)?;
            crate::theme_json::resolve_classic_data(supports, user_data)?
        }
        None => crate::theme_json::resolve_merged_data(crate::bundled::active(ctx)?, user_data)?,
    };
    ctx.theme_state().global_data = Some(Arc::clone(resolved.data()));
    ctx.theme_state().features.get_mut::<ResolvedState>().data = Some(Arc::clone(&resolved));
    Ok(resolved)
}

pub fn data<C: ThemeContext>(ctx: &mut C) -> Result<Arc<Value>, ThemeError> {
    Ok(Arc::clone(resolved(ctx)?.data()))
}

/// WP_Duotone::get_all_global_style_block_names: block name => duotone
/// preset slug for every styles block node whose filter.duotone is a preset
/// reference ('var:preset|duotone|x' or 'var(--wp--preset--duotone--x)').
pub fn duotone_block_names<C: ThemeContext>(
    ctx: &mut C,
) -> Result<Arc<Vec<(String, String)>>, ThemeError> {
    if let Some(names) = &ctx.theme_state().duotone_block_names {
        return Ok(names.clone());
    }
    let names = resolved(ctx)?.duotone_block_names()?;
    ctx.theme_state().duotone_block_names = Some(names.clone());
    Ok(names)
}

/// Whether render_duotone_support's $has_global_styles_duotone holds for
/// the block.
pub fn has_global_duotone<C: ThemeContext>(ctx: &mut C, block: &str) -> Result<bool, ThemeError> {
    Ok(duotone_block_names(ctx)?
        .iter()
        .any(|(name, _)| name == block))
}

pub fn root_padding_aware<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    Ok(resolved(ctx)?.root_padding_aware())
}

pub(crate) fn merged_resolved<C: ThemeContext>(
    ctx: &mut C,
) -> Result<Arc<ResolvedData>, ThemeError> {
    if let Some(merged) = &ctx.theme_state().features.get_mut::<ResolvedState>().merged {
        return Ok(Arc::clone(merged));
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
    let merged = resolved(ctx)?;
    ctx.theme_state().merged_data = Some(Arc::clone(merged.data()));
    ctx.theme_state().features.get_mut::<ResolvedState>().merged = Some(Arc::clone(&merged));
    Ok(merged)
}

/// WP_Theme_JSON_Resolver::get_merged_data()->get_raw_data() for the active
/// bundled theme, with the published wp_global_styles user data.
pub fn merged<C: ThemeContext>(ctx: &mut C) -> Result<Arc<Value>, ThemeError> {
    Ok(Arc::clone(merged_resolved(ctx)?.data()))
}
