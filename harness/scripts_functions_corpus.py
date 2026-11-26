"""Golden inputs for functions.wp-scripts.php, functions.wp-styles.php,
WP_Scripts::__construct/init, and WP_Styles::__construct."""
import random

SCRIPT = 'harness/php/scripts-functions-golden.php'
COUNTS = {
    'wp_register_script': 32,
    'wp_print_scripts': 24,
    'wp_register_style': 32,
    'wp_print_styles': 24,
}
SOURCES = {
    'wp_register_script': 'wp-includes/functions.wp-scripts.php',
    'wp_print_scripts': 'wp-includes/functions.wp-scripts.php',
    'wp_register_style': 'wp-includes/functions.wp-styles.php',
    'wp_print_styles': 'wp-includes/functions.wp-styles.php',
}
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def arr(pairs):
    return {'array': [[k if isinstance(k, int) else hx(k), v] for k, v in pairs]}


def list_arr(items):
    return {'array': [[i, hx(v) if isinstance(v, str) else v] for i, v in enumerate(items)]}


def script_api_programs(count, rng):
    """Programs exercising all functions.wp-scripts.php helpers + WP_Scripts::__construct/init."""
    cases = [
        # 1. Early registration (before init/enqueue hooks) triggers _wp_scripts_maybe_doing_it_wrong
        {
            'did_actions': [],
            'is_admin': False,
            'pagenow': 'index.php',
            'ops': [
                {'op': 'set_translations', 'handle': 'missing', 'domain': 'my-dom', 'path': '/tmp'},
                {'op': 'register', 'handle': 'app', 'src': hx('https://example.test/app.js'), 'deps': list_arr([]), 'ver': hx('1.0'), 'args': True},
                {'op': 'is', 'handle': 'app', 'status': 'registered'},
                {'op': 'is', 'handle': 'app', 'status': 'enqueued'},
            ],
        },
        # 2. WP_Scripts::__construct fires wp_default_scripts and hooks init -> wp_default_scripts again
        {
            'did_actions': ['wp_enqueue_scripts'],
            'is_admin': False,
            'pagenow': 'index.php',
            'ops': [
                {'op': 'wp_scripts'},
                {'op': 'fire_init'},
                {'op': 'is', 'handle': 'app', 'status': 'registered'},
            ],
        },
        # 3. _wp_scripts_add_args_data: unknown keys + module_dependencies without defer/in_footer
        {
            'did_actions': ['init'],
            'is_admin': False,
            'pagenow': 'index.php',
            'ops': [
                {'op': 'register', 'handle': 'mod-bad', 'src': hx('https://example.test/mod.js'), 'deps': list_arr([]), 'ver': hx('2.0'),
                 'args': arr([('bogus', hx('x')), ('extra', 1), ('module_dependencies', list_arr(['@wp/interactivity']))])},
                {'op': 'register', 'handle': 'mod-defer', 'src': hx('https://example.test/mod2.js'), 'deps': list_arr([]), 'ver': False,
                 'args': arr([('strategy', hx('defer')), ('fetchpriority', hx('high')), ('module_dependencies', list_arr(['@wp/a11y']))])},
                {'op': 'register', 'handle': 'mod-footer', 'src': hx('https://example.test/mod3.js'), 'deps': list_arr([]), 'ver': None,
                 'args': arr([('in_footer', True), ('module_dependencies', list_arr(['@wp/a11y']))])},
            ],
        },
        # 4. wp_deregister_script critical admin script guard: admin outside hook vs inside admin_enqueue_scripts
        {
            'did_actions': ['init'],
            'is_admin': True,
            'pagenow': 'edit.php',
            'ops': [
                {'op': 'register', 'handle': 'jquery', 'src': hx('https://example.test/jq.js'), 'deps': list_arr([]), 'ver': hx('3.7'), 'args': arr([])},
                {'op': 'register', 'handle': 'custom', 'src': hx('https://example.test/c.js'), 'deps': list_arr([]), 'ver': hx('1.0'), 'args': arr([])},
                {'op': 'deregister', 'handle': 'jquery', 'in_hook': ''},
                {'op': 'is', 'handle': 'jquery', 'status': 'registered'},
                {'op': 'deregister', 'handle': 'custom', 'in_hook': ''},
                {'op': 'is', 'handle': 'custom', 'status': 'registered'},
                {'op': 'deregister', 'handle': 'jquery', 'in_hook': 'admin_enqueue_scripts'},
                {'op': 'is', 'handle': 'jquery', 'status': 'registered'},
            ],
        },
        # 5. wp_deregister_script critical guard on wp-login.php
        {
            'did_actions': ['init'],
            'is_admin': False,
            'pagenow': 'wp-login.php',
            'ops': [
                {'op': 'register', 'handle': 'underscore', 'src': hx('https://example.test/u.js'), 'deps': list_arr([]), 'ver': hx('1.0'), 'args': arr([])},
                {'op': 'deregister', 'handle': 'underscore', 'in_hook': ''},
                {'op': 'is', 'handle': 'underscore', 'status': 'registered'},
                {'op': 'deregister', 'handle': 'underscore', 'in_hook': 'login_enqueue_scripts'},
                {'op': 'is', 'handle': 'underscore', 'status': 'registered'},
            ],
        },
        # 6. wp_add_inline_script with <script> tags, uppercase, nested, and clean JS
        {
            'did_actions': ['wp_enqueue_scripts'],
            'is_admin': False,
            'pagenow': 'index.php',
            'ops': [
                {'op': 'register', 'handle': 's1', 'src': hx('https://example.test/s1.js'), 'deps': list_arr([]), 'ver': hx('1.0'), 'args': arr([])},
                {'op': 'add_inline', 'handle': 's1', 'data': hx('  <script type="text/javascript">var a = 1;</script>  '), 'position': 'before'},
                {'op': 'add_inline', 'handle': 's1', 'data': hx("var b = 2;\n</SCRIPT>"), 'position': 'after'},
                {'op': 'add_inline', 'handle': 's1', 'data': hx('console.log("ok");'), 'position': 'after'},
                {'op': 'add_inline', 'handle': 'missing', 'data': hx('var x = 0;'), 'position': 'after'},
            ],
        },
        # 7. wp_enqueue_script with query string handle, args-only update, dequeue, localize, add_data, set_translations
        {
            'did_actions': ['admin_enqueue_scripts'],
            'is_admin': False,
            'pagenow': 'index.php',
            'ops': [
                {'op': 'enqueue', 'handle': 'widget?foo=bar', 'src': hx('https://example.test/w.js'), 'deps': list_arr([]), 'ver': hx('1.2'), 'args': True},
                {'op': 'enqueue', 'handle': 'widget', 'src': hx(''), 'deps': list_arr([]), 'ver': False, 'args': arr([('strategy', hx('async'))])},
                {'op': 'localize', 'handle': 'widget', 'object': 'WidgetCfg', 'l10n': arr([('url', hx('https://example.test/')), ('n', 42)])},
                {'op': 'add_data', 'handle': 'widget', 'key': hx('custom'), 'val': hx('yes')},
                {'op': 'set_translations', 'handle': 'widget', 'domain': 'widgets', 'path': '/lang'},
                {'op': 'is', 'handle': 'widget', 'status': 'enqueued'},
                {'op': 'dequeue', 'handle': 'widget'},
                {'op': 'is', 'handle': 'widget', 'status': 'enqueued'},
                {'op': 'is', 'handle': 'widget', 'status': 'registered'},
            ],
        },
    ]
    handles = ['alpha', 'beta', 'gamma', 'jquery', 'backbone', 'widget?v=2', '0']
    hooks_sets = [[], ['init'], ['wp_enqueue_scripts'], ['admin_enqueue_scripts'], ['login_enqueue_scripts']]
    while len(cases) < count:
        ops = []
        n_ops = rng.randint(3, 6)
        for _ in range(n_ops):
            kind = rng.choice(['register', 'enqueue', 'dequeue', 'deregister', 'add_inline', 'localize', 'add_data', 'set_translations', 'is'])
            h = rng.choice(handles)
            if kind == 'register':
                args = rng.choice([
                    False, True, arr([]),
                    arr([('in_footer', True)]),
                    arr([('strategy', hx('defer')), ('fetchpriority', hx('low'))]),
                    arr([('unknown_k', hx('v')), ('strategy', hx('async'))]),
                    arr([('module_dependencies', list_arr(['@wp/mod']))]),
                ])
                ops.append({'op': 'register', 'handle': h, 'src': rng.choice([hx(f'https://example.test/{h}.js'), False]),
                            'deps': list_arr(rng.sample(['alpha', 'beta'], rng.randint(0, 1))),
                            'ver': rng.choice([False, None, hx('1.0')]), 'args': args})
            elif kind == 'enqueue':
                ops.append({'op': 'enqueue', 'handle': h, 'src': rng.choice([hx(''), hx(f'https://example.test/{h}.js')]),
                            'deps': list_arr([]), 'ver': False, 'args': rng.choice([arr([]), True, arr([('fetchpriority', hx('high'))])])})
            elif kind == 'dequeue':
                ops.append({'op': 'dequeue', 'handle': h})
            elif kind == 'deregister':
                ops.append({'op': 'deregister', 'handle': h, 'in_hook': rng.choice(['', 'admin_enqueue_scripts', 'login_enqueue_scripts'])})
            elif kind == 'add_inline':
                ops.append({'op': 'add_inline', 'handle': h,
                            'data': rng.choice([hx('var x=1;'), hx('<SCRIPT>alert(1);</SCRIPT>'), hx('a<script>b</script>c')]),
                            'position': rng.choice(['before', 'after'])})
            elif kind == 'localize':
                ops.append({'op': 'localize', 'handle': h, 'object': 'MyObj', 'l10n': arr([('k', hx('v'))])})
            elif kind == 'add_data':
                ops.append({'op': 'add_data', 'handle': h, 'key': hx('strategy'), 'val': hx('defer')})
            elif kind == 'set_translations':
                ops.append({'op': 'set_translations', 'handle': h, 'domain': 'default', 'path': ''})
            else:
                ops.append({'op': 'is', 'handle': h, 'status': rng.choice(['enqueued', 'registered', 'queue', 'to_do', 'done'])})
        cases.append({
            'did_actions': rng.choice(hooks_sets),
            'is_admin': rng.choice([False, True]),
            'pagenow': rng.choice(['index.php', 'edit.php', 'wp-login.php']),
            'ops': ops,
        })
    return cases[:count]


