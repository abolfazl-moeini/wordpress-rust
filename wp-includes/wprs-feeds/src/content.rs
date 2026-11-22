//! Default callbacks and helpers for the_content, the_content_feed,
//! get_the_excerpt/the_excerpt_rss, the_title/the_title_rss, the_author,
//! bloginfo and document_title, plus get_the_content, get_permalink and
//! post_password_required for anonymous requests.
use crate::{FeedContext, FeedError, unsupported};
use std::sync::Arc;
use wprs_blocks::Block;
use wprs_formatting::{autop, chars, smilies, texturize};
use wprs_hooks::{Callback, Registry, apply_filters};
use wprs_php::pcre;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;
use wprs_query::wp_query::{WpQuery, post_field, post_id};

pub fn field(post: &Row, name: &str) -> Vec<u8> {
    post_field(post, name).unwrap_or_default().to_vec()
}
fn text(v: &[u8]) -> Value {
    Value::String(v.to_vec())
}
fn bytes(v: &Value) -> Vec<u8> {
    match v {
        Value::String(s) => s.clone(),
        Value::Int(n) => n.to_string().into_bytes(),
        _ => Vec::new(),
    }
}
pub fn post_value(post: &Row) -> Value {
    let mut properties = PhpArray::new();
    for (name, value) in post {
        properties.insert(
            Key::from_bytes(name.as_bytes().to_vec()),
            value.clone().map_or(Value::Null, Value::String),
        );
    }
    Value::Object {
        class: "WP_Post".into(),
        properties,
    }
}
fn current_post<C: FeedContext>(ctx: &mut C) -> Option<Row> {
    ctx.feed_state().post.clone()
}
fn option_bytes<C: FeedContext>(ctx: &mut C, name: &str) -> Result<Vec<u8>, FeedError> {
    Ok(match wprs_options::get(ctx, name, None)? {
        Value::String(s) => s,
        Value::Int(n) => n.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        _ => Vec::new(),
    })
}

/// link-template.php::home_url($path) with the default scheme on an http request.
pub fn home_url<C: FeedContext>(ctx: &mut C, path: &[u8]) -> Result<Vec<u8>, FeedError> {
    let mut url = option_bytes(ctx, "home")?;
    if url.starts_with(b"https://") {
        return unsupported("https home URLs");
    }
    if !path.is_empty() {
        let start = path.iter().position(|c| *c != b'/').unwrap_or(path.len());
        url.push(b'/');
        url.extend_from_slice(&path[start..]);
    }
    Ok(bytes(&apply_filters(
        ctx,
        "home_url",
        text(&url),
        &[text(path), Value::Null, Value::Null],
    )))
}

/// link-template.php::get_permalink.
pub fn get_permalink<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    crate::permalinks::get_permalink(ctx, post)
}

/// post-template.php::post_password_required for a request without the
/// wp-postpass cookie (password cookies are not ported).
pub fn post_password_required<C: FeedContext>(ctx: &mut C, post: &Row) -> bool {
    let required = !field(post, "post_password").is_empty();
    apply_filters(
        ctx,
        "post_password_required",
        Value::Bool(required),
        &[post_value(post)],
    )
    .to_bool()
}

/// post-template.php::get_the_password_form for an anonymous visitor.
pub fn password_form<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let id = post_id(post);
    let field_id = format!("pwbox-{id}");
    let permalink = get_permalink(ctx, post)?;
    let escaped = esc_attr(ctx, &permalink)?;
    let redirect = [
        b"<input type=\"hidden\" name=\"redirect_to\" value=\"".as_slice(),
        &escaped,
        b"\" />",
    ]
    .concat();
    let (button_class, open, close): (&[u8], &[u8], &[u8]) = if ctx.is_block_theme() {
        if !ctx
            .render_state()
            .enqueued_styles
            .iter()
            .any(|h| h == "wp-block-button")
        {
            ctx.render_state()
                .enqueued_styles
                .push("wp-block-button".into());
        }
        (
            b" class=\"wp-block-button__link wp-element-button\"",
            b"<span class=\"wp-block-button\">",
            b"</span>",
        )
    } else {
        (b"", b"", b"")
    };
    let siteurl = option_bytes(ctx, "siteurl")?;
    let action = esc_url(
        ctx,
        &[siteurl.as_slice(), b"/wp-login.php?action=postpass"].concat(),
    )?;
    let output = [
        b"<form action=\"".as_slice(),
        &action,
        b"\" class=\"post-password-form\" method=\"post\">",
        &redirect,
        b"\n\t<p>This content is password-protected. To view it, please enter the password below.</p>\n\t<p><label for=\"",
        field_id.as_bytes(),
        b"\">Password: <input name=\"post_password\" id=\"",
        field_id.as_bytes(),
        b"\" type=\"password\" spellcheck=\"false\" required size=\"20\" /></label> ",
        open,
        b"<input type=\"submit\" name=\"Submit\"",
        button_class,
        b" value=\"Enter\" />",
        close,
        b"</p></form>\n\t",
    ]
    .concat();
    Ok(bytes(&apply_filters(
        ctx,
        "the_password_form",
        text(&output),
        &[post_value(post), text(b"")],
    )))
}

pub fn esc_url<C: FeedContext>(ctx: &mut C, url: &[u8]) -> Result<Vec<u8>, FeedError> {
    match wprs_formatting::url::esc_url(ctx, text(url), Value::Null, text(b"display")) {
        Ok(v) => Ok(bytes(&v)),
        Err(e) => unsupported(e.to_string()),
    }
}
pub fn esc_attr<C: FeedContext>(ctx: &mut C, value: &[u8]) -> Result<Vec<u8>, FeedError> {
    match wprs_formatting::escaping::esc_attr(ctx, value) {
        Ok(v) => Ok(bytes(&v)),
        Err(e) => unsupported(e.to_string()),
    }
}

/// The parts of a WP_Query that WP_Query::generate_postdata reads from `$this`.
#[derive(Debug, Clone, Default)]
pub struct PostdataQuery {
    pub is_single: bool,
    pub is_page: bool,
    pub is_feed: bool,
    pub is_preview: bool,
    /// `$this->get('page')` as an integer (get_posts stores absint()).
    pub page: i64,
}
impl PostdataQuery {
    pub fn of(query: &WpQuery) -> Self {
        Self {
            is_single: query.flags.is_single,
            is_page: query.flags.is_page,
            is_feed: query.flags.is_feed,
            is_preview: query.flags.is_preview,
            page: query
                .vars
                .get(&Key::String(b"page".to_vec()))
                .map_or(0, Value::to_int),
        }
    }
}

/// The elements of WP_Query::generate_postdata that post content reads.
/// `$id`, `$authordata`, `$currentday` and `$currentmonth` are not read here.
#[derive(Debug, Clone)]
pub struct Postdata {
    pub page: i64,
    pub pages: Vec<Vec<u8>>,
    pub multipage: bool,
    pub more: bool,
    pub numpages: i64,
}

/// query.php::get_queried_object_id on the global `$wp_query`.
fn queried_object_id<C: FeedContext>(ctx: &mut C) -> Result<i64, FeedError> {
    let Some(main) = ctx.feed_state().wp_query.clone() else {
        return Ok(0);
    };
    Ok(wprs_query::wp_query::get_queried_object(ctx, &main)?.1)
}

/// The global `$wp_query` as generate_postdata's `$this`.
fn main_postdata_query<C: FeedContext>(ctx: &mut C) -> PostdataQuery {
    ctx.feed_state()
        .wp_query
        .as_deref()
        .map(PostdataQuery::of)
        .unwrap_or_default()
}

/// Records setup_postdata($post) on `query`: the_post has fired.
pub fn setup_postdata<C: FeedContext>(ctx: &mut C, query: &WpQuery, post: &Row) {
    ctx.feed_state().postdata = Some((PostdataQuery::of(query), post.clone()));
}

/// class-wp-query.php::WP_Query::generate_postdata, content elements only.
pub fn generate_postdata<C: FeedContext>(
    ctx: &mut C,
    query: &PostdataQuery,
    post: &Row,
) -> Result<Postdata, FeedError> {
    let mut page = query.page;
    if page == 0 {
        page = 1;
    }
    // get_queried_object_id() is evaluated first in PHP; it has no effect on
    // the result unless is_page() || is_single(), so it is read only then.
    let mut more = if (query.is_page || query.is_single) && queried_object_id(ctx)? == post_id(post)
    {
        true
    } else {
        query.is_feed
    };
    let post_content = field(post, "post_content");
    let pages = if post_content.windows(15).any(|w| w == b"<!--nextpage-->") {
        let mut content = replace(&post_content, b"\n<!--nextpage-->\n", b"<!--nextpage-->");
        content = replace(&content, b"\n<!--nextpage-->", b"<!--nextpage-->");
        content = replace(&content, b"<!--nextpage-->\n", b"<!--nextpage-->");
        content = replace(&content, b"<!-- wp:nextpage -->", b"");
        content = replace(&content, b"<!-- /wp:nextpage -->", b"");
        if content.starts_with(b"<!--nextpage-->") {
            content = content[15..].to_vec();
        }
        explode(&content, b"<!--nextpage-->", None)
    } else {
        vec![post_content]
    };
    let mut list = PhpArray::new();
    for (i, part) in pages.into_iter().enumerate() {
        list.insert(Key::Int(i as i64), Value::String(part));
    }
    let filtered = apply_filters(
        ctx,
        "content_pagination",
        Value::Array(list),
        &[post_value(post)],
    );
    take_error(ctx)?;
    let Value::Array(filtered) = filtered else {
        return unsupported("non-array content_pagination filter result");
    };
    let mut pages = Vec::new();
    for (index, (key, value)) in filtered.iter().enumerate() {
        if *key != Key::Int(index as i64) {
            return unsupported("non-list content_pagination filter result");
        }
        match value {
            Value::String(s) => pages.push(s.clone()),
            _ => return unsupported("non-string content_pagination pages"),
        }
    }
    let numpages = pages.len() as i64;
    let multipage = if numpages > 1 {
        if page > 1 {
            more = true;
        }
        true
    } else {
        false
    };
    Ok(Postdata {
        page,
        pages,
        multipage,
        more,
        numpages,
    })
}

