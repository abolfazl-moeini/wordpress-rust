//! Twenty Twenty-Five pattern functions, translated from the pinned PHP theme.
//! English-only output for the currently implemented locale. Static markup is
//! bundled HTML; no PHP source is read, executed or parsed by the product.
use crate::ThemeError;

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
        "twentytwentyfive/footer" => Ok(include_str!(
            "../../../wp-content/themes/twentytwentyfive/patterns/footer.html"
        )),
        _ => Err(ThemeError::Unsupported(format!("theme pattern {slug}"))),
    }
}
