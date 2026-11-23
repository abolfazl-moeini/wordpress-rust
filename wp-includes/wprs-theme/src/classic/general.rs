//! general-template.php and link-template.php tags classic templates call:
//! language_attributes(), bloginfo(), get_search_form(), wp_unique_id(),
//! home_url() and the_privacy_policy_link().
use super::{echo, take_hook_error};
use crate::{ThemeContext, ThemeError, page};
use wprs_hooks::{apply_filters, do_action};
use wprs_php::{Key, PhpArray, Value};

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn string(value: Value, what: &str) -> Result<Vec<u8>, ThemeError> {
    match value {
        Value::String(s) => Ok(s),
        Value::Null | Value::Bool(false) => Ok(Vec::new()),
        _ => unsupported(format!("non-string {what} results")),
    }
}

/// is_rtl() and get_bloginfo( 'language' ) for the supported locales.
fn language<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    let locale = page::option(ctx, "WPLANG")?;
    if !locale.is_empty() && locale != b"en_US" {
        return unsupported("localized classic themes");
    }
    crate::comments::require_unhooked(ctx, &["locale", "pre_determine_locale"])?;
    Ok(b"en-US".to_vec())
}

/// get_language_attributes( 'html' ).
pub fn get_language_attributes<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    get_language_attributes_doctype(ctx, "html")
}

/// get_language_attributes( $doctype ).
pub fn get_language_attributes_doctype<C: ThemeContext>(
    ctx: &mut C,
    doctype: &str,
) -> Result<Vec<u8>, ThemeError> {
    let mut attributes: Vec<Vec<u8>> = Vec::new();
    if is_rtl(ctx)? {
        attributes.push(b"dir=\"rtl\"".to_vec());
    }
    let lang = language(ctx)?;
    let html_type = page::option(ctx, "html_type")?;
    if !lang.is_empty() && lang != b"0" {
        let lang = wprs_feeds::content::esc_attr(ctx, &lang)?;
        if html_type == b"text/html" || doctype == "html" {
            attributes.push([b"lang=\"".as_slice(), &lang, b"\""].concat());
        }
        let truthy = !html_type.is_empty() && html_type != b"0";
        if (truthy && html_type != b"text/html") || doctype == "xhtml" {
            attributes.push([b"xml:lang=\"".as_slice(), &lang, b"\""].concat());
        }
    }
    let output = attributes.join(&b' ');
    let filtered = apply_filters(
        ctx,
        "language_attributes",
        Value::String(output),
        &[Value::String(doctype.as_bytes().to_vec())],
    );
    take_hook_error(ctx)?;
    string(filtered, "language_attributes")
}

/// language_attributes( $doctype ).
pub fn language_attributes_doctype<C: ThemeContext>(
    ctx: &mut C,
    doctype: &str,
) -> Result<(), ThemeError> {
    let attributes = get_language_attributes_doctype(ctx, doctype)?;
    echo(ctx, attributes);
    Ok(())
}

/// language_attributes().
pub fn language_attributes<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    language_attributes_doctype(ctx, "html")
}

/// get_bloginfo( $show, 'display' ).
pub fn get_bloginfo<C: ThemeContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, ThemeError> {
    get_bloginfo_filtered(ctx, show, "display")
}

