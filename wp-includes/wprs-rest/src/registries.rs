//! Read-only registry endpoints: WP_REST_Menu_Locations_Controller and
//! WP_REST_Block_Pattern_Categories_Controller (rest-api/endpoints/).
//!
//! The bundled block theme registers no classic menu locations, and the
//! pattern categories are the core registrations of
//! block-patterns.php::_register_core_block_patterns_and_categories plus
//! Twenty Twenty-Five's functions.php ones, in registration order (en_US).
//! Another active theme or locale refuses.
use crate::{
    Matched, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, assoc, list,
    require_unhooked, text, unsupported,
};
use wprs_php::{PhpArray, Value};

const CATEGORIES: &[(&str, &str, &str)] = &[
    (
        "banner",
        "Banners",
        "Bold sections designed to showcase key content.",
    ),
    (
        "buttons",
        "Buttons",
        "Patterns that contain buttons and call to actions.",
    ),
    (
        "columns",
        "Columns",
        "Multi-column patterns with more complex layouts.",
    ),
    ("text", "Text", "Patterns containing mostly text."),
    (
        "query",
        "Posts",
        "Display your latest posts in lists, grids or other layouts.",
    ),
    (
        "featured",
        "Featured",
        "A set of high quality curated patterns.",
    ),
    (
        "call-to-action",
        "Call to action",
        "Sections whose purpose is to trigger a specific action.",
    ),
    (
        "team",
        "Team",
        "A variety of designs to display your team members.",
    ),
    (
        "testimonials",
        "Testimonials",
        "Share reviews and feedback about your brand/business.",
    ),
    (
        "services",
        "Services",
        "Briefly describe what your business does and how you can help.",
    ),
    ("contact", "Contact", "Display your contact information."),
    ("about", "About", "Introduce yourself."),
    ("portfolio", "Portfolio", "Showcase your latest work."),
    (
        "gallery",
        "Gallery",
        "Different layouts for displaying images.",
    ),
    (
        "media",
        "Media",
        "Different layouts containing video or audio.",
    ),
    ("videos", "Videos", "Different layouts containing videos."),
    ("audio", "Audio", "Different layouts containing audio."),
    (
        "posts",
        "Posts",
        "Display your latest posts in lists, grids or other layouts.",
    ),
    (
        "footer",
        "Footers",
        "A variety of footer designs displaying information and site navigation.",
    ),
    (
        "header",
        "Headers",
        "A variety of header designs displaying your site title and navigation.",
    ),
    (
        "navigation",
        "Navigation",
        "A variety of designs displaying site navigation.",
    ),
    (
        "twentytwentyfive_page",
        "Pages",
        "A collection of full page layouts.",
    ),
    (
        "twentytwentyfive_post-format",
        "Post formats",
        "A collection of post format patterns.",
    ),
];

fn require_bundled_theme<C: RestContext>(ctx: &mut C) -> Result<(), RestError> {
    match wprs_options::get(ctx, "stylesheet", None)? {
        Value::String(s) if s == b"twentytwentyfive" => {}
        _ => return unsupported("registries of themes other than Twenty Twenty-Five"),
    }
    match wprs_options::get(ctx, "WPLANG", None)? {
        Value::Bool(false) => Ok(()),
        Value::String(locale) if locale.is_empty() || locale == b"en_US" => Ok(()),
        _ => unsupported("translated registry labels"),
    }
}

/// WP_REST_Menu_Locations_Controller::check_has_read_only_access.
pub(crate) fn menu_locations_permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    require_unhooked(ctx, "rest_menu_read_access")?;
    if crate::can(ctx, b"edit_theme_options", &[])? {
        return Ok(Ok(()));
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_view",
        message: "Sorry, you are not allowed to view menu locations.",
        status: crate::auth_required_code(ctx),
    }))
}

/// WP_REST_Menu_Locations_Controller::get_items: get_registered_nav_menus()
/// is empty for the bundled block theme.
pub(crate) fn menu_locations<C: RestContext>(ctx: &mut C) -> Outcome {
    require_bundled_theme(ctx)?;
    Ok(Ok(RestResponse::new(Value::Array(PhpArray::new()))))
}

/// WP_REST_Menu_Locations_Controller::get_item: no location is registered.
pub(crate) fn menu_location<C: RestContext>(ctx: &mut C, matched: &Matched) -> Outcome {
    require_bundled_theme(ctx)?;
    let _ = matched.param("location");
    Ok(Err(RestErrorResponse {
        code: "rest_menu_location_invalid",
        message: "Invalid menu location.",
        status: 404,
    }))
}

/// WP_REST_Block_Pattern_Categories_Controller::get_items_permissions_check:
/// edit_posts, or any REST post type's edit_posts capability.
pub(crate) fn pattern_categories_permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    for cap in [
        b"edit_posts".as_slice(),
        b"edit_pages",
        b"edit_theme_options",
    ] {
        if crate::can(ctx, cap, &[])? {
            return Ok(Ok(()));
        }
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_view",
        message: "Sorry, you are not allowed to view the registered block pattern categories.",
        status: crate::auth_required_code(ctx),
    }))
}

/// WP_REST_Block_Pattern_Categories_Controller::get_items.
pub(crate) fn pattern_categories<C: RestContext>(ctx: &mut C) -> Outcome {
    require_bundled_theme(ctx)?;
    let items = CATEGORIES
        .iter()
        .map(|(name, label, description)| {
            assoc(vec![
                ("name", text(name.as_bytes())),
                ("label", text(label.as_bytes())),
                ("description", text(description.as_bytes())),
            ])
        })
        .collect();
    Ok(Ok(RestResponse::new(list(items))))
}
