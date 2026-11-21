//! WP_REST_Themes_Controller for the installed themes (the bundled block
//! themes and configured/active compiled classic themes): the collection
//! (`/wp/v2/themes`), single item (`/wp/v2/themes/<stylesheet>`), and their
//! permission checks.
use crate::url::rest_url;
use crate::{
    Links, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link, assoc, can,
    for_collection, list, require_unhooked, text, unsupported,
};
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::bundled::{self, Bundled};
use wprs_theme::theme_info::{TAG_NAMES, style_header, theme_support};

const ITEM: &str = r#"/wp/v2/themes/(?P<stylesheet>[^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)"#;

/// An installed theme's files the controller reads.
#[derive(Clone, Copy)]
pub(crate) struct Source {
    stylesheet: &'static str,
    style_css: &'static str,
    /// WP_Theme::get_screenshot( 'relative' ).
    screenshot: &'static str,
    bundled: Option<&'static Bundled>,
}

impl Source {
    fn of_bundled(theme: &'static Bundled) -> Self {
        Self {
            stylesheet: theme.stylesheet,
            style_css: theme.style_css,
            screenshot: theme.screenshot,
            bundled: Some(theme),
        }
    }
}

fn classic_screenshot(files: &[&'static str]) -> Result<&'static str, RestError> {
    ["png", "gif", "jpg", "jpeg", "webp"]
        .iter()
        .find_map(|ext| {
            files
                .iter()
                .find(|f| f.strip_prefix("screenshot.") == Some(ext))
                .copied()
        })
        .ok_or_else(|| RestError::Unsupported("classic themes without a screenshot".into()))
}

fn current<C: RestContext + 'static>(ctx: &mut C) -> Result<Source, RestError> {
    let (stylesheet, bundled) = crate::global_styles::current_theme(ctx)?;
    if let Some(theme) = bundled {
        return Ok(Source::of_bundled(theme));
    }
    let Some(active) = wprs_theme::classic::active(ctx)? else {
        return unsupported("the themes controller without an active theme");
    };
    if active.is_child_theme() {
        return unsupported("child themes in the themes controller");
    }
    let theme = active.stylesheet;
    let screenshot = classic_screenshot(theme.files())?;
    Ok(Source {
        stylesheet,
        style_css: theme.style_css(),
        screenshot,
        bundled: None,
    })
}

/// The installed themes in search_theme_directories() order (asort by
/// "<stylesheet>/style.css"). When `sync_transient` is true (wp_get_themes),
/// also maintains the `theme_roots` site transient as search_theme_directories
/// does.
fn installed<C: RestContext + 'static>(
    ctx: &mut C,
    sync_transient: bool,
) -> Result<Vec<Source>, RestError> {
    if sync_transient {
        require_unhooked(ctx, "wp_cache_themes_persistently")?;
    }
    let mut themes: Vec<Source> = bundled::ALL.iter().map(|t| Source::of_bundled(t)).collect();
    let active = wprs_theme::classic::active(ctx)?;
    if active.is_some_and(|a| a.is_child_theme()) {
        return unsupported("child themes in the themes controller");
    }
    let configured = ctx.installed_classic_themes().to_vec();
    for theme in ctx.classic_themes() {
        let named = configured.iter().any(|n| n == theme.stylesheet());
        if !named && active.is_none_or(|a| a.stylesheet.stylesheet() != theme.stylesheet()) {
            continue;
        }
        themes.push(Source {
            stylesheet: theme.stylesheet(),
            style_css: theme.style_css(),
            screenshot: classic_screenshot(theme.files())?,
            bundled: None,
        });
    }
    themes.sort_by_key(|t| format!("{}/style.css", t.stylesheet));
    if sync_transient {
        let mut roots = PhpArray::new();
        for theme in &themes {
            roots.insert(
                Key::from_bytes(theme.stylesheet.as_bytes().to_vec()),
                Value::String(b"/themes".to_vec()),
            );
        }
        let roots = Value::Array(roots);
        let stored = wprs_options::site_transients::get(ctx, "theme_roots")?;
        if stored != roots {
            wprs_options::site_transients::set(ctx, "theme_roots", roots, &Value::Int(1800))?;
        }
    }
    Ok(themes)
}

