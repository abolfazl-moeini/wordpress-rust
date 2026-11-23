//! link-template.php: the posts-page links of the main query (next_posts,
//! previous_posts, get_next_posts_link, get_posts_nav_link and the echoing
//! wrappers). `$paged` is the main query's `paged` variable.

use crate::{ThemeContext, ThemeError};
use wprs_feeds::content;
use wprs_php::{Key, Value};

fn paged<C: ThemeContext>(ctx: &mut C) -> Result<i64, ThemeError> {
    let main = crate::classic::conditional::main_query(ctx)?;
    Ok(main
        .vars
        .get(&Key::from_bytes(b"paged".to_vec()))
        .map_or(0, Value::to_int))
}

fn is_single<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    Ok(crate::classic::conditional::main_query(ctx)?
        .flags
        .is_single)
}

/// preg_replace( '/&([^#])(?![a-z]{1,8};)/i', '&#038;$1', $text ).
fn escape_ampersands(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i] == b'&' && i + 1 < text.len() && text[i + 1] != b'#' {
            let after = i + 2;
            let letters = text[after..]
                .iter()
                .take_while(|c| c.is_ascii_alphabetic())
                .count();
            let entity = (1..=letters.min(8)).any(|n| text.get(after + n) == Some(&b';'));
            if !entity {
                out.extend_from_slice(b"&#038;");
                out.push(text[i + 1]);
                i += 2;
                continue;
            }
        }
        out.push(text[i]);
        i += 1;
    }
    out
}

/// get_next_posts_page_link( $max_page ): null on single views or past the last page.
pub fn get_next_posts_page_link<C: ThemeContext>(
    ctx: &mut C,
    max_page: i64,
) -> Result<Option<Vec<u8>>, ThemeError> {
    if is_single(ctx)? {
        return Ok(None);
    }
    let current = paged(ctx)?;
    let next_page = (if current != 0 { current } else { 1 }) + 1;
    if max_page == 0 || max_page >= next_page {
        return crate::query_loop::pagenum_link(ctx, next_page).map(Some);
    }
    Ok(None)
}

/// next_posts( $max_page, false ).
pub fn next_posts<C: ThemeContext>(ctx: &mut C, max_page: i64) -> Result<Vec<u8>, ThemeError> {
    match get_next_posts_page_link(ctx, max_page)? {
        Some(link) if !link.is_empty() && link != b"0" => Ok(content::esc_url(ctx, &link)?),
        _ => Ok(Vec::new()),
    }
}

/// get_previous_posts_page_link(): null on single views.
pub fn get_previous_posts_page_link<C: ThemeContext>(
    ctx: &mut C,
) -> Result<Option<Vec<u8>>, ThemeError> {
    if is_single(ctx)? {
        return Ok(None);
    }
    let previous = (paged(ctx)? - 1).max(1);
    crate::query_loop::pagenum_link(ctx, previous).map(Some)
}

/// previous_posts( false ).
pub fn previous_posts<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    match get_previous_posts_page_link(ctx)? {
        Some(link) if !link.is_empty() && link != b"0" => Ok(content::esc_url(ctx, &link)?),
        _ => Ok(Vec::new()),
    }
}

fn link_attributes<C: ThemeContext>(ctx: &mut C, hook: &str) -> Result<Vec<u8>, ThemeError> {
    crate::comments::require_unhooked(ctx, &[hook])?;
    Ok(Vec::new())
}

fn anchor(href: &[u8], attr: &[u8], label: &[u8]) -> Vec<u8> {
    [
        b"<a href=\"".as_slice(),
        href,
        b"\" ",
        attr,
        b">",
        &escape_ampersands(label),
        b"</a>",
    ]
    .concat()
}

/// get_next_posts_link( $label, $max_page ): null when there is no next page.
pub fn get_next_posts_link<C: ThemeContext>(
    ctx: &mut C,
    label: Option<&str>,
    max_page: i64,
) -> Result<Option<Vec<u8>>, ThemeError> {
    let main = crate::classic::conditional::main_query(ctx)?;
    let max_page = if max_page != 0 {
        max_page
    } else {
        main.max_num_pages
    };
    let current = paged(ctx)?;
    let next_page = (if current != 0 { current } else { 1 }) + 1;
    let label = label.unwrap_or("Next Page &raquo;");
    if !is_single(ctx)? && next_page <= max_page {
        let attr = link_attributes(ctx, "next_posts_link_attributes")?;
        let href = next_posts(ctx, max_page)?;
        return Ok(Some(anchor(&href, &attr, label.as_bytes())));
    }
    Ok(None)
}

/// get_previous_posts_link( $label ): null on the first page.
pub fn get_previous_posts_link<C: ThemeContext>(
    ctx: &mut C,
    label: Option<&str>,
) -> Result<Option<Vec<u8>>, ThemeError> {
    let label = label.unwrap_or("&laquo; Previous Page");
    if !is_single(ctx)? && paged(ctx)? > 1 {
        let attr = link_attributes(ctx, "previous_posts_link_attributes")?;
        let href = previous_posts(ctx)?;
        return Ok(Some(anchor(&href, &attr, label.as_bytes())));
    }
    Ok(None)
}

/// next_posts_link( $label, $max_page ).
pub fn next_posts_link<C: ThemeContext>(
    ctx: &mut C,
    label: Option<&str>,
    max_page: i64,
) -> Result<(), ThemeError> {
    if let Some(link) = get_next_posts_link(ctx, label, max_page)? {
        crate::classic::echo(ctx, link);
    }
    Ok(())
}

/// previous_posts_link( $label ).
pub fn previous_posts_link<C: ThemeContext>(
    ctx: &mut C,
    label: Option<&str>,
) -> Result<(), ThemeError> {
    if let Some(link) = get_previous_posts_link(ctx, label)? {
        crate::classic::echo(ctx, link);
    }
    Ok(())
}

/// get_posts_nav_link( [ sep, prelabel, nxtlabel ] ); `None` keeps the default.
pub fn get_posts_nav_link<C: ThemeContext>(
    ctx: &mut C,
    sep: Option<&str>,
    prelabel: Option<&str>,
    nxtlabel: Option<&str>,
) -> Result<Vec<u8>, ThemeError> {
    let main = crate::classic::conditional::main_query(ctx)?;
    if main.flags.is_singular {
        return Ok(Vec::new());
    }
    let mut sep = sep.unwrap_or(" &#8212; ").to_string();
    let current = paged(ctx)?;
    if current < 2 || current >= main.max_num_pages {
        sep.clear();
    }
    let mut out = Vec::new();
    if main.max_num_pages > 1 {
        out.extend(get_previous_posts_link(ctx, prelabel)?.unwrap_or_default());
        out.extend(escape_ampersands(sep.as_bytes()));
        out.extend(get_next_posts_link(ctx, nxtlabel, 0)?.unwrap_or_default());
    }
    Ok(out)
}

/// posts_nav_link( $sep, $prelabel, $nxtlabel ): empty arguments keep the defaults.
pub fn posts_nav_link<C: ThemeContext>(
    ctx: &mut C,
    sep: &str,
    prelabel: &str,
    nxtlabel: &str,
) -> Result<(), ThemeError> {
    fn keep(s: &str) -> Option<&str> {
        (!s.is_empty() && s != "0").then_some(s)
    }
    let link = get_posts_nav_link(ctx, keep(sep), keep(prelabel), keep(nxtlabel))?;
    crate::classic::echo(ctx, link);
    Ok(())
}