/// get_bloginfo( $show, $filter ). Stylesheet and template URLs are ported
/// for block themes only (get_stylesheet_uri() of classic themes is not).
pub fn get_bloginfo_filtered<C: ThemeContext>(
    ctx: &mut C,
    show: &str,
    filter: &str,
) -> Result<Vec<u8>, ThemeError> {
    let output = match show {
        "home" | "siteurl" | "url" => {
            if show != "url" {
                crate::comments::require_unhooked(ctx, &["deprecated_argument_run"])?;
            }
            page::home(ctx, "")?
        }
        "wpurl" => page::site_url(ctx, "")?,
        "description" => page::option(ctx, "blogdescription")?,
        "rdf_url" | "rss_url" | "rss2_url" | "atom_url" | "comments_atom_url"
        | "comments_rss2_url" => {
            let feed = show.trim_end_matches("_url");
            wprs_feeds::permalinks::get_feed_link(ctx, feed)?
        }
        "pingback_url" => page::site_url(ctx, "xmlrpc.php")?,
        "stylesheet_url" | "stylesheet_directory" | "template_directory" | "template_url" => {
            return unsupported(format!("get_bloginfo( '{show}' ): theme URIs"));
        }
        "admin_email" => page::option(ctx, "admin_email")?,
        "charset" => {
            let charset = page::option(ctx, "blog_charset")?;
            if charset.is_empty() {
                b"UTF-8".to_vec()
            } else {
                charset
            }
        }
        "html_type" => page::option(ctx, "html_type")?,
        "version" => ctx.version().as_bytes().to_vec(),
        "language" => language(ctx)?,
        "text_direction" => {
            crate::comments::require_unhooked(ctx, &["deprecated_argument_run"])?;
            if is_rtl(ctx)? {
                b"rtl".to_vec()
            } else {
                b"ltr".to_vec()
            }
        }
        _ => page::option(ctx, "blogname")?,
    };
    if filter != "display" {
        return Ok(output);
    }
    let hook = if show.contains("url") || show.contains("directory") || show.contains("home") {
        "bloginfo_url"
    } else {
        "bloginfo"
    };
    string(
        apply_filters(
            ctx,
            hook,
            Value::String(output),
            &[Value::String(show.as_bytes().to_vec())],
        ),
        hook,
    )
}

/// bloginfo( $show ).
pub fn bloginfo<C: ThemeContext>(ctx: &mut C, show: &str) -> Result<(), ThemeError> {
    let info = get_bloginfo(ctx, show)?;
    echo(ctx, info);
    Ok(())
}

/// home_url( $path ).
pub fn home_url<C: ThemeContext>(ctx: &mut C, path: &str) -> Result<Vec<u8>, ThemeError> {
    page::home(ctx, path)
}

/// wp_unique_id( $prefix ): the request-wide counter blocks share.
pub fn wp_unique_id<C: ThemeContext>(ctx: &mut C, prefix: &str) -> String {
    ctx.theme_state().unique_id += 1;
    format!("{prefix}{}", ctx.theme_state().unique_id)
}

/// get_search_query( $escaped ).
pub fn get_search_query<C: ThemeContext>(
    ctx: &mut C,
    escaped: bool,
) -> Result<Vec<u8>, ThemeError> {
    let main = match ctx.theme_state().main.clone() {
        Some(main) => main,
        None => return unsupported("get_search_query() without a main query"),
    };
    page::search_query(ctx, &main, escaped)
}

/// The `login` URL scheme of site_url(): the request scheme unless
/// force_ssl_admin() (not ported, refused when hooked or set).
pub fn require_login_scheme<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    crate::comments::require_unhooked(ctx, &["force_ssl_admin", "set_url_scheme"])?;
    Ok(())
}

/// the_search_query().
pub fn the_search_query<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let query = get_search_query(ctx, false)?;
    let filtered = apply_filters(ctx, "the_search_query", Value::String(query), &[]);
    take_hook_error(ctx)?;
    let filtered = string(filtered, "the_search_query")?;
    let escaped = wprs_feeds::content::esc_attr(ctx, &filtered)?;
    echo(ctx, escaped);
    Ok(())
}

/// get_search_form( $args ) with `echo` true: the theme's searchform.php,
/// which reads `$args`.
pub fn get_search_form<C: ThemeContext + 'static>(
    ctx: &mut C,
    args: PhpArray,
) -> Result<(), ThemeError> {
    get_search_form_echo(ctx, args)
}

/// get_search_form( $args ): the markup when `echo` is false (the unhooked
/// builtin form is captured from its echo), None after echoing it.
pub fn get_search_form_value<C: ThemeContext + 'static>(
    ctx: &mut C,
    args: PhpArray,
) -> Result<Option<Vec<u8>>, ThemeError> {
    let key = Key::from_bytes(b"echo".to_vec());
    if args.get(&key).is_none_or(Value::to_bool) {
        get_search_form_echo(ctx, args)?;
        return Ok(None);
    }
    let mut forced = args;
    forced.insert(key, Value::Bool(true));
    super::ob_start(ctx);
    let result = get_search_form_echo(ctx, forced);
    let out = super::ob_get_clean(ctx).unwrap_or_default();
    result?;
    Ok(Some(out))
}

