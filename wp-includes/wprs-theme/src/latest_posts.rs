use crate::blocks::{attribute, boolean, escaped, string, wrap, wrapper};
use crate::{ThemeContext, ThemeError};
use std::sync::Arc;
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_hooks::{Callback, apply_filters};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::wp_query::{WpQuery, post_id};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn scalar(value: &Value) -> Result<Vec<u8>, ThemeError> {
    match value {
        Value::String(value) => Ok(value.clone()),
        Value::Int(value) => Ok(value.to_string().into_bytes()),
        Value::Bool(true) => Ok(b"1".to_vec()),
        Value::Bool(false) | Value::Null => Ok(Vec::new()),
        Value::Float(value) if value.fract() == 0.0 && value.abs() < 1e15 => {
            Ok((*value as i64).to_string().into_bytes())
        }
        _ => Err(ThemeError::Unsupported(
            "latest-posts string coercion".into(),
        )),
    }
}

pub(crate) fn render<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    let locale = wprs_options::get(ctx, "WPLANG", None)?;
    if locale.to_bool() && locale != Value::String(b"en_US".to_vec()) {
        return Err(ThemeError::Unsupported(
            "localized latest-posts labels".into(),
        ));
    }
    for hook in ["loop_start", "the_post", "loop_end"] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return Err(ThemeError::Unsupported(format!("{hook} callbacks")));
        }
    }
    let mut args = PhpArray::new();
    for (name, value) in [
        (
            "posts_per_page",
            attribute(block, &["postsToShow"])
                .cloned()
                .unwrap_or(Value::Int(5)),
        ),
        ("post_status", Value::String(b"publish".to_vec())),
        (
            "order",
            Value::String(string(block, "order").unwrap_or_else(|| b"desc".to_vec())),
        ),
        (
            "orderby",
            Value::String(string(block, "orderBy").unwrap_or_else(|| b"date".to_vec())),
        ),
        ("ignore_sticky_posts", Value::Bool(true)),
        ("no_found_rows", Value::Bool(true)),
    ] {
        args.insert(key(name), value);
    }
    if let Some(categories) = attribute(block, &["categories"]).filter(|value| value.to_bool()) {
        let Value::Array(categories) = categories else {
            return Err(ThemeError::Unsupported(
                "latest-posts category migration must run before rendering".into(),
            ));
        };
        let mut ids = PhpArray::new();
        for (_, category) in categories.iter() {
            if let Value::Array(category) = category
                && let Some(id) = category.get(&key("id"))
            {
                ids.insert(Key::Int(ids.len() as i64), id.clone());
            }
        }
        args.insert(key("category__in"), Value::Array(ids));
    }
    if let Some(author) =
        attribute(block, &["selectedAuthor"]).filter(|value| !matches!(value, Value::Null))
    {
        args.insert(key("author"), author.clone());
    }
    ctx.theme_state().latest_posts_excerpt_length =
        attribute(block, &["excerptLength"]).map_or(55, Value::to_int);
    ctx.hooks().add(
        "excerpt_length",
        "block_core_latest_posts_get_excerpt_length",
        20,
        Callback {
            function: Arc::new(|ctx: &mut C, _: &[Value]| {
                Value::Int(ctx.theme_state().latest_posts_excerpt_length)
            }),
            accepted_args: 1,
        },
    );
    let saved_post = ctx.feed_state().post.clone();
    let saved_postdata = ctx.feed_state().postdata.clone();
    let result = (|| {
        let mut query = WpQuery::default();
        query.query(ctx, args)?;
        wprs_feeds::terms::prime_post_terms(ctx, &query.posts)?;
        let mut items = Vec::new();
        for post in &query.posts {
            ctx.feed_state().post = Some(post.clone());
            content::setup_postdata(ctx, &query, post);
            let link = content::get_permalink(ctx, post)?;
            let link = content::esc_url(ctx, &link)?;
            let mut title = content::get_the_title(ctx, post)?;
            if title.is_empty() || title == b"0" {
                title = b"(no title)".to_vec();
            }
            items.extend(b"<li>");
            if boolean(block, "displayFeaturedImage", false) {
                let id = post_id(post);
                let prefix = ctx.table_prefix();
                let thumbnail = ctx.query_column(&format!("SELECT meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = '_thumbnail_id' ORDER BY meta_id ASC LIMIT 1"))?.first().map_or(0, |value| Value::String(value.clone()).to_int());
                let thumbnail = apply_filters(
                    ctx,
                    "post_thumbnail_id",
                    Value::Int(thumbnail),
                    &[content::post_value(post)],
                )
                .to_int();
                if ctx.hooks().has("has_post_thumbnail", None, None).to_bool() {
                    return Err(ThemeError::Unsupported(
                        "has_post_thumbnail callbacks".into(),
                    ));
                }
                if thumbnail != 0 {
                    let mut style = Vec::new();
                    for (name, css) in [
                        ("featuredImageSizeWidth", "max-width"),
                        ("featuredImageSizeHeight", "max-height"),
                    ] {
                        if let Some(value) =
                            attribute(block, &[name]).filter(|value| !matches!(value, Value::Null))
                        {
                            style.extend(css.as_bytes());
                            style.push(b':');
                            style.extend(scalar(value)?);
                            style.extend(b"px;");
                        }
                    }
                    let style = escaped(ctx, &style)?;
                    let size = string(block, "featuredImageSizeSlug")
                        .unwrap_or_else(|| b"thumbnail".to_vec());
                    let mut image = crate::attachment::get_the_post_thumbnail(
                        ctx,
                        thumbnail,
                        &size,
                        &[(b"style".to_vec(), style)],
                    )?;
                    if boolean(block, "addLinkToFeaturedImage", false) {
                        image = [
                            b"<a href=\"".as_slice(),
                            &content::esc_url(ctx, &link)?,
                            b"\" aria-label=\"",
                            &escaped(ctx, &title)?,
                            b"\">",
                            &image,
                            b"</a>",
                        ]
                        .concat();
                    }
                    let mut classes = b"wp-block-latest-posts__featured-image".to_vec();
                    if let Some(align) = string(block, "featuredImageAlign") {
                        classes.extend(b" align");
                        classes.extend(align);
                    }
                    items.extend(
                        [
                            b"<div class=\"".as_slice(),
                            &escaped(ctx, &classes)?,
                            b"\">",
                            &image,
                            b"</div>",
                        ]
                        .concat(),
                    );
                }
            }
            items.extend(
                [
                    b"<a class=\"wp-block-latest-posts__post-title\" href=\"".as_slice(),
                    &content::esc_url(ctx, &link)?,
                    b"\">",
                    &title,
                    b"</a>",
                ]
                .concat(),
            );
            if boolean(block, "displayAuthor", false) {
                let author = Value::String(content::field(post, "post_author")).to_int();
                let prefix = ctx.table_prefix();
                let name = ctx
                    .query_column(&format!(
                        "SELECT display_name FROM {prefix}users WHERE ID = {author} LIMIT 1"
                    ))?
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                let name = scalar(&apply_filters(
                    ctx,
                    "get_the_author_display_name",
                    Value::String(name),
                    &[Value::Int(author), Value::Int(author)],
                ))?;
                if !name.is_empty() && name != b"0" {
                    items.extend(
                        [
                            b"<div class=\"wp-block-latest-posts__post-author\">by ".as_slice(),
                            &name,
                            b"</div>",
                        ]
                        .concat(),
                    );
                }
            }
            if boolean(block, "displayPostDate", false) {
                let date = crate::date::post_datetime(ctx, &content::field(post, "post_date"))?;
                let iso = crate::date::format(ctx, &date, "c")?;
                let format = crate::date::date_format(ctx)?;
                let formatted = crate::date::format(ctx, &date, &format)?;
                let iso = scalar(&apply_filters(
                    ctx,
                    "get_the_date",
                    Value::String(iso.into_bytes()),
                    &[Value::String(b"c".to_vec()), content::post_value(post)],
                ))?;
                let formatted = scalar(&apply_filters(
                    ctx,
                    "get_the_date",
                    Value::String(formatted.into_bytes()),
                    &[Value::String(Vec::new()), content::post_value(post)],
                ))?;
                items.extend(
                    [
                        b"<time datetime=\"".as_slice(),
                        &escaped(ctx, &iso)?,
                        b"\" class=\"wp-block-latest-posts__post-date\">",
                        &formatted,
                        b"</time>",
                    ]
                    .concat(),
                );
            }
            if boolean(block, "displayPostContent", false) {
                let mode =
                    string(block, "displayPostContentRadio").unwrap_or_else(|| b"excerpt".to_vec());
                if mode == b"excerpt" {
                    let mut excerpt = content::get_the_excerpt(ctx, post)?;
                    if excerpt.ends_with(b" [&hellip;]") {
                        let length = ctx.theme_state().latest_posts_excerpt_length;
                        let filtered =
                            apply_filters(ctx, "excerpt_length", Value::Int(length), &[]).to_int();
                        if filtered <= ctx.theme_state().latest_posts_excerpt_length {
                            excerpt.truncate(excerpt.len() - 11);
                            let escaped_title = wprs_formatting::escaping::esc_html(ctx, &title)
                                .map_err(|error| {
                                    ThemeError::Unsupported(format!(
                                        "latest-posts title: {error:?}"
                                    ))
                                })?;
                            excerpt.extend(["… <a class=\"wp-block-latest-posts__read-more\" href=\"".as_bytes(), &content::esc_url(ctx, &link)?, b"\" rel=\"noopener\">Read more<span class=\"screen-reader-text\">: ", &scalar(&escaped_title)?, b"</span></a>"].concat());
                        }
                    }
                    if content::post_password_required(ctx, post) {
                        excerpt = b"This content is password protected.".to_vec();
                    }
                    items.extend(
                        [
                            b"<div class=\"wp-block-latest-posts__post-excerpt\">".as_slice(),
                            &excerpt,
                            b"</div>",
                        ]
                        .concat(),
                    );
                } else if mode == b"full_post" {
                    let id = post_id(post);
                    let rendered = if content::post_password_required(ctx, post) {
                        b"This content is password protected.".to_vec()
                    } else if ctx.theme_state().rendering_latest_posts.contains(&id) {
                        Vec::new()
                    } else {
                        ctx.theme_state().rendering_latest_posts.push(id);
                        let rendered = content::apply_block_content_filters(
                            ctx,
                            &content::field(post, "post_content"),
                            b"latest-posts",
                        );
                        ctx.theme_state().rendering_latest_posts.pop();
                        rendered?
                    };
                    items.extend(
                        [
                            b"<div class=\"wp-block-latest-posts__post-full-content\">".as_slice(),
                            &content::replace(&rendered, b"]]>", b"]]&gt;"),
                            b"</div>",
                        ]
                        .concat(),
                    );
                }
            }
            items.extend(b"</li>\n");
        }
        Ok::<_, ThemeError>(items)
    })();
    ctx.feed_state().post = saved_post.clone();
    if let Some(post) = saved_post {
        if let Some(main) = ctx.feed_state().wp_query.clone() {
            content::setup_postdata(ctx, &main, &post);
        } else {
            ctx.feed_state().postdata = saved_postdata;
        }
    }
    ctx.hooks().remove(
        "excerpt_length",
        "block_core_latest_posts_get_excerpt_length",
        20,
    );
    let items = result?;
    let grid = match string(block, "postLayout") {
        Some(layout) => layout == b"grid",
        None => false,
    };
    let grid = match attribute(block, &["layout", "type"]) {
        Some(Value::String(layout)) => layout == b"grid",
        _ => grid,
    };
    let mut classes = b"wp-block-latest-posts__list".to_vec();
    if grid {
        classes.extend(b" is-grid");
        if let Some(columns) = attribute(block, &["layout", "columnCount"])
            .filter(|value| !matches!(value, Value::Null))
            .or_else(|| attribute(block, &["columns"]))
            .filter(|value| value.to_bool())
        {
            let name = [b"columns-".as_slice(), &scalar(columns)?].concat();
            let name = wprs_formatting::slug::sanitize_title::<C, std::convert::Infallible>(
                ctx, &name, b"",
            )
            .map_err(|error| ThemeError::Unsupported(format!("latest-posts columns: {error:?}")))?;
            classes.push(b' ');
            classes.extend(name);
            if attribute(block, &["layout", "minimumColumnWidth"]).is_some_and(Value::to_bool) {
                classes.extend(b" has-native-responsive-grid");
            }
        }
    }
    if boolean(block, "displayPostDate", false) {
        classes.extend(b" has-dates");
    }
    if boolean(block, "displayAuthor", false) {
        classes.extend(b" has-author");
    }
    if attribute(block, &["style", "elements", "link", "color", "text"]).is_some() {
        classes.extend(b" has-link-color");
    }
    Ok(wrap("ul", &wrapper(ctx, block, &classes)?, &items))
}
