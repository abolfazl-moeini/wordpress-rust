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
    let main = ctx.theme_state().main.clone().unwrap_or_default();
    // get_queried_object_id().
    let (_, active_id) = wprs_query::wp_query::get_queried_object(ctx, &main)?;
    let front_page = wprs_options::get(ctx, "page_on_front", None)?.to_int();
    let inside_navigation = ctx.theme_state().inside_navigation > 0;
    // $submenu_visibility (hover outside a navigation) and $show_submenu_icons
    // (the showSubmenuIcon context, else false).
    let visibility = if inside_navigation {
        crate::navigation_items::submenu_visibility(
            crate::navigation_items::context(ctx, "openSubmenusOnClick").as_ref(),
            crate::navigation_items::context(ctx, "submenuVisibility").as_ref(),
        )
    } else {
        b"hover".to_vec()
    };
    let show_icons =
        crate::navigation_items::context(ctx, "showSubmenuIcon").is_some_and(|v| v.to_bool());
    let overlay_classes = if inside_navigation {
        ctx.theme_state().navigation_overlay_classes.clone()
    } else {
        Vec::new()
    };
    // get_pages() hierarchical: only pages reachable from a top-level page.
    let parent_of =
        |post: &wprs_query::Row| Value::String(content::field(post, "post_parent")).to_int();
    let mut ancestors: Vec<i64> = Vec::new();
    if active_id != 0
        && let Some(active) = query.posts.iter().find(|p| post_id(p) == active_id)
    {
        let mut parent = parent_of(active);
        while parent != 0 && !ancestors.contains(&parent) && parent != active_id {
            ancestors.push(parent);
            let p = ctx.table_prefix();
            let rows = ctx.query_rows(&format!(
                "SELECT post_parent FROM {p}posts WHERE ID = {parent}"
            ))?;
            parent = rows.first().map_or(0, |r| {
                Value::String(content::field(r, "post_parent")).to_int()
            });
        }
    }
    let mut items = Vec::new();
    for post in &query.posts {
        let mut title = content::field(post, "post_title");
        if title.is_empty() || title == b"0" {
            title = b"(no title)".to_vec();
        }
        // 'title' => wp_kses_post( $page->post_title ).
        let title =
            wprs_formatting::kses::kses_context(ctx, &title, &Value::String(b"post".to_vec()))
                .map_err(|e| ThemeError::Unsupported(format!("page-list title post KSES: {e}")))?;
        let link = content::get_permalink(ctx, post)?;
        items.push(PageItem {
            id: post_id(post),
            parent: parent_of(post),
            title,
            link,
        });
    }
    let reachable = |item: &PageItem| {
        let mut parent = item.parent;
        let mut hops = 0;
        while parent != 0 && hops <= items.len() {
            match items.iter().find(|i| i.id == parent) {
                Some(p) => parent = p.parent,
                None => return false,
            }
            hops += 1;
        }
        parent == 0
    };
    let visible: Vec<&PageItem> = items.iter().filter(|i| reachable(i)).collect();
    let mut html = Vec::new();
    let top: Vec<&PageItem> = visible.iter().copied().filter(|i| i.parent == 0).collect();
    render_pages(
        ctx,
        &visible,
        &top,
        &PageListState {
            active_id,
            ancestors: &ancestors,
            front_page,
            navigation: inside_navigation,
            overlay_classes: &overlay_classes,
            visibility: &visibility,
            show_icons,
        },
        0,
        &mut html,
    )?;
    Ok(wrap("ul", &wrapper(ctx, block, b"")?, &html))
}

