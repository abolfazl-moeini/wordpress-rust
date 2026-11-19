//! The theme's template files. Static markup is written as the PHP files
//! have it; `<?php ... ?>` blocks become calls.
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::classic::{
    Templates, conditional, echo, general, head, html::raw, menus, mods, post, tags, widgets,
};
use wprs_theme::{ThemeContext, ThemeError, html};

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

pub fn register<C: ThemeContext + 'static>(templates: &mut Templates<C>) {
    templates
        .add("header", header::<C>)
        .add("footer", footer::<C>)
        .add("404", not_found::<C>)
        .add("searchform", searchform::<C>)
        .add("template-parts/header/site-header", site_header::<C>)
        .add("template-parts/header/site-branding", site_branding::<C>)
        .add("template-parts/header/site-nav", site_nav::<C>)
        .add("template-parts/footer/footer-widgets", footer_widgets::<C>);
    templates
        .add("index", index::<C>)
        .add("template-parts/content/content", content::<C>)
        .add(
            "template-parts/content/content-excerpt",
            content_excerpt::<C>,
        )
        .add("template-parts/content/content-none", content_none::<C>)
        .add("template-parts/header/excerpt-header", excerpt_header::<C>)
        .add("template-parts/excerpt/excerpt", excerpt::<C>)
        .add(
            "template-parts/excerpt/excerpt-aside",
            excerpt_full_content::<C>,
        )
        .add(
            "template-parts/excerpt/excerpt-status",
            excerpt_full_content::<C>,
        )
        .add("template-parts/excerpt/excerpt-audio", excerpt_audio::<C>)
        .add("template-parts/excerpt/excerpt-video", excerpt_video::<C>)
        .add("template-parts/excerpt/excerpt-chat", excerpt_chat::<C>)
        .add(
            "template-parts/excerpt/excerpt-gallery",
            excerpt_gallery::<C>,
        )
        .add("template-parts/excerpt/excerpt-image", excerpt_image::<C>)
        .add("template-parts/excerpt/excerpt-link", excerpt_link::<C>)
        .add("template-parts/excerpt/excerpt-quote", excerpt_quote::<C>);
    templates
        .add("search", search::<C>)
        .add("archive", archive::<C>);
    for name in ["single", "page", "image", "comments"] {
        templates.add(name, not_ported::<C>);
    }
}

/// Template files whose port has not landed yet.
fn not_ported<C: ThemeContext>(_: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    unsupported("Twenty Twenty-One templates not ported yet")
}

fn no_args() -> PhpArray {
    PhpArray::new()
}

/// twentytwentyone_the_html_classes().
fn the_html_classes<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let classes = wprs_hooks::apply_filters(
        ctx,
        "twentytwentyone_html_classes",
        Value::String(Vec::new()),
        &[],
    );
    wprs_theme::classic::take_hook_error(ctx)?;
    if !classes.to_bool() {
        return Ok(());
    }
    let Value::String(classes) = classes else {
        return unsupported("non-string twentytwentyone_html_classes results");
    };
    let classes = general::esc_attr(ctx, &classes)?;
    html!(ctx, "class=\"" { raw(classes) } "\"");
    Ok(())
}

/// `true === get_theme_mod( 'display_title_and_tagline', true )`.
fn show_title<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    Ok(
        mods::get_theme_mod(ctx, "display_title_and_tagline", Value::Bool(true))?
            == Value::Bool(true),
    )
}