/// WP_REST_Themes_Controller::_sanitize_stylesheet_callback: urldecode().
fn decode_stylesheet(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if raw[i] == b'%'
            && i + 2 < raw.len()
            && let (Some(hi), Some(lo)) = (hex_nibble(raw[i + 1]), hex_nibble(raw[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    out
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// check_read_active_theme_permission.
fn read_active_permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if can(ctx, b"edit_posts", &[])? {
        return Ok(Ok(()));
    }
    for name in crate::discovery::show_in_rest_types() {
        let Some(args) = crate::type_objects::post_type_args(name) else {
            return unsupported(format!("post type caps of {name}"));
        };
        let cap = crate::type_objects::edit_posts_cap(args);
        if can(ctx, cap.as_bytes(), &[])? {
            return Ok(Ok(()));
        }
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_view_active_theme",
        message: "Sorry, you are not allowed to view the active theme.",
        status: crate::auth_required_code(ctx),
    }))
}

/// get_item_permissions_check.
pub(crate) fn item_permission<C: RestContext>(
    ctx: &mut C,
    matched: &crate::Matched,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if can(ctx, b"switch_themes", &[])? || can(ctx, b"manage_network_themes", &[])? {
        return Ok(Ok(()));
    }
    let (stylesheet, _) = crate::global_styles::current_theme(ctx)?;
    let requested = decode_stylesheet(matched.param("stylesheet").unwrap_or_default());
    if requested == stylesheet.as_bytes() {
        return read_active_permission(ctx);
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_view_themes",
        message: "Sorry, you are not allowed to view themes.",
        status: crate::auth_required_code(ctx),
    }))
}

/// `$request['status']` after rest_sanitize_array: Some(list) when given.
fn status(q: &crate::params::Query) -> Option<&[Vec<u8>]> {
    q.list("status")
}

/// get_items_permissions_check.
pub(crate) fn items_permission<C: RestContext>(
    ctx: &mut C,
    q: &crate::params::Query,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    // manage_network_themes maps to do_not_allow on a single site except
    // for super admins, who already pass switch_themes.
    if can(ctx, b"switch_themes", &[])? || can(ctx, b"manage_network_themes", &[])? {
        return Ok(Ok(()));
    }
    require_unhooked(ctx, "rest_themes_collection_params")?;
    if status(q).is_some_and(|s| s.len() == 1 && s[0] == b"active") {
        return read_active_permission(ctx);
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_view_themes",
        message: "Sorry, you are not allowed to view themes.",
        status: crate::auth_required_code(ctx),
    }))
}

/// wp_kses() with the header tag lists, for header text without markup or
/// character references (which it leaves unchanged).
fn kses_plain(value: &str) -> Result<String, RestError> {
    if value.contains(['<', '>', '&']) {
        return unsupported("theme headers with markup or character references");
    }
    Ok(value.to_string())
}

fn sanitize_url<C: RestContext>(ctx: &mut C, value: &str) -> Result<Vec<u8>, RestError> {
    match wprs_formatting::url::sanitize_url(ctx, text(value.as_bytes()), Value::Null) {
        Ok(Value::String(url)) => Ok(url),
        Ok(_) => unsupported("non-string sanitized theme URL"),
        Err(error) => unsupported(error.to_string()),
    }
}

fn esc_url<C: RestContext>(ctx: &mut C, value: &[u8]) -> Result<Vec<u8>, RestError> {
    Ok(wprs_feeds::content::esc_url(ctx, value)?)
}

/// WP_Theme::get( $header ) for the string headers (sanitize_header).
fn header<C: RestContext>(ctx: &mut C, theme: Source, name: &str) -> Result<Vec<u8>, RestError> {
    let value = style_header(theme.style_css, name);
    Ok(match name {
        "Name" | "Author" | "Description" => kses_plain(&value)?.into_bytes(),
        "ThemeURI" | "AuthorURI" => sanitize_url(ctx, &value)?,
        "Version" | "RequiresWP" | "RequiresPHP" | "TextDomain" => {
            if value.contains('<') {
                return unsupported("theme headers with markup");
            }
            value.into_bytes()
        }
        _ => return unsupported(format!("theme header {name}")),
    })
}