/// The `$page`, `$pages`, `$multipage`, `$more` and `$numpages` globals:
/// None until setup_postdata() has run (the globals are then unset).
pub fn postdata_globals<C: FeedContext>(ctx: &mut C) -> Result<Option<Postdata>, FeedError> {
    let Some((query, post)) = ctx.feed_state().postdata.clone() else {
        return Ok(None);
    };
    Ok(Some(generate_postdata(ctx, &query, &post)?))
}

/// explode($separator, $string[, $limit]) for a non-empty separator.
fn explode(text: &[u8], separator: &[u8], limit: Option<usize>) -> Vec<Vec<u8>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i + separator.len() <= text.len() {
        if limit.is_some_and(|l| parts.len() + 1 >= l) {
            break;
        }
        if &text[i..i + separator.len()] == separator {
            parts.push(text[start..i].to_vec());
            i += separator.len();
            start = i;
        } else {
            i += 1;
        }
    }
    parts.push(text[start..].to_vec());
    parts
}

fn php_trim(s: &[u8]) -> &[u8] {
    let strip = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = s.iter().position(|c| !strip(c)).unwrap_or(s.len());
    let end = s.iter().rposition(|c| !strip(c)).map_or(start, |i| i + 1);
    &s[start..end]
}

/// PHP empty() for a string.
fn empty(s: &[u8]) -> bool {
    s.is_empty() || s == b"0"
}

/// post-template.php::get_the_content() for the global `$post` (`post`),
/// with the default more-link text and `$strip_teaser = false`.
pub fn get_the_content<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    get_the_content_with(ctx, None, false, post, false)
}

/// post-template.php::get_the_content($more_link_text, $strip_teaser, $post).
/// `more_link_text` None is PHP null (the default text); `explicit_post`
/// says whether `$post` was passed rather than taken from the global.
pub fn get_the_content_with<C: FeedContext>(
    ctx: &mut C,
    more_link_text: Option<&[u8]>,
    strip_teaser: bool,
    post: &Row,
    explicit_post: bool,
) -> Result<Vec<u8>, FeedError> {
    let mut strip_teaser = strip_teaser;
    let elements = match ctx.feed_state().postdata.clone() {
        Some((query, setup)) if !explicit_post => generate_postdata(ctx, &query, &setup)?,
        _ => {
            let query = main_postdata_query(ctx);
            generate_postdata(ctx, &query, post)?
        }
    };
    // The default text is built from the_title_attribute() before the
    // password check in PHP; its filters are pure, so it is built only
    // where it is read. `None` here stands for that default.
    let mut more_link_text: Option<Vec<u8>> = more_link_text.map(<[u8]>::to_vec);
    let default_text = more_link_text.is_none();

    if post_password_required(ctx, post) {
        return password_form(ctx, post);
    }

    let mut page = elements.page;
    let count = elements.pages.len() as i64;
    if page > count {
        page = count;
    }
    // An index outside $pages reads as null, which preg_match treats as ''.
    let mut content = usize::try_from(page - 1)
        .ok()
        .and_then(|i| elements.pages.get(i).cloned())
        .unwrap_or_default();
    let mut has_teaser = false;
    let parts = if let Some(groups) = pcre::preg_match(b"/<!--more(.*?)?-->/", &content)? {
        let whole = groups[0]
            .map(|(s, e)| content[s..e].to_vec())
            .unwrap_or_default();
        let inner = groups
            .get(1)
            .copied()
            .flatten()
            .map(|(s, e)| content[s..e].to_vec())
            .unwrap_or_default();
        if has_block(b"more", &content) {
            content = pcre::preg_replace(b"/<!-- \\/?wp:more(.*?) -->/", b"", &content, None)?.0;
        }
        let parts = explode(&content, &whole, Some(2));
        let text_nonempty = default_text || more_link_text.as_deref().is_some_and(|t| !empty(t));
        if !empty(&inner) && text_nonempty {
            let trimmed = php_trim(&inner);
            let no_null = wprs_formatting::protocols::no_null(trimmed, true);
            more_link_text = Some(wprs_php::tags::strip_tags(&no_null));
        }
        has_teaser = true;
        parts
    } else {
        vec![content]
    };

    if field(post, "post_content")
        .windows(15)
        .any(|w| w == b"<!--noteaser-->")
        && (!elements.multipage || page == 1)
    {
        strip_teaser = true;
    }

    let mut output = parts[0].clone();
    if elements.more && strip_teaser && has_teaser {
        output.clear();
    }

    if parts.len() > 1 {
        let id = post_id(post);
        if elements.more {
            output.extend_from_slice(format!("<span id=\"more-{id}\"></span>").as_bytes());
            output.extend_from_slice(&parts[1]);
        } else {
            let link_text = match more_link_text {
                Some(text) => text,
                None => default_more_link_text(ctx, post)?,
            };
            if !empty(&link_text) {
                let permalink = get_permalink(ctx, post)?;
                let link = [
                    b" <a href=\"".as_slice(),
                    &permalink,
                    format!("#more-{id}\" class=\"more-link\">").as_bytes(),
                    &link_text,
                    b"</a>",
                ]
                .concat();
                let filtered = apply_filters(
                    ctx,
                    "the_content_more_link",
                    text(&link),
                    &[text(&link_text)],
                );
                take_error(ctx)?;
                output.extend(bytes(&filtered));
            }
            output = wprs_formatting::balance::force_balance_tags(&output)?;
        }
    }
    Ok(output)
}

/// get_the_content's default `$more_link_text`.
fn default_more_link_text<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    Ok([
        b"<span aria-label=\"Continue reading ".as_slice(),
        &the_title_attribute(ctx, post)?,
        b"\">(more&hellip;)</span>",
    ]
    .concat())
}

/// post-template.php::the_title_attribute(['echo' => false, 'post' => $post]);
/// an empty title returns null, which sprintf prints as ''.
pub fn the_title_attribute<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let title = get_the_title(ctx, post)?;
    if title.is_empty() {
        return Ok(Vec::new());
    }
    esc_attr(ctx, &wprs_php::tags::strip_tags(&title))
}

/// blocks.php::has_block($block_name, $content) for a content string.
pub fn has_block(block_name: &[u8], content: &[u8]) -> bool {
    if !content.windows(8).any(|w| w == b"<!-- wp:") {
        return false;
    }
    let name = if block_name.contains(&b'/') {
        block_name.to_vec()
    } else {
        [b"core/".as_slice(), block_name].concat()
    };
    let contains = |name: &[u8]| {
        let needle = [b"<!-- wp:".as_slice(), name, b" "].concat();
        content
            .windows(needle.len())
            .any(|w| w == needle.as_slice())
    };
    if contains(&name) {
        return true;
    }
    // strip_core_block_namespace.
    match name.strip_prefix(b"core/") {
        Some(short) => contains(short),
        None => false,
    }
}

fn array_string(args: &PhpArray, name: &str) -> Result<Vec<u8>, FeedError> {
    match args.get(&Key::String(name.as_bytes().to_vec())) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(s)) => Ok(s.clone()),
        Some(Value::Int(n)) => Ok(n.to_string().into_bytes()),
        Some(_) => unsupported("non-string wp_link_pages arguments"),
    }
}

/// post-template.php::wp_link_pages(array('echo' => 0)) for the global
/// `$post` (`post`).
pub fn wp_link_pages<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    wp_link_pages_with(ctx, post, &[])
}

