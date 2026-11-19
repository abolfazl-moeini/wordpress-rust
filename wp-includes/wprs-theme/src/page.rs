//! wp-includes/template-canvas.php: the full block-theme document around
//! get_the_block_template_html, with the wp_head and wp_footer output the
//! bundled theme produces (styles queue, feeds, REST discovery, script
//! modules, fonts and the emoji loader).
use crate::{ThemeContext, ThemeError};
use serde_json::Value as Json;
use wprs_feeds::content;
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::wp_query::{QueriedObject, WpQuery, get_queried_object, post_id};

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn require_unhooked<C: ThemeContext>(ctx: &mut C, hook: &str) -> Result<(), ThemeError> {
    if ctx.hooks().has(hook, None, None).to_bool() {
        return unsupported(&format!("{hook} callbacks"));
    }
    Ok(())
}

fn option<C: ThemeContext>(ctx: &mut C, name: &str) -> Result<Vec<u8>, ThemeError> {
    Ok(match wprs_options::get(ctx, name, None)? {
        Value::String(s) => s,
        Value::Int(i) => i.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        _ => Vec::new(),
    })
}

fn string(value: Value) -> Result<Vec<u8>, ThemeError> {
    match value {
        Value::String(s) => Ok(s),
        Value::Null | Value::Bool(false) => Ok(Vec::new()),
        _ => unsupported("non-string filter results in the page head"),
    }
}

fn esc_attr<C: ThemeContext>(ctx: &mut C, value: &[u8]) -> Result<Vec<u8>, ThemeError> {
    Ok(content::esc_attr(ctx, value)?)
}

fn esc_url<C: ThemeContext>(ctx: &mut C, value: &[u8]) -> Result<Vec<u8>, ThemeError> {
    Ok(content::esc_url(ctx, value)?)
}

/// get_bloginfo( $show, 'display' ).
pub(crate) fn bloginfo_display<C: ThemeContext>(
    ctx: &mut C,
    show: &str,
    option_name: &str,
) -> Result<Vec<u8>, ThemeError> {
    let raw = option(ctx, option_name)?;
    string(apply_filters(
        ctx,
        "bloginfo",
        Value::String(raw),
        &[Value::String(show.as_bytes().to_vec())],
    ))
}

fn home<C: ThemeContext>(ctx: &mut C, path: &str) -> Result<Vec<u8>, ThemeError> {
    Ok(content::home_url(ctx, path.as_bytes())?)
}

fn site_url<C: ThemeContext>(ctx: &mut C, path: &str) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(ctx, "site_url")?;
    let mut url = option(ctx, "siteurl")?;
    if !url.starts_with(b"http://") {
        return unsupported("non-HTTP siteurl in the page head");
    }
    if !path.is_empty() {
        url.push(b'/');
        url.extend(path.trim_start_matches('/').as_bytes());
    }
    Ok(url)
}

/// get_rest_url() on plain permalinks.
fn rest_url<C: ThemeContext>(ctx: &mut C, route: &str) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(ctx, "rest_url")?;
    if !option(ctx, "permalink_structure")?.is_empty() {
        return Ok(wprs_feeds::permalinks::rest_url(ctx, route)?);
    }
    let route = if route.is_empty() { "/" } else { route };
    let route = format!("/{}", route.trim_start_matches('/'));
    home(ctx, &format!("index.php?rest_route={route}"))
}

fn paged(main: &WpQuery, name: &str) -> i64 {
    main.vars
        .get(&Key::from_bytes(name.as_bytes().to_vec()))
        .map_or(0, Value::to_int)
}

pub(crate) fn search_query<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    escape: bool,
) -> Result<Vec<u8>, ThemeError> {
    let s = match main.vars.get(&Key::from_bytes(b"s".to_vec())) {
        Some(Value::String(s)) => s.clone(),
        _ => Vec::new(),
    };
    let s = string(apply_filters(
        ctx,
        "get_search_query",
        Value::String(s),
        &[],
    ))?;
    if escape { esc_attr(ctx, &s) } else { Ok(s) }
}

/// get_the_date( $format ) of the global post.
fn the_date<C: ThemeContext>(ctx: &mut C, pattern: Option<&str>) -> Result<Vec<u8>, ThemeError> {
    let Some(post) = ctx.feed_state().post.clone() else {
        return Ok(Vec::new());
    };
    let format = match pattern {
        Some(p) => p.to_owned(),
        None => crate::date::date_format(ctx)?,
    };
    let date = crate::date::post_datetime(ctx, &content::field(&post, "post_date"))?;
    let formatted = crate::date::format(ctx, &date, &format)?;
    string(apply_filters(
        ctx,
        "get_the_date",
        Value::String(formatted.into_bytes()),
        &[
            Value::String(pattern.unwrap_or("").as_bytes().to_vec()),
            content::post_value(&post),
        ],
    ))
}

fn term_field(row: &wprs_query::Row, name: &str) -> Vec<u8> {
    content::field(row, name)
}

fn user_display_name<C: ThemeContext>(ctx: &mut C, id: i64) -> Result<Vec<u8>, ThemeError> {
    let p = ctx.table_prefix();
    Ok(ctx
        .query_column(&format!(
            "SELECT display_name FROM {p}users WHERE ID = {id} LIMIT 1"
        ))?
        .into_iter()
        .next()
        .unwrap_or_default())
}

fn user_nicename<C: ThemeContext>(ctx: &mut C, id: i64) -> Result<Option<Vec<u8>>, ThemeError> {
    let p = ctx.table_prefix();
    Ok(ctx
        .query_column(&format!(
            "SELECT user_nicename FROM {p}users WHERE ID = {id} LIMIT 1"
        ))?
        .into_iter()
        .next())
}

/// wp_get_document_title for a posts feed (get_wp_title_rss), computed by
/// the theme because the feed crate has no queried-object title helpers.
/// The global post is the query's first post, as WP::register_globals sets.
pub fn feed_document_title<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
) -> Result<Vec<u8>, ThemeError> {
    let saved = ctx.feed_state().post.clone();
    ctx.feed_state().post = main.posts.first().cloned();
    let result = (|| {
        let (queried, _) = get_queried_object(ctx, main)?;
        document_title(ctx, main, &queried)
    })();
    ctx.feed_state().post = saved;
    result
}

/// wp_get_shortlink( 0, 'query' ) for the queried post: home_url( '/' ) for
/// the static front page, else `?p=ID` for public post types.
fn shortlink<C: ThemeContext>(ctx: &mut C, post: &wprs_query::Row) -> Result<Vec<u8>, ThemeError> {
    let id = post_id(post);
    let post_type = content::field(post, "post_type");
    if post_type == b"page"
        && option(ctx, "show_on_front")? == b"page"
        && Value::String(option(ctx, "page_on_front")?).to_int() == id
    {
        return home(ctx, "/");
    }
    if !wprs_model::registry::post_type(&post_type).is_some_and(|t| t.public) {
        return unsupported("shortlinks of non-public post types");
    }
    home(ctx, &format!("?p={id}"))
}

/// get_taxonomy( $taxonomy )->labels->singular_name for public taxonomies.
pub(crate) fn taxonomy_singular_name(taxonomy: &[u8]) -> Result<&'static [u8], ThemeError> {
    match taxonomy {
        b"category" => Ok(b"Category"),
        b"post_tag" => Ok(b"Tag"),
        b"post_format" => Ok(b"Format"),
        _ => unsupported("labels of other taxonomies"),
    }
}

/// WP_Query::is_front_page() for the main query and its queried object.
pub(crate) fn is_front_page<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    queried: &Option<QueriedObject>,
) -> Result<bool, ThemeError> {
    let show = option(ctx, "show_on_front")?;
    if show == b"posts" && main.flags.is_home {
        return Ok(true);
    }
    let front = option(ctx, "page_on_front")?;
    if show != b"page" || !Value::String(front.clone()).to_bool() {
        return Ok(false);
    }
    // is_page( get_option( 'page_on_front' ) ).
    if !main.flags.is_page {
        return Ok(false);
    }
    let Some(QueriedObject::Post(post)) = queried else {
        return Ok(false);
    };
    Ok(content::field(post, "ID") == front
        || content::field(post, "post_title") == front
        || content::field(post, "post_name") == front)
}

