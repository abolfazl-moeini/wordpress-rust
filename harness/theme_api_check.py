"""theme.php stylesheet/template paths and URLs, compared with the pinned PHP
under several active themes and site URLs. Suite id `theme-api:paths`."""
import json
import os
import random
import subprocess

THEMES = [
    {'template': 'twentytwentyfive', 'stylesheet': 'twentytwentyfive'},
    {'template': 'twentytwentyone', 'stylesheet': 'twentytwentyone'},
    {'template': 'twentytwentyone', 'stylesheet': 'child-of-21'},
    {'template': 'twentytwentyfour', 'stylesheet': 'a b/c%d'},
    {'template': 'x', 'stylesheet': 'café'},
    {'template': '', 'stylesheet': '0'},
]
NAMES = ['', '0', 'twentytwentyfive', 'child-of-21', 'a b', 'x/y']
ROOTS = ['', '0', '/themes', 'themes', '/wp-content/themes', '/abs/path', 'my root']


def paths_calls():
    out = [{'fn': fn} for fn in (
        'get_stylesheet', 'get_template', 'get_stylesheet_directory', 'get_template_directory',
        'get_stylesheet_directory_uri', 'get_template_directory_uri', 'get_stylesheet_uri',
        'get_locale_stylesheet_uri', 'locale_stylesheet', 'get_theme_roots', 'is_child_theme')]
    for name in NAMES:
        out.append({'fn': 'get_theme_root', 'name': name})
        out.append({'fn': 'get_raw_theme_root', 'name': name, 'skip': False})
        out.append({'fn': 'get_raw_theme_root', 'name': name, 'skip': True})
        for root in ROOTS:
            out.append({'fn': 'get_theme_root_uri', 'name': name, 'root': root})
    return out


def programs():
    out = []
    # WP_CONTENT_URL is fixed at boot, so the site URL options stay as they are.
    for theme in THEMES:
        out.append({'setup': theme, 'calls': paths_calls()})
    return out


FEATURES = [
    ('post-thumbnails', []), ('post-thumbnails', [['post']]), ('post-thumbnails', [['page', 'post']]),
    ('post-formats', [['aside', 'gallery', 'bogus']]), ('post-formats', []), ('post-formats', ['x']),
    ('html5', [['comment-list']]), ('html5', []), ('html5', ['x']), ('html5', [[]]), ('html5', [['gallery', 'caption']]),
    ('title-tag', []), ('custom-logo', []), ('custom-logo', [{'width': 100, 'height': 50, 'bogus': 1}]),
    ('custom-logo', [{'flex-width': True}]), ('align-wide', []), ('editor-styles', []), ('wp-block-styles', []),
    ('responsive-embeds', []), ('widgets', []), ('menus', []), ('custom-line-height', []), ('appearance-tools', []),
    ('link-color', []), ('editor-color-palette', [[{'name': 'a', 'slug': 'a', 'color': '#fff'}]]),
    ('editor-font-sizes', [[{'name': 's', 'slug': 's', 'size': 12}]]), ('x-unknown', [1, 2]), ('x-unknown', []),
    ('custom-spacing', []), ('block-templates', []), ('custom-units', [['px', 'em']]), ('disable-custom-colors', []),
    ('dark-editor-style', []), ('starter-content', [{'widgets': []}]), ('border', []),
]
QUERY_ARGS = [[], ['post'], ['page'], ['aside'], ['comment-list'], ['width'], ['flex-width'], ['uploads'], ['x'], [1]]
SUPPORT_NAMES = [f for f, _ in FEATURES] + ['custom-header', 'custom-background', 'custom-header-uploads', 'editor-style']


def support_programs():
    rng = random.Random(20261201)
    out = []
    for _ in range(160):
        ops = []
        for _ in range(rng.randrange(4, 14)):
            kind = rng.choice(['add', 'add', 'add', 'remove', 'current', 'current', 'get'])
            if kind == 'add':
                feature, args = rng.choice(FEATURES)
                ops.append({'op': 'add', 'feature': feature, 'args': args})
            elif kind == 'remove':
                ops.append({'op': 'remove', 'feature': rng.choice(SUPPORT_NAMES)})
            else:
                ops.append({'op': kind, 'feature': rng.choice(SUPPORT_NAMES), 'args': rng.choice(QUERY_ARGS)})
        ops.append({'op': 'dump'})
        out.append({'ops': ops})
    return out


