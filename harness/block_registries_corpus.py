"""Golden inputs for WordPress 7.1.4 block registries, bindings, editor context, parser parts and block type classes."""
import random

SCRIPT = 'harness/php/block-registries-golden.php'
COUNTS = {
    'WP_Block_Styles_Registry::register': 96,
    'WP_Block_Pattern_Categories_Registry::register': 96,
    'WP_Block_Patterns_Registry::register': 96,
    'WP_Block_Bindings_Registry::register': 96,
    'WP_Block_Editor_Context::__construct': 48,
    'WP_Block_Parser::freeform': 96,
    'WP_Block_Type_Registry::register': 128,
}
SOURCES = {
    'WP_Block_Styles_Registry::register': 'wp-includes/class-wp-block-styles-registry.php',
    'WP_Block_Pattern_Categories_Registry::register': 'wp-includes/class-wp-block-pattern-categories-registry.php',
    'WP_Block_Patterns_Registry::register': 'wp-includes/class-wp-block-patterns-registry.php',
    'WP_Block_Bindings_Registry::register': 'wp-includes/class-wp-block-bindings-registry.php',
    'WP_Block_Editor_Context::__construct': 'wp-includes/class-wp-block-editor-context.php',
    'WP_Block_Parser::freeform': 'wp-includes/class-wp-block-parser.php',
    'WP_Block_Type_Registry::register': 'wp-includes/class-wp-block-type-registry.php',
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


BLOCK_NAMES = [
    'core/paragraph', 'core/image', 'core/group', 'my-plugin/card',
    'my-plugin/hero-1', 'Invalid/Upper', 'no-namespace', 'a/b/c',
    'my_plugin/bad_under', '', 'core/', '/paragraph', 'a-1/b-2',
    'bad<tag>/x', 'A/b',
]
STYLE_NAMES = ['outline', 'fill', 'is-large', 'has space', '', '0', 'rounded-2']
LABELS = ['Outline', 'Fill', '', '0', None, False, 0, 'Custom Label']
ACTIONS = [None, 'init', 'admin_init', 'current_screen', 'wp_loaded']


def styles_programs(count, rng):
    out = []
    # Deterministic edge-case program first: covers get_instance + register/unregister_block_style wrappers.
    out.append({
        'mode': 'singleton',
        'ops': [
            {'op': 'register_fn', 'block': hx('wprs-test/b1'), 'props': arr([('name', 's1'), ('label', 'Style 1')])},
            {'op': 'is_registered', 'block': hx('wprs-test/b1'), 'style': hx('s1')},
            {'op': 'get_registered', 'block': hx('wprs-test/b1'), 'style': hx('s1')},
            {'op': 'get_for_block', 'block': hx('wprs-test/b1')},
            {'op': 'unregister_fn', 'block': hx('wprs-test/b1'), 'style': hx('s1')},
            {'op': 'is_registered', 'block': hx('wprs-test/b1'), 'style': hx('s1')},
            {'op': 'unregister_fn', 'block': hx('wprs-test/b1'), 'style': hx('s1')},
            {'op': 'register_fn', 'block': seq([hx('wprs-test/b1'), hx('wprs-test/b2')]), 'props': arr([('name', 'multi')])},
            {'op': 'get_registered', 'block': hx('wprs-test/b2'), 'style': hx('multi')},
            {'op': 'unregister_fn', 'block': hx('wprs-test/b1'), 'style': hx('multi')},
            {'op': 'unregister_fn', 'block': hx('wprs-test/b2'), 'style': hx('multi')},
        ],
    })
    while len(out) < count:
        ops = []
        for _ in range(rng.randrange(3, 10)):
            kind = rng.choice(['register', 'register', 'unregister', 'get_registered', 'get_for_block', 'get_all', 'is_registered'])
            if kind == 'register':
                bkind = rng.choice(['str', 'str', 'arr', 'empty_arr', 'int', 'null', 'bool'])
                if bkind == 'str':
                    block = hx(rng.choice(BLOCK_NAMES[:5]))
                elif bkind == 'arr':
                    block = seq([hx(b) for b in rng.sample(BLOCK_NAMES[:5], rng.randrange(1, 4))])
                elif bkind == 'empty_arr':
                    block = seq([])
                elif bkind == 'int':
                    block = 42
                elif bkind == 'null':
                    block = None
                else:
                    block = True
                pkind = rng.choice(['ok', 'ok', 'no_label', 'empty_label', 'bad_name', 'missing_name', 'space_name', 'extra'])
                if pkind == 'ok':
                    props = arr([('name', rng.choice(STYLE_NAMES[:3])), ('label', rng.choice(LABELS[:2])), ('is_default', rng.choice([True, False]))])
                elif pkind == 'no_label':
                    props = arr([('name', rng.choice(STYLE_NAMES[:3])), ('inline_style', '.wp-block { color: red; }')])
                elif pkind == 'empty_label':
                    props = arr([('name', rng.choice(STYLE_NAMES[:3])), ('label', rng.choice(LABELS[2:7]))])
                elif pkind == 'bad_name':
                    props = arr([('name', rng.choice([None, 123, True, seq([])]))])
                elif pkind == 'missing_name':
                    props = arr([('label', 'Only Label')])
                elif pkind == 'space_name':
                    props = arr([('name', 'bad name'), ('label', 'Bad')])
                else:
                    props = arr([('name', rng.choice(STYLE_NAMES[:3])), ('style_handle', 'my-handle'), ('style_data', arr([('color', arr([('text', '#000')]))]))])
                ops.append({'op': 'register', 'block': block, 'props': props})
            elif kind == 'unregister':
                ops.append({'op': 'unregister', 'block': rng.choice([hx(rng.choice(BLOCK_NAMES[:5])), None]), 'style': rng.choice([hx(rng.choice(STYLE_NAMES[:4])), None])})
            elif kind == 'get_registered':
                ops.append({'op': 'get_registered', 'block': rng.choice([hx(rng.choice(BLOCK_NAMES[:5])), None]), 'style': rng.choice([hx(rng.choice(STYLE_NAMES[:4])), None])})
            elif kind == 'get_for_block':
                ops.append({'op': 'get_for_block', 'block': rng.choice([hx(rng.choice(BLOCK_NAMES[:5])), None])})
            elif kind == 'is_registered':
                ops.append({'op': 'is_registered', 'block': rng.choice([hx(rng.choice(BLOCK_NAMES[:5])), None]), 'style': rng.choice([hx(rng.choice(STYLE_NAMES[:4])), None])})
            else:
                ops.append({'op': 'get_all'})
        out.append({'mode': 'fresh', 'ops': ops})
    return out


def pattern_categories_programs(count, rng):
    out = []
    out.append({
        'mode': 'singleton',
        'ops': [
            {'op': 'register_fn', 'action': None, 'name': hx('wprs-test-cat'), 'props': arr([('label', 'Test Cat'), ('description', 'Desc')])},
            {'op': 'is_registered', 'name': hx('wprs-test-cat')},
            {'op': 'get_registered', 'name': hx('wprs-test-cat')},
            {'op': 'unregister_fn', 'name': hx('wprs-test-cat')},
            {'op': 'is_registered', 'name': hx('wprs-test-cat')},
            {'op': 'unregister_fn', 'name': hx('wprs-test-cat')},
        ],
    })
    cats = ['featured', 'headers', 'footers', 'wprs/custom', '0', '']
    while len(out) < count:
        ops = []
        for _ in range(rng.randrange(3, 10)):
            kind = rng.choice(['register', 'register', 'unregister', 'get_registered', 'get_all', 'is_registered'])
            if kind == 'register':
                name = rng.choice([hx(rng.choice(cats)), hx(rng.choice(cats)), None, 123, True, seq([])])
                pkind = rng.choice(['normal', 'with_desc', 'override_name', 'int_keys', 'empty'])
                if pkind == 'normal':
                    props = arr([('label', 'My Label')])
                elif pkind == 'with_desc':
                    props = arr([('label', 'L2'), ('description', 'D2')])
                elif pkind == 'override_name':
                    props = arr([('name', 'overridden'), ('label', 'L3')])
                elif pkind == 'int_keys':
                    props = arr([(0, 'a'), (5, 'b'), ('label', 'Int')])
                else:
                    props = arr([])
                ops.append({'op': 'register', 'action': rng.choice(ACTIONS), 'name': name, 'props': props})
            elif kind == 'unregister':
                ops.append({'op': 'unregister', 'name': rng.choice([hx(rng.choice(cats)), None])})
            elif kind == 'get_registered':
                ops.append({'op': 'get_registered', 'name': rng.choice([hx(rng.choice(cats)), None])})
            elif kind == 'get_all':
                ops.append({'op': 'get_all', 'outside': rng.choice([False, True])})
            else:
                ops.append({'op': 'is_registered', 'name': rng.choice([hx(rng.choice(cats)), None])})
        out.append({'mode': 'fresh', 'ops': ops})
    return out


def patterns_programs(count, rng):
    out = []
    # Singleton wrapper functions + get_instance
    out.append({
        'mode': 'singleton',
        'ops': [
            {'op': 'register_fn', 'action': None, 'name': hx('wprs-test/pat-1'), 'props': arr([('title', 'Pat 1'), ('content', '<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->')])},
            {'op': 'is_registered', 'name': hx('wprs-test/pat-1')},
            {'op': 'get_registered', 'name': hx('wprs-test/pat-1')},
            {'op': 'unregister_fn', 'name': hx('wprs-test/pat-1')},
            {'op': 'is_registered', 'name': hx('wprs-test/pat-1')},
            {'op': 'unregister_fn', 'name': hx('wprs-test/pat-1')},
        ],
    })
    # filePath lazy loading + first-vs-second get_registered + outside_init
    out.append({
        'mode': 'fresh',
        'ops': [
            {'op': 'register', 'action': 'admin_init', 'name': hx('my/file-pat'), 'props': arr([('title', 'From File'), ('filePath', '__FIXTURE_HTML__')])},
            {'op': 'get_registered', 'name': hx('my/file-pat')},
            {'op': 'get_registered', 'name': hx('my/file-pat')},
            {'op': 'get_all', 'outside': True},
            {'op': 'get_all', 'outside': True},
            {'op': 'get_all', 'outside': False},
        ],
    })
    # __wakeup edge cases
    for raw in [
        arr([]),
        None,
        False,
        hx('not-an-array'),
        123,
        arr([('p1', arr([('title', 'T'), ('content', 'C'), ('name', 'p1')]))]),
        arr([('p1', hx('not-array-item'))]),
        arr([('p1', 42)]),
    ]:
        out.append({'mode': 'wakeup', 'raw': raw})

    pats = ['my/pat-a', 'my/pat-b', 'core/demo', '0', '']
    contents = [
        '<!-- wp:paragraph --><p>Hello</p><!-- /wp:paragraph -->',
        '<!-- wp:group --><div><!-- wp:paragraph --><p>A</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        'plain text',
        '',
    ]
    while len(out) < count:
        ops = []
        hook = rng.choice([False, True])
        for _ in range(rng.randrange(3, 9)):
            kind = rng.choice(['register', 'register', 'unregister', 'get_registered', 'get_all', 'is_registered'])
            if kind == 'register':
                name = rng.choice([hx(rng.choice(pats)), hx(rng.choice(pats)), None, 7, seq([])])
                pkind = rng.choice(['ok', 'ok', 'file', 'override_name', 'no_title', 'bad_title', 'no_content', 'bad_content'])
                if pkind == 'ok':
                    props = arr([('title', 'Title'), ('content', rng.choice(contents)), ('categories', seq([hx('text')]))])
                elif pkind == 'file':
                    props = arr([('title', 'FilePat'), ('filePath', '__FIXTURE_HTML__')])
                elif pkind == 'override_name':
                    props = arr([('name', 'ignored'), ('title', 'T'), ('content', 'C')])
                elif pkind == 'no_title':
                    props = arr([('content', 'C')])
                elif pkind == 'bad_title':
                    props = arr([('title', 99), ('content', 'C')])
                elif pkind == 'no_content':
                    props = arr([('title', 'T')])
                else:
                    props = arr([('title', 'T'), ('content', 123)])
                ops.append({'op': 'register', 'action': rng.choice(ACTIONS), 'name': name, 'props': props})
            elif kind == 'unregister':
                ops.append({'op': 'unregister', 'name': rng.choice([hx(rng.choice(pats)), None])})
            elif kind == 'get_registered':
                ops.append({'op': 'get_registered', 'name': rng.choice([hx(rng.choice(pats)), None])})
            elif kind == 'get_all':
                ops.append({'op': 'get_all', 'outside': rng.choice([False, True])})
            else:
                ops.append({'op': 'is_registered', 'name': rng.choice([hx(rng.choice(pats)), None])})
        out.append({'mode': 'fresh', 'hook': hook, 'ops': ops})
    return out


def bindings_programs(count, rng):
    out = []
    # Singleton wrapper functions + get_block_bindings_supported_attributes + source __wakeup
    out.append({
        'mode': 'singleton',
        'ops': [
            {'op': 'register_fn', 'name': hx('wprs-test/src-1'), 'props': arr([('label', 'Src 1'), ('get_value_callback', 'cb_key'), ('uses_context', seq([hx('postId')]))])},
            {'op': 'get_fn', 'name': hx('wprs-test/src-1')},
            {'op': 'has_in_all_fn', 'name': hx('wprs-test/src-1')},
            {'op': 'get_value', 'name': hx('wprs-test/src-1'), 'args': arr([('key', 'alpha')]), 'block': hx('blk'), 'attr': hx('content'), 'filter': False},
            {'op': 'get_value', 'name': hx('wprs-test/src-1'), 'args': arr([('key', 'alpha')]), 'block': hx('blk'), 'attr': hx('content'), 'filter': True},
            {'op': 'unregister_fn', 'name': hx('wprs-test/src-1')},
            {'op': 'get_fn', 'name': hx('wprs-test/src-1')},
            {'op': 'unregister_fn', 'name': hx('wprs-test/src-1')},
        ],
    })
    # Source __wakeup throws LogicException
    out.append({'mode': 'source_wakeup'})
    # Registry __wakeup cases
    for raw in [arr([]), None, False, hx('bad'), 5, arr([('a/b', 'source_obj')]), arr([('a/b', hx('not_source'))])]:
        out.append({'mode': 'registry_wakeup', 'raw': raw})
    # get_block_bindings_supported_attributes across all known & unknown block types + filters
    for bt in ['core/paragraph', 'core/heading', 'core/list-item', 'core/image', 'core/button', 'core/post-date', 'core/navigation-link', 'core/navigation-submenu', 'core/group', 'custom/x', '']:
        for filt in ['none', 'global', 'specific', 'both']:
            out.append({'mode': 'supported_attrs', 'block_type': hx(bt), 'filter': filt})

    names = ['my-plugin/src-a', 'my-plugin/src-b', 'a/b', 'Bad/Upper', 'no-slash', 'a/b/c', 'bad_under/x', 'x/y-1', '']
    while len(out) < count:
        ops = []
        for _ in range(rng.randrange(3, 9)):
            kind = rng.choice(['register', 'register', 'unregister', 'get_registered', 'get_all', 'is_registered', 'get_value'])
            if kind == 'register':
                name = hx(rng.choice(names))
                pkind = rng.choice(['ok', 'ok', 'with_ctx', 'no_label', 'no_cb', 'bad_cb', 'bad_ctx', 'extra_prop', 'int_key_prop'])
                if pkind == 'ok':
                    props = arr([('label', 'L'), ('get_value_callback', rng.choice(['cb_key', 'cb_const']))])
                elif pkind == 'with_ctx':
                    props = arr([('label', 'L2'), ('get_value_callback', 'cb_key'), ('uses_context', seq([hx('postId'), hx('postType')]))])
                elif pkind == 'no_label':
                    props = arr([('get_value_callback', 'cb_key')])
                elif pkind == 'no_cb':
                    props = arr([('label', 'L')])
                elif pkind == 'bad_cb':
                    props = arr([('label', 'L'), ('get_value_callback', 'not_callable')])
                elif pkind == 'bad_ctx':
                    props = arr([('label', 'L'), ('get_value_callback', 'cb_key'), ('uses_context', 'not-array')])
                elif pkind == 'extra_prop':
                    props = arr([('label', 'L'), ('get_value_callback', 'cb_key'), ('bogus', 1)])
                else:
                    props = arr([(0, 'x'), ('label', 'L'), ('get_value_callback', 'cb_key')])
                ops.append({'op': 'register', 'name': name, 'props': props})
            elif kind == 'unregister':
                ops.append({'op': 'unregister', 'name': hx(rng.choice(names[:4]))})
            elif kind == 'get_registered':
                ops.append({'op': 'get_registered', 'name': hx(rng.choice(names[:4]))})
            elif kind == 'is_registered':
                ops.append({'op': 'is_registered', 'name': rng.choice([hx(rng.choice(names[:4])), None])})
            elif kind == 'get_value':
                ops.append({'op': 'get_value', 'name': hx(rng.choice(names[:3])), 'args': arr([('key', rng.choice(['k1', 'k2', '']))]), 'block': hx('b'), 'attr': hx(rng.choice(['content', 'url'])), 'filter': rng.choice([False, True])})
            else:
                ops.append({'op': 'get_all'})
        out.append({'mode': 'fresh', 'ops': ops})
    return out


def editor_context_programs(count, rng):
    out = [
        {'settings': arr([])},
        {'settings': arr([('name', 'core/edit-site')])},
        {'settings': arr([('name', 'core/edit-widgets'), ('post', 42)])},
        {'settings': arr([('name', None), ('post', None)])},
        {'settings': arr([('name', ''), ('post', 'p'), ('ignored', 99)])},
    ]
    names = ['core/edit-post', 'core/edit-site', 'core/edit-widgets', 'core/customize-widgets', '', '0', None, 7]
    posts = [None, 0, 1, 5, 'post-obj', arr([('ID', 9)])]
    while len(out) < count:
        pairs = []
        if rng.random() < 0.7:
            pairs.append(('name', rng.choice(names)))
        if rng.random() < 0.7:
            pairs.append(('post', rng.choice(posts)))
        if rng.random() < 0.4:
            pairs.append(('extra', rng.choice([1, 'x', None])))
        out.append({'settings': arr(pairs)})
    return out


def parser_parts_programs(count, rng):
    out = []
    docs = [
        'hello world',
        '0',
        '',
        'before <!-- wp:a -->mid<!-- wp:b /-->after<!-- /wp:a --> tail',
        'abcdef0123456789',
        '0<!-- wp:x /-->0',
    ]
    # Direct WP_Block_Parser_Block + WP_Block_Parser_Frame constructor cases
    for i in range(16):
        out.append({
            'kind': 'block_frame',
            'name': rng.choice([None, hx('core/paragraph'), hx('my/b'), hx('')]),
            'attrs': arr([('a', 1)]) if i % 2 else arr([]),
            'inner_html': hx(rng.choice(['', '<p>hi</p>', '0'])),
            'token_start': rng.choice([0, 5, 12]),
            'token_length': rng.choice([0, 4, 15]),
            'prev_offset': rng.choice([None, 0, 20]),
            'leading_html_start': rng.choice([None, 0, 3]),
        })
    # Direct WP_Block_Parser::freeform + add_freeform
    for i in range(32):
        doc = rng.choice(docs)
        offset = rng.randrange(0, len(doc) + 1)
        length = rng.choice([None, 0, 1, 3, 50, -1, -3])
        out.append({'kind': 'freeform', 'doc': hx(doc), 'offset': offset, 'length': length})
    # Direct WP_Block_Parser::add_inner_block + add_block_from_stack
    while len(out) < count:
        doc = rng.choice(docs[3:])
        doc_len = len(doc)
        t_start = rng.randrange(0, max(1, doc_len // 3))
        t_len = rng.randrange(1, max(2, min(6, doc_len - t_start + 1)))
        prev = t_start + t_len
        child_start = rng.randrange(prev, max(prev + 1, doc_len))
        child_len = rng.randrange(0, max(1, doc_len - child_start + 1))
        last_off = rng.choice([None, 0, min(doc_len, child_start + child_len)])
        end_off = rng.choice([None, min(doc_len, max(child_start + child_len, prev))])
        leading = rng.choice([None, 0]) if t_start > 0 else None
        out.append({
            'kind': 'stack_ops',
            'doc': hx(doc),
            'parent_name': hx('core/group'),
            'child_name': hx('core/paragraph'),
            't_start': t_start,
            't_len': t_len,
            'leading': leading,
            'child_start': child_start,
            'child_len': child_len,
            'last_off': last_off,
            'end_off': end_off,
        })
    return out


def block_type_programs(count, rng):
    out = []
    # 1. Singleton register_block_type / unregister_block_type / get_instance
    out.append({
        'mode': 'singleton',
        'ops': [
            {'op': 'register_fn', 'name': hx('wprs-test/bt-1'), 'args': arr([('title', 'BT 1'), ('editor_script', 'ed-1'), ('render_callback', 'cb_render')])},
            {'op': 'is_registered', 'name': hx('wprs-test/bt-1')},
            {'op': 'get_registered', 'name': hx('wprs-test/bt-1')},
            {'op': 'unregister_fn', 'name': hx('wprs-test/bt-1')},
            {'op': 'is_registered', 'name': hx('wprs-test/bt-1')},
            {'op': 'unregister_fn', 'name': hx('wprs-test/bt-1')},
        ],
    })
    # 2. Registry __wakeup cases
    for raw in [arr([]), None, False, hx('bad'), 5, arr([('a/b', 'bt_obj')]), arr([('a/b', hx('not_bt'))])]:
        out.append({'mode': 'wakeup', 'raw': raw})
    # 3. Comprehensive WP_Block_Type magic properties, set_props, render, is_dynamic, get_attributes, get_variations, get_uses_context
    for _ in range(48):
        dep_props = ['editor_script', 'script', 'view_script', 'editor_style', 'style']
        init_kind = rng.choice(['array', 'query_str', 'with_dep', 'with_cb', 'with_attrs', 'with_vars'])
        if init_kind == 'array':
            args = arr([('title', 'My Block'), ('api_version', 3), ('uses_context', seq([hx('postId')]))])
        elif init_kind == 'query_str':
            args = hx('title=FromQuery&category=widgets&description=Hello')
        elif init_kind == 'with_dep':
            dp = rng.choice(dep_props)
            args = arr([(dp, rng.choice([hx('h1'), seq([hx('h1'), hx('h2')]), seq([hx('h1'), 123, hx('h2')]), 42]))])
        elif init_kind == 'with_cb':
            args = arr([
                ('render_callback', rng.choice(['cb_render', 'cb_empty', 'not_callable', None])),
                ('attributes', arr([
                    ('count', arr([('type', 'integer'), ('default', 5)])),
                    ('label', arr([('type', 'string'), ('default', 'hi')])),
                    ('flag', arr([('type', 'boolean')])),
                ])),
            ])
        elif init_kind == 'with_attrs':
            args = arr([('attributes', rng.choice(['not-array', arr([('lock', arr([('type', 'string')])), ('x', arr([('type', 'string'), ('default', 'd')]))])]))])
        else:
            args = arr([
                ('variation_callback', rng.choice(['cb_vars', 'not_callable', None])),
                ('variations', rng.choice([None, seq([arr([('name', 'v0')])])])),
                ('uses_context', seq([hx('postType')])),
            ])
        ops = []
        for _ in range(rng.randrange(3, 8)):
            opk = rng.choice(['get', 'isset', 'set', 'is_dynamic', 'get_attributes', 'get_variations', 'get_uses_context', 'render', 'set_props'])
            if opk == 'get':
                ops.append({'op': 'get', 'prop': rng.choice(dep_props + ['variations', 'uses_context', 'title', 'unknown_prop', 'custom_dyn'])})
            elif opk == 'isset':
                ops.append({'op': 'isset', 'prop': rng.choice(dep_props + ['variations', 'uses_context', 'title', 'category', 'unknown_prop', 'custom_dyn'])})
            elif opk == 'set':
                prop = rng.choice(dep_props + ['custom_dyn', 'title', 'uses_context', 'variations'])
                val = rng.choice([hx('s1'), seq([hx('a'), hx('b')]), seq([hx('a'), 9, hx('c')]), 123, None])
                ops.append({'op': 'set', 'prop': prop, 'val': val})
            elif opk == 'render':
                render_attrs = arr([
                    ('count', rng.choice([10, 'bad_int', None])),
                    ('label', rng.choice([hx('ok'), 99])),
                    ('extra', hx('keep')),
                ])
                ops.append({'op': 'render', 'attrs': render_attrs, 'content': hx(rng.choice(['', '<p>Body</p>']))})
            elif opk == 'set_props':
                ops.append({'op': 'set_props', 'args': arr([('title', 'Updated'), ('editor_style', hx('es1'))])})
            else:
                ops.append({'op': opk})
        out.append({
            'mode': 'block_type',
            'name': hx(rng.choice(['my-plugin/block-1', 'core/demo'])),
            'args': args,
            'filter_args': rng.choice([False, True]),
            'filter_vars': rng.choice([False, True]),
            'filter_ctx': rng.choice([False, True]),
            'ops': ops,
        })
    # 4. WP_Block_Type_Registry sequences (register, unregister, get_registered, get_all_registered, is_registered, object registration)
    while len(out) < count:
        ops = []
        for _ in range(rng.randrange(3, 9)):
            kind = rng.choice(['register', 'register', 'register_obj', 'unregister', 'unregister_obj', 'get_registered', 'get_all', 'is_registered'])
            if kind == 'register':
                name = rng.choice([hx(rng.choice(BLOCK_NAMES)), hx(rng.choice(BLOCK_NAMES[:5])), 123, None, True, seq([])])
                args = arr([('title', 'T'), ('render_callback', rng.choice([None, 'cb_render']))])
                ops.append({'op': 'register', 'name': name, 'args': args})
            elif kind == 'register_obj':
                name = hx(rng.choice(BLOCK_NAMES[:6]))
                ops.append({'op': 'register_obj', 'name': name, 'title': hx('ObjTitle')})
            elif kind == 'unregister':
                ops.append({'op': 'unregister', 'name': rng.choice([hx(rng.choice(BLOCK_NAMES[:6])), None])})
            elif kind == 'unregister_obj':
                ops.append({'op': 'unregister_obj', 'name': hx(rng.choice(BLOCK_NAMES[:5]))})
            elif kind == 'get_registered':
                ops.append({'op': 'get_registered', 'name': rng.choice([hx(rng.choice(BLOCK_NAMES[:5])), None])})
            elif kind == 'is_registered':
                ops.append({'op': 'is_registered', 'name': rng.choice([hx(rng.choice(BLOCK_NAMES[:5])), None])})
            else:
                ops.append({'op': 'get_all'})
        out.append({'mode': 'registry', 'ops': ops})
    return out


def programs_for(name):
    rng = random.Random(f'block-registries:{name}:v1')
    count = COUNTS[name]
    if name == 'WP_Block_Styles_Registry::register':
        return styles_programs(count, rng)
    if name == 'WP_Block_Pattern_Categories_Registry::register':
        return pattern_categories_programs(count, rng)
    if name == 'WP_Block_Patterns_Registry::register':
        return patterns_programs(count, rng)
    if name == 'WP_Block_Bindings_Registry::register':
        return bindings_programs(count, rng)
    if name == 'WP_Block_Editor_Context::__construct':
        return editor_context_programs(count, rng)
    if name == 'WP_Block_Parser::freeform':
        return parser_parts_programs(count, rng)
    if name == 'WP_Block_Type_Registry::register':
        return block_type_programs(count, rng)
    raise KeyError(name)