/// wp_get_document_title.
fn document_title<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    queried: &Option<QueriedObject>,
) -> Result<Vec<u8>, ThemeError> {
    let pre = string(apply_filters(
        ctx,
        "pre_get_document_title",
        Value::String(Vec::new()),
        &[],
    ))?;
    if !pre.is_empty() && pre != b"0" {
        return Ok(pre);
    }
    let f = main.flags;
    let front = is_front_page(ctx, main, queried)?;
    let title: Vec<u8> = if f.is_404 {
        b"Page not found".to_vec()
    } else if f.is_search {
        let s = search_query(ctx, main, true)?;
        [b"Search Results for &#8220;".as_slice(), &s, b"&#8221;"].concat()
    } else if front {
        bloginfo_display(ctx, "name", "blogname")?
    } else if f.is_post_type_archive {
        return unsupported("document titles for post type archives");
    } else if f.is_tax {
        // single_term_title( '', false ).
        match queried {
            Some(QueriedObject::Term(term)) => string(apply_filters(
                ctx,
                "single_term_title",
                Value::String(term_field(term, "name")),
                &[],
            ))?,
            _ => Vec::new(),
        }
    } else if f.is_home || f.is_singular {
        // single_post_title: the queried object's title, if it has one.
        match queried {
            Some(QueriedObject::Post(post)) => string(apply_filters(
                ctx,
                "single_post_title",
                Value::String(content::field(post, "post_title")),
                &[content::post_value(post)],
            ))?,
            _ => Vec::new(),
        }
    } else if f.is_category || f.is_tag {
        match queried {
            Some(QueriedObject::Term(term)) => {
                let hook = if f.is_category {
                    "single_cat_title"
                } else {
                    "single_tag_title"
                };
                string(apply_filters(
                    ctx,
                    hook,
                    Value::String(term_field(term, "name")),
                    &[],
                ))?
            }
            _ => Vec::new(),
        }
    } else if f.is_author {
        match queried {
            Some(QueriedObject::User(id)) => user_display_name(ctx, *id)?,
            _ => Vec::new(),
        }
    } else if f.is_year {
        the_date(ctx, Some("Y"))?
    } else if f.is_month {
        the_date(ctx, Some("F Y"))?
    } else if f.is_day {
        the_date(ctx, None)?
    } else {
        Vec::new()
    };
    let mut parts: Vec<Vec<u8>> = vec![title];
    let page = paged(main, "paged").max(paged(main, "page"));
    if page >= 2 && !f.is_404 {
        parts.push(format!("Page {page}").into_bytes());
    }
    if front {
        parts.push(bloginfo_display(ctx, "description", "blogdescription")?);
    } else {
        parts.push(bloginfo_display(ctx, "name", "blogname")?);
    }
    let sep = string(apply_filters(
        ctx,
        "document_title_separator",
        Value::String(b"-".to_vec()),
        &[],
    ))?;
    require_unhooked(ctx, "document_title_parts")?;
    let joined = parts
        .into_iter()
        .filter(|p| !p.is_empty() && p != b"0")
        .collect::<Vec<_>>()
        .join([b" ".as_slice(), &sep, b" "].concat().as_slice());
    string(apply_filters(
        ctx,
        "document_title",
        Value::String(joined),
        &[],
    ))
}

/// wp_robots with the default core filters.
fn robots<C: ThemeContext>(ctx: &mut C, main: &WpQuery) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(ctx, "wp_robots")?;
    let public = wprs_options::get(ctx, "blog_public", None)?.to_bool();
    let mut directives: Vec<String> = Vec::new();
    // wp_robots_noindex, wp_robots_noindex_embeds, wp_robots_noindex_search
    // (wp_robots_no_robots), then wp_robots_max_image_preview_large.
    if !public || main.flags.is_embed || main.flags.is_search {
        directives.push("noindex".into());
        directives.push(if public { "follow" } else { "nofollow" }.into());
    }
    if public {
        directives.push("max-image-preview:large".into());
    }
    // default-filters.php adds wp_robots_no_robots for comment reply links
    // and unapproved comment previews (isset on both query arguments).
    let get = crate::comments::get_params(ctx)?;
    let isset = |name: &str| {
        get.get(&Key::from_bytes(name.as_bytes().to_vec()))
            .is_some()
    };
    if (isset("replytocom") || (isset("unapproved") && isset("moderation-hash")))
        && !directives.iter().any(|d| d == "noindex")
    {
        directives.push("noindex".into());
        directives.push(if public { "follow" } else { "nofollow" }.into());
    }
    if directives.is_empty() {
        return Ok(Vec::new());
    }
    let content = esc_attr(ctx, directives.join(", ").as_bytes())?;
    Ok([
        b"<meta name='robots' content='".as_slice(),
        &content,
        b"' />\n",
    ]
    .concat())
}

fn feed_link_tag<C: ThemeContext>(
    ctx: &mut C,
    title: &[u8],
    href: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    let title = esc_attr(ctx, title)?;
    let href = esc_url(ctx, href)?;
    Ok([
        b"<link rel=\"alternate\" type=\"application/rss+xml\" title=\"".as_slice(),
        &title,
        b"\" href=\"",
        &href,
        b"\" />\n",
    ]
    .concat())
}