/// header.php.
fn header<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    echo(ctx, "<!doctype html>\n<html ");
    general::language_attributes(ctx)?;
    echo(ctx, " ");
    the_html_classes(ctx)?;
    echo(ctx, ">\n<head>\n\t<meta charset=\"");
    general::bloginfo(ctx, "charset")?;
    echo(
        ctx,
        "\" />\n\t<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\" />\n\t",
    );
    head::wp_head(ctx)?;
    echo(ctx, "</head>\n\n<body ");
    general::body_class(ctx)?;
    echo(ctx, ">\n");
    head::wp_body_open(ctx)?;
    echo(
        ctx,
        "<div id=\"page\" class=\"site\">\n\t<a class=\"skip-link screen-reader-text\" href=\"#content\">\n\t\tSkip to content\t</a>\n\n\t",
    );
    tags::get_template_part(ctx, "template-parts/header/site-header", None, &no_args())?;
    echo(
        ctx,
        "\n\t<div id=\"content\" class=\"site-content\">\n\t\t<div id=\"primary\" class=\"content-area\">\n\t\t\t<main id=\"main\" class=\"site-main\">\n",
    );
    Ok(())
}

/// footer.php.
fn footer<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    echo(
        ctx,
        "\t\t\t</main><!-- #main -->\n\t\t</div><!-- #primary -->\n\t</div><!-- #content -->\n\n\t",
    );
    tags::get_template_part(
        ctx,
        "template-parts/footer/footer-widgets",
        None,
        &no_args(),
    )?;
    echo(
        ctx,
        "\n\t<footer id=\"colophon\" class=\"site-footer\">\n\n\t\t",
    );
    if menus::has_nav_menu(ctx, "footer")? {
        return unsupported("the Twenty Twenty-One footer menu");
    }
    echo(
        ctx,
        "<div class=\"site-info\">\n\t\t\t<div class=\"site-name\">\n\t\t\t\t",
    );
    if mods::has_custom_logo(ctx)? {
        return unsupported("custom logos");
    }
    let name = general::get_bloginfo_raw(ctx, "name")?;
    if !name.is_empty()
        && mods::get_theme_mod(ctx, "display_title_and_tagline", Value::Bool(true))?.to_bool()
    {
        if conditional::is_front_page(ctx)? && !conditional::is_paged(ctx)? {
            general::bloginfo(ctx, "name")?;
        } else {
            let home = general::home_url(ctx, "/")?;
            let home = general::esc_url(ctx, &home)?;
            echo(ctx, [b"<a href=\"".as_slice(), &home, b"\">"].concat());
            general::bloginfo(ctx, "name")?;
            echo(ctx, "</a>");
        }
    }
    echo(ctx, "\t\t\t</div><!-- .site-name -->\n\n\t\t\t");
    general::the_privacy_policy_link(ctx, "<div class=\"privacy-policy\">", "</div>")?;
    echo(
        ctx,
        "\n\t\t\t<div class=\"powered-by\">\n\t\t\t\tProudly powered by <a href=\"https://wordpress.org/\">WordPress</a>.\t\t\t</div><!-- .powered-by -->\n\n\t\t</div><!-- .site-info -->\n\t</footer><!-- #colophon -->\n\n</div><!-- #page -->\n\n",
    );
    head::wp_footer(ctx)?;
    echo(ctx, "\n</body>\n</html>\n");
    Ok(())
}

/// 404.php.
fn not_found<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &no_args())?;
    echo(
        ctx,
        "\n\t<header class=\"page-header alignwide\">\n\t\t<h1 class=\"page-title\">Nothing here</h1>\n\t</header><!-- .page-header -->\n\n\t<div class=\"error-404 not-found default-max-width\">\n\t\t<div class=\"page-content\">\n\t\t\t<p>It looks like nothing was found at this location. Maybe try a search?</p>\n\t\t\t",
    );
    general::get_search_form(ctx, PhpArray::new())?;
    echo(
        ctx,
        "\t\t</div><!-- .page-content -->\n\t</div><!-- .error-404 -->\n\n",
    );
    tags::get_footer(ctx, None, &no_args())?;
    Ok(())
}

