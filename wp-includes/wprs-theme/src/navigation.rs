//! Navigation page-list fallback and default responsive overlay markup.
use crate::blocks::{attribute, boolean, escaped, string, wrap, wrapper, wrapper_with_aria};
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_hooks::apply_filters;
use wprs_html::tag_processor::{Attribute, TagProcessor};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::wp_query::{WpQuery, post_id};

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

pub fn page_list<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    if attribute(block, &["parentPageID"]).is_some_and(Value::to_bool) {
        return unsupported("page-list parent subtree");
    }
    let mut args = PhpArray::new();
    for (name, value) in [
        ("post_type", Value::String(b"page".to_vec())),
        ("post_status", Value::String(b"publish".to_vec())),
        ("posts_per_page", Value::Int(-1)),
        ("orderby", Value::String(b"menu_order title".to_vec())),
        ("order", Value::String(b"ASC".to_vec())),
        ("no_found_rows", Value::Bool(true)),
    ] {
        args.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    }
    let mut query = WpQuery::default();
    query.query(ctx, args)?;
    if query.posts.is_empty() {
        return Ok(Vec::new());
    }
    if query
        .posts
        .iter()
        .any(|post| content::field(post, "post_parent") != b"0")
    {
        return unsupported("hierarchical page-list children");
    }
    let main = ctx.theme_state().main.clone().unwrap_or_default();
    // get_queried_object_id().
    let (_, active_id) = wprs_query::wp_query::get_queried_object(ctx, &main)?;
    let front_page = wprs_options::get(ctx, "page_on_front", None)?.to_int();
    let inside_navigation = ctx.theme_state().inside_navigation > 0;
    let mut html = Vec::new();
    for post in &query.posts {
        let id = post_id(post);
        let active = id == active_id;
        let mut classes = b"wp-block-pages-list__item".to_vec();
        if active {
            classes.extend(b" current-menu-item");
        }
        if inside_navigation {
            classes.extend(b" wp-block-navigation-item open-on-hover-click");
        }
        if id == front_page {
            classes.extend(b" menu-item-home");
        }
        let mut title = content::field(post, "post_title");
        if title.is_empty() || title == b"0" {
            title = b"(no title)".to_vec();
        }
        if title.iter().any(|byte| b"<&\\\0".contains(byte)) {
            return unsupported("page-list title post KSES");
        }
        let link = content::get_permalink(ctx, post)?;
        let link = content::esc_url(ctx, &link)?;
        html.extend(
            [
                b"<li class=\"".as_slice(),
                &escaped(ctx, &classes)?,
                b"\"><a class=\"wp-block-pages-list__item__link",
                if inside_navigation {
                    b" wp-block-navigation-item__content"
                } else {
                    b""
                },
                b"\" href=\"",
                &link,
                b"\"",
                if active {
                    b" aria-current=\"page\""
                } else {
                    b""
                },
                b">",
                &title,
                b"</a></li>",
            ]
            .concat(),
        );
    }
    Ok(wrap("ul", &wrapper(ctx, block, b"")?, &html))
}