pub fn responsive<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    for property in [
        "navigationMenuId",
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
    let open_on_hover = crate::navigation_items::submenu_visibility(
        attribute(block, &["openSubmenusOnClick"]),
        Some(attribute(block, &["submenuVisibility"]).unwrap_or(&Value::String(b"hover".to_vec()))),
    ) == b"hover";
    let children = inner_blocks(ctx, block)?;
    // block_core_page_list_build_css_colors: named overlay colors from the
    // navigation context (custom overlay colors are refused above).
    let mut overlay = Vec::new();
    let text_color = string(block, "overlayTextColor");
    let background_color = string(block, "overlayBackgroundColor");
    let slug = |color: &[u8]| {
        crate::stylesheet::kebab(&String::from_utf8_lossy(color)).map(String::into_bytes)
    };
    if let Some(color) = &text_color {
        overlay.push(b"has-text-color".to_vec());
        overlay.push([b"has-".as_slice(), &slug(color)?, b"-color"].concat());
    }
    if let Some(color) = &background_color {
        overlay.push(b"has-background".to_vec());
        overlay.push([b"has-".as_slice(), &slug(color)?, b"-background-color"].concat());
    }
    let previous = std::mem::replace(
        &mut ctx.theme_state().navigation_overlay_classes,
        overlay.join(&b' '),
    );
    ctx.theme_state().inside_navigation += 1;
    let result = render_children(ctx, block, &children);
    ctx.theme_state().inside_navigation -= 1;
    ctx.theme_state().navigation_overlay_classes = previous;
    let rendered = result?;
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
    // get_inner_blocks_html: list items are grouped into the container list.
    let mut pages = Vec::new();
    let mut list_open = false;
    for markup in rendered {
        let mut tags = TagProcessor::new(markup.clone());
        let is_list_item = tags.next_tag(Some(&wprs_html::tag_processor::Query {
            tag_name: Some(b"LI".to_vec()),
            class_name: None,
            match_offset: 1,
            visit_closers: false,
        }));
        if is_list_item && !list_open {
            list_open = true;
            pages.extend([b"<ul ".as_slice(), &container, b">"].concat());
        }
        if !is_list_item && list_open {
            list_open = false;
            pages.extend(b"</ul>");
        }
        pages.extend(markup);
    }
    if list_open {
        pages.extend(b"</ul>");
    }
    // The responsive menu is interactive, so submenus get their directives.
    if has_submenus(ctx, &children)? {
        pages = add_directives_to_submenu(pages, open_on_hover);
    }
    let name = navigation_name(ctx, block)?;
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
    crate::enqueue_view_module(ctx, "@wordpress/block-library/navigation/view");
    Ok(wrap("nav", &attrs, overlay.as_bytes()))
}

pub fn process<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    content: &[u8],
) -> Result<Option<Vec<u8>>, ThemeError> {
    // WP_Interactivity_API processes the outermost interactive block (the
    // root) once. Navigation blocks rendered inside another interactive root
    // (a query loop listing a post with a navigation block) were already
    // processed here; these removals are idempotent, so the root reprocesses
    // the same core/navigation directives. Any other directive refuses.
    let _ = block;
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
        // A submenu can establish the namespace itself without a namespace
        // on the non-responsive nav. Attribute order must not affect scope.
        if matches!(tags.get_attribute(b"data-wp-interactive"), Some(Attribute::Value(v)) if v == b"core/navigation")
        {
            namespace = true;
        }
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
                        && value
                            != serde_json::json!({"submenuOpenedBy":{"click":false,"hover":false,"focus":false},"type":"submenu","modal":null,"previousFocus":null})
                    {
                        return unsupported("custom navigation directive context");
                    }
                }
                b"data-wp-on--click"
                    if namespace
                        && matches!(
                            value.as_slice(),
                            b"actions.openMenuOnClick"
                                | b"actions.closeMenuOnClick"
                                | b"actions.toggleMenuOnClick"
                        ) => {}
                b"data-wp-on--pointerenter" if namespace && value == b"actions.openMenuOnHover" => {
                }
                b"data-wp-on--pointerleave"
                    if namespace && value == b"actions.closeMenuOnHover" => {}
                b"data-wp-on--focus" if namespace && value == b"actions.openMenuOnFocus" => {}
                // No server state defines isSubmenuOpen: it evaluates to null
                // and data_wp_bind_processor removes the bound attribute.
                b"data-wp-bind--aria-expanded" if namespace && value == b"state.isSubmenuOpen" => {
                    tags.remove_attribute(b"aria-expanded");
                }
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
                _ => {
                    return unsupported(&format!(
                        "custom navigation interactivity directive: {} ({})",
                        String::from_utf8_lossy(&name),
                        String::from_utf8_lossy(&value)
                    ));
                }
            }
        }
    }
    Ok(Some(tags.get_updated_html()))
}

struct PageItem {
    id: i64,
    parent: i64,
    title: Vec<u8>,
    link: Vec<u8>,
}

struct PageListState<'a> {
    active_id: i64,
    ancestors: &'a [i64],
    front_page: i64,
    overlay_classes: &'a [u8],
    navigation: bool,
    visibility: &'a [u8],
    show_icons: bool,
}

pub(crate) const SUBMENU_ICON: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"12\" height=\"12\" viewBox=\"0 0 12 12\" fill=\"none\" aria-hidden=\"true\" focusable=\"false\"><path d=\"M1.50002 4L6.00002 8L10.5 4\" stroke-width=\"1.5\"></path></svg>";

