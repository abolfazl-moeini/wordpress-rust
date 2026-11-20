//! Rust dynamic callbacks used by block-theme templates. Returned markup still
//! passes through WP_Block's normal render filters and asset enqueue/dequeue.
use crate::{ThemeContext, ThemeError};
use wprs_blocks::{Block, registry};
use wprs_feeds::content;
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::wp_query::post_id;

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}
pub(crate) fn attribute<'a>(block: &'a Block, path: &[&str]) -> Option<&'a Value> {
    let Value::Array(attrs) = &block.attrs else {
        return None;
    };
    registry::array_get(attrs, path)
}
pub(crate) fn string(block: &Block, name: &str) -> Option<Vec<u8>> {
    match attribute(block, &[name]) {
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}
pub(crate) fn boolean(block: &Block, name: &str, default: bool) -> bool {
    match attribute(block, &[name]) {
        Some(Value::Bool(b)) => *b,
        _ => default,
    }
}
fn tag(block: &Block, default: i64) -> String {
    let n = match attribute(block, &["level"]) {
        Some(Value::Int(n)) => *n,
        _ => default,
    };
    if n == 0 { "p".into() } else { format!("h{n}") }
}
/// _block_bindings_post_data_get_value from its get_post on: the `date`,
/// `modified` or `link` field of `post`, or None when the post is neither
/// publicly viewable nor readable, or is password protected.
pub fn post_data_value<C: ThemeContext>(
    ctx: &mut C,
    post: &wprs_query::Row,
    field: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    if !bindings_post_visible(ctx, post)? {
        return Ok(None);
    }
    for filter in [
        "get_the_date",
        "get_the_modified_date",
        "get_post_time",
        "get_post_modified_time",
    ] {
        if ctx.hooks().has(filter, None, None).to_bool() {
            return unsupported(format!("{filter} callbacks for post-data bindings"));
        }
    }
    match field {
        b"date" | b"modified" => {
            // get_the_modified_date( 'U' ) > get_the_date( 'U' ).
            if field == b"modified"
                && content::field(post, "post_modified") <= content::field(post, "post_date")
            {
                return Ok(Some(Vec::new()));
            }
            let column = if field == b"modified" {
                "post_modified"
            } else {
                "post_date"
            };
            let date = crate::date::post_datetime(ctx, &content::field(post, column))?;
            let iso = crate::date::format(ctx, &date, "c")?;
            Ok(Some(escaped(ctx, iso.as_bytes())?))
        }
        b"link" => {
            let link = content::get_permalink(ctx, post)?;
            Ok(Some(content::esc_url(ctx, &link)?))
        }
        _ => Ok(None),
    }
}

/// The post check the core/post-data and core/post-meta sources share:
/// `( ! is_post_publicly_viewable( $post ) && ! current_user_can(
/// 'read_post', $post_id ) ) || post_password_required( $post )` negated.
fn bindings_post_visible<C: ThemeContext>(
    ctx: &mut C,
    post: &wprs_query::Row,
) -> Result<bool, ThemeError> {
    let status = wprs_feeds::permalinks::get_post_status(ctx, post)?;
    Ok((crate::redirect::publicly_viewable(ctx, post, &status)?
        || ctx.theme_can("read_post", &[Value::Int(post_id(post))])?)
        && !content::post_password_required(ctx, post))
}

/// get_post( $post_id ) for a post ID as the block's context or attributes
/// hold it.
fn bindings_post<C: ThemeContext>(
    ctx: &mut C,
    post_id: &Value,
) -> Result<Option<(i64, wprs_query::Row)>, ThemeError> {
    let id = match post_id {
        Value::Int(id) => *id,
        Value::String(s) if !s.is_empty() && s.iter().all(u8::is_ascii_digit) => {
            Value::String(s.clone()).to_int()
        }
        _ => return unsupported("non-integer post IDs for block bindings"),
    };
    // get_post( $missing ) is null: neither viewable nor readable.
    Ok(crate::comments::get_post(ctx, id)?.map(|post| (id, post)))
}

/// [`post_data_value`] for a post ID as the block's context or attributes
/// hold it.
pub fn post_data_value_of<C: ThemeContext>(
    ctx: &mut C,
    post_id: &Value,
    field: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    let Some((_, post)) = bindings_post(ctx, post_id)? else {
        return Ok(None);
    };
    post_data_value(ctx, &post, field)
}

/// _block_bindings_post_meta_get_value from its get_post on, for a meta key
/// the caller found registered and shown in REST:
/// `get_post_meta( $post_id, $key, true )`, or None when the post is
/// neither publicly viewable nor readable, or is password protected.
pub fn post_meta_value_of<C: ThemeContext>(
    ctx: &mut C,
    post_id: &Value,
    meta_key: &[u8],
) -> Result<Option<Value>, ThemeError> {
    let Some((id, post)) = bindings_post(ctx, post_id)? else {
        return Ok(None);
    };
    if !bindings_post_visible(ctx, &post)? {
        return Ok(None);
    }
    let meta_key = match meta_key {
        b"footnotes" => "footnotes",
        b"wp_pattern_sync_status" => "wp_pattern_sync_status",
        _ => return unsupported("post meta bindings for unregistered keys"),
    };
    crate::widgets::require_unhooked(ctx, &["get_post_metadata", "default_post_metadata"])?;
    // Neither key registers a default, so a missing row reads as ''.
    let Some(meta) = crate::attachment::post_meta(ctx, id, meta_key)? else {
        return Ok(Some(Value::String(Vec::new())));
    };
    // get_post_meta(): the stored value as PHP reads it (SPEC 5.3).
    match wprs_php::storage::decode_stored(&meta) {
        Value::String(text) => Ok(Some(Value::String(text))),
        _ => unsupported("non-string post meta values for block bindings"),
    }
}

/// _block_bindings_term_data_get_value from its get_term on, for a field
/// the caller found supported: the escaped field of the term, or None when
/// the term is missing, or its taxonomy is not publicly queryable and the
/// user cannot `read`.
pub fn term_data_value_of<C: ThemeContext>(
    ctx: &mut C,
    term_id: &Value,
    taxonomy: &Value,
    field: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    let taxonomy = crate::widgets::strval(taxonomy)?;
    // get_term() casts a scalar ID with (int) in WP_Term::get_instance.
    let id = match term_id {
        Value::Int(_) | Value::String(_) | Value::Bool(_) | Value::Float(_) => term_id.to_int(),
        _ => return unsupported("non-scalar term IDs for block bindings"),
    };
    let Some(term) = crate::term_blocks::get_term(ctx, id, &taxonomy)? else {
        return Ok(None);
    };
    let queryable = wprs_model::registry::taxonomy(&taxonomy).is_some_and(|t| t.publicly_queryable);
    if !queryable && !ctx.theme_can("read", &[])? {
        return Ok(None);
    }
    let html = |ctx: &mut C, text: &[u8]| crate::classic::general::esc_html(ctx, text);
    Ok(Some(match field {
        b"id" => {
            let id = crate::widgets::strval(term_id)?;
            html(ctx, &id)?
        }
        b"name" => html(ctx, &content::field(&term, "name"))?,
        b"link" => {
            let link = wprs_feeds::permalinks::get_term_link(ctx, &term)?;
            content::esc_url(ctx, &link)?
        }
        b"slug" => html(ctx, &content::field(&term, "slug"))?,
        b"description" => {
            crate::classic::general::wp_kses_post(ctx, &content::field(&term, "description"))?
        }
        b"parent" => html(ctx, &content::field(&term, "parent"))?,
        b"count" => html(ctx, &content::field(&term, "count"))?,
        _ => return Ok(None),
    }))
}

pub(crate) fn escaped<C: ThemeContext>(ctx: &mut C, input: &[u8]) -> Result<Vec<u8>, ThemeError> {
    Ok(content::esc_attr(ctx, input)?)
}
pub(crate) fn escape_html<C: ThemeContext>(
    ctx: &mut C,
    input: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    match wprs_formatting::escaping::esc_html(ctx, input)
        .map_err(|error| ThemeError::Unsupported(format!("HTML escaping: {error:?}")))?
    {
        Value::String(s) => Ok(s),
        _ => unsupported("esc_html filter string coercion"),
    }
}
pub(crate) fn wrapper<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    extra: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    wrapper_with_aria(ctx, block, extra, None)
}

pub(crate) fn wrapper_with_aria<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    extra: &[u8],
    aria: Option<&[u8]>,
) -> Result<Vec<u8>, ThemeError> {
    wrapper_attributes(ctx, block, extra, b"", aria)
}

