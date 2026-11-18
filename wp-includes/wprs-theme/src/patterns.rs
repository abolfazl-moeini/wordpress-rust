//! Bundled theme pattern functions, translated from the pinned PHP theme.
//! English-only output for the currently implemented locale. Static markup is
//! bundled HTML; no PHP source is read, executed or parsed by the product.
use crate::{ThemeContext, ThemeError};
use wprs_hooks::apply_filters;
use wprs_php::Value;

/// esc_url(get_template_directory_uri()) for the bundled theme, with
/// WP_CONTENT_URL defaulting to siteurl . '/wp-content'.
pub fn template_directory_uri<C: ThemeContext>(ctx: &mut C) -> Result<String, ThemeError> {
    for hook in ["template", "theme_root_uri", "content_url", "site_url"] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return Err(ThemeError::Unsupported(format!("{hook} callbacks")));
        }
    }
    let template = match wprs_options::get(ctx, "template", None)? {
        Value::String(s) => s,
        _ => return Err(ThemeError::Unsupported("non-string template option".into())),
    };
    let site = match wprs_options::get(ctx, "siteurl", None)? {
        Value::String(s) => s,
        _ => return Err(ThemeError::Unsupported("non-string siteurl option".into())),
    };
    if !site.starts_with(b"http://") {
        return Err(ThemeError::Unsupported(
            "non-HTTP siteurl for theme assets".into(),
        ));
    }
    let root = [site.as_slice(), b"/wp-content/themes"].concat();
    let uri = [root.as_slice(), b"/", &template].concat();
    let uri = apply_filters(
        ctx,
        "template_directory_uri",
        Value::String(uri),
        &[Value::String(template.clone()), Value::String(root)],
    );
    let Value::String(uri) = uri else {
        return Err(ThemeError::Unsupported(
            "non-string template_directory_uri".into(),
        ));
    };
    let uri = wprs_feeds::content::esc_url(ctx, &uri)?;
    String::from_utf8(uri).map_err(|_| ThemeError::Unsupported("non-UTF-8 theme URI".into()))
}

/// A bundled theme pattern by slug, whichever bundled theme registers it.
pub fn get(slug: &str) -> Result<&'static str, ThemeError> {
    [
        &crate::bundled::TWENTY_TWENTY_FIVE,
        &crate::bundled::TWENTY_TWENTY_THREE,
    ]
    .into_iter()
    .find_map(|theme| (theme.pattern)(slug))
    .ok_or_else(|| ThemeError::Unsupported(format!("theme pattern {slug}")))
}

/// WP_Block_Patterns_Registry::get_registered for the active theme's
/// patterns: `None` for another bundled theme's pattern, which is not
/// registered; other unknown slugs refuse.
pub fn registered(
    theme: &crate::bundled::Bundled,
    slug: &str,
) -> Result<Option<&'static str>, ThemeError> {
    if let Some(content) = (theme.pattern)(slug) {
        return Ok(Some(content));
    }
    if get(slug).is_ok() {
        return Ok(None);
    }
    Err(ThemeError::Unsupported(format!("theme pattern {slug}")))
}

pub(crate) fn twentytwentyfive(slug: &str) -> Option<&'static str> {
    match slug {
        "twentytwentyfive/header" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/header.html"
        )),
        "twentytwentyfive/hidden-written-by" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/hidden-written-by.html"
        )),
        "twentytwentyfive/post-navigation" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/post-navigation.html"
        )),
        "twentytwentyfive/hidden-blog-heading" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/hidden-blog-heading.html"
        )),
        "twentytwentyfive/hidden-search" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/hidden-search.html"
        )),
        "twentytwentyfive/comments" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/comments.html"
        )),
        "twentytwentyfive/more-posts" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/more-posts.html"
        )),
        "twentytwentyfive/template-query-loop" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/template-query-loop.html"
        )),
        "twentytwentyfive/hidden-404" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/hidden-404.html"
        )),
        "twentytwentyfive/footer" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/footer.html"
        )),
        _ => None,
    }
}

