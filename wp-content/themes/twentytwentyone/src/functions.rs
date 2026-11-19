//! functions.php and the files it requires: inc/template-functions.php,
//! inc/menu-functions.php, inc/block-patterns.php, inc/block-styles.php and
//! the Custom_Colors, Customize and Dark_Mode classes.
use crate::VERSION;
use serde_json::json;
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::classic::{
    self, add_action, add_filter, conditional, echo,
    head::{self, Script},
    menus, mods, supports, widgets,
};
use wprs_theme::{ThemeContext, ThemeError};

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn json(value: serde_json::Value) -> Value {
    Value::from_json(value)
}

fn text(value: &str) -> Value {
    Value::String(value.as_bytes().to_vec())
}

/// functions.php, run before `after_setup_theme`.
pub fn functions_php<C: ThemeContext + 'static>(ctx: &mut C) -> Result<(), ThemeError> {
    // WordPress 7.1 is newer than 5.3: inc/back-compat.php is not loaded.
    add_action(
        ctx,
        "after_setup_theme",
        "twenty_twenty_one_setup",
        10,
        setup,
    );
    add_action(
        ctx,
        "widgets_init",
        "twenty_twenty_one_widgets_init",
        10,
        widgets_init,
    );
    add_action(
        ctx,
        "after_setup_theme",
        "twenty_twenty_one_content_width",
        0,
        content_width,
    );
    add_action(
        ctx,
        "wp_enqueue_scripts",
        "twenty_twenty_one_scripts",
        10,
        scripts,
    );
    add_action(
        ctx,
        "enqueue_block_editor_assets",
        "twentytwentyone_block_editor_script",
        10,
        editor_only,
    );
    add_action(
        ctx,
        "wp_enqueue_scripts",
        "twenty_twenty_one_non_latin_languages",
        10,
        non_latin_languages,
    );
    // classes/class-twenty-twenty-one-custom-colors.php: new Twenty_Twenty_One_Custom_Colors().
    add_action(
        ctx,
        "wp_enqueue_scripts",
        "Twenty_Twenty_One_Custom_Colors::custom_color_variables",
        10,
        custom_color_variables,
    );
    add_filter(
        ctx,
        "body_class",
        "Twenty_Twenty_One_Custom_Colors::body_class",
        10,
        1,
        custom_colors_body_class,
    );
    template_functions(ctx);
    menu_functions(ctx);
    // classes/class-twenty-twenty-one-customize.php: new Twenty_Twenty_One_Customize().
    add_action(
        ctx,
        "customize_register",
        "Twenty_Twenty_One_Customize::register",
        10,
        editor_only,
    );
    // inc/block-patterns.php and inc/block-styles.php register patterns and
    // block styles on `init`. Those registries are only read by the editor
    // and the REST API, which refuse classic themes; the front end never
    // reads them.
    add_action(
        ctx,
        "init",
        "twenty_twenty_one_register_block_pattern_category",
        10,
        registries_not_read,
    );
    add_action(
        ctx,
        "init",
        "twenty_twenty_one_register_block_pattern",
        10,
        registries_not_read,
    );
    add_action(
        ctx,
        "init",
        "twenty_twenty_one_register_block_styles",
        10,
        registries_not_read,
    );
    dark_mode(ctx);
    add_action(
        ctx,
        "customize_preview_init",
        "twentytwentyone_customize_preview_init",
        10,
        editor_only,
    );
    add_action(
        ctx,
        "customize_controls_enqueue_scripts",
        "twentytwentyone_customize_controls_enqueue_scripts",
        10,
        editor_only,
    );
    Ok(())
}

/// Callbacks for the editor, Customizer and dashboard, which are not part
/// of the front end.
fn editor_only<C: ThemeContext>(_: &mut C) -> Result<(), ThemeError> {
    unsupported("Twenty Twenty-One editor, Customizer and dashboard callbacks")
}

