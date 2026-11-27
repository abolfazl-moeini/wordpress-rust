"""Golden inputs for 36 core block, block-supports, theme-previews, and theme-templates helpers."""

NAME = 'styles_for_block_core_search'
COUNTS = {NAME: 360}
GOLDENS = {NAME: ('wp-includes/blocks/search.php', 360)}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def conv(v):
    if isinstance(v, str):
        return hx(v)
    if isinstance(v, dict):
        return {'array': [[conv(k), conv(x)] for k, x in v.items()]}
    if isinstance(v, list):
        return {'array': [[i, conv(x)] for i, x in enumerate(v)]}
    return v


def programs(function, count=None):
    assert function == NAME
    cases = []

    def add(fn_name, args=None, **extra):
        item = {'fn': fn_name, 'args': conv(args if args is not None else [])}
        item.update(extra)
        cases.append(item)

    # 1. wp_add_block_state_style_rule (15 cases)
    state_styles = [
        {},
        'not-array',
        {'color': {'text': '#111', 'background': '#eee'}},
        {'color': {'text': 'var:preset|color|contrast'}},
        {'typography': {'textAlign': 'center'}},
        {'typography': {'textAlign': '   '}},
        {'color': {'text': '#222'}, 'typography': {'textAlign': 'right'}},
        {'spacing': {'padding': {'top': '10px', 'bottom': '20px'}}},
        {'border': {'color': '#333', 'width': '2px'}},
        {'unknown': {'foo': 'bar'}},
    ]
    for i, st in enumerate(state_styles):
        add('wp_add_block_state_style_rule', [[], 'hover', '.wp-block-a', st])
    for i in range(5):
        rg = '@media (min-width: 600px)' if i % 2 == 0 else ('' if i == 1 else None)
        add('wp_add_block_state_style_rule', [[{'state': 'focus', 'selector': '.x', 'declarations': {'color': 'red'}}], 'focus', '.wp-block-b', {'color': {'text': '#abc'}, 'typography': {'textAlign': 'left'}}, rg])

    # 2 & 3. wp_enqueue_block_style_variation_styles & wp_enqueue_block_custom_css (4 cases)
    add('wp_enqueue_block_style_variation_styles')
    add('wp_enqueue_block_style_variation_styles')
    add('wp_enqueue_block_custom_css')
    add('wp_enqueue_block_custom_css')

    # 4. get_typography_styles_for_block_core_search (15 cases)
    typo_attrs = [
        {},
        {'style': {}},
        {'style': {'typography': {'fontSize': '18px'}}},
        {'style': {'typography': {'fontSize': '1.5rem', 'fontFamily': 'Georgia, serif'}}},
        {'style': {'typography': {'letterSpacing': '2px', 'fontWeight': '700'}}},
        {'style': {'typography': {'fontStyle': 'italic', 'lineHeight': '1.6', 'textTransform': 'uppercase'}}},
        {'style': {'typography': {'fontSize': '24px', 'fontFamily': 'sans-serif', 'letterSpacing': '0.1em', 'fontWeight': '600', 'fontStyle': 'normal', 'lineHeight': '1.4', 'textTransform': 'capitalize'}}},
        {'style': {'typography': {'fontSize': '', 'fontWeight': '0', 'textDecoration': 'underline'}}},
        {'style': {'typography': {'fontSize': 'var(--wp--preset--font-size--large)'}}},
        {'style': {'typography': {'fontSize': 'clamp(1rem, 2vw, 2rem)'}}},
    ]
    for a in typo_attrs:
        add('get_typography_styles_for_block_core_search', [a], global_settings={'typography': {'fluid': False}})
    for fs in ['16px', '24px', '2rem', '32px', '0']:
        add('get_typography_styles_for_block_core_search', [{'style': {'typography': {'fontSize': fs}}}], global_settings={'typography': {'fluid': True}, 'layout': {'wideSize': '1600px'}})

    # 5. styles_for_block_core_search (25 cases)
    search_attrs = [
        {},
        {'width': 50, 'widthUnit': '%'},
        {'width': 320, 'widthUnit': 'px', 'buttonPosition': 'button-inside'},
        {'width': '100', 'widthUnit': '%', 'buttonPosition': 'no-button'},
        {'style': {'border': {'radius': 10}}},
        {'style': {'border': {'radius': '12px'}}, 'buttonPosition': 'button-inside'},
        {'style': {'border': {'radius': '0px'}}, 'buttonPosition': 'button-inside'},
        {'style': {'border': {'radius': 'var:preset|border-radius|medium'}}, 'buttonPosition': 'button-inside'},
        {'style': {'border': {'radius': {'topLeft': '4px', 'topRight': '8px', 'bottomLeft': '0px', 'bottomRight': None}}}, 'buttonPosition': 'button-inside'},
        {'style': {'border': {'radius': {'topLeft': 'var:preset|border-radius|largeSmall', 'bottomRight': '6px'}}}, 'buttonPosition': 'button-inside'},
        {'style': {'border': {'radius': {'topLeft': '4px', 'bottomRight': '8px'}}}, 'buttonPosition': 'button-outside'},
        {'style': {'border': {'width': '2px', 'color': '#123456', 'style': 'solid'}}, 'buttonPosition': 'button-inside'},
        {'style': {'border': {'width': '1px', 'color': '#abcdef', 'style': 'dashed'}}, 'buttonPosition': 'button-outside'},
        {'style': {'border': {'top': {'width': '2px', 'color': '#000', 'style': 'solid'}, 'bottom': {'width': '3px', 'color': '#f00', 'style': 'dotted'}}}, 'buttonPosition': 'button-inside'},
        {'style': {'color': {'text': '#ffffff', 'background': '#000000'}}, 'buttonPosition': 'button-outside'},
        {'style': {'color': {'text': '#111111', 'background': '#eeeeee'}}, 'buttonPosition': 'no-button'},
        {'style': {'color': {'gradient': 'linear-gradient(135deg,rgb(6,147,227) 0%,rgb(155,81,224) 100%)'}}, 'buttonPosition': 'button-outside'},
        {'style': {'color': {'gradient': 'linear-gradient(90deg,#000,#fff)'}}, 'buttonPosition': 'no-button'},
        {'style': {'typography': {'fontSize': '20px', 'textDecoration': 'underline'}}, 'showLabel': True},
        {'style': {'typography': {'fontSize': '20px', 'textDecoration': 'underline'}}, 'showLabel': False},
        {'style': {'typography': {'fontSize': '18px', 'textDecoration': 'line-through'}}},
        {'width': 75, 'widthUnit': '%', 'buttonPosition': 'button-inside', 'showLabel': True, 'style': {'border': {'radius': '8px', 'width': '1px', 'color': '#333'}, 'color': {'text': '#fff', 'background': '#222'}, 'typography': {'fontWeight': '700', 'textDecoration': 'underline'}}},
        {'style': {'border': {'radius': 'var:preset|border-radius|pill'}}, 'buttonPosition': 'button-outside'},
        {'style': {'border': {'radius': 0}}, 'buttonPosition': 'button-inside'},
        {'width': 0, 'widthUnit': 'px', 'style': {'color': {'text': ''}}},
    ]
    for a in search_attrs:
        add('styles_for_block_core_search', [a], global_settings={'typography': {'fluid': False}})

    # 6 & 7. get_block_core_avatar_border_attributes & get_block_core_post_featured_image_border_attributes (20 cases)
    border_attrs = [
        {},
        {'borderColor': 'primary'},
        {'borderColor': 'contrast', 'style': {'border': {'width': '2px', 'style': 'solid'}}},
        {'style': {'border': {'color': '#ff0000', 'width': '1px', 'style': 'dashed', 'radius': '8px'}}},
        {'style': {'border': {'radius': {'topLeft': '4px', 'bottomRight': '12px'}}}},
        {'style': {'border': {'top': {'color': '#000', 'style': 'solid', 'width': '2px'}, 'bottom': {'color': 'var:preset|color|accent', 'width': '3px'}}}},
        {'borderColor': 'secondary', 'style': {'border': {'color': '#111', 'radius': '50%'}}},
        {'style': {'border': {'left': {'width': '4px', 'style': 'dotted'}}}},
        {'style': {'border': {'radius': '0px'}}},
        {'style': {'border': {'color': 'var:preset|color|vivid-red', 'width': '5px'}}},
    ]
    for a in border_attrs:
        add('get_block_core_avatar_border_attributes', [a])
        add('get_block_core_post_featured_image_border_attributes', [a])

    # 8. get_block_core_post_featured_image_overlay_element_markup (15 cases)
    overlay_attrs = [
        {},
        {'dimRatio': 0},
        {'dimRatio': 50},
        {'dimRatio': 30, 'overlayColor': 'primary'},
        {'dimRatio': 80, 'customOverlayColor': '#123456'},
        {'dimRatio': 40, 'gradient': 'vivid-cyan-blue-to-vivid-purple'},
        {'dimRatio': 60, 'customGradient': 'linear-gradient(135deg,#000,#fff)'},
        {'dimRatio': 50, 'overlayColor': 'contrast', 'gradient': 'cool-to-warm-spectrum'},
        {'dimRatio': 70, 'customOverlayColor': 'rgba(0,0,0,0.5)', 'customGradient': 'linear-gradient(90deg,red,blue)'},
        {'dimRatio': 20, 'borderColor': 'accent', 'style': {'border': {'width': '2px', 'radius': '10px'}}},
        {'dimRatio': 100, 'overlayColor': 'base', 'style': {'border': {'radius': '4px', 'color': '#333', 'style': 'solid', 'width': '1px'}}},
        {'dimRatio': 10, 'customOverlayColor': '#fff', 'borderColor': 'primary'},
        {'dimRatio': 90, 'gradient': 'midnight', 'style': {'border': {'top': {'width': '2px', 'color': '#000'}}}},
        {'dimRatio': 50, 'overlayColor': 'a"b', 'customOverlayColor': '#abc'},
        {'dimRatio': 25, 'customGradient': 'url(javascript:alert(1))'},
    ]
    for a in overlay_attrs:
        add('get_block_core_post_featured_image_overlay_element_markup', [a])

    # 9. block_core_home_link_build_li_wrapper_attributes (12 cases)
    hl_contexts = [
        {},
        {'textColor': 'primary'},
        {'backgroundColor': 'contrast', 'customTextColor': '#fff'},
        {'customBackgroundColor': '#111', 'textColor': 'base'},
        {'style': {'color': {'text': '#222', 'background': '#eee'}}},
        {'textColor': 'accent', 'backgroundColor': 'secondary'},
    ]
    for i, c in enumerate(hl_contexts):
        add('block_core_home_link_build_li_wrapper_attributes', [c], is_front_page=(i % 2 == 0), is_home=False, page_for_posts=0, queried_object_id=0)
        add('block_core_home_link_build_li_wrapper_attributes', [c], is_front_page=False, is_home=(i % 2 == 1), page_for_posts=5, queried_object_id=(5 if i == 1 else 9))

    # 10, 11, 12. navigation-link variations (28 cases)
    entities = [
        {'entity_type': 'post_type', 'name': 'post', 'label': 'Posts', 'builtin': True, 'singular_name': 'Post', 'item_link': 'Post Link', 'item_link_description': 'A link to a post.'},
        {'entity_type': 'post_type', 'name': 'page', 'label': 'Pages', 'builtin': True, 'singular_name': 'Page', 'item_link': 'Page Link', 'item_link_description': 'A link to a page.'},
        {'entity_type': 'post_type', 'name': 'product', 'label': 'Products', 'builtin': False, 'singular_name': 'Product', 'item_link': 'Post Link', 'item_link_description': 'A link to a post.'},
        {'entity_type': 'post_type', 'name': 'book', 'label': 'Books', 'builtin': False, 'singular_name': 'Book', 'item_link': 'Book Link Custom', 'item_link_description': 'Links to a book.'},
        {'entity_type': 'post_type', 'name': 'event', 'label': 'Events', 'builtin': False, 'singular_name': None, 'item_link': '', 'item_link_description': ''},
        {'entity_type': 'taxonomy', 'name': 'category', 'label': 'Categories', 'builtin': True, 'singular_name': 'Category', 'item_link': 'Category Link', 'item_link_description': 'A link to a category.'},
        {'entity_type': 'taxonomy', 'name': 'post_tag', 'label': 'Tags', 'builtin': True, 'singular_name': 'Tag', 'item_link': 'Tag Link', 'item_link_description': 'A link to a tag.'},
        {'entity_type': 'taxonomy', 'name': 'post_format', 'label': 'Formats', 'builtin': True, 'singular_name': 'Format', 'item_link': 'Tag Link', 'item_link_description': 'A link to a tag.'},
        {'entity_type': 'taxonomy', 'name': 'genre', 'label': 'Genres', 'builtin': False, 'singular_name': 'Genre', 'item_link': 'Genre Nav', 'item_link_description': 'A genre link.'},
        {'entity_type': 'other', 'name': 'custom_ent', 'label': 'Custom', 'builtin': False, 'singular_name': None, 'item_link': None, 'item_link_description': None},
    ]
    for e in entities:
        kind = 'taxonomy' if e['entity_type'] == 'taxonomy' else 'post-type'
        add('build_variation_for_navigation_link', [], entities=[e], kind=kind)
    pts = [e for e in entities if e['entity_type'] == 'post_type']
    taxs = [e for e in entities if e['entity_type'] == 'taxonomy']
    for i in range(9):
        sub_pts = pts[: (i % len(pts)) + 1]
        sub_tax = taxs[: (i % len(taxs)) + 1]
        add('block_core_navigation_link_build_variations', [], post_types=sub_pts, taxonomies=sub_tax)
    for i in range(9):
        bname = 'core/navigation-link' if i % 2 == 0 else 'core/paragraph'
        existing = [{'name': 'post', 'title': 'Old Post'}] if i % 3 == 0 else []
        add('block_core_navigation_link_filter_variations', [existing], block_name=bname, post_types=pts[:3], taxonomies=taxs[:3])

    # 13. block_core_post_terms_build_variations (10 cases)
    for i in range(10):
        sub = taxs[: (i % len(taxs)) + 1] if i > 0 else []
        add('block_core_post_terms_build_variations', [], taxonomies=sub)

    # 14. block_core_navigation_sort_menu_items_by_parent_id (10 cases)
    menu_sets = [
        [],
        [{'ID': 1, 'menu_order': 1, 'menu_item_parent': 0}],
        [{'ID': 2, 'menu_order': 2, 'menu_item_parent': 0}, {'ID': 1, 'menu_order': 1, 'menu_item_parent': 0}],
        [{'ID': 1, 'menu_order': 1, 'menu_item_parent': 0}, {'ID': 2, 'menu_order': 2, 'menu_item_parent': 1}, {'ID': 3, 'menu_order': 3, 'menu_item_parent': 1}],
        [{'ID': 10, 'menu_order': 5, 'menu_item_parent': 0}, {'ID': 11, 'menu_order': 5, 'menu_item_parent': 0}],
        [{'ID': 1, 'menu_order': 1, 'menu_item_parent': '0'}, {'ID': 2, 'menu_order': 2, 'menu_item_parent': '1'}],
        [{'ID': 3, 'menu_order': 1, 'menu_item_parent': 2}, {'ID': 2, 'menu_order': 2, 'menu_item_parent': 1}, {'ID': 1, 'menu_order': 3, 'menu_item_parent': 0}],
        [{'ID': 5, 'menu_order': 10, 'menu_item_parent': 0}, {'ID': 6, 'menu_order': 2, 'menu_item_parent': 0}, {'ID': 7, 'menu_order': 7, 'menu_item_parent': 6}],
        [{'ID': 8, 'menu_order': 1, 'menu_item_parent': 99}],
        [{'ID': 1, 'menu_order': 1, 'menu_item_parent': 0}, {'ID': 2, 'menu_order': 2, 'menu_item_parent': 0}, {'ID': 3, 'menu_order': 3, 'menu_item_parent': 2}, {'ID': 4, 'menu_order': 4, 'menu_item_parent': 3}],
    ]
    for ms in menu_sets:
        add('block_core_navigation_sort_menu_items_by_parent_id', [ms])

    # 15. block_core_page_list_render_nested_page_list (20 cases)
    sample_pages = [
        {'page_id': 1, 'title': 'Home', 'link': 'https://example.org/', 'is_active': True},
        {'page_id': 2, 'title': 'About <b>Us</b>', 'link': 'https://example.org/about/', 'is_active': False, 'children': [
            {'page_id': 3, 'title': 'Team', 'link': 'https://example.org/about/team/', 'is_active': False},
            {'page_id': 4, 'title': '', 'link': 'https://example.org/about/untitled/', 'is_active': True},
        ]},
    ]
    colors_sample = {'overlay_css_classes': ['has-text-color', 'has-primary-color'], 'overlay_inline_styles': 'color:#fff;'}
    colors_empty = {'overlay_css_classes': [], 'overlay_inline_styles': ''}
    for vis in ['hover', 'click', 'always', '']:
        for nav in [False, True]:
            for icons in [False, True]:
                add('block_core_page_list_render_nested_page_list', [sample_pages, colors_sample if nav else colors_empty],
                    submenu_visibility=vis, show_submenu_icons=icons, is_navigation_child=nav,
                    is_nested=False, active_page_ancestor_ids=[2], depth=0, front_page_id=1)
    add('block_core_page_list_render_nested_page_list', [[], {}], submenu_visibility='hover', show_submenu_icons=False, is_navigation_child=False, is_nested=False, active_page_ancestor_ids=[], depth=0, front_page_id=0)
    add('block_core_page_list_render_nested_page_list', [sample_pages, colors_sample], submenu_visibility='hover', show_submenu_icons=True, is_navigation_child=True, is_nested=True, active_page_ancestor_ids=[1, 2], depth=0, front_page_id=2)
    add('block_core_page_list_render_nested_page_list', [sample_pages, colors_sample], submenu_visibility='click', show_submenu_icons=False, is_navigation_child=True, is_nested=False, active_page_ancestor_ids=[], depth=1, front_page_id=99)
    add('block_core_page_list_render_nested_page_list', [[{'page_id': 7, 'title': 'A & "B" <script>x</script>', 'link': 'javascript:alert(1)', 'is_active': False}], {}], submenu_visibility='always', show_submenu_icons=True, is_navigation_child=True, is_nested=False, active_page_ancestor_ids=[], depth=0, front_page_id=0)

    # 16, 17, 18. footnotes.php (24 cases)
    fn_pt_sets = [
        [],
        [{'name': 'post', 'show_in_rest': True, 'editor': True, 'custom_fields': True, 'revisions': True}],
        [{'name': 'page', 'show_in_rest': True, 'editor': True, 'custom_fields': False, 'revisions': True}],
        [{'name': 'book', 'show_in_rest': False, 'editor': True, 'custom_fields': True, 'revisions': True}],
        [{'name': 'note', 'show_in_rest': True, 'editor': False, 'custom_fields': True, 'revisions': True}],
        [{'name': 'memo', 'show_in_rest': True, 'editor': True, 'custom_fields': True, 'revisions': False}],
        [
            {'name': 'post', 'show_in_rest': True, 'editor': True, 'custom_fields': True, 'revisions': True},
            {'name': 'page', 'show_in_rest': True, 'editor': True, 'custom_fields': True, 'revisions': True},
            {'name': 'attachment', 'show_in_rest': True, 'editor': False, 'custom_fields': False, 'revisions': False},
        ],
        [
            {'name': 'a', 'show_in_rest': True, 'editor': True, 'custom_fields': True, 'revisions': True},
            {'name': 'b', 'show_in_rest': True, 'editor': True, 'custom_fields': False, 'revisions': True},
        ],
    ]
    for s in fn_pt_sets:
        add('register_block_core_footnotes_post_meta', [], post_types=s)
    for f in [{}, {'post_title': 'Title'}, {'post_content': 'Content', 'footnotes': 'Old'}, {'a': '1', 'b': '2'}, {'x': ''}, {'k': 'v'}, {'post_excerpt': 'Excerpt'}, {'footnotes': ''}]:
        add('wp_add_footnotes_to_revision', [f])
    for rid, fld, mv in [
        (10, 'footnotes', None),
        (11, 'footnotes', ''),
        (12, 'footnotes', '[{"content":"hi","id":"1"}]'),
        (13, 'footnotes', 'plain text'),
        (14, 'other_field', 'val'),
        (15, 'footnotes', '[]'),
        (16, 'footnotes', '0'),
        (17, 'footnotes', 'multi\nline'),
    ]:
        add('wp_get_footnotes_from_revision', [], revision_id=rid, field=fld, meta_value=conv(mv) if mv is not None else None)

    # 19..26. site-logo.php (60 cases)
    add('register_block_core_site_logo_setting')
    add('register_block_core_site_logo_setting')
    add('register_block_core_site_icon_setting')
    add('register_block_core_site_icon_setting')

    for sl, cl in [
        (None, False), (None, 0), (None, 42), (None, '99'),
        (15, False), (15, 42), ('77', '99'), (0, 42), ('', 42), (100, 100),
    ]:
        add('_override_custom_logo_theme_mod', [cl], site_logo=conv(sl) if sl is not None else None)

    for init_sl, val in [
        (None, 0), (None, ''), (None, False), (None, 55), (None, '88'),
        (10, 0), (10, ''), (10, False), (10, 20), (10, '30'),
    ]:
        add('_sync_custom_logo_to_site_logo', [val], initial_site_logo=conv(init_sl) if init_sl is not None else None)

    for ign, init_sl, old_v, new_v in [
        (False, 10, {'custom_logo': 10}, {}),
        (False, 10, {'custom_logo': 10}, {'custom_logo': 20}),
        (False, 10, {}, {}),
        (False, 10, {'other': 1}, {'other': 2}),
        (True, 10, {'custom_logo': 10}, {}),
        (False, None, {'custom_logo': 10}, {}),
        (False, 10, {'custom_logo': 0}, {}),
        (False, 10, {'custom_logo': None}, {}),
        (False, 10, {'custom_logo': 5}, {'custom_logo': None}),
        (True, 99, {'custom_logo': 99}, {'other': 1}),
    ]:
        add('_delete_site_logo_on_remove_custom_logo', [old_v, new_v], ignore=ign, initial_site_logo=conv(init_sl) if init_sl is not None else None)

    for ign, sup, init_sl in [
        (False, True, 10), (False, False, 10), (True, True, 10), (True, False, 10),
        (False, True, None), (False, False, None), (False, True, 42), (True, True, 42),
    ]:
        add('_delete_site_logo_on_remove_theme_mods', [], ignore=ign, supports_custom_logo=sup, initial_site_logo=conv(init_sl) if init_sl is not None else None)

    for ss in ['twentytwentyfive', 'twentytwentyone', 'my-child-theme', 'classic', 'alpha', 'beta']:
        add('_delete_site_logo_on_remove_custom_logo_on_setup_theme', [], stylesheet=ss)

    for init_cl in [None, 10, 0, '42', 99, 1]:
        add('_delete_custom_logo_on_remove_site_logo', [], initial_custom_logo=conv(init_cl) if init_cl is not None else None)

    # 27..30. theme-previews.php (42 cases)
    # Note: In WP 7.1.4 reference, installed themes are twentytwentyfive (active), twentytwentyfour, twentytwentythree.
    # Empty key "" represents wp_get_theme(null) returning the active theme.
    themes_map = {
        '': {'stylesheet': 'twentytwentyfive', 'template': 'twentytwentyfive', 'has_error': False},
        'twentytwentyfive': {'stylesheet': 'twentytwentyfive', 'template': 'twentytwentyfive', 'has_error': False},
        'twentytwentyfour': {'stylesheet': 'twentytwentyfour', 'template': 'twentytwentyfour', 'has_error': False},
        'twentytwentythree': {'stylesheet': 'twentytwentythree', 'template': 'twentytwentythree', 'has_error': False},
    }
    for cur, can, gp, flt in [
        ('cur', False, 'twentytwentyfour', 'stylesheet'),
        ('cur', True, None, 'stylesheet'),
        ('cur', True, '', 'stylesheet'),
        ('cur', True, 'nonexistent-theme-xyz', 'stylesheet'),
        ('cur', True, 'twentytwentyfour', 'stylesheet'),
        ('cur', True, 'twentytwentyfour', 'template'),
        ('cur', True, 'twentytwentyfive', 'stylesheet'),
        ('cur', True, 'twentytwentyfive', 'template'),
        (None, False, 'twentytwentyfour', 'stylesheet'),
        (None, True, 'nonexistent-theme-xyz', 'template'),
        ('fallback', True, '<b>twentytwentyfour</b>', 'stylesheet'),
        ('fallback', True, '  twentytwentythree  ', 'template'),
    ]:
        add('wp_get_theme_preview_path', [cur], can_switch=can, get_param=gp, current_filter=flt, themes=themes_map)

    for can, gp in [
        (False, 'twentytwentyone'),
        (True, 'twentytwentyone'),
        (True, 'twentytwentyfive'),
        (True, 'theme/with/slash'),
        (True, '<script>alert(1)</script>foo'),
        (True, 'a\\"b'),
        (True, '  spaced  '),
        (True, ''),
        (False, ''),
        (True, 'theme&name=1'),
    ]:
        add('wp_attach_theme_preview_middleware', [], can_switch=can, get_param=gp)

    for nonce in ['abc1234567', '0000000000', 'deadbeef01', 'a/b/c', '<tag>', 'x"y\\z', '', '12345', 'ff00aa11bb', 'test-nonce']:
        add('wp_block_theme_activate_nonce', [], nonce=nonce)

    for gp in [None, '', '0', 'twentytwentyone', 'twentytwentyfive', '1', 'custom', ' ', 'a/b', 'false']:
        add('wp_initialize_theme_preview_hooks', [], get_param=gp)

    # 31 & 32. theme-templates.php (20 cases)
    for hf, sup, tc in [
        (False, True, '<p>hi</p>'),
        (True, False, '<p>hi</p>'),
        (True, True, ''),
        (True, True, '0'),
        (True, True, '<p>hi</p>'),
        (True, True, '<!-- wp:paragraph --><p>x</p><!-- /wp:paragraph -->'),
        (False, False, ''),
        (True, False, ''),
        (False, True, ''),
        (True, True, ' '),
        (True, True, '1'),
        (True, False, 'content'),
    ]:
        add('wp_enqueue_block_template_skip_link', [], has_footer_action=hf, supports_block_templates=sup, template_content=tc)

    # wp_enable_block_templates: in reference WP, active theme is a block theme / has theme.json
    # Test both initial_supports=False and True (matching active theme: is_block_theme=True, has_theme_json=True)
    for i in range(8):
        add('wp_enable_block_templates', [], is_block_theme=True, has_theme_json=True, initial_supports=(i % 2 == 0))

    # 33..36. blocks/calendar.php (30 cases)
    for cached in [True, False, 1, 0, '1', '', None]:
        add('block_core_calendar_has_published_posts', [], is_multisite=False, post_count=0,
            cached_option=conv(cached) if cached is not None else None, db_has_published_post=True)
    for _ in range(3):
        add('block_core_calendar_update_has_published_posts', [], db_has_published_post=True)
    for post in [
        None,
        {'post_status': 'publish', 'post_type': 'post'},
        {'post_status': 'draft', 'post_type': 'post'},
        {'post_status': 'publish', 'post_type': 'page'},
        {'post_status': 'trash', 'post_type': 'post'},
        {'post_status': 'pending', 'post_type': 'post'},
        {'post_status': 'private', 'post_type': 'post'},
        {'post_status': 'future', 'post_type': 'post'},
        {'post_status': 'publish', 'post_type': 'post'},
        {'post_status': 'draft', 'post_type': 'page'},
    ]:
        add('block_core_calendar_update_has_published_post_on_delete', [], post=post, db_has_published_post=True)
    for ns, os, pt in [
        ('publish', 'publish', 'post'),
        ('draft', 'draft', 'post'),
        ('publish', 'draft', 'post'),
        ('draft', 'publish', 'post'),
        ('trash', 'publish', 'post'),
        ('publish', 'pending', 'post'),
        ('draft', 'pending', 'post'),
        ('publish', 'draft', 'page'),
        ('draft', 'publish', 'page'),
        ('publish', 'future', 'post'),
    ]:
        add('block_core_calendar_update_has_published_post_on_transition_post_status', [],
            new_status=ns, old_status=os, post_type=pt, db_has_published_post=True)

    # Pad to exact count 360 with additional search/overlay edge cases if needed
    while len(cases) < 360:
        idx = len(cases)
        add('styles_for_block_core_search', [{'width': 10 + (idx % 90), 'widthUnit': '%' if idx % 2 == 0 else 'px', 'buttonPosition': 'button-inside' if idx % 3 == 0 else 'button-outside'}], global_settings={'typography': {'fluid': False}})

    limit = count if count is not None else len(cases)
    return cases[:limit]


programs_for = programs