pub fn responsive<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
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
        "overlay",
        "customOverlayTextColor",
        "customOverlayBackgroundColor",
    ] {
        if attribute(block, &[property]).is_some_and(Value::to_bool) {
            return unsupported("custom responsive navigation attributes");
        }
    }
    if !block.inner_blocks.is_empty() {
        return unsupported("responsive navigation custom children");
    }
    if !boolean(block, "showSubmenuIcon", true)
        || string(block, "submenuVisibility").is_some_and(|value| value != b"hover")
        || attribute(block, &["openSubmenusOnClick"]).is_some()
    {
        return unsupported("responsive navigation submenu visibility");
    }
    let mut args = PhpArray::new();
    for (name, value) in [
        ("post_type", Value::String(b"wp_navigation".to_vec())),
        ("post_status", Value::String(b"publish".to_vec())),
        ("posts_per_page", Value::Int(1)),
        ("orderby", Value::String(b"date".to_vec())),
        ("order", Value::String(b"DESC".to_vec())),
        ("no_found_rows", Value::Bool(true)),
        ("update_post_meta_cache", Value::Bool(false)),
        ("update_post_term_cache", Value::Bool(false)),
    ] {
        args.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    }
    apply_filters(
        ctx,
        "wp_navigation_should_create_fallback",
        Value::Bool(true),
        &[],
    );
    let mut query = WpQuery::default();
    query.query(ctx, args)?;
    let mut fallback = b"<!-- wp:page-list /-->".to_vec();
    if let Some(post) = query.posts.first() {
        let parsed = wprs_blocks::Parser::new(&content::field(post, "post_content")).parse();
        let parsed: Vec<_> = parsed
            .iter()
            .filter(|block| block.name.is_some())
            .cloned()
            .collect();
        if !parsed.is_empty() {
            if parsed
                .iter()
                .any(|block| block.name.as_deref() != Some(b"core/page-list"))
            {
                return unsupported("non-page-list stored navigation fallback");
            }
            let p = ctx.table_prefix();
            let ignored = ctx.query_column(&format!("SELECT meta_value FROM {p}postmeta WHERE post_id = {} AND meta_key = '_wp_ignored_hooked_blocks' LIMIT 1", post_id(post)))?;
            if ignored.first().is_some_and(|value| !value.is_empty()) {
                return unsupported("navigation ignored hooked blocks metadata");
            }
            fallback = wprs_blocks::serialize::blocks(&parsed)
                .map_err(|error| ThemeError::Unsupported(error.to_string()))?;
        }
    }
    if ctx
        .hooks()
        .has("block_core_navigation_render_fallback", None, None)
        .to_bool()
    {
        return unsupported("filtered navigation fallback blocks");
    }
    ctx.theme_state().inside_navigation += 1;
    let result = wprs_blocks::render::do_blocks(ctx, &fallback);
    ctx.theme_state().inside_navigation -= 1;
    let (pages, _) = result.map_err(|error| ThemeError::Unsupported(error.to_string()))?;
    // block_core_navigation_build_css_font_sizes classes come first.
    let mut classes = match attribute(block, &["fontSize"]) {
        Some(Value::String(size)) => [b"has-".as_slice(), size, b"-font-size "].concat(),
        None => Vec::new(),
        Some(_) => return unsupported("non-string navigation fontSize"),
    };
    classes.extend(b"is-responsive");
    if let Some(Value::String(justify)) = attribute(block, &["layout", "justifyContent"])
        && matches!(
            justify.as_slice(),
            b"left" | b"right" | b"center" | b"space-between"
        )
    {
        classes.extend([b" items-justified-".as_slice(), justify].concat());
    }
    if matches!(attribute(block, &["layout", "orientation"]), Some(Value::String(value)) if value == b"vertical")
    {
        classes.extend(b" is-vertical");
    }
    if matches!(attribute(block, &["layout", "flexWrap"]), Some(Value::String(value)) if value == b"nowrap")
    {
        classes.extend(b" no-wrap");
    }
    let container = wrapper(
        ctx,
        block,
        &[b"wp-block-navigation__container ".as_slice(), &classes].concat(),
    )?;
    let pages = wrap("ul", &container, &pages);
    let name = string(block, "ariaLabel").unwrap_or_default();
    let names = &mut ctx.theme_state().navigation_names;
    let count = if let Some((_, count)) = names.iter_mut().find(|(existing, _)| existing == &name) {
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
    let mut attrs = wrapper_with_aria(
        ctx,
        block,
        &classes,
        (!name.is_empty() && name != b"0").then_some(name.as_slice()),
    )?;
    attrs.extend(b" \n\t\t data-wp-interactive=\"core/navigation\" data-wp-context='{\"overlayOpenedBy\":{\"click\":false,\"hover\":false,\"focus\":false},\"type\":\"overlay\",\"roleAttribute\":\"\",\"ariaLabel\":\"Menu\"}'");
    ctx.theme_state().unique_id += 1;
    let modal = format!("modal-{}", ctx.theme_state().unique_id);
    let always = string(block, "overlayMenu").as_deref() == Some(b"always");
    let open_classes = if always {
        "wp-block-navigation__responsive-container-open always-shown"
    } else {
        "wp-block-navigation__responsive-container-open"
    };
    let mut overlay_classes = b"wp-block-navigation__responsive-container".to_vec();
    if always {
        overlay_classes.extend(b" hidden-by-default");
    }
    if let Some(color) = string(block, "overlayTextColor") {
        overlay_classes.extend([b" has-text-color has-".as_slice(), &color, b"-color"].concat());
    }
    if let Some(color) = string(block, "overlayBackgroundColor") {
        overlay_classes.extend(
            [
                b" has-background has-".as_slice(),
                &color,
                b"-background-color",
            ]
            .concat(),
        );
    }
    let overlay_classes = String::from_utf8(escaped(ctx, &overlay_classes)?)
        .map_err(|_| ThemeError::Unsupported("non-UTF8 navigation classes".into()))?;
    let has_icon = boolean(block, "hasIcon", true);
    let open_icon = if string(block, "icon").as_deref() == Some(b"menu") {
        r#"<svg width="24" height="24" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 5v1.5h14V5H5z"></path><path d="M5 12.8h14v-1.5H5v1.5z"></path><path d="M5 19h14v-1.5H5V19z"></path></svg>"#
    } else {
        r#"<svg width="24" height="24" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M4 7.5h16v1.5H4z"></path><path d="M4 15h16v1.5H4z"></path></svg>"#
    };
    let close_icon = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" focusable="false"><path d="m13.06 12 6.47-6.47-1.06-1.06L12 10.94 5.53 4.47 4.47 5.53 10.94 12l-6.47 6.47 1.06 1.06L12 13.06l6.47 6.47 1.06-1.06L13.06 12Z"></path></svg>"#;
    let open_content = if has_icon { open_icon } else { "Menu" };
    let close_content = if has_icon { close_icon } else { "Close" };
    let open_label = if has_icon {
        r#"aria-label="Open menu""#
    } else {
        ""
    };
    let close_label = if has_icon {
        r#"aria-label="Close menu""#
    } else {
        ""
    };
    let pages = String::from_utf8(pages)
        .map_err(|_| ThemeError::Unsupported("non-UTF8 page-list markup".into()))?;
    let overlay = format!(
        r#"<button aria-haspopup="dialog" {open_label} class="{open_classes}" 
				data-wp-on--click="actions.openMenuOnClick"
				data-wp-on--keydown="actions.handleMenuKeydown"
			>{open_content}</button>
				<div class="{overlay_classes}"  id="{modal}" 
				data-wp-class--has-modal-open="state.isMenuOpen"
				data-wp-class--is-menu-open="state.isMenuOpen"
				data-wp-watch="callbacks.initMenu"
				data-wp-on--keydown="actions.handleMenuKeydown"
				data-wp-on--focusout="actions.handleMenuFocusout"
				tabindex="-1"
			>
					<div class="wp-block-navigation__responsive-close" tabindex="-1">
						<div class="wp-block-navigation__responsive-dialog" 
				data-wp-bind--aria-modal="state.ariaModal"
				data-wp-bind--aria-label="state.ariaLabel"
				data-wp-bind--role="state.roleAttribute"
			>
							<button {close_label} class="wp-block-navigation__responsive-container-close" 
				data-wp-on--click="actions.closeMenuOnClick"
			>{close_content}</button>
							<div class="wp-block-navigation__responsive-container-content" 
				data-wp-watch="callbacks.focusFirstElement"
			 id="{modal}-content">
								{pages}
								
							</div>
						</div>
					</div>
				</div>"#
    );
    ctx.theme_state().navigation_module = true;
    Ok(wrap("nav", &attrs, overlay.as_bytes()))
}