def print_scripts_programs(count, rng):
    """Programs exercising wp_print_scripts + wp_print_scripts/print_scripts_array/script_loader_src/script_loader_tag hooks."""
    cases = [
        # Uninstantiated $wp_scripts with false / '' / [] -> returns [] without instantiating
        {'did_actions': ['init'], 'init_scripts': False, 'handles': False, 'hooks': [], 'register': [], 'enqueue': []},
        {'did_actions': ['init'], 'init_scripts': False, 'handles': hx(''), 'hooks': [], 'register': [], 'enqueue': []},
        {'did_actions': ['init'], 'init_scripts': False, 'handles': list_arr([]), 'hooks': ['wp_print_scripts'], 'register': [], 'enqueue': []},
        # Uninstantiated with explicit handle -> instantiates and runs
        {'did_actions': ['init'], 'init_scripts': False, 'handles': hx('nonexistent'), 'hooks': ['wp_print_scripts'], 'register': [], 'enqueue': []},
        # Full pipeline with all 4 hooks: wp_print_scripts, print_scripts_array, script_loader_src, script_loader_tag
        {
            'did_actions': ['wp_enqueue_scripts'],
            'init_scripts': True,
            'handles': False,
            'hooks': ['wp_print_scripts', 'print_scripts_array', 'script_loader_src', 'script_loader_tag'],
            'register': [
                {'handle': 'dep', 'src': 'https://example.test/dep.js', 'deps': [], 'ver': '1.0'},
                {'handle': 'main', 'src': 'https://example.test/main.js', 'deps': ['dep'], 'ver': '2.0'},
            ],
            'enqueue': ['main'],
        },
        # Early call without init -> triggers _wp_scripts_maybe_doing_it_wrong
        {
            'did_actions': [],
            'init_scripts': True,
            'handles': list_arr(['one']),
            'hooks': ['script_loader_src', 'script_loader_tag'],
            'register': [{'handle': 'one', 'src': 'https://example.test/one.js', 'deps': [], 'ver': '1.0'}],
            'enqueue': [],
        },
    ]
    all_hooks = ['wp_print_scripts', 'print_scripts_array', 'script_loader_src', 'script_loader_tag']
    while len(cases) < count:
        init_s = rng.choice([True, True, False])
        regs = [
            {'handle': 'a', 'src': 'https://example.test/a.js', 'deps': [], 'ver': '1.0'},
            {'handle': 'b', 'src': 'https://example.test/b.js', 'deps': ['a'], 'ver': '2.0'},
        ] if init_s else []
        enq = rng.choice([[], ['a'], ['b'], ['a', 'b']]) if init_s else []
        handles = rng.choice([False, hx(''), list_arr([]), hx('a'), list_arr(['b']), list_arr(['a', 'missing'])])
        cases.append({
            'did_actions': rng.choice([[], ['init'], ['wp_enqueue_scripts']]),
            'init_scripts': init_s,
            'handles': handles,
            'hooks': rng.sample(all_hooks, rng.randint(0, len(all_hooks))),
            'register': regs,
            'enqueue': enq,
        })
    return cases[:count]