/// wp_link_pages( $args ) with `echo` off; `overrides` are the caller's
/// arguments, merged over the defaults by wp_parse_args().
pub fn wp_link_pages_with<C: FeedContext>(
    ctx: &mut C,
    post: &Row,
    overrides: &[(&str, Value)],
) -> Result<Vec<u8>, FeedError> {
    let mut args = PhpArray::new();
    args.insert(Key::String(b"echo".to_vec()), Value::Int(0));
    // wp_parse_args($args, $defaults): array_merge keeps the defaults' order.
    let mut parsed = PhpArray::new();
    for (name, value) in [
        ("before", text(b"<p class=\"post-nav-links\">Pages:")),
        ("after", text(b"</p>")),
        ("link_before", text(b"")),
        ("link_after", text(b"")),
        ("aria_current", text(b"page")),
        ("next_or_number", text(b"number")),
        ("separator", text(b" ")),
        ("nextpagelink", text(b"Next page")),
        ("previouspagelink", text(b"Previous page")),
        ("pagelink", text(b"%")),
        ("echo", Value::Int(0)),
    ] {
        parsed.insert(Key::String(name.as_bytes().to_vec()), value);
    }
    for (name, value) in overrides {
        parsed.insert(Key::String(name.as_bytes().to_vec()), value.clone());
    }
    let parsed = apply_filters(ctx, "wp_link_pages_args", Value::Array(parsed), &[]);
    take_error(ctx)?;
    let Value::Array(parsed) = parsed else {
        return unsupported("non-array wp_link_pages_args filter result");
    };
    let mut output = Vec::new();
    if let Some(globals) = postdata_globals(ctx)?
        && globals.multipage
    {
        let page = globals.page;
        let more = globals.more;
        let link_before = array_string(&parsed, "link_before")?;
        let link_after = array_string(&parsed, "link_after")?;
        let separator = array_string(&parsed, "separator")?;
        let next_or_number = parsed.get(&Key::String(b"next_or_number".to_vec()));
        if matches!(next_or_number, Some(Value::String(s)) if s == b"number") {
            output.extend(array_string(&parsed, "before")?);
            let pagelink = array_string(&parsed, "pagelink")?;
            for i in 1..=globals.numpages {
                let mut link = [
                    link_before.as_slice(),
                    &replace(&pagelink, b"%", i.to_string().as_bytes()),
                    &link_after,
                ]
                .concat();
                if i != page || !more && page == 1 {
                    link = [wp_link_page(ctx, post, i)?, link, b"</a>".to_vec()].concat();
                } else if i == page {
                    let aria = esc_attr(ctx, &array_string(&parsed, "aria_current")?)?;
                    link = [
                        b"<span class=\"post-page-numbers current\" aria-current=\"".as_slice(),
                        &aria,
                        b"\">",
                        &link,
                        b"</span>",
                    ]
                    .concat();
                }
                let link = apply_filters(ctx, "wp_link_pages_link", text(&link), &[Value::Int(i)]);
                take_error(ctx)?;
                if i == 1 {
                    output.push(b' ');
                } else {
                    output.extend_from_slice(&separator);
                }
                output.extend(bytes(&link));
            }
            output.extend(array_string(&parsed, "after")?);
        } else if more {
            output.extend(array_string(&parsed, "before")?);
            let prev = page - 1;
            if prev > 0 {
                let link = [
                    wp_link_page(ctx, post, prev)?,
                    link_before.clone(),
                    array_string(&parsed, "previouspagelink")?,
                    link_after.clone(),
                    b"</a>".to_vec(),
                ]
                .concat();
                let link =
                    apply_filters(ctx, "wp_link_pages_link", text(&link), &[Value::Int(prev)]);
                take_error(ctx)?;
                output.extend(bytes(&link));
            }
            let next = page + 1;
            if next <= globals.numpages {
                if prev != 0 {
                    output.extend_from_slice(&separator);
                }
                let link = [
                    wp_link_page(ctx, post, next)?,
                    link_before,
                    array_string(&parsed, "nextpagelink")?,
                    link_after,
                    b"</a>".to_vec(),
                ]
                .concat();
                let link =
                    apply_filters(ctx, "wp_link_pages_link", text(&link), &[Value::Int(next)]);
                take_error(ctx)?;
                output.extend(bytes(&link));
            }
            output.extend(array_string(&parsed, "after")?);
        }
    }
    let html = apply_filters(ctx, "wp_link_pages", text(&output), &[Value::Array(args)]);
    take_error(ctx)?;
    Ok(bytes(&html))
}

/// post-template.php::_wp_link_page for the global `$post` (`post`).
fn wp_link_page<C: FeedContext>(ctx: &mut C, post: &Row, i: i64) -> Result<Vec<u8>, FeedError> {
    let url = if i == 1 {
        get_permalink(ctx, post)?
    } else {
        let status = field(post, "post_status");
        let permalink = get_permalink(ctx, post)?;
        if option_bytes(ctx, "permalink_structure")?.is_empty()
            || status == b"draft"
            || status == b"pending"
        {
            match wprs_formatting::query_arg::add_query_arg(
                ctx,
                &[(b"page".to_vec(), Value::Int(i))],
                &permalink,
            ) {
                Ok(url) => url,
                Err(e) => return unsupported(e.to_string()),
            }
        } else {
            let front = option_bytes(ctx, "show_on_front")? == b"page"
                && Value::String(option_bytes(ctx, "page_on_front")?).to_int() == post_id(post);
            let tail = if front {
                let base = crate::permalinks::rewrite(ctx)?.pagination_base;
                format!("{base}/{i}").into_bytes()
            } else {
                i.to_string().into_bytes()
            };
            let tail = crate::permalinks::user_trailingslashit(ctx, tail, "single_paged")?;
            [crate::permalinks::trailingslashit(permalink), tail].concat()
        }
    };
    if main_postdata_query(ctx).is_preview {
        return unsupported("page links on previews");
    }
    let url = esc_url(ctx, &url)?;
    Ok([
        b"<a href=\"".as_slice(),
        &url,
        b"\" class=\"post-page-numbers\">",
    ]
    .concat())
}

fn take_error<C: FeedContext>(ctx: &mut C) -> Result<(), FeedError> {
    if let Some(error) = ctx.feed_state().error.take() {
        return Err(error);
    }
    if let Some(error) = ctx.render_state().error.take() {
        return Err(error.into());
    }
    Ok(())
}

/// apply_filters('the_content', $content).
pub fn the_content<C: FeedContext>(ctx: &mut C, content: &[u8]) -> Result<Vec<u8>, FeedError> {
    let out = apply_filters(ctx, "the_content", text(content), &[]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// blocks.php::_wp_apply_block_content_filters; `context` is passed to
/// wp_filter_content_tags (e.g. `template_part_header`).
pub fn apply_block_content_filters<C: FeedContext>(
    ctx: &mut C,
    content: &[u8],
    context: &[u8],
) -> Result<Vec<u8>, FeedError> {
    let content = autop::shortcode_unautop(ctx, content)?;
    let content = bytes(&do_shortcode_cb(ctx, &[text(&content)])?);
    let (content, _) = wprs_blocks::render::do_blocks(ctx, &content)?;
    let content = texturize::wptexturize(ctx, &content)?;
    let content = smilies::convert_smilies(ctx, &content)?;
    let content = crate::media::wp_filter_content_tags(ctx, &content, Some(context))?;
    Ok(bytes(&autoembed_cb(ctx, &[text(&content)])?))
}

/// feed.php::get_the_content_feed.
pub fn get_the_content_feed<C: FeedContext>(
    ctx: &mut C,
    post: &Row,
    feed_type: &[u8],
) -> Result<Vec<u8>, FeedError> {
    let content = get_the_content(ctx, post)?;
    let content = the_content(ctx, &content)?;
    let content = replace(&content, b"]]>", b"]]&gt;");
    let out = apply_filters(ctx, "the_content_feed", text(&content), &[text(feed_type)]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// post-template.php::get_the_excerpt (with the wp_trim_excerpt default).
pub fn get_the_excerpt<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    if post_password_required(ctx, post) {
        return Ok(b"There is no excerpt because this is a protected post.".to_vec());
    }
    let out = apply_filters(
        ctx,
        "get_the_excerpt",
        text(&field(post, "post_excerpt")),
        &[post_value(post)],
    );
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// feed.php::the_excerpt_rss output.
pub fn the_excerpt_rss<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let excerpt = get_the_excerpt(ctx, post)?;
    let out = apply_filters(ctx, "the_excerpt_rss", text(&excerpt), &[]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// post-template.php::get_the_title then feed.php's the_title_rss filter.
pub fn get_the_title_rss<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let title = get_the_title(ctx, post)?;
    let out = apply_filters(ctx, "the_title_rss", text(&title), &[]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// apply_filters('comment_text', $text, $comment, array()).
pub fn comment_text<C: FeedContext>(
    ctx: &mut C,
    text_value: &[u8],
    comment: Value,
) -> Result<Vec<u8>, FeedError> {
    let out = apply_filters(
        ctx,
        "comment_text",
        text(text_value),
        &[comment, Value::Array(PhpArray::new())],
    );
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// apply_filters('the_excerpt', $excerpt) with the default-filters.php callbacks.
pub fn the_excerpt<C: FeedContext>(ctx: &mut C, excerpt: &[u8]) -> Result<Vec<u8>, FeedError> {
    let out = apply_filters(ctx, "the_excerpt", text(excerpt), &[]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// apply_filters('get_the_excerpt', $post->post_excerpt, $post) without the
/// password check that get_the_excerpt() performs (REST checks separately).
pub fn filter_raw_excerpt<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let out = apply_filters(
        ctx,
        "get_the_excerpt",
        text(&field(post, "post_excerpt")),
        &[post_value(post)],
    );
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// post-template.php::get_the_title for a post row.
pub fn get_the_title<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let mut title = field(post, "post_title");
    // The protected/private prefixes are added outside the admin only.
    if !ctx.is_admin() {
        if !field(post, "post_password").is_empty() {
            let format = bytes(&apply_filters(
                ctx,
                "protected_title_format",
                text(b"Protected: %s"),
                &[post_value(post)],
            ));
            title = sprintf_s(&format, &title)?;
        } else if field(post, "post_status") == b"private" {
            let format = bytes(&apply_filters(
                ctx,
                "private_title_format",
                text(b"Private: %s"),
                &[post_value(post)],
            ));
            title = sprintf_s(&format, &title)?;
        }
    }
    let title = apply_filters(ctx, "the_title", text(&title), &[Value::Int(post_id(post))]);
    take_error(ctx)?;
    Ok(bytes(&title))
}

/// sprintf with a single `%s` (the title formats).
fn sprintf_s(format: &[u8], value: &[u8]) -> Result<Vec<u8>, FeedError> {
    let parts: Vec<&[u8]> = format.split(|c| *c == b'%').collect();
    if format.windows(2).filter(|w| w[0] == b'%').count() != 1
        || !format.windows(2).any(|w| w == b"%s")
    {
        return unsupported("title formats other than a single %s");
    }
    let at = format.windows(2).position(|w| w == b"%s").expect("checked");
    let _ = parts;
    Ok([&format[..at], value, &format[at + 2..]].concat())
}

pub fn replace(text: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if !from.is_empty() && text[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

type Filter<C> = fn(&mut C, &[Value]) -> Result<Value, FeedError>;
fn callback<C: FeedContext + 'static>(f: Filter<C>, args: i64) -> Callback<C> {
    Callback {
        accepted_args: args,
        function: Arc::new(move |ctx: &mut C, values| match f(ctx, values) {
            Ok(value) => value,
            Err(error) => {
                ctx.feed_state().error.get_or_insert(error);
                values.first().cloned().unwrap_or(Value::Null)
            }
        }),
    }
}
fn add<C: FeedContext + 'static>(
    registry: &mut Registry<C>,
    hook: &str,
    id: &str,
    priority: i64,
    args: i64,
    f: Filter<C>,
) {
    registry.add(hook, id, priority, callback(f, args));
}
fn arg(a: &[Value]) -> Vec<u8> {
    a.first().map(bytes).unwrap_or_default()
}

fn wptexturize_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&texturize::wptexturize(ctx, &arg(a))?))
}
fn wpautop_cb<C: FeedContext>(_: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&autop::wpautop(&arg(a), true)?))
}
fn convert_chars_cb<C: FeedContext>(_: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&chars::convert_chars(&arg(a))?))
}
fn ent2ncr_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&chars::ent2ncr(ctx, &arg(a))))
}
fn capital_p_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&autop::capital_p_dangit(ctx, &arg(a))))
}
fn esc_html_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    match wprs_formatting::escaping::esc_html(ctx, &arg(a)) {
        Ok(v) => Ok(v),
        Err(e) => unsupported(e.to_string()),
    }
}
fn strip_tags_cb<C: FeedContext>(_: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&wprs_php::tags::strip_tags(&arg(a))))
}
fn trim_cb<C: FeedContext>(_: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let s = arg(a);
    let strip = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = s.iter().position(|c| !strip(c)).unwrap_or(s.len());
    let end = s.iter().rposition(|c| !strip(c)).map_or(start, |i| i + 1);
    Ok(text(&s[start..end]))
}