pub(crate) fn twentytwentythree(slug: &str) -> Option<&'static str> {
    match slug {
        "twentytwentythree/cta" => Some(include_str!(
            "../../../wp-content/themes/twentytwentythree/patterns/call-to-action.html"
        )),
        "twentytwentythree/footer-default" => Some(include_str!(
            "../../../wp-content/themes/twentytwentythree/patterns/footer-default.html"
        )),
        "twentytwentythree/hidden-404" => Some(include_str!(
            "../../../wp-content/themes/twentytwentythree/patterns/hidden-404.html"
        )),
        "twentytwentythree/hidden-comments" => Some(include_str!(
            "../../../wp-content/themes/twentytwentythree/patterns/hidden-comments.html"
        )),
        "twentytwentythree/hidden-heading" => Some(include_str!(
            "../../../wp-content/themes/twentytwentythree/patterns/hidden-heading.html"
        )),
        "twentytwentythree/hidden-no-results-content" => Some(include_str!(
            "../../../wp-content/themes/twentytwentythree/patterns/hidden-no-results.html"
        )),
        "twentytwentythree/post-meta" => Some(include_str!(
            "../../../wp-content/themes/twentytwentythree/patterns/post-meta.html"
        )),
        _ => None,
    }
}

pub(crate) fn twentytwentyfour(slug: &str) -> Option<&'static str> {
    match slug {
        "twentytwentyfour/footer" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/footer.html"
        )),
        "twentytwentyfour/hidden-404" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/hidden-404.html"
        )),
        "twentytwentyfour/hidden-comments" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/hidden-comments.html"
        )),
        "twentytwentyfour/hidden-post-meta" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/hidden-post-meta.html"
        )),
        "twentytwentyfour/hidden-post-navigation" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/hidden-post-navigation.html"
        )),
        "twentytwentyfour/hidden-posts-heading" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/hidden-posts-heading.html"
        )),
        "twentytwentyfour/hidden-search" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/hidden-search.html"
        )),
        "twentytwentyfour/hidden-sidebar" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/hidden-sidebar.html"
        )),
        "twentytwentyfour/page-home-business" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/page-home-business.html"
        )),
        "twentytwentyfour/posts-3-col" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/posts-3-col.html"
        )),
        "twentytwentyfour/banner-hero" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/banner-hero.html"
        )),
        "twentytwentyfour/text-feature-grid-3-col" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/text-feature-grid-3-col.html"
        )),
        "twentytwentyfour/text-alternating-images" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/text-alternating-images.html"
        )),
        "twentytwentyfour/testimonial-centered" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/testimonial-centered.html"
        )),
        "twentytwentyfour/posts-list" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/posts-list.html"
        )),
        "twentytwentyfour/cta-subscribe-centered" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/cta-subscribe-centered.html"
        )),
        "twentytwentyfour/hidden-no-results" => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfour/patterns/hidden-no-results.html"
        )),
        _ => None,
    }
}

/// The bundled themes' pattern metadata as `_register_theme_block_patterns`
/// registers it (generated from the pinned reference by
/// `harness/php/theme-pattern-data.php`).
fn pattern_data() -> &'static serde_json::Value {
    static DATA: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/theme-patterns.json"))
            .expect("pinned theme pattern data")
    })
}

/// The registered properties (without content) of the active theme's
/// pattern `slug`, in registration order of the theme's patterns.
pub fn theme_patterns(theme: &crate::bundled::Bundled) -> Vec<&'static serde_json::Value> {
    pattern_data()["themes"][theme.stylesheet]
        .as_array()
        .into_iter()
        .flatten()
        .map(|entry| &entry["pattern"])
        .collect()
}

/// One registered theme pattern's properties (without content).
pub fn theme_pattern(
    theme: &crate::bundled::Bundled,
    slug: &str,
) -> Option<&'static serde_json::Value> {
    theme_patterns(theme)
        .into_iter()
        .find(|pattern| pattern["name"] == slug)
}

/// The registered pattern's `content` as the registry loads it from the
/// pattern file: the bundled markup with get_template_directory_uri()
/// filled in. None for another bundled theme's pattern.
pub fn registered_content<C: ThemeContext>(
    ctx: &mut C,
    theme: &crate::bundled::Bundled,
    slug: &str,
) -> Result<Option<String>, ThemeError> {
    match wprs_options::get(ctx, "WPLANG", None)? {
        Value::Bool(false) => (),
        Value::String(s) if s.is_empty() || s == b"en_US" => (),
        _ => return Err(ThemeError::Unsupported("translated theme patterns".into())),
    }
    let Some(content) = registered(theme, slug)? else {
        return Ok(None);
    };
    // Patterns call get_template_directory_uri() for theme assets.
    Ok(Some(if content.contains("{{template_directory_uri}}") {
        let uri = template_directory_uri(ctx)?;
        content.replace("{{template_directory_uri}}", &uri)
    } else {
        content.to_string()
    }))
}
