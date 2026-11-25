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
    theme_root_uri(ctx, name, theme_root, false)
}

/// get_theme_root_uri() where `theme_root` may be the registered directory
/// (`WP_CONTENT_DIR/themes`, as WP_Theme passes it): that root is one of
/// `$wp_theme_directories` and maps to content_url( '/themes' ).
pub(crate) fn theme_root_uri(
    ctx: &mut Ctx,
    name: &[u8],
    theme_root: &[u8],
    root_is_registered: bool,
) -> Result<Vec<u8>> {
    // PHP truthiness: '' and '0' are falsy.
    let truthy = |v: &[u8]| !v.is_empty() && v != b"0";
    let root = if truthy(name) && !truthy(theme_root) {
        get_raw_theme_root(ctx, name, false)?
    } else {
        theme_root.to_vec()
    };
    let uri = if truthy(name) && truthy(&root) {
        if root_is_registered && root == [CONTENT_DIR, b"/themes"].concat() {
            content_url(ctx, "/themes")?
        } else {
            content_url(ctx, &String::from_utf8_lossy(&root))?
        }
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

// --- Theme mods and the header/background getters ---------------------------

use wprs_php::PhpArray;
use wprs_theme::classic::{mods, supports};

fn theme_err(e: wprs_theme::ThemeError) -> String {
    e.to_string()
}

/// get_theme_mods()
pub(crate) fn get_theme_mods(ctx: &mut Ctx) -> Result<PhpArray> {
    mods::get_theme_mods(ctx).map_err(theme_err)
}

/// A PHP `sprintf( $format, $template_uri, $stylesheet_uri )` for formats that
/// only use `%s`, `%N$s` and `%%`.
pub(crate) fn sprintf_uris(format: &[u8], args: &[Vec<u8>; 2]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut next = 0;
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            out.push(format[i]);
            i += 1;
            continue;
        }
        i += 1;
        match format.get(i) {
            Some(b'%') => {
                out.push(b'%');
                i += 1;
            }
            Some(b's') => {
                out.extend_from_slice(args.get(next).ok_or("ArgumentCountError")?);
                next += 1;
                i += 1;
            }
            Some(d) if d.is_ascii_digit() => {
                let start = i;
                while format.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                let n: usize = std::str::from_utf8(&format[start..i])
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                if format.get(i) == Some(&b'$') && format.get(i + 1) == Some(&b's') && n >= 1 {
                    out.extend_from_slice(args.get(n - 1).ok_or("ArgumentCountError")?);
                    i += 2;
                } else if format.get(i) == Some(&b's') {
                    // `%5s`: the next argument, padded on the left to the width.
                    let arg = args.get(next).ok_or("ArgumentCountError")?;
                    next += 1;
                    out.extend(std::iter::repeat_n(b' ', n.saturating_sub(arg.len())));
                    out.extend_from_slice(arg);
                    i += 1;
                } else {
                    return Err("sprintf specifier in a theme mod default".into());
                }
            }
            // A trailing lone `%` was already removed by get_theme_mod().
            _ => return Err("sprintf specifier in a theme mod default".into()),
        }
    }
    Ok(out)
}

/// get_theme_mod( $name, $default_value )
pub(crate) fn get_theme_mod(ctx: &mut Ctx, name: &str, default: Value) -> Result<Value> {
    let default = match default {
        Value::String(text) if mods::has_uri_placeholder(&text) => {
            // Only reached for the default: a stored mod is returned as is.
            let stored = get_theme_mods(ctx)?
                .get(&wprs_php::Key::from_bytes(name.as_bytes().to_vec()))
                .is_some_and(|v| *v != Value::Null);
            if stored {
                Value::String(text)
            } else {
                // preg_replace( '#(?<!%)%$#', '', $default )
                let mut text = text;
                if text.last() == Some(&b'%') && (text.len() < 2 || text[text.len() - 2] != b'%') {
                    text.pop();
                }
                let template = get_template_directory_uri(ctx)?;
                let stylesheet = get_stylesheet_directory_uri(ctx)?;
                Value::String(sprintf_uris(&text, &[template, stylesheet])?)
            }
        }
        other => other,
    };
    mods::get_theme_mod(ctx, name, default).map_err(theme_err)
}

/// set_theme_mod( $name, $value )
pub(crate) fn set_theme_mod(ctx: &mut Ctx, name: &str, value: Value) -> Result<bool> {
    mods::set_theme_mod(ctx, name, value).map_err(theme_err)
}

/// remove_theme_mod( $name )
pub(crate) fn remove_theme_mod(ctx: &mut Ctx, name: &str) -> Result<()> {
    mods::remove_theme_mod(ctx, name).map_err(theme_err)
}

/// remove_theme_mods()
pub(crate) fn remove_theme_mods(ctx: &mut Ctx) -> Result<()> {
    mods::remove_theme_mods(ctx).map_err(theme_err)
}

fn support(ctx: &mut Ctx, feature: &str, arg: &str) -> Value {
    supports::get_theme_support(ctx, feature, &[Value::String(arg.as_bytes().to_vec())])
}

