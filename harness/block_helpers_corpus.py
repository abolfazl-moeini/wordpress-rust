"""Golden inputs for pure helpers of the core block render files."""
import random

COUNTS = {
    'get_border_color_classes_for_block_core_search': 32,
    'get_color_classes_for_block_core_search': 32,
    'get_typography_classes_for_block_core_search': 32,
    'apply_block_core_search_border_styles': 64,
    'block_core_social_link_get_color_classes': 16,
    'block_core_social_link_get_color_styles': 16,
    'block_core_social_link_services': 40,
    'block_core_home_link_build_css_colors': 32,
    'block_core_navigation_link_build_css_colors': 64,
    'block_core_gallery_get_column_gap_value': 48,
    'block_core_gallery_data_id_backcompatibility': 24,
    'block_core_page_list_get_submenu_visibility': 16,
    'block_core_page_list_nest_pages': 24,
    'block_core_latest_posts_migrate_categories': 24,
    'block_core_latest_posts_get_excerpt_length': 4,
    'block_core_navigation_link_maybe_urldecode': 40,
    'block_core_navigation_submenu_get_submenu_visibility': 16,
    'block_core_shared_navigation_render_submenu_icon': 3,
    'wp_latest_comments_draft_or_post_title': 12,
    'block_core_post_template_uses_featured_image': 24,
    'block_core_navigation_get_post_ids': 32,
    'block_core_post_time_to_read_word_count': 48,
    'block_core_heading_render': 32,
    'block_core_tabs_generate_tabs_list': 24,
    'block_core_tabs_provide_context': 24,
    'block_core_tab_panel_render': 32,
    'block_core_navigation_parse_blocks_from_menu_items': 40,
}
SRC = {
    'get_border_color_classes_for_block_core_search': 'search', 'get_color_classes_for_block_core_search': 'search',
    'get_typography_classes_for_block_core_search': 'search', 'apply_block_core_search_border_styles': 'search',
    'block_core_social_link_get_color_classes': 'social-link', 'block_core_social_link_get_color_styles': 'social-link',
    'block_core_social_link_services': 'social-link', 'block_core_home_link_build_css_colors': 'home-link',
    'block_core_navigation_link_build_css_colors': 'navigation-link', 'block_core_gallery_get_column_gap_value': 'gallery',
    'block_core_gallery_data_id_backcompatibility': 'gallery', 'block_core_page_list_get_submenu_visibility': 'page-list',
    'block_core_page_list_nest_pages': 'page-list',
    'block_core_latest_posts_migrate_categories': 'latest-posts', 'block_core_latest_posts_get_excerpt_length': 'latest-posts',
    'block_core_navigation_link_maybe_urldecode': 'navigation-link', 'block_core_navigation_submenu_get_submenu_visibility': 'navigation-submenu',
    'block_core_shared_navigation_render_submenu_icon': 'navigation-link/shared/render-submenu-icon',
    'wp_latest_comments_draft_or_post_title': 'latest-comments', 'block_core_post_template_uses_featured_image': 'post-template',
    'block_core_navigation_get_post_ids': 'navigation',
    'block_core_post_time_to_read_word_count': 'post-time-to-read', 'block_core_heading_render': 'heading',
    'block_core_tabs_generate_tabs_list': 'tabs', 'block_core_tabs_provide_context': 'tabs', 'block_core_tab_panel_render': 'tab-panel',
    'block_core_navigation_parse_blocks_from_menu_items': 'navigation',
}
GOLDENS = {n: (f'wp-includes/blocks/{SRC[n]}.php', c) for n, c in COUNTS.items()}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def conv(v):
    if isinstance(v, str):
        return hx(v)
    if isinstance(v, dict):
        if len(v) == 1 and ('array' in v or 'hex' in v):
            return v
        return arr(list(v.items()))
    if isinstance(v, list):
        return arr(list(enumerate(v)))
    return v


def arr(pairs):
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


COLORS = ['red', 'vivid-cyan-blue', '', '0', 'a"b', 'x y']
VALUES = ['#ff0000', 'var:preset|color|accent', 'red', '', '0', '1px solid', '<b>', 'rgb(0,0,0)', 5, None, False, True]


def nested(rng, paths):
    out = {}
    for path in paths:
        if rng.random() < 0.4:
            d = out
            for step in path[:-1]:
                d = d.setdefault(step, {})
            d[path[-1]] = rng.choice(VALUES)
    return out


def attrs_for(rng, flat, paths):
    a = nested(rng, paths)
    for k in flat:
        if rng.random() < 0.4:
            a[k] = rng.choice(COLORS)
    return a