/// The registered shortcode names present in `content` (do_shortcode's check).
/// Whether `content` names a registered shortcode (do_shortcode's check).
pub fn has_registered_shortcodes<C: FeedContext>(
    ctx: &mut C,
    content: &[u8],
) -> Result<bool, FeedError> {
    registered_shortcodes_in(ctx, content, None)
}

fn registered_shortcodes_in<C: FeedContext>(
    ctx: &mut C,
    content: &[u8],
    only: Option<&[u8]>,
) -> Result<bool, FeedError> {
    if !content.contains(&b'[') {
        return Ok(false);
    }
    let names: Vec<Vec<u8>> = pcre::preg_match_all(b"@\\[([^<>&/\\[\\]\\x00-\\x20=]++)@", content)?
        .into_iter()
        .filter_map(|g| {
            g.get(1)
                .copied()
                .flatten()
                .map(|(s, e)| content[s..e].to_vec())
        })
        .collect();
    let tags: Vec<Vec<u8>> = match only {
        Some(tag) => vec![tag.to_vec()],
        None => wprs_formatting::texturize::TexturizeContext::shortcode_tags(ctx),
    };
    Ok(tags.iter().any(|t| names.contains(t)))
}

/// blocks.php::apply_block_hooks_to_content_from_post_object with no hooked
/// blocks: the content is wrapped, re-serialized and unwrapped.
fn block_hooks_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let content = arg(a);
    let Some(post) = current_post(ctx) else {
        return unsupported("block hooks without a post");
    };
    Ok(text(&apply_block_hooks_from_post(ctx, content, &post)?))
}

/// apply_block_hooks_to_content_from_post_object( $content, $post ) with no
/// hooked blocks.
pub fn apply_block_hooks_from_post<C: FeedContext>(
    ctx: &mut C,
    content: Vec<u8>,
    post: &Row,
) -> Result<Vec<u8>, FeedError> {
    if ctx.hooks().has("hooked_block_types", None, None).to_bool() {
        return unsupported("hooked block types");
    }
    let id = post_id(post);
    let meta = wprs_query::cache::get_meta_single(
        ctx,
        wprs_query::cache::MetaGroup::Post,
        id,
        b"_wp_ignored_hooked_blocks",
    )?;
    if meta.is_some_and(|m| !m.is_empty()) {
        return unsupported("ignored hooked blocks metadata");
    }
    let classic = !wprs_blocks::render::has_blocks(&content);
    let wrapped_classic = if classic {
        Some(
            wprs_blocks::serialize::comment_delimited(
                Some(b"core/freeform"),
                &PhpArray::new(),
                &content,
            )
            .map_err(|e| FeedError::Unsupported(e.to_string()))?,
        )
    } else {
        None
    };
    let inner = wrapped_classic.clone().unwrap_or_else(|| content.clone());
    let wrapper: &[u8] = match field(post, "post_type").as_slice() {
        b"wp_navigation" => b"core/navigation",
        b"wp_block" => b"core/block",
        _ => b"core/post-content",
    };
    let wrapped =
        wprs_blocks::serialize::comment_delimited(Some(wrapper), &PhpArray::new(), &inner)
            .map_err(|e| FeedError::Unsupported(e.to_string()))?;
    let mut blocks: Vec<Block> =
        wprs_blocks::parse_blocks(ctx, &wrapped).map_err(|e| FeedError::Unsupported(e.into()))?;
    if blocks_contain(&blocks, b"core/template-part") {
        // _inject_theme_attribute_in_template_part_block as the
        // traverse_and_serialize_blocks() before-visitor: get_stylesheet().
        let stylesheet = option_bytes(ctx, "stylesheet")?;
        let stylesheet = bytes(&apply_filters(ctx, "stylesheet", text(&stylesheet), &[]));
        take_error(ctx)?;
        inject_template_part_theme(&mut blocks, &stylesheet)?;
    }
    let serialized = wprs_blocks::serialize::blocks(&blocks)
        .map_err(|e| FeedError::Unsupported(e.to_string()))?;
    // remove_serialized_parent_block
    let start = serialized
        .windows(3)
        .position(|w| w == b"-->")
        .map_or(0, |p| p + 3);
    let end = serialized
        .windows(4)
        .rposition(|w| w == b"<!--")
        .unwrap_or(serialized.len());
    let mut out = serialized[start..end.max(start)].to_vec();
    if let Some(classic_wrapped) = wrapped_classic {
        out = replace(&out, &classic_wrapped, &content);
    }
    Ok(out)
}
fn blocks_contain(blocks: &[Block], name: &[u8]) -> bool {
    blocks
        .iter()
        .any(|b| b.name.as_deref() == Some(name) || blocks_contain(&b.inner_blocks, name))
}

/// _inject_theme_attribute_in_template_part_block over every block.
fn inject_template_part_theme(blocks: &mut [Block], stylesheet: &[u8]) -> Result<(), FeedError> {
    for block in blocks {
        if block.name.as_deref() == Some(b"core/template-part") {
            match &mut block.attrs {
                Value::Array(attrs) => {
                    let key = wprs_php::Key::from_bytes(b"theme".to_vec());
                    // isset(): a null theme counts as unset.
                    if attrs.get(&key).is_none_or(|v| matches!(v, Value::Null)) {
                        attrs.insert(key, text(stylesheet));
                    }
                }
                _ => return unsupported("template-part blocks without an attrs array"),
            }
        }
        inject_template_part_theme(&mut block.inner_blocks, stylesheet)?;
    }
    Ok(())
}

fn run_shortcode_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&run_shortcode(ctx, arg(a))?))
}
/// WP_Embed::run_shortcode: only [embed] is registered while it runs.
pub fn run_shortcode<C: FeedContext>(ctx: &mut C, content: Vec<u8>) -> Result<Vec<u8>, FeedError> {
    if !registered_shortcodes_in(ctx, &content, Some(b"embed"))? {
        return Ok(content);
    }
    // do_shortcode( $content, true ): shortcodes inside HTML tags stay.
    if pcre::preg_match(b"#<[^>]*\\[embed#i", &content)?.is_some() {
        return unsupported("[embed] inside HTML tags");
    }
    for hook in ["pre_do_shortcode_tag", "do_shortcode_tag"] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    let pattern = shortcodes::get_shortcode_regex(&[b"embed".to_vec()]);
    let mut matches: Vec<Vec<Option<Vec<u8>>>> = Vec::new();
    pcre::preg_replace_callback(&pattern, &content, None, |subject, g, _| {
        matches.push(
            (0..7)
                .map(|i| {
                    g.get(i)
                        .copied()
                        .flatten()
                        .map(|(a, b)| subject[a..b].to_vec())
                })
                .collect(),
        );
    })?;
    let mut rendered = Vec::new();
    for m in &matches {
        let part = |i: usize| m[i].clone().unwrap_or_default();
        // An escaped [[embed]] stays, without its outer brackets.
        if part(1) == b"[" && part(6) == b"]" {
            let whole = part(0);
            rendered.push(whole[1..whole.len() - 1].to_vec());
            continue;
        }
        let attr = shortcodes::shortcode_parse_atts(&part(3))?;
        let output = embed_shortcode(ctx, &attr, m[5].as_deref().unwrap_or_default())?;
        rendered.push([part(1), output, part(6)].concat());
    }
    let mut next = rendered.into_iter();
    let (content, _) = pcre::preg_replace_callback(&pattern, &content, None, |_, _, out| {
        out.extend(next.next().unwrap_or_default());
    })?;
    Ok(shortcodes::unescape_invalid_shortcodes(&content))
}

