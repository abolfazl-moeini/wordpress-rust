//! wp-includes/theme.php: the stylesheet and template paths and URLs.
//!
//! One theme directory is registered (`WP_CONTENT_DIR/themes`), so
//! `$wp_theme_directories` has a single entry and theme roots are always
//! `/themes`. File paths are notional: ABSPATH is `/`, as for template hooks.
use crate::Ctx;
use crate::login::{content_url, filter, option_bytes};
use wprs_php::Value;

type Result<T> = std::result::Result<T, String>;

const CONTENT_DIR: &[u8] = b"/wp-content";

fn rawurlencode_slashes(name: &[u8]) -> Vec<u8> {
    let encoded = wprs_formatting::query_arg::rawurlencode(name);
    String::from_utf8_lossy(&encoded)
        .replace("%2F", "/")
        .into_bytes()
}

/// get_stylesheet()
pub(crate) fn get_stylesheet(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let stored = option_bytes(ctx, "stylesheet")?;
    filter(ctx, "stylesheet", &stored, &[])
}

/// get_template()
pub(crate) fn get_template(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let stored = option_bytes(ctx, "template")?;
    filter(ctx, "template", &stored, &[])
}

/// get_theme_roots(): a single registered directory gives '/themes'.
pub(crate) fn get_theme_roots(_ctx: &mut Ctx) -> Result<Vec<u8>> {
    Ok(b"/themes".to_vec())
}

/// get_raw_theme_root( $stylesheet_or_template, $skip_cache ): with one theme
/// directory the root is always '/themes'.
pub(crate) fn get_raw_theme_root(
    ctx: &mut Ctx,
    _name: &[u8],
    _skip_cache: bool,
) -> Result<Vec<u8>> {
    get_theme_roots(ctx)
}

/// get_theme_root( $stylesheet_or_template )
pub(crate) fn get_theme_root(ctx: &mut Ctx, name: &[u8]) -> Result<Vec<u8>> {
    // A raw root of '/themes' is not one of the registered (absolute)
    // directories, so it is appended to WP_CONTENT_DIR; either way the
    // result is WP_CONTENT_DIR/themes.
    let root = [CONTENT_DIR, b"/themes"].concat();
    let _ = name;
    filter(ctx, "theme_root", &root, &[])
}

/// get_theme_root_uri( $stylesheet_or_template, $theme_root )
pub(crate) fn get_theme_root_uri(ctx: &mut Ctx, name: &[u8], theme_root: &[u8]) -> Result<Vec<u8>> {
    // PHP truthiness: '' and '0' are falsy.
    let truthy = |v: &[u8]| !v.is_empty() && v != b"0";
    let root = if truthy(name) && !truthy(theme_root) {
        get_raw_theme_root(ctx, name, false)?
    } else {
        theme_root.to_vec()
    };
    let uri = if truthy(name) && truthy(&root) {
        // Only the absolute WP_CONTENT_DIR/themes path is a registered
        // directory; the notional paths used here never equal a root passed in.
        content_url(ctx, &String::from_utf8_lossy(&root))?
    } else {
        content_url(ctx, "themes")?
    };
    let siteurl = option_bytes(ctx, "siteurl")?;
    filter(
        ctx,
        "theme_root_uri",
        &uri,
        &[Value::String(siteurl), Value::String(name.to_vec())],
    )
}

fn directory(ctx: &mut Ctx, name: Vec<u8>, hook: &str) -> Result<Vec<u8>> {
    let root = get_theme_root(ctx, &name)?;
    let dir = [root.as_slice(), b"/", name.as_slice()].concat();
    filter(ctx, hook, &dir, &[Value::String(name), Value::String(root)])
}

fn directory_uri(ctx: &mut Ctx, name: Vec<u8>, hook: &str) -> Result<Vec<u8>> {
    let name = rawurlencode_slashes(&name);
    let root_uri = get_theme_root_uri(ctx, &name, b"")?;
    let uri = [root_uri.as_slice(), b"/", name.as_slice()].concat();
    filter(
        ctx,
        hook,
        &uri,
        &[Value::String(name), Value::String(root_uri)],
    )
}

/// get_stylesheet_directory()
pub(crate) fn get_stylesheet_directory(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let name = get_stylesheet(ctx)?;
    directory(ctx, name, "stylesheet_directory")
}

/// get_template_directory()
pub(crate) fn get_template_directory(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let name = get_template(ctx)?;
    directory(ctx, name, "template_directory")
}

/// get_stylesheet_directory_uri()
pub(crate) fn get_stylesheet_directory_uri(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let name = get_stylesheet(ctx)?;
    directory_uri(ctx, name, "stylesheet_directory_uri")
}

/// get_template_directory_uri()
pub(crate) fn get_template_directory_uri(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let name = get_template(ctx)?;
    directory_uri(ctx, name, "template_directory_uri")
}

/// get_stylesheet_uri()
pub(crate) fn get_stylesheet_uri(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let dir_uri = get_stylesheet_directory_uri(ctx)?;
    let uri = [dir_uri.as_slice(), b"/style.css"].concat();
    filter(ctx, "stylesheet_uri", &uri, &[Value::String(dir_uri)])
}

/// Whether `file` exists in the theme directory of `stylesheet`: compiled
/// classic themes list their files, bundled block themes ship no locale
/// stylesheets, and any other name is not installed.
fn theme_has_file(ctx: &mut Ctx, stylesheet: &str, file: &str) -> bool {
    use wprs_theme::ThemeContext;
    ctx.classic_themes()
        .iter()
        .find(|theme| theme.stylesheet() == stylesheet)
        .is_some_and(|theme| theme.files().contains(&file))
}

/// get_locale_stylesheet_uri(): the fixture's site locale is en_US (ltr).
pub(crate) fn get_locale_stylesheet_uri(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let dir_uri = get_stylesheet_directory_uri(ctx)?;
    let _dir = get_stylesheet_directory(ctx)?;
    if !option_bytes(ctx, "WPLANG")?.is_empty() {
        return Err("get_locale_stylesheet_uri for a non-default site locale".into());
    }
    let stylesheet = String::from_utf8_lossy(&get_stylesheet(ctx)?).into_owned();
    let uri = if theme_has_file(ctx, &stylesheet, "en_US.css") {
        [dir_uri.as_slice(), b"/en_US.css"].concat()
    } else if theme_has_file(ctx, &stylesheet, "ltr.css") {
        [dir_uri.as_slice(), b"/ltr.css"].concat()
    } else {
        Vec::new()
    };
    filter(
        ctx,
        "locale_stylesheet_uri",
        &uri,
        &[Value::String(dir_uri)],
    )
}

/// locale_stylesheet(): the markup it prints.
pub(crate) fn locale_stylesheet(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let uri = get_locale_stylesheet_uri(ctx)?;
    if uri.is_empty() || uri == b"0" {
        return Ok(Vec::new());
    }
    Ok([
        b"<link rel=\"stylesheet\" href=\"".as_slice(),
        &uri,
        b"\" media=\"screen\" />",
    ]
    .concat())
}

/// is_child_theme(): `$wp_stylesheet_path !== $wp_template_path`, both set from
/// get_stylesheet_directory() and get_template_directory().
pub(crate) fn is_child_theme(ctx: &mut Ctx) -> Result<bool> {
    Ok(get_stylesheet_directory(ctx)? != get_template_directory(ctx)?)
}
