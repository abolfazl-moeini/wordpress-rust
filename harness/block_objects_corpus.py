"""Golden inputs for WP_Block_Metadata_Registry, WP_Block_Supports, WP_Block_List, WP_Block, HTML API remaining methods, and Walker_Nav_Menu."""
import random

SCRIPT = 'harness/php/block-objects-golden.php'
COUNTS = {
    'WP_Block_Metadata_Registry::register_collection': 64,
    'WP_Block_Supports::apply_block_supports': 64,
    'WP_Block_List::__construct': 64,
    'WP_Block::__construct': 96,
    'WP_HTML_Attribute_Token::__construct': 48,
    'Walker_Nav_Menu::start_el': 96,
}
SOURCES = {
    'WP_Block_Metadata_Registry::register_collection': 'wp-includes/class-wp-block-metadata-registry.php',
    'WP_Block_Supports::apply_block_supports': 'wp-includes/class-wp-block-supports.php',
    'WP_Block_List::__construct': 'wp-includes/class-wp-block-list.php',
    'WP_Block::__construct': 'wp-includes/class-wp-block.php',
    'WP_HTML_Attribute_Token::__construct': 'wp-includes/html-api/class-wp-html-attribute-token.php',
    'Walker_Nav_Menu::start_el': 'wp-includes/class-walker-nav-menu.php',
}
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': (text if isinstance(text, bytes) else text.encode('utf-8')).hex()}


def arr(pairs):
    def conv(v):
        return hx(v) if isinstance(v, (str, bytes)) else v
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def seq(items):
    return arr(list(enumerate(items)))


def metadata_programs(count, rng):
    out = []
    # Direct static helpers: default_identifier_callback, is_valid_collection_path, register_collection + wrapper + get_metadata + has_metadata + get_collection_block_metadata_files
    for p in [
        '', '0', '/a/b/my-block/block.json', '/a/b/my-block/', '/a/b/my-block',
        'block.json', '/block.json', '/x/y/z/block.json', 'my-dir',
    ]:
        out.append({'mode': 'identifier', 'path': hx(p)})

    for p, roots in [
        ('/wp/wp-includes', ['/wp/wp-includes', '/wp/wp-content']),
        ('/wp', ['/wp/wp-includes', '/wp/wp-content']),
        ('/wp/wp-content/plugins/my-plugin', ['/wp/wp-includes', '/wp/wp-content/plugins']),
        ('/wp/wp-content/plugins', ['/wp/wp-content/plugins']),
        ('/other/dir/blocks', ['/wp/wp-includes', '/wp/wp-content/plugins']),
        ('', ['/wp/wp-includes']),
    ]:
        out.append({'mode': 'valid_path', 'path': hx(p), 'roots': [hx(r) for r in roots]})

    # Full lifecycle using a synthetic collection path under plugins dir
    out.append({
        'mode': 'lifecycle',
        'ops': [
            {'op': 'register_fn', 'path': '__PLUGINS__/my-plug/blocks/', 'manifest': '__MANIFEST__'},
            {'op': 'has', 'target': '__PLUGINS__/my-plug/blocks/alpha/block.json'},
            {'op': 'get', 'target': '__PLUGINS__/my-plug/blocks/alpha/block.json'},
            {'op': 'get', 'target': '__PLUGINS__/my-plug/blocks/beta'},
            {'op': 'get', 'target': '__PLUGINS__/my-plug/blocks/missing'},
            {'op': 'files', 'path': '__PLUGINS__/my-plug/blocks'},
            {'op': 'files', 'path': '__PLUGINS__/unregistered/blocks'},
            {'op': 'register', 'path': '__PLUGINS__', 'manifest': '__MANIFEST__'},
            {'op': 'register', 'path': '__PLUGINS__/bad-manifest/blocks', 'manifest': '__MISSING_MANIFEST__'},
        ],
    })
    while len(out) < count:
        ops = []
        use_filter = rng.choice([False, True])
        paths = [
            '__PLUGINS__/p1/blocks',
            '__PLUGINS__/p1/blocks/',
            '__PLUGINS__/p2/src',
            '__PLUGINS__',
            '__CONTENT__',
            '__WPINC__',
            '__THEMES__/t1/blocks',
        ]
        targets = [
            '__PLUGINS__/p1/blocks/alpha/block.json',
            '__PLUGINS__/p1/blocks/beta',
            '__PLUGINS__/p1/blocks/gamma/block.json',
            '__PLUGINS__/p2/src/alpha',
            '__THEMES__/t1/blocks/beta/block.json',
            '',
        ]
        for _ in range(rng.randrange(3, 8)):
            opk = rng.choice(['register', 'get', 'has', 'files'])
            if opk == 'register':
                ops.append({
                    'op': 'register',
                    'path': rng.choice(paths),
                    'manifest': rng.choice(['__MANIFEST__', '__MANIFEST__', '__MISSING_MANIFEST__']),
                })
            elif opk in ('get', 'has'):
                ops.append({'op': opk, 'target': rng.choice(targets)})
            else:
                ops.append({'op': 'files', 'path': rng.choice(paths[:4])})
        out.append({'mode': 'lifecycle', 'filter_roots': use_filter, 'ops': ops})
    return out