/// WP_Embed::shortcode( $attr, $url ) for [embed] (linkifunknown on).
fn embed_shortcode<C: FeedContext>(
    ctx: &mut C,
    rawattr: &PhpArray,
    url: &[u8],
) -> Result<Vec<u8>, FeedError> {
    let key = |name: &str| Key::from_bytes(name.as_bytes().to_vec());
    let mut url = url.to_vec();
    if url.is_empty()
        && let Some(src) = rawattr.get(&key("src")).filter(|v| v.to_bool())
    {
        url = bytes(src);
    }
    if url.is_empty() {
        return Ok(Vec::new());
    }
    // wp_parse_args( $attr, wp_embed_defaults( $url ) ).
    let (default_width, default_height) = embed_defaults(ctx)?;
    let mut attr = PhpArray::new();
    attr.insert(key("width"), Value::Int(default_width));
    attr.insert(key("height"), Value::Int(default_height));
    for (k, v) in rawattr.iter() {
        attr.insert(k.clone(), v.clone());
    }
    let dimension = |name: &str| {
        rawattr
            .get(&key(name))
            .filter(|v| v.to_bool())
            .map(Value::to_int)
    };
    let video_dimensions = match (dimension("width"), dimension("height")) {
        (Some(w), Some(h)) => format!("width=\"{w}\" height=\"{h}\" "),
        _ => String::new(),
    };
    let width = attr.get(&key("width")).map_or(0, Value::to_int);
    let serialized = wprs_php::storage::php_serialize(&Value::Array(attr))
        .map_err(|e| FeedError::Unsupported(e.to_string()))?;
    embed_url_with(ctx, &url, &video_dimensions, &serialized, width, true)
}
fn autoembed_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&autoembed(ctx, &arg(a))?))
}
/// WP_Embed::autoembed: URLs on their own line or in their own paragraph go
/// through WP_Embed::shortcode() (autoembed_callback, linkifunknown off).
pub fn autoembed<C: FeedContext>(ctx: &mut C, content: &[u8]) -> Result<Vec<u8>, FeedError> {
    let mut content = autop::replace_in_html_tags(content, b"\n", b"<!-- wp-line-break -->")?;
    if pcre::preg_match(b"#(^|\\s|>)https?://#i", &content)?.is_some() {
        for pattern in [
            b"|^(\\s*)(https?://[^\\s<>\"]+)(\\s*)$|im".as_slice(),
            b"|(<p(?: [^>]*)?>\\s*)(https?://[^\\s<>\"]+)(\\s*<\\/p>)|i".as_slice(),
        ] {
            let mut urls = Vec::new();
            pcre::preg_replace_callback(pattern, &content, None, |subject, g, _| {
                let part = |i: usize| {
                    g.get(i)
                        .copied()
                        .flatten()
                        .map_or(&b""[..], |(a, b)| &subject[a..b])
                };
                urls.push(part(2).to_vec());
            })?;
            let mut embedded = Vec::new();
            for url in urls {
                embedded.push(embed_url(ctx, &url)?);
            }
            let mut next = embedded.into_iter();
            content = pcre::preg_replace_callback(pattern, &content, None, |subject, g, out| {
                let part = |i: usize| {
                    g.get(i)
                        .copied()
                        .flatten()
                        .map_or(&b""[..], |(a, b)| &subject[a..b])
                };
                out.extend_from_slice(part(1));
                out.extend(next.next().unwrap_or_default());
                out.extend_from_slice(part(3));
            })?
            .0;
        }
    }
    Ok(replace(&content, b"<!-- wp-line-break -->", b"\n"))
}

/// wp_embed_defaults( $url ): `$content_width` or 500 wide, one and a half
/// times as tall up to 1000.
fn embed_defaults<C: FeedContext>(ctx: &mut C) -> Result<(i64, i64), FeedError> {
    if ctx.hooks().has("embed_defaults", None, None).to_bool() {
        return unsupported("embed_defaults filters");
    }
    let width = match ctx.feed_state().content_width {
        Some(width) if width != 0 => width,
        _ => 500,
    };
    let height = ((width as f64 * 1.5).ceil() as i64).min(1000);
    Ok((width, height))
}

/// WP_Embed::shortcode( array(), $url ) for an auto-embedded URL: the
/// internal handlers (wp_embed_handler_audio/video, which return a shortcode
/// for do_shortcode() to render); YouTube embed URLs and oEmbed providers
/// refuse.
fn embed_url<C: FeedContext>(ctx: &mut C, url: &[u8]) -> Result<Vec<u8>, FeedError> {
    let (width, height) = embed_defaults(ctx)?;
    let serialized = format!("a:2:{{s:5:\"width\";i:{width};s:6:\"height\";i:{height};}}");
    embed_url_with(ctx, url, "", serialized.as_bytes(), width, false)
}

/// WP_Embed::shortcode() from the handlers on: `video_dimensions` is the
/// wp_embed_handler_video dimensions, `serialized` the serialized $attr of
/// the cache key, `width` its width, `linkify` $this->linkifunknown.
fn embed_url_with<C: FeedContext>(
    ctx: &mut C,
    url: &[u8],
    video_dimensions: &str,
    serialized: &[u8],
    width: i64,
    linkify: bool,
) -> Result<Vec<u8>, FeedError> {
    for hook in [
        "embed_handler_html",
        "wp_embed_handler_audio",
        "wp_embed_handler_video",
        "wp_audio_embed_handler",
        "wp_video_embed_handler",
        "wp_audio_extensions",
        "wp_video_extensions",
        "embed_defaults",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    let url = replace(url, b"&amp;", b"&");
    // Handlers by priority: youtube_embed_url (10), then audio and video
    // (9999).
    if pcre::preg_match(
        b"#https?://(www\\.)?youtube\\.com/(?:v|embed)/([^/]+)#i",
        &url,
    )?
    .is_some()
    {
        return unsupported("YouTube embed URLs");
    }
    if pcre::preg_match(b"#^https?://.+?\\.(mp3|ogg|flac|m4a|wav)$#i", &url)?.is_some() {
        let src = esc_url(ctx, &url)?;
        return Ok([b"[audio src=\"".as_slice(), &src, b"\" /]"].concat());
    }
    if pcre::preg_match(b"#^https?://.+?\\.(mp4|m4v|webm|ogv|flv)$#i", &url)?.is_some() {
        let src = esc_url(ctx, &url)?;
        return Ok([
            b"[video ".as_slice(),
            video_dimensions.as_bytes(),
            b" src=\"",
            &src,
            b"\" /]",
        ]
        .concat());
    }
    oembed_offline(ctx, &url, serialized, width, linkify)
}

/// The rest of WP_Embed::shortcode() for a URL no internal handler takes,
/// with outbound HTTP blocked (WP_HTTP_BLOCK_EXTERNAL): the cache is read
/// (usecache), wp_oembed_get() fails because both the provider request and
/// discovery are blocked, `{{unknown}}` is cached for the post, and
/// maybe_make_link() returns the URL (linkifunknown is off in autoembed).
/// This site's own posts embed without HTTP through
/// wp_filter_pre_oembed_result().
fn oembed_offline<C: FeedContext>(
    ctx: &mut C,
    url: &[u8],
    serialized: &[u8],
    width: i64,
    linkify: bool,
) -> Result<Vec<u8>, FeedError> {
    if !ctx.block_external_http() {
        return unsupported(
            "oEmbed provider requests (no HTTP client; WP_HTTP_BLOCK_EXTERNAL off)",
        );
    }
    for hook in [
        "oembed_ttl",
        "embed_oembed_discover",
        "pre_oembed_result",
        "embed_oembed_html",
        "embed_maybe_make_link",
        "oembed_providers",
        "oembed_fetch_url",
        "oembed_remote_get_args",
        "oembed_result",
        "oembed_dataparse",
        "oembed_iframe_title_attribute",
        "pre_http_request",
        "http_request_host_is_external",
        "update_post_metadata",
        "added_post_meta",
        "updated_post_meta",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    // Local URLs are not blocked, and wp_filter_pre_oembed_result() embeds
    // this site's own posts.
    let host = pcre::preg_match(b"#^https?://([^/:?\\#]+)#i", url)?
        .and_then(|g| {
            g.get(1)
                .copied()
                .flatten()
                .map(|(a, b)| url[a..b].to_ascii_lowercase())
        })
        .unwrap_or_default();
    let home = option_bytes(ctx, "home")?;
    let home_host = pcre::preg_match(b"#^https?://([^/:?\\#]+)#i", &home)?
        .and_then(|g| {
            g.get(1)
                .copied()
                .flatten()
                .map(|(a, b)| home[a..b].to_ascii_lowercase())
        })
        .unwrap_or_default();
    // url_to_postid() compares hosts without a leading "www.".
    let bare = |h: &[u8]| h.strip_prefix(b"www.").unwrap_or(h).to_vec();
    let home_url = !host.is_empty() && bare(&host) == bare(&home_host);
    if !home_url && (host.is_empty() || host == b"localhost" || host == b"127.0.0.1") {
        return unsupported("oEmbed discovery of local URLs");
    }
    let post_id = ctx
        .feed_state()
        .post
        .as_ref()
        .map_or(0, |p| Value::String(field(p, "ID")).to_int());
    if post_id == 0 {
        return unsupported("oEmbed caches outside a post (oembed_cache posts)");
    }
    // md5( $url . serialize( wp_parse_args( $attr, wp_embed_defaults( $url ) ) ) ).
    let suffix = wprs_php::functions::md5_hex(&[url, serialized].concat());
    let cachekey = format!("_oembed_{suffix}");
    let cache = wprs_query::cache::get_meta_single(
        ctx,
        wprs_query::cache::MetaGroup::Post,
        post_id,
        cachekey.as_bytes(),
    )?
    .unwrap_or_default();
    // maybe_make_link(): a link for [embed], the bare URL for autoembed.
    let make_link = |ctx: &mut C| -> Result<Vec<u8>, FeedError> {
        if !linkify {
            return Ok(url.to_vec());
        }
        let href = esc_url(ctx, url)?;
        let label = match wprs_formatting::escaping::esc_html(ctx, url) {
            Ok(v) => bytes(&v),
            Err(e) => return unsupported(e.to_string()),
        };
        Ok([b"<a href=\"".as_slice(), &href, b"\">", &label, b"</a>"].concat())
    };
    if cache == b"{{unknown}}" {
        return make_link(ctx);
    }
    if !cache.is_empty() && cache != b"0" {
        // A cached embed, through embed_oembed_html.
        return maybe_enqueue_oembed_host_js(ctx, cache);
    }
    if home_url {
        // WP_oEmbed::get_html(): pre_oembed_result (wp_filter_pre_oembed_result)
        // returns this site's post embed, filtered by data2html(); a URL that
        // yields no local data goes on to discovery, a request to this site.
        let Some((title, html)) = ctx.local_oembed(url, width)? else {
            return unsupported("oEmbed discovery of local URLs");
        };
        let html = filter_oembed_iframe_title_attribute(ctx, &html, &title)?;
        let Some(html) = filter_oembed_result(ctx, &html)? else {
            return unsupported("oEmbed HTML without an iframe");
        };
        if !html.is_empty() {
            ctx.update_post_meta(post_id, &cachekey, &html)?;
            let time = ctx.query_time()?.to_string();
            ctx.update_post_meta(post_id, &format!("_oembed_time_{suffix}"), time.as_bytes())?;
            return maybe_enqueue_oembed_host_js(ctx, html);
        }
    }
    // wp_oembed_get() fails offline; nothing was cached, so cache the failure.
    if cache.is_empty() || cache == b"0" {
        ctx.update_post_meta(post_id, &cachekey, b"{{unknown}}")?;
    }
    make_link(ctx)
}

/// wp_maybe_enqueue_oembed_host_js( $html ) on embed_oembed_html.
fn maybe_enqueue_oembed_host_js<C: FeedContext>(
    ctx: &mut C,
    html: Vec<u8>,
) -> Result<Vec<u8>, FeedError> {
    // has_action( 'wp_head', 'wp_oembed_add_host_js' ): block themes build
    // the default wp_head without the registry, so an empty one has it.
    let hooked = ctx
        .hooks()
        .has("wp_head", Some("wp_oembed_add_host_js"), None)
        .to_bool()
        || !ctx.hooks().has("wp_head", None, None).to_bool();
    if hooked && pcre::preg_match(b"/<blockquote\\s[^>]*?wp-embedded-content/", &html)?.is_some() {
        ctx.enqueue_script("wp-embed")?;
    }
    Ok(html)
}

/// wp_filter_oembed_iframe_title_attribute( $result, $data, $url ) for a
/// rich response titled `title`.
fn filter_oembed_iframe_title_attribute<C: FeedContext>(
    ctx: &mut C,
    result: &[u8],
    title: &[u8],
) -> Result<Vec<u8>, FeedError> {
    let kses = |e: wprs_formatting::protocols::ProtocolError| FeedError::Unsupported(e.0.into());
    let mut title = title.to_vec();
    let mut result = result.to_vec();
    let Some(groups) = pcre::preg_match(b"`<iframe([^>]*)>`i", &result)? else {
        return finish_iframe_title(ctx, result, &title);
    };
    let span = |i: usize| groups.get(i).copied().flatten().unwrap_or((0, 0));
    let (whole_start, whole_end) = span(0);
    let (attr_start, attr_end) = span(1);
    let matched = result[whole_start..whole_end].to_vec();
    let protocols = wprs_formatting::protocols::allowed_protocols(ctx).map_err(kses)?;
    let parsed = wprs_formatting::kses::hair(ctx, &result[attr_start..attr_end], &protocols)
        .map_err(kses)?;
    let mut attrs: Vec<(Vec<u8>, PhpArray)> = parsed
        .iter()
        .filter_map(|(key, item)| match (key, item) {
            (Key::String(s), Value::Array(a)) => Some((s.clone(), a.clone())),
            (Key::Int(n), Value::Array(a)) => Some((n.to_string().into_bytes(), a.clone())),
            _ => None,
        })
        .collect();
    // A mixed-case name moves to the end under its lower-case name unless
    // that name is already set.
    for name in attrs.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>() {
        let lower = name.to_ascii_lowercase();
        if lower != name
            && !attrs.iter().any(|(n, _)| *n == lower)
            && let Some(at) = attrs.iter().position(|(n, _)| *n == name)
        {
            let (_, item) = attrs.remove(at);
            attrs.push((lower, item));
        }
    }
    let field =
        |item: &PhpArray, name: &str| match item.get(&Key::from_bytes(name.as_bytes().to_vec())) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Int(n)) => n.to_string().into_bytes(),
            _ => Vec::new(),
        };
    if let Some((_, item)) = attrs.iter().find(|(n, _)| n == b"title") {
        let value = field(item, "value");
        if Value::String(value.clone()).to_bool() {
            title = value;
        }
        attrs.retain(|(n, _)| n != b"title");
        let wholes: Vec<Vec<u8>> = attrs.iter().map(|(_, item)| field(item, "whole")).collect();
        let joined = wholes.join(&b' ');
        let trimmed = php_trim(&joined);
        let replacement = [b"<iframe ".as_slice(), trimmed, b">"].concat();
        result = replace(&result, &matched, &replacement);
    }
    finish_iframe_title(ctx, result, &title)
}