/// feed_links and feed_links_extra on plain permalinks.
fn feeds<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    queried: &Option<QueriedObject>,
) -> Result<Vec<u8>, ThemeError> {
    for hook in [
        "feed_links_args",
        "feed_links_show_posts_feed",
        "feed_links_show_comments_feed",
        "feed_links_extra_args",
        "default_feed",
        "feed_content_type",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let name = option(ctx, "blogname")?;
    let mut out = Vec::new();
    let posts = wprs_feeds::permalinks::get_feed_link(ctx, "")?;
    out.extend(feed_link_tag(
        ctx,
        &[name.as_slice(), b" &raquo; Feed"].concat(),
        &posts,
    )?);
    let comments = wprs_feeds::permalinks::get_feed_link(ctx, "comments_rss2")?;
    out.extend(feed_link_tag(
        ctx,
        &[name.as_slice(), b" &raquo; Comments Feed"].concat(),
        &comments,
    )?);
    let f = main.flags;
    let extra: Option<(Vec<u8>, Vec<u8>)> = if f.is_singular {
        let Some(QueriedObject::Post(post)) = queried else {
            return Ok(out);
        };
        require_unhooked(ctx, "feed_links_extra_show_post_comments_feed")?;
        let id = post_id(post);
        let comments = content::field(post, "comment_status") == b"open";
        let comments = apply_filters(
            ctx,
            "comments_open",
            Value::Bool(comments),
            &[Value::Int(id)],
        )
        .to_bool();
        let pings = content::field(post, "ping_status") == b"open";
        let pings =
            apply_filters(ctx, "pings_open", Value::Bool(pings), &[Value::Int(id)]).to_bool();
        let open = comments || pings;
        let count = Value::String(content::field(post, "comment_count")).to_int();
        if open || count > 0 {
            // feed_links_extra: the_title_attribute( array( 'echo' => false ) ).
            let title = content::the_title_attribute(ctx, post)?;
            let link = wprs_feeds::permalinks::get_post_comments_feed_link(ctx, post)?;
            Some((
                [name.as_slice(), b" &raquo; ", &title, b" Comments Feed"].concat(),
                link,
            ))
        } else {
            None
        }
    } else if f.is_post_type_archive {
        return unsupported("feed links for post type archives");
    } else if f.is_category || f.is_tag {
        match queried {
            Some(QueriedObject::Term(term)) => {
                let link = wprs_feeds::permalinks::get_term_feed_link(ctx, term)?;
                let kind: &[u8] = if f.is_category {
                    b" Category Feed"
                } else {
                    b" Tag Feed"
                };
                Some((
                    [
                        name.as_slice(),
                        b" &raquo; ",
                        &term_field(term, "name"),
                        kind,
                    ]
                    .concat(),
                    link,
                ))
            }
            _ => None,
        }
    } else if f.is_tax {
        require_unhooked(ctx, "feed_links_extra_show_tax_feed")?;
        match queried {
            Some(QueriedObject::Term(term)) => {
                let singular = taxonomy_singular_name(&term_field(term, "taxonomy"))?;
                let link = wprs_feeds::permalinks::get_term_feed_link(ctx, term)?;
                Some((
                    [
                        name.as_slice(),
                        b" &raquo; ",
                        &term_field(term, "name"),
                        b" ",
                        singular,
                        b" Feed",
                    ]
                    .concat(),
                    link,
                ))
            }
            _ => None,
        }
    } else if f.is_author {
        let id = paged(main, "author");
        let display = user_display_name(ctx, id)?;
        let link = wprs_feeds::permalinks::get_author_feed_link(ctx, id)?;
        Some((
            [name.as_slice(), b" &raquo; Posts by ", &display, b" Feed"].concat(),
            link,
        ))
    } else if f.is_search {
        let raw = search_query(ctx, main, false)?;
        let link = wprs_feeds::permalinks::get_search_feed_link(ctx, &raw)?;
        Some((
            [
                name.as_slice(),
                b" &raquo; Search Results for &#8220;",
                &raw,
                b"&#8221; Feed",
            ]
            .concat(),
            link,
        ))
    } else {
        None
    };
    if let Some((title, href)) = extra {
        out.extend(feed_link_tag(ctx, &title, &href)?);
    }
    Ok(out)
}

/// One registered stylesheet in the WP_Styles queue.
struct Style {
    handle: String,
    /// The registered src (false/empty for inline-only handles).
    src: Option<Vec<u8>>,
    /// The embedded file wp_maybe_inline_styles may inline (the `path` data).
    file: Option<&'static str>,
    ver: String,
    deps: Vec<String>,
    after: Vec<String>,
    inlined_src: Option<Vec<u8>>,
}

#[derive(Default)]
struct Styles {
    registered: Vec<Style>,
    queue: Vec<String>,
    done: Vec<String>,
}

impl Styles {
    fn get(&mut self, handle: &str) -> Option<&mut Style> {
        self.registered.iter_mut().find(|s| s.handle == handle)
    }
    fn register(&mut self, style: Style) {
        if self.registered.iter().all(|s| s.handle != style.handle) {
            self.registered.push(style);
        }
    }
    fn enqueue(&mut self, handle: &str) {
        if !self.queue.iter().any(|h| h == handle) {
            self.queue.push(handle.to_owned());
        }
    }
    fn inline_only(handle: &str) -> Style {
        Style {
            handle: handle.into(),
            src: None,
            file: None,
            ver: String::new(),
            deps: Vec::new(),
            after: Vec::new(),
            inlined_src: None,
        }
    }
    /// wp_maybe_inline_styles.
    fn maybe_inline(&mut self, limit: usize) {
        let mut candidates: Vec<(usize, String)> = self
            .queue
            .iter()
            .filter_map(|handle| {
                let style = self.registered.iter().find(|s| &s.handle == handle)?;
                match (&style.src, style.file) {
                    (Some(src), Some(file)) if !src.is_empty() => {
                        Some((file.len(), handle.clone()))
                    }
                    _ => None,
                }
            })
            .collect();
        candidates.sort_by_key(|(size, _)| *size);
        let mut total = 0;
        for (size, handle) in candidates {
            if total + size > limit {
                break;
            }
            let style = self.get(&handle).unwrap();
            let css = style.file.unwrap().to_owned();
            style.inlined_src = style.src.take();
            style.after.insert(0, css);
            total += size;
        }
    }
}

fn block_style(handle: &str, site: &[u8]) -> Option<Style> {
    let name = handle.strip_prefix("wp-block-")?;
    let Some((_, css)) = crate::assets::BLOCK_STYLES.iter().find(|(n, _)| *n == name) else {
        // register_block_style_handle registers a core block without a
        // style file with src false: enqueued, but it prints nothing.
        wprs_blocks::registry::get_registered(format!("core/{name}").as_bytes())?;
        return Some(Styles::inline_only(handle));
    };
    Some(Style {
        handle: handle.into(),
        src: Some(
            [
                site,
                format!("/wp-includes/blocks/{name}/style.min.css").as_bytes(),
            ]
            .concat(),
        ),
        file: Some(css),
        ver: "7.1.4".into(),
        deps: Vec::new(),
        after: Vec::new(),
        inlined_src: None,
    })
}

/// WP_Styles::do_item output for one handle (no concatenation).
fn style_tag<C: ThemeContext>(ctx: &mut C, style: &Style) -> Result<Vec<u8>, ThemeError> {
    let mut out = Vec::new();
    if let Some(src) = &style.src {
        require_unhooked(ctx, "style_loader_src")?;
        require_unhooked(ctx, "style_loader_tag")?;
        let href = [src.as_slice(), b"?ver=", style.ver.as_bytes()].concat();
        let href = esc_url(ctx, &href)?;
        let id = esc_attr(ctx, style.handle.as_bytes())?;
        out.extend(
            [
                b"<link rel='stylesheet' id='".as_slice(),
                &id,
                b"-css' href='",
                &href,
                b"' media='all' />\n",
            ]
            .concat(),
        );
    }
    if !style.after.is_empty() {
        let source = match &style.inlined_src {
            Some(src) if style.after.len() == 1 && !src.is_empty() => src.clone(),
            _ => format!("{}-inline-css", style.handle).into_bytes(),
        };
        let body = [
            style.after.join("\n").as_bytes(),
            b"\n/*# sourceURL=",
            &source,
            b" */",
        ]
        .concat();
        let mut processor =
            wprs_html::tag_processor::TagProcessor::new(b"<style></style>".to_vec());
        processor.next_tag(None);
        processor.set_attribute(
            b"id",
            wprs_html::tag_processor::AttributeValue::Text(
                format!("{}-inline-css", style.handle).into_bytes(),
            ),
        );
        let tag = [
            b"<style id=\"".as_slice(),
            &esc_attr(ctx, format!("{}-inline-css", style.handle).as_bytes())?,
            b"\">\n",
            &body,
            b"\n</style>\n",
        ]
        .concat();
        if body.windows(8).any(|w| w.eq_ignore_ascii_case(b"</style>")) {
            return unsupported("inline styles containing a style end tag");
        }
        let _ = processor;
        out.extend(tag);
    }
    Ok(out)
}

/// WP_Dependencies::do_items for the queue (dependencies first, once each).
fn print_styles<C: ThemeContext>(
    ctx: &mut C,
    styles: &mut Styles,
    handles: &[String],
) -> Result<Vec<u8>, ThemeError> {
    fn visit(styles: &Styles, handle: &str, order: &mut Vec<String>) -> Result<(), ThemeError> {
        if order.iter().any(|h| h == handle) || styles.done.iter().any(|h| h == handle) {
            return Ok(());
        }
        let Some(style) = styles.registered.iter().find(|s| s.handle == handle) else {
            return unsupported(&format!("unregistered style handle {handle}"));
        };
        for dep in &style.deps {
            visit(styles, dep, order)?;
        }
        order.push(handle.to_owned());
        Ok(())
    }
    let mut order = Vec::new();
    for handle in handles {
        visit(styles, handle, &mut order)?;
    }
    let mut out = Vec::new();
    for handle in order {
        let style = styles
            .registered
            .iter()
            .find(|s| s.handle == handle)
            .unwrap();
        out.extend(style_tag(ctx, style)?);
        styles.done.push(handle);
    }
    Ok(out)
}

/// The script modules the rendered blocks enqueued: the wp_head import map
/// and preloads, and the wp_footer module tags and script module data.
fn modules<C: ThemeContext>(ctx: &mut C) -> Result<(Vec<u8>, Vec<u8>), ThemeError> {
    if ctx.theme_state().navigation_module {
        crate::script_modules::enqueue(ctx, "@wordpress/block-library/navigation/view");
    }
    if ctx.theme_state().script_modules.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let head = crate::script_modules::head(ctx)?;
    let mut foot = crate::script_modules::footer(ctx)?;
    // print_script_module_data: script_module_data_{$id} for every queued
    // or imported module; only the interactivity data is ported.
    let queue = ctx.theme_state().script_modules.clone();
    let mut ids = queue.clone();
    for id in crate::script_modules::import_ids(&queue) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    for id in &ids {
        if id != "@wordpress/interactivity" {
            require_unhooked(ctx, &format!("script_module_data_{id}"))?;
        }
    }
    if ids.iter().any(|id| id == "@wordpress/interactivity") {
        foot.extend(interactivity_data(ctx)?);
    }
    Ok((head, foot))
}

/// site_url() for the script module sources.
pub(crate) fn site_url_pub<C: ThemeContext>(
    ctx: &mut C,
    path: &str,
) -> Result<Vec<u8>, ThemeError> {
    site_url(ctx, path)
}

/// WP_Script_Modules::print_script_module_data for @wordpress/interactivity
/// (in the import map as the navigation view's dependency), with
/// WP_Interactivity_API::filter_script_module_interactivity_data. Only state
/// is ported; config_data stays empty.
fn interactivity_data<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    let mut state = wprs_php::PhpArray::new();
    for (namespace, value) in ctx.theme_state().interactivity_state.iter() {
        if value.to_bool() {
            state.insert(namespace.clone(), value.clone());
        }
    }
    let derived = ctx.theme_state().interactivity_derived.clone();
    if state.is_empty() && derived.is_empty() {
        return Ok(Vec::new());
    }
    require_unhooked(ctx, "script_module_data_@wordpress/interactivity")?;
    require_unhooked(ctx, "wp_inline_script_attributes")?;
    let charset = option(ctx, "blog_charset")?;
    if !matches!(charset.to_ascii_lowercase().as_slice(), b"utf-8" | b"utf8") {
        return unsupported("script module data for non-UTF-8 charsets");
    }
    let mut data = wprs_php::PhpArray::new();
    if !state.is_empty() {
        data.insert(
            wprs_php::Key::from_bytes(b"state".to_vec()),
            Value::Array(state),
        );
    }
    if !derived.is_empty() {
        let mut closures = wprs_php::PhpArray::new();
        for (namespace, path) in derived {
            let key = wprs_php::Key::from_bytes(namespace.into_bytes());
            let mut list = match closures.get(&key) {
                Some(Value::Array(list)) => list.clone(),
                _ => wprs_php::PhpArray::new(),
            };
            list.insert(
                wprs_php::Key::Int(list.iter().count() as i64),
                Value::String(path.into_bytes()),
            );
            closures.insert(key, Value::Array(list));
        }
        data.insert(
            wprs_php::Key::from_bytes(b"derivedStateClosures".to_vec()),
            Value::Array(closures),
        );
    }
    let mut json = Vec::new();
    module_data_json(&Value::Array(data), &mut json)?;
    Ok([
        b"<script id=\"wp-script-module-data-@wordpress/interactivity\" type=\"application/json\">\n".as_slice(),
        &json,
        b"\n</script>\n",
    ]
    .concat())
}

/// wp_json_encode with JSON_HEX_TAG | JSON_UNESCAPED_SLASHES |
/// JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS, for strings,
/// integers and arrays.
fn module_data_json(value: &Value, out: &mut Vec<u8>) -> Result<(), ThemeError> {
    fn string(s: &[u8], out: &mut Vec<u8>) -> Result<(), ThemeError> {
        if std::str::from_utf8(s).is_err() {
            return unsupported("invalid UTF-8 in script module data");
        }
        out.push(b'"');
        for &c in s {
            match c {
                b'"' => out.extend(b"\\\""),
                b'\\' => out.extend(b"\\\\"),
                b'\n' => out.extend(b"\\n"),
                b'\r' => out.extend(b"\\r"),
                b'\t' => out.extend(b"\\t"),
                0x08 => out.extend(b"\\b"),
                0x0c => out.extend(b"\\f"),
                b'<' => out.extend(b"\\u003C"),
                b'>' => out.extend(b"\\u003E"),
                c if c < 0x20 => out.extend(format!("\\u{c:04x}").as_bytes()),
                c => out.push(c),
            }
        }
        out.push(b'"');
        Ok(())
    }
    match value {
        // A Closure object JSON-encodes as an empty object.
        Value::String(s) if s.as_slice() == crate::accordion::IS_OPEN_CLOSURE => {
            out.extend(b"{}");
            Ok(())
        }
        Value::String(s) => string(s, out),
        Value::Int(n) => {
            out.extend(n.to_string().as_bytes());
            Ok(())
        }
        Value::Bool(b) => {
            out.extend(if *b { b"true".as_slice() } else { b"false" });
            Ok(())
        }
        Value::Null => {
            out.extend(b"null");
            Ok(())
        }
        Value::Array(array) => {
            let list = array
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, wprs_php::Key::Int(n) if *n == i as i64));
            out.push(if list { b'[' } else { b'{' });
            for (i, (key, item)) in array.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                if !list {
                    match key {
                        wprs_php::Key::String(k) => string(k, out)?,
                        wprs_php::Key::Int(n) => string(n.to_string().as_bytes(), out)?,
                    }
                    out.push(b':');
                }
                module_data_json(item, out)?;
            }
            out.push(if list { b']' } else { b'}' });
            Ok(())
        }
        _ => unsupported("non-scalar script module data"),
    }
}

