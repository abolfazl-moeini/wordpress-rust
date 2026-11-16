//! Compiled, unchanged non-PHP Twenty Twenty-Five template assets.
pub fn file(kind: &str, slug: &str) -> Option<&'static str> {
    match (kind, slug) {
        ("wp_template", "404") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/templates/404.html"
        )),
        ("wp_template", "archive") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/templates/archive.html"
        )),
        ("wp_template", "home") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/templates/home.html"
        )),
        ("wp_template", "index") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/templates/index.html"
        )),
        ("wp_template", "page-no-title") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/templates/page-no-title.html"
        )),
        ("wp_template", "page") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/templates/page.html"
        )),
        ("wp_template", "search") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/templates/search.html"
        )),
        ("wp_template", "single") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/templates/single.html"
        )),
        ("wp_template_part", "footer-columns") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/parts/footer-columns.html"
        )),
        ("wp_template_part", "footer-newsletter") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/parts/footer-newsletter.html"
        )),
        ("wp_template_part", "footer") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/parts/footer.html"
        )),
        ("wp_template_part", "header-large-title") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/parts/header-large-title.html"
        )),
        ("wp_template_part", "header") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/parts/header.html"
        )),
        ("wp_template_part", "sidebar") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/parts/sidebar.html"
        )),
        ("wp_template_part", "vertical-header") => Some(include_str!(
            "../../../wp-content/themes/twentytwentyfive/parts/vertical-header.html"
        )),
        _ => None,
    }
}
