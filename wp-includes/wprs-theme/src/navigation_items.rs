//! Pinned home-link, navigation-submenu and social-link render callbacks.
use crate::blocks::{attribute, boolean, escaped, string, wrap, wrapper};
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_php::{Key, Value};

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}
fn context<C: ThemeContext>(ctx: &mut C, name: &str) -> Option<Value> {
    ctx.render_state()
        .context
        .get(&Key::from_bytes(name.as_bytes().to_vec()))
        .cloned()
}
fn plain(input: &[u8]) -> Result<&[u8], ThemeError> {
    if input.iter().any(|b| b"<&\\\0".contains(b)) {
        return unsupported("navigation item post KSES");
    }
    Ok(input)
}
fn default_locale<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let locale = wprs_options::get(ctx, "WPLANG", None)?;
    if locale.to_bool() && locale != Value::String(b"en_US".to_vec()) {
        return unsupported("localized navigation item labels");
    }
    for hook in ["gettext", "gettext_with_context", "locale"] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported("translated navigation item callbacks");
        }
    }
    Ok(())
}
fn no_colors<C: ThemeContext>(ctx: &mut C, names: &[&str]) -> Result<(), ThemeError> {
    for name in names {
        if context(ctx, name).is_some() {
            return unsupported("navigation item inherited colors");
        }
    }
    Ok(())
}
pub fn home<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    default_locale(ctx)?;
    no_colors(ctx, &["textColor", "backgroundColor", "style"])?;
    let main = ctx
        .theme_state()
        .main
        .clone()
        .or_else(|| ctx.feed_state().wp_query.as_deref().cloned())
        .unwrap_or_default();
    let (_, queried) = wprs_query::wp_query::get_queried_object(ctx, &main)?;
    let show = wprs_options::get(ctx, "show_on_front", None)?;
    let front = wprs_options::get(ctx, "page_on_front", None)?.to_int();
    let posts = wprs_options::get(ctx, "page_for_posts", None)?.to_int();
    let active = (show == Value::String(b"posts".to_vec()) && main.flags.is_home)
        || (show == Value::String(b"page".to_vec())
            && main.flags.is_page
            && front != 0
            && front == queried)
        || (main.flags.is_home && posts != queried);
    let label = string(block, "label")
        .filter(|s| !s.is_empty() && s != b"0")
        .unwrap_or_else(|| b"Home".to_vec());
    let description = string(block, "description").unwrap_or_default();
    let mut body = plain(&label)?.to_vec();
    if !description.is_empty() && description != b"0" {
        body.extend(
            [
                b"<span class=\"wp-block-navigation-item__description\">".as_slice(),
                plain(&description)?,
                b"</span>",
            ]
            .concat(),
        );
    }
    let classes = if active {
        b"wp-block-navigation-item current-menu-item".as_slice()
    } else {
        b"wp-block-navigation-item"
    };
    let attrs = wrapper(ctx, block, classes)?;
    let home = content::home_url(ctx, b"")?;
    Ok([
        b"<li ".as_slice(),
        &attrs,
        b"><a class=\"wp-block-home-link__content wp-block-navigation-item__content\" href=\"",
        &content::esc_url(ctx, &home)?,
        b"\" rel=\"home\" ",
        if boolean(block, "opensInNewTab", false) {
            b" target=\"_blank\""
        } else {
            b""
        },
        if active {
            b" aria-current=\"page\""
        } else {
            b""
        },
        b">",
        &body,
        b"</a></li>",
    ]
    .concat())
}
pub fn submenu<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    _inner: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    default_locale(ctx)?;
    if attribute(block, &["id"]).is_some_and(Value::to_bool) {
        return unsupported("navigation submenu entity visibility");
    }
    no_colors(
        ctx,
        &[
            "overlayTextColor",
            "overlayBackgroundColor",
            "customOverlayTextColor",
            "customOverlayBackgroundColor",
        ],
    )?;
    let Some(label) = string(block, "label").filter(|s| !s.is_empty() && s != b"0") else {
        return Ok(Vec::new());
    };
    plain(&label)?;
    if context(ctx, "openSubmenusOnClick").is_some_and(|v| v.to_bool())
        || context(ctx, "submenuVisibility").is_some_and(|v| v != Value::String(b"hover".to_vec()))
    {
        return unsupported("non-hover navigation submenu visibility");
    }
    let show = context(ctx, "showSubmenuIcon").is_some_and(|v| v.to_bool());
    // The callback re-renders its inner blocks and discards inter-block text,
    // just like the parent navigation callback.
    let mut inner = Vec::new();
    for child in &block.inner_blocks {
        inner.extend(
            wprs_blocks::render::render(ctx, child)
                .map_err(|e| ThemeError::Unsupported(e.to_string()))?,
        );
    }
    let trimmed = wprs_php::functions::trim_default(&inner);
    let has_children = !trimmed.is_empty() && trimmed != b"0";
    let mut classes = b"wp-block-navigation-item".to_vec();
    if has_children {
        classes.extend(b" has-child");
    }
    if show {
        classes.extend(b" open-on-hover-click");
    }
    let attrs = wrapper(ctx, block, &classes)?;
    let mut html = [
        b"<li ".as_slice(),
        &attrs,
        b"><a class=\"wp-block-navigation-item__content\"",
    ]
    .concat();
    if let Some(url) = string(block, "url").filter(|s| !s.is_empty() && s != b"0") {
        html.extend([b" href=\"".as_slice(), &content::esc_url(ctx, &url)?, b"\""].concat());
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
    if let Some(description) = string(block, "description").filter(|s| !s.is_empty() && s != b"0") {
        html.extend(
            [
                b"<span class=\"wp-block-navigation-item__description\">".as_slice(),
                plain(&description)?,
                b"</span>",
            ]
            .concat(),
        );
    }
    html.extend(b"</a>");
    if has_children {
        if show {
            let aria = [label.as_slice(), b" submenu"].concat();
            html.extend([b"<button aria-label=\"".as_slice(), &escaped(ctx,&aria)?, b"\" class=\"wp-block-navigation__submenu-icon wp-block-navigation-submenu__toggle\" aria-expanded=\"false\">", crate::navigation::SUBMENU_ICON, b"</button>"].concat());
        }
        if inner
            .windows(b"current-menu-item".len())
            .any(|s| s == b"current-menu-item")
        {
            let mut tags = wprs_html::tag_processor::TagProcessor::new(html.as_slice());
            if tags.next_tag(None) {
                tags.add_class(b"current-menu-ancestor");
            }
            html = tags.get_updated_html();
        }
        let attrs = wrapper(ctx, block, b"wp-block-navigation__submenu-container")?;
        html.extend(wrap("ul", &attrs, &inner));
    }
    html.extend(b"</li>");
    Ok(html)
}
pub fn social<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    default_locale(ctx)?;
    no_colors(
        ctx,
        &[
            "iconColor",
            "iconColorValue",
            "iconBackgroundColor",
            "iconBackgroundColorValue",
        ],
    )?;
    let Some(mut url) = string(block, "url").filter(|s| !s.is_empty() && s != b"0") else {
        return Ok(Vec::new());
    };
    // Bare email addresses need antispambot's randomized encoding.
    if url.contains(&b'@') && !url.contains(&b':') {
        return unsupported("bare social email antispambot");
    }
    let scheme = url.iter().position(|b| *b == b':').is_some_and(|i| {
        i > 0
            && url[0].is_ascii_alphabetic()
            && url[..i]
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(b))
    });
    if !scheme && !url.starts_with(b"//") && !url.starts_with(b"#") {
        url = [b"https://".as_slice(), &url].concat();
    }
    if ctx
        .hooks()
        .has("block_core_social_link_get_services", None, None)
        .to_bool()
    {
        return unsupported("custom social service callbacks");
    }
    static SERVICES: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    let services = SERVICES.get_or_init(|| {
        serde_json::from_str(include_str!("social_services.json")).expect("pinned social services")
    });
    let service = string(block, "service").unwrap_or_else(|| b"Icon".to_vec());
    let service_name = std::str::from_utf8(&service)
        .map_err(|_| ThemeError::Unsupported("non-UTF8 social service".into()))?;
    let data = services.get(service_name).unwrap_or(&services["share"]);
    let label = string(block, "label").unwrap_or_default();
    let label = wprs_php::functions::trim_default(&label);
    let label = if label.is_empty() || label == b"0" {
        data["name"].as_str().unwrap().as_bytes()
    } else {
        label
    };
    let label = match wprs_formatting::escaping::esc_html(ctx, label)
        .map_err(|e| ThemeError::Unsupported(format!("social label escaping: {e:?}")))?
    {
        Value::String(s) => s,
        _ => return unsupported("social label filter coercion"),
    };
    let classes = [b"wp-social-link wp-social-link-".as_slice(), &service, b" "].concat();
    let attrs = wrapper(ctx, block, &classes)?;
    let rel = string(block, "rel").unwrap_or_default();
    let open = context(ctx, "openInNewTab").is_some_and(|v| v.to_bool());
    let show = context(ctx, "showLabels").is_some_and(|v| v.to_bool());
    let mut html = [
        b"<li ".as_slice(),
        &attrs,
        b"><a href=\"",
        &content::esc_url(ctx, &url)?,
        b"\" class=\"wp-block-social-link-anchor\"",
    ]
    .concat();
    let rel = if open {
        [rel, b" noopener nofollow".to_vec()].concat()
    } else {
        rel
    };
    html.extend(b">");
    html.extend(data["icon"].as_str().unwrap().as_bytes());
    html.extend(
        [
            b"<span class=\"wp-block-social-link-label".as_slice(),
            if show { b"" } else { b" screen-reader-text" },
            b"\">",
            &label,
            b"</span></a></li>",
        ]
        .concat(),
    );
    let mut tags = wprs_html::tag_processor::TagProcessor::new(html);
    while tags.next_tag(None) {
        if tags.get_tag().as_deref() == Some(b"A") {
            if open || !rel.is_empty() {
                tags.set_attribute(
                    b"rel",
                    wprs_html::tag_processor::AttributeValue::Text(
                        wprs_php::functions::trim_default(&rel).to_vec(),
                    ),
                );
            }
            if open {
                tags.set_attribute(
                    b"target",
                    wprs_html::tag_processor::AttributeValue::Text(b"_blank".to_vec()),
                );
            }
            break;
        }
    }
    Ok(tags.get_updated_html())
}