/// WP_Theme::get( 'Tags' ): strip_tags, split on commas, trim, drop empties.
fn tags(theme: Source) -> Result<Vec<String>, RestError> {
    let value = style_header(theme.style_css, "Tags");
    if value.contains('<') {
        return unsupported("theme tags with markup");
    }
    Ok(value
        .split(',')
        .map(|tag| {
            tag.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                .to_string()
        })
        .filter(|tag| !tag.is_empty() && tag != "0")
        .collect())
}

/// The wp-admin/includes/theme.php get_theme_feature_list() translations,
/// applied only when wp-admin includes are loaded.
fn translate_tags(tags: Vec<String>, admin: bool) -> Vec<String> {
    if !admin {
        return tags;
    }
    tags.into_iter()
        .map(|tag| {
            TAG_NAMES
                .iter()
                .find(|(slug, _)| *slug == tag)
                .map_or(tag, |(_, name)| (*name).to_string())
        })
        .collect()
}

/// get_stylesheet_directory_uri() for a bundled theme.
fn theme_dir_uri<C: RestContext>(ctx: &mut C, theme: Source) -> Result<Vec<u8>, RestError> {
    for hook in [
        "content_url",
        "theme_root_uri",
        "stylesheet_directory_uri",
        "template_directory_uri",
        "site_url",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let siteurl = crate::string_of(wprs_options::get(ctx, "siteurl", None)?, "siteurl")?;
    let mut uri = siteurl;
    uri.extend_from_slice(b"/wp-content/themes/");
    uri.extend_from_slice(theme.stylesheet.as_bytes());
    Ok(uri)
}

/// get_default_block_template_types() with the post formats' archive types.
pub(crate) fn default_template_types() -> Value {
    let types: [(&str, &str, &str); 16] = [
        (
            "index",
            "Index",
            "Used as a fallback template for all pages when a more specific template is not defined.",
        ),
        (
            "home",
            "Blog Home",
            "Displays the latest posts as either the site homepage or as the \"Posts page\" as defined under reading settings. If it exists, the Front Page template overrides this template when posts are shown on the homepage.",
        ),
        (
            "front-page",
            "Front Page",
            "Displays your site's homepage, whether it is set to display latest posts or a static page. The Front Page template takes precedence over all templates.",
        ),
        (
            "singular",
            "Single Entries",
            "Displays any single entry, such as a post or a page. This template will serve as a fallback when a more specific template (e.g. Single Post, Page, or Attachment) cannot be found.",
        ),
        (
            "single",
            "Single Posts",
            "Displays a single post on your website unless a custom template has been applied to that post or a dedicated template exists.",
        ),
        (
            "page",
            "Pages",
            "Displays a static page unless a custom template has been applied to that page or a dedicated template exists.",
        ),
        (
            "archive",
            "All Archives",
            "Displays any archive, including posts by a single author, category, tag, taxonomy, custom post type, and date. This template will serve as a fallback when more specific templates (e.g. Category or Tag) cannot be found.",
        ),
        (
            "author",
            "Author Archives",
            "Displays a single author's post archive. This template will serve as a fallback when a more specific template (e.g. Author: Admin) cannot be found.",
        ),
        (
            "category",
            "Category Archives",
            "Displays a post category archive. This template will serve as a fallback when a more specific template (e.g. Category: Recipes) cannot be found.",
        ),
        (
            "taxonomy",
            "Taxonomy",
            "Displays a custom taxonomy archive. Like categories and tags, taxonomies have terms which you use to classify things. For example: a taxonomy named \"Art\" can have multiple terms, such as \"Modern\" and \"18th Century.\" This template will serve as a fallback when a more specific template (e.g. Taxonomy: Art) cannot be found.",
        ),
        (
            "date",
            "Date Archives",
            "Displays a post archive when a specific date is visited (e.g., example.com/2023/).",
        ),
        (
            "tag",
            "Tag Archives",
            "Displays a post tag archive. This template will serve as a fallback when a more specific template (e.g. Tag: Pizza) cannot be found.",
        ),
        (
            "attachment",
            "Attachment Pages",
            "Displays when a visitor views the dedicated page that exists for any media attachment.",
        ),
        (
            "search",
            "Search Results",
            "Displays when a visitor performs a search on your website.",
        ),
        (
            "privacy-policy",
            "Privacy Policy",
            "Displays your site's Privacy Policy page.",
        ),
        (
            "404",
            "Page: 404",
            "Displays when a visitor views a non-existent page, such as a dead link or a mistyped URL.",
        ),
    ];
    let mut out: Vec<Value> = types
        .into_iter()
        .map(|(slug, title, description)| {
            assoc(vec![
                ("title", text(title.as_bytes())),
                ("description", text(description.as_bytes())),
                ("slug", text(slug.as_bytes())),
            ])
        })
        .collect();
    out.extend(post_format_template_types());
    list(out)
}

/// The `taxonomy-post_format-post-format-*` types, in get_post_format_strings() order.
fn post_format_template_types() -> Vec<Value> {
    [
        ("standard", "Standard"),
        ("aside", "Aside"),
        ("chat", "Chat"),
        ("gallery", "Gallery"),
        ("link", "Link"),
        ("image", "Image"),
        ("quote", "Quote"),
        ("status", "Status"),
        ("video", "Video"),
        ("audio", "Audio"),
    ]
    .iter()
    .map(|(slug, name)| {
        let title = format!("Post Format: {name}");
        let description = format!("Displays the {name} post format archive.");
        let slug = format!("taxonomy-post_format-post-format-{slug}");
        assoc(vec![
            ("title", text(title.as_bytes())),
            ("description", text(description.as_bytes())),
            ("slug", text(slug.as_bytes())),
        ])
    })
    .collect()
}

/// get_allowed_block_template_part_areas() without filters.
pub(crate) fn template_part_areas() -> Value {
    let area = |area: &str, label: &str, description: &str, icon: &str, tag: &str| {
        assoc(vec![
            ("area", text(area.as_bytes())),
            ("label", text(label.as_bytes())),
            ("description", text(description.as_bytes())),
            ("icon", text(icon.as_bytes())),
            ("area_tag", text(tag.as_bytes())),
        ])
    };
    list(vec![
        area(
            "uncategorized",
            "General",
            "General templates often perform a specific role like displaying post content, and are not tied to any particular area.",
            "layout",
            "div",
        ),
        area(
            "header",
            "Header",
            "The Header template defines a page area that typically contains a title, logo, and main navigation.",
            "header",
            "header",
        ),
        area(
            "footer",
            "Footer",
            "The Footer template defines a page area that typically contains site credits, social links, or any other combination of blocks.",
            "footer",
            "footer",
        ),
        area(
            "navigation-overlay",
            "Navigation Overlay",
            "The Navigation Overlay template defines an overlay area that typically contains navigation links and can be toggled open and closed.",
            "navigation-overlay",
            "div",
        ),
    ])
}

/// The theme_supports field over get_registered_theme_features().
fn theme_supports(theme: &Bundled) -> Value {
    let boolean = |feature: &str| Value::Bool(theme_support(theme, feature).is_some());
    let mut out: Vec<(&str, Value)> = Vec::new();
    for feature in [
        "align-wide",
        "automatic-feed-links",
        "block-templates",
        "block-template-parts",
        "custom-background",
        "custom-header",
        "custom-logo",
        "customize-selective-refresh-widgets",
        "dark-editor-style",
        "disable-custom-colors",
        "disable-custom-font-sizes",
        "disable-custom-gradients",
        "disable-layout-styles",
        "editor-color-palette",
        "editor-font-sizes",
        "editor-gradient-presets",
        "editor-spacing-sizes",
        "editor-styles",
        "html5",
        "post-formats",
        "post-thumbnails",
        "responsive-embeds",
        "title-tag",
        "wp-block-styles",
    ] {
        let support = theme_support(theme, feature);
        match feature {
            "html5" => out.push((
                "html5",
                match support {
                    Some(value) => Value::from_json(value[0].clone()),
                    None => Value::Bool(false),
                },
            )),
            "post-formats" => {
                // The prepare callback adds 'standard' first; the default
                // is ['standard'].
                let mut formats = vec![text(b"standard")];
                if let Some(value) = support {
                    formats.extend(
                        value[0]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(serde_json::Value::as_str)
                            .map(|f| text(f.as_bytes())),
                    );
                }
                out.push(("formats", list(formats)));
            }
            _ => out.push((feature, boolean(feature))),
        }
    }
    assoc(out)
}

/// A theme feature's REST schema type, after register_theme_feature().
#[derive(Clone, Copy)]
enum Ty {
    Str,
    Uri,
    Int,
    Bool,
    Num,
    StrList,
}

/// The registered schemas of the object-shaped features and of the items
/// of the array-shaped ones (create_initial_theme_features()).
fn feature_schema(feature: &str) -> Option<&'static [(&'static str, Ty)]> {
    use Ty::*;
    Some(match feature {
        "custom-background" => &[
            ("default-image", Uri),
            ("default-preset", Str),
            ("default-position-x", Str),
            ("default-position-y", Str),
            ("default-size", Str),
            ("default-repeat", Str),
            ("default-attachment", Str),
            ("default-color", Str),
        ],
        "custom-header" => &[
            ("default-image", Uri),
            ("random-default", Bool),
            ("width", Int),
            ("height", Int),
            ("flex-height", Bool),
            ("flex-width", Bool),
            ("default-text-color", Str),
            ("header-text", Bool),
            ("uploads", Bool),
            ("video", Bool),
        ],
        "custom-logo" => &[
            ("width", Int),
            ("height", Int),
            ("flex-width", Bool),
            ("flex-height", Bool),
            ("header-text", StrList),
            ("unlink-homepage-logo", Bool),
        ],
        "editor-color-palette" => &[("name", Str), ("slug", Str), ("color", Str)],
        "editor-font-sizes" => &[("name", Str), ("size", Num), ("slug", Str)],
        "editor-gradient-presets" => &[("name", Str), ("gradient", Str), ("slug", Str)],
        "editor-spacing-sizes" => &[("name", Str), ("size", Str), ("slug", Str)],
        _ => return None,
    })
}