/// block_core_page_list_render_nested_page_list.
fn render_pages<C: ThemeContext>(
    ctx: &mut C,
    all: &[&PageItem],
    level: &[&PageItem],
    state: &PageListState<'_>,
    depth: usize,
    out: &mut Vec<u8>,
) -> Result<(), ThemeError> {
    for page in level {
        let children: Vec<&PageItem> = all
            .iter()
            .copied()
            .filter(|i| i.parent == page.id)
            .collect();
        let active = page.id == state.active_id;
        let mut classes = Vec::new();
        if active {
            classes.extend(b" current-menu-item");
        }
        if state.ancestors.contains(&page.id) {
            classes.extend(b" current-menu-ancestor");
        }
        if !children.is_empty() {
            classes.extend(b" has-child");
        }
        let open_on_click = state.visibility == b"click";
        if state.navigation {
            classes.extend(b" wp-block-navigation-item");
            if open_on_click {
                classes.extend(b" open-on-click");
            } else if state.visibility == b"hover" && state.show_icons {
                classes.extend(b" open-on-hover-click");
            } else if state.visibility == b"always" {
                classes.extend(b" open-always");
            }
        }
        if depth > 0 {
            classes.push(b' ');
            classes.extend(state.overlay_classes.trim_ascii());
        }
        if page.id == state.front_page {
            classes.extend(b" menu-item-home");
        }
        // sprintf( '%s submenu', wp_strip_all_tags( $title ) ).
        let stripped =
            wprs_formatting::text::strip_all_tags::<()>(&Value::String(page.title.clone()), false)
                .map_err(|_| ThemeError::Unsupported("page-list aria label".into()))?;
        let aria_label = [stripped.as_slice(), b" submenu"].concat();
        out.extend(b"<li class=\"wp-block-pages-list__item");
        out.extend(escaped(ctx, &classes)?);
        out.extend(b"\">");
        let link = content::esc_url(ctx, &page.link)?;
        if !children.is_empty() && state.navigation && open_on_click {
            out.extend(b"<button aria-label=\"");
            out.extend(escaped(ctx, &aria_label)?);
            out.extend(b"\" class=\" wp-block-navigation-item__content wp-block-navigation-submenu__toggle\" aria-expanded=\"false\">");
            out.extend(&page.title);
            out.extend(b"</button><span class=\"wp-block-page-list__submenu-icon wp-block-navigation__submenu-icon\">");
            out.extend(SUBMENU_ICON);
            out.extend(b"</span>");
        } else {
            out.extend(
                [
                    b"<a class=\"wp-block-pages-list__item__link".as_slice(),
                    if state.navigation {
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
                    &page.title,
                    b"</a>",
                ]
                .concat(),
            );
        }
        if !children.is_empty() {
            if state.navigation && state.show_icons && !open_on_click {
                out.extend(b"<button aria-label=\"");
                out.extend(escaped(ctx, &aria_label)?);
                out.extend(b"\" class=\"wp-block-navigation__submenu-icon wp-block-navigation-submenu__toggle\" aria-expanded=\"false\">");
                out.extend(SUBMENU_ICON);
                out.extend(b"</button>");
            }
            out.extend(b"<ul class=\"wp-block-navigation__submenu-container\">");
            render_pages(ctx, all, &children, state, depth + 1, out)?;
            out.extend(b"</ul>");
        }
        out.extend(b"</li>");
    }
    Ok(())
}

/// WP_Navigation_Block_Renderer::has_submenus for a core/page-list child:
/// whether any page get_pages() returns has a parent. Hierarchical get_pages()
/// keeps only pages reachable from the top level through published pages.
fn has_page_submenus<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    if ctx.hooks().has("get_pages", None, None).to_bool() {
        return unsupported("filtered get_pages navigation submenus");
    }
    let p = ctx.table_prefix();
    let rows = ctx.query_rows(&format!(
        "SELECT ID, post_parent FROM {p}posts WHERE post_type = 'page' AND post_status = 'publish'"
    ))?;
    let pages: Vec<(i64, i64)> = rows
        .iter()
        .map(|row| {
            (
                post_id(row),
                Value::String(content::field(row, "post_parent")).to_int(),
            )
        })
        .collect();
    let mut reachable = vec![0_i64];
    let mut index = 0;
    while index < reachable.len() {
        let parent = reachable[index];
        let children: Vec<i64> = pages
            .iter()
            .filter(|(id, page_parent)| *page_parent == parent && !reachable.contains(id))
            .map(|(id, _)| *id)
            .collect();
        if parent != 0 && !children.is_empty() {
            return Ok(true);
        }
        reachable.extend(children);
        index += 1;
    }
    Ok(false)
}