/// _print_emoji_detection_script.
pub fn emoji_detection_script<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    let mut out = Vec::new();
    for hook in [
        "emoji_url",
        "emoji_ext",
        "emoji_svg_url",
        "emoji_svg_ext",
        "script_loader_src",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let concat = site_url(ctx, "wp-includes/js/wp-emoji-release.min.js?ver=7.1.4")?;
    let settings = format!(
        "{{\"baseUrl\":\"https://s.w.org/images/core/emoji/17.0.2/72x72/\",\"ext\":\".png\",\"svgUrl\":\"https://s.w.org/images/core/emoji/17.0.2/svg/\",\"svgExt\":\".svg\",\"source\":{{\"concatemoji\":\"{}\"}}}}",
        String::from_utf8_lossy(&concat)
    );
    out.extend(
        format!(
            "<script id=\"wp-emoji-settings\" type=\"application/json\">\n{settings}\n</script>\n"
        )
        .as_bytes(),
    );
    let loader_url = site_url(ctx, "wp-includes/js/wp-emoji-loader.min.js")?;
    out.extend(
        format!(
            "<script type=\"module\">\n{}\n//# sourceURL={}\n</script>\n",
            crate::assets::EMOJI_LOADER.trim_end(),
            String::from_utf8_lossy(&loader_url)
        )
        .as_bytes(),
    );
    Ok(out)
}

/// wp_print_font_faces for the theme.json font families
/// (WP_Font_Face_Resolver::get_fonts_from_theme_json and WP_Font_Face).
fn font_faces<C: ThemeContext>(ctx: &mut C, merged: &Json) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(ctx, "wp_theme_json_get_font_families")?;
    let mut families = Vec::new();
    for origin in ["default", "theme", "custom"] {
        families.extend(
            merged["settings"]["typography"]["fontFamilies"][origin]
                .as_array()
                .into_iter()
                .flatten()
                .cloned(),
        );
    }
    print_font_faces(ctx, &families)
}

/// wp_print_font_faces for both admin_print_styles callbacks:
/// wp_print_font_faces() (the theme.json families) followed by
/// wp_print_font_faces_from_style_variations().
pub fn admin_font_faces<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    let merged = crate::global_styles::merged(ctx)?;
    let mut out = font_faces(ctx, &merged)?;
    // WP_Font_Face_Resolver::get_fonts_from_style_variations: every theme
    // style variation (no blockTypes) in ksort()ed path order contributes its
    // settings.typography.fontFamilies.theme list.
    let mut families = Vec::new();
    for (_, source) in crate::bundled::active(ctx)?.style_variations {
        let variation: Json = serde_json::from_str(source)
            .map_err(|_| ThemeError::Unsupported("invalid style variation JSON".into()))?;
        if variation.get("blockTypes").is_some() {
            continue;
        }
        // new WP_Theme_JSON( $variation ) keys the file's preset list by
        // the 'theme' origin.
        let list = &variation["settings"]["typography"]["fontFamilies"];
        if list.is_object() {
            return Err(ThemeError::Unsupported(
                "origin-keyed variation presets".into(),
            ));
        }
        families.extend(list.as_array().into_iter().flatten().cloned());
    }
    out.extend(print_font_faces(ctx, &families)?);
    Ok(out)
}

/// wp_print_font_faces( $fonts ) for theme font families.
fn print_font_faces<C: ThemeContext>(
    ctx: &mut C,
    families: &[Json],
) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(ctx, "font_face_font_display")?;
    require_unhooked(ctx, "theme_file_uri")?;
    let theme_uri = crate::patterns::template_directory_uri(ctx)?;
    let php_empty = |value: &Json| match value {
        Json::Null => true,
        Json::Bool(b) => !b,
        Json::Number(n) => n.as_f64() == Some(0.0),
        Json::String(s) => s.is_empty() || s == "0",
        Json::Array(a) => a.is_empty(),
        Json::Object(o) => o.is_empty(),
    };
    let mut rules = Vec::new();
    // WP_Font_Face_Resolver::parse_settings, per family.
    {
        for family in families {
            let Some(faces) = family["fontFace"].as_array().filter(|f| !f.is_empty()) else {
                continue;
            };
            if php_empty(&family["fontFamily"]) {
                continue;
            }
            // maybe_parse_name_from_comma_separated_list.
            let Some(definition) = family["fontFamily"].as_str() else {
                return unsupported("non-string font family definitions");
            };
            let name = definition
                .split(',')
                .next()
                .unwrap_or_default()
                .trim()
                .trim_matches(|c| c == '"' || c == '\'');
            if name.is_empty() {
                continue;
            }
            for face in faces {
                let Some(map) = face.as_object() else {
                    return unsupported("non-object font faces");
                };
                // convert_font_face_properties: font-family is appended, the
                // src placeholders resolve, then keys become kebab-case (a
                // renamed key moves to the end; an existing one keeps its slot).
                let mut props: Vec<(String, Json)> =
                    map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                match props.iter_mut().find(|(k, _)| k == "font-family") {
                    Some(entry) => entry.1 = Json::String(name.into()),
                    None => props.push(("font-family".into(), Json::String(name.into()))),
                }
                if let Some((_, src)) = props.iter_mut().find(|(k, _)| k == "src")
                    && !php_empty(src)
                {
                    let list = match src {
                        Json::String(s) => vec![Json::String(s.clone())],
                        Json::Array(a) => a.clone(),
                        _ => return unsupported("font face src values"),
                    };
                    *src = Json::Array(
                        list.into_iter()
                            .map(
                                |url| match url.as_str().and_then(|u| u.strip_prefix("file:./")) {
                                    Some(path) => Json::String(format!(
                                        "{theme_uri}/{}",
                                        path.trim_start_matches('/')
                                    )),
                                    None => url,
                                },
                            )
                            .collect(),
                    );
                }
                let keys: Vec<String> = props.iter().map(|(k, _)| k.clone()).collect();
                for key in keys {
                    if !key.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') {
                        return unsupported("font face property names");
                    }
                    let kebab: String = key
                        .chars()
                        .flat_map(|c| {
                            if c.is_ascii_uppercase() {
                                vec!['-', c.to_ascii_lowercase()]
                            } else {
                                vec![c]
                            }
                        })
                        .collect();
                    if kebab == key {
                        continue;
                    }
                    let at = props.iter().position(|(k, _)| *k == key).unwrap();
                    let (_, value) = props.remove(at);
                    match props.iter_mut().find(|(k, _)| *k == kebab) {
                        Some(entry) => entry.1 = value,
                        None => props.push((kebab, value)),
                    }
                }
                // validate_font_face_declarations: wp_parse_args over the defaults.
                let mut face: Vec<(String, Json)> = vec![
                    ("font-family".into(), Json::String(String::new())),
                    ("font-style".into(), Json::String("normal".into())),
                    ("font-weight".into(), Json::String("400".into())),
                    ("font-display".into(), Json::String("fallback".into())),
                ];
                for (key, value) in props {
                    match face.iter_mut().find(|(k, _)| *k == key) {
                        Some(entry) => entry.1 = value,
                        None => face.push((key, value)),
                    }
                }
                let get = |face: &[(String, Json)], key: &str| {
                    face.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
                };
                let family_value = get(&face, "font-family").unwrap_or(Json::Null);
                if php_empty(&family_value) || !family_value.is_string() {
                    continue;
                }
                let src = get(&face, "src").unwrap_or(Json::Null);
                let sources: Vec<String> = match &src {
                    Json::String(s) if !s.is_empty() && s != "0" => vec![s.clone()],
                    Json::Array(a) if !a.is_empty() => {
                        let mut out = Vec::new();
                        for item in a {
                            match item.as_str() {
                                Some(s) if !s.is_empty() && s != "0" => out.push(s.to_string()),
                                _ => return unsupported("invalid font face sources"),
                            }
                        }
                        out
                    }
                    _ => continue,
                };
                let weight = get(&face, "font-weight").unwrap_or(Json::Null);
                if !weight.is_string() && !weight.is_i64() {
                    continue;
                }
                let display = get(&face, "font-display").unwrap_or(Json::Null);
                if !matches!(
                    display.as_str(),
                    Some("auto" | "block" | "fallback" | "swap" | "optional")
                ) {
                    face.iter_mut()
                        .find(|(k, _)| k == "font-display")
                        .unwrap()
                        .1 = Json::String("fallback".into());
                }
                face.retain(|(k, _)| {
                    matches!(
                        k.as_str(),
                        "ascent-override"
                            | "descent-override"
                            | "font-display"
                            | "font-family"
                            | "font-stretch"
                            | "font-style"
                            | "font-weight"
                            | "font-variant"
                            | "font-feature-settings"
                            | "font-variation-settings"
                            | "line-gap-override"
                            | "size-adjust"
                            | "src"
                            | "unicode-range"
                    )
                });
                // order_src: data URIs, then woff2, woff, ttf, eot, otf
                // (one URL per extension, the last one winning).
                let mut ordered: Vec<String> = Vec::new();
                let mut by_format: Vec<(String, String)> = Vec::new();
                for url in &sources {
                    if url.trim().starts_with("data:") {
                        return unsupported("data URI font sources");
                    }
                    let file = url.rsplit('/').next().unwrap_or(url);
                    let ext = file.rsplit_once('.').map_or("", |(_, e)| e).to_string();
                    match by_format.iter_mut().find(|(e, _)| *e == ext) {
                        Some(entry) => entry.1 = url.clone(),
                        None => by_format.push((ext, url.clone())),
                    }
                }
                for (ext, format) in [
                    ("woff2", "woff2"),
                    ("woff", "woff"),
                    ("ttf", "truetype"),
                    ("eot", "embedded-opentype"),
                    ("otf", "opentype"),
                ] {
                    if let Some((_, url)) =
                        by_format.iter().find(|(e, u)| e == ext && !u.is_empty())
                    {
                        ordered.push(format!("url('{url}') format('{format}')"));
                    }
                }
                // build_font_face_css.
                let mut css = String::new();
                for (key, value) in &face {
                    let text = match key.as_str() {
                        "src" => ordered.join(", "),
                        "font-family" => {
                            let family = value.as_str().unwrap_or_default();
                            if family.contains(' ') && !family.contains(['"', '\'']) {
                                format!("\"{family}\"")
                            } else {
                                family.to_string()
                            }
                        }
                        _ => match value {
                            Json::String(s) => s.clone(),
                            Json::Number(n) => n.to_string(),
                            _ if php_empty(value) => String::new(),
                            _ => return unsupported("font face property values"),
                        },
                    };
                    if !text.is_empty() && text != "0" {
                        css.push_str(&format!("{key}:{text};"));
                    }
                }
                if css.contains(['<', '>']) {
                    return unsupported("font face CSS needing wp_strip_all_tags");
                }
                rules.push(format!("@font-face{{{css}}}"));
            }
        }
    }
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    Ok(format!(
        "<style class=\"wp-fonts-local\">\n{}\n</style>\n",
        rules.join("\n")
    )
    .into_bytes())
}