fn registries_not_read<C: ThemeContext>(_: &mut C) -> Result<(), ThemeError> {
    Ok(())
}

/// twenty_twenty_one_setup().
fn setup<C: ThemeContext + 'static>(ctx: &mut C) -> Result<(), ThemeError> {
    supports::add_theme_support(ctx, "automatic-feed-links", Vec::new())?;
    supports::add_theme_support(ctx, "title-tag", Vec::new())?;
    supports::add_theme_support(
        ctx,
        "post-formats",
        vec![json(json!([
            "link", "aside", "gallery", "image", "quote", "status", "video", "audio", "chat"
        ]))],
    )?;
    supports::add_theme_support(ctx, "post-thumbnails", Vec::new())?;
    classic::set_post_thumbnail_size(ctx, 1568, 9999, false);
    menus::register_nav_menus(
        ctx,
        &[("primary", "Primary menu"), ("footer", "Secondary menu")],
    )?;
    supports::add_theme_support(
        ctx,
        "html5",
        vec![json(json!([
            "comment-form",
            "comment-list",
            "gallery",
            "caption",
            "style",
            "script",
            "navigation-widgets"
        ]))],
    )?;
    supports::add_theme_support(
        ctx,
        "custom-logo",
        vec![json(json!({
            "height": 100,
            "width": 300,
            "flex-width": true,
            "flex-height": true,
            "unlink-homepage-logo": true
        }))],
    )?;
    supports::add_theme_support(ctx, "customize-selective-refresh-widgets", Vec::new())?;
    supports::add_theme_support(ctx, "wp-block-styles", Vec::new())?;
    supports::add_theme_support(ctx, "align-wide", Vec::new())?;
    supports::add_theme_support(ctx, "editor-styles", Vec::new())?;
    let background = mods::get_theme_mod(ctx, "background_color", text("D1E4DD"))?;
    if 127 > relative_luminance_from_hex(&background)? {
        supports::add_theme_support(ctx, "dark-editor-style", Vec::new())?;
    }
    classic::add_editor_style(ctx, "./assets/css/style-editor.css")?;
    supports::add_theme_support(
        ctx,
        "editor-font-sizes",
        vec![json(json!([
            {"name": "Extra small", "shortName": "XS", "size": 16, "slug": "extra-small"},
            {"name": "Small", "shortName": "S", "size": 18, "slug": "small"},
            {"name": "Normal", "shortName": "M", "size": 20, "slug": "normal"},
            {"name": "Large", "shortName": "L", "size": 24, "slug": "large"},
            {"name": "Extra large", "shortName": "XL", "size": 40, "slug": "extra-large"},
            {"name": "Huge", "shortName": "XXL", "size": 96, "slug": "huge"},
            {"name": "Gigantic", "shortName": "XXXL", "size": 144, "slug": "gigantic"}
        ]))],
    )?;
    supports::add_theme_support(
        ctx,
        "custom-background",
        vec![json(json!({"default-color": "d1e4dd"}))],
    )?;
    let (black, dark_gray, gray, green, blue, purple, red, orange, yellow, white) = (
        "#000000", "#28303D", "#39414D", "#D1E4DD", "#D1DFE4", "#D1D1E4", "#E4D1D1", "#E4DAD1",
        "#EEEADD", "#FFFFFF",
    );
    supports::add_theme_support(
        ctx,
        "editor-color-palette",
        vec![json(json!([
            {"name": "Black", "slug": "black", "color": black},
            {"name": "Dark gray", "slug": "dark-gray", "color": dark_gray},
            {"name": "Gray", "slug": "gray", "color": gray},
            {"name": "Green", "slug": "green", "color": green},
            {"name": "Blue", "slug": "blue", "color": blue},
            {"name": "Purple", "slug": "purple", "color": purple},
            {"name": "Red", "slug": "red", "color": red},
            {"name": "Orange", "slug": "orange", "color": orange},
            {"name": "Yellow", "slug": "yellow", "color": yellow},
            {"name": "White", "slug": "white", "color": white}
        ]))],
    )?;
    let gradient = |from: &str, to: &str| format!("linear-gradient(160deg, {from} 0%, {to} 100%)");
    supports::add_theme_support(
        ctx,
        "editor-gradient-presets",
        vec![json(json!([
            {"name": "Purple to yellow", "gradient": gradient(purple, yellow), "slug": "purple-to-yellow"},
            {"name": "Yellow to purple", "gradient": gradient(yellow, purple), "slug": "yellow-to-purple"},
            {"name": "Green to yellow", "gradient": gradient(green, yellow), "slug": "green-to-yellow"},
            {"name": "Yellow to green", "gradient": gradient(yellow, green), "slug": "yellow-to-green"},
            {"name": "Red to yellow", "gradient": gradient(red, yellow), "slug": "red-to-yellow"},
            {"name": "Yellow to red", "gradient": gradient(yellow, red), "slug": "yellow-to-red"},
            {"name": "Purple to red", "gradient": gradient(purple, red), "slug": "purple-to-red"},
            {"name": "Red to purple", "gradient": gradient(red, purple), "slug": "red-to-purple"}
        ]))],
    )?;
    // is_customize_preview() is false on the front end: no starter content.
    supports::add_theme_support(ctx, "responsive-embeds", Vec::new())?;
    supports::add_theme_support(ctx, "custom-line-height", Vec::new())?;
    supports::add_theme_support(ctx, "link-color", Vec::new())?;
    supports::add_theme_support(ctx, "custom-spacing", Vec::new())?;
    supports::add_theme_support(ctx, "custom-units", Vec::new())?;
    add_filter(
        ctx,
        "rss_widget_feed_link",
        "__return_empty_string",
        10,
        1,
        |_: &mut C, _: &[Value]| Ok(text("")),
    );
    Ok(())
}