/// searchform.php.
fn searchform<C: ThemeContext + 'static>(ctx: &mut C, args: &PhpArray) -> Result<(), ThemeError> {
    let unique_id = general::wp_unique_id(ctx, "search-form-");
    let aria_label = match args.get(&Key::from_bytes(b"aria_label".to_vec())) {
        Some(Value::String(label)) if !label.is_empty() && label != b"0" => {
            let label = general::esc_attr(ctx, label)?;
            [b"aria-label=\"".as_slice(), &label, b"\""].concat()
        }
        _ => Vec::new(),
    };
    let home = general::home_url(ctx, "/")?;
    let action = general::esc_url(ctx, &home)?;
    let query = general::get_search_query(ctx, true)?;
    let id = general::esc_attr(ctx, unique_id.as_bytes())?;
    html!(ctx,
        "<form role=\"search\" " { raw(aria_label) } " method=\"get\" class=\"search-form\" action=\"" { raw(action) } "\">\n"
        "\t<label for=\"" { raw(&id) } "\">Search&hellip;</label>\n"
        "\t<input type=\"search\" id=\"" { raw(&id) } "\" class=\"search-field\" value=\"" { raw(query) } "\" name=\"s\" />\n"
        "\t<input type=\"submit\" class=\"search-submit\" value=\"Search\" />\n"
        "</form>\n"
    );
    Ok(())
}

/// template-parts/header/site-header.php.
fn site_header<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    let mut wrapper_classes = String::from("site-header");
    if mods::has_custom_logo(ctx)? {
        wrapper_classes.push_str(" has-logo");
    }
    if show_title(ctx)? {
        wrapper_classes.push_str(" has-title-and-tagline");
    }
    if menus::has_nav_menu(ctx, "primary")? {
        wrapper_classes.push_str(" has-menu");
    }
    let wrapper_classes = general::esc_attr(ctx, wrapper_classes.as_bytes())?;
    html!(ctx, "\n<header id=\"masthead\" class=\"" { raw(wrapper_classes) } "\">\n\n\t");
    tags::get_template_part(ctx, "template-parts/header/site-branding", None, &no_args())?;
    echo(ctx, "\t");
    tags::get_template_part(ctx, "template-parts/header/site-nav", None, &no_args())?;
    echo(ctx, "\n</header><!-- #masthead -->\n");
    Ok(())
}

/// template-parts/header/site-branding.php.
fn site_branding<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    let blog_info = general::get_bloginfo_raw(ctx, "name")?;
    let description = general::get_bloginfo(ctx, "description")?;
    let show_title = show_title(ctx)?;
    let header_class = if show_title {
        "site-title"
    } else {
        "screen-reader-text"
    };
    let header_class = general::esc_attr(ctx, header_class.as_bytes())?;
    if mods::has_custom_logo(ctx)? {
        return unsupported("custom logos");
    }
    echo(ctx, "\n\n<div class=\"site-branding\">\n\n\t");
    if !blog_info.is_empty() {
        let front = conditional::is_front_page(ctx)?;
        let paged = conditional::is_paged(ctx)?;
        if front && !paged {
            html!(ctx, "<h1 class=\"" { raw(&header_class) } "\">" { blog_info.as_slice() } "</h1>");
        } else {
            let home = general::home_url(ctx, "/")?;
            let home = general::esc_url(ctx, &home)?;
            if front && !conditional::is_home(ctx)? {
                html!(ctx,
                    "<h1 class=\"" { raw(&header_class) } "\"><a href=\"" { raw(home) } "\" rel=\"home\">" { blog_info.as_slice() } "</a></h1>"
                );
            } else {
                html!(ctx,
                    "<p class=\"" { raw(&header_class) } "\"><a href=\"" { raw(home) } "\" rel=\"home\">" { blog_info.as_slice() } "</a></p>"
                );
            }
        }
    }
    echo(ctx, "\n\t\n\t");
    if !description.is_empty() && show_title {
        html!(ctx, "<p class=\"site-description\">\n\t\t\t" { raw(description) } "\t\t</p>\n\t");
    }
    echo(ctx, "</div><!-- .site-branding -->\n");
    Ok(())
}