fn sanitize_class(value: &[u8]) -> Vec<u8> {
    value
        .iter()
        .copied()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        .collect()
}

/// get_body_class() for the bundled block theme.
fn body_class<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    queried: &Option<QueriedObject>,
) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(ctx, "body_class")?;
    require_unhooked(ctx, "sanitize_html_class")?;
    let f = main.flags;
    let mut classes: Vec<Vec<u8>> = Vec::new();
    if is_front_page(ctx, main, queried)? {
        classes.push(b"home".to_vec());
    }
    if f.is_home {
        classes.push(b"blog".to_vec());
    }
    if f.is_privacy_policy {
        classes.push(b"privacy-policy".to_vec());
    }
    if f.is_archive {
        classes.push(b"archive".to_vec());
    }
    if f.is_date {
        classes.push(b"date".to_vec());
    }
    if f.is_search {
        classes.push(b"search".to_vec());
        classes.push(if main.posts.is_empty() {
            b"search-no-results".to_vec()
        } else {
            b"search-results".to_vec()
        });
    }
    if f.is_paged {
        classes.push(b"paged".to_vec());
    }
    if f.is_attachment {
        return unsupported("attachment body classes");
    }
    if f.is_404 {
        classes.push(b"error404".to_vec());
    }
    if f.is_singular {
        let Some(QueriedObject::Post(post)) = queried else {
            return unsupported("singular body classes without a post");
        };
        let id = post_id(post);
        let post_type = content::field(post, "post_type");
        classes.push(b"wp-singular".to_vec());
        let p = ctx.table_prefix();
        let template = ctx
            .query_column(&format!("SELECT meta_value FROM {p}postmeta WHERE post_id = {id} AND meta_key = '_wp_page_template' LIMIT 1"))?
            .into_iter()
            .next()
            .unwrap_or_default();
        if !template.is_empty() && template != b"default" {
            // is_page_template(): the template slug's classes.
            classes.push([post_type.as_slice(), b"-template"].concat());
            for part in template.split(|c| *c == b'/') {
                // basename( $part, '.php' ).
                let base = match part.strip_suffix(b".php") {
                    Some(stem) if !stem.is_empty() => stem,
                    _ => part,
                };
                let base: Vec<u8> = base
                    .iter()
                    .map(|c| if matches!(c, b'.' | b'/') { b'-' } else { *c })
                    .collect();
                let class = crate::query_loop::sanitize_html_class(ctx, &base, b"")?;
                classes.push([post_type.as_slice(), b"-template-", &class].concat());
            }
            let slug: Vec<u8> = template
                .iter()
                .map(|c| if *c == b'.' { b'-' } else { *c })
                .collect();
            let class = crate::query_loop::sanitize_html_class(ctx, &slug, b"")?;
            classes.push([post_type.as_slice(), b"-template-", &class].concat());
        } else {
            classes.push([post_type.as_slice(), b"-template-default"].concat());
        }
        if f.is_single {
            classes.push(b"single".to_vec());
            classes.push([b"single-".as_slice(), &sanitize_class(&post_type)].concat());
            classes.push(format!("postid-{id}").into_bytes());
            if post_type == b"post" {
                // get_post_format(): the first cached post_format term.
                let format: Vec<Vec<u8>> =
                    wprs_feeds::terms::get_the_terms(ctx, id, "post_format")?
                        .iter()
                        .map(|row| content::field(row, "slug"))
                        .collect();
                match format.first() {
                    Some(slug) => {
                        let slug = content::replace(slug, b"post-format-", b"");
                        classes
                            .push([b"single-format-".as_slice(), &sanitize_class(&slug)].concat());
                    }
                    None => classes.push(b"single-format-standard".to_vec()),
                }
            }
        }
        if f.is_page {
            classes.push(b"page".to_vec());
            classes.push(format!("page-id-{id}").into_bytes());
            let children = ctx.query_column(&format!("SELECT ID FROM {p}posts WHERE post_parent = {id} AND post_type = 'page' AND post_status = 'publish' LIMIT 1"))?;
            if !children.is_empty() {
                classes.push(b"page-parent".to_vec());
            }
            let parent = Value::String(content::field(post, "post_parent")).to_int();
            if parent != 0 {
                classes.push(b"page-child".to_vec());
                classes.push(format!("parent-pageid-{parent}").into_bytes());
            }
        }
    } else if f.is_archive {
        if f.is_post_type_archive {
            return unsupported("post type archive body classes");
        } else if f.is_author {
            classes.push(b"author".to_vec());
            if let Some(QueriedObject::User(id)) = queried
                && let Some(nicename) = user_nicename(ctx, *id)?
            {
                let class = sanitize_class(&nicename);
                let class = if class.is_empty() {
                    id.to_string().into_bytes()
                } else {
                    class
                };
                classes.push([b"author-".as_slice(), &class].concat());
                classes.push(format!("author-{id}").into_bytes());
            }
        } else if f.is_category || f.is_tag {
            let prefix: &[u8] = if f.is_category { b"category" } else { b"tag" };
            classes.push(prefix.to_vec());
            if let Some(QueriedObject::Term(term)) = queried {
                let id = term_field(term, "term_id");
                let mut class = sanitize_class(&term_field(term, "slug"));
                if class.is_empty() {
                    class = id.clone();
                }
                if Value::String(class.clone()).numeric_value().is_some()
                    || class.iter().all(|c| *c == b'-')
                {
                    class = id.clone();
                }
                classes.push([prefix, b"-", &class].concat());
                classes.push([prefix, b"-", &id].concat());
            }
        } else if f.is_tax
            && let Some(QueriedObject::Term(term)) = queried
        {
            {
                let id = term_field(term, "term_id");
                let mut class = sanitize_class(&term_field(term, "slug"));
                if class.is_empty() {
                    class = id.clone();
                }
                if Value::String(class.clone()).numeric_value().is_some()
                    || class.iter().all(|c| *c == b'-')
                {
                    class = id.clone();
                }
                classes.push(
                    [
                        b"tax-".as_slice(),
                        &sanitize_class(&term_field(term, "taxonomy")),
                    ]
                    .concat(),
                );
                classes.push([b"term-".as_slice(), &class].concat());
                classes.push([b"term-".as_slice(), &id].concat());
            }
        }
    }
    if wprs_query::QueryContext::current_user_id(ctx) != 0 {
        classes.push(b"logged-in".to_vec());
        if ctx.theme_state().admin_bar {
            classes.push(b"admin-bar".to_vec());
            classes.push(b"no-customize-support".to_vec());
        }
    }
    classes.push(b"wp-embed-responsive".to_vec());
    let mut page = paged(main, "page");
    if page < 2 {
        page = paged(main, "paged");
    }
    if page > 1 && !f.is_404 {
        classes.push(format!("paged-{page}").into_bytes());
        let kind = if f.is_single {
            Some("single")
        } else if f.is_page {
            Some("page")
        } else if f.is_category {
            Some("category")
        } else if f.is_tag {
            Some("tag")
        } else if f.is_date {
            Some("date")
        } else if f.is_author {
            Some("author")
        } else if f.is_search {
            Some("search")
        } else {
            None
        };
        if let Some(kind) = kind {
            classes.push(format!("{kind}-paged-{page}").into_bytes());
        }
    }
    let template = option(ctx, "template")?;
    classes.push([b"wp-theme-".as_slice(), &sanitize_class(&template)].concat());
    let mut unique: Vec<Vec<u8>> = Vec::new();
    for class in classes {
        let class = esc_attr(ctx, &class)?;
        if !unique.contains(&class) {
            unique.push(class);
        }
    }
    Ok(unique.join(&b' '))
}