def supports_programs(count, rng):
    out = []
    # Deterministic singleton + init + register_attributes + apply_block_supports
    out.append({
        'mode': 'full',
        'supports': [
            {'name': 'color', 'register_attr': 'reg_color', 'apply': 'apply_color'},
            {'name': 'spacing', 'register_attr': 'reg_spacing', 'apply': 'apply_spacing'},
            {'name': 'empty_only', 'register_attr': None, 'apply': 'apply_empty'},
        ],
        'block_types': [
            {'name': 'my/box', 'supports': arr([('color', True), ('spacing', True)]), 'attributes': arr([('tone', arr([('type', 'string'), ('default', 'warm')]))])},
            {'name': 'my/plain', 'supports': arr([]), 'attributes': None},
        ],
        'render_blocks': [
            None,
            arr([('blockName', 'my/box'), ('attrs', arr([('tone', 'cool')]))]),
            arr([('blockName', 'my/box'), ('attrs', arr([('tone', 123)]))]),
            arr([('blockName', 'my/plain'), ('attrs', arr([]))]),
            arr([('blockName', 'unregistered/x'), ('attrs', arr([]))]),
        ],
    })
    while len(out) < count:
        sups = []
        for nm, ra, ap in rng.sample([
            ('color', 'reg_color', 'apply_color'),
            ('spacing', 'reg_spacing', 'apply_spacing'),
            ('align', None, 'apply_align'),
            ('bad_vals', None, 'apply_mixed_scalars'),
            ('no_apply', 'reg_color', None),
        ], rng.randrange(1, 5)):
            sups.append({'name': nm, 'register_attr': ra, 'apply': ap})
        bts = [
            {'name': 'my/a', 'supports': arr([('color', rng.choice([True, False])), ('spacing', rng.choice([True, False])), ('align', rng.choice([True, False]))]), 'attributes': arr([('tone', arr([('type', 'string'), ('default', 'd1')]))])},
            {'name': 'my/b', 'supports': arr([('color', True)]), 'attributes': None},
        ]
        rbs = []
        for _ in range(rng.randrange(2, 5)):
            rbs.append(rng.choice([
                None,
                arr([('blockName', 'my/a'), ('attrs', arr([('tone', rng.choice(['red', 99, '']))]))]),
                arr([('blockName', 'my/a')]),
                arr([('blockName', 'my/b'), ('attrs', arr([]))]),
                arr([('blockName', 'missing/blk'), ('attrs', arr([]))]),
            ]))
        out.append({'mode': 'full', 'supports': sups, 'block_types': bts, 'render_blocks': rbs})
    return out


def block_list_programs(count, rng):
    out = []
    sample_blocks = [
        arr([('blockName', 'my/a'), ('attrs', arr([('x', 1)])), ('innerBlocks', arr([])), ('innerHTML', '<p>A</p>'), ('innerContent', seq([hx('<p>A</p>')]))]),
        arr([('blockName', 'my/b'), ('attrs', arr([('y', 'hi')])), ('innerBlocks', arr([])), ('innerHTML', '<p>B</p>'), ('innerContent', seq([hx('<p>B</p>')]))]),
        arr([('blockName', 'my/c'), ('attrs', arr([])), ('innerBlocks', arr([])), ('innerHTML', ''), ('innerContent', arr([]))]),
    ]
    while len(out) < count:
        init_n = rng.randrange(0, 4)
        init_blocks = seq([rng.choice(sample_blocks) for _ in range(init_n)])
        ctx = arr([('postId', rng.choice([1, 5, 42])), ('postType', 'post')])
        ops = []
        for _ in range(rng.randrange(4, 12)):
            opk = rng.choice(['count', 'exists', 'get', 'set_idx', 'set_append', 'unset', 'iterate', 'rewind', 'key', 'valid', 'current', 'next'])
            if opk in ('exists', 'unset'):
                ops.append({'op': opk, 'offset': rng.choice([0, 1, 2, 5])})
            elif opk == 'get':
                ops.append({'op': 'get', 'offset': rng.choice([0, 1, 2])})
            elif opk == 'set_idx':
                ops.append({'op': 'set', 'offset': rng.choice([0, 1, 3]), 'val': rng.choice(sample_blocks)})
            elif opk == 'set_append':
                ops.append({'op': 'set', 'offset': None, 'val': rng.choice(sample_blocks)})
            else:
                ops.append({'op': opk})
        out.append({'blocks': init_blocks, 'context': ctx, 'ops': ops})
    return out