fn finish_iframe_title<C: FeedContext>(
    ctx: &mut C,
    result: Vec<u8>,
    title: &[u8],
) -> Result<Vec<u8>, FeedError> {
    if title.is_empty() {
        return Ok(result);
    }
    let attr = esc_attr(ctx, title)?;
    let with_title = [b"<iframe title=\"".as_slice(), &attr, b"\" "].concat();
    Ok(str_ireplace(&result, b"<iframe ", &with_title))
}

/// str_ireplace() for an ASCII search string.
fn str_ireplace(subject: &[u8], search: &[u8], replacement: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut at = 0;
    while at < subject.len() {
        if subject.len() - at >= search.len()
            && subject[at..at + search.len()].eq_ignore_ascii_case(search)
        {
            out.extend_from_slice(replacement);
            at += search.len();
        } else {
            out.push(subject[at]);
            at += 1;
        }
    }
    out
}

/// wp_filter_oembed_result( $result, $data, $url ) for a rich response from
/// a URL no trusted provider matches (this site): None where it returns
/// false.
fn filter_oembed_result<C: FeedContext>(
    ctx: &mut C,
    result: &[u8],
) -> Result<Option<Vec<u8>>, FeedError> {
    let tags = |secret: bool| {
        let attrs = |names: &[&str]| {
            let mut a = PhpArray::new();
            for name in names {
                a.insert(Key::from_bytes(name.as_bytes().to_vec()), Value::Bool(true));
            }
            Value::Array(a)
        };
        let mut iframe = vec![
            "src",
            "width",
            "height",
            "frameborder",
            "marginwidth",
            "marginheight",
            "scrolling",
            "title",
        ];
        let mut blockquote = Vec::new();
        if secret {
            blockquote.push("data-secret");
            iframe.push("data-secret");
        }
        let mut allowed = PhpArray::new();
        allowed.insert(Key::from_bytes(b"a".to_vec()), attrs(&["href"]));
        allowed.insert(Key::from_bytes(b"blockquote".to_vec()), attrs(&blockquote));
        allowed.insert(Key::from_bytes(b"iframe".to_vec()), attrs(&iframe));
        Value::Array(allowed)
    };
    let kses = |ctx: &mut C, html: &[u8], allowed: &Value| {
        wprs_formatting::kses::kses_context(ctx, html, allowed)
            .map_err(|e| FeedError::Unsupported(format!("oEmbed KSES: {e:?}")))
    };
    let html = kses(ctx, result, &tags(false))?;
    let Some(content) = pcre::preg_match(
        b"|(<blockquote>.*?</blockquote>)?.*(<iframe.*?></iframe>)|ms",
        &html,
    )?
    else {
        return Ok(None);
    };
    let part = |i: usize| {
        content
            .get(i)
            .copied()
            .flatten()
            .map_or(Vec::new(), |(a, b)| html[a..b].to_vec())
    };
    let (quote, iframe) = (part(1), part(2));
    if iframe.is_empty() || iframe == b"0" {
        return Ok(None);
    }
    let mut html = [quote.as_slice(), &iframe].concat();
    if let Some(src) = pcre::preg_match(b"/ src=(['\"])(.*?)\\1/", &html)? {
        let part = |i: usize| {
            src.get(i)
                .copied()
                .flatten()
                .map_or(Vec::new(), |(a, b)| html[a..b].to_vec())
        };
        let (whole, q, value) = (part(0), part(1), part(2));
        let secret = random_password(10);
        let url = esc_url(
            ctx,
            &[value.as_slice(), b"#?secret=", secret.as_bytes()].concat(),
        )?;
        let replacement = [
            b" src=".as_slice(),
            &q,
            &url,
            &q,
            b" data-secret=",
            &q,
            secret.as_bytes(),
            &q,
        ]
        .concat();
        html = replace(&html, &whole, &replacement);
        html = replace(
            &html,
            b"<blockquote",
            format!("<blockquote data-secret=\"{secret}\"").as_bytes(),
        );
    }
    let mut html = kses(ctx, &html, &tags(true))?;
    if !quote.is_empty() && quote != b"0" {
        html = replace(
            &html,
            b"<iframe",
            b"<iframe style=\"position: absolute; visibility: hidden;\"",
        );
        html = replace(
            &html,
            b"<blockquote",
            b"<blockquote class=\"wp-embedded-content\"",
        );
    }
    Ok(Some(str_ireplace(
        &html,
        b"<iframe",
        b"<iframe class=\"wp-embedded-content\" sandbox=\"allow-scripts\" security=\"restricted\"",
    )))
}