/// template-parts/header/site-nav.php.
fn site_nav<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    echo(ctx, "\n");
    if menus::has_nav_menu(ctx, "primary")? {
        return unsupported("the Twenty Twenty-One primary menu");
    }
    Ok(())
}

/// template-parts/footer/footer-widgets.php.
fn footer_widgets<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    if widgets::is_active_sidebar(ctx, "sidebar-1")? {
        echo(ctx, "\n\t<aside class=\"widget-area\">\n\t\t");
        widgets::dynamic_sidebar(ctx, "sidebar-1")?;
        echo(ctx, "\t</aside><!-- .widget-area -->\n\n\t");
    }
    Ok(())
}

/// index.php.
fn index<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &no_args())?;
    if conditional::is_home(ctx)? && !conditional::is_front_page(ctx)? {
        let title = general::single_post_title(ctx)?;
        if !title.is_empty() && title != b"0" {
            echo(
                ctx,
                [
                    b"\n\t<header class=\"page-header alignwide\">\n\t\t<h1 class=\"page-title\">"
                        .as_slice(),
                    &title,
                    b"</h1>\n\t</header><!-- .page-header -->\n",
                ]
                .concat(),
            );
        }
    }
    echo(ctx, "\n");
    let had_posts = post::each_post(ctx, |ctx| {
        let display = mods::get_theme_mod(
            ctx,
            "display_excerpt_or_full_post",
            Value::String(b"excerpt".to_vec()),
        )?;
        let name = match display {
            Value::String(s) => String::from_utf8_lossy(&s).into_owned(),
            Value::Bool(false) | Value::Null => String::new(),
            _ => return unsupported("non-string display_excerpt_or_full_post theme mod"),
        };
        tags::get_template_part(
            ctx,
            "template-parts/content/content",
            Some(&name),
            &no_args(),
        )?;
        Ok(())
    })?;
    if had_posts {
        crate::template_tags::the_posts_navigation(ctx)?;
    } else {
        tags::get_template_part(ctx, "template-parts/content/content-none", None, &no_args())?;
    }
    tags::get_footer(ctx, None, &no_args())?;
    Ok(())
}

fn post_format_name<C: ThemeContext>(ctx: &mut C) -> Result<Option<String>, ThemeError> {
    Ok(post::get_post_format(ctx)?.map(|f| String::from_utf8_lossy(&f).into_owned()))
}

fn article_open<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let id = post::get_the_id(ctx)?;
    echo(ctx, format!("\n<article id=\"post-{id}\" "));
    post::post_class(ctx)?;
    echo(ctx, ">\n");
    Ok(())
}

/// template-parts/content/content-excerpt.php.
fn content_excerpt<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    article_open(ctx)?;
    echo(ctx, "\n\t");
    let format = post_format_name(ctx)?;
    tags::get_template_part(
        ctx,
        "template-parts/header/excerpt-header",
        format.as_deref(),
        &no_args(),
    )?;
    echo(ctx, "\n\t<div class=\"entry-content\">\n\t\t");
    tags::get_template_part(
        ctx,
        "template-parts/excerpt/excerpt",
        format.as_deref(),
        &no_args(),
    )?;
    echo(
        ctx,
        "\t</div><!-- .entry-content -->\n\n\t<footer class=\"entry-footer default-max-width\">\n\t\t",
    );
    crate::template_tags::entry_meta_footer(ctx)?;
    echo(
        ctx,
        "\t</footer><!-- .entry-footer -->\n</article><!-- #post-${ID} -->\n",
    );
    Ok(())
}