def wp_block_programs(count, rng):
    out = []
    # 1. wp_normalize_remote_block_pattern cases (16)
    for pat in [
        arr([]),
        arr([('title', 'P'), ('block_types', seq([hx('core/paragraph')])), ('viewport_width', 1200)]),
        arr([('block_types', None), ('viewport_width', 0), ('content', 'x')]),
        arr([('block_types', seq([])), ('blockTypes', seq([hx('old')]))]),
        arr([('viewport_width', 800)]),
        arr([('title', 'Plain'), ('content', '<p>hi</p>')]),
        arr([('block_types', ''), ('viewport_width', None)]),
        None,
    ]:
        out.append({'mode': 'normalize_pattern', 'pattern': pat})
    # 2. _excerpt_render_inner_blocks cases (16)
    for _ in range(16):
        allowed = [hx(b) for b in rng.sample(['core/paragraph', 'core/heading', 'core/group', 'core/columns'], rng.randrange(1, 4))]
        children = []
        for _ in range(rng.randrange(1, 4)):
            bname = rng.choice(['core/paragraph', 'core/heading', 'core/group', 'core/image'])
            vis = rng.choice([None, True, False])
            meta = arr([('blockVisibility', vis)]) if vis is not None else arr([])
            attrs = arr([('metadata', meta)]) if vis is not None else arr([])
            nested = []
            if bname == 'core/group' and rng.random() < 0.7:
                nested = [arr([
                    ('blockName', rng.choice(['core/paragraph', 'core/image'])),
                    ('attrs', arr([('metadata', arr([('blockVisibility', rng.choice([True, False]))]))])),
                    ('innerBlocks', arr([])),
                    ('innerHTML', '<p>Nested</p>'),
                    ('innerContent', seq([hx('<p>Nested</p>')])),
                ])]
            children.append(arr([
                ('blockName', bname),
                ('attrs', attrs),
                ('innerBlocks', seq(nested)),
                ('innerHTML', f'<p>{bname}</p>'),
                ('innerContent', seq([hx(f'<p>{bname}</p>')])),
            ]))
        parsed = arr([('blockName', 'core/columns'), ('attrs', arr([])), ('innerBlocks', seq(children)), ('innerHTML', ''), ('innerContent', arr([]))])
        out.append({'mode': 'excerpt_inner', 'parsed': parsed, 'allowed': seq(allowed)})
    # 3. WP_Block::replace_html + get_block_bindings_processor + replace_rich_text cases (24)
    html_cases = [
        ('<p>Old text</p>', 'content', 'rich-text', 'p', None, 'New <strong>bold</strong><script>bad</script>', []),
        ('<h2 class="x">Old</h2>', 'content', 'rich-text', 'h1,h2,h3', None, 'Updated Heading', []),
        ('<div><span>Keep</span><p>Old</p></div>', 'content', 'html', 'p', None, 'Replaced', []),
        ('<li>Item text<ul><li>Child</li></ul></li>', 'content', 'rich-text', 'li', None, 'Bound item', [13]),
        ('<li><ul><li>Child</li></ul></li>', 'content', 'rich-text', 'li', None, 'Prepended', [4]),
        ('<figure><img src="old.jpg" alt="old"/></figure>', 'url', 'attribute', 'img', 'src', 'https://example.com/new.jpg', []),
        ('<figure><img src="old.jpg" alt="old"/></figure>', 'alt', 'attribute', 'img', 'alt', 'New "alt"', []),
        ('<div><a href="https://old.example">Go</a></div>', 'url', 'attribute', 'a', 'href', 'https://new.example', []),
        ('<div>no matching tag</div>', 'content', 'rich-text', 'p', None, 'Val', []),
        ('<div>no img</div>', 'url', 'attribute', 'img', 'src', 'x.jpg', []),
        ('<br/>', 'content', 'rich-text', 'br', None, 'Void', []),
        ('<p>Unclosed', 'content', 'rich-text', 'p', None, 'Val', []),
        ('<p>Untouched</p>', 'missing_attr', 'rich-text', 'p', None, 'Val', []),
        ('<p>Other source</p>', 'content', 'unknown', 'p', None, 'Val', []),
    ]
    for html, attr_name, src_kind, sel, attr_attr, val, offsets in html_cases:
        out.append({
            'mode': 'replace_html',
            'html': hx(html),
            'attr_name': hx(attr_name),
            'source_kind': hx(src_kind),
            'selector': hx(sel),
            'attr_attr': hx(attr_attr) if attr_attr is not None else None,
            'val': hx(val),
            'offsets': offsets,
        })
    # 4. WP_Block::__construct, refresh_context_dependents, refresh_parsed_block_dependents, __get, process_block_bindings
    while len(out) < count:
        btype = rng.choice(['core/paragraph', 'core/image', 'my/container', 'unregistered/x'])
        avail_ctx = arr([('postId', rng.choice([5, 12])), ('postType', 'post'), ('extra', 'e')])
        bindings_kind = rng.choice(['none', 'direct', 'pattern_overrides', 'unknown_src', 'unsupported_attr'])
        if bindings_kind == 'direct':
            if btype == 'core/paragraph':
                bmap = arr([('content', arr([('source', 'my/src'), ('args', arr([('key', 'k1')]))]))])
            elif btype == 'core/image':
                bmap = arr([('url', arr([('source', 'my/src'), ('args', arr([('key', 'u1')]))])), ('alt', arr([('source', 'my/src'), ('args', arr([('key', 'a1')]))]))])
            else:
                bmap = arr([('content', arr([('source', 'my/src')]))])
            attrs = arr([('metadata', arr([('bindings', bmap), ('name', 'Bound')])), ('count', rng.choice([7, 'bad']))])
        elif bindings_kind == 'pattern_overrides':
            bmap = arr([('__default', arr([('source', 'core/pattern-overrides')]))])
            attrs = arr([('metadata', arr([('bindings', bmap), ('name', 'PO')]))])
        elif bindings_kind == 'unknown_src':
            bmap = arr([('content', arr([('source', 'nope/missing')]))])
            attrs = arr([('metadata', arr([('bindings', bmap)]))])
        elif bindings_kind == 'unsupported_attr':
            bmap = arr([('notSupported', arr([('source', 'my/src')]))])
            attrs = arr([('metadata', arr([('bindings', bmap)]))])
        else:
            attrs = arr([('count', rng.choice([3, 'bad'])), ('provided', 'pv')])
        inner = []
        if rng.random() < 0.6:
            inner.append(arr([
                ('blockName', 'core/paragraph'),
                ('attrs', arr([])),
                ('innerBlocks', arr([])),
                ('innerHTML', '<p>Child</p>'),
                ('innerContent', seq([hx('<p>Child</p>')])),
            ]))
        parsed = arr([
            ('blockName', btype),
            ('attrs', attrs),
            ('innerBlocks', seq(inner)),
            ('innerHTML', '<p>Main</p>'),
            ('innerContent', seq([hx('<p>Main</p>')])),
        ])
        out.append({
            'mode': 'block_instance',
            'parsed': parsed,
            'available_context': avail_ctx,
            'mutate_context': rng.choice([False, True]),
            'mutate_parsed': rng.choice([False, True]),
        })
    return out