fn get_search_form_echo<C: ThemeContext + 'static>(
    ctx: &mut C,
    args: PhpArray,
) -> Result<(), ThemeError> {
    do_action(ctx, "pre_get_search_form", &[Value::Array(args.clone())]);
    take_hook_error(ctx)?;
    let mut parsed = args;
    for (name, value) in [
        ("echo", Value::Bool(true)),
        ("aria_label", Value::String(Vec::new())),
    ] {
        let key = Key::from_bytes(name.as_bytes().to_vec());
        if parsed.get(&key).is_none() {
            parsed.insert(key, value);
        }
    }
    crate::comments::require_unhooked(
        ctx,
        &["search_form_args", "search_form_format", "get_search_form"],
    )?;
    if !parsed
        .get(&Key::from_bytes(b"echo".to_vec()))
        .is_some_and(Value::to_bool)
    {
        return unsupported("get_search_form() returning its markup");
    }
    let Some(active) = super::active(ctx)? else {
        // A bundled block theme has no searchform.php and supports html5
        // search forms (_add_default_theme_supports); others refuse.
        crate::bundled::active(ctx)?;
        return builtin_search_form(ctx, &parsed, true);
    };
    let Some(located) = super::locate_template(ctx, active, &[b"searchform.php".to_vec()])? else {
        let html5 = super::supports::current_theme_supports(
            ctx,
            "html5",
            &[Value::String(b"search-form".to_vec())],
        )?;
        return builtin_search_form(ctx, &parsed, html5);
    };
    super::include(ctx, active, &located, false, &parsed)
}

/// The markup get_search_form() builds when the theme has no searchform.php.
fn builtin_search_form<C: ThemeContext + 'static>(
    ctx: &mut C,
    args: &PhpArray,
    html5: bool,
) -> Result<(), ThemeError> {
    crate::widgets::default_locale(ctx)?;
    let format: &[u8] = if html5 { b"html5" } else { b"xhtml" };
    let filtered = apply_filters(
        ctx,
        "search_form_format",
        Value::String(format.to_vec()),
        &[Value::Array(args.clone())],
    );
    take_hook_error(ctx)?;
    let html5 = matches!(filtered, Value::String(f) if f == b"html5");
    let label = match args.get(&Key::from_bytes(b"aria_label".to_vec())) {
        Some(value) if value.to_bool() => {
            let text = match value {
                Value::String(text) => text.clone(),
                _ => return unsupported("non-string get_search_form() aria_label"),
            };
            let escaped = esc_attr(ctx, &text)?;
            [b"aria-label=\"".as_slice(), &escaped, b"\" "].concat()
        }
        _ => Vec::new(),
    };
    let home = home_url(ctx, "/")?;
    let action = esc_url(ctx, &home)?;
    let query = get_search_query(ctx, true)?;
    let form = if html5 {
        [
            b"<form role=\"search\" ".as_slice(),
            &label,
            b"method=\"get\" class=\"search-form\" action=\"",
            &action,
            b"\">\n\t\t\t\t<label>\n\t\t\t\t\t<span class=\"screen-reader-text\">Search for:</span>\n\t\t\t\t\t<input type=\"search\" class=\"search-field\" placeholder=\"Search &hellip;\" value=\"",
            &query,
            b"\" name=\"s\" />\n\t\t\t\t</label>\n\t\t\t\t<input type=\"submit\" class=\"search-submit\" value=\"Search\" />\n\t\t\t</form>",
        ]
        .concat()
    } else {
        [
            b"<form role=\"search\" ".as_slice(),
            &label,
            b"method=\"get\" id=\"searchform\" class=\"searchform\" action=\"",
            &action,
            b"\">\n\t\t\t\t<div>\n\t\t\t\t\t<label class=\"screen-reader-text\" for=\"s\">Search for:</label>\n\t\t\t\t\t<input type=\"text\" value=\"",
            &query,
            b"\" name=\"s\" id=\"s\" />\n\t\t\t\t\t<input type=\"submit\" id=\"searchsubmit\" value=\"Search\" />\n\t\t\t\t</div>\n\t\t\t</form>",
        ]
        .concat()
    };
    echo(ctx, form);
    Ok(())
}