/// rest_get_queried_resource_route.
fn resource_route(main: &WpQuery, queried: &Option<QueriedObject>) -> Result<String, ThemeError> {
    let f = main.flags;
    Ok(if f.is_singular {
        match queried {
            Some(QueriedObject::Post(post)) => match content::field(post, "post_type").as_slice() {
                b"post" => format!("/wp/v2/posts/{}", post_id(post)),
                b"page" => format!("/wp/v2/pages/{}", post_id(post)),
                _ => return unsupported("REST routes for other post types"),
            },
            _ => String::new(),
        }
    } else if f.is_category || f.is_tag || f.is_tax {
        match queried {
            Some(QueriedObject::Term(term)) => match term_field(term, "taxonomy").as_slice() {
                b"category" => format!(
                    "/wp/v2/categories/{}",
                    String::from_utf8_lossy(&term_field(term, "term_id"))
                ),
                b"post_tag" => format!(
                    "/wp/v2/tags/{}",
                    String::from_utf8_lossy(&term_field(term, "term_id"))
                ),
                // rest_get_route_for_term: post_format is not shown in REST.
                b"post_format" => String::new(),
                _ => return unsupported("REST routes for other taxonomies"),
            },
            _ => String::new(),
        }
    } else if f.is_author {
        let id = match queried {
            Some(QueriedObject::User(id)) => *id,
            _ => paged(main, "author"),
        };
        format!("/wp/v2/users/{id}")
    } else {
        String::new()
    })
}