REGISTER = [
    ('f1', {}), ('f2', {'type': 'string', 'description': 'd'}), ('f3', {'type': 'bogus'}), ('f4', {'variadic': True}),
    ('f5', {'type': 'array', 'variadic': True}), ('f6', {'show_in_rest': True}), ('f7', {'type': 'array', 'show_in_rest': True}),
    ('f8', {'type': 'array', 'show_in_rest': {'schema': {'items': {'type': 'string'}}}}),
    ('f9', {'type': 'array', 'show_in_rest': {'schema': {'type': 'array'}}}),
    ('f10', {'type': 'object', 'show_in_rest': {'schema': {'properties': {'a': {'type': 'string'}}}}}),
    ('f11', {'type': 'object', 'show_in_rest': {'schema': {'items': {}}}}),
    ('f12', {'show_in_rest': {'prepare_callback': 'no_such_callable_fn'}}),
    ('f13', {'show_in_rest': {'name': 'renamed', 'schema': {'default': 5, 'type': 'integer'}}}),
    ('f14', {'show_in_rest': {'schema': {'default': True, 'type': ['string', 'null']}}}),
    ('f15', {'type': 'object', 'show_in_rest': {'schema': {'properties': {'x': {'type': 'object', 'properties': {'y': {'type': 'array', 'items': {'type': 'object'}}}}}, 'additionalProperties': True}}}),
    ('f16', {'type': 'integer', 'description': 'n', 'show_in_rest': {'schema': {'description': 'own'}}}),
    ('align-wide', {'description': 'override'}), ('f17', {'type': 'number', 'show_in_rest': {'schema': {'default': False}}}),
]


def feature_programs():
    rng = random.Random(20261202)
    names = [f for f, _ in REGISTER] + ['title-tag', 'post-formats', 'custom-logo', 'x-none', 'html5']
    out = []
    for i in range(80):
        ops = []
        if i % 2:
            ops.append({'op': 'initial'})
        for _ in range(rng.randrange(2, 8)):
            kind = rng.choice(['register', 'register', 'get', 'all'])
            if kind == 'register':
                name, args = rng.choice(REGISTER)
                ops.append({'op': 'register', 'feature': name, 'args': args})
            elif kind == 'get':
                ops.append({'op': 'get', 'feature': rng.choice(names)})
            else:
                ops.append({'op': 'all'})
        ops.append({'op': 'all'})
        out.append({'ops': ops})
    return out


MOD_NAMES = ['header_textcolor', 'header_image', 'background_image', 'background_color', 'custom_x', 'n']
MOD_VALUES = ['blank', 'remove-header', 'random-default-image', 'random-uploaded-image', 'abc', ' https://x.test/a.png \n',
              '', '0', 0, 5, True, False, None, ['a'], 'http://x.test/b.jpg', '//x.test/c.jpg', 'javascript:alert(1)',
              'random-x-image', 'ffffff']
MOD_DEFAULTS = [False, '', 'abc', '%s/images/h.jpg', '%2$s/i.png', '%1$s|%2$s|%s', '100%', '%s%', '%%s', 'a%b', 5, None,
                '%1s', '%s %%']
SUPPORT_SETUP = [
    [], [('custom-header', [{'default-image': '%s/images/header.jpg', 'default-text-color': '000000', 'header-text': True}])],
    [('custom-header', [{'default-text-color': 'blank', 'header-text': False, 'default-image': 'http://x.test/d.png'}])],
    [('custom-background', [{'default-color': 'f1f1f1', 'default-image': '%2$s/bg.png'}])],
    [('custom-header', [{'default-image': 'random-default-image'}]), ('custom-background', [])],
]


def mods_programs():
    rng = random.Random(20261203)
    out = []
    for i in range(120):
        ops = []
        for feature, args in rng.choice(SUPPORT_SETUP):
            ops.append({'op': 'add_support', 'feature': feature, 'args': args})
        for _ in range(rng.randrange(3, 12)):
            kind = rng.choice(['set', 'set', 'remove', 'remove_all', 'get', 'get', 'mods', 'getter', 'getter', 'getter'])
            if kind == 'set':
                ops.append({'op': 'set', 'name': rng.choice(MOD_NAMES), 'value': rng.choice(MOD_VALUES)})
            elif kind == 'remove':
                ops.append({'op': 'remove', 'name': rng.choice(MOD_NAMES)})
            elif kind == 'get':
                ops.append({'op': 'get', 'name': rng.choice(MOD_NAMES), 'default': rng.choice(MOD_DEFAULTS)})
            elif kind == 'getter':
                ops.append({'op': rng.choice(['get_header_textcolor', 'header_textcolor', 'display_header_text',
                                              'has_header_image', 'get_header_image', 'header_image',
                                              'is_random_header_image', 'get_background_image', 'background_image',
                                              'get_background_color', 'background_color', 'get_random_header_image']),
                            'type': rng.choice(['any', 'default', 'uploaded', 'x'])})
            else:
                ops.append({'op': kind})
        ops.append({'op': 'mods'})
        out.append({'ops': ops})
    return out


THEME_SLUGS = ['twentytwentyfive', 'twentytwentyfour', 'twentytwentythree', 'nope', 'a<b>&c', '', '0', 'twentytwentyfive/x']
THEME_HEADERS = ['Name', 'ThemeURI', 'Description', 'Author', 'AuthorURI', 'Version', 'Template', 'Status', 'Tags',
                 'TextDomain', 'DomainPath', 'RequiresWP', 'RequiresPHP', 'UpdateURI', 'bogus', 'name']
THEME_OFFSETS = ['Name', 'Version', 'Status', 'Title', 'Author', 'Author Name', 'Author URI', 'Description', 'Template',
                 'Stylesheet', 'Template Dir', 'Stylesheet Dir', 'Screenshot', 'Tags', 'Theme Root', 'Theme Root URI',
                 'Parent Theme', 'nope']