/// get_privacy_policy_url(), with the policy page ID.
pub fn privacy_policy_url<C: ThemeContext>(ctx: &mut C) -> Result<(Vec<u8>, i64), ThemeError> {
    let id = Value::String(page::option(ctx, "wp_page_for_privacy_policy")?).to_int();
    let mut url = Vec::new();
    if id != 0
        && let Some(post) = crate::comments::get_post(ctx, id)?
        && wprs_feeds::permalinks::get_post_status(ctx, &post)? == b"publish"
    {
        url = wprs_feeds::content::get_permalink(ctx, &post)?;
    }
    let filtered = apply_filters(
        ctx,
        "privacy_policy_url",
        Value::String(url),
        &[Value::Int(id)],
    );
    take_hook_error(ctx)?;
    Ok((string(filtered, "privacy_policy_url")?, id))
}

/// the_privacy_policy_link( $before, $after ).
pub fn the_privacy_policy_link<C: ThemeContext>(
    ctx: &mut C,
    before: &str,
    after: &str,
) -> Result<(), ThemeError> {
    let link = get_the_privacy_policy_link(ctx, before, after)?;
    echo(ctx, link);
    Ok(())
}

/// get_the_privacy_policy_link( $before, $after ).
pub fn get_the_privacy_policy_link<C: ThemeContext>(
    ctx: &mut C,
    before: &str,
    after: &str,
) -> Result<Vec<u8>, ThemeError> {
    let (url, id) = privacy_policy_url(ctx)?;
    let title = if id != 0 {
        match crate::comments::get_post(ctx, id)? {
            Some(post) => wprs_feeds::content::get_the_title(ctx, &post)?,
            None => Vec::new(),
        }
    } else {
        Vec::new()
    };
    let mut link = Vec::new();
    if !url.is_empty() && !title.is_empty() {
        let href = wprs_feeds::content::esc_url(ctx, &url)?;
        let text = crate::comments::esc_html(ctx, &title)?;
        link = [
            b"<a class=\"privacy-policy-link\" href=\"".as_slice(),
            &href,
            b"\" rel=\"privacy-policy\">",
            &text,
            b"</a>",
        ]
        .concat();
    }
    let filtered = apply_filters(
        ctx,
        "the_privacy_policy_link",
        Value::String(link),
        &[Value::String(url)],
    );
    take_hook_error(ctx)?;
    let link = string(filtered, "the_privacy_policy_link")?;
    Ok(if link.is_empty() {
        Vec::new()
    } else {
        [before.as_bytes(), &link, after.as_bytes()].concat()
    })
}

/// body_class( $css_class ) with no extra classes.
pub fn body_class<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let main = super::conditional::main_query(ctx)?;
    let (queried, _) = wprs_query::wp_query::get_queried_object(ctx, &main)?;
    let classes = page::body_classes(ctx, &main, &queried)?.join(&b' ');
    let classes = wprs_feeds::content::esc_attr(ctx, &classes)?;
    echo(ctx, [b"class=\"".as_slice(), &classes, b"\""].concat());
    Ok(())
}

/// get_bloginfo( $show ) in the raw context (no `bloginfo` filter).
pub fn get_bloginfo_raw<C: ThemeContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, ThemeError> {
    get_bloginfo_filtered(ctx, show, "raw")
}

/// esc_url( $url ).
pub fn esc_url<C: ThemeContext>(ctx: &mut C, url: &[u8]) -> Result<Vec<u8>, ThemeError> {
    Ok(wprs_feeds::content::esc_url(ctx, url)?)
}

/// esc_attr( $text ).
pub fn esc_attr<C: ThemeContext>(ctx: &mut C, text: &[u8]) -> Result<Vec<u8>, ThemeError> {
    Ok(wprs_feeds::content::esc_attr(ctx, text)?)
}

/// esc_html( $text ).
pub fn esc_html<C: ThemeContext>(ctx: &mut C, text: &[u8]) -> Result<Vec<u8>, ThemeError> {
    crate::comments::esc_html(ctx, text)
}

/// is_rtl() for the supported locales (refuses others).
pub fn is_rtl<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    language(ctx)?;
    Ok(false)
}

/// wp_kses_post( $data ).
pub fn wp_kses_post<C: ThemeContext>(ctx: &mut C, data: &[u8]) -> Result<Vec<u8>, ThemeError> {
    wprs_formatting::kses::kses_context(ctx, data, &Value::String(b"post".to_vec()))
        .map_err(|e| ThemeError::Unsupported(format!("wp_kses_post: {e:?}")))
}