/// twenty_twenty_one_widgets_init().
fn widgets_init<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let mut args = PhpArray::new();
    for (name, value) in [
        ("name", "Footer"),
        ("id", "sidebar-1"),
        ("description", "Add widgets here to appear in your footer."),
        (
            "before_widget",
            "<section id=\"%1$s\" class=\"widget %2$s\">",
        ),
        ("after_widget", "</section>"),
        ("before_title", "<h2 class=\"widget-title\">"),
        ("after_title", "</h2>"),
    ] {
        args.insert(Key::from_bytes(name.as_bytes().to_vec()), text(value));
    }
    widgets::register_sidebar(ctx, args)?;
    Ok(())
}

/// twenty_twenty_one_content_width().
fn content_width<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let width =
        wprs_hooks::apply_filters(ctx, "twenty_twenty_one_content_width", Value::Int(750), &[]);
    classic::take_hook_error(ctx)?;
    let Value::Int(width) = width else {
        return unsupported("non-integer twenty_twenty_one_content_width results");
    };
    ctx.theme_state().classic.content_width = Some(width);
    Ok(())
}

fn template_uri<C: ThemeContext>(ctx: &mut C, path: &str) -> Result<Vec<u8>, ThemeError> {
    let uri = wprs_theme::patterns::template_directory_uri(ctx)?;
    Ok(format!("{uri}{path}").into_bytes())
}