def html_api_programs(count, rng):
    out = []
    # Wakeup tests for TagProcessor, OpenElements, Token
    out.append({'kind': 'wakeup_tag_processor'})
    out.append({'kind': 'wakeup_open_elements'})
    out.append({'kind': 'wakeup_token'})
    # has_element_in_select_scope
    for tag in ['p', 'select', 'option', 'div', '']:
        out.append({'kind': 'select_scope', 'tag': hx(tag)})
    # __toString on WP_HTML_Tag_Processor
    for html, attr, val in [
        ('<div class="a">hi</div>', 'id', 'x1'),
        ('<p>plain</p>', None, None),
        ('<a href="http://a.test">link</a>', 'target', '_blank'),
        ('<input type="text">', 'disabled', True),
        ('<span data-k="1"></span>', 'data-k', '2'),
        ('', 'id', 'x'),
    ]:
        out.append({'kind': 'to_string', 'html': hx(html), 'attr': hx(attr) if attr else None, 'val': hx(val) if isinstance(val, str) else val})
    # WP_HTML_Attribute_Token & WP_HTML_Text_Replacement constructors
    while len(out) < count:
        if rng.random() < 0.5:
            out.append({
                'kind': 'attr_token',
                'name': hx(rng.choice(['class', 'id', 'data-x', 'disabled', ''])),
                'value_start': rng.randrange(0, 50),
                'value_length': rng.randrange(0, 20),
                'start': rng.randrange(0, 50),
                'length': rng.randrange(0, 30),
                'is_true': rng.choice([True, False]),
            })
        else:
            out.append({
                'kind': 'text_replacement',
                'start': rng.randrange(0, 100),
                'length': rng.randrange(0, 50),
                'text': hx(rng.choice(['', 'hello', '<b>tag</b>', 'a&b"c'])),
            })
    return out