THEME_PROPS = ['name', 'title', 'version', 'parent_theme', 'template_dir', 'stylesheet_dir', 'template', 'stylesheet',
               'screenshot', 'description', 'author', 'tags', 'theme_root', 'theme_root_uri', 'Name', 'zzz']


def theme_programs():
    out = []
    for slug in THEME_SLUGS:
        calls = [{'op': name} for name in (
            'errors', 'exists', 'parent', 'get_stylesheet', 'get_template', 'get_theme_root', 'get_theme_root_uri',
            'get_stylesheet_directory', 'get_template_directory', 'get_stylesheet_directory_uri',
            'get_template_directory_uri', 'is_block_theme', 'get_block_template_folders', 'is_allowed', 'to_string',
            'core_default_theme')]
        for header in THEME_HEADERS:
            calls.append({'op': 'get', 'header': header})
            for markup in (True, False):
                calls.append({'op': 'display', 'header': header, 'markup': markup})
        for key in THEME_OFFSETS:
            calls.append({'op': 'offset_get', 'key': key})
            calls.append({'op': 'offset_exists', 'key': key})
        for prop in THEME_PROPS:
            calls.append({'op': 'magic_get', 'key': prop})
            calls.append({'op': 'isset', 'key': prop})
        for uri in ('uri', 'relative'):
            calls.append({'op': 'get_screenshot', 'uri': uri})
        for file in ('', '/', 'style.css', '/templates/index.html', '0', 'a/b'):
            calls.append({'op': 'get_file_path', 'file': file})
        for name in ('offset_set', 'offset_unset', 'network_enable_theme', 'network_disable_theme', 'load_textdomain', 'cache_delete', 'exists', 'errors', 'get_stylesheet',
                     'is_block_theme', 'get_screenshot'):
            calls.append({'op': name, 'uri': 'uri'})
        calls += [{'op': 'get', 'header': 'Name'}, {'op': 'get', 'header': 'Version'}]
        out.append({'slug': slug, 'ops': calls})
    return out


ALLOWED_SETUPS = [
    {},
    {'allowedthemes': {'twentytwentyfive': True, 'twentytwentyfour': True}},
    {'allowedthemes': {'twentytwentyfive': True}, 'allowed_themes': {'Twenty Twenty-Four': True}},
    {'allowedthemes': []},
    {'allowedthemes': 'twentytwentyfive'},
    {'allowed_themes': {'Twenty Twenty-Five': True, 'Twenty Twenty-Three': True, 'Nope': True}},
    {'allowed_themes': []},
    {'allowed_themes': 'x'},
    {'allowedthemes': {'a': 1, 'b': 0}},
]


def allowed_suites():
    ops = [{'op': 'get_allowed_on_network'}, {'op': 'get_allowed_on_site'}, {'op': 'get_allowed'},
           {'op': 'get_allowed_on_site'}, {'op': 'get_allowed_on_network'}]
    return [(f'theme-api:allowed-{i}', [{'setup': setup, 'ops': ops}]) for i, setup in enumerate(ALLOWED_SETUPS)]


ACTIVE_THEMES = [
    {'template': 'twentytwentyfive', 'stylesheet': 'twentytwentyfive'},
    {'template': 'twentytwentyfour', 'stylesheet': 'twentytwentyfour'},
    {'template': 'twentytwentythree', 'stylesheet': 'twentytwentythree'},
    {'template': 'nope', 'stylesheet': 'nope'},
]


def active_programs():
    calls = [{'op': 'wp_is_block_theme'}, {'op': 'validate_current_theme'}]
    for slug in THEME_SLUGS:
        calls.append({'op': 'validate_theme_requirements', 'slug': slug})
    for errors in (False, True, None):
        calls.append({'op': 'wp_get_themes', 'errors': errors})
        calls.append({'op': 'wp_get_themes_sorted', 'errors': errors})
    for directory in ('themes', 'zzz-missing-dir'):
        calls.append({'op': 'register_theme_directory', 'dir': directory})
    for element in ('button', 'link', 'heading', 'h1', 'caption', 'cite', 'bogus', '', 'Button', 'a b'):
        calls.append({'op': 'wp_theme_get_element_class_name', 'element': element})
    calls.append({'op': 'wp_clean_themes_cache', 'clear': True})
    calls.append({'op': 'wp_clean_themes_cache', 'clear': False})
    return [{'setup': setup, 'ops': calls} for setup in ACTIVE_THEMES]


HELPER_VALUES = ['a', 'b', '', '0', 0, 1, True, False, None, 1.5, '1', 'x y', 'é']