/// template-canvas.php for the resolved block template.
pub fn render<C: ThemeContext>(ctx: &mut C, main: &WpQuery) -> Result<Vec<u8>, ThemeError> {
    for hook in [
        "wp_head",
        "wp_footer",
        "wp_body_open",
        "wp_enqueue_scripts",
        "wp_print_styles",
        "wp_print_footer_scripts",
        "styles_inline_size_limit",
        "wp_img_tag_add_auto_sizes",
        "should_load_separate_core_block_assets",
        "should_load_block_assets_on_demand",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let template_html = crate::canvas::template_html(ctx, main)?;
    let (queried, _) = get_queried_object(ctx, main)?;
    let site = site_url(ctx, "")?;
    let merged = crate::global_styles::merged(ctx)?;

    // Styles enqueued while rendering the template.
    let mut styles = Styles::default();
    let theme = crate::bundled::active(ctx)?;
    for handle in ctx.render_state().enqueued_styles.clone() {
        if handle == "wp-mediaelement" {
            // wp_audio_shortcode() / wp_video_shortcode().
            for (handle, path, ver, deps) in [
                (
                    "mediaelement",
                    "mediaelementplayer-legacy.min.css",
                    "4.2.17",
                    vec![],
                ),
                (
                    "wp-mediaelement",
                    "wp-mediaelement.min.css",
                    "7.1.4",
                    vec!["mediaelement".to_string()],
                ),
            ] {
                styles.register(Style {
                    handle: handle.into(),
                    src: Some(
                        [
                            site.as_slice(),
                            b"/wp-includes/js/mediaelement/",
                            path.as_bytes(),
                        ]
                        .concat(),
                    ),
                    file: None,
                    ver: ver.into(),
                    deps,
                    after: Vec::new(),
                    inlined_src: None,
                });
            }
            styles.enqueue(&handle);
            continue;
        }
        let Some(mut style) = block_style(&handle, &site) else {
            return unsupported(&format!("style handle {handle}"));
        };
        // enqueue_block_styles_assets: register_block_style() inline CSS is
        // added to the block's own style handle.
        for (block, css) in theme.block_styles {
            if handle.strip_prefix("wp-block-") == block.strip_prefix("core/") {
                style.after.push((*css).into());
            }
        }
        styles.register(style);
        styles.enqueue(&handle);
        // wp_enqueue_block_style(): the render_block_{$block} filter
        // enqueues the theme stylesheet after the block's own handle.
        for (block, sheet) in theme.block_stylesheets {
            // Only a rendered block runs the callback; other code (the comment
            // form, password forms) may enqueue the block's handle alone.
            let rendered = ctx
                .render_state()
                .rendered_blocks
                .iter()
                .any(|name| name == block);
            if rendered && handle.strip_prefix("wp-block-") == block.strip_prefix("core/") {
                let theme_uri = crate::patterns::template_directory_uri(ctx)?;
                styles.register(Style {
                    handle: sheet.handle.into(),
                    src: Some(format!("{theme_uri}/{}", sheet.path).into_bytes()),
                    file: Some(sheet.css),
                    ver: sheet.ver.into(),
                    deps: Vec::new(),
                    after: Vec::new(),
                    inlined_src: None,
                });
                styles.enqueue(sheet.handle);
            }
        }
    }
    let block_handles: Vec<String> = styles.queue.clone();

    let mut head = Vec::new();
    if ctx.theme_state().admin_bar {
        for (handle, deps) in [
            ("dashicons", Vec::new()),
            ("admin-bar", vec!["dashicons".into()]),
        ] {
            let mut after = Vec::new();
            if handle == "admin-bar" {
                after.push("\n\t\t@media screen { html { margin-top: 32px !important; } }\n\t\t@media screen and ( max-width: 782px ) { html { margin-top: 46px !important; } }\n\t".into());
                after.push("@media print { #wpadminbar { display:none; } }".into());
            }
            styles.register(Style {
                handle: handle.into(),
                src: Some(
                    [
                        site.as_slice(),
                        format!("/wp-includes/css/{handle}.min.css").as_bytes(),
                    ]
                    .concat(),
                ),
                file: None,
                ver: "7.1.4".into(),
                deps,
                after,
                inlined_src: None,
            });
        }
        styles.queue.insert(0, "admin-bar".into());
    }
    // wp_head priority 0: viewport meta and the auto-sizes fix.
    head.extend(b"<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />\n");
    let mut auto_sizes = Styles::inline_only("wp-img-auto-sizes-contain");
    auto_sizes.after.push(
        "img:is([sizes=auto i],[sizes^=\"auto,\" i]){contain-intrinsic-size:3000px 1500px}".into(),
    );
    styles.register(auto_sizes);
    styles.queue.insert(0, "wp-img-auto-sizes-contain".into());
    // Priority 1: title, wp_enqueue_scripts, robots, wp_maybe_inline_styles.
    // wp_robots, then _block_template_render_title_tag (added after it).
    head.extend(robots(ctx, main)?);
    // wp_post_preview_js (priority 1, registered after wp_robots).
    if main.flags.is_preview
        && let Some(post) = ctx.feed_state().post.clone()
    {
        let buffer = format!(
            "\t<script>\n\t( function() {{\n\t\tvar query = document.location.search;\n\n\t\tif ( query && query.indexOf( 'preview=true' ) !== -1 ) {{\n\t\t\twindow.name = 'wp-preview-{}';\n\t\t}}\n\n\t\tif ( window.addEventListener ) {{\n\t\t\twindow.addEventListener( 'pagehide', function() {{ window.name = ''; }} );\n\t\t}}\n\t}}());\n\t//# sourceURL=wp_post_preview_js\t</script>\n\t",
            post_id(&post)
        );
        let script = wprs_scripts::wp_remove_surrounding_empty_script_tags(&buffer)
            .map_err(|e| ThemeError::Unsupported(e.to_string()))?;
        let tag = wprs_scripts::wp_get_inline_script_tag(ctx, &script, Vec::new())
            .map_err(|e| ThemeError::Unsupported(e.to_string()))?;
        head.extend(tag);
    }
    let title = document_title(ctx, main, &queried)?;
    head.extend([b"<title>".as_slice(), &title, b"</title>\n"].concat());
    // wp_enqueue_scripts.
    let variations = ctx.theme_state().variation_styles.clone();
    if !variations.is_empty() {
        let mut style = Styles::inline_only("block-style-variation-styles");
        style.deps = vec!["wp-block-library".into(), "global-styles".into()];
        style.after = variations;
        styles.register(style);
        styles.enqueue("block-style-variation-styles");
    }
    let mut emoji = Styles::inline_only("wp-emoji-styles");
    emoji.after.push("\n\timg.wp-smiley, img.emoji {\n\t\tdisplay: inline !important;\n\t\tborder: none !important;\n\t\tbox-shadow: none !important;\n\t\theight: 1em !important;\n\t\twidth: 1em !important;\n\t\tmargin: 0 0.07em !important;\n\t\tvertical-align: -0.1em !important;\n\t\tbackground: none !important;\n\t\tpadding: 0 !important;\n\t}".into());
    styles.register(emoji);
    styles.enqueue("wp-emoji-styles");
    styles.register(Style {
        handle: "wp-block-library".into(),
        src: Some(b"/wp-includes/css/dist/block-library/common.min.css".to_vec()),
        file: Some(crate::assets::BLOCK_LIBRARY_COMMON),
        ver: "7.1.4".into(),
        deps: Vec::new(),
        after: Vec::new(),
        inlined_src: None,
    });
    styles.enqueue("wp-block-library");
    // wp_enqueue_global_styles and wp_add_global_styles_for_blocks.
    require_unhooked(ctx, "wp_get_custom_css")?;
    // wp_get_custom_css_post via the custom_css_post_id theme mod.
    let theme = crate::bundled::active(ctx)?;
    let mods = wprs_options::get(ctx, &format!("theme_mods_{}", theme.stylesheet), None)?;
    let post_id_mod = match &mods {
        Value::Array(mods) => mods
            .get(&Key::from_bytes(b"custom_css_post_id".to_vec()))
            .map(Value::to_int),
        _ => None,
    };
    match post_id_mod {
        Some(-1) => {}
        Some(_) | None => {
            let p = ctx.table_prefix();
            if !ctx
                .query_column(&format!("SELECT ID FROM {p}posts WHERE post_type = 'custom_css' AND post_name = '{}' LIMIT 1", theme.stylesheet))?
                .is_empty()
                || post_id_mod.is_some_and(|id| id > 0)
            {
                return unsupported("Customizer custom CSS");
            }
        }
    }
    styles_for_blocks_cache(ctx, &merged)?;
    let mut global = Styles::inline_only("global-styles");
    let base = crate::stylesheet::global_base(&merged)?;
    if !base.is_empty() {
        global.after.push(base);
    }
    for (name, css) in crate::stylesheet::block_node_styles(&merged)? {
        let handle = format!("wp-block-{}", name.trim_start_matches("core/"));
        if name.starts_with("core/") && !block_handles.contains(&handle) {
            continue;
        }
        if !css.is_empty() {
            global.after.push(css);
        }
    }
    if !global.after.is_empty() {
        styles.register(global);
        styles.enqueue("global-styles");
    }
    // WP_Duotone::output_block_styles (priority 9), then
    // wp_enqueue_stored_styles.
    crate::duotone::output_block_styles(ctx)?;
    let supports = ctx.theme_state().layout_styles.css();
    if !supports.is_empty() {
        let mut style = Styles::inline_only("core-block-supports");
        style.after.push(supports);
        styles.register(style);
        styles.enqueue("core-block-supports");
    }
    // wp_enqueue_block_template_skip_link.
    styles.register(Style {
        handle: "wp-block-template-skip-link".into(),
        src: Some(b"/wp-includes/css/wp-block-template-skip-link.min.css".to_vec()),
        file: Some(crate::assets::SKIP_LINK),
        ver: "7.1.4".into(),
        deps: Vec::new(),
        after: Vec::new(),
        inlined_src: None,
    });
    styles.enqueue("wp-block-template-skip-link");
    // The theme's own stylesheet (twentytwentyfive_enqueue_styles).
    if let Some(style) = &theme.style {
        let theme_uri = crate::patterns::template_directory_uri(ctx)?;
        styles.register(Style {
            handle: style.handle.into(),
            src: Some(format!("{theme_uri}/{}", style.path).into_bytes()),
            file: Some(style.css),
            ver: style.ver.into(),
            deps: Vec::new(),
            after: Vec::new(),
            inlined_src: None,
        });
        styles.enqueue(style.handle);
    }
    styles.maybe_inline(40000);
    // Priority 2-3: feed links.
    head.extend(feeds(ctx, main, &queried)?);
    // Priority 4: oEmbed discovery for singular posts.
    if main.flags.is_singular
        && let Some(QueriedObject::Post(post)) = &queried
    {
        require_unhooked(ctx, "oembed_discovery_links")?;
        require_unhooked(ctx, "is_post_embeddable")?;
        let permalink = content::get_permalink(ctx, post)?;
        let encoded = wprs_formatting::query_arg::urlencode(&permalink);
        let endpoint = rest_url(ctx, "/oembed/1.0/embed")?;
        for (title, kind, format) in [
            ("oEmbed (JSON)", "application/json+oembed", ""),
            ("oEmbed (XML)", "text/xml+oembed", "&format=xml"),
        ] {
            let url = wprs_formatting::query_arg::add_query_arg(
                ctx,
                &[(b"url".to_vec(), Value::String(encoded.clone()))],
                &endpoint,
            )
            .map_err(|e| ThemeError::Unsupported(e.0.into()))?;
            let url = [url.as_slice(), format.as_bytes()].concat();
            let href = esc_url(ctx, &url)?;
            head.extend(
                [
                    format!("<link rel=\"alternate\" title=\"{title}\" type=\"{kind}\" href=\"")
                        .as_bytes(),
                    &href,
                    b"\" />\n",
                ]
                .concat(),
            );
        }
    }
    // Priority 8: wp_print_styles.
    let queue = styles.queue.clone();
    head.extend(print_styles(ctx, &mut styles, &queue)?);
    // Priority 9: wp_print_head_scripts.
    head.extend(crate::comments::head_scripts(ctx)?);
    // Priority 10.
    let api = rest_url(ctx, "/")?;
    let api = esc_url(ctx, &api)?;
    head.extend(
        [
            b"<link rel=\"https://api.w.org/\" href=\"".as_slice(),
            &api,
            b"\" />",
        ]
        .concat(),
    );
    require_unhooked(ctx, "rest_queried_resource_route")?;
    let route = resource_route(main, &queried)?;
    if !route.is_empty() {
        let href = rest_url(ctx, &route)?;
        let href = esc_url(ctx, &href)?;
        head.extend(
            [
                b"<link rel=\"alternate\" title=\"JSON\" type=\"application/json\" href=\""
                    .as_slice(),
                &href,
                b"\" />",
            ]
            .concat(),
        );
    }
    let rsd = site_url(ctx, "xmlrpc.php?rsd")?;
    let rsd = esc_url(ctx, &rsd)?;
    head.extend(
        [
            b"<link rel=\"EditURI\" type=\"application/rsd+xml\" title=\"RSD\" href=\"".as_slice(),
            &rsd,
            b"\" />\n",
        ]
        .concat(),
    );
    require_unhooked(ctx, "get_the_generator_xhtml")?;
    head.extend(b"<meta name=\"generator\" content=\"WordPress 7.1.4\" />\n");
    if main.flags.is_singular
        && let Some(QueriedObject::Post(post)) = &queried
    {
        require_unhooked(ctx, "get_canonical_url")?;
        require_unhooked(ctx, "pre_get_shortlink")?;
        require_unhooked(ctx, "get_shortlink")?;
        // rel_canonical: wp_get_canonical_url( get_queried_object_id() ).
        if content::field(post, "post_status") == b"publish" {
            let mut canonical = content::get_permalink(ctx, post)?;
            // The canonical is for the current page: add its pagination.
            let page = paged(main, "page");
            if page >= 2 {
                if option(ctx, "permalink_structure")?.is_empty() {
                    canonical = wprs_formatting::query_arg::add_query_arg(
                        ctx,
                        &[(b"page".to_vec(), Value::Int(page))],
                        &canonical,
                    )
                    .map_err(|e| ThemeError::Unsupported(e.0.into()))?;
                } else {
                    let tail = wprs_feeds::permalinks::user_trailingslashit(
                        ctx,
                        page.to_string().into_bytes(),
                        "single_paged",
                    )?;
                    canonical = wprs_feeds::permalinks::trailingslashit(canonical);
                    canonical.extend(tail);
                }
            }
            // Comment pages link to get_comments_pagenum_link.
            let cpage = main
                .vars
                .get(&Key::from_bytes(b"cpage".to_vec()))
                .cloned()
                .unwrap_or(Value::Int(0));
            if cpage.to_bool() {
                canonical =
                    crate::comments::comments_pagenum_link_for(ctx, post, cpage.to_int(), 0)?;
            }
            let canonical = esc_url(ctx, &canonical)?;
            head.extend(
                [
                    b"<link rel=\"canonical\" href=\"".as_slice(),
                    &canonical,
                    b"\" />\n",
                ]
                .concat(),
            );
        }
        let shortlink = shortlink(ctx, post)?;
        let shortlink = esc_url(ctx, &shortlink)?;
        head.extend(
            [
                b"<link rel='shortlink' href='".as_slice(),
                &shortlink,
                b"' />\n",
            ]
            .concat(),
        );
    }
    let (module_head, module_foot) = modules(ctx)?;
    head.extend(module_head);
    // Priority 50: fonts.
    head.extend(font_faces(ctx, &merged)?);
    // Priority 99: wp_site_icon.
    head.extend(site_icon_tags(ctx)?);

    // wp_footer: late styles and footer scripts.
    let mut foot = Vec::new();
    let late: Vec<String> = styles
        .queue
        .iter()
        .filter(|h| !styles.done.contains(h))
        .cloned()
        .collect();
    if !late.is_empty() {
        return unsupported("styles enqueued after wp_head");
    }
    // wp_footer priority 0: wp_underscore_playlist_templates (added by
    // wp_playlist_scripts while the content rendered).
    if ctx.theme_state().playlist_templates {
        foot.extend(crate::playlist_shortcode::TEMPLATES.as_bytes());
    }
    // wp_footer priority 10, registered before the script-module hooks.
    foot.extend(speculation_rules(ctx)?);
    foot.extend(crate::duotone::output_footer_assets(ctx)?);
    foot.extend(module_foot);
    foot.extend(crate::admin_bar::scripts(ctx)?);
    foot.extend(crate::comments::footer_scripts(ctx)?);
    foot.extend(emoji_detection_script(ctx)?);

    let toolbar = crate::admin_bar::render(ctx, main)?;
    let charset = option(ctx, "blog_charset")?;
    let lang = {
        let locale = option(ctx, "WPLANG")?;
        if !locale.is_empty() && locale != b"en_US" {
            return unsupported("localized language attributes");
        }
        b"en-US".to_vec()
    };
    require_unhooked(ctx, "language_attributes")?;
    let body_class = body_class(ctx, main, &queried)?;
    let charset = esc_attr(ctx, &charset)?;
    Ok([
        b"<!DOCTYPE html>\n<html lang=\"".as_slice(),
        &lang,
        b"\">\n<head>\n\t<meta charset=\"",
        &charset,
        b"\" />\n\t",
        &head,
        b"</head>\n\n<body class=\"",
        &body_class,
        b"\">\n\n",
        &toolbar,
        &template_html,
        b"\n",
        &foot,
        b"</body>\n</html>\n",
    ]
    .concat())
}

/// rest_output_link_header and wp_shortlink_header.
pub fn link_headers<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
) -> Result<Vec<(String, String)>, ThemeError> {
    let (queried, _) = get_queried_object(ctx, main)?;
    let mut headers = Vec::new();
    let api = rest_url(ctx, "/")?;
    let api = wprs_formatting::query_arg::replace_all(&api, b"&#038;", b"&");
    headers.push((
        "Link".to_string(),
        format!(
            "<{}>; rel=\"https://api.w.org/\"",
            String::from_utf8_lossy(&api)
        ),
    ));
    let route = resource_route(main, &queried)?;
    if !route.is_empty() {
        let href = rest_url(ctx, &route)?;
        headers.push((
            "Link".to_string(),
            format!(
                "<{}>; rel=\"alternate\"; title=\"JSON\"; type=\"application/json\"",
                String::from_utf8_lossy(&href)
            ),
        ));
    }
    if main.flags.is_singular
        && let Some(QueriedObject::Post(post)) = &queried
    {
        let shortlink = shortlink(ctx, post)?;
        headers.push((
            "Link".to_string(),
            format!("<{}>; rel=shortlink", String::from_utf8_lossy(&shortlink)),
        ));
    }
    Ok(headers)
}