/// rest_sanitize_value_from_schema() for one scalar or string list.
fn sanitize_scalar<C: RestContext>(ctx: &mut C, value: &Value, ty: Ty) -> Result<Value, RestError> {
    let string = |value: &Value| -> Result<Vec<u8>, RestError> {
        match value {
            Value::String(s) => Ok(s.clone()),
            Value::Int(n) => Ok(n.to_string().into_bytes()),
            Value::Bool(b) => Ok(if *b { b"1".to_vec() } else { Vec::new() }),
            Value::Null => Ok(Vec::new()),
            _ => unsupported("non-scalar theme support values"),
        }
    };
    Ok(match ty {
        Ty::Str => Value::String(string(value)?),
        Ty::Uri => {
            let raw = string(value)?;
            Value::String(sanitize_url(ctx, &String::from_utf8_lossy(&raw))?)
        }
        Ty::Int => Value::Int(value.to_int()),
        // rest_sanitize_boolean().
        Ty::Bool => Value::Bool(match value {
            Value::String(s) if s.eq_ignore_ascii_case(b"false") => false,
            other => other.to_bool(),
        }),
        Ty::Num => match value {
            Value::Int(n) => Value::Float(*n as f64),
            Value::Float(f) => Value::Float(*f),
            _ => return unsupported("non-numeric theme support numbers"),
        },
        // rest_sanitize_array(): a scalar is wp_parse_list()ed.
        Ty::StrList => match value {
            Value::Array(items) => {
                let mut out = Vec::new();
                for (_, item) in items.iter() {
                    out.push(Value::String(string(item)?));
                }
                list(out)
            }
            Value::Null | Value::Object { .. } => list(Vec::new()),
            scalar => list(
                string(scalar)?
                    .split(|b| b" \t\n\r\x0b\x0c,".contains(b))
                    .filter(|part| !part.is_empty())
                    .map(|part| Value::String(part.to_vec()))
                    .collect(),
            ),
        },
    })
}

