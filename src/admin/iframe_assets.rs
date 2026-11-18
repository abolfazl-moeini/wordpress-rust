//! _wp_get_iframed_editor_assets() (wp-includes/block-editor.php): the
//! styles and scripts the block editor's content iframe loads.
use super::page::{Admin, lossy};
use super::{Result, require_unhooked, text};
use crate::Ctx;
use wprs_php::{Key, PhpArray, Value};

/// enqueue_block_styles_assets(): register_block_style() inline styles go
/// to wp-block-library (block assets are not loaded on demand in the
/// admin). The style objects are shared with the page's registry, so the
/// page's wp-block-library item receives them too.
pub(crate) fn enqueue_block_styles_assets(
    ctx: &mut Ctx,
    styles: &mut wprs_scripts::Dependencies,
) -> Result<()> {
    let theme = wprs_theme::bundled::active(ctx).map_err(|e| e.to_string())?;
    for (_, css) in theme.block_styles {
        styles.add_inline_style("wp-block-library", css);
    }
    Ok(())
}

pub(crate) fn iframed_editor_assets(ctx: &mut Ctx, admin: &mut Admin) -> Result<Value> {
    for hook in [
        "enqueue_block_assets",
        "wp_print_styles",
        "wp_print_scripts",
        "wp_print_footer_scripts",
        "style_loader_tag",
        "script_loader_tag",
    ] {
        require_unhooked(ctx, hook)?;
    }
    // New WP_Styles/WP_Scripts sharing the registered items.
    let mut styles = admin.styles.clone();
    styles.queue.clear();
    styles.done = vec!["wp-reset-editor-styles".into()];
    let mut scripts = admin.scripts.clone();
    scripts.queue.clear();
    scripts.done.clear();
    scripts.enqueue("wp-polyfill").map_err(|e| e.to_string())?;
    styles
        .enqueue("wp-edit-blocks")
        .map_err(|e| e.to_string())?;
    // enqueue_block_assets with block editor scripts disabled:
    // wp_enqueue_registered_block_scripts_and_styles enqueues each block
    // type's style handles (wp-block-library for core blocks in the admin;
    // the legacy comments block's own handles are unregistered there) and
    // no script handles; enqueue_block_styles_assets adds inline styles.
    styles
        .enqueue("wp-block-library")
        .map_err(|e| e.to_string())?;
    enqueue_block_styles_assets(ctx, &mut styles)?;
    enqueue_block_styles_assets(ctx, &mut admin.styles)?;
    // Each block type's editor_style_handles: wp-edit-blocks in the admin.
    let settings = wprs_scripts::script_concat_settings(ctx, true).map_err(|e| e.to_string())?;
    let plain = wprs_scripts::ConcatSettings {
        concatenate_scripts: false,
        ..settings
    };
    let mut out = Vec::new();
    wprs_scripts::print_admin_styles(ctx, &mut styles, &plain, &mut out)
        .map_err(|e| e.to_string())?;
    out.extend(wprs_theme::page::admin_font_faces(ctx).map_err(|e| e.to_string())?);
    let styles_html = out;
    let mut out = Vec::new();
    wprs_scripts::wp_print_head_scripts(ctx, &mut scripts, &settings, &mut out)
        .map_err(|e| e.to_string())?;
    wprs_scripts::wp_print_footer_scripts(ctx, &mut scripts, &mut styles, &settings, &mut out)
        .map_err(|e| e.to_string())?;
    let mut array = PhpArray::new();
    array.insert(Key::from_bytes(b"styles".to_vec()), text(&styles_html));
    array.insert(Key::from_bytes(b"scripts".to_vec()), text(&out));
    let _ = lossy;
    Ok(Value::Array(array))
}