/// get_block_wrapper_attributes( array( 'class' => $extra, 'style' =>
/// $extra_style, 'aria-label' => $aria ) ).
pub(crate) fn wrapper_attributes<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    extra: &[u8],
    extra_style: &[u8],
    aria: Option<&[u8]>,
) -> Result<Vec<u8>, ThemeError> {
    // Implemented support branches only. Preserve explicit failures for style
    // generation until the corresponding source support callback is ported.
    if attribute(block, &["fitText"]).is_some_and(Value::to_bool) {
        return unsupported("dynamic wrapper fitText support");
    }
    let name = block.name.as_deref().unwrap_or_default();
    let block_type = registry::get_registered(name);
    // WP_Block_Supports::apply_block_supports, in registration order.
    let colors = crate::supports::colors(ctx, block)?;
    let typography = crate::supports::typography(ctx, block)?;
    let border = crate::supports::border(ctx, block)?;
    let spacing = crate::supports::spacing(ctx, block)?;
    let dimensions = crate::supports::dimensions(ctx, block)?;
    let shadow = crate::supports::shadow(ctx, block)?;
    let mut classes = Vec::<Vec<u8>>::new();
    if !extra.is_empty() {
        classes.push(extra.to_vec());
    }
    if registry::block_has_support(block_type, &["align"], false)
        && let Some(align) = string(block, "align")
    {
        classes.push([b"align".as_slice(), &align].concat());
    }
    if registry::block_has_support(block_type, &["customClassName"], true)
        && let Some(class) = string(block, "className")
    {
        classes.push(class);
    }
    if registry::block_has_support(block_type, &["className"], true) {
        let generated = format!(
            "wp-block-{}",
            String::from_utf8_lossy(name).trim_start_matches("core/")
        );
        match apply_filters(
            ctx,
            "block_default_classname",
            Value::String(generated.into_bytes()),
            &[Value::String(name.to_vec())],
        ) {
            Value::String(s) if !s.is_empty() => classes.push(s),
            Value::String(_) | Value::Null | Value::Bool(false) => (),
            _ => return unsupported("block_default_classname coercion"),
        }
    }
    for class in [colors.class, typography.class, border.class] {
        if !class.is_empty() {
            classes.push(class);
        }
    }
    let joined = classes.join(&b' ');
    let mut classes = Vec::<Vec<u8>>::new();
    for class in joined
        .split(|b| b" \t\n\r\x0b\x0c".contains(b))
        .filter(|s| !s.is_empty())
    {
        if !classes.iter().any(|existing| existing == class) {
            classes.push(class.to_vec());
        }
    }
    let classes = classes.join(&b' ');
    let mut out = Vec::new();
    // WP_Block_Supports::apply_block_supports joins each support's style with
    // a space; get_block_wrapper_attributes trims it and runs safecss.
    let style = [
        colors.style,
        typography.style,
        border.style,
        spacing.style,
        dimensions.style,
        shadow.style,
    ]
    .into_iter()
    .filter(|style| !style.is_empty())
    .collect::<Vec<_>>()
    .join(&b' ');
    if !style.is_empty() || !extra_style.is_empty() {
        // array_filter( array( rtrim( trim( $new ), ';' ), rtrim( trim( $extra ), ';' ) ) ).
        let mut styles = Vec::new();
        for part in [style.as_slice(), extra_style] {
            let mut trimmed = wprs_formatting::protocols::trim(part).to_vec();
            while trimmed.last() == Some(&b';') {
                trimmed.pop();
            }
            if Value::String(trimmed.clone()).to_bool() {
                styles.push(trimmed);
            }
        }
        let trimmed = styles.join(&b';');
        let css = crate::style_engine::safecss(ctx, &trimmed)?;
        out.extend([b"style=\"".as_slice(), &escaped(ctx, &css)?, b"\" "].concat());
    }
    out.extend([b"class=\"".as_slice(), &escaped(ctx, &classes)?, b"\""].concat());
    if registry::block_has_support(block_type, &["anchor"], false)
        && let Some(anchor) = string(block, "anchor")
    {
        out.extend([b" id=\"".as_slice(), &escaped(ctx, &anchor)?, b"\""].concat());
    }
    let stored_aria = if registry::block_has_support(block_type, &["ariaLabel"], false)
        && !registry::should_skip_serialization(block_type, "ariaLabel", None)
    {
        string(block, "ariaLabel")
    } else {
        None
    };
    if let Some(aria) = aria
        .filter(|aria| !aria.is_empty())
        .or(stored_aria.as_deref())
        .filter(|aria| !aria.is_empty())
    {
        out.extend([b" aria-label=\"".as_slice(), &escaped(ctx, aria)?, b"\""].concat());
    }
    Ok(out)
}
/// `isset( $attributes['style']['elements']['link']['color']['text'] )`.
pub(crate) fn has_link_color(block: &Block) -> bool {
    attribute(block, &["style", "elements", "link", "color", "text"])
        .is_some_and(|value| !matches!(value, Value::Null))
}
/// The text-align class followed by `has-link-color` when a link colour is set.
fn align_link_class(block: &Block) -> Vec<u8> {
    let mut classes = align_class(block);
    if has_link_color(block) {
        if !classes.is_empty() {
            classes.push(b' ');
        }
        classes.extend(b"has-link-color");
    }
    classes
}
fn align_class(block: &Block) -> Vec<u8> {
    string(block, "textAlign").map_or_else(Vec::new, |align| {
        [b"has-text-align-".as_slice(), &align].concat()
    })
}
pub(crate) fn wrap(tag: &str, attrs: &[u8], content: &[u8]) -> Vec<u8> {
    [
        b"<".as_slice(),
        tag.as_bytes(),
        b" ",
        attrs,
        b">",
        content,
        b"</",
        tag.as_bytes(),
        b">",
    ]
    .concat()
}