/// twenty_twenty_one_scripts().
fn scripts<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let style = template_uri(ctx, "/style.css")?;
    head::wp_enqueue_style(
        ctx,
        "twenty-twenty-one-style",
        Some(&style),
        &[],
        Some(VERSION),
        "all",
    )?;
    head::wp_style_add_rtl(ctx, "twenty-twenty-one-style")?;
    let print = template_uri(ctx, "/assets/css/print.css")?;
    head::wp_enqueue_style(
        ctx,
        "twenty-twenty-one-print-style",
        Some(&print),
        &[],
        Some(VERSION),
        "print",
    )?;
    if conditional::is_singular(ctx)?
        && conditional::comments_open(ctx)?
        && wprs_options::get(ctx, "thread_comments", None)?.to_bool()
    {
        head::wp_enqueue_script(ctx, None, "comment-reply")?;
    }
    for handle in [
        "twenty-twenty-one-ie11-polyfills-asset",
        "twenty-twenty-one-ie11-polyfills",
    ] {
        head::wp_register_script(
            ctx,
            Script {
                handle: handle.into(),
                src: None,
                deps: Vec::new(),
                ver: Some(VERSION.into()),
                in_footer: true,
                strategy: None,
            },
        );
    }
    if menus::has_nav_menu(ctx, "primary")? {
        let src = template_uri(ctx, "/assets/js/primary-navigation.js")?;
        head::wp_enqueue_script(
            ctx,
            Some(Script {
                handle: "twenty-twenty-one-primary-navigation-script".into(),
                src: Some(src),
                deps: Vec::new(),
                ver: Some(VERSION.into()),
                in_footer: false,
                strategy: Some("defer"),
            }),
            "twenty-twenty-one-primary-navigation-script",
        )?;
    }
    let src = template_uri(ctx, "/assets/js/responsive-embeds.js")?;
    head::wp_enqueue_script(
        ctx,
        Some(Script {
            handle: "twenty-twenty-one-responsive-embeds-script".into(),
            src: Some(src),
            deps: Vec::new(),
            ver: Some(VERSION.into()),
            in_footer: true,
            strategy: None,
        }),
        "twenty-twenty-one-responsive-embeds-script",
    )
}

/// twenty_twenty_one_non_latin_languages(): no fallback fonts for en-US.
fn non_latin_languages<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let locale = wprs_theme::classic::general::get_bloginfo(ctx, "language")?;
    if locale != b"en-US" {
        return unsupported("Twenty Twenty-One non-Latin font fallbacks");
    }
    Ok(())
}

/// Twenty_Twenty_One_Custom_Colors::get_relative_luminance_from_hex().
pub fn relative_luminance_from_hex(hex: &Value) -> Result<i64, ThemeError> {
    let Value::String(hex) = hex else {
        return unsupported("non-string background colors");
    };
    let mut hex: Vec<u8> = hex.iter().copied().skip_while(|c| *c == b'#').collect();
    if hex.len() == 3 {
        hex = vec![hex[0], hex[0], hex[1], hex[1], hex[2], hex[2]];
    }
    // hexdec() ignores characters that are not hexadecimal digits.
    let hexdec = |part: &[u8]| -> f64 {
        part.iter()
            .filter_map(|c| (*c as char).to_digit(16))
            .fold(0.0, |acc, d| acc * 16.0 + f64::from(d))
    };
    let part = |from: usize| hex.get(from..(from + 2).min(hex.len())).unwrap_or(&[]);
    let lum = 0.2126 * hexdec(part(0)) + 0.7152 * hexdec(part(2)) + 0.0722 * hexdec(part(4));
    Ok(lum.round() as i64)
}

fn background_color<C: ThemeContext>(ctx: &mut C) -> Result<Value, ThemeError> {
    mods::get_theme_mod(ctx, "background_color", text("D1E4DD"))
}

/// Twenty_Twenty_One_Custom_Colors::custom_color_variables().
fn custom_color_variables<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let background = background_color(ctx)?;
    let Value::String(color) = &background else {
        return unsupported("non-string background colors");
    };
    if !color.eq_ignore_ascii_case(b"d1e4dd") {
        return unsupported("Twenty Twenty-One custom background color variables");
    }
    Ok(())
}