/// rest_sanitize_value_from_schema() for an object with additionalProperties
/// false: the known properties in the value's order, cast.
fn sanitize_object<C: RestContext>(
    ctx: &mut C,
    value: &Value,
    schema: &[(&str, Ty)],
) -> Result<Value, RestError> {
    let Value::Array(map) = value else {
        return unsupported("non-array theme support objects");
    };
    let mut out = wprs_php::PhpArray::new();
    for (key, item) in map.iter() {
        let wprs_php::Key::String(name) = key else {
            continue;
        };
        let Some((_, ty)) = schema.iter().find(|(n, _)| n.as_bytes() == name.as_slice()) else {
            continue;
        };
        out.insert(key.clone(), sanitize_scalar(ctx, item, *ty)?);
    }
    Ok(Value::Array(out))
}

/// The theme_supports field for the loaded classic theme: each registered
/// feature's schema default when unsupported, else prepare_theme_support().
fn classic_theme_supports<C: RestContext>(ctx: &mut C) -> Result<Value, RestError> {
    use wprs_theme::classic::supports::{current_theme_supports, get_theme_support};
    let mut out: Vec<(&str, Value)> = Vec::new();
    for feature in [
        "align-wide",
        "automatic-feed-links",
        "block-templates",
        "block-template-parts",
        "custom-background",
        "custom-header",
        "custom-logo",
        "customize-selective-refresh-widgets",
        "dark-editor-style",
        "disable-custom-colors",
        "disable-custom-font-sizes",
        "disable-custom-gradients",
        "disable-layout-styles",
        "editor-color-palette",
        "editor-font-sizes",
        "editor-gradient-presets",
        "editor-spacing-sizes",
        "editor-styles",
        "html5",
        "post-formats",
        "post-thumbnails",
        "responsive-embeds",
        "title-tag",
        "wp-block-styles",
    ] {
        require_unhooked(ctx, &format!("current_theme_supports-{feature}"))?;
        let name = if feature == "post-formats" {
            "formats"
        } else {
            feature
        };
        if !current_theme_supports(ctx, feature, &[])? {
            let default = if feature == "post-formats" {
                list(vec![text(b"standard")])
            } else {
                Value::Bool(false)
            };
            out.push((name, default));
            continue;
        }
        let support = get_theme_support(ctx, feature, &[]);
        // Non-variadic array features prepare $support[0].
        let first = match &support {
            Value::Array(values) => values.iter().next().map(|(_, v)| v.clone()),
            _ => None,
        };
        let value = match feature {
            "post-formats" => {
                let mut formats = vec![text(b"standard")];
                if let Some(Value::Array(given)) = &first {
                    for (_, format) in given.iter() {
                        formats.push(format.clone());
                    }
                }
                list(formats)
            }
            "html5" => match &first {
                Some(value) => sanitize_scalar(ctx, value, Ty::StrList)?,
                None => return unsupported("html5 support without a list"),
            },
            "custom-background" | "custom-header" | "custom-logo" => {
                let schema = feature_schema(feature).unwrap_or(&[]);
                match &first {
                    Some(value) => sanitize_object(ctx, value, schema)?,
                    None => return unsupported("object theme supports without arguments"),
                }
            }
            "editor-color-palette"
            | "editor-font-sizes"
            | "editor-gradient-presets"
            | "editor-spacing-sizes" => {
                let schema = feature_schema(feature).unwrap_or(&[]);
                let Some(Value::Array(items)) = &first else {
                    return unsupported("array theme supports without a list");
                };
                let mut prepared = Vec::new();
                for (_, item) in items.iter() {
                    prepared.push(sanitize_object(ctx, item, schema)?);
                }
                list(prepared)
            }
            _ => Value::Bool(true),
        };
        out.push((name, value));
    }
    Ok(assoc(out))
}