RESOURCES = [
    {'href': 'https://x.test/a.css', 'as': 'style'}, {'href': 'http://x.test/b.js', 'as': 'script', 'crossorigin': 'anonymous'},
    {'href': 'https://x.test/a.css', 'as': 'font', 'type': 'font/woff2'}, {'as': 'image', 'imagesrcset': 'a.png 1x, b.png 2x', 'imagesizes': '50vw'},
    {'as': 'image', 'imagesrcset': 'c.png 1x'}, {'href': 'ftp://x.test/x', 'as': 'fetch'}, {'href': 'javascript:alert(1)', 'as': 'script'},
    {'href': '/rel/x.css', 'as': 'style', 'media': '(min-width: 1px)', 'fetchpriority': 'high', 'bogus': 'x'},
    {'href': 'https://x.test/q?a=1&b="2"', 'as': 'style', 0: 'extra'}, {'href': 'https://x.test/z', 'as': 'image', 'imagesrcset': 's', 'imagesizes': 'z', 'crossorigin': True},
    'not-an-array', {'href': 'https://x.test/n', 'as': 'style', 'type': ['array']}, {'href': 'https://é.test/ü', 'as': 'style'},
    {'href': '', 'as': 'style'}, {'as': 'style', 'imagesrcset': 'only'},
]
HINT_URLS = ['https://fonts.test', 'http://cdn.test/path/x.js', '//proto.test/a', 'ftp://bad.test', 'javascript:x', '', '/relative',
             'https://a.test', 'https://a.test/other', {'href': 'https://b.test/x', 'crossorigin': 'anonymous'}, {'nohref': 1},
             {'href': 'https://c.test', 'as': 'font', 'pr': 0.5, 'bogus': 'x'}, 'https://ü.test', 'https://x.test:8080/p', 'HTTPS://UP.TEST']


def resource_programs():
    rng = random.Random(20261205)
    out = []
    for i in range(40):
        resources = [rng.choice(RESOURCES) for _ in range(rng.randrange(0, 5))]
        out.append({'op': 'preload', 'resources': resources})
    for i in range(60):
        hints = {rel: [rng.choice(HINT_URLS) for _ in range(rng.randrange(0, 4))]
                 for rel in ('dns-prefetch', 'preconnect', 'prefetch', 'prerender') if rng.random() < 0.7}
        out.append({'op': 'hints', 'hints': hints})
    return out


CODE_EDITOR_ARGS = [
    {}, {'type': 'text/css'}, {'type': 'text/x-scss'}, {'type': 'text/x-less'}, {'type': 'text/x-sass'}, {'type': 'application/x-patch'},
    {'type': 'text/x-patch'}, {'type': 'text/x-diff'}, {'type': 'text/html'}, {'type': 'text/x-gfm'}, {'type': 'application/javascript'},
    {'type': 'text/javascript'}, {'type': 'application/json'}, {'type': 'application/ld+json'}, {'type': 'text/jsx'}, {'type': 'text/x-markdown'},
    {'type': 'text/nginx'}, {'type': 'application/x-httpd-php'}, {'type': 'text/x-sql'}, {'type': 'text/x-mysql'}, {'type': 'text/xml'},
    {'type': 'application/svg+xml'}, {'type': 'text/x-yaml'}, {'type': 'text/plain'}, {'type': 'weird/type'}, {'type': ''},
    {'file': 'style.css'}, {'file': 'a/b/theme.JSON'}, {'file': 'x.js'}, {'file': 'm.mjs'}, {'file': 'index.php'}, {'file': 'README.md'},
    {'file': 'q.sql'}, {'file': 'conf.conf'}, {'file': 'my.yml'}, {'file': 'f.xml'}, {'file': 'noext'}, {'file': 'dir.d/'}, {'file': 'x.unknownext'},
    {'file': 'a.html'}, {'file': 'a.htm'}, {'file': 'x.patch'}, {'file': 'x.jsx'}, {'file': 'x.scss'}, {'file': 'x.sh'}, {'file': 'x.txt'}, {'file': 'trailing.'},
    {'file': 'x.js', 'type': 'text/css'},
    {'type': 'text/html', 'htmlhint': {'tag-pair': False, 'custom': 1}}, {'type': 'text/css', 'csslint': {'errors': False}},
    {'type': 'text/javascript', 'jshint': {'esversion': 6, 'globals': {'x': True}}},
    {'type': 'text/javascript', 'codemirror': {'indentUnit': 2, 'gutters': ['extra'], 'mode': 'override'}},
    {'type': 'application/json', 'codemirror': {'lint': False}}, {'file': 'a.php', 'codemirror': {'lineNumbers': False}},
]

SCRIPT_DATA = ['var a = 1;', '  \n\r padded \r\n ', '', 'x</script>y', 'a<!--b', 'a<script>b', 'a</SCRIPT >b', '<scripts', '{"k":"</script>"}',
               'multi\nline();\n', 'é', '0', '</script', '<!-- <script> --></script>']
SCRIPT_ATTRS = [
    {}, {'type': 'module'}, {'type': 'text/javascript'}, {'type': 'application/json'}, {'type': 'application/ld+json'},
    {'type': 'importmap'}, {'type': 'speculationrules'}, {'type': 'text/plain'}, {'type': 'TEXT/JAVASCRIPT'}, {'language': 'javascript'},
    {'id': 'x'}, {'src': 'a.js', 'async': True}, {'defer': None}, {'data-x': '<>&"\''}, {'src': 'http://x.test/a?b=1&c=2'},
    {'ID': 'up', 'Id': 'dup'}, {'nonce': 'abc', 'id': 'n'}, {'async': False, 'src': 's.js'}, {'type': 'application/x-foo', 'id': 'q'},
    {'type': ''}, {'class': 'a b', 'type': 'module', 'src': 'm.js'},
]