pub fn render<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    inner: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    let result = match block.name.as_deref() {
        Some(b"core/post-terms") => crate::terms::render(ctx, block)?,
        Some(b"core/button") => crate::button::render(block, inner)?,
        Some(b"core/cover") => crate::button::cover(block, inner)?,
        Some(b"core/list") => crate::button::list(inner),
        Some(b"core/post-excerpt") => crate::excerpt::render(ctx, block)?,
        Some(b"core/latest-posts") => crate::latest_posts::render(ctx, block)?,
        Some(b"core/archives") => crate::archives::render(ctx, block)?,
        Some(b"core/calendar") => crate::calendar::render(ctx, block)?,
        Some(b"core/categories") => crate::categories::render(ctx, block)?,
        Some(b"core/tag-cloud") => crate::tag_cloud::render(ctx, block)?,
        Some(b"core/latest-comments") => crate::latest_comments::render(ctx, block)?,
        Some(b"core/term-name") => crate::term_blocks::name(ctx, block)?,
        Some(b"core/term-count") => crate::term_blocks::count(ctx, block)?,
        Some(b"core/query-total") => crate::query_loop::query_total(ctx, block)?,
        Some(b"core/post-time-to-read") => crate::post_time_to_read::render(ctx, block)?,
        Some(b"core/footnotes") => crate::footnotes::render(ctx, block)?,
        // render_block_core_rss for an empty feed URL (fetch_feed('') has no
        // items), this site's own URL, and uncached feeds of other hosts while
        // WP_HTTP_BLOCK_EXTERNAL blocks the fetch.
        Some(b"core/rss") => {
            let url = match attribute(block, &["feedURL"]) {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::String(s)) => s.clone(),
                Some(_) => return unsupported("non-string RSS feed URL"),
            };
            let raw = url.clone();
            let url = wprs_feeds::permalinks::untrailingslashit(url);
            let site = crate::page::site_url(ctx, "")?;
            let home = content::home_url(ctx, b"")?;
            if url == site || url == home {
                "<div class=\"components-placeholder\"><div class=\"notice notice-error\">Adding an RSS feed to this site\u{2019}s homepage is not supported, as it could lead to a loop that slows down your site. Try using another block, like the <strong>Latest Posts</strong> block, to list posts from the site.</div></div>".as_bytes().to_vec()
            } else if raw.is_empty() {
                if ctx.hooks().has("wp_feed_options", None, None).to_bool() {
                    return unsupported("wp_feed_options callbacks");
                }
                b"<div class=\"components-placeholder\"><div class=\"notice notice-error\">An error has occurred, which probably means the feed is down. Try again later.</div></div>".to_vec()
            } else {
                rss_blocked_fetch(ctx, &raw)?
            }
        }
        Some(b"core/tabs") => crate::tabs::tabs(ctx, block, inner)?,
        Some(b"core/tab-list") => crate::tabs::tab_list(ctx, block, inner)?,
        Some(b"core/tab-panel") => crate::tabs::tab_panel(ctx, inner)?,
        // render_block_core_legacy_widget without an id or idBase.
        Some(b"core/legacy-widget") => {
            if attribute(block, &["id"]).is_some_and(|v| !matches!(v, Value::Null))
                || attribute(block, &["idBase"]).is_some_and(|v| !matches!(v, Value::Null))
            {
                return unsupported("legacy widget rendering");
            }
            Vec::new()
        }
        // render_block_core_widget_group outside a sidebar (no
        // $_sidebar_being_rendered): the default title wrapper. Inner blocks
        // are rendered a second time by the callback, which is not ported.
        Some(b"core/widget-group") => {
            if !block.inner_blocks.is_empty() {
                return unsupported("widget group inner blocks");
            }
            let mut html = Vec::new();
            match attribute(block, &["title"]) {
                Some(title) if title.to_bool() => {
                    let Value::String(title) = title else {
                        return unsupported("non-string widget group title");
                    };
                    html.extend(b"<h2 class=\"widget-title\">");
                    html.extend(escape_html(ctx, title)?);
                    html.extend(b"</h2>");
                }
                _ => {}
            }
            html.extend(b"<div class=\"wp-widget-group__inner-blocks\"></div>");
            html
        }
        // render_block_core_playlist: wp_unique_id( 'playlist-' ) first; with
        // no inner playlist-track blocks there are no tracks and it returns ''.
        Some(b"core/playlist") => {
            if !block.inner_blocks.is_empty() {
                return unsupported("playlist tracks");
            }
            crate::wp_unique_id(ctx, b"playlist-");
            Vec::new()
        }
        // render_block_core_playlist_track: '' when empty( $attributes['id'] ).
        Some(b"core/playlist-track") => {
            if attribute(block, &["id"]).is_some_and(Value::to_bool) {
                return unsupported("playlist track markup");
            }
            Vec::new()
        }
        Some(b"core/breadcrumbs") => crate::breadcrumbs::render(ctx, block)?,
        Some(b"core/block") => crate::reusable_block::render(ctx, block)?,
        Some(b"core/media-text") => crate::media_text::render(ctx, block, inner)?,
        Some(b"core/gallery") => crate::gallery::render(ctx, block, inner)?,
        Some(b"core/accordion") => crate::accordion::render(ctx, block, inner)?,
        Some(b"core/accordion-item") => crate::accordion::item(ctx, block, inner)?,
        Some(b"core/video") => crate::video::render(ctx, block, inner)?,
        Some(b"core/navigation-overlay-close") => crate::overlay_close::close(ctx, block)?,
        Some(b"core/icon") => crate::overlay_close::icon(ctx, block)?,
        Some(b"core/term-template") => crate::term_template::render(ctx, block)?,
        Some(b"core/file") => {
            use wprs_html::tag_processor::{Attribute, AttributeValue, Query, TagProcessor};

            if !attribute(block, &["displayPreview"]).is_some_and(Value::to_bool) {
                return Ok(Some(inner.to_vec()));
            }
            crate::script_modules::enqueue(ctx, "@wordpress/block-library/file/view");
            let mut processor = TagProcessor::new(inner);
            if processor.next_tag(None) {
                processor.set_attribute(
                    b"data-wp-interactive",
                    AttributeValue::Text(b"core/file".to_vec()),
                );
            }
            let object = Query {
                tag_name: Some(b"OBJECT".to_vec()),
                class_name: None,
                match_offset: 1,
                visit_closers: false,
            };
            if !processor.next_tag(Some(&object)) {
                return Ok(Some(inner.to_vec()));
            }
            processor.set_attribute(
                b"data-wp-bind--hidden",
                AttributeValue::Text(b"!state.hasPdfPreview".to_vec()),
            );
            processor.set_attribute(b"hidden", AttributeValue::Bool(true));
            let label = match processor.get_attribute(b"aria-label") {
                Some(Attribute::Value(filename))
                    if !filename.is_empty() && filename != b"0" && filename != b"PDF embed" =>
                {
                    [b"Embed of ", filename.as_slice(), b"."].concat()
                }
                _ => b"PDF embed".to_vec(),
            };
            processor.set_attribute(b"aria-label", AttributeValue::Text(label));
            processor.get_updated_html()
        }
        // render_block_core_shortcode: wpautop( $content ); shortcodes run
        // later in the_content.
        Some(b"core/shortcode") => wprs_formatting::autop::wpautop(inner, true)
            .map_err(|e| ThemeError::Unsupported(format!("wpautop: {e:?}")))?,
        Some(b"core/query") => crate::query_loop::query(ctx, block, inner)?,
        Some(b"core/query-title") => crate::query_loop::query_title(ctx, block)?,
        Some(b"core/term-description") => crate::query_loop::term_description(ctx, block)?,
        Some(b"core/post-template") => crate::query_loop::post_template(ctx, block)?,
        Some(b"core/query-no-results") => crate::query_loop::no_results(ctx, block, inner)?,
        Some(b"core/query-pagination") => crate::query_loop::pagination(ctx, block, inner)?,
        Some(
            b"core/query-pagination-previous"
            | b"core/query-pagination-next"
            | b"core/query-pagination-numbers",
        ) => crate::query_loop::pagination_link(ctx, block)?,
        Some(b"core/page-list") => crate::navigation::page_list(ctx, block)?,
        Some(b"core/comments" | b"core/post-comments") => crate::comments::comments(ctx, block)?,
        Some(b"core/comments-title") => crate::comments::title(ctx, block)?,
        Some(b"core/comment-template") => crate::comments::template(ctx, block)?,
        Some(b"core/avatar") => crate::comments::avatar(ctx, block)?,
        Some(b"core/comment-date") => crate::comments::date(ctx, block)?,
        Some(b"core/comment-author-name") => crate::comments::author_name(ctx, block)?,
        Some(b"core/comment-content") => crate::comments::comment_content(ctx, block)?,
        Some(b"core/comment-edit-link") => crate::comments::edit_link(ctx, block)?,
        Some(b"core/comment-reply-link") => crate::comments::reply(ctx, block)?,
        Some(b"core/comments-pagination") => crate::comments::pagination(ctx, block, inner)?,
        Some(b"core/comments-pagination-previous") => crate::comments::previous(ctx, block)?,
        Some(b"core/comments-pagination-next") => crate::comments::next(ctx, block)?,
        Some(b"core/comments-pagination-numbers") => crate::comments::numbers(ctx, block)?,
        Some(b"core/post-comments-form") => crate::comments::form(ctx, block)?,
        Some(b"core/site-logo") => {
            // get_theme_mod() reads the mods of get_stylesheet(), bundled
            // or classic.
            let stylesheet = match wprs_options::get(ctx, "stylesheet", None)? {
                Value::String(stylesheet) => stylesheet,
                _ => return unsupported("non-string stylesheet option"),
            };
            let stylesheet = String::from_utf8_lossy(&stylesheet).into_owned();
            let mods = wprs_options::get(ctx, &format!("theme_mods_{stylesheet}"), None)?;
            let logo = if let Value::Array(mods) = mods {
                registry::array_get(&mods, &["custom_logo"])
                    .cloned()
                    .unwrap_or(Value::Bool(false))
            } else {
                Value::Bool(false)
            };
            let logo = apply_filters(ctx, "theme_mod_custom_logo", logo, &[]);
            if logo.to_bool() {
                return unsupported("custom logo image rendering");
            }
            let html = apply_filters(
                ctx,
                "get_custom_logo",
                Value::String(Vec::new()),
                &[Value::Int(0)],
            );
            if html.to_bool() {
                return unsupported("filtered custom logo rendering");
            }
            return Ok(Some(Vec::new()));
        }
        Some(b"core/home-link") => crate::navigation_items::home(ctx, block)?,
        Some(b"core/navigation-submenu") => crate::navigation_items::submenu(ctx, block, inner)?,
        Some(b"core/social-link") => crate::navigation_items::social(ctx, block)?,
        Some(b"core/navigation-link") => {
            if !crate::navigation_items::should_render(ctx, block)? {
                return Ok(Some(Vec::new()));
            }
            if !block.inner_blocks.is_empty() {
                return unsupported("navigation link submenu");
            }
            let Some(label) =
                string(block, "label").filter(|label| !label.is_empty() && label != b"0")
            else {
                return Ok(Some(Vec::new()));
            };
            let plain_label = |value: &[u8]| !value.iter().any(|byte| b"<&\\\0".contains(byte));
            if !plain_label(&label) {
                return unsupported("navigation label post KSES");
            }
            let is_active = crate::navigation_items::is_active(ctx, block)?;
            let classes: &[u8] = if is_active {
                b"wp-block-navigation-item current-menu-item"
            } else {
                b"wp-block-navigation-item"
            };
            let attrs = wrapper(ctx, block, classes)?;
            let mut html = [
                b"<li ".as_slice(),
                &attrs,
                b"><a class=\"wp-block-navigation-item__content\" ",
            ]
            .concat();
            if let Some(url) = string(block, "url") {
                if url.windows(3).any(|bytes| {
                    bytes[0] == b'%' && bytes[1].is_ascii_hexdigit() && bytes[2].is_ascii_hexdigit()
                }) {
                    return unsupported("navigation URL decoding");
                }
                html.extend(
                    [b" href=\"".as_slice(), &content::esc_url(ctx, &url)?, b"\""].concat(),
                );
            }
            if is_active {
                html.extend(b" aria-current=\"page\"");
            }
            if boolean(block, "opensInNewTab", false) {
                html.extend(b" target=\"_blank\"  ");
            }
            if let Some(rel) = string(block, "rel") {
                html.extend([b" rel=\"".as_slice(), &escaped(ctx, &rel)?, b"\""].concat());
            } else if boolean(block, "nofollow", false) {
                html.extend(b" rel=\"nofollow\"");
            }
            if let Some(title) = string(block, "title") {
                html.extend([b" title=\"".as_slice(), &escaped(ctx, &title)?, b"\""].concat());
            }
            html.extend(
                [
                    b"><span class=\"wp-block-navigation-item__label\">".as_slice(),
                    &label,
                    b"</span>",
                ]
                .concat(),
            );
            if let Some(description) =
                string(block, "description").filter(|value| !value.is_empty() && value != b"0")
            {
                if !plain_label(&description) {
                    return unsupported("navigation description post KSES");
                }
                html.extend(
                    [
                        b"<span class=\"wp-block-navigation-item__description\">".as_slice(),
                        &description,
                        b"</span>",
                    ]
                    .concat(),
                );
            }
            html.extend(b"</a></li>");
            html
        }
        Some(b"core/navigation") => {
            if string(block, "overlayMenu").as_deref() != Some(b"never")
                || boolean(block, "isResponsive", false)
            {
                return Ok(Some(crate::navigation::responsive(ctx, block)?));
            }
            for property in [
                "ref",
                "textColor",
                "customTextColor",
                "rgbTextColor",
                "backgroundColor",
                "customBackgroundColor",
                "rgbBackgroundColor",
                "customFontSize",
                "styles",
                "__unstableLocation",
                "_isWithinOverlayTemplatePart",
            ] {
                if attribute(block, &[property]).is_some_and(Value::to_bool) {
                    return unsupported(format!("navigation {property}"));
                }
            }
            if block.inner_blocks.is_empty() {
                return unsupported("navigation fallback");
            }
            // block_core_navigation_build_css_font_sizes classes come first.
            let mut classes = match attribute(block, &["fontSize"]) {
                Some(Value::String(size)) => [b"has-".as_slice(), size, b"-font-size"].concat(),
                None => Vec::new(),
                Some(_) => return unsupported("non-string navigation fontSize"),
            };
            if let Some(Value::String(justify)) = attribute(block, &["layout", "justifyContent"])
                && matches!(
                    justify.as_slice(),
                    b"left" | b"right" | b"center" | b"space-between"
                )
            {
                if !classes.is_empty() {
                    classes.push(b' ');
                }
                classes.extend([b"items-justified-".as_slice(), justify].concat());
            }
            if matches!(attribute(block, &["layout", "orientation"]), Some(Value::String(value)) if value == b"vertical")
            {
                if !classes.is_empty() {
                    classes.push(b' ');
                }
                classes.extend(b"is-vertical");
            }
            if matches!(attribute(block, &["layout", "flexWrap"]), Some(Value::String(value)) if value == b"nowrap")
            {
                if !classes.is_empty() {
                    classes.push(b' ');
                }
                classes.extend(b"no-wrap");
            }
            let has_submenus = block
                .inner_blocks
                .iter()
                .any(|child| child.name.as_deref() == Some(b"core/navigation-submenu"));
            let visibility = crate::navigation_items::submenu_visibility(
                attribute(block, &["openSubmenusOnClick"]),
                attribute(block, &["submenuVisibility"]),
            );
            for child in &block.inner_blocks {
                if !matches!(
                    child.name.as_deref(),
                    Some(b"core/navigation-link" | b"core/navigation-submenu" | b"core/home-link")
                ) {
                    return unsupported("non-list navigation children");
                }
            }
            // is_interactive(): submenus that open on click or show an icon.
            let interactive =
                has_submenus && (visibility == b"click" || boolean(block, "showSubmenuIcon", true));
            // The PHP callback renders the child blocks, not the saved
            // whitespace between them. Retain the context the child objects
            // receive from the navigation's providesContext metadata.
            let saved_context = ctx.render_state().context.clone();
            let nav_type = registry::get_registered(b"core/navigation").unwrap();
            for (name, attr) in &nav_type.provides_context {
                if let Some(value) = attribute(block, &[attr]).cloned().or_else(|| {
                    nav_type
                        .attribute_defaults
                        .get(&wprs_php::Key::from_bytes(attr.as_bytes().to_vec()))
                        .cloned()
                }) {
                    ctx.render_state()
                        .context
                        .insert(wprs_php::Key::from_bytes(name.as_bytes().to_vec()), value);
                }
            }
            let rendered = (|| -> Result<Vec<u8>, ThemeError> {
                let mut html = Vec::new();
                for child in &block.inner_blocks {
                    html.extend(
                        wprs_blocks::render::render(ctx, child)
                            .map_err(|error| ThemeError::Unsupported(error.to_string()))?,
                    );
                }
                Ok(html)
            })();
            ctx.render_state().context = saved_context;
            let mut html = rendered?;
            if !html.is_empty() {
                html = wrap(
                    "ul",
                    &wrapper(
                        ctx,
                        block,
                        &[b"wp-block-navigation__container ".as_slice(), &classes].concat(),
                    )?,
                    &html,
                );
            }
            if interactive {
                html = crate::navigation::add_directives_to_submenu(html, visibility == b"hover");
                crate::script_modules::enqueue(ctx, "@wordpress/block-library/navigation/view");
            }
            let name = string(block, "ariaLabel").unwrap_or_default();
            let names = &mut ctx.theme_state().navigation_names;
            let count = if let Some((_, count)) =
                names.iter_mut().find(|(existing, _)| existing == &name)
            {
                *count += 1;
                *count
            } else {
                names.push((name.clone(), 1));
                1
            };
            let name = if count > 1 {
                [name, format!(" {count}").into_bytes()].concat()
            } else {
                name
            };
            let attrs = wrapper_with_aria(
                ctx,
                block,
                &classes,
                (!name.is_empty() && name != b"0").then_some(name.as_slice()),
            )?;
            wrap("nav", &attrs, &html)
        }
        Some(b"core/template-part") => {
            let Some(slug) = string(block, "slug") else {
                return Ok(Some(Vec::new()));
            };
            let slug = String::from_utf8(slug)
                .map_err(|_| ThemeError::Unsupported("non-UTF8 template part slug".into()))?;
            let theme = match string(block, "theme") {
                Some(theme) => theme,
                None => match wprs_options::get(ctx, "stylesheet", None)? {
                    Value::String(theme) => theme,
                    _ => return unsupported("non-string stylesheet"),
                },
            };
            let theme = String::from_utf8(theme)
                .map_err(|_| ThemeError::Unsupported("non-UTF8 template part theme".into()))?;
            let id = format!("{theme}//{slug}");
            if ctx.theme_state().rendering_parts.contains(&id) {
                return Ok(Some(Vec::new()));
            }
            let Some(part) = crate::template::get_published_part(ctx, &theme, &slug)? else {
                return Ok(Some(Vec::new()));
            };
            let action = if part.source == "theme" {
                "render_block_core_template_part_file"
            } else {
                "render_block_core_template_part_post"
            };
            if ctx.hooks().has(action, None, None).to_bool() {
                return unsupported(format!("template-part {action} action"));
            }
            let theme_area;
            let area = if part.source == "theme" {
                let data: serde_json::Value =
                    serde_json::from_str(crate::bundled::active(ctx)?.theme_json)
                        .expect("pinned theme.json");
                theme_area = data["templateParts"]
                    .as_array()
                    .and_then(|parts| parts.iter().find(|part| part["name"] == slug))
                    .and_then(|part| part["area"].as_str())
                    .map(str::to_owned);
                theme_area.as_deref().unwrap_or("uncategorized")
            } else {
                // WP_TEMPLATE_PART_AREA_UNCATEGORIZED without an area term.
                part.area.as_deref().unwrap_or("uncategorized")
            };
            let default_tag = match area {
                "header" => "header",
                "footer" => "footer",
                _ => "div",
            };
            if string(block, "tagName").is_some_and(|tag| !tag.is_empty() && tag != b"0")
                && ctx.hooks().has("tag_escape", None, None).to_bool()
            {
                return unsupported("template-part tag_escape filter");
            }
            let tag = string(block, "tagName")
                .filter(|tag| {
                    !tag.is_empty()
                        && tag != b"0"
                        && tag.iter().all(|byte| {
                            byte.is_ascii_lowercase()
                                || byte.is_ascii_digit()
                                || matches!(byte, b'-' | b'_' | b':')
                        })
                })
                .map(|tag| String::from_utf8_lossy(&tag).into_owned())
                .unwrap_or_else(|| default_tag.into());
            ctx.theme_state().rendering_parts.push(id);
            // Areas outside get_allowed_block_template_part_areas() fall back
            // to uncategorized.
            let area = match area {
                "header" | "footer" | "navigation-overlay" => area,
                _ => "uncategorized",
            };
            let context = format!("template_part_{area}");
            let result = content::apply_block_content_filters(
                ctx,
                part.content.as_bytes(),
                context.as_bytes(),
            );
            ctx.theme_state().rendering_parts.pop();
            wrap(
                &tag,
                &wrapper(ctx, block, b"")?,
                &content::replace(&result?, b"]]>", b"]]&gt;"),
            )
        }
        Some(b"core/search") => crate::search::render(ctx, block)?,
        Some(b"core/post-navigation-link") => crate::post_navigation::render(ctx, block)?,
        Some(b"core/image") => {
            // render_block_core_image.
            if !inner.windows(4).any(|w| w.eq_ignore_ascii_case(b"<img")) {
                return Ok(Some(Vec::new()));
            }
            let mut processor = wprs_html::tag_processor::TagProcessor::new(inner);
            let img = wprs_html::tag_processor::Query {
                tag_name: Some(b"img".to_vec()),
                class_name: None,
                match_offset: 1,
                visit_closers: false,
            };
            let src = processor
                .next_tag(Some(&img))
                .then(|| processor.get_attribute(b"src"))
                .flatten();
            match src {
                Some(wprs_html::tag_processor::Attribute::Value(v))
                    if !v.is_empty() && v != b"0" => {}
                Some(wprs_html::tag_processor::Attribute::True) => {}
                _ => return Ok(Some(Vec::new())),
            }
            // $has_id_binding: a bound id replaces a mismatched wp-image-N
            // class (preg_replace( '/wp-image-(\d+)/', "wp-image-$id" )).
            let id_binding = attribute(block, &["metadata", "bindings", "id"])
                .is_some_and(|v| !matches!(v, Value::Null));
            match attribute(block, &["id"]) {
                Some(id) if id_binding && !matches!(id, Value::Null) => {
                    let id = match id {
                        Value::Int(id) => id.to_string().into_bytes(),
                        Value::String(id) if !id.contains(&b'$') && !id.contains(&b'\\') => {
                            id.clone()
                        }
                        _ => return unsupported("non-integer bound image ids"),
                    };
                    let mut class = b"wp-image-".to_vec();
                    class.extend_from_slice(&id);
                    if let Some(wprs_html::tag_processor::Attribute::Value(classes)) =
                        processor.get_attribute(b"class")
                        && !classes.windows(class.len()).any(|w| w == class.as_slice())
                    {
                        processor.set_attribute(
                            b"class",
                            wprs_html::tag_processor::AttributeValue::Text(replace_wp_image_ids(
                                &classes, &class,
                            )),
                        );
                    }
                }
                _ => {}
            }
            // The gallery's render_block_data hook adds `data-id` to its images.
            match attribute(block, &["data-id"]) {
                None | Some(Value::Null) => {}
                Some(Value::String(id)) => {
                    processor.set_attribute(
                        b"data-id",
                        wprs_html::tag_processor::AttributeValue::Text(id.clone()),
                    );
                }
                Some(Value::Int(id)) => {
                    processor.set_attribute(
                        b"data-id",
                        wprs_html::tag_processor::AttributeValue::Text(id.to_string().into_bytes()),
                    );
                }
                Some(_) => return unsupported("non-string image data-id"),
            }
            let figcaption = wprs_html::tag_processor::Query {
                tag_name: Some(b"figcaption".to_vec()),
                class_name: None,
                match_offset: 1,
                visit_closers: false,
            };
            let mut figcaption_span: Option<(usize, usize)> = None;
            if processor.next_tag(Some(&figcaption))
                && attribute(block, &["caption"]).is_none_or(|c| !c.to_bool())
            {
                // block_core_image_extract_empty_figcaption_element: skip
                // comments; only a directly following closer is empty. The
                // span is taken from the bookmarks before the queued <img>
                // updates are applied, and is cut from the updated output as
                // image.php does.
                let opener = processor.current_token_span();
                while processor.next_token()
                    && processor.get_token_name().as_deref() == Some(b"#comment")
                {}
                if processor.get_tag().as_deref() == Some(b"FIGCAPTION")
                    && processor.is_tag_closer()
                    && let (Some((start, _)), Some((closer_start, closer_length))) =
                        (opener, processor.current_token_span())
                {
                    figcaption_span = Some((start, closer_start + closer_length - start));
                }
            }
            // block_core_image_get_lightbox_settings: the block's `lightbox`
            // attribute, else the theme's settings. The lightbox renders
            // only when enabled === true and the image is not linked.
            let linked = match attribute(block, &["linkDestination"]) {
                None | Some(Value::Null) => false,
                Some(Value::String(d)) => d != b"none",
                Some(_) => true,
            };
            match attribute(block, &["lightbox"]) {
                Some(Value::Array(settings)) => {
                    let enabled = settings.get(&wprs_php::Key::from_bytes(b"enabled".to_vec()));
                    // add_filter / remove_filter( 'render_block_core/image',
                    // 'block_core_image_render_lightbox', 15 ).
                    let lightbox = matches!(enabled, Some(Value::Bool(true))) && !linked;
                    if lightbox {
                        crate::script_modules::enqueue(ctx, "@wordpress/block-library/image/view");
                    }
                    ctx.theme_state().lightbox_filter = lightbox;
                }
                Some(Value::Null) | None => {
                    // wp_get_global_settings( array( 'lightbox' ), array(
                    // 'block_name' => 'core/image' ) ): the block-level value,
                    // else the whole settings tree, whose top-level
                    // `lightbox` is then read. A classic theme reads the
                    // 'theme' origin (core and theme supports, no user
                    // styles), where neither key carries `enabled`.
                    let enabled = if crate::classic::loaded(ctx).is_some() {
                        false
                    } else {
                        let data = crate::global_styles::data(ctx)?;
                        let settings = &data["settings"];
                        let block_level = &settings["blocks"]["core/image"]["lightbox"];
                        let lightbox = if !block_level.is_null() {
                            block_level
                        } else if !settings["lightbox"].is_null() {
                            &settings["lightbox"]
                        } else {
                            // The whole settings tree: `enabled` is a
                            // top-level setting key only in a theme that
                            // defines one.
                            &settings
                        };
                        lightbox["enabled"] == serde_json::Value::Bool(true)
                    };
                    let lightbox = enabled && !linked;
                    if lightbox {
                        crate::script_modules::enqueue(ctx, "@wordpress/block-library/image/view");
                    }
                    ctx.theme_state().lightbox_filter = lightbox;
                }
                Some(_) => return unsupported("non-array image lightbox attributes"),
            }
            let output = processor.get_updated_html();
            match figcaption_span {
                // substr( $output, 0, $start ) . substr( $output, $start + $length ).
                Some((start, length)) if length > 0 => {
                    let head = start.min(output.len());
                    let tail = (start + length).min(output.len());
                    let mut cut = output[..head].to_vec();
                    cut.extend_from_slice(&output[tail..]);
                    cut
                }
                _ => output,
            }
        }
        Some(b"core/heading") => {
            let mut processor = wprs_html::tag_processor::TagProcessor::new(inner);
            while processor.next_tag(None) {
                if processor.get_tag().is_some_and(|name| {
                    matches!(
                        name.as_slice(),
                        b"H1" | b"H2" | b"H3" | b"H4" | b"H5" | b"H6"
                    )
                }) {
                    processor.add_class(b"wp-block-heading");
                    break;
                }
            }
            processor.get_updated_html()
        }
        Some(b"core/pattern") => {
            let Some(slug) = string(block, "slug") else {
                return Ok(Some(Vec::new()));
            };
            let slug = String::from_utf8(slug)
                .map_err(|_| ThemeError::Unsupported("non-UTF8 pattern slug".into()))?;
            if slug.is_empty()
                || slug == "0"
                || ctx.theme_state().rendering_patterns.contains(&slug)
            {
                return Ok(Some(Vec::new()));
            }
            let theme = crate::bundled::active(ctx)?;
            let Some(content) = crate::patterns::registered_content(ctx, theme, &slug)? else {
                return Ok(Some(Vec::new()));
            };
            ctx.theme_state().rendering_patterns.push(slug);
            let result = wprs_blocks::render::do_blocks(ctx, content.as_bytes());
            ctx.theme_state().rendering_patterns.pop();
            let (content, _) =
                result.map_err(|error| ThemeError::Unsupported(error.to_string()))?;
            content
        }
        Some(b"core/post-title") => {
            let Some(post) = ctx.feed_state().post.clone() else {
                return Ok(Some(Vec::new()));
            };
            let mut title = content::get_the_title(ctx, &post)?;
            if title.is_empty() || title == b"0" {
                return Ok(Some(Vec::new()));
            }
            if boolean(block, "isLink", false) {
                let link = content::get_permalink(ctx, &post)?;
                let link = content::esc_url(ctx, &link)?;
                let target = escaped(
                    ctx,
                    &string(block, "linkTarget").unwrap_or_else(|| b"_self".to_vec()),
                )?;
                let rel = match string(block, "rel") {
                    Some(rel) if !rel.is_empty() && rel != b"0" => {
                        [b"rel=\"".as_slice(), &escaped(ctx, &rel)?, b"\""].concat()
                    }
                    _ => Vec::new(),
                };
                title = [
                    b"<a href=\"".as_slice(),
                    &link,
                    b"\" target=\"",
                    &target,
                    b"\" ",
                    &rel,
                    b">",
                    &title,
                    b"</a>",
                ]
                .concat();
            }
            wrap(
                &tag(block, 2),
                &wrapper(ctx, block, &align_link_class(block))?,
                &title,
            )
        }
        Some(b"core/post-date") => {
            let post = ctx.feed_state().post.clone();
            let modified = string(block, "displayType").as_deref() == Some(b"modified");
            let set = |path: &[&str]| !matches!(attribute(block, path), None | Some(Value::Null));
            let bound = set(&["metadata", "bindings", "datetime", "source"])
                && set(&["metadata", "bindings", "datetime", "args"]);
            // The legacy block (no `datetime` attribute and no binding)
            // reads core/post-data itself.
            let legacy = !set(&["datetime"]) && !bound;
            let datetime = if legacy {
                let Some(post) = &post else {
                    return Ok(Some(Vec::new()));
                };
                let field: &[u8] = if modified { b"modified" } else { b"date" };
                post_data_value(ctx, post, field)?.unwrap_or_default()
            } else {
                match attribute(block, &["datetime"]) {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::String(s)) => s.clone(),
                    Some(_) => return unsupported("non-string post-date datetime"),
                }
            };
            if datetime.is_empty() || datetime == b"0" {
                return Ok(Some(Vec::new()));
            }
            let date = crate::date::site_datetime(ctx, &String::from_utf8_lossy(&datetime))?;
            let format = string(block, "format")
                .filter(|s| !s.is_empty() && s != b"0")
                .map(|s| String::from_utf8_lossy(&s).into_owned());
            let format = match format {
                Some(format) => format,
                None => crate::date::date_format(ctx)?,
            };
            let formatted = crate::date::format(ctx, &date, &format)?;
            let mut time = [
                b"<time datetime=\"".as_slice(),
                &escaped(ctx, &datetime)?,
                b"\">",
                &escape_html(ctx, formatted.as_bytes())?,
                b"</time>",
            ]
            .concat();
            if boolean(block, "isLink", false)
                && let Some(post) = &post
            {
                let link = content::get_permalink(ctx, post)?;
                time = [
                    b"<a href=\"".as_slice(),
                    &content::esc_url(ctx, &link)?,
                    b"\">",
                    &time,
                    b"</a>",
                ]
                .concat();
            }
            let mut classes = Vec::new();
            if modified && legacy {
                classes.extend_from_slice(b"wp-block-post-date__modified-date");
            }
            let align = align_link_class(block);
            if !align.is_empty() {
                if !classes.is_empty() {
                    classes.push(b' ');
                }
                classes.extend(align);
            }
            wrap("div", &wrapper(ctx, block, &classes)?, &time)
        }
        Some(b"core/post-comments-count") => {
            // render_block_core_post_comments_count.
            let Some(post) = ctx.feed_state().post.clone() else {
                return Ok(Some(Vec::new()));
            };
            let count = match crate::comments::get_comments_number(ctx, Some(&post))? {
                Value::String(s) => s,
                Value::Int(n) => n.to_string().into_bytes(),
                _ => return unsupported("non-scalar comment count"),
            };
            wrap("div", &wrapper(ctx, block, &align_class(block))?, &count)
        }
        Some(b"core/post-comments-link") => {
            // render_block_core_post_comments_link.
            let Some(post) = ctx.feed_state().post.clone() else {
                return Ok(Some(Vec::new()));
            };
            if !crate::comments::comments_open(ctx, Some(&post))? {
                return Ok(Some(Vec::new()));
            }
            let mut classes: Vec<Vec<u8>> = Vec::new();
            if let Some(align) = string(block, "textAlign") {
                classes.push([b"has-text-align-".as_slice(), &align].concat());
            }
            if attribute(block, &["style", "elements", "link", "color", "text"]).is_some() {
                classes.push(b"has-link-color".to_vec());
            }
            let number = crate::comments::get_comments_number(ctx, Some(&post))?;
            let count = number.to_int();
            if ctx.hooks().has("get_comments_link", None, None).to_bool() {
                return unsupported("get_comments_link callbacks");
            }
            let mut link = content::get_permalink(ctx, &post)?;
            link.extend(if number.to_bool() {
                b"#comments".as_slice()
            } else {
                b"#respond"
            });
            let title = content::get_the_title(ctx, &post)?;
            let html = if count == 0 {
                [
                    b"No comments<span class=\"screen-reader-text\"> on ".as_slice(),
                    &title,
                    b"</span>",
                ]
                .concat()
            } else {
                if count.abs() >= 1000 {
                    return unsupported("number_format_i18n thousands separators");
                }
                [
                    count.to_string().as_bytes(),
                    if count == 1 {
                        b" comment".as_slice()
                    } else {
                        b" comments"
                    },
                    b"<span class=\"screen-reader-text\"> on ",
                    &title,
                    b"</span>",
                ]
                .concat()
            };
            let anchor = [
                b"<a href=".as_slice(),
                &content::esc_url(ctx, &link)?,
                b">",
                &html,
                b"</a>",
            ]
            .concat();
            wrap("div", &wrapper(ctx, block, &classes.join(&b' '))?, &anchor)
        }
        Some(b"core/loginout") => {
            // render_block_core_loginout for an anonymous visitor.
            if ctx.current_user_id() != 0 {
                return unsupported("loginout for logged-in users");
            }
            for hook in ["login_url", "loginout", "site_url"] {
                if ctx.hooks().has(hook, None, None).to_bool() {
                    return unsupported(format!("{hook} callbacks"));
                }
            }
            let Value::String(mut login) = wprs_options::get(ctx, "siteurl", None)? else {
                return unsupported("non-string siteurl");
            };
            if !login.starts_with(b"http://") {
                return unsupported("non-HTTP siteurl for the login link");
            }
            login.extend(b"/wp-login.php");
            if boolean(block, "redirectToCurrent", true) {
                let current = [
                    b"http://".as_slice(),
                    &ctx.request_host(),
                    &ctx.request_uri(),
                ]
                .concat();
                let redirect = wprs_formatting::query_arg::urlencode(&current);
                login = wprs_formatting::query_arg::add_query_arg(
                    ctx,
                    &[(b"redirect_to".to_vec(), Value::String(redirect))],
                    &login,
                )
                .map_err(|error| ThemeError::Unsupported(error.to_string()))?;
            }
            let link = [
                b"<a href=\"".as_slice(),
                &content::esc_url(ctx, &login)?,
                b"\">Log in</a>",
            ]
            .concat();
            if boolean(block, "displayLoginAsForm", false) {
                // wp_login_form( array( 'echo' => false ) ), with the block
                // theme's button classes added to the submit input.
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
                let Value::String(mut action) = wprs_options::get(ctx, "siteurl", None)? else {
                    return unsupported("non-string siteurl");
                };
                action.extend(b"/wp-login.php");
                let current = [
                    b"http://".as_slice(),
                    &ctx.request_host(),
                    &ctx.request_uri(),
                ]
                .concat();
                let form = [
                    b"<form name=\"loginform\" id=\"loginform\" action=\"".as_slice(),
                    &content::esc_url(ctx, &action)?,
                    b"\" method=\"post\"><p class=\"login-username\">\n\t\t\t\t<label for=\"user_login\">Username or Email Address</label>\n\t\t\t\t<input type=\"text\" name=\"log\" id=\"user_login\" autocomplete=\"username\" class=\"input\" value=\"\" size=\"20\" />\n\t\t\t</p><p class=\"login-password\">\n\t\t\t\t<label for=\"user_pass\">Password</label>\n\t\t\t\t<input type=\"password\" name=\"pwd\" id=\"user_pass\" autocomplete=\"current-password\" spellcheck=\"false\" class=\"input\" value=\"\" size=\"20\" />\n\t\t\t</p><p class=\"login-remember\"><label><input name=\"rememberme\" type=\"checkbox\" id=\"rememberme\" value=\"forever\" /> Remember Me</label></p><p class=\"login-submit\">\n\t\t\t\t<input type=\"submit\" name=\"wp-submit\" id=\"wp-submit\" class=\"button button-primary%BLOCK_BUTTON%\" value=\"Log In\" />\n\t\t\t\t<input type=\"hidden\" name=\"redirect_to\" value=\"",
                    &content::esc_url(ctx, &current)?,
                    b"\" />\n\t\t\t</p></form>",
                ]
                .concat();
                // wp_is_block_theme(): the submit input gets the button classes.
                let button: &[u8] = if crate::classic::loaded(ctx).is_none() {
                    b" wp-block-button__link wp-element-button"
                } else {
                    b""
                };
                let form = content::replace(&form, b"%BLOCK_BUTTON%", button);
                wrap(
                    "div",
                    &wrapper(ctx, block, b"logged-out has-login-form")?,
                    &form,
                )
            } else {
                wrap("div", &wrapper(ctx, block, b"logged-out")?, &link)
            }
        }
        Some(b"core/read-more") => {
            // render_block_core_read_more.
            let Some(post) = ctx.feed_state().post.clone() else {
                return Ok(Some(Vec::new()));
            };
            let mut title = content::get_the_title(ctx, &post)?;
            if title.is_empty() {
                title = format!("untitled post {}", post_id(&post)).into_bytes();
            }
            let justify = string(block, "justifyContent")
                .filter(|j| !j.is_empty() && j != b"0")
                .map(|j| [b"is-justified-".as_slice(), &j].concat())
                .unwrap_or_default();
            let more = match string(block, "content").filter(|c| !c.is_empty() && c != b"0") {
                Some(more) if more.iter().any(|c| b"<>&".contains(c)) => {
                    return unsupported("read-more content KSES");
                }
                Some(more) => more,
                None => b"Read more".to_vec(),
            };
            let target = string(block, "linkTarget").unwrap_or_else(|| b"_self".to_vec());
            let link = content::get_permalink(ctx, &post)?;
            [
                b"<a ".as_slice(),
                &wrapper(ctx, block, &justify)?,
                b" href=\"",
                &content::esc_url(ctx, &link)?,
                b"\" target=\"",
                &escaped(ctx, &target)?,
                b"\">",
                &more,
                b"<span class=\"screen-reader-text\">: ",
                &title,
                b"</span></a>",
            ]
            .concat()
        }
        Some(b"core/post-author-biography") => {
            // render_block_core_post_author_biography.
            let author = if let Some(post) = ctx.feed_state().post.clone() {
                Value::String(content::field(&post, "post_author")).to_int()
            } else {
                ctx.theme_state()
                    .main
                    .as_ref()
                    .and_then(|main| {
                        main.vars
                            .get(&wprs_php::Key::from_bytes(b"author".to_vec()))
                    })
                    .map_or(0, Value::to_int)
            };
            if author == 0 {
                return Ok(Some(Vec::new()));
            }
            let prefix = ctx.table_prefix();
            let bio = ctx
                .query_column(&format!("SELECT meta_value FROM {prefix}usermeta WHERE user_id = {author} AND meta_key = 'description' ORDER BY umeta_id ASC LIMIT 1"))?
                .into_iter()
                .next()
                .unwrap_or_default();
            let bio = match apply_filters(
                ctx,
                "get_the_author_description",
                Value::String(bio),
                &[Value::Int(author), Value::Int(author)],
            ) {
                Value::String(s) => s,
                _ => return unsupported("author description coercion"),
            };
            if bio.is_empty() || bio == b"0" {
                return Ok(Some(Vec::new()));
            }
            wrap("div", &wrapper(ctx, block, &align_class(block))?, &bio)
        }
        Some(b"core/post-author") => {
            // render_block_core_post_author.
            let author = if let Some(post) = ctx.feed_state().post.clone() {
                // post and page both support 'author'.
                if !matches!(
                    content::field(&post, "post_type").as_slice(),
                    b"post" | b"page"
                ) {
                    return unsupported("author support for other post types");
                }
                Value::String(content::field(&post, "post_author")).to_int()
            } else {
                ctx.theme_state()
                    .main
                    .as_ref()
                    .and_then(|main| {
                        main.vars
                            .get(&wprs_php::Key::from_bytes(b"author".to_vec()))
                    })
                    .map_or(0, Value::to_int)
            };
            if author == 0 {
                return Ok(Some(Vec::new()));
            }
            let size = attribute(block, &["avatarSize"]).map_or(48, Value::to_int);
            let show_avatar = boolean(block, "showAvatar", true);
            let avatar = if size != 0 {
                crate::comments::get_user_avatar(ctx, author, size, b"", b"")?
            } else {
                Vec::new()
            };
            if boolean(block, "isLink", false) {
                return unsupported("linked post-author name");
            }
            let prefix = ctx.table_prefix();
            let rows = ctx.query_rows(&format!(
                "SELECT display_name FROM {prefix}users WHERE ID = {author} LIMIT 1"
            ))?;
            let name = rows
                .first()
                .map(|row| content::field(row, "display_name"))
                .unwrap_or_default();
            let name = match apply_filters(
                ctx,
                "get_the_author_display_name",
                Value::String(name),
                &[Value::Int(author), Value::Int(author)],
            ) {
                Value::String(s) => s,
                _ => return unsupported("author display name coercion"),
            };
            let byline = string(block, "byline").filter(|b| !b.is_empty() && b != b"0");
            if byline
                .as_ref()
                .is_some_and(|b| b.iter().any(|c| b"<>&".contains(c)))
            {
                return unsupported("post-author byline KSES");
            }
            let mut classes: Vec<Vec<u8>> = Vec::new();
            if let Some(justify) = string(block, "itemsJustification") {
                classes.push([b"items-justified-".as_slice(), &justify].concat());
            }
            if let Some(align) = string(block, "textAlign") {
                classes.push([b"has-text-align-".as_slice(), &align].concat());
            }
            if attribute(block, &["style", "elements", "link", "color", "text"]).is_some() {
                classes.push(b"has-link-color".to_vec());
            }
            let mut html = b"<div class=\"wp-block-post-author__content\">".to_vec();
            if let Some(byline) = byline {
                html.extend(b"<p class=\"wp-block-post-author__byline\">");
                html.extend(byline);
                html.extend(b"</p>");
            }
            html.extend(b"<p class=\"wp-block-post-author__name\">");
            html.extend(name);
            html.extend(b"</p>");
            if boolean(block, "showBio", false) {
                let prefix = ctx.table_prefix();
                let bio = ctx
                    .query_column(&format!("SELECT meta_value FROM {prefix}usermeta WHERE user_id = {author} AND meta_key = 'description' ORDER BY umeta_id ASC LIMIT 1"))?
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                let bio = match apply_filters(
                    ctx,
                    "get_the_author_user_description",
                    Value::String(bio),
                    &[Value::Int(author), Value::Int(author)],
                ) {
                    Value::String(s) => s,
                    _ => return unsupported("author description coercion"),
                };
                html.extend(b"<p class=\"wp-block-post-author__bio\">");
                html.extend(bio);
                html.extend(b"</p>");
            }
            html.extend(b"</div>");
            let mut out = if show_avatar {
                [
                    b"<div class=\"wp-block-post-author__avatar\">".as_slice(),
                    &avatar,
                    b"</div>",
                ]
                .concat()
            } else {
                Vec::new()
            };
            out.extend(html);
            wrap("div", &wrapper(ctx, block, &classes.join(&b' '))?, &out)
        }
        Some(b"core/post-author-name") => {
            let author = if let Some(post) = ctx.feed_state().post.clone() {
                if !matches!(
                    content::field(&post, "post_type").as_slice(),
                    b"post" | b"page"
                ) {
                    return unsupported("author support for other post types");
                }
                Value::String(content::field(&post, "post_author")).to_int()
            } else {
                ctx.theme_state()
                    .main
                    .as_ref()
                    .and_then(|main| {
                        main.vars
                            .get(&wprs_php::Key::from_bytes(b"author".to_vec()))
                    })
                    .map_or(0, Value::to_int)
            };
            if author == 0 {
                return Ok(Some(Vec::new()));
            }
            let prefix = ctx.table_prefix();
            let names = ctx.query_column(&format!(
                "SELECT display_name FROM {prefix}users WHERE ID = {author} LIMIT 1"
            ))?;
            let name = names.first().cloned().unwrap_or_default();
            let mut name = match apply_filters(
                ctx,
                "get_the_author_display_name",
                Value::String(name),
                &[Value::Int(author), Value::Int(author)],
            ) {
                Value::String(s) => s,
                _ => return unsupported("author display name coercion"),
            };
            if boolean(block, "isLink", false) {
                let url = wprs_feeds::permalinks::get_author_posts_url(ctx, author, b"")?;
                let target = string(block, "linkTarget").unwrap_or_else(|| b"_self".to_vec());
                name = [
                    b"<a href=\"".as_slice(),
                    &content::esc_url(ctx, &url)?,
                    b"\" target=\"",
                    &escaped(ctx, &target)?,
                    b"\" class=\"wp-block-post-author-name__link\">",
                    &name,
                    b"</a>",
                ]
                .concat();
            }
            wrap(
                "div",
                &wrapper(ctx, block, &align_link_class(block))?,
                &name,
            )
        }
        Some(b"core/post-featured-image") => {
            let Some(post) = ctx.feed_state().post.clone() else {
                return Ok(Some(Vec::new()));
            };
            if boolean(block, "useFirstImageFromPost", false) {
                return unsupported("featured image fallback to post content");
            }
            let id = post_id(&post);
            let prefix = ctx.table_prefix();
            let metadata = ctx.query_column(&format!("SELECT meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = '_thumbnail_id' ORDER BY meta_id ASC LIMIT 1"))?;
            let id = metadata
                .first()
                .map_or(0, |value| Value::String(value.clone()).to_int());
            let id = apply_filters(
                ctx,
                "post_thumbnail_id",
                Value::Int(id),
                &[content::post_value(&post)],
            )
            .to_int();
            // Without a thumbnail get_the_post_thumbnail() is '' and the block
            // renders nothing, whatever its size and overlay attributes.
            if id == 0 && !ctx.hooks().has("post_thumbnail_html", None, None).to_bool() {
                return Ok(Some(Vec::new()));
            }
            // render_block_core_post_featured_image.
            let border = featured_image_border_attributes(ctx, block)?;
            let overlay = featured_image_overlay_markup(ctx, block)?;
            let size = string(block, "sizeSlug").unwrap_or_else(|| b"post-thumbnail".to_vec());
            let is_link = boolean(block, "isLink", false);
            let mut attr: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            if !border.classnames.is_empty() {
                attr.push((b"class".to_vec(), border.classnames.clone()));
            }
            if is_link {
                let title = content::get_the_title(ctx, &post)?;
                let title = wprs_php::tags::strip_tags(&title);
                let title = wprs_formatting::protocols::trim(&title).to_vec();
                let alt = if title.is_empty() || title == b"0" {
                    format!("Untitled post {}", post_id(&post)).into_bytes()
                } else {
                    title
                };
                attr.push((b"alt".to_vec(), alt));
            }
            let mut style = Vec::new();
            // esc_attr( safecss_filter_attr( "$property:$value" ) ) . ';'.
            let declaration =
                |ctx: &mut C, property: &[u8], value: &Value| -> Result<Vec<u8>, ThemeError> {
                    let value = match value {
                        Value::String(s) => s.clone(),
                        Value::Int(n) => n.to_string().into_bytes(),
                        _ => return unsupported("non-string featured image dimensions"),
                    };
                    let css =
                        crate::style_engine::safecss(ctx, &[property, b":", &value].concat())?;
                    Ok([escaped(ctx, &css)?, b";".to_vec()].concat())
                };
            let present = |name: &str| {
                attribute(block, &[name])
                    .filter(|v| {
                        !matches!(v, Value::Null) && !matches!(v, Value::String(s) if s.is_empty())
                    })
                    .cloned()
            };
            if let Some(ratio) = attribute(block, &["aspectRatio"]).filter(|v| v.to_bool()) {
                if !matches!(ratio, Value::String(r) if r == b"auto") {
                    let ratio = ratio.clone();
                    style.extend(declaration(ctx, b"aspect-ratio", &ratio)?);
                }
                style.extend(b"width:100%;");
            }
            let (width, height) = (present("width"), present("height"));
            if let Some(height) = &height {
                style.extend(declaration(ctx, b"height", height)?);
            } else if width.is_some() {
                style.extend(b"height:auto;");
            }
            if let Some(width) = &width {
                style.extend(declaration(ctx, b"width", width)?);
            }
            let scale = attribute(block, &["scale"])
                .cloned()
                .unwrap_or_else(|| Value::String(b"cover".to_vec()));
            if scale.to_bool() {
                style.extend(declaration(ctx, b"object-fit", &scale)?);
            }
            if let Some(shadow) = attribute(block, &["style", "shadow"]).filter(|v| v.to_bool()) {
                let mut group = wprs_php::PhpArray::new();
                group.insert(
                    wprs_php::Key::from_bytes(b"shadow".to_vec()),
                    shadow.clone(),
                );
                let shadow =
                    crate::style_engine::get_styles(ctx, &Value::Array(group), None, false, false)?;
                style.extend(shadow.css);
            }
            // $attr['style'] = empty( $attr['style'] ) ? $extra : $attr['style'] . $extra.
            let style = [border.css.clone(), style].concat();
            if !style.is_empty() {
                attr.push((b"style".to_vec(), style));
            }
            let image = crate::attachment::get_the_post_thumbnail(ctx, id, &size, &attr)?;
            if image.is_empty() {
                // The source returns no wrapper or asset for a missing image.
                return Ok(Some(Vec::new()));
            }
            let image = if is_link {
                let target = string(block, "linkTarget").unwrap_or_else(|| b"_self".to_vec());
                let rel = string(block, "rel").unwrap_or_default();
                let rel = if rel.is_empty() || rel == b"0" {
                    Vec::new()
                } else {
                    [b"rel=\"".as_slice(), &escaped(ctx, &rel)?, b"\""].concat()
                };
                let link = content::get_permalink(ctx, &post)?;
                [
                    b"<a href=\"".as_slice(),
                    &content::esc_url(ctx, &link)?,
                    b"\" target=\"",
                    &escaped(ctx, &target)?,
                    b"\" ",
                    &rel,
                    b">",
                    &image,
                    &overlay,
                    b"</a>",
                ]
                .concat()
            } else {
                [image, overlay].concat()
            };
            wrap("figure", &wrapper(ctx, block, b"")?, &image)
        }
        Some(b"core/site-title") => {
            let mut title = match wprs_options::get(ctx, "blogname", None)? {
                Value::String(s) => s,
                _ => return unsupported("non-string blogname"),
            };
            title = match apply_filters(
                ctx,
                "bloginfo",
                Value::String(title),
                &[Value::String(b"name".to_vec())],
            ) {
                Value::String(s) => s,
                _ => return unsupported("non-string bloginfo name"),
            };
            if title.iter().all(|b| b" \t\n\r\0\x0b".contains(b)) {
                return Ok(Some(Vec::new()));
            }
            title = escape_html(ctx, &title)?;
            if boolean(block, "isLink", true) {
                let home = content::home_url(ctx, b"")?;
                let home = content::esc_url(ctx, &home)?;
                // ! is_paged() && ( is_front_page() || is_home() &&
                // (int) get_option( 'page_for_posts' ) !== get_queried_object_id() ).
                let current = match ctx.theme_state().main.clone() {
                    Some(main) if !main.flags.is_paged => {
                        let (queried, queried_id) =
                            wprs_query::wp_query::get_queried_object(ctx, &main)?;
                        crate::page::is_front_page(ctx, &main, &queried)?
                            || (main.flags.is_home
                                && wprs_options::get(ctx, "page_for_posts", None)?.to_int()
                                    != queried_id)
                    }
                    _ => false,
                };
                let aria = if current {
                    b" aria-current=\"page\"".as_slice()
                } else {
                    b""
                };
                let target = string(block, "linkTarget")
                    .filter(|s| !s.is_empty() && s != b"0")
                    .unwrap_or_else(|| b"_self".to_vec());
                let target = escaped(ctx, &target)?;
                title = [
                    b"<a href=\"".as_slice(),
                    &home,
                    b"\" target=\"",
                    &target,
                    b"\" rel=\"home\"",
                    aria,
                    b">",
                    &title,
                    b"</a>",
                ]
                .concat();
            }
            wrap(
                &tag(block, 1),
                &wrapper(ctx, block, &align_link_class(block))?,
                &title,
            )
        }
        Some(b"core/site-tagline") => {
            let tagline = match wprs_options::get(ctx, "blogdescription", None)? {
                Value::String(s) => s,
                _ => return unsupported("non-string blogdescription"),
            };
            let tagline = match apply_filters(
                ctx,
                "bloginfo",
                Value::String(tagline),
                &[Value::String(b"description".to_vec())],
            ) {
                Value::String(s) => s,
                _ => return unsupported("non-string bloginfo description"),
            };
            if tagline.is_empty() || tagline == b"0" {
                return Ok(Some(Vec::new()));
            }
            wrap(
                &tag(block, 0),
                &wrapper(ctx, block, &align_class(block))?,
                &tagline,
            )
        }
        Some(b"core/post-content") => {
            let Some(post) = ctx.feed_state().post.clone() else {
                return Ok(Some(Vec::new()));
            };
            let id = post_id(&post);
            if ctx.theme_state().rendering_content.contains(&id) {
                return Ok(Some(Vec::new()));
            }
            ctx.theme_state().rendering_content.push(id);
            let result = (|| {
                let mut raw = content::get_the_content(ctx, &post)?;
                // has_block( 'core/nextpage' ) on the global post.
                if content::has_block(b"core/nextpage", &content::field(&post, "post_content")) {
                    raw.extend(content::wp_link_pages(ctx, &post)?);
                }
                let raw = content::replace(&raw, b"]]>", b"]]&gt;");
                content::the_content(ctx, &raw)
            })();
            ctx.theme_state().rendering_content.pop();
            let content = result?;
            if content.is_empty() || content == b"0" {
                return Ok(Some(Vec::new()));
            }
            let name = string(block, "tagName")
                .map(|s| String::from_utf8_lossy(&s).to_ascii_lowercase())
                .filter(|s| matches!(s.as_str(), "div" | "main" | "section" | "article"))
                .unwrap_or_else(|| "div".into());
            wrap(&name, &wrapper(ctx, block, b"entry-content")?, &content)
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}