/// URL path of an option URL with a trailing slash, as
/// WP_URL_Pattern_Prefixer::get_default_contexts() derives each context.
fn context_path(url: &[u8]) -> Result<Vec<u8>, ThemeError> {
    let rest = url
        .strip_prefix(b"http://")
        .or_else(|| url.strip_prefix(b"https://"))
        .ok_or_else(|| ThemeError::Unsupported("non-HTTP URL pattern context".into()))?;
    let mut path = match rest.iter().position(|b| *b == b'/') {
        Some(i) => rest[i..].to_vec(),
        None => Vec::new(),
    };
    if path.iter().any(|b| b"?#".contains(b)) {
        return unsupported("URL pattern contexts with queries or fragments");
    }
    while path.ends_with(b"/") {
        path.pop();
    }
    path.push(b'/');
    // escape_pattern_string, and the brace grouping for ':' contexts.
    if path.iter().any(|b| b"+*?:{}()\\".contains(b)) {
        return unsupported("URL pattern contexts needing escapes");
    }
    Ok(path)
}

/// WP_URL_Pattern_Prefixer::prefix_path_pattern.
fn prefix_path_pattern(context: &[u8], pattern: &[u8]) -> Vec<u8> {
    let pattern = pattern.strip_prefix(context).unwrap_or(pattern);
    let mut start = 0;
    while pattern.get(start) == Some(&b'/') {
        start += 1;
    }
    [context, &pattern[start..]].concat()
}

/// A JSON string with JSON_HEX_TAG | JSON_UNESCAPED_SLASHES.
pub(crate) fn json_string(value: &[u8]) -> Result<String, ThemeError> {
    let text = std::str::from_utf8(value)
        .map_err(|_| ThemeError::Unsupported("non-UTF-8 speculation rule".into()))?;
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\u003C"),
            '>' => out.push_str("\\u003E"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            _ => return unsupported("speculation rules with non-ASCII or control characters"),
        }
    }
    out.push('"');
    Ok(out)
}

/// wp_print_speculation_rules with the default configuration.
fn speculation_rules<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    // wp_get_speculation_rules_configuration: logged-out pretty permalinks only.
    let permalinks = option(ctx, "permalink_structure")?;
    for hook in [
        "wp_speculation_rules_configuration",
        "wp_speculation_rules_href_exclude_paths",
        "wp_load_speculation_rules",
        "home_url",
        "site_url",
        "content_url",
        "plugins_url",
        "upload_dir",
        "stylesheet_directory_uri",
        "template_directory_uri",
        "wp_inline_script_attributes",
    ] {
        require_unhooked(ctx, hook)?;
    }
    if ctx.current_user_id() != 0 || permalinks.is_empty() {
        return Ok(Vec::new());
    }
    for name in ["upload_path", "upload_url_path"] {
        if !option(ctx, name)?.is_empty() {
            return unsupported("custom upload paths in speculation rules");
        }
    }
    let home = context_path(&option(ctx, "home")?)?;
    let site_url = option(ctx, "siteurl")?;
    let site = context_path(&site_url)?;
    let content = [site.as_slice(), b"wp-content/"].concat();
    let uploads = [content.as_slice(), b"uploads/"].concat();
    let plugins = [content.as_slice(), b"plugins/"].concat();
    let template = [
        content.as_slice(),
        b"themes/",
        &option(ctx, "stylesheet")?,
        b"/",
    ]
    .concat();
    let stylesheet = [
        content.as_slice(),
        b"themes/",
        &option(ctx, "template")?,
        b"/",
    ]
    .concat();
    let mut excludes: Vec<Vec<u8>> = Vec::new();
    for (context, pattern) in [
        (&site, b"/wp-*.php".as_slice()),
        (&site, b"/wp-admin/*"),
        (&uploads, b"/*"),
        (&content, b"/*"),
        (&plugins, b"/*"),
        (&template, b"/*"),
        (&stylesheet, b"/*"),
        (&home, b"/*\\?(.+)"),
    ] {
        let path = prefix_path_pattern(context, pattern);
        // array_unique keeps the first occurrence.
        if !excludes.contains(&path) {
            excludes.push(path);
        }
    }
    let excludes = excludes
        .iter()
        .map(|path| json_string(path))
        .collect::<Result<Vec<_>, _>>()?
        .join(",");
    let json = format!(
        "{{\"prefetch\":[{{\"source\":\"document\",\"where\":{{\"and\":[{{\"href_matches\":{}}},{{\"not\":{{\"href_matches\":[{excludes}]}}}},{{\"not\":{{\"selector_matches\":{}}}}},{{\"not\":{{\"selector_matches\":{}}}}}]}},\"eagerness\":\"conservative\"}}]}}",
        json_string(&prefix_path_pattern(&home, b"/*"))?,
        json_string(b"a[rel~=\"nofollow\"]")?,
        json_string(b".no-prefetch, .no-prefetch a")?,
    );
    Ok(format!("<script type=\"speculationrules\">\n{json}\n</script>\n").into_bytes())
}

/// The transient cache of wp_add_global_styles_for_blocks: reset when the
/// merged data's hash changed, filled with the block nodes' CSS, and saved
/// when either happened (wp_is_development_mode( 'theme' ) is false).
fn styles_for_blocks_cache<C: ThemeContext>(
    ctx: &mut C,
    merged: &serde_json::Value,
) -> Result<(), ThemeError> {
    let Some(encoded) = wprs_php::functions::json_encode_decoded(merged) else {
        return unsupported("global styles cache hashes of non-canonical numbers");
    };
    let hash = wprs_php::functions::md5_hex(encoded.as_bytes());
    let Some(entries) = crate::stylesheet::block_style_cache_entries(merged)? else {
        return unsupported("global styles cache keys of non-canonical numbers");
    };
    let key = |name: &str| Key::from_bytes(name.as_bytes().to_vec());
    let cached = wprs_options::transients::get(ctx, "wp_styles_for_blocks")?;
    let mut update = false;
    let mut cached = match cached {
        Value::Array(cached) if matches!(cached.get(&key("hash")), Some(Value::String(h)) if h == hash.as_bytes()) => {
            cached
        }
        _ => {
            let mut fresh = PhpArray::new();
            fresh.insert(key("hash"), Value::String(hash.clone().into_bytes()));
            fresh.insert(key("blocks"), Value::Array(PhpArray::new()));
            update = true;
            fresh
        }
    };
    let mut blocks = match cached.get(&key("blocks")) {
        Some(Value::Array(blocks)) => blocks.clone(),
        Some(_) => return unsupported("a non-array wp_styles_for_blocks blocks entry"),
        None => PhpArray::new(),
    };
    for (node_key, css) in entries {
        // isset( $cached['blocks'][ $key ] ).
        if blocks
            .get(&key(&node_key))
            .is_some_and(|v| !matches!(v, Value::Null))
        {
            continue;
        }
        blocks.insert(key(&node_key), Value::String(css.into_bytes()));
        update = true;
    }
    if update {
        cached.insert(key("blocks"), Value::Array(blocks));
        wprs_options::transients::set(
            ctx,
            "wp_styles_for_blocks",
            Value::Array(cached),
            &Value::Int(0),
        )?;
    }
    Ok(())
}

/// get_site_icon_url( $size ) for the current site.
pub fn site_icon_url<C: ThemeContext>(ctx: &mut C, size: i64) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(ctx, "get_site_icon_url")?;
    let id = wprs_options::get(ctx, "site_icon", None)?.to_int();
    if id == 0 {
        return Ok(Vec::new());
    }
    if size >= 512 {
        return Ok(
            crate::attachment::wp_get_attachment_image_src(ctx, id, b"full")?
                .map(|(url, ..)| url)
                .unwrap_or_default(),
        );
    }
    Ok(crate::attachment::image_url_for_box(ctx, id, size, size)?.unwrap_or_default())
}

/// wp_site_icon(): the icon link and meta tags.
fn site_icon_tags<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    // has_site_icon(): (bool) get_site_icon_url( 512 ).
    let id = wprs_options::get(ctx, "site_icon", None)?.to_int();
    if id == 0 {
        return Ok(Vec::new());
    }
    require_unhooked(ctx, "site_icon_meta_tags")?;
    if site_icon_url(ctx, 512)?.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (size, template) in [
        (32, "<link rel=\"icon\" href=\"{}\" sizes=\"32x32\" />"),
        (192, "<link rel=\"icon\" href=\"{}\" sizes=\"192x192\" />"),
        (180, "<link rel=\"apple-touch-icon\" href=\"{}\" />"),
        (
            270,
            "<meta name=\"msapplication-TileImage\" content=\"{}\" />",
        ),
    ] {
        let url = site_icon_url(ctx, size)?;
        if url.is_empty() {
            continue;
        }
        let url = String::from_utf8_lossy(&esc_url(ctx, &url)?).into_owned();
        out.extend(template.replace("{}", &url).into_bytes());
        out.push(b'\n');
    }
    Ok(out)
}