fn push_class(classes: &Value, class: &str) -> Result<Value, ThemeError> {
    let Value::Array(classes) = classes else {
        return unsupported("non-array class lists");
    };
    let mut classes = classes.clone();
    let next = classes
        .iter()
        .filter_map(|(k, _)| match k {
            Key::Int(n) => Some(*n + 1),
            Key::String(_) => None,
        })
        .max()
        .unwrap_or(0)
        .max(0);
    classes.insert(Key::Int(next), text(class));
    Ok(Value::Array(classes))
}

/// Twenty_Twenty_One_Custom_Colors::body_class().
fn custom_colors_body_class<C: ThemeContext>(
    ctx: &mut C,
    args: &[Value],
) -> Result<Value, ThemeError> {
    let background = background_color(ctx)?;
    let luminance = relative_luminance_from_hex(&background)?;
    let mut classes = args.first().cloned().unwrap_or(Value::Null);
    classes = push_class(
        &classes,
        if 127 > luminance {
            "is-dark-theme"
        } else {
            "is-light-theme"
        },
    )?;
    if 225 <= luminance {
        classes = push_class(&classes, "has-background-white")?;
    }
    Ok(classes)
}

/// inc/template-functions.php.
fn template_functions<C: ThemeContext + 'static>(ctx: &mut C) {
    add_filter(
        ctx,
        "body_class",
        "twenty_twenty_one_body_classes",
        10,
        1,
        body_classes,
    );
    add_filter(
        ctx,
        "post_class",
        "twenty_twenty_one_post_classes",
        10,
        3,
        |_, args| push_class(&args.first().cloned().unwrap_or(Value::Null), "entry"),
    );
    add_action(
        ctx,
        "wp_head",
        "twenty_twenty_one_pingback_header",
        10,
        pingback_header,
    );
    add_action(
        ctx,
        "wp_footer",
        "twenty_twenty_one_supports_js",
        10,
        supports_js,
    );
    add_filter(
        ctx,
        "comment_form_defaults",
        "twenty_twenty_one_comment_form_defaults",
        10,
        1,
        |_, _| unsupported("twenty_twenty_one_comment_form_defaults"),
    );
    add_filter(
        ctx,
        "excerpt_more",
        "twenty_twenty_one_continue_reading_link_excerpt",
        10,
        1,
        crate::template_tags::continue_reading_link_excerpt,
    );
    add_filter(
        ctx,
        "the_content_more_link",
        "twenty_twenty_one_continue_reading_link",
        10,
        1,
        crate::template_tags::continue_reading_link,
    );
    add_filter(
        ctx,
        "the_title",
        "twenty_twenty_one_post_title",
        10,
        1,
        |_, args| {
            let title = args.first().cloned().unwrap_or(Value::Null);
            // '' === $title: only an empty string.
            Ok(if title == text("") {
                text("Untitled")
            } else {
                title
            })
        },
    );
    add_filter(
        ctx,
        "get_calendar",
        "twenty_twenty_one_change_calendar_nav_arrows",
        10,
        1,
        |_, _| unsupported("twenty_twenty_one_change_calendar_nav_arrows"),
    );
    add_filter(
        ctx,
        "the_password_form",
        "twenty_twenty_one_password_form",
        10,
        2,
        |_, _| unsupported("twenty_twenty_one_password_form"),
    );
    add_filter(
        ctx,
        "wp_get_attachment_image_attributes",
        "twenty_twenty_one_get_attachment_image_attributes",
        10,
        3,
        crate::template_tags::attachment_image_attributes,
    );
}

/// twenty_twenty_one_body_classes().
fn body_classes<C: ThemeContext>(ctx: &mut C, args: &[Value]) -> Result<Value, ThemeError> {
    let mut classes = push_class(&args.first().cloned().unwrap_or(Value::Null), "no-js")?;
    classes = push_class(
        &classes,
        if conditional::is_singular(ctx)? {
            "singular"
        } else {
            "hfeed"
        },
    )?;
    if menus::has_nav_menu(ctx, "primary")? {
        classes = push_class(&classes, "has-main-navigation")?;
    }
    if !widgets::is_active_sidebar(ctx, "sidebar-1")? {
        classes = push_class(&classes, "no-widgets")?;
    }
    Ok(classes)
}