def style_api_programs(count, rng):
    """Programs exercising all functions.wp-styles.php helpers + WP_Styles::__construct."""
    cases = [
        # 1. Early registration triggers _wp_scripts_maybe_doing_it_wrong
        {
            'did_actions': [],
            'ops': [
                {'op': 'register', 'handle': 'theme', 'src': hx('https://example.test/theme.css'), 'deps': list_arr([]), 'ver': hx('1.0'), 'media': hx('all')},
                {'op': 'is', 'handle': 'theme', 'status': 'registered'},
                {'op': 'is', 'handle': 'theme', 'status': 'enqueued'},
            ],
        },
        # 2. WP_Styles::__construct fires wp_default_styles
        {
            'did_actions': ['wp_enqueue_scripts'],
            'ops': [
                {'op': 'wp_styles'},
                {'op': 'register', 'handle': 'base', 'src': hx('https://example.test/base.css'), 'deps': list_arr([]), 'ver': False, 'media': hx('screen')},
                {'op': 'add_data', 'handle': 'base', 'key': hx('rtl'), 'val': hx('replace')},
                {'op': 'add_data', 'handle': 'base', 'key': hx('title'), 'val': hx('Base')},
            ],
        },
        # 3. wp_add_inline_style with <style> tags, uppercase, and plain CSS
        {
            'did_actions': ['init'],
            'ops': [
                {'op': 'register', 'handle': 's1', 'src': hx('https://example.test/s1.css'), 'deps': list_arr([]), 'ver': hx('1.0'), 'media': hx('all')},
                {'op': 'add_inline', 'handle': 's1', 'data': hx('  <style type="text/css">body { color: red; }</style>  ')},
                {'op': 'add_inline', 'handle': 's1', 'data': hx('p { margin: 0; }</STYLE>')},
                {'op': 'add_inline', 'handle': 's1', 'data': hx('.a { display: block; }')},
                {'op': 'add_inline', 'handle': 'missing', 'data': hx('a { color: blue; }')},
            ],
        },
        # 4. wp_enqueue_style with query string, dequeue, deregister, is
        {
            'did_actions': ['wp_enqueue_scripts'],
            'ops': [
                {'op': 'enqueue', 'handle': 'card?v=3', 'src': hx('https://example.test/card.css'), 'deps': list_arr([]), 'ver': hx('1.5'), 'media': hx('print')},
                {'op': 'is', 'handle': 'card', 'status': 'enqueued'},
                {'op': 'is', 'handle': 'card', 'status': 'registered'},
                {'op': 'dequeue', 'handle': 'card'},
                {'op': 'is', 'handle': 'card', 'status': 'enqueued'},
                {'op': 'deregister', 'handle': 'card'},
                {'op': 'is', 'handle': 'card', 'status': 'registered'},
            ],
        },
    ]
    handles = ['alpha', 'beta', 'gamma', 'card?q=1', '0']
    hooks_sets = [[], ['init'], ['wp_enqueue_scripts'], ['admin_enqueue_scripts'], ['login_enqueue_scripts']]
    while len(cases) < count:
        ops = []
        n_ops = rng.randint(3, 6)
        for _ in range(n_ops):
            kind = rng.choice(['register', 'enqueue', 'dequeue', 'deregister', 'add_inline', 'add_data', 'is'])
            h = rng.choice(handles)
            if kind == 'register':
                ops.append({'op': 'register', 'handle': h, 'src': rng.choice([hx(f'https://example.test/{h}.css'), False]),
                            'deps': list_arr(rng.sample(['alpha', 'beta'], rng.randint(0, 1))),
                            'ver': rng.choice([False, None, hx('1.0')]), 'media': hx(rng.choice(['all', 'screen', 'print']))})
            elif kind == 'enqueue':
                ops.append({'op': 'enqueue', 'handle': h, 'src': rng.choice([hx(''), hx(f'https://example.test/{h}.css')]),
                            'deps': list_arr([]), 'ver': False, 'media': hx('all')})
            elif kind == 'dequeue':
                ops.append({'op': 'dequeue', 'handle': h})
            elif kind == 'deregister':
                ops.append({'op': 'deregister', 'handle': h})
            elif kind == 'add_inline':
                ops.append({'op': 'add_inline', 'handle': h,
                            'data': rng.choice([hx('a{color:red}'), hx('<STYLE>b{color:blue}</STYLE>'), hx('x<style>y</style>z')])})
            elif kind == 'add_data':
                ops.append({'op': 'add_data', 'handle': h, 'key': hx(rng.choice(['rtl', 'alt', 'title'])), 'val': rng.choice([True, hx('replace')])})
            else:
                ops.append({'op': 'is', 'handle': h, 'status': rng.choice(['enqueued', 'registered', 'queue', 'to_do', 'done'])})
        cases.append({
            'did_actions': rng.choice(hooks_sets),
            'ops': ops,
        })
    return cases[:count]