/// template-parts/content/content.php.
fn content<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    article_open(ctx)?;
    echo(ctx, "\t<header class=\"entry-header\">\n\t\t");
    if conditional::is_singular(ctx)? {
        post::the_title(
            ctx,
            b"<h1 class=\"entry-title default-max-width\">",
            b"</h1>",
        )?;
    } else {
        let link = post::get_permalink(ctx)?;
        let link = general::esc_url(ctx, &link)?;
        let before = [
            b"<h2 class=\"entry-title default-max-width\"><a href=\"".as_slice(),
            &link,
            b"\">",
        ]
        .concat();
        post::the_title(ctx, &before, b"</a></h2>")?;
    }
    echo(ctx, "\n\t\t");
    crate::template_tags::post_thumbnail(ctx)?;
    echo(
        ctx,
        "\t</header><!-- .entry-header -->\n\n\t<div class=\"entry-content\">\n\t\t",
    );
    let more = crate::template_tags::continue_reading_text(ctx)?;
    post::the_content(ctx, Some(&more))?;
    post::wp_link_pages(
        ctx,
        &[
            (
                "before",
                Value::String(b"<nav class=\"page-links\" aria-label=\"Page\">".to_vec()),
            ),
            ("after", Value::String(b"</nav>".to_vec())),
            ("pagelink", Value::String(b"Page %".to_vec())),
        ],
    )?;
    echo(
        ctx,
        "\t</div><!-- .entry-content -->\n\n\t<footer class=\"entry-footer default-max-width\">\n\t\t",
    );
    crate::template_tags::entry_meta_footer(ctx)?;
    let id = post::get_the_id(ctx)?;
    echo(
        ctx,
        format!("\t</footer><!-- .entry-footer -->\n</article><!-- #post-{id} -->\n"),
    );
    Ok(())
}

/// template-parts/header/excerpt-header.php.
fn excerpt_header<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    if matches!(
        post::get_post_format(ctx)?.as_deref(),
        Some(b"aside" | b"status")
    ) {
        return Ok(());
    }
    echo(ctx, "\n<header class=\"entry-header\">\n\t");
    let link = post::get_permalink(ctx)?;
    let link = general::esc_url(ctx, &link)?;
    let before = [
        b"<h2 class=\"entry-title default-max-width\"><a href=\"".as_slice(),
        &link,
        b"\">",
    ]
    .concat();
    post::the_title(ctx, &before, b"</a></h2>")?;
    crate::template_tags::post_thumbnail(ctx)?;
    echo(ctx, "</header><!-- .entry-header -->\n");
    Ok(())
}

/// template-parts/excerpt/excerpt.php.
fn excerpt<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    post::the_excerpt(ctx)
}

/// excerpt-aside.php and excerpt-status.php.
fn excerpt_full_content<C: ThemeContext + 'static>(
    ctx: &mut C,
    _: &PhpArray,
) -> Result<(), ThemeError> {
    post::the_content(ctx, None)
}

/// twenty_twenty_one_print_first_instance_of_block( $block_name, $content, $instances ).
fn print_first_instance<C: ThemeContext>(
    ctx: &mut C,
    block_name: &str,
    content: Option<Vec<u8>>,
    instances: usize,
) -> Result<bool, ThemeError> {
    let content = match content.filter(|c| !c.is_empty() && c.as_slice() != b"0") {
        Some(content) => content,
        None => post::get_the_content(ctx, None)?,
    };
    let html = match block_name.strip_suffix('*') {
        Some(prefix) => post::first_blocks(
            ctx,
            &content,
            |name| name.starts_with(prefix.as_bytes()),
            instances,
        )?,
        None => post::first_blocks(
            ctx,
            &content,
            |name| name == block_name.as_bytes(),
            instances,
        )?,
    };
    if html.is_empty() {
        return Ok(false);
    }
    post::echo_the_content_filter(ctx, &html)?;
    Ok(true)
}

fn has_block(name: &str, content: &[u8]) -> bool {
    wprs_feeds_has_block(name.as_bytes(), content)
}

fn wprs_feeds_has_block(name: &[u8], content: &[u8]) -> bool {
    wprs_theme::classic::post::has_block(name, content)
}