/// twenty_twenty_one_pingback_header().
fn pingback_header<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    if conditional::is_singular(ctx)? && conditional::pings_open(ctx)? {
        return unsupported("the pingback link");
    }
    Ok(())
}

/// twenty_twenty_one_supports_js().
fn supports_js<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let js =
        "document.body.classList.remove('no-js');\n//# sourceURL=twenty_twenty_one_supports_js";
    let tag = wprs_theme::classic::head::wp_get_inline_script_tag(ctx, js)?;
    echo(ctx, tag);
    Ok(())
}

/// inc/menu-functions.php: the walker filters run only inside wp_nav_menu().
fn menu_functions<C: ThemeContext + 'static>(ctx: &mut C) {
    add_filter(
        ctx,
        "walker_nav_menu_start_el",
        "twenty_twenty_one_add_sub_menu_toggle",
        10,
        4,
        |_, _| unsupported("twenty_twenty_one_add_sub_menu_toggle"),
    );
    add_filter(
        ctx,
        "walker_nav_menu_start_el",
        "twenty_twenty_one_nav_menu_social_icons",
        10,
        4,
        |_, _| unsupported("twenty_twenty_one_nav_menu_social_icons"),
    );
    add_filter(
        ctx,
        "nav_menu_item_args",
        "twenty_twenty_one_add_menu_description_args",
        10,
        3,
        |_, _| unsupported("twenty_twenty_one_add_menu_description_args"),
    );
}

/// Twenty_Twenty_One_Dark_Mode::switch_should_render().
fn dark_mode_switch_renders<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    let respect = mods::get_theme_mod(ctx, "respect_user_color_preference", Value::Bool(false))?;
    if !respect.to_bool() {
        return Ok(false);
    }
    // $is_IE: the request's User-Agent.
    unsupported("the Twenty Twenty-One dark mode switch")
}

/// classes/class-twenty-twenty-one-dark-mode.php: new Twenty_Twenty_One_Dark_Mode().
fn dark_mode<C: ThemeContext + 'static>(ctx: &mut C) {
    add_action(
        ctx,
        "wp_enqueue_scripts",
        "Twenty_Twenty_One_Dark_Mode::enqueue_scripts",
        10,
        |ctx| {
            dark_mode_switch_renders(ctx)?;
            Ok(())
        },
    );
    add_action(
        ctx,
        "customize_controls_enqueue_scripts",
        "Twenty_Twenty_One_Dark_Mode::customize_controls_enqueue_scripts",
        10,
        editor_only,
    );
    add_action(
        ctx,
        "customize_register",
        "Twenty_Twenty_One_Dark_Mode::customizer_controls",
        10,
        editor_only,
    );
    add_filter(
        ctx,
        "twentytwentyone_html_classes",
        "Twenty_Twenty_One_Dark_Mode::html_classes",
        10,
        1,
        |ctx, args| {
            dark_mode_switch_renders(ctx)?;
            Ok(args.first().cloned().unwrap_or(Value::Null))
        },
    );
    add_filter(
        ctx,
        "admin_body_class",
        "Twenty_Twenty_One_Dark_Mode::admin_body_classes",
        10,
        1,
        |_, _| unsupported("Twenty Twenty-One dashboard body classes"),
    );
    add_action(
        ctx,
        "wp_footer",
        "Twenty_Twenty_One_Dark_Mode::the_switch",
        10,
        |ctx| {
            dark_mode_switch_renders(ctx)?;
            Ok(())
        },
    );
    add_action(
        ctx,
        "admin_init",
        "Twenty_Twenty_One_Dark_Mode::add_privacy_policy_content",
        10,
        editor_only,
    );
}
