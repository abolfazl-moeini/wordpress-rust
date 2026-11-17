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
    if ctx.hooks().has("hooked_block_types", None, None).to_bool() {
        return unsupported("hooked block types");
    }
    let id = post_id(&post);
    let prefix = ctx.table_prefix();
    let meta = ctx.query_column(&format!(
        "SELECT meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = '_wp_ignored_hooked_blocks' LIMIT 1"
    ))?;
    if meta.first().is_some_and(|m| !m.is_empty()) {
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
    let wrapper: &[u8] = match field(&post, "post_type").as_slice() {
        b"wp_navigation" => b"core/navigation",
        b"wp_block" => b"core/block",
        _ => b"core/post-content",
    };
    let wrapped =
        wprs_blocks::serialize::comment_delimited(Some(wrapper), &PhpArray::new(), &inner)
            .map_err(|e| FeedError::Unsupported(e.to_string()))?;
    let blocks: Vec<Block> =
        wprs_blocks::parse_blocks(ctx, &wrapped).map_err(|e| FeedError::Unsupported(e.into()))?;
    if blocks_contain(&blocks, b"core/template-part") {
        return unsupported("template-part theme attribute injection");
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
    Ok(text(&out))
}
fn blocks_contain(blocks: &[Block], name: &[u8]) -> bool {
    blocks
        .iter()
        .any(|b| b.name.as_deref() == Some(name) || blocks_contain(&b.inner_blocks, name))
}

fn run_shortcode_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let content = arg(a);
    if registered_shortcodes_in(ctx, &content, Some(b"embed"))? {
        return unsupported("[embed] shortcode");
    }
    Ok(text(&content))
}
fn autoembed_cb<C: FeedContext>(_: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let content = autop::replace_in_html_tags(&arg(a), b"\n", b"<!-- wp-line-break -->")?;
    if pcre::preg_match(b"#(^|\\s|>)https?://#i", &content)?.is_some() {
        return unsupported("oEmbed auto-embeds");
    }
    Ok(text(&replace(&content, b"<!-- wp-line-break -->", b"\n")))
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
/// get_post_meta( $id, '_wp_attached_file', true ).
fn attached_file_meta<C: FeedContext>(ctx: &mut C, id: i64) -> Result<Vec<u8>, FeedError> {
    let p = ctx.table_prefix();
    Ok(ctx
        .query_column(&format!(
            "SELECT meta_value FROM {p}postmeta WHERE post_id = {id} AND meta_key = '_wp_attached_file' ORDER BY meta_id ASC LIMIT 1"
        ))?
        .into_iter()
        .next()
        .unwrap_or_default())
}

/// PHP truthiness of a string.
fn truthy_bytes(value: &[u8]) -> bool {
    !value.is_empty() && value != b"0"
}

/// post.php::wp_get_attachment_url( $post->ID ) for the default upload
/// directory on a plain-http front-end request (is_ssl() is false). An empty
/// result stands for the source's `false`.
pub fn attachment_url<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    if field(post, "post_type") != b"attachment" {
        return Ok(Vec::new());
    }
    let id = post_id(post);
    let file = attached_file_meta(ctx, id)?;
    let mut url = Vec::new();
    if truthy_bytes(&file) {
        // wp_get_upload_dir() with the default upload_path settings.
        if ctx.hooks().has("upload_dir", None, None).to_bool()
            || wprs_options::get(ctx, "upload_path", None)?.to_bool()
            || wprs_options::get(ctx, "upload_url_path", None)?.to_bool()
        {
            return unsupported("custom attachment upload directories");
        }
        // str_starts_with( $file, $uploads['basedir'] ) needs an absolute
        // path; str_contains( $file, 'wp-content/uploads' ) is the pre-2.7
        // layout.
        if file.starts_with(b"/")
            || file.get(1) == Some(&b':')
            || file.windows(18).any(|w| w == b"wp-content/uploads")
        {
            return unsupported("absolute or legacy attachment file paths");
        }
        // $uploads['baseurl'] is WP_CONTENT_URL . '/uploads', and
        // WP_CONTENT_URL is get_option( 'siteurl' ) . '/wp-content'.
        url = option_bytes(ctx, "siteurl")?;
        url.extend(b"/wp-content/uploads/");
        url.extend(&file);
    }
    if url.is_empty() {
        // get_the_guid( $post->ID ).
        url = bytes(&apply_filters(
            ctx,
            "get_the_guid",
            text(&field(post, "guid")),
            &[Value::Int(id)],
        ));
    }
    let url = apply_filters(ctx, "wp_get_attachment_url", text(&url), &[Value::Int(id)]);
    if !url.to_bool() {
        return Ok(Vec::new());
    }
    Ok(bytes(&url))
}