/// Fields of WP_REST_Themes_Controller::prepare_item_for_response.
fn prepare<C: RestContext + 'static>(
    ctx: &mut C,
    theme: Source,
    is_active: bool,
    q: &crate::params::Query,
    admin: bool,
) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_prepare_theme")?;
    let requested = crate::params::requested_fields(&q.raw)?;
    let includes = |name: &str| {
        requested.as_ref().is_none_or(|fields| {
            fields.iter().any(|field| {
                let name = name.as_bytes();
                field == name
                    || (field.starts_with(name) && field.get(name.len()) == Some(&b'.'))
                    || (name.starts_with(field) && name.get(field.len()) == Some(&b'.'))
            })
        })
    };
    let mut data: Vec<(&str, Value)> = Vec::new();
    data.push(("stylesheet", text(theme.stylesheet.as_bytes())));
    data.push(("template", text(theme.stylesheet.as_bytes())));
    for (field, name) in [
        ("requires_php", "RequiresPHP"),
        ("requires_wp", "RequiresWP"),
        ("textdomain", "TextDomain"),
        ("version", "Version"),
    ] {
        data.push((field, text(&header(ctx, theme, name)?)));
    }
    let mut screenshot = theme_dir_uri(ctx, theme)?;
    screenshot.push(b'/');
    screenshot.extend_from_slice(theme.screenshot.as_bytes());
    data.push(("screenshot", text(&screenshot)));
    // Name/Description translate as the identity for en_US (the caller
    // refuses other locales).
    let author = header(ctx, theme, "Author")?;
    let author_uri = header(ctx, theme, "AuthorURI")?;
    let author_rendered = if !author_uri.is_empty() {
        let href = esc_url(ctx, &author_uri)?;
        let mut out = b"<a href=\"".to_vec();
        out.extend_from_slice(&href);
        out.extend_from_slice(b"\">");
        out.extend_from_slice(&author);
        out.extend_from_slice(b"</a>");
        out
    } else if author.is_empty() {
        b"Anonymous".to_vec()
    } else {
        author.clone()
    };
    data.push((
        "author",
        assoc(vec![
            ("raw", text(&author)),
            ("rendered", text(&author_rendered)),
        ]),
    ));
    let rendered_uri = esc_url(ctx, &author_uri)?;
    data.push((
        "author_uri",
        assoc(vec![
            ("raw", text(&author_uri)),
            ("rendered", text(&rendered_uri)),
        ]),
    ));
    let description = header(ctx, theme, "Description")?;
    let texturized = wprs_formatting::texturize::wptexturize(ctx, &description)
        .map_err(|e| RestError::Unsupported(e.to_string()))?;
    data.push((
        "description",
        assoc(vec![
            ("raw", text(&description)),
            ("rendered", text(&texturized)),
        ]),
    ));
    let name = header(ctx, theme, "Name")?;
    let name_rendered = if name.is_empty() || name == b"0" {
        theme.stylesheet.as_bytes().to_vec()
    } else {
        name.clone()
    };
    data.push((
        "name",
        assoc(vec![
            ("raw", text(&name)),
            ("rendered", text(&name_rendered)),
        ]),
    ));
    let tags = translate_tags(tags(theme)?, admin);
    data.push((
        "tags",
        assoc(vec![
            (
                "raw",
                list(tags.iter().map(|t| text(t.as_bytes())).collect()),
            ),
            ("rendered", text(tags.join(", ").as_bytes())),
        ]),
    ));
    let theme_uri = header(ctx, theme, "ThemeURI")?;
    let theme_uri_rendered = esc_url(ctx, &theme_uri)?;
    data.push((
        "theme_uri",
        assoc(vec![
            ("raw", text(&theme_uri)),
            ("rendered", text(&theme_uri_rendered)),
        ]),
    ));
    data.push((
        "status",
        text(if is_active { b"active" } else { b"inactive" }),
    ));
    if is_active && includes("theme_supports") {
        let supports = match theme.bundled {
            Some(bundled) => theme_supports(bundled),
            None => classic_theme_supports(ctx)?,
        };
        data.push(("theme_supports", supports));
    }
    data.push(("is_block_theme", Value::Bool(theme.bundled.is_some())));
    let dir = theme_dir_uri(ctx, theme)?;
    data.push(("stylesheet_uri", text(&dir)));
    data.push(("template_uri", text(&dir)));
    if is_active && includes("default_template_types") {
        require_unhooked(ctx, "default_template_types")?;
        data.push(("default_template_types", default_template_types()));
    }
    if is_active && includes("default_template_part_areas") {
        require_unhooked(ctx, "default_wp_template_part_areas")?;
        data.push(("default_template_part_areas", template_part_areas()));
    }
    let mut response = RestResponse::new(assoc(data));
    if includes("_links") || includes("_embedded") {
        let mut links = Links::new();
        let self_href = rest_url(ctx, format!("wp/v2/themes/{}", theme.stylesheet).as_bytes())?;
        add_link(&mut links, "self", self_href, Vec::new());
        let collection = rest_url(ctx, b"wp/v2/themes")?;
        add_link(&mut links, "collection", collection, Vec::new());
        // WP_Theme_JSON_Resolver::get_user_global_styles_post_id() creates the
        // post when it is missing for the active theme; inactive themes look it
        // up without creating one.
        let id = if is_active {
            crate::global_styles::get_or_create_user_global_styles_post_id(ctx)?
        } else {
            crate::global_styles::user_global_styles_post_id(ctx, theme.stylesheet)?
        };
        if let Some(id) = id {
            let href = rest_url(ctx, format!("wp/v2/global-styles/{id}").as_bytes())?;
            add_link(
                &mut links,
                "https://api.w.org/user-global-styles",
                href,
                Vec::new(),
            );
        }
        if theme.bundled.is_some() && is_active {
            let export = rest_url(ctx, b"wp-block-editor/v1/export")?;
            let allow = if can(ctx, b"export", &[])? {
                list(vec![text(b"GET")])
            } else {
                list(Vec::new())
            };
            add_link(
                &mut links,
                "https://api.w.org/export-theme",
                export,
                vec![("targetHints".into(), assoc(vec![("allow", allow)]))],
            );
        }
        response.links = links;
    }
    Ok(response)
}