POLYFILL_TESTS = [
    {}, {'window.fetch': 'wp-hooks'}, {'a': 'wp-i18n', 'b': 'wp-a11y', 'c': 'nonexistent-handle'},
    {"'x' in window": 'jquery-core', 'y': 'jquery-migrate'}, {'z': 'utils', 'w': 'wp-dom-ready'},
    {'t&u': 'wp-hooks', 'q"r': 'wp-i18n'}, {'k': 'jquery'},
]

ADMIN_SRCS = ['wp-admin/css/colors.css', 'wp-admin/css/colors.css?ver=7.1.4', 'colors.css?a=1&b=two&a=3', 'http://h.test/p?x[]=1&x[]=2#f',
              '?only=q', 'colors.css?', 'a b?c=d e&f=%20g+h', '', '//cdn.test/c.css?v=1', 'colors.css?k']

TOOLTIP_ARGS = [
    {}, {'id': 'my-id'}, {'id': ''}, {'class': 'extra cls'}, {'class': ''}, {'icon': 'dashicons-info'}, {'icon': '  padded  '}, {'icon': ''},
    {'label': 'Custom label'}, {'label': ''}, {'close_label': 'Dismiss'}, {'type': 'toggletip'}, {'type': 'tooltip'}, {'type': 'other'},
    {'button': '<button class="b">X</button>'}, {'button': '<button aria-label="own"><i></i></button>'},
    {'button': '<a href="#x">link</a>'}, {'button': '<div>not a button</div>'}, {'button': '<button><span></span></button>'},
    {'id': 'a"b', 'class': 'x"y', 'label': '<l>'}, {'button': '<a href="#x"><span>s</span></a>', 'icon': 'i-x'},
    {'unknown': 1}, {'button': ''}, {'button': '0'}, {'icon': '0'},
]


def general_programs():
    rng = random.Random(20261204)
    ops = []
    for fn in ('__checked_selected_helper', 'wp_readonly', 'checked', 'selected', 'disabled'):
        for helper in HELPER_VALUES:
            for current in rng.sample(HELPER_VALUES, 5):
                ops.append({'op': 'helper', 'fn': fn, 'helper': helper, 'current': current,
                            'display': rng.choice([True, False]), 'type': rng.choice(['checked', 'selected', 'disabled', 'readonly'])})
    for num in list(range(-16, 17)) + [0.5, -0.5, 6.999, 7.0, 14.25, 1e3, -1e3]:
        ops.append({'op': 'week_mod', 'num': num})
    ops += [{'op': 'allowed_tags'}, {'op': 'strict_referrer'}, {'op': 'calendar_cache'}]
    for args in CODE_EDITOR_ARGS:
        ops.append({'op': 'code_editor', 'args': args})
    rng_tags = random.Random(20261208)
    for data in SCRIPT_DATA:
        for fn in ('wp_get_inline_script_tag', 'wp_print_inline_script_tag'):
            for attrs in rng_tags.sample(SCRIPT_ATTRS, 8):
                ops.append({'op': 'script_tag', 'fn': fn, 'data': data, 'attrs': attrs})
    for attrs in SCRIPT_ATTRS:
        for fn in ('wp_get_script_tag', 'wp_print_script_tag'):
            ops.append({'op': 'script_tag', 'fn': fn, 'data': '', 'attrs': attrs})
    for tests in POLYFILL_TESTS:
        ops.append({'op': 'polyfill', 'tests': tests})
    ops += [{'op': 'admin_colors', 'step': 'reset'}, {'op': 'admin_colors', 'step': 'dump'}]
    for src in ADMIN_SRCS:
        ops.append({'op': 'style_loader_src', 'src': src, 'handle': 'colors'})
    ops += [{'op': 'admin_colors', 'step': 'add', 'key': 'modern', 'name': 'Mine', 'url': 'http://x.test/c.css', 'colors': ['#111'], 'icons': {}},
            {'op': 'admin_colors', 'step': 'dump'}]
    for src in ADMIN_SRCS:
        ops.append({'op': 'style_loader_src', 'src': src, 'handle': 'colors'})
    ops += [{'op': 'admin_colors', 'step': 'register'}, {'op': 'admin_colors', 'step': 'dump'},
            {'op': 'admin_colors', 'step': 'add', 'key': 'zzz', 'name': 'Z', 'url': False, 'colors': [], 'icons': []},
            {'op': 'admin_colors', 'step': 'dump'}]
    for src in ADMIN_SRCS:
        ops.append({'op': 'style_loader_src', 'src': src, 'handle': 'colors'})
        ops.append({'op': 'style_loader_src', 'src': src, 'handle': 'dashicons'})
    for content in ('Help text', '  padded  ', '', '   ', '0', 'a <b>bold</b> & "q"', 'multi\nline', 0, None, 'é', '<script>x</script>'):
        for fn in ('wp_get_tooltip', 'wp_get_toggletip', 'wp_get_tooltip_helper'):
            for args in TOOLTIP_ARGS:
                ops.append({'op': 'tooltip', 'fn': fn, 'content': content, 'args': args})
    # get_header/get_footer/get_sidebar fall back to wp-includes/theme-compat, whose output
    # is not part of this suite.
    for fn, slug in (('get_template_part', 'content'),
                     ('get_template_part', 'parts/x'), ('get_template_part', '')):
        for name in (None, '', 'x', '0', 'a b'):
            for args in ({}, {'k': 'v'}):
                ops.append({'op': 'part', 'fn': fn, 'slug': slug, 'name': name, 'args': args})
    ops += resource_programs()
    return [{'ops': ops}]