fn media_excerpt<C: ThemeContext>(ctx: &mut C, media: &str) -> Result<(), ThemeError> {
    let content = post::get_the_content(ctx, None)?;
    if has_block(media, &content) {
        print_first_instance(ctx, media, Some(content), 1)?;
    } else if has_block("core/embed", &content) {
        print_first_instance(ctx, "core/embed", Some(content), 1)?;
    } else {
        print_first_instance(ctx, "core-embed/*", Some(content), 1)?;
    }
    post::the_excerpt(ctx)
}

/// excerpt-audio.php.
fn excerpt_audio<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    media_excerpt(ctx, "core/audio")
}

/// excerpt-video.php.
fn excerpt_video<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    media_excerpt(ctx, "core/video")
}

/// excerpt-chat.php.
fn excerpt_chat<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    let content = post::get_the_content(ctx, None)?;
    if has_block("core/paragraph", &content) {
        let content = post::get_the_content(ctx, None)?;
        print_first_instance(ctx, "core/paragraph", Some(content), 2)?;
        Ok(())
    } else {
        post::the_excerpt(ctx)
    }
}

/// excerpt-gallery.php.
fn excerpt_gallery<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    let content = post::get_the_content(ctx, None)?;
    if has_block("core/gallery", &content) {
        let content = post::get_the_content(ctx, None)?;
        print_first_instance(ctx, "core/gallery", Some(content), 1)?;
    }
    post::the_excerpt(ctx)
}

/// excerpt-image.php.
fn excerpt_image<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    if !crate::template_tags::can_show_post_thumbnail(ctx)? {
        let content = post::get_the_content(ctx, None)?;
        if has_block("core/image", &content) {
            let content = post::get_the_content(ctx, None)?;
            print_first_instance(ctx, "core/image", Some(content), 1)?;
        }
    }
    post::the_excerpt(ctx)
}

/// excerpt-link.php.
fn excerpt_link<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    let content = post::get_the_content(ctx, None)?;
    if has_block("core/paragraph", &content) {
        let content = post::get_the_content(ctx, None)?;
        print_first_instance(ctx, "core/paragraph", Some(content), 1)?;
        Ok(())
    } else {
        post::the_content(ctx, None)
    }
}

/// excerpt-quote.php.
fn excerpt_quote<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    let content = post::get_the_content(ctx, None)?;
    if has_block("core/quote", &content) {
        print_first_instance(ctx, "core/quote", Some(content), 1)?;
        Ok(())
    } else if has_block("core/pullquote", &content) {
        print_first_instance(ctx, "core/pullquote", Some(content), 1)?;
        Ok(())
    } else {
        post::the_excerpt(ctx)
    }
}

/// template-parts/content/content-none.php.
fn content_none<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    echo(
        ctx,
        "\n<section class=\"no-results not-found\">\n\t<header class=\"page-header alignwide\">\n\t\t",
    );
    let search = conditional::is_search(ctx)?;
    if search {
        let query = general::get_search_query(ctx, false)?;
        let query = general::esc_html(ctx, &query)?;
        echo(
            ctx,
            [b"\n\t\t\t<h1 class=\"page-title\">\n\t\t\t\tResults for \"<span class=\"page-description search-term\">".as_slice(), &query, b"</span>\"\t\t\t</h1>\n\n\t\t"].concat(),
        );
    } else {
        echo(
            ctx,
            "\n\t\t\t<h1 class=\"page-title\">Nothing here</h1>\n\n\t\t",
        );
    }
    echo(
        ctx,
        "\t</header><!-- .page-header -->\n\n\t<div class=\"page-content default-max-width\">\n\n\t\t",
    );
    if conditional::is_home(ctx)? && ctx.theme_can("publish_posts", &[])? {
        return unsupported("the first-post prompt for users who can publish");
    } else if search {
        echo(
            ctx,
            "\n\t\t\t<p>Sorry, but nothing matched your search terms. Please try again with some different keywords.</p>\n\t\t\t",
        );
        general::get_search_form(ctx, PhpArray::new())?;
    } else {
        echo(
            ctx,
            "\n\t\t\t<p>It seems we can&rsquo;t find what you&rsquo;re looking for. Perhaps searching can help.</p>\n\t\t\t",
        );
        general::get_search_form(ctx, PhpArray::new())?;
    }
    echo(
        ctx,
        "\t</div><!-- .page-content -->\n</section><!-- .no-results -->\n",
    );
    Ok(())
}