def search_border(rng, n):
    out = []
    for _ in range(n):
        border = {}
        for key in ['color', 'width', 'radius', 'style']:
            if rng.random() < 0.3:
                border[key] = rng.choice(VALUES)
        for side in ['top', 'right', 'bottom', 'left']:
            if rng.random() < 0.25:
                border[side] = {k: rng.choice(VALUES) for k in ['color', 'width', 'style'] if rng.random() < 0.6}
        a = {'style': {'border': border}}
        if rng.random() < 0.5:
            a['buttonPosition'] = rng.choice(['button-inside', 'button-outside', 'no-button', 5])
        out.append({'attrs': a, 'property': rng.choice(['color', 'width', 'radius', 'style'])})
    return out


def services(rng, n):
    out = []
    names = ['facebook', 'x', 'share', 'nope', '', 'mail', 'chain', 'WordPress', 'github']
    for _ in range(n):
        op = rng.choice(['icon', 'name', 'services', 'services', 'services'])
        out.append({'op': op, 'service': rng.choice(names), 'field': rng.choice(['', 'icon', 'name', 'other']),
                    'hook': rng.choice([False, False, True])})
    return out


def gaps(rng, n):
    gaps = ['', '0', '1rem', 'var:preset|spacing|30', 'var:preset|spacing|Large Gap', 'calc(1px)', 'a/*b', 'x=y', 'a&b', 'a}', 'a\\b',
            {'left': '2em', 'top': '1em'}, {'top': '1em'}, {'left': '0'}, {'left': 'var:preset|spacing|40'}, None, 5, False, [], '10px 20px']
    fall = ['0', '1em', '', 'x', 0, None, 'var(--a)']
    return [{'gap': rng.choice(gaps), 'fallback': rng.choice(fall)} for _ in range(n)]


def gallery_blocks(rng, n):
    out = []
    for _ in range(n):
        inner = []
        for _ in range(rng.randrange(0, 4)):
            attrs = {}
            if rng.random() < 0.7:
                attrs['id'] = rng.choice([5, '7', 'a"b', 0])
            if rng.random() < 0.3:
                attrs['data-id'] = 'keep'
            inner.append({'blockName': rng.choice(['core/image', 'core/image', 'core/paragraph']), 'attrs': attrs, 'innerBlocks': []})
        out.append({'block': {'blockName': rng.choice(['core/gallery', 'core/gallery', 'core/group']), 'attrs': {}, 'innerBlocks': inner}})
    return out


def pages(rng, n):
    out = []
    for _ in range(n):
        level = {i: {'id': i, 'title': f't{i}'} for i in rng.sample(range(1, 7), rng.randrange(0, 4))}
        children = {}
        for k in rng.sample(range(1, 9), rng.randrange(0, 5)):
            children[k] = {j: {'id': 10 * k + j} for j in rng.sample(range(k + 1, 10), min(rng.randrange(0, 3), 9 - k))}
        out.append({'level': level, 'children': children})
    return out


RAW = {'property', 'op', 'type', 'case'}


def programs_for(name):
    return [{k: (v if k in RAW else conv(v)) for k, v in item.items()} for item in raw_programs(name)]