STARTER_CONFIGS = [
    {},
    {'options': {'show_on_front': 'page', 'page_on_front': '{{home}}'}, 'theme_mods': {'x': 1}},
    {'widgets': {'sidebar-1': ['text_business_info', 'search', {'title': 'Mine'}, 'nope', ['bad']],
                 'sidebar-2': {'archives': {'title': 'Custom archives'}, 'x': {'a': 1}, 'meta': 'ignored-string-key-value',
                               'text_about': {'text': 'Override'}}}},
    {'nav_menus': {'primary': {'name': 'Primary', 'items': ['link_home', 'page_about', {'title': 'Own', 'url': '/x'},
                                                          'link_github', 'bogus', 'page_news']},
                   'social': {'items': {'link_facebook': {'title': 'FB'}, 'link_yelp': 'link_yelp', 'zzz': {'url': 'u'}}}}},
    {'posts': {'home': {'post_title': 'Custom home', 'thumbnail': '{{image-x}}', 'junk': 1}, 'about': 'about', 'blog': 'blog',
               'custom': {'post_type': 'page', 'post_title': 'Mine', 'post_name': 'mine', 'menu_order': 3, 'template': 'x.php', 'post_excerpt': None},
               'contact': 'contact', 'nonesuch': 'nonesuch', 'homepage-section': {}}},
    {'attachments': {'image-x': {'post_title': 'X', 'file': 'img/x.jpg'}, 'no-file': {'post_title': 'Y'}, 'zero': {'file': '0'}}},
    {'widgets': {'s': ['calendar']}, 'nav_menus': {'m': {'items': ['link_twitter', 'link_youtube']}},
     'posts': ['home', 'about'], 'options': {'a': 'b'}, 'bogus': {'x': 1}},
]

HEADER_SUPPORTS = [
    [], [('custom-header', [{'default-image': '%s/img/a.jpg', 'width': 100, 'height': 50, 'video': True}])],
    [('custom-header', [{'default-image': 'http://x.test/d.png', 'width': 20, 'header-text': True}])],
    [('custom-header', [{'video': True, 'width': 640, 'height': 360}])],
    [('custom-header', [{'default-image': '%2$s/b.jpg'}])],
    [('custom-background', [{'default-color': 'f1f1f1', 'default-image': '%s/bg.png', 'default-position-x': 'center', 'default-repeat': 'no-repeat'}])],
    [('custom-background', [])],
    [('custom-logo', [{'header-text': ['site-title', 'a b']}])],
    *[[('starter-content', [config])] for config in STARTER_CONFIGS],
    [('starter-content', [])],
    [('custom-logo', [{'header-text': 'solo'}]), ('custom-background', [{'default-color': 'abc', 'default-attachment': 'fixed', 'default-size': 'cover'}])],
]
DEFAULT_HEADERS = [
    {'one': {'url': '%s/img/a.jpg', 'thumbnail_url': '%s/img/a-thumb.jpg', 'description': 'One'}},
    {'two': {'url': '%2$s/img/b.jpg', 'thumbnail_url': '%2$s/img/b-thumb.jpg'}, 'three': {'url': 'http://x.test/c.jpg', 'thumbnail_url': 'http://x.test/c-t.jpg'}},
]
HEADER_MODS = [
    ('header_image', ['http://x.test/a.jpg', 'remove-header', '', ' http://x.test/b.jpg ', 'javascript:x', '/rel/h.jpg', 'x y.jpg']),
    ('header_image_data', [{'url': 'http://x.test/data.jpg', 'width': 10, 'height': 5}, {'url': 'http://x.test/d2.jpg', 'thumbnail_url': 't'}, 'str', False]),
    ('header_video', [0, 5, 999999, '7', -3]), ('external_header_video', ['https://www.youtube.com/watch?v=x', 'https://youtu.be/abc', 'http://x.test/v.mp4', 'v.webm', '', 'ftp://x.test/v.ogv', 'http://x.test/v.MOV']),
]
HEADER_ATTRS = [{}, {'class': 'hdr'}, {'alt': 'Logo "q"', 'loading': 'eager'}, {'width': 5, 'sizes': 'x'}, {'src': 'http://other.test/o.jpg'}]


EDITOR_SHEETS = ['assets/css/editor-style.css', 'style.css', 'missing.css', '//fonts.test/x.css', 'https://x.test/a b.css',
                 '', '0', ['style.css', 'assets/css/editor-style.css'], ['a.css', 'a.css'], 'http://h.test/e.css?a=1&b=2', 'javascript:alert(1)']