/// post.php::wp_attachment_is( $type, $post ) for 'video' and 'audio'.
fn attachment_is<C: FeedContext>(
    _ctx: &mut C,
    kind: &[u8],
    post: &Row,
    file: &[u8],
) -> Result<bool, FeedError> {
    // get_attached_file() is falsy exactly when the stored meta is.
    if !truthy_bytes(file) {
        return Ok(false);
    }
    let mime = field(post, "post_mime_type");
    if mime.starts_with(&[kind, b"/"].concat()) {
        return Ok(true);
    }
    if mime == b"import" {
        return unsupported("wp_attachment_is for imported attachments");
    }
    // `$type === $ext`: no file extension is spelled 'video' or 'audio'.
    Ok(false)
}

/// post-template.php::wp_get_attachment_link( 0, 'medium', false ) for the
/// global post.
fn attachment_link<C: FeedContext>(
    ctx: &mut C,
    post: &Row,
    file: &[u8],
) -> Result<Vec<u8>, FeedError> {
    for hook in [
        "wp_get_attachment_link_attributes",
        "wp_get_attachment_link",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    let url = attachment_url(ctx, post)?;
    if url.is_empty() {
        return translated(ctx, b"Missing Attachment");
    }
    let id = post_id(post);
    // wp_get_attachment_image( $id, 'medium', false, '' ) lives in the theme
    // layer and reaches this crate through FeedContext::attachment_image.
    let Some(mut link_text) = ctx.attachment_image(id, b"medium")? else {
        return unsupported("wp_get_attachment_image outside the theme layer");
    };
    if wprs_formatting::protocols::trim(&link_text).is_empty() {
        link_text = field(post, "post_title");
    }
    if wprs_formatting::protocols::trim(&link_text).is_empty() {
        // esc_html( pathinfo( get_attached_file( $id ), PATHINFO_FILENAME ) ).
        let path = file.strip_suffix(b"/").unwrap_or(file);
        let name = path.rsplit(|c| *c == b'/').next().unwrap_or_default();
        let stem = name
            .iter()
            .rposition(|c| *c == b'.')
            .map_or(name, |at| &name[..at]);
        link_text = bytes(&esc_html_cb(ctx, &[text(stem)])?);
    }
    // apply_filters( 'wp_get_attachment_link_attributes', array( 'href' => $url ) ).
    Ok([
        b"<a href='".as_slice(),
        &esc_url(ctx, &url)?,
        b"'>",
        &link_text,
        b"</a>",
    ]
    .concat())
}

/// __( $text ) for the untranslated en_US locale.
fn translated<C: FeedContext>(ctx: &mut C, value: &[u8]) -> Result<Vec<u8>, FeedError> {
    match wprs_options::get(ctx, "WPLANG", None)? {
        Value::Bool(false) => {}
        Value::String(locale) if locale.is_empty() || locale == b"en_US" => {}
        _ => return unsupported("translated attachment strings"),
    }
    if ctx.hooks().has("gettext", None, None).to_bool() {
        return unsupported("gettext callbacks");
    }
    Ok(value.to_vec())
}

/// post-template.php::prepend_attachment.
fn prepend_attachment_cb<C: FeedContext>(ctx: &mut C, a: &[Value]) -> Result<Value, FeedError> {
    let content = arg(a);
    let Some(post) = current_post(ctx).filter(|p| field(p, "post_type") == b"attachment") else {
        return Ok(text(&content));
    };
    if ctx.hooks().has("get_attached_file", None, None).to_bool() {
        return unsupported("get_attached_file callbacks");
    }
    let file = attached_file_meta(ctx, post_id(&post))?;
    if attachment_is(ctx, b"video", &post, &file)? {
        return unsupported("wp_video_shortcode attachment content");
    }
    if attachment_is(ctx, b"audio", &post, &file)? {
        return unsupported("wp_audio_shortcode attachment content");
    }
    let p = [
        b"<p class=\"attachment\">".as_slice(),
        &attachment_link(ctx, &post, &file)?,
        b"</p>",
    ]
    .concat();
    let p = bytes(&apply_filters(ctx, "prepend_attachment", text(&p), &[]));
    Ok(text(&[p.as_slice(), b"\n", &content].concat()))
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
        let Some(post) = current_post(ctx) else {
            return unsupported("excerpts outside the loop");
        };
        let mut content = get_the_content_with(ctx, Some(b""), false, &post, true)?;
        if registered_shortcodes_in(ctx, &content, None)? {
            return unsupported("strip_shortcodes");
        }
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

/// blocks.php::excerpt_remove_blocks without wrapper inner-block rendering.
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
                return unsupported("excerpt wrapper block rendering");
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
    // default-filters.php: single titles are texturized, then tag-stripped.
    for hook in [
        "single_post_title",
        "single_cat_title",
        "single_tag_title",
        "single_month_title",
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