/// wp_generate_password( $length, false ): letters and digits (the secret
/// is masked in parity runs).
fn random_password(length: usize) -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let mut seed = u64::from(nanos ^ std::process::id().rotate_left(16)) | 1;
    (0..length)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            CHARS[(seed % CHARS.len() as u64) as usize] as char
        })
        .collect()
}
fn do_blocks_cb<C: FeedContext + 'static>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let content = arg(a);
    let (output, has_blocks) = wprs_blocks::render::do_blocks(ctx, &content)?;
    if let Value::Int(priority) = ctx.hooks().has("the_content", Some("wpautop"), None)
        && ctx.hooks().doing(Some("the_content"))
        && has_blocks
    {
        ctx.hooks().remove("the_content", "wpautop", priority);
        ctx.hooks().add(
            "the_content",
            "_restore_wpautop_hook",
            priority + 1,
            callback(restore_wpautop_cb::<C>, 1),
        );
    }
    Ok(text(&output))
}
/// blocks.php::_restore_wpautop_hook.
fn restore_wpautop_cb<C: FeedContext + 'static>(
    ctx: &mut C,
    a: &[Value],
) -> Result<Value, FeedError> {
    if let Value::Int(priority) =
        ctx.hooks()
            .has("the_content", Some("_restore_wpautop_hook"), None)
    {
        ctx.hooks().add(
            "the_content",
            "wpautop",
            priority - 1,
            callback(wpautop_cb::<C>, 1),
        );
        ctx.hooks()
            .remove("the_content", "_restore_wpautop_hook", priority);
    }
    Ok(a.first().cloned().unwrap_or(Value::Null))
}
fn shortcode_unautop_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&autop::shortcode_unautop(ctx, &arg(a))?))
}
fn prepend_attachment_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    if current_post(ctx).is_some_and(|p| field(&p, "post_type") == b"attachment") {
        return unsupported("attachment content");
    }
    Ok(text(&arg(a)))
}
fn insecure_home_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    // wp_is_using_https() needs https home and site URLs.
    let https = option_bytes(ctx, "home")?.starts_with(b"https://")
        && option_bytes(ctx, "siteurl")?.starts_with(b"https://");
    let required = wprs_options::get(ctx, "https_migration_required", None)?.to_bool();
    let should = apply_filters(
        ctx,
        "wp_should_replace_insecure_home_url",
        Value::Bool(https && required),
        &[],
    );
    if should.to_bool() {
        return unsupported("insecure home URL replacement");
    }
    Ok(text(&arg(a)))
}
#[path = "shortcodes.rs"]
pub mod shortcodes;

fn do_shortcode_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let mut state = std::mem::take(&mut ctx.feed_state().shortcodes);
    let result = shortcodes::do_shortcode_with_state(ctx, &arg(a), false, &mut state);
    ctx.feed_state().shortcodes = state;
    result.map(|output| text(&output))
}
fn content_tags_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&crate::media::wp_filter_content_tags(
        ctx,
        &arg(a),
        None,
    )?))
}
fn clickable_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&crate::clickable::make_clickable(ctx, &arg(a))?))
}
fn balance_cb<C: FeedContext>(_: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&wprs_formatting::balance::force_balance_tags(&arg(
        a,
    ))?))
}
/// balanceTags( $text ): force_balance_tags() only when the use_balanceTags
/// option is 1.
fn balance_tags_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    if wprs_options::get(ctx, "use_balanceTags", None)?.to_int() == 1 {
        return balance_cb(ctx, a);
    }
    Ok(text(&arg(a)))
}
fn smilies_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    Ok(text(&smilies::convert_smilies(ctx, &arg(a))?))
}
fn staticize_emoji_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    use wprs_formatting::emoji::{EmojiError, wp_staticize_emoji};
    match wp_staticize_emoji(ctx, &arg(a)) {
        Ok(out) => Ok(text(&out)),
        Err(EmojiError::Pcre(e)) => Err(e.into()),
        Err(EmojiError::Unsupported(part)) => unsupported(part),
    }
}
fn oembed_feed_cb<C: FeedContext>(_: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let mut p = wprs_html::tag_processor::TagProcessor::new(arg(a));
    let query = wprs_html::tag_processor::Query {
        tag_name: Some(b"iframe".to_vec()),
        ..Default::default()
    };
    while p.next_tag(Some(&query)) {
        if p.has_class(b"wp-embedded-content") == Some(true) {
            p.remove_attribute(b"style");
        }
    }
    Ok(text(&p.get_updated_html()))
}

/// formatting.php::wp_trim_excerpt for an empty raw excerpt.
fn trim_excerpt_cb<C: FeedContext + 'static>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let raw = arg(a);
    let mut out = raw.clone();
    if raw
        .iter()
        .all(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b))
    {
        // get_post( $post ): the WP_Post passed to get_the_excerpt, else
        // the global post.
        let passed = match a.get(1) {
            Some(Value::Object { class, properties }) if class == "WP_Post" => {
                let mut row: Row = Vec::new();
                for (k, v) in properties.iter() {
                    let name = match k {
                        Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                        Key::Int(n) => n.to_string(),
                    };
                    let value = match v {
                        Value::Null => None,
                        Value::String(s) => Some(s.clone()),
                        _ => return unsupported("WP_Post objects with non-string fields"),
                    };
                    row.push((name, value));
                }
                Some(row)
            }
            None | Some(Value::Null) => None,
            Some(_) => return unsupported("excerpts of posts passed by ID"),
        };
        let Some(post) = passed.or_else(|| current_post(ctx)) else {
            return unsupported("excerpts outside the loop");
        };
        let mut content = get_the_content_with(ctx, Some(b""), false, &post, true)?;
        content = shortcodes::strip_shortcodes(ctx, &content)?;
        content = excerpt_remove_blocks(ctx, &content)?;
        if content.windows(8).any(|w| w == b"data-fn=") {
            content = pcre::preg_replace(b"_<sup data-fn=\"[^\"]+\" class=\"[^\"]+\">\\s*<a href=\"[^\"]+\" id=\"[^\"]+\">\\d+</a>\\s*</sup>_", b"", &content, None)?.0;
        }
        let image_removed = ctx
            .hooks()
            .remove("the_content", "wp_filter_content_tags", 12);
        let block_removed = ctx.hooks().remove("the_content", "do_blocks", 9);
        let filtered = apply_filters(ctx, "the_content", text(&content), &[]);
        if block_removed {
            ctx.hooks().add(
                "the_content",
                "do_blocks",
                9,
                callback(do_blocks_cb::<C>, 1),
            );
        }
        if image_removed {
            ctx.hooks().add(
                "the_content",
                "wp_filter_content_tags",
                12,
                callback(content_tags_cb::<C>, 1),
            );
        }
        take_error(ctx)?;
        let text_value = replace(&bytes(&filtered), b"]]>", b"]]&gt;");
        let length = apply_filters(ctx, "excerpt_length", Value::Int(55), &[]).to_int();
        let more = bytes(&apply_filters(
            ctx,
            "excerpt_more",
            text(b" [&hellip;]"),
            &[],
        ));
        out = chars::wp_trim_words(ctx, &text_value, length, Some(&more))?;
    }
    Ok(apply_filters(
        ctx,
        "wp_trim_excerpt",
        text(&out),
        &[text(&raw)],
    ))
}

/// blocks.php::excerpt_remove_blocks.
fn excerpt_remove_blocks<C: FeedContext>(
    ctx: &mut C,
    content: &[u8],
) -> Result<Vec<u8>, FeedError> {
    if !wprs_blocks::render::has_blocks(content) {
        return Ok(content.to_vec());
    }
    if ctx
        .hooks()
        .has("excerpt_allowed_wrapper_blocks", None, None)
        .to_bool()
        || ctx
            .hooks()
            .has("excerpt_allowed_blocks", None, None)
            .to_bool()
    {
        return unsupported("excerpt block allow-list filters");
    }
    const INNER: &[&str] = &[
        "core/freeform",
        "core/heading",
        "core/html",
        "core/list",
        "core/media-text",
        "core/paragraph",
        "core/preformatted",
        "core/pullquote",
        "core/quote",
        "core/table",
        "core/verse",
    ];
    const WRAPPERS: &[&str] = &["core/columns", "core/column", "core/group"];
    let allowed = |name: &Option<Vec<u8>>| match name {
        None => true,
        Some(n) => INNER
            .iter()
            .chain(WRAPPERS)
            .any(|a| a.as_bytes() == n.as_slice()),
    };
    let blocks =
        wprs_blocks::parse_blocks(ctx, content).map_err(|e| FeedError::Unsupported(e.into()))?;
    let mut output = Vec::new();
    'blocks: for block in &blocks {
        if let Value::Array(attrs) = &block.attrs
            && matches!(
                wprs_blocks::registry::array_get(attrs, &["metadata", "blockVisibility"]),
                Some(Value::Bool(false))
            )
        {
            continue;
        }
        if !allowed(&block.name) {
            continue;
        }
        if !block.inner_blocks.is_empty() {
            if block
                .name
                .as_ref()
                .is_some_and(|n| WRAPPERS.iter().any(|w| w.as_bytes() == n.as_slice()))
            {
                output.extend(excerpt_render_inner_blocks(ctx, block, &allowed)?);
                continue;
            }
            for inner in &block.inner_blocks {
                let inner_ok = match &inner.name {
                    None => true,
                    Some(n) => INNER.iter().any(|a| a.as_bytes() == n.as_slice()),
                };
                if !inner_ok || !inner.inner_blocks.is_empty() {
                    continue 'blocks;
                }
            }
        }
        output.extend(wprs_blocks::render::render_block(ctx, block)?);
    }
    Ok(output)
}

/// _excerpt_render_inner_blocks( $parsed_block, $allowed_blocks ).
fn excerpt_render_inner_blocks<C: FeedContext>(
    ctx: &mut C,
    parsed: &Block,
    allowed: &dyn Fn(&Option<Vec<u8>>) -> bool,
) -> Result<Vec<u8>, FeedError> {
    let mut output = Vec::new();
    for inner in &parsed.inner_blocks {
        if let Value::Array(attrs) = &inner.attrs
            && matches!(
                wprs_blocks::registry::array_get(attrs, &["metadata", "blockVisibility"]),
                Some(Value::Bool(false))
            )
        {
            continue;
        }
        if !allowed(&inner.name) {
            continue;
        }
        if inner.inner_blocks.is_empty() {
            output.extend(wprs_blocks::render::render_block(ctx, inner)?);
        } else {
            output.extend(excerpt_render_inner_blocks(ctx, inner, allowed)?);
        }
    }
    Ok(output)
}