def header_programs():
    rng = random.Random(20261206)
    out = []
    for i in range(80):
        ops = []
        for feature, args in rng.choice(HEADER_SUPPORTS):
            ops.append({'op': 'add_support', 'feature': feature, 'args': args})
        with_headers = rng.random() < 0.4
        if with_headers:
            ops.append({'op': 'register_default_headers', 'headers': rng.choice(DEFAULT_HEADERS)})
        for _ in range(rng.randrange(1, 4)):
            name, values = rng.choice(HEADER_MODS)
            ops.append({'op': 'set', 'name': name, 'value': rng.choice(values)})
        for _ in range(rng.randrange(4, 10)):
            kind = rng.choice(['get_custom_header', 'has_custom_header', 'has_header_video', 'get_header_video_url',
                               'the_header_video_url', 'is_header_video_active', 'get_header_video_settings',
                               'get_header_image_tag', 'the_header_image_tag', 'get_custom_header_markup',
                               'get_uploaded_header_images', 'get_header_image', 'unregister', '_custom_background_cb', '_custom_logo_header_styles',
                               'add_editor_style', 'add_editor_style', 'remove_editor_styles', 'get_editor_stylesheets', 'get_editor_stylesheets', 'get_theme_starter_content', 'get_theme_starter_content',
                               'the_custom_header_markup', 'require_if_theme_supports', 'jit'])
            op = {'op': kind}
            if kind in ('get_header_image_tag', 'the_header_image_tag'):
                op['attr'] = rng.choice(HEADER_ATTRS)
            if kind == 'add_editor_style':
                op['sheet'] = rng.choice(EDITOR_SHEETS)
            if kind == 'unregister':
                op = {'op': 'unregister_default_headers', 'header': rng.choice(['one', 'two', 'zzz', ['one', 'three']])}
            ops.append(op)
        out.append({'ops': ops})
    return out


CUSTOM_CSS_POSTS = [
    # (ID, post_name, post_status, post_date, post_content)
    (900001, 'twentytwentyfive', 'publish', '2024-01-01 00:00:00', 'body { color: red; }'),
    (900004, 'twentytwentyfive', 'publish', '2025-01-01 00:00:00', 'a{}</style><b>x</b>'),
    (900002, 'other-theme', 'draft', '2024-02-02 00:00:00', 'x{y:z}'),
    (900003, 'twentytwentyfour', 'trash', '2024-03-03 00:00:00', ''),
    (900005, 'twentytwentythree', 'publish', '2024-04-04 00:00:00', '0'),
]
CSS_OPS = ['wp_get_custom_css', 'wp_get_custom_css_post', 'wp_custom_css_cb']
CSS_STYLESHEETS = ['', 'twentytwentyfive', 'other-theme', 'twentytwentyfour', 'twentytwentythree', 'nope']


def custom_css_programs():
    rng = random.Random(20261207)
    out = []
    for _ in range(60):
        ops = []
        if rng.random() < 0.7:
            ops.append({'op': 'set', 'name': 'custom_css_post_id',
                        'value': rng.choice([-1, 900001, 900004, 900002, 900003, 999, 0, '900001', 'x', False])})
        for _ in range(rng.randrange(2, 6)):
            ops.append({'op': rng.choice(CSS_OPS), 'stylesheet': rng.choice(CSS_STYLESHEETS)})
        out.append({'ops': ops})
    return out


_COUNTERS = {}


def seed_custom_css(native, insert):
    import db_seed
    import instance
    for database in (instance.REFERENCE_DB, instance.TARGET_DB):
        if insert:
            _COUNTERS[database] = db_seed.auto_increment(native, database, 'wp_posts')
        native.sql(f"DELETE FROM `{database}`.wp_posts WHERE ID BETWEEN 900001 AND 900005")
        if not insert:
            db_seed.restore_auto_increment(native, database, 'wp_posts', _COUNTERS[database])
            continue
        for post_id, name, status, date, content in CUSTOM_CSS_POSTS:
            native.sql(
                f"INSERT INTO `{database}`.wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt,"
                f" post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt,"
                f" post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES"
                f" ({post_id}, 1, '{date}', '{date}', '{content}', '{name}', '', '{status}', 'closed', 'closed', '', '{name}', '', '',"
                f" '{date}', '{date}', '', 0, '', 0, 'custom_css', '', 0)")


def custom_css_suite(native, root, local, binary, config, selected):
    if selected is not None and selected != 'theme-api:custom-css':
        return []
    seed_custom_css(native, True)
    try:
        return run_suite(native, root, local, binary, config, selected, 'theme-api:custom-css', custom_css_programs(), key='ops',
                         options=['theme_mods_twentytwentyfive', 'mods_Twenty Twenty-Five'])
    finally:
        seed_custom_css(native, False)


def wpdb_suite(native, root, local, binary, config, selected):
    if selected is not None and selected != 'theme-api:wpdb':
        return []
    import wpdb_programs
    wpdb_programs.setup(native, True)
    try:
        return run_suite(native, root, local, binary, config, selected, 'theme-api:wpdb',
                         [{'ops': [p]} for p in wpdb_programs.programs()], key='ops')
    finally:
        wpdb_programs.setup(native, False)