/// post-featured-image.php::get_block_core_post_featured_image_border_attributes,
/// as the style engine's ( css, classnames ).
fn featured_image_border_attributes<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
) -> Result<crate::style_engine::Styles, ThemeError> {
    use wprs_php::{Key, PhpArray};
    let key = |name: &str| Key::from_bytes(name.as_bytes().to_vec());
    // isset() and ?? treat a null value as missing.
    let set = |path: &[&str]| {
        attribute(block, path)
            .filter(|v| !matches!(v, Value::Null))
            .cloned()
    };
    let mut border = PhpArray::new();
    for name in ["radius", "style", "width"] {
        if let Some(value) = set(&["style", "border", name]) {
            border.insert(key(name), value);
        }
    }
    // prepare_attributes_for_render drops a borderColor that is not a string.
    let preset = match attribute(block, &["borderColor"]) {
        Some(Value::String(slug)) => Some(Value::String(
            [b"var:preset|color|".as_slice(), slug].concat(),
        )),
        _ => None,
    };
    border.insert(
        key("color"),
        preset.unwrap_or_else(|| set(&["style", "border", "color"]).unwrap_or(Value::Null)),
    );
    for side in ["top", "right", "bottom", "left"] {
        let mut values = PhpArray::new();
        for name in ["color", "style", "width"] {
            values.insert(
                key(name),
                set(&["style", "border", side, name]).unwrap_or(Value::Null),
            );
        }
        border.insert(key(side), Value::Array(values));
    }
    let mut styles = PhpArray::new();
    styles.insert(key("border"), Value::Array(border));
    crate::style_engine::get_styles(ctx, &Value::Array(styles), None, false, false)
}