fn display_name<C: ThemeContext>(ctx: &mut C) -> Result<String, ThemeError> {
    let display = mods::get_theme_mod(
        ctx,
        "display_excerpt_or_full_post",
        Value::String(b"excerpt".to_vec()),
    )?;
    match display {
        Value::String(s) => Ok(String::from_utf8_lossy(&s).into_owned()),
        Value::Bool(false) | Value::Null => Ok(String::new()),
        _ => unsupported("non-string display_excerpt_or_full_post theme mod"),
    }
}

/// search.php.
fn search<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &no_args())?;
    if post::have_posts(ctx)? {
        let query = general::get_search_query(ctx, false)?;
        let query = general::esc_html(ctx, &query)?;
        let found = conditional::main_query(ctx)?.found_posts;
        let count = if found == 1 {
            format!("We found {found} result for your search.")
        } else {
            format!("We found {found} results for your search.")
        };
        let count = general::esc_html(ctx, count.as_bytes())?;
        echo(
            ctx,
            [
                b"\t<header class=\"page-header alignwide\">\n\t\t<h1 class=\"page-title\">\n\t\t\tResults for \"<span class=\"page-description search-term\">".as_slice(),
                &query,
                b"</span>\"\t\t</h1>\n\t</header><!-- .page-header -->\n\n\t<div class=\"search-result-count default-max-width\">\n\t\t",
                &count,
                b"\t</div><!-- .search-result-count -->\n\t",
            ]
            .concat(),
        );
        post::each_post(ctx, |ctx| {
            let format = post_format_name(ctx)?;
            tags::get_template_part(
                ctx,
                "template-parts/content/content-excerpt",
                format.as_deref(),
                &no_args(),
            )?;
            Ok(())
        })?;
        crate::template_tags::the_posts_navigation(ctx)?;
    } else {
        tags::get_template_part(ctx, "template-parts/content/content-none", None, &no_args())?;
    }
    tags::get_footer(ctx, None, &no_args())?;
    Ok(())
}

/// archive.php.
fn archive<C: ThemeContext + 'static>(ctx: &mut C, _: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &no_args())?;
    let description = general::get_the_archive_description(ctx)?;
    echo(ctx, "\n");
    if post::have_posts(ctx)? {
        echo(ctx, "\n\t<header class=\"page-header alignwide\">\n\t\t");
        general::the_archive_title(ctx, b"<h1 class=\"page-title\">", b"</h1>")?;
        echo(ctx, "\t\t");
        if !description.is_empty() && description != b"0" {
            let html = general::wpautop(&description)?;
            let html = general::wp_kses_post(ctx, &html)?;
            echo(
                ctx,
                [
                    b"\t\t\t<div class=\"archive-description\">".as_slice(),
                    &html,
                    b"</div>\n\t\t",
                ]
                .concat(),
            );
        }
        echo(ctx, "\t</header><!-- .page-header -->\n\n\t");
        post::each_post(ctx, |ctx| {
            let name = display_name(ctx)?;
            tags::get_template_part(
                ctx,
                "template-parts/content/content",
                Some(&name),
                &no_args(),
            )?;
            Ok(())
        })?;
        echo(ctx, "\n\t");
        crate::template_tags::the_posts_navigation(ctx)?;
        echo(ctx, "\n");
    } else {
        echo(ctx, "\t");
        tags::get_template_part(ctx, "template-parts/content/content-none", None, &no_args())?;
    }
    echo(ctx, "\n");
    tags::get_footer(ctx, None, &no_args())?;
    Ok(())
}
