//! Twenty Twenty-Five pattern functions, translated from the pinned PHP theme.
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

/// Twenty Twenty-Five's translated patterns, for themes::Bundled::pattern.
pub fn twentytwentyfive(slug: &str) -> Option<&'static str> {
    get(slug).ok()
}

pub fn get(slug: &str) -> Result<&'static str, ThemeError> {
    match slug {
        "twentytwentyfive/header" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/header.html"
        )),
        "twentytwentyfive/hidden-written-by" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/hidden-written-by.html"
        )),
        "twentytwentyfive/post-navigation" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/post-navigation.html"
        )),
        "twentytwentyfive/hidden-blog-heading" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/hidden-blog-heading.html"
        )),
        "twentytwentyfive/hidden-search" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/hidden-search.html"
        )),
        "twentytwentyfive/comments" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/comments.html"
        )),
        "twentytwentyfive/more-posts" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/more-posts.html"
        )),
        "twentytwentyfive/template-query-loop" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/template-query-loop.html"
        )),
        "twentytwentyfive/hidden-404" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/hidden-404.html"
        )),
        "twentytwentyfive/footer" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/footer.html"
        )),
        _ => Err(ThemeError::Unsupported(format!("theme pattern {slug}"))),
    }
}