def print_styles_programs(count, rng):
    """Programs exercising wp_print_styles + wp_print_styles/print_styles_array/style_loader_src/style_loader_tag hooks."""
    cases = [
        # Uninstantiated $wp_styles with false / '' / [] -> fires wp_print_styles hook, returns []
        {'did_actions': ['init'], 'init_styles': False, 'handles': False, 'hooks': ['wp_print_styles'], 'register': [], 'enqueue': []},
        {'did_actions': ['init'], 'init_styles': False, 'handles': hx(''), 'hooks': ['wp_print_styles'], 'register': [], 'enqueue': []},
        {'did_actions': ['init'], 'init_styles': False, 'handles': list_arr([]), 'hooks': ['wp_print_styles'], 'register': [], 'enqueue': []},
        # Explicit handle -> does NOT fire wp_print_styles hook!
        {'did_actions': ['init'], 'init_styles': False, 'handles': hx('nonexistent'), 'hooks': ['wp_print_styles'], 'register': [], 'enqueue': []},
        # Full pipeline with all 4 hooks
        {
            'did_actions': ['wp_enqueue_scripts'],
            'init_styles': True,
            'handles': False,
            'hooks': ['wp_print_styles', 'print_styles_array', 'style_loader_src', 'style_loader_tag'],
            'register': [
                {'handle': 'reset', 'src': 'https://example.test/reset.css', 'deps': [], 'ver': '1.0', 'media': 'all'},
                {'handle': 'theme', 'src': 'https://example.test/theme.css', 'deps': ['reset'], 'ver': '2.0', 'media': 'screen'},
            ],
            'enqueue': ['theme'],
        },
        # Early call without init -> triggers _wp_scripts_maybe_doing_it_wrong
        {
            'did_actions': [],
            'init_styles': True,
            'handles': list_arr(['one']),
            'hooks': ['style_loader_src', 'style_loader_tag'],
            'register': [{'handle': 'one', 'src': 'https://example.test/one.css', 'deps': [], 'ver': '1.0', 'media': 'all'}],
            'enqueue': [],
        },
    ]
    all_hooks = ['wp_print_styles', 'print_styles_array', 'style_loader_src', 'style_loader_tag']
    while len(cases) < count:
        init_s = rng.choice([True, True, False])
        regs = [
            {'handle': 'a', 'src': 'https://example.test/a.css', 'deps': [], 'ver': '1.0', 'media': 'all'},
            {'handle': 'b', 'src': 'https://example.test/b.css', 'deps': ['a'], 'ver': '2.0', 'media': 'print'},
        ] if init_s else []
        enq = rng.choice([[], ['a'], ['b'], ['a', 'b']]) if init_s else []
        handles = rng.choice([False, hx(''), list_arr([]), hx('a'), list_arr(['b']), list_arr(['a', 'missing'])])
        cases.append({
            'did_actions': rng.choice([[], ['init'], ['wp_enqueue_scripts']]),
            'init_styles': init_s,
            'handles': handles,
            'hooks': rng.sample(all_hooks, rng.randint(0, len(all_hooks))),
            'register': regs,
            'enqueue': enq,
        })
    return cases[:count]


def programs_for(name):
    rng = random.Random(f'scripts-functions:{name}:v1')
    count = COUNTS[name]
    return {
        'wp_register_script': script_api_programs,
        'wp_print_scripts': print_scripts_programs,
        'wp_register_style': style_api_programs,
        'wp_print_styles': print_styles_programs,
    }[name](count, rng)