/// block_core_navigation_add_directives_to_submenu: the pointer directives
/// only for hover visibility. The recursion in PHP shares one tag
/// processor, so it visits every has-child item in order.
pub(crate) fn add_directives_to_submenu(html: Vec<u8>, open_on_hover: bool) -> Vec<u8> {
    use wprs_html::tag_processor::{AttributeValue, Query};
    let query = |tag: &[u8], class: &[u8]| Query {
        tag_name: Some(tag.to_vec()),
        class_name: Some(class.to_vec()),
        match_offset: 1,
        visit_closers: false,
    };
    let item = query(b"LI", b"has-child");
    let button = query(b"BUTTON", b"wp-block-navigation-submenu__toggle");
    let submenu = query(b"UL", b"wp-block-navigation__submenu-container");
    let text = |value: &str| AttributeValue::Text(value.as_bytes().to_vec());
    let mut tags = TagProcessor::new(html);
    while tags.next_tag(Some(&item)) {
        tags.set_attribute(b"data-wp-interactive", text("core/navigation"));
        tags.set_attribute(b"data-wp-context", text(r#"{ "submenuOpenedBy": { "click": false, "hover": false, "focus": false }, "type": "submenu", "modal": null, "previousFocus": null }"#));
        tags.set_attribute(b"data-wp-watch", text("callbacks.initMenu"));
        tags.set_attribute(b"data-wp-on--focusout", text("actions.handleMenuFocusout"));
        tags.set_attribute(b"data-wp-on--keydown", text("actions.handleMenuKeydown"));
        tags.set_attribute(b"tabindex", text("-1"));
        if open_on_hover {
            tags.set_attribute(b"data-wp-on--pointerenter", text("actions.openMenuOnHover"));
            tags.set_attribute(
                b"data-wp-on--pointerleave",
                text("actions.closeMenuOnHover"),
            );
        }
        if tags.next_tag(Some(&button)) {
            tags.set_attribute(b"data-wp-on--click", text("actions.toggleMenuOnClick"));
            tags.set_attribute(b"data-wp-bind--aria-expanded", text("state.isSubmenuOpen"));
        }
        if tags.next_tag(Some(&submenu)) {
            tags.set_attribute(b"data-wp-on--focus", text("actions.openMenuOnFocus"));
        }
    }
    tags.get_updated_html()
}

/// WP_Navigation_Block_Renderer::get_inner_blocks: the `ref` navigation
/// post's blocks (published only), else the block's own inner blocks, else
/// block_core_navigation_get_fallback_blocks().
fn inner_blocks<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<Block>, ThemeError> {
    if ctx
        .hooks()
        .has("block_core_navigation_render_inner_blocks", None, None)
        .to_bool()
    {
        return unsupported("filtered navigation inner blocks");
    }
    let mut blocks = block.inner_blocks.clone();
    if let Some(reference) = attribute(block, &["ref"]) {
        blocks = Vec::new();
        let id = reference.to_int();
        let p = ctx.table_prefix();
        let rows = if id > 0 {
            ctx.query_rows(&format!(
                "SELECT ID, post_status, post_content FROM {p}posts WHERE ID = {id} LIMIT 1"
            ))?
        } else {
            Vec::new()
        };
        if let Some(post) = rows.first()
            && content::field(post, "post_status") == b"publish"
        {
            blocks = stored_navigation_blocks(ctx, post)?;
        }
    }
    if blocks.is_empty() {
        blocks = fallback_blocks(ctx)?;
    }
    Ok(blocks)
}

/// parse_blocks() of a wp_navigation post without null blocks, after the
/// Block Hooks pass (no hooked blocks: unchanged).
fn stored_navigation_blocks<C: ThemeContext>(
    ctx: &mut C,
    post: &wprs_query::Row,
) -> Result<Vec<Block>, ThemeError> {
    let parsed = wprs_blocks::Parser::new(&content::field(post, "post_content")).parse();
    let parsed: Vec<Block> = parsed.into_iter().filter(|b| b.name.is_some()).collect();
    if ctx.hooks().has("hooked_block_types", None, None).to_bool() {
        return unsupported("hooked blocks in navigation menus");
    }
    let p = ctx.table_prefix();
    let ignored = ctx.query_column(&format!(
        "SELECT meta_value FROM {p}postmeta WHERE post_id = {} AND meta_key = '_wp_ignored_hooked_blocks' LIMIT 1",
        post_id(post)
    ))?;
    if ignored.first().is_some_and(|value| !value.is_empty()) {
        return unsupported("navigation ignored hooked blocks metadata");
    }
    Ok(parsed)
}

/// block_core_navigation_get_fallback_blocks(): the most recently published
/// non-empty wp_navigation menu, else a page list.
fn fallback_blocks<C: ThemeContext>(ctx: &mut C) -> Result<Vec<Block>, ThemeError> {
    let mut blocks = wprs_blocks::Parser::new(b"<!-- wp:page-list /-->").parse();
    // WP_Navigation_Fallback::get_fallback() may create the menu.
    if let Some(id) = ctx.navigation_fallback()? {
        let p = ctx.table_prefix();
        let rows = ctx.query_rows(&format!(
            "SELECT ID, post_status, post_content FROM {p}posts WHERE ID = {id} LIMIT 1"
        ))?;
        if let Some(post) = rows.first() {
            let stored = stored_navigation_blocks(ctx, post)?;
            if !stored.is_empty() {
                blocks = stored;
            }
        }
    }
    if ctx
        .hooks()
        .has("block_core_navigation_render_fallback", None, None)
        .to_bool()
    {
        return unsupported("filtered navigation fallback blocks");
    }
    Ok(blocks)
}

/// WP_Navigation_Block_Renderer::get_navigation_name: the aria label, else
/// the published `ref` menu's title.
fn navigation_name<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    let label = string(block, "ariaLabel").unwrap_or_default();
    if !label.is_empty() && label != b"0" {
        return Ok(label);
    }
    if let Some(reference) = attribute(block, &["ref"]) {
        let id = reference.to_int();
        let p = ctx.table_prefix();
        let rows = if id > 0 {
            ctx.query_rows(&format!(
                "SELECT post_status, post_title FROM {p}posts WHERE ID = {id} LIMIT 1"
            ))?
        } else {
            Vec::new()
        };
        if let Some(post) = rows.first()
            && content::field(post, "post_status") == b"publish"
        {
            return Ok(content::field(post, "post_title"));
        }
    }
    Ok(label)
}

/// The blocks get_markup_for_inner_block renders, with the navigation's
/// attributes as their available context.
fn render_children<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    children: &[Block],
) -> Result<Vec<Vec<u8>>, ThemeError> {
    for child in children {
        if matches!(
            child.name.as_deref(),
            Some(b"core/site-title" | b"core/site-logo" | b"core/social-links")
        ) {
            return unsupported("navigation children that need a list item wrapper");
        }
    }
    if ctx
        .hooks()
        .has("block_core_navigation_listable_blocks", None, None)
        .to_bool()
    {
        return unsupported("filtered navigation listable blocks");
    }
    let saved_context = ctx.render_state().context.clone();
    let nav_type = wprs_blocks::registry::get_registered(b"core/navigation")
        .ok_or_else(|| ThemeError::Unsupported("unregistered core/navigation".into()))?;
    for (name, attr) in &nav_type.provides_context {
        if let Some(value) = attribute(block, &[attr]).cloned().or_else(|| {
            nav_type
                .attribute_defaults
                .get(&Key::from_bytes(attr.as_bytes().to_vec()))
                .cloned()
        }) {
            ctx.render_state()
                .context
                .insert(Key::from_bytes(name.as_bytes().to_vec()), value);
        }
    }
    let mut out = Vec::new();
    let mut failure = None;
    for child in children {
        match wprs_blocks::render::render(ctx, child) {
            Ok(html) => out.push(html),
            Err(error) => {
                failure = Some(ThemeError::Unsupported(error.to_string()));
                break;
            }
        }
    }
    ctx.render_state().context = saved_context;
    match failure {
        Some(error) => Err(error),
        None => Ok(out),
    }
}

/// WP_Navigation_Block_Renderer::has_submenus.
fn has_submenus<C: ThemeContext>(ctx: &mut C, children: &[Block]) -> Result<bool, ThemeError> {
    for child in children {
        match child.name.as_deref() {
            Some(b"core/page-list") => {
                if has_page_submenus(ctx)? {
                    return Ok(true);
                }
            }
            Some(b"core/navigation-submenu") => return Ok(true),
            _ => {}
        }
    }
    Ok(false)
}
