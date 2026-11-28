//! Server-side rendering of `core/loginout` (`wp-includes/blocks/loginout.php`).
use crate::blocks::{attribute, wrap, wrapper};
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_hooks::apply_filters;
use wprs_php::Value;

pub(crate) fn renderers<C: ThemeContext>() -> Vec<crate::blocks::Renderer<C>> {
    vec![crate::blocks::Renderer::new(b"core/loginout", render)]
}

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

/// Boolean attribute after `WP_Block_Type::prepare_attributes_for_render()`:
/// `rest_is_boolean()` accepts bools, `0`/`1`, and `"0"`/`"1"`/`"true"`/`"false"`
/// (case-insensitive) without coercing them, while invalid or missing values
/// fall back to the `block.json` default; PHP then evaluates truthiness.
fn bool_attr(block: &Block, name: &str, default: bool) -> bool {
    match attribute(block, &[name]) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Int(0)) => false,
        Some(Value::Int(1)) => true,
        Some(Value::String(s)) if s == b"0" => false,
        Some(Value::String(s))
            if s == b"1" || s.eq_ignore_ascii_case(b"true") || s.eq_ignore_ascii_case(b"false") =>
        {
            true
        }
        _ => default,
    }
}

/// `wp_login_url( $redirect )` (`wp-includes/general-template.php`).
fn login_url<C: ThemeContext>(
    ctx: &mut C,
    siteurl: &[u8],
    redirect: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    let mut url = [siteurl, b"/wp-login.php"].concat();
    if !redirect.is_empty() {
        let encoded = wprs_formatting::query_arg::urlencode(redirect);
        url = wprs_formatting::query_arg::add_query_arg(
            ctx,
            &[(b"redirect_to".to_vec(), Value::String(encoded))],
            &url,
        )
        .map_err(|error| ThemeError::Unsupported(error.to_string()))?;
    }
    match apply_filters(
        ctx,
        "login_url",
        Value::String(url),
        &[Value::String(redirect.to_vec()), Value::Bool(false)],
    ) {
        Value::String(s) => Ok(s),
        _ => unsupported("non-string login_url"),
    }
}

/// `wp_loginout( $redirect, false )` (`wp-includes/general-template.php`).
fn wp_loginout<C: ThemeContext>(
    ctx: &mut C,
    siteurl: &[u8],
    redirect: &[u8],
    logged_in: bool,
) -> Result<Vec<u8>, ThemeError> {
    let link = if logged_in {
        let logout = crate::admin_bar::logout_url(ctx, redirect)?;
        [
            b"<a href=\"".as_slice(),
            &content::esc_url(ctx, &logout)?,
            b"\">Log out</a>",
        ]
        .concat()
    } else {
        let login = login_url(ctx, siteurl, redirect)?;
        [
            b"<a href=\"".as_slice(),
            &content::esc_url(ctx, &login)?,
            b"\">Log in</a>",
        ]
        .concat()
    };
    match apply_filters(ctx, "loginout", Value::String(link), &[]) {
        Value::String(s) => Ok(s),
        _ => unsupported("non-string loginout"),
    }
}

/// `wp_login_form( array( 'echo' => false ) )` with the block-theme button
/// classes applied to the submit input (`render_block_core_loginout`).
fn login_form<C: ThemeContext>(
    ctx: &mut C,
    siteurl: &[u8],
    current_url: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    for hook in [
        "login_form_defaults",
        "login_form_top",
        "login_form_middle",
        "login_form_bottom",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    let action = [siteurl, b"/wp-login.php"].concat();
    let form = [
        b"<form name=\"loginform\" id=\"loginform\" action=\"".as_slice(),
        &content::esc_url(ctx, &action)?,
        b"\" method=\"post\"><p class=\"login-username\">\n\t\t\t\t<label for=\"user_login\">Username or Email Address</label>\n\t\t\t\t<input type=\"text\" name=\"log\" id=\"user_login\" autocomplete=\"username\" class=\"input\" value=\"\" size=\"20\" />\n\t\t\t</p><p class=\"login-password\">\n\t\t\t\t<label for=\"user_pass\">Password</label>\n\t\t\t\t<input type=\"password\" name=\"pwd\" id=\"user_pass\" autocomplete=\"current-password\" spellcheck=\"false\" class=\"input\" value=\"\" size=\"20\" />\n\t\t\t</p><p class=\"login-remember\"><label><input name=\"rememberme\" type=\"checkbox\" id=\"rememberme\" value=\"forever\" /> Remember Me</label></p><p class=\"login-submit\">\n\t\t\t\t<input type=\"submit\" name=\"wp-submit\" id=\"wp-submit\" class=\"button button-primary%BLOCK_BUTTON%\" value=\"Log In\" />\n\t\t\t\t<input type=\"hidden\" name=\"redirect_to\" value=\"",
        &content::esc_url(ctx, current_url)?,
        b"\" />\n\t\t\t</p></form>",
    ]
    .concat();
    // wp_is_block_theme(): the submit input gets the button classes.
    let button: &[u8] = if crate::classic::loaded(ctx).is_none() {
        b" wp-block-button__link wp-element-button"
    } else {
        b""
    };
    Ok(content::replace(&form, b"%BLOCK_BUTTON%", button))
}

/// `render_block_core_loginout` (`wp-includes/blocks/loginout.php`).
pub(crate) fn render<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    _inner: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if ctx.hooks().has("site_url", None, None).to_bool() {
        return unsupported("site_url callbacks");
    }
    let Value::String(siteurl) = wprs_options::get(ctx, "siteurl", None)? else {
        return unsupported("non-string siteurl");
    };
    if !siteurl.starts_with(b"http://") {
        return unsupported("non-HTTP siteurl for the login link");
    }
    let current_url = [
        b"http://".as_slice(),
        &ctx.request_host(),
        &ctx.request_uri(),
    ]
    .concat();
    let logged_in = ctx.current_user_id() != 0;
    let redirect: &[u8] = if bool_attr(block, "redirectToCurrent", true) {
        &current_url
    } else {
        b""
    };
    let mut contents = wp_loginout(ctx, &siteurl, redirect, logged_in)?;
    let classes: &[u8] = if !logged_in && bool_attr(block, "displayLoginAsForm", false) {
        contents = login_form(ctx, &siteurl, &current_url)?;
        b"logged-out has-login-form"
    } else if logged_in {
        b"logged-in"
    } else {
        b"logged-out"
    };
    Ok(wrap("div", &wrapper(ctx, block, classes)?, &contents))
}