/// post-featured-image.php::get_block_core_post_featured_image_overlay_element_markup.
fn featured_image_overlay_markup<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
) -> Result<Vec<u8>, ThemeError> {
    // prepare_attributes_for_render drops values failing the registered
    // schema: dimRatio is a number, the others strings.
    let truthy = |name: &str| {
        attribute(block, &[name])
            .filter(|v| v.to_bool())
            .filter(|v| match name {
                // rest_validate_value_from_schema: is_numeric(); the value is kept as is.
                "dimRatio" => v.numeric_value().is_some(),
                _ => matches!(v, Value::String(_)),
            })
            .cloned()
    };
    let Some(dim) = truthy("dimRatio") else {
        return Ok(Vec::new());
    };
    let (gradient, custom_gradient) = (truthy("gradient"), truthy("customGradient"));
    let (overlay, custom_overlay) = (truthy("overlayColor"), truthy("customOverlayColor"));
    let text = crate::style_engine::php_string;
    let mut classes: Vec<Vec<u8>> = vec![b"wp-block-post-featured-image__overlay".to_vec()];
    let mut styles: Vec<Vec<u8>> = Vec::new();
    let border = featured_image_border_attributes(ctx, block)?;
    if !border.classnames.is_empty() {
        classes.push(border.classnames);
    }
    if !border.css.is_empty() {
        styles.push(border.css);
    }
    classes.push(b"has-background-dim".to_vec());
    classes.push([b"has-background-dim-".as_slice(), &text(&dim)?].concat());
    if let Some(color) = &overlay {
        classes.push([b"has-".as_slice(), &text(color)?, b"-background-color"].concat());
    }
    if gradient.is_some() || custom_gradient.is_some() {
        classes.push(b"has-background-gradient".to_vec());
    }
    if let Some(gradient) = &gradient {
        classes.push(
            [
                b"has-".as_slice(),
                &text(gradient)?,
                b"-gradient-background",
            ]
            .concat(),
        );
    }
    if let Some(gradient) = &custom_gradient {
        styles.push([b"background-image: ".as_slice(), &text(gradient)?, b";"].concat());
    }
    if let Some(color) = &custom_overlay {
        styles.push([b"background-color: ".as_slice(), &text(color)?, b";"].concat());
    }
    let class = escaped(ctx, &classes.join(&b' '))?;
    let style = crate::style_engine::safecss(ctx, &styles.join(&b' '))?;
    let style = escaped(ctx, &style)?;
    Ok([
        b"<span class=\"".as_slice(),
        &class,
        b"\" style=\"",
        &style,
        b"\" aria-hidden=\"true\"></span>",
    ]
    .concat())
}

