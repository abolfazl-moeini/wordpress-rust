//! The bundled block themes compiled into the product: their unchanged
//! theme.json, templates, template parts, block style partials and
//! translated pattern markup. The active one is chosen by the `stylesheet`
//! and `template` options, as WordPress does; child and unbundled themes
//! refuse explicitly.
use crate::ThemeError;
use serde_json::Value;
use std::sync::OnceLock;
use wprs_php::Value as PhpValue;
use wprs_query::QueryContext;

/// A theme stylesheet enqueued by the theme's functions.php.
pub struct ThemeStyle {
    pub handle: &'static str,
    /// Path below the theme directory URI.
    pub path: &'static str,
    pub ver: &'static str,
    pub css: &'static str,
}

pub struct Bundled {
    pub stylesheet: &'static str,
    pub theme_json: &'static str,
    /// styles/**/*.json partials that declare `blockTypes` (block style
    /// variations registered from theme.json partials).
    pub partials: &'static [&'static str],
    pub file: fn(&str, &str) -> Option<&'static str>,
    pub pattern: fn(&str) -> Option<&'static str>,
    pub style: Option<ThemeStyle>,
    pub(crate) data: OnceLock<Value>,
}

pub static TWENTY_TWENTY_FIVE: Bundled = Bundled {
    stylesheet: "twentytwentyfive",
    theme_json: include_str!("../../../wp-content/themes/twentytwentyfive/theme.json"),
    partials: &[
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/blocks/01-display.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/blocks/02-subtitle.json"),
        include_str!(
            "../../../wp-content/themes/twentytwentyfive/styles/blocks/03-annotation.json"
        ),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/blocks/post-terms-1.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-1.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-2.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-3.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-4.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-5.json"),
    ],
    file: crate::files::twentytwentyfive,
    pattern: crate::patterns::twentytwentyfive,
    // twentytwentyfive_enqueue_styles.
    style: Some(ThemeStyle {
        handle: "twentytwentyfive-style",
        path: "style.min.css",
        ver: "1.4",
        css: include_str!("../../../wp-content/themes/twentytwentyfive/style.min.css"),
    }),
    data: OnceLock::new(),
};

pub static TWENTY_TWENTY_THREE: Bundled = Bundled {
    stylesheet: "twentytwentythree",
    theme_json: include_str!("../../../wp-content/themes/twentytwentythree/theme.json"),
    // Its styles/*.json are whole-site style variations without blockTypes.
    partials: &[],
    file: crate::files::twentytwentythree,
    pattern: crate::patterns::twentytwentythree,
    // No functions.php: the theme enqueues no stylesheet.
    style: None,
    data: OnceLock::new(),
};

pub fn by_stylesheet(stylesheet: &str) -> Option<&'static Bundled> {
    [&TWENTY_TWENTY_FIVE, &TWENTY_TWENTY_THREE]
        .into_iter()
        .find(|theme| theme.stylesheet == stylesheet)
}

fn option<C: QueryContext>(ctx: &mut C, name: &str) -> Result<String, ThemeError> {
    match wprs_options::get(ctx, name, None)? {
        PhpValue::String(s) => String::from_utf8(s)
            .map_err(|_| ThemeError::Unsupported("invalid UTF-8 theme setting".into())),
        PhpValue::Bool(false) => Ok(String::new()),
        _ => Err(ThemeError::Unsupported(format!("non-string {name}"))),
    }
}

/// The active bundled theme (get_stylesheet() === get_template()).
pub fn active<C: QueryContext>(ctx: &mut C) -> Result<&'static Bundled, ThemeError> {
    let stylesheet = option(ctx, "stylesheet")?;
    match by_stylesheet(&stylesheet) {
        Some(theme) if option(ctx, "template")? == stylesheet => Ok(theme),
        _ => Err(ThemeError::Unsupported(format!(
            "unbundled or child theme {stylesheet}"
        ))),
    }
}