/// get_header_textcolor()
pub(crate) fn get_header_textcolor(ctx: &mut Ctx) -> Result<Value> {
    let default = support(ctx, "custom-header", "default-text-color");
    get_theme_mod(ctx, "header_textcolor", default)
}

/// display_header_text()
pub(crate) fn display_header_text(ctx: &mut Ctx) -> Result<bool> {
    let header_text = [Value::String(b"header-text".to_vec())];
    if !supports::current_theme_supports(ctx, "custom-header", &header_text).map_err(theme_err)? {
        return Ok(false);
    }
    Ok(get_header_textcolor(ctx)? != Value::String(b"blank".to_vec()))
}

/// get_background_image()
pub(crate) fn get_background_image(ctx: &mut Ctx) -> Result<Value> {
    let default = support(ctx, "custom-background", "default-image");
    get_theme_mod(ctx, "background_image", default)
}

/// get_background_color()
pub(crate) fn get_background_color(ctx: &mut Ctx) -> Result<Value> {
    let default = support(ctx, "custom-background", "default-color");
    get_theme_mod(ctx, "background_color", default)
}

/// echo of a theme mod value: PHP string conversion.
pub(crate) fn echo_value(value: &Value) -> Result<Vec<u8>> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Bool(false) | Value::Null => Ok(Vec::new()),
        Value::Bool(true) => Ok(b"1".to_vec()),
        Value::Int(n) => Ok(n.to_string().into_bytes()),
        _ => Err("echo of a non-scalar theme mod".into()),
    }
}

/// _get_random_header_data() and get_random_header_image() when no default or
/// uploaded headers exist: an empty object, so ''.
pub(crate) fn get_random_header_image(ctx: &mut Ctx) -> Result<Vec<u8>> {
    let header_image_mod = get_theme_mod(ctx, "header_image", Value::String(Vec::new()))?;
    if header_image_mod == Value::String(b"random-uploaded-image".to_vec()) {
        return Err("get_uploaded_header_images()".into());
    }
    Ok(Vec::new())
}

/// is_random_header_image( $type )
pub(crate) fn is_random_header_image(ctx: &mut Ctx, kind: &str) -> Result<bool> {
    let default = support(ctx, "custom-header", "default-image");
    let header_image_mod = get_theme_mod(ctx, "header_image", default)?;
    let empty = !header_image_mod.to_bool();
    let named = |n: &str| header_image_mod == Value::String(n.as_bytes().to_vec());
    if kind == "any" {
        if named("random-default-image")
            || named("random-uploaded-image")
            || (empty && !get_random_header_image(ctx)?.is_empty())
        {
            return Ok(true);
        }
    } else if named(&format!("random-{kind}-image"))
        || (kind == "default" && empty && !get_random_header_image(ctx)?.is_empty())
    {
        return Ok(true);
    }
    Ok(false)
}

/// get_header_image(): `None` is PHP's false.
pub(crate) fn get_header_image(ctx: &mut Ctx) -> Result<Option<Vec<u8>>> {
    let default = support(ctx, "custom-header", "default-image");
    let mut url = get_theme_mod(ctx, "header_image", default)?;
    if url == Value::String(b"remove-header".to_vec()) {
        return Ok(None);
    }
    if is_random_header_image(ctx, "any")? {
        url = Value::String(get_random_header_image(ctx)?);
    }
    let url = wprs_hooks::apply_filters(ctx, "get_header_image", url, &[]);
    let Value::String(url) = url else {
        return Ok(None);
    };
    // trim(): " \n\r\t\v\0"
    let is_trim = |c: &u8| b" \n\r\t\x0b\0".contains(c);
    let start = url.iter().position(|c| !is_trim(c)).unwrap_or(url.len());
    let end = url
        .iter()
        .rposition(|c| !is_trim(c))
        .map_or(start, |p| p + 1);
    let url = crate::login::set_url_scheme(ctx, &url[start..end], None)?;
    Ok(Some(crate::login::sanitize_url(ctx, &url)?))
}

/// has_header_image()
pub(crate) fn has_header_image(ctx: &mut Ctx) -> Result<bool> {
    Ok(get_header_image(ctx)?.is_some_and(|url| !url.is_empty() && url != b"0"))
}

/// header_image(): the markup it prints.
pub(crate) fn header_image(ctx: &mut Ctx) -> Result<Vec<u8>> {
    match get_header_image(ctx)? {
        Some(image) if !image.is_empty() && image != b"0" => crate::login::esc_url(ctx, &image),
        _ => Ok(Vec::new()),
    }
}

/// wp_clean_themes_cache( $clear_update_cache ): the `update_themes`
/// transient, then search_theme_directories( true ), which refreshes the
/// remembered theme roots.
pub(crate) fn wp_clean_themes_cache(ctx: &mut Ctx, clear_update_cache: bool) -> Result<()> {
    if clear_update_cache {
        wprs_options::site_transients::delete(ctx, "update_themes").map_err(|e| e.to_string())?;
    }
    crate::admin::themes::installed(ctx)?;
    Ok(())
}