pub fn process<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    content: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    if block.name.as_deref() != Some(b"core/navigation") {
        return Ok(None);
    }
    if !apply_filters(
        ctx,
        "interactivity_process_directives",
        Value::Bool(true),
        &[],
    )
    .to_bool()
    {
        return Ok(Some(content.to_vec()));
    }
    let mut tags = TagProcessor::new(content);
    let mut namespace = false;
    while tags.next_tag(None) {
        let names = tags
            .get_attribute_names_with_prefix(b"data-wp-")
            .unwrap_or_default();
        for name in names {
            let Some(Attribute::Value(value)) = tags.get_attribute(&name) else {
                return unsupported("boolean navigation directive");
            };
            match name.as_slice() {
                b"data-wp-interactive" if value == b"core/navigation" => {
                    namespace = true;
                }
                b"data-wp-context" if namespace => {
                    let value: serde_json::Value =
                        serde_json::from_slice(&value).map_err(|_| {
                            ThemeError::Unsupported("navigation directive context JSON".into())
                        })?;
                    if value
                        != serde_json::json!({"overlayOpenedBy":{"click":false,"hover":false,"focus":false},"type":"overlay","roleAttribute":"","ariaLabel":"Menu"})
                    {
                        return unsupported("custom navigation directive context");
                    }
                }
                b"data-wp-on--click"
                    if namespace
                        && matches!(
                            value.as_slice(),
                            b"actions.openMenuOnClick" | b"actions.closeMenuOnClick"
                        ) => {}
                b"data-wp-on--keydown" if namespace && value == b"actions.handleMenuKeydown" => (),
                b"data-wp-on--focusout" if namespace && value == b"actions.handleMenuFocusout" => {}
                b"data-wp-watch"
                    if namespace
                        && matches!(
                            value.as_slice(),
                            b"callbacks.initMenu" | b"callbacks.focusFirstElement"
                        ) => {}
                b"data-wp-class--has-modal-open" | b"data-wp-class--is-menu-open"
                    if namespace && value == b"state.isMenuOpen" =>
                {
                    tags.remove_class(&name[b"data-wp-class--".len()..]);
                }
                b"data-wp-bind--aria-modal" if namespace && value == b"state.ariaModal" => {
                    tags.remove_attribute(b"aria-modal");
                }
                b"data-wp-bind--aria-label" if namespace && value == b"state.ariaLabel" => {
                    tags.remove_attribute(b"aria-label");
                }
                b"data-wp-bind--role" if namespace && value == b"state.roleAttribute" => {
                    tags.remove_attribute(b"role");
                }
                _ => return unsupported("custom navigation interactivity directive"),
            }
        }
    }
    Ok(Some(tags.get_updated_html()))
}