def nav_menu_programs(count, rng):
    out = []
    # 1. _nav_menu_item_id_use_once sequences (16)
    for _ in range(16):
        calls = []
        ids = [10, 20, 30, '10', 10]
        for _ in range(rng.randrange(2, 6)):
            i = rng.choice(ids)
            calls.append({'id_str': hx(f'menu-item-{i}'), 'item_id': i if isinstance(i, int) else hx(i)})
        out.append({'mode': 'id_use_once', 'calls': calls})
    # 2. wp_nav_menu_remove_menu_item_has_children_class (24)
    for _ in range(24):
        classes = seq([hx(c) for c in rng.sample(['menu-item', 'menu-item-has-children', 'current', 'extra'], rng.randrange(1, 4))])
        args_depth = rng.choice([False, None, -1, 0, 1, 2, 3])
        depth = rng.choice([False, 0, 1, 2, 3])
        out.append({'mode': 'remove_has_children', 'classes': classes, 'args_depth': args_depth, 'depth': depth})
    # 3. Walker_Nav_Menu::build_atts (12)
    for _ in range(12):
        pairs = []
        for k in rng.sample(['href', 'class', 'id', 'target', 'rel', 'title', 'aria-current', 'data-x'], rng.randrange(1, 5)):
            if k == 'href':
                v = rng.choice([hx('https://example.com/a?b=1&c=2'), hx('javascript:alert(1)'), hx(''), False, None])
            else:
                v = rng.choice([hx('val "q" & <x>'), hx('plain'), hx(''), False, True, 0, 5, None])
            pairs.append((k, v))
        out.append({'mode': 'build_atts', 'atts': arr(pairs)})
    # 4. Walker_Nav_Menu start_lvl / end_lvl / start_el / end_el
    while len(out) < count:
        spacing = rng.choice(['preserve', 'discard', 'other'])
        args = arr([
            ('item_spacing', spacing),
            ('before', rng.choice(['', '<span>'])),
            ('after', rng.choice(['', '</span>'])),
            ('link_before', rng.choice(['', '<b>'])),
            ('link_after', rng.choice(['', '</b>'])),
        ])
        depth = rng.choice([0, 1, 2])
        url = rng.choice(['https://example.com/page/', 'https://example.com/privacy/', '', 'javascript:void(0)'])
        title = rng.choice(['About Us', 'Privacy Policy', '<b>Bold</b>', ''])
        attr_title = rng.choice(['', 'About Us', '  about us  ', 'Different Tooltip', 'Title "q"'])
        item = arr([
            ('ID', rng.choice([10, 42, 99])),
            ('title', title),
            ('url', url),
            ('target', rng.choice(['', '_blank'])),
            ('xfn', rng.choice(['', 'nofollow', 'noopener'])),
            ('attr_title', attr_title),
            ('current', rng.choice([True, False])),
            ('classes', seq([hx(c) for c in rng.choice([['menu-item', 'custom'], [], ['', 'active']])])),
        ])
        out.append({
            'mode': 'walker',
            'privacy_url': hx('https://example.com/privacy/'),
            'depth': depth,
            'args': args,
            'item': item,
            'filter_hooks': rng.choice([False, True]),
        })
    return out


def programs_for(name):
    rng = random.Random(f'block-objects:{name}:v1')
    count = COUNTS[name]
    if name == 'WP_Block_Metadata_Registry::register_collection':
        return metadata_programs(count, rng)
    if name == 'WP_Block_Supports::apply_block_supports':
        return supports_programs(count, rng)
    if name == 'WP_Block_List::__construct':
        return block_list_programs(count, rng)
    if name == 'WP_Block::__construct':
        return wp_block_programs(count, rng)
    if name == 'WP_HTML_Attribute_Token::__construct':
        return html_api_programs(count, rng)
    if name == 'Walker_Nav_Menu::start_el':
        return nav_menu_programs(count, rng)
    raise KeyError(name)