/// get_the_author_meta( $field, $user_id ) for the ported fields.
pub fn get_the_author_meta<C: ThemeContext>(
    ctx: &mut C,
    user_id: i64,
    field: &str,
) -> Result<Vec<u8>, ThemeError> {
    let p = ctx.table_prefix();
    let value = match field {
        "description" => ctx
            .query_column(&format!(
                "SELECT meta_value FROM {p}usermeta WHERE user_id = {user_id} AND meta_key = 'description' ORDER BY umeta_id ASC LIMIT 1"
            ))?
            .into_iter()
            .next()
            .unwrap_or_default(),
        "display_name" | "user_nicename" => ctx
            .query_column(&format!(
                "SELECT {field} FROM {p}users WHERE ID = {user_id} LIMIT 1"
            ))?
            .into_iter()
            .next()
            .unwrap_or_default(),
        _ => return unsupported(format!("get_the_author_meta( {field} )")),
    };
    let filtered = apply_filters(
        ctx,
        &format!("get_the_author_{field}"),
        Value::String(value),
        &[Value::Int(user_id), Value::Bool(false)],
    );
    take_hook_error(ctx)?;
    string(filtered, "get_the_author_meta")
}

/// get_the_author() for a post author.
pub fn get_the_author<C: ThemeContext>(ctx: &mut C, user_id: i64) -> Result<Vec<u8>, ThemeError> {
    let name = get_the_author_meta(ctx, user_id, "display_name")?;
    let filtered = apply_filters(ctx, "the_author", Value::String(name), &[]);
    take_hook_error(ctx)?;
    string(filtered, "the_author")
}

/// get_author_posts_url( $author_id ).
pub fn get_author_posts_url<C: ThemeContext>(
    ctx: &mut C,
    user_id: i64,
) -> Result<Vec<u8>, ThemeError> {
    let nicename = get_the_author_meta(ctx, user_id, "user_nicename")?;
    Ok(wprs_feeds::permalinks::get_author_posts_url(
        ctx, user_id, &nicename,
    )?)
}

/// PHP's round( $value, $precision ) as echo prints the result.
pub fn php_round(value: f64, precision: i32) -> String {
    let factor = 10f64.powi(precision);
    let rounded = (value * factor).round() / factor;
    let text = format!("{rounded:.*}", precision as usize);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// single_post_title( '', false ): the queried post's title, or empty.
pub fn single_post_title<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    Ok(single_post_title_opt(ctx)?.unwrap_or_default())
}

/// single_post_title( '', false ): the queried post's title, or None (null).
pub fn single_post_title_opt<C: ThemeContext>(ctx: &mut C) -> Result<Option<Vec<u8>>, ThemeError> {
    let main = super::conditional::main_query(ctx)?;
    let (queried, _) = wprs_query::wp_query::get_queried_object(ctx, &main)?;
    let Some(wprs_query::wp_query::QueriedObject::Post(post)) = queried else {
        return Ok(None);
    };
    let title = wprs_feeds::content::field(&post, "post_title");
    let filtered = apply_filters(
        ctx,
        "single_post_title",
        Value::String(title),
        &[wprs_feeds::content::post_value(&post)],
    );
    take_hook_error(ctx)?;
    string(filtered, "single_post_title").map(Some)
}

/// single_post_title( $prefix, $display ): echoes, or returns the title.
pub fn single_post_title_with<C: ThemeContext>(
    ctx: &mut C,
    prefix: &[u8],
    display: bool,
) -> Result<Option<Vec<u8>>, ThemeError> {
    let Some(title) = single_post_title_opt(ctx)? else {
        return Ok(None);
    };
    let text = [prefix, &title].concat();
    if display {
        echo(ctx, text);
        return Ok(None);
    }
    Ok(Some(text))
}

/// single_term_title( $prefix, $display ), which single_cat_title() and
/// single_tag_title() call.
pub fn single_term_title_with<C: ThemeContext>(
    ctx: &mut C,
    prefix: &[u8],
    display: bool,
) -> Result<Option<Vec<u8>>, ThemeError> {
    let main = super::conditional::main_query(ctx)?;
    let Some(name) = crate::query_loop::single_term_title(ctx, &main)? else {
        return Ok(None);
    };
    let text = [prefix, &name].concat();
    if display {
        echo(ctx, text);
        return Ok(None);
    }
    Ok(Some(text))
}