/// WP_REST_Themes_Controller::get_item.
pub(crate) fn get_item<C: RestContext + 'static>(
    ctx: &mut C,
    matched: &crate::Matched,
    q: &crate::params::Query,
    admin: bool,
) -> Outcome {
    let (active_stylesheet, _) = crate::global_styles::current_theme(ctx)?;
    let requested = decode_stylesheet(matched.param("stylesheet").unwrap_or_default());
    let Some(theme) = installed(ctx, false)?
        .into_iter()
        .find(|t| t.stylesheet.as_bytes() == requested.as_slice())
    else {
        return Ok(Err(RestErrorResponse {
            code: "rest_theme_not_found",
            message: "Theme not found.",
            status: 404,
        }));
    };
    let is_active = theme.stylesheet == active_stylesheet;
    Ok(Ok(prepare(ctx, theme, is_active, q, admin)?))
}

/// WP_REST_Themes_Controller::get_items.
pub(crate) fn get_items<C: RestContext + 'static>(
    ctx: &mut C,
    q: &crate::params::Query,
    admin: bool,
) -> Outcome {
    let status = status(q);
    if status.is_some_and(|s| s.len() == 1 && s[0] == b"active") {
        let theme = current(ctx)?;
        let response = prepare(ctx, theme, true, q, admin)?;
        let item = for_collection(ctx, response)?;
        let mut response = RestResponse::new(list(vec![item]));
        response.header("X-WP-Total", "1".into(), true);
        response.header("X-WP-TotalPages", "1".into(), true);
        return Ok(Ok(response));
    }
    let (active_stylesheet, _) = crate::global_styles::current_theme(ctx)?;
    let mut items = Vec::new();
    for theme in installed(ctx, true)? {
        let is_active = theme.stylesheet == active_stylesheet;
        let theme_status: &[u8] = if is_active { b"active" } else { b"inactive" };
        if let Some(statuses) = status
            && !statuses.iter().any(|s| s.as_slice() == theme_status)
        {
            continue;
        }
        let response = prepare(ctx, theme, is_active, q, admin)?;
        items.push(for_collection(ctx, response)?);
    }
    let total = items.len().to_string();
    let mut response = RestResponse::new(list(items));
    response.header("X-WP-Total", total, true);
    response.header("X-WP-TotalPages", "1".into(), true);
    Ok(Ok(response))
}

/// This module's REST handlers (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<crate::handlers::Handler<C>> {
    use crate::handlers::{Handler, READABLE};
    vec![
        Handler::new("/wp/v2/themes", READABLE, |ctx, c| {
            let admin = ctx.is_admin();
            get_items(ctx, c.query, admin)
        }),
        Handler::new(ITEM, READABLE, |ctx, c| {
            let admin = ctx.is_admin();
            get_item(ctx, c.matched, c.query, admin)
        }),
    ]
}

/// The permission_callback of each endpoint.
pub(crate) fn permissions<C: RestContext>() -> Vec<crate::handlers::Permission<C>> {
    use crate::handlers::{Permission, READABLE};
    vec![
        Permission::new("/wp/v2/themes", READABLE, |ctx, c| {
            items_permission(ctx, c.query)
        }),
        Permission::new(ITEM, READABLE, |ctx, c| item_permission(ctx, c.matched)),
    ]
}