/// fetch_feed( $url ) for an uncached feed on another host while
/// WP_HTTP_BLOCK_EXTERNAL is set: WP_SimplePie_File gets
/// WP_Http::block_request()'s error, SimplePie reports it, and
/// render_block_core_rss prints it. A cached feed (the feed_ site transient
/// for md5( $url ), which PHP reads and expires) refuses; a feed_mod_ row
/// alone is never read on this path.
fn rss_blocked_fetch<C: ThemeContext>(ctx: &mut C, url: &[u8]) -> Result<Vec<u8>, ThemeError> {
    let Ok(text) = std::str::from_utf8(url) else {
        return unsupported("non-UTF-8 RSS feed URL");
    };
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    let Some(rest) = rest else {
        return unsupported("RSS feed URLs SimplePie would normalise");
    };
    if text
        .bytes()
        .any(|c| c <= b' ' || b"\"'<>\\`{}|^".contains(&c) || c >= 0x7f)
    {
        return unsupported("RSS feed URLs SimplePie would normalise");
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let site = crate::page::site_url(ctx, "")?;
    let site_host = String::from_utf8_lossy(&site)
        .split("://")
        .nth(1)
        .and_then(|r| r.split(['/', '?', '#']).next())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if host.is_empty() || host.to_ascii_lowercase() == site_host {
        return unsupported("RSS feeds on this site's host (not blocked)");
    }
    if !ctx.block_external_http() {
        return unsupported("RSS block feeds without WP_HTTP_BLOCK_EXTERNAL (outbound HTTP)");
    }
    for hook in [
        "wp_feed_options",
        "wp_feed_cache_transient_lifetime",
        "pre_http_request",
        "http_request_args",
        "block_local_requests",
        "http_request_host_is_external",
        "http_api_debug",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported("fetch_feed or WP_Http callbacks");
        }
    }
    let hash = wprs_php::functions::md5_hex(url);
    let prefix = ctx.table_prefix();
    let cached = ctx.query_column(&format!(
        "SELECT COUNT(*) FROM {prefix}options WHERE option_name = '_site_transient_feed_{hash}'"
    ))?;
    if cached
        .first()
        .is_some_and(|n| Value::String(n.clone()).to_int() != 0)
    {
        return unsupported("RSS block feeds with a SimplePie cache");
    }
    let message =
        format!("WP HTTP Error: User has blocked requests through HTTP to the URL: {text}.");
    let message = escape_html(ctx, message.as_bytes())?;
    Ok([
        b"<div class=\"components-placeholder\"><div class=\"notice notice-error\"><strong>RSS Error:</strong> ".as_slice(),
        &message,
        b"</div></div>",
    ]
    .concat())
}

/// preg_replace( '/wp-image-(\d+)/', $replacement, $subject ): every
/// `wp-image-` followed by ASCII digits, left to right.
fn replace_wp_image_ids(subject: &[u8], replacement: &[u8]) -> Vec<u8> {
    const PREFIX: &[u8] = b"wp-image-";
    let mut out = Vec::with_capacity(subject.len());
    let mut at = 0;
    while at < subject.len() {
        if subject[at..].starts_with(PREFIX) {
            let digits = subject[at + PREFIX.len()..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
            if digits > 0 {
                out.extend_from_slice(replacement);
                at += PREFIX.len() + digits;
                continue;
            }
        }
        out.push(subject[at]);
        at += 1;
    }
    out
}