/// single_month_title( $prefix, $display ): None is PHP false, Some(None) is
/// the null of an echoed title.
pub fn single_month_title_with<C: ThemeContext>(
    ctx: &mut C,
    prefix: &[u8],
    display: bool,
) -> Result<Option<Option<Vec<u8>>>, ThemeError> {
    let var = |ctx: &mut C, name: &str| -> Result<Vec<u8>, ThemeError> {
        Ok(match super::post::get_query_var(ctx, name)? {
            Some(Value::String(s)) => s,
            Some(Value::Null) | None => Vec::new(),
            Some(other) => other.to_string_bytes(),
        })
    };
    let not_empty = |s: &[u8]| !s.is_empty() && s != b"0";
    let m = var(ctx, "m")?;
    let year = var(ctx, "year")?;
    let monthnum = var(ctx, "monthnum")?;
    let (my_year, month_number): (Vec<u8>, Vec<u8>) = if not_empty(&monthnum) && not_empty(&year) {
        (year, monthnum)
    } else if not_empty(&m) {
        let at = |from: usize, len: usize| -> Vec<u8> {
            m.get(from..)
                .map_or_else(Vec::new, |rest| rest[..rest.len().min(len)].to_vec())
        };
        (at(0, 4), at(4, 2))
    } else {
        return Ok(None);
    };
    // WP_Locale::get_month( zeroise( $month_number, 2 ) ): an unknown number
    // reads an undefined array key, which is null.
    let number = String::from_utf8_lossy(&month_number)
        .trim()
        .parse::<i64>()
        .ok();
    let Some(month) = number
        .filter(|n| (1..=12).contains(n) && month_number.iter().all(u8::is_ascii_digit))
        .and_then(|n| crate::widgets::month_name(n).ok())
    else {
        return Ok(None);
    };
    let text = [prefix, month.as_bytes(), prefix, &my_year].concat();
    if display {
        echo(ctx, text);
        return Ok(Some(None));
    }
    Ok(Some(Some(text)))
}

/// get_the_archive_title().
pub fn get_the_archive_title<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    let main = super::conditional::main_query(ctx)?;
    crate::query_loop::archive_title(ctx, &main, true)
}

/// the_archive_title( $before, $after ).
pub fn the_archive_title<C: ThemeContext>(
    ctx: &mut C,
    before: &[u8],
    after: &[u8],
) -> Result<(), ThemeError> {
    let title = get_the_archive_title(ctx)?;
    if !title.is_empty() {
        echo(ctx, [before, &title, after].concat());
    }
    Ok(())
}

/// the_archive_description( $before, $after ).
pub fn the_archive_description<C: ThemeContext>(
    ctx: &mut C,
    before: &[u8],
    after: &[u8],
) -> Result<(), ThemeError> {
    let description = get_the_archive_description(ctx)?;
    if !description.is_empty() && description != b"0" {
        echo(ctx, [before, &description, after].concat());
    }
    Ok(())
}

/// get_the_archive_description().
pub fn get_the_archive_description<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    let main = super::conditional::main_query(ctx)?;
    let description = if main.flags.is_author {
        let (_, id) = wprs_query::wp_query::get_queried_object(ctx, &main)?;
        get_the_author_meta(ctx, id, "description")?
    } else if main.flags.is_post_type_archive {
        return unsupported("post type archive descriptions");
    } else {
        crate::query_loop::queried_term_description(ctx)?
    };
    let filtered = apply_filters(
        ctx,
        "get_the_archive_description",
        Value::String(description),
        &[],
    );
    take_hook_error(ctx)?;
    string(filtered, "get_the_archive_description")
}

/// wpautop( $text ).
pub fn wpautop(text: &[u8]) -> Result<Vec<u8>, ThemeError> {
    wprs_formatting::autop::wpautop(text, true)
        .map_err(|e| ThemeError::Unsupported(format!("wpautop: {e:?}")))
}

/// get_avatar( $user_id, $size ).
pub fn get_avatar_for_user<C: ThemeContext>(
    ctx: &mut C,
    user_id: i64,
    size: i64,
) -> Result<Vec<u8>, ThemeError> {
    crate::comments::get_user_avatar(ctx, user_id, size, b"", b"")
}