def raw_programs(name):
    rng = random.Random(f'block-helpers:{name}:v1')
    n = COUNTS[name]
    if name == 'get_border_color_classes_for_block_core_search':
        return [{'attrs': attrs_for(rng, ['borderColor'], [['style', 'border', 'color']])} for _ in range(n)]
    if name == 'get_color_classes_for_block_core_search':
        return [{'attrs': attrs_for(rng, ['textColor', 'backgroundColor', 'gradient'],
                                    [['style', 'color', 'text'], ['style', 'color', 'background'], ['style', 'color', 'gradient']])} for _ in range(n)]
    if name == 'get_typography_classes_for_block_core_search':
        return [{'attrs': attrs_for(rng, ['fontSize', 'fontFamily'], [])} for _ in range(n)]
    if name == 'apply_block_core_search_border_styles':
        return search_border(rng, n)
    if name in ('block_core_social_link_get_color_classes', 'block_core_social_link_get_color_styles'):
        keys = ['iconColor', 'iconBackgroundColor', 'iconColorValue', 'iconBackgroundColorValue']
        return [{'context': {k: rng.choice(['x', '#fff', '', None, 5]) for k in keys if rng.random() < 0.5}} for _ in range(n)]
    if name == 'block_core_social_link_services':
        return services(rng, n)
    if name in ('block_core_home_link_build_css_colors', 'block_core_navigation_link_build_css_colors'):
        keys = ['textColor', 'backgroundColor']
        if name.startswith('block_core_navigation'):
            keys += ['customTextColor', 'customBackgroundColor', 'overlayTextColor', 'overlayBackgroundColor',
                     'customOverlayTextColor', 'customOverlayBackgroundColor']
        out = []
        for _ in range(n):
            ctx = {k: rng.choice(['x', '#fff', '', None, 5]) for k in keys if rng.random() < 0.35}
            ctx.update(nested(rng, [['style', 'color', 'text'], ['style', 'color', 'background']]))
            item = {'context': ctx}
            if name.startswith('block_core_navigation'):
                item['sub'] = rng.choice([False, True])
            out.append(item)
        return out
    if name == 'block_core_gallery_get_column_gap_value':
        return gaps(rng, n)
    if name == 'block_core_gallery_data_id_backcompatibility':
        return gallery_blocks(rng, n)
    if name == 'block_core_page_list_get_submenu_visibility':
        out = []
        for _ in range(n):
            ctx = {}
            if rng.random() < 0.5:
                ctx['openSubmenusOnClick'] = rng.choice([True, False, 0, 1, None, '', 'x'])
            if rng.random() < 0.5:
                ctx['submenuVisibility'] = rng.choice(['click', 'always', None, 'hover'])
            out.append({'context': ctx})
        return out
    if name == 'block_core_page_list_nest_pages':
        return pages(rng, n)
    if name == 'block_core_latest_posts_migrate_categories':
        out = []
        for _ in range(n):
            attrs = {}
            if rng.random() < 0.8:
                attrs['categories'] = rng.choice(['5', '0', '', '12abc', 'x', [{'id': 3}], 7, None])
            out.append({'block': {'blockName': rng.choice(['core/latest-posts', 'core/latest-posts', 'core/group']), 'attrs': attrs, 'innerBlocks': []}})
        return out
    if name == 'block_core_latest_posts_get_excerpt_length':
        return [{'value': v} for v in [55, 20, None, '12']][:n]
    if name == 'block_core_navigation_link_maybe_urldecode':
        urls = ['https://x.test/?a=b%20c', 'https://x.test/?a=b+c', 'https://x.test/p?q=%E2%9C%93&r=1', 'https://x.test/', '/rel?x=%2F', 'https://x.test/?a=&b=%41',
                'https://x.test/?a[]=%20', 'https://x.test/%20path?z=1', '', '?q=%zz', 'https://x.test/?q=0', 'https://x.test/?%20k=v', 'mailto:a@b.c?subject=a%20b', '#frag%20x', 'https://x.test/?a=1&a=%20']
        return [{'url': rng.choice(urls)} for _ in range(n)]
    if name == 'block_core_navigation_submenu_get_submenu_visibility':
        return programs_for_visibility(rng, n)
    if name == 'block_core_shared_navigation_render_submenu_icon':
        return [{} for _ in range(n)]
    if name == 'wp_latest_comments_draft_or_post_title':
        return [{'title': rng.choice(['Hello', '', '0', 'a & b', 0, None])} for _ in range(n)]
    if name in ('block_core_post_template_uses_featured_image', 'block_core_navigation_get_post_ids'):
        return [{'blocks': [tree(rng, 2) for _ in range(rng.randrange(0, 4))]} for _ in range(n)]
    if name == 'block_core_post_time_to_read_word_count':
        texts = ['', '   ', 'Hello world', '<p>Hello <b>big</b> world</p>', 'a&nbsp;b&#160;c', 'x -- y \u2014 z', 'caf\u00e9 na\u00efve \u65e5\u672c\u8a9e',
                 '<!-- c --> text <!-- d -->', '&amp; &copy; word', 'emoji \U0001F600 here', 'one\ntwo\tthree', '1,2,3 4.5 (x) [y]', '<br/>a<br/>b', 'a\u00adb c', '\u2028 x']
        return [{'text': rng.choice(texts), 'type': rng.choice(['words', 'words', 'characters_excluding_spaces', 'characters_including_spaces', 'bogus', ''])} for _ in range(n)]
    if name == 'block_core_heading_render':
        contents = ['', '0', '<h2>Title</h2>', '<h3 class="a">T</h3>', '<p>x</p><h4>y</h4>', '<div><H1 id=z class="b c">q</H1></div>', 'plain', '<h7>no</h7>', '<h2 class="wp-block-heading">dup</h2>', '<h5 class=>e</h5>', '<!-- c --><h6>f</h6>']
        return [{'content': rng.choice(contents)} for _ in range(n)]
    if name in ('block_core_tabs_generate_tabs_list', 'block_core_tabs_provide_context'):
        out = []
        for _ in range(n):
            panels = []
            for _ in range(rng.randrange(0, 4)):
                attrs = {'anchor': rng.choice(['a1', 'b"2', '', 'x y'])} if rng.random() < 0.4 else {}
                panels.append({'blockName': rng.choice(['core/tab-panel', 'core/tab-panel', 'core/paragraph']), 'attrs': attrs, 'innerBlocks': []})
            inner = [{'blockName': rng.choice(['core/tab-panels', 'core/tab-panels', 'core/tab-list']), 'attrs': {}, 'innerBlocks': panels}]
            if rng.random() < 0.3:
                inner.append({'blockName': 'core/tab-panels', 'attrs': {}, 'innerBlocks': panels[:1]})
            item = {'inner': inner, 'tabs_id': rng.choice(['', 'tabsx', 'a&b'])}
            if name == 'block_core_tabs_provide_context':
                attrs = {'anchor': rng.choice(['named', 'we"ird'])} if rng.random() < 0.5 else {}
                item = {'block': {'blockName': rng.choice(['core/tabs', 'core/tabs', 'core/group']), 'attrs': attrs, 'innerBlocks': inner},
                        'context': rng.choice([{}, {'k': 'v'}])}
            out.append(item)
        return out
    if name == 'block_core_tab_panel_render':
        out = []
        for i in range(n):
            content = rng.choice(['<div class="wp-block-tab-panel">x</div>', '<div class="wp-block-tab-panel" id="given">x</div>', '<div class="other">x</div>',
                                  '<section id class="wp-block-tab-panel"><p>y</p></section>', '', '<div class="wp-block-tab-panel" id="0">z</div>'])
            # The oracle keeps static per-id counters for the life of its process: one case per id.
            out.append({'content': content, 'tabs_id': '' if i == 0 else f'case{i}', 'repeat': 3 if i == 0 else rng.randrange(1, 4)})
        return out
    if name == 'block_core_navigation_parse_blocks_from_menu_items':
        out = []
        for _ in range(n):
            items = []
            count = rng.randrange(0, 6)
            for i in range(count):
                items.append({
                    'ID': i + 1, 'menu_item_parent': rng.choice([0, 0, 0, rng.randrange(1, count + 1), str(rng.randrange(0, count + 1))]) if i else 0,
                    'classes': rng.choice([[], [''], ['menu-item', 'x y'], ['a']]), 'object_id': rng.choice([None, 5, '7', 0, 12]),
                    'object': rng.choice(['custom', 'page', 'category', '']), 'target': rng.choice([None, '', '_blank', '_self']),
                    'xfn': rng.choice([None, '', 'nofollow', 'a b']), 'type': rng.choice([None, 'custom', 'post_type', 'taxonomy', 'a_b_c', '']),
                    'description': rng.choice(['', 'd <b>', None]), 'title': rng.choice(['T', 'A &amp; B', '', 'Q "x"', 'ünï']),
                    'attr_title': rng.choice(['', 'tip', None]), 'url': rng.choice(['https://x.test/', '/rel', '', 'https://x.test/?a=1&b=2'])})
            # a menu can only nest under an item that exists and is not itself: drop cycles by keeping parents lower than the id
            for it in items:
                if isinstance(it['menu_item_parent'], int) and it['menu_item_parent'] >= it['ID']:
                    it['menu_item_parent'] = 0
                if isinstance(it['menu_item_parent'], str) and int(it['menu_item_parent']) >= it['ID']:
                    it['menu_item_parent'] = '0'
            out.append({'items': items})
        return out
    raise KeyError(name)


def programs_for_visibility(rng, n):
    out = []
    for _ in range(n):
        ctx = {}
        if rng.random() < 0.5:
            ctx['openSubmenusOnClick'] = rng.choice([True, False, 0, 1, None, '', 'x'])
        if rng.random() < 0.5:
            ctx['submenuVisibility'] = rng.choice(['click', 'always', None, 'hover'])
        out.append({'context': ctx})
    return out


def tree(rng, depth):
    name = rng.choice(['core/navigation-link', 'core/navigation-submenu', 'core/post-featured-image', 'core/cover', 'core/group', 'core/paragraph'])
    attrs = {}
    if name.startswith('core/navigation'):
        if rng.random() < 0.8:
            attrs['kind'] = rng.choice(['post-type', 'taxonomy', 'custom'])
        if rng.random() < 0.8:
            attrs['id'] = rng.choice([1, 2, 3, 4])
    if name == 'core/cover' and rng.random() < 0.6:
        attrs['useFeaturedImage'] = rng.choice([True, False])
    inner = [tree(rng, depth - 1) for _ in range(rng.randrange(0, 3))] if depth > 0 else []
    return {'blockName': name, 'attrs': attrs, 'innerBlocks': inner}