fn close_comments_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let open = a.first().cloned().unwrap_or(Value::Bool(false));
    if !open.to_bool() || !wprs_options::get(ctx, "close_comments_for_old_posts", None)?.to_bool() {
        return Ok(open);
    }
    unsupported("closing comments on old posts")
}

/// default-filters.php registrations used by the feed, in pinned order.
pub fn register_defaults<C: FeedContext + 'static>(registry: &mut Registry<C>) {
    add(
        registry,
        "the_content",
        "apply_block_hooks_to_content_from_post_object",
        8,
        1,
        block_hooks_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "WP_Embed::run_shortcode",
        8,
        1,
        run_shortcode_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "WP_Embed::autoembed",
        8,
        1,
        autoembed_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "do_blocks",
        9,
        1,
        do_blocks_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "wptexturize",
        10,
        1,
        wptexturize_cb::<C>,
    );
    add(registry, "the_content", "wpautop", 10, 1, wpautop_cb::<C>);
    add(
        registry,
        "the_content",
        "shortcode_unautop",
        10,
        1,
        shortcode_unautop_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "prepend_attachment",
        10,
        1,
        prepend_attachment_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "wp_replace_insecure_home_url",
        10,
        1,
        insecure_home_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "capital_P_dangit",
        11,
        1,
        capital_p_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "do_shortcode",
        11,
        1,
        do_shortcode_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "wp_filter_content_tags",
        12,
        1,
        content_tags_cb::<C>,
    );
    add(
        registry,
        "the_content",
        "convert_smilies",
        20,
        1,
        smilies_cb::<C>,
    );
    // default-filters.php: block widget content.
    add(
        registry,
        "widget_block_content",
        "do_blocks",
        9,
        1,
        do_blocks_cb::<C>,
    );
    add(
        registry,
        "widget_block_content",
        "do_shortcode",
        11,
        1,
        do_shortcode_cb::<C>,
    );
    add(
        registry,
        "widget_block_content",
        "wp_filter_content_tags",
        12,
        1,
        content_tags_cb::<C>,
    );
    add(
        registry,
        "the_content_feed",
        "wp_staticize_emoji",
        10,
        1,
        staticize_emoji_cb::<C>,
    );
    add(
        registry,
        "the_content_feed",
        "_oembed_filter_feed_content",
        10,
        1,
        oembed_feed_cb::<C>,
    );
    add(
        registry,
        "the_excerpt_rss",
        "ent2ncr",
        8,
        1,
        ent2ncr_cb::<C>,
    );
    add(
        registry,
        "the_excerpt_rss",
        "convert_chars",
        10,
        1,
        convert_chars_cb::<C>,
    );
    add(
        registry,
        "get_the_excerpt",
        "wp_trim_excerpt",
        10,
        2,
        trim_excerpt_cb::<C>,
    );
    add(
        registry,
        "the_title",
        "wptexturize",
        10,
        1,
        wptexturize_cb::<C>,
    );
    add(
        registry,
        "the_title",
        "convert_chars",
        10,
        1,
        convert_chars_cb::<C>,
    );
    add(registry, "the_title", "trim", 10, 1, trim_cb::<C>);
    // default-filters.php: single titles and menu item attr_title and
    // description are texturized, then tag-stripped.
    for hook in [
        "single_post_title",
        "single_cat_title",
        "single_tag_title",
        "single_month_title",
        "nav_menu_attr_title",
        "nav_menu_description",
    ] {
        add(registry, hook, "wptexturize", 10, 1, wptexturize_cb::<C>);
        add(registry, hook, "strip_tags", 10, 1, strip_tags_cb::<C>);
    }
    add(
        registry,
        "the_title",
        "capital_P_dangit",
        11,
        1,
        capital_p_cb::<C>,
    );
    add(
        registry,
        "comment_text",
        "capital_P_dangit",
        31,
        1,
        capital_p_cb::<C>,
    );
    add(
        registry,
        "comment_text",
        "wptexturize",
        10,
        1,
        wptexturize_cb::<C>,
    );
    add(
        registry,
        "comment_text",
        "convert_chars",
        10,
        1,
        convert_chars_cb::<C>,
    );
    add(
        registry,
        "comment_text",
        "make_clickable",
        9,
        1,
        clickable_cb::<C>,
    );
    add(
        registry,
        "comment_text",
        "force_balance_tags",
        25,
        1,
        balance_cb::<C>,
    );
    add(
        registry,
        "comment_text",
        "convert_smilies",
        20,
        1,
        smilies_cb::<C>,
    );
    add(registry, "comment_text", "wpautop", 30, 1, wpautop_cb::<C>);
    add(
        registry,
        "the_excerpt",
        "wptexturize",
        10,
        1,
        wptexturize_cb::<C>,
    );
    add(
        registry,
        "the_excerpt",
        "convert_smilies",
        10,
        1,
        smilies_cb::<C>,
    );
    add(
        registry,
        "the_excerpt",
        "convert_chars",
        10,
        1,
        convert_chars_cb::<C>,
    );
    add(registry, "the_excerpt", "wpautop", 10, 1, wpautop_cb::<C>);
    add(
        registry,
        "the_excerpt",
        "shortcode_unautop",
        10,
        1,
        shortcode_unautop_cb::<C>,
    );
    add(
        registry,
        "the_excerpt",
        "wp_replace_insecure_home_url",
        10,
        1,
        insecure_home_cb::<C>,
    );
    add(
        registry,
        "the_excerpt",
        "wp_filter_content_tags",
        12,
        1,
        content_tags_cb::<C>,
    );
    add(registry, "the_title_rss", "ent2ncr", 8, 1, ent2ncr_cb::<C>);
    add(
        registry,
        "the_title_rss",
        "strip_tags",
        10,
        1,
        strip_tags_cb::<C>,
    );
    add(
        registry,
        "the_title_rss",
        "esc_html",
        10,
        1,
        esc_html_cb::<C>,
    );
    add(registry, "the_author", "ent2ncr", 8, 1, ent2ncr_cb::<C>);
    add(
        registry,
        "comment_author_rss",
        "ent2ncr",
        8,
        1,
        ent2ncr_cb::<C>,
    );
    add(
        registry,
        "comment_text_rss",
        "ent2ncr",
        8,
        1,
        ent2ncr_cb::<C>,
    );
    add(
        registry,
        "comment_text_rss",
        "esc_html",
        10,
        1,
        esc_html_cb::<C>,
    );
    add(
        registry,
        "comment_text_rss",
        "wp_staticize_emoji",
        10,
        1,
        staticize_emoji_cb::<C>,
    );
    add(
        registry,
        "term_name_rss",
        "convert_chars",
        10,
        1,
        convert_chars_cb::<C>,
    );
    add(
        registry,
        "bloginfo",
        "wptexturize",
        10,
        1,
        wptexturize_cb::<C>,
    );
    add(
        registry,
        "bloginfo",
        "convert_chars",
        10,
        1,
        convert_chars_cb::<C>,
    );
    add(registry, "bloginfo", "esc_html", 10, 1, esc_html_cb::<C>);
    add(
        registry,
        "widget_title",
        "wptexturize",
        10,
        1,
        wptexturize_cb::<C>,
    );
    add(
        registry,
        "widget_title",
        "convert_chars",
        10,
        1,
        convert_chars_cb::<C>,
    );
    add(
        registry,
        "widget_title",
        "esc_html",
        10,
        1,
        esc_html_cb::<C>,
    );
    add(
        registry,
        "list_cats",
        "wptexturize",
        10,
        1,
        wptexturize_cb::<C>,
    );
    add(
        registry,
        "widget_text",
        "balanceTags",
        10,
        1,
        balance_tags_cb::<C>,
    );
    add(
        registry,
        "widget_text_content",
        "capital_P_dangit",
        11,
        1,
        capital_p_cb::<C>,
    );
    add(
        registry,
        "widget_text_content",
        "wptexturize",
        10,
        1,
        wptexturize_cb::<C>,
    );
    add(
        registry,
        "widget_text_content",
        "convert_smilies",
        20,
        1,
        smilies_cb::<C>,
    );
    add(
        registry,
        "widget_text_content",
        "wpautop",
        10,
        1,
        wpautop_cb::<C>,
    );
    add(
        registry,
        "widget_text_content",
        "shortcode_unautop",
        10,
        1,
        shortcode_unautop_cb::<C>,
    );
    add(
        registry,
        "widget_text_content",
        "wp_replace_insecure_home_url",
        10,
        1,
        insecure_home_cb::<C>,
    );
    add(
        registry,
        "widget_text_content",
        "do_shortcode",
        11,
        1,
        do_shortcode_cb::<C>,
    );
    add(
        registry,
        "widget_text_content",
        "wp_filter_content_tags",
        12,
        1,
        content_tags_cb::<C>,
    );
    add(registry, "bloginfo_rss", "ent2ncr", 8, 1, ent2ncr_cb::<C>);
    add(
        registry,
        "document_title",
        "wptexturize",
        10,
        1,
        wptexturize_cb::<C>,
    );
    add(
        registry,
        "document_title",
        "convert_chars",
        10,
        1,
        convert_chars_cb::<C>,
    );
    add(
        registry,
        "document_title",
        "esc_html",
        10,
        1,
        esc_html_cb::<C>,
    );
    add(
        registry,
        "document_title",
        "capital_P_dangit",
        11,
        1,
        capital_p_cb::<C>,
    );
    add(
        registry,
        "comments_open",
        "_close_comments_for_old_post",
        10,
        2,
        close_comments_cb::<C>,
    );
}