def category_template_suite(native, root, local, binary, config, selected):
    if selected is not None and selected != 'theme-api:category-template':
        return []
    import category_template_programs
    category_template_programs.setup(native, True)
    try:
        return run_suite(native, root, local, binary, config, selected, 'theme-api:category-template',
                         [{'ops': [p]} for p in category_template_programs.programs()], key='ops')
    finally:
        category_template_programs.setup(native, False)


def cases(native, root, local, binary, config, selected):
    return (run_suite(native, root, local, binary, config, selected, 'theme-api:paths', programs())
            + run_suite(native, root, local, binary, config, selected, 'theme-api:supports', support_programs(),
                        key='ops')
            + run_suite(native, root, local, binary, config, selected, 'theme-api:mods', mods_programs(), key='ops',
                        options=['theme_mods_twentytwentyfive', 'mods_Twenty Twenty-Five'])
            + [r for suite, corpus in allowed_suites()
               for r in run_suite(native, root, local, binary, config, selected, suite, corpus, key='ops',
                                  options=('allowedthemes', 'allowed_themes'))]
            + run_suite(native, root, local, binary, config, selected, 'theme-api:theme', theme_programs(), key='ops')
            + run_suite(native, root, local, binary, config, selected, 'theme-api:active', active_programs(), key='ops')
            + run_suite(native, root, local, binary, config, selected, 'general-template:funcs', general_programs(), key='ops')
            + run_suite(native, root, local, binary, config, selected, 'theme-api:cron',
                        [{'ops': [p]} for p in __import__('cron_programs').programs()], key='ops', options=('cron',))
            + run_suite(native, root, local, binary, config, selected, 'general-template:modules',
                        [{'ops': [p]} for p in __import__('modules_programs').programs()], key='ops')
            + run_suite(native, root, local, binary, config, selected, 'general-template:deps',
                        [{'ops': [p]} for p in __import__('deps_programs').programs()], key='ops')
            + custom_css_suite(native, root, local, binary, config, selected)
            + wpdb_suite(native, root, local, binary, config, selected)
            + category_template_suite(native, root, local, binary, config, selected)
            + run_suite(native, root, local, binary, config, selected, 'theme-api:theme-files',
                        [{'ops': [{'op': 'theme_files', 'stylesheet': st, 'post_type': pt}]}
                         for st in ('', 'twentytwentyfive', 'twentytwentyfour', 'twentytwentythree', 'missing-theme')
                         for pt in ('page', 'post', 'attachment', 'nope', 'wp_block')], key='ops', install_root=True)
            + run_suite(native, root, local, binary, config, selected, 'general-template:loader',
                        __import__('loader_programs').programs(), key='ops')
            + run_suite(native, root, local, binary, config, selected, 'theme-api:vars',
                        __import__('vars_programs').programs(), key='ops')
            + run_suite(native, root, local, binary, config, selected, 'theme-api:header', header_programs(), key='ops',
                        options=['theme_mods_twentytwentyfive', 'mods_Twenty Twenty-Five'])
            + run_suite(native, root, local, binary, config, selected, 'theme-api:features', feature_programs(),
                        key='ops'))


def run_suite(native, root, local, binary, config, selected, suite, corpus, key='calls', options=(), install_root=False):
    if selected is not None and selected != suite:
        return []
    names = ['template', 'stylesheet']
    originals = {n: native.wp('option', 'get', n, check_missing=True) for n in names}
    stored = {n: native.wp('option', 'get', n, '--format=json', check_missing=True) for n in options}
    inputs = local / f'theme-api-check-{os.getpid()}.json'
    inputs.write_text(json.dumps({'suite': suite, 'programs': corpus}))
    try:
        expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-api-check.php'), str(inputs)))
        extra = ['--root', str(root)] if install_root else []
        result = subprocess.run([str(binary), 'theme-api-check', '--config', str(config), *extra, str(inputs)],
                                text=True, capture_output=True, timeout=300)
    finally:
        inputs.unlink(missing_ok=True)
        for n, v in originals.items():
            native.wp('option', 'update', n, v or '')
        for n, v in stored.items():
            if v:
                native.wp('option', 'update', n, v, '--format=json')
            else:
                native.wp('option', 'delete', n)
    if result.returncode:
        raise RuntimeError('Theme check probe failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = []
    skipped = 0
    for program, want, got in zip(corpus, expected, actual):
        for step, a, b in zip(program[key], want, got):
            if a == '__skip__':
                skipped += 1
                continue
            if a != b:
                differences.append({'setup': program.get('setup'), 'call': step, 'reference': a, 'wprs': b})
    if len(expected) != len(actual):
        differences.append({'count': [len(expected), len(actual)]})
    return [{'id': suite, 'kind': 'theme-api', 'passed': not differences,
             'programs': len(corpus) * len(corpus[0][key]), 'skipped_undefined': skipped,
             'nonempty_reference': sum(1 for w in expected for x in w if x not in ('', False, None, [], {}, '__skip__')),
             'differences': differences[:3000]}]
