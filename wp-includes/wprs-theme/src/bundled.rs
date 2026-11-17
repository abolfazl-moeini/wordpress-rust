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
    /// register_block_style() calls with an inline_style, as (block name,
    /// CSS): the CSS is added to the block's `wp-block-*` style handle.
    pub block_styles: &'static [(&'static str, &'static str)],
    /// wp_enqueue_block_style() calls, as (block name, stylesheet): the
    /// stylesheet is enqueued when the block renders.
    pub block_stylesheets: &'static [(&'static str, ThemeStyle)],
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
    block_styles: &[],
    block_stylesheets: &[],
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
    block_styles: &[],
    block_stylesheets: &[],
    data: OnceLock::new(),
};

pub static TWENTY_TWENTY_FOUR: Bundled = Bundled {
    stylesheet: "twentytwentyfour",
    theme_json: include_str!("../../../wp-content/themes/twentytwentyfour/theme.json"),
    // Its styles/*.json are whole-site style variations without blockTypes.
    partials: &[],
    file: crate::files::twentytwentyfour,
    pattern: crate::patterns::twentytwentyfour,
    // functions.php enqueues no theme stylesheet.
    style: None,
    // twentytwentyfour_block_styles.
    block_styles: TWENTY_TWENTY_FOUR_BLOCK_STYLES,
    // twentytwentyfour_block_stylesheets: the version is the theme's.
    block_stylesheets: &[(
        "core/button",
        ThemeStyle {
            handle: "twentytwentyfour-button-style-outline",
            path: "assets/css/button-outline.css",
            ver: "1.6",
            css: include_str!(
                "../../../wp-content/themes/twentytwentyfour/assets/css/button-outline.css"
            ),
        },
    )],
    data: OnceLock::new(),
};

pub(crate) const TWENTY_TWENTY_FOUR_BLOCK_STYLES: &[(&str, &str)] = &[
    (
        "core/details",
        r#"
				.is-style-arrow-icon-details {
					padding-top: var(--wp--preset--spacing--10);
					padding-bottom: var(--wp--preset--spacing--10);
				}

				.is-style-arrow-icon-details summary {
					list-style-type: "\2193\00a0\00a0\00a0";
				}

				.is-style-arrow-icon-details[open]>summary {
					list-style-type: "\2192\00a0\00a0\00a0";
				}"#,
    ),
    (
        "core/post-terms",
        r#"
				.is-style-pill a,
				.is-style-pill span:not([class], [data-rich-text-placeholder]) {
					display: inline-block;
					background-color: var(--wp--preset--color--base-2);
					padding: 0.375rem 0.875rem;
					border-radius: var(--wp--preset--spacing--20);
				}

				.is-style-pill a:hover {
					background-color: var(--wp--preset--color--contrast-3);
				}"#,
    ),
    (
        "core/list",
        r#"
				ul.is-style-checkmark-list {
					list-style-type: "\2713";
				}

				ul.is-style-checkmark-list li {
					padding-inline-start: 1ch;
				}"#,
    ),
    (
        "core/navigation-link",
        r#"
				.is-style-arrow-link .wp-block-navigation-item__label:after {
					content: "\2197";
					padding-inline-start: 0.25rem;
					vertical-align: middle;
					text-decoration: none;
					display: inline-block;
				}"#,
    ),
    (
        "core/heading",
        r#"
				.is-style-asterisk:before {
					content: '';
					width: 1.5rem;
					height: 3rem;
					background: var(--wp--preset--color--contrast-2, currentColor);
					clip-path: path('M11.93.684v8.039l5.633-5.633 1.216 1.23-5.66 5.66h8.04v1.737H13.2l5.701 5.701-1.23 1.23-5.742-5.742V21h-1.737v-8.094l-5.77 5.77-1.23-1.217 5.743-5.742H.842V9.98h8.162l-5.701-5.7 1.23-1.231 5.66 5.66V.684h1.737Z');
					display: block;
				}

				/* Hide the asterisk if the heading has no content, to avoid using empty headings to display the asterisk only, which is an A11Y issue */
				.is-style-asterisk:empty:before {
					content: none;
				}

				.is-style-asterisk:-moz-only-whitespace:before {
					content: none;
				}

				.is-style-asterisk.has-text-align-center:before {
					margin: 0 auto;
				}

				.is-style-asterisk.has-text-align-right:before {
					margin-left: auto;
				}

				.rtl .is-style-asterisk.has-text-align-left:before {
					margin-right: auto;
				}"#,
    ),
];

pub static ALL: [&Bundled; 3] = [
    &TWENTY_TWENTY_FIVE,
    &TWENTY_TWENTY_FOUR,
    &TWENTY_TWENTY_THREE,
];

pub fn by_stylesheet(stylesheet: &str) -> Option<&'static Bundled> {
    ALL.into_iter().find(|theme| theme.stylesheet == stylesheet)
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
