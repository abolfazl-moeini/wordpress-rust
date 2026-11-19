//! wp-admin/widgets.php with the block widgets editor
//! (widgets-form-blocks.php), for a classic theme that supports widgets.
use super::block_editor_settings::{EditorContext, get_block_editor_settings};
use super::edit_form_blocks::{
    block_categories, block_editor_rest_api_preload, enqueue_block_editor_assets_with, json,
};
use super::page::{self, Admin};
use super::{Result, menu, require_unhooked, text, unsupported};
use crate::Ctx;
use wprs_feeds::Response;
use wprs_php::{Key, PhpArray, Value};

/// get_legacy_widget_block_editor_settings().
fn legacy_widget_settings(ctx: &mut Ctx) -> Result<Vec<(String, Value)>> {
    require_unhooked(ctx, "widget_types_to_hide_from_legacy_widget_block")?;
    let hidden = [
        "pages",
        "calendar",
        "archives",
        "media_audio",
        "media_image",
        "media_gallery",
        "media_video",
        "search",
        "text",
        "categories",
        "recent-posts",
        "recent-comments",
        "rss",
        "tag_cloud",
        "custom_html",
        "block",
    ];
    let mut list = PhpArray::new();
    for (i, id) in hidden.iter().enumerate() {
        list.insert(Key::Int(i as i64), text(id.as_bytes()));
    }
    Ok(vec![(
        "widgetTypesToHideFromLegacyWidgetBlock".into(),
        Value::Array(list),
    )])
}

/// widgets-form-blocks.php up to admin-header.php; returns the page markup.
fn prepare(ctx: &mut Ctx, admin: &mut Admin) -> Result<String> {
    admin.block_editor = true;
    let paths: Vec<(String, &str)> = vec![
        ("/wp/v2/media".into(), "OPTIONS"),
        ("/wp/v2/widget-types?context=edit&per_page=-1".into(), "GET"),
        ("/wp/v2/sidebars?context=edit&per_page=-1".into(), "GET"),
        (
            "/wp/v2/widgets?context=edit&per_page=-1&_embed=about".into(),
            "GET",
        ),
    ];
    block_editor_rest_api_preload(ctx, admin, &paths)?;
    let mut custom = legacy_widget_settings(ctx)?;
    let styles = super::block_editor_settings::theme_styles(ctx)?;
    let mut items = PhpArray::new();
    for (i, style) in styles.into_iter().enumerate() {
        items.insert(Key::Int(i as i64), style);
    }
    custom.push(("styles".into(), Value::Array(items)));
    let context = EditorContext {
        name: "core/edit-widgets",
        post: None,
        post_id: None,
    };
    let settings = get_block_editor_settings(ctx, admin, &context, custom)?;
    admin.scripts.add_inline_script(
        "wp-edit-widgets",
        &format!(
            "wp.domReady( function() {{\n\t\t\twp.editWidgets.initialize( \"widgets-editor\", {} );\n\t\t}} );",
            json(&settings)?
        ),
        true,
    );
    // Preload server-registered block schemas; the classic themes register
    // no block types of their own.
    let data = wprs_blocks::editor_data::get();
    for hook in [
        "block_categories_all",
        "register_block_type_args",
        "block_type_metadata",
        "block_type_metadata_settings",
        "get_block_type_variations",
        "block_bindings_supported_attributes",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let mut definitions = data["definitions"].clone();
    definitions["core/template-part"]["variations"] =
        wprs_theme::block_templates::build_template_part_block_variations(ctx)
            .map_err(|e| e.to_string())?;
    let definitions = Value::from_json(definitions);
    admin.scripts.add_inline_script(
        "wp-blocks",
        &format!(
            "wp.blocks.unstable__bootstrapServerSideBlockDefinitions({});",
            json(&definitions)?
        ),
        true,
    );
    let sources = Value::from_json(data["bindings_sources"].clone());
    if !matches!(&sources, Value::Array(a) if a.is_empty()) {
        admin.scripts.add_inline_script(
            "wp-blocks",
            &format!(
                "for ( const source of {} ) {{ wp.blocks.registerBlockBindingsSource( source ); }}",
                json(&sources)?
            ),
            true,
        );
    }
    admin.scripts.add_inline_script(
        "wp-blocks",
        &format!("wp.blocks.setCategories( {} );", json(&block_categories())?),
        true,
    );
    admin.enqueue_script("wp-edit-widgets")?;
    admin.enqueue_script("admin-widgets")?;
    admin.enqueue_style("wp-edit-widgets")?;
    enqueue_block_editor_assets_with(ctx, admin, false)?;
    for hook in [
        "sidebar_admin_setup",
        "widgets_admin_page",
        "sidebar_admin_page",
        "block_widgets_no_javascript_message",
    ] {
        require_unhooked(ctx, hook)?;
    }
    // The Classic Widgets plugin is not installed: the install link.
    // esc_url( wp_nonce_url( self_admin_url( ... ), ... ) ).
    let url = crate::login::admin_url(
        ctx,
        "update.php?action=install-plugin&plugin=classic-widgets",
        "admin",
    )?;
    let nonce = super::page::nonce(ctx, "install-plugin_classic-widgets")?;
    let url = super::page::lossy(&url);
    let url = super::page::esc_url(ctx, format!("{url}&_wpnonce={nonce}").as_bytes())?;
    let message = format!(
        "The block widgets require JavaScript. Please enable JavaScript in your browser settings, or install the <a href=\"{url}\">Classic Widgets plugin</a>."
    );
    Ok(format!(
        "\n<div id=\"widgets-editor\" class=\"blocks-widgets-container\">\n\t\t<div class=\"wrap hide-if-js widgets-editor-no-js\">\n\t\t<h1 class=\"wp-heading-inline\">Widgets</h1>\n\t\t<div class=\"notice notice-error hide-if-js\"><p>{message}</p></div>\t</div>\n</div>\n\n"
    ))
}

/// The core widget classes' admin_print_scripts-widgets.php,
/// admin_head-widgets.php and admin_footer-widgets.php callbacks (the
/// media, text and custom HTML widgets): not ported yet.
fn core_widget_admin_hooks(_ctx: &mut Ctx, _admin: &mut Admin) -> Result<()> {
    unsupported("the core widgets' scripts, help and templates on widgets.php")
}

/// widgets.php after its permission and theme-support checks.
pub(crate) fn serve(ctx: &mut Ctx, mut admin: Admin) -> Result<Response> {
    admin.title = "Widgets".into();
    admin.parent_file = "themes.php".into();
    if !wprs_theme::classic::widgets::wp_use_widgets_block_editor(ctx).map_err(|e| e.to_string())? {
        return unsupported("the classic Widgets screen");
    }
    let content = prepare(ctx, &mut admin)?;
    core_widget_admin_hooks(ctx, &mut admin)?;
    let menu_html = menu::output(ctx, &mut admin)?;
    let mut body = page::header(ctx, &mut admin, &menu_html)?;
    body.extend(content.into_bytes());
    body.extend(page::footer(ctx, &mut admin)?);
    let headers = page::response_headers(ctx, &admin)?;
    Ok(Response {
        status: 200,
        headers,
        body,
    })
}
