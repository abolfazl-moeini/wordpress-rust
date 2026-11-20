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

/// WP_Duotone::get_all_global_style_block_names: block name => duotone
/// preset slug for every styles block node whose filter.duotone is a preset
/// reference ('var:preset|duotone|x' or 'var(--wp--preset--duotone--x)').
pub fn duotone_block_names<C: ThemeContext>(
    ctx: &mut C,
) -> Result<Arc<Vec<(String, String)>>, ThemeError> {
    if let Some(names) = &ctx.theme_state().duotone_block_names {
        return Ok(names.clone());
    }
    let data = data(ctx)?;
    let mut names: Vec<(String, String)> = Vec::new();
    for (name, path) in crate::stylesheet::duotone_block_nodes(&data)? {
        let mut value = &*data;
        for key in path.iter().map(String::as_str).chain(["filter", "duotone"]) {
            value = &value[key];
        }
        // Only a string (preset reference) counts, not custom colors.
        let Some(attr) = value.as_str().filter(|v| !v.is_empty() && *v != "0") else {
            continue;
        };
        let slug = wprs_php::pcre::preg_match(
            br"/(?|var:preset\|duotone\|(\S+)|var\(--wp--preset--duotone--(\S+)\))/",
            attr.as_bytes(),
        )
        .map_err(|e| ThemeError::Unsupported(format!("{e:?}")))?
        .and_then(|groups| groups.get(1).copied().flatten())
        .map(|(start, end)| attr[start..end].to_owned())
        .unwrap_or_default();
        if !slug.is_empty() && slug != "0" && slug != attr {
            match names.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 = slug,
                None => names.push((name, slug)),
            }
        }
    }
    let names = Arc::new(names);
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
