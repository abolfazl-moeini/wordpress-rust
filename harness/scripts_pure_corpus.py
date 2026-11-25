"""Pure helpers of wp-includes/script-loader.php; results always come from the pinned PHP."""
import random

SOURCE = 'wp-includes/script-loader.php'
SCRIPT = 'harness/php/scripts-pure-golden.php'
COUNTS = {
    'wp_js_dataset_name': 256,
    'wp_html_custom_data_attribute_name': 256,
    'wp_prototype_before_jquery': 128,
    '_wp_normalize_relative_css_links': 320,
    'wp_scripts_get_suffix': 4,
    'wp_should_load_separate_core_block_assets': 48,
    'wp_should_load_block_assets_on_demand': 96,
}
GOLDENS = {name: (SOURCE, count) for name, count in COUNTS.items()}

DATA_NAMES = ['data-', 'data-a', 'data-foo-bar', 'DATA-Foo-Bar', 'data-foo--bar', 'data-foo-', 'data--x', 'data-1-2',
              'data-a-1', 'data-x-Y-z', 'data-foo bar', 'data-foo=bar', 'data-foo/bar', 'data-foo>', 'data-\tx', 'x-data',
              'data', 'dat', '', 'data-É', 'data-a-é', 'data-a-B-c-D', 'data-ab-cd-ef-', 'data-wp-on--click', 'data-wp-bind--hidden',
              'data-aB', 'data-a-b-c', 'data-aaa-bbb', 'DaTa-xY-zZ', 'data-\x0cx', 'data-x\n']
JS_NAMES = ['', 'a', 'fooBar', 'FooBar', 'fooBARbaz', 'foo-bar', 'foo bar', 'foo=bar', 'foo/bar', 'foo>', 'a1B2', 'ABC',
            'wpOnClick', 'x\ty', 'é', 'aÉb', 'dataFoo', 'a\n', 'ab\x0cc', 'zZ', 'A']
HANDLES = ['jquery', 'prototype', 'a', 'b', 'jquery-core', 'x', 'PROTOTYPE', 'Jquery']
CSS = [
    'a{background:url(img/a.png)}', 'a{background:url( "img/a.png" )}', "a{background:url('./img/a.png')}",
    'a{background:url(http://x.test/a.png)}', 'a{background:url(/abs/a.png)}', 'a{background:url(#frag)}',
    'a{background:url(data:image/png;base64,AAA)}', 'a{background:url(../fonts/f.woff)}', 'a{b:url(x) c:url(y)}',
    'url( ) url(  x)', 'url(', 'URL(x)', 'a{background:url(  "  img/a.png  "  )}', 'url(\n\timg/a.png)', 'url("")',
    'url(https://a/b)url(c)', 'a{background: url (x)}', 'url (x)', 'x url(./../a.png)', 'url(a/./b/./c.png)',
    'url(\'a b.png\')', 'url(a.png', 'url("a.png', "url('x')", 'url(x"y)', '', 'no urls here', 'url(é.png)',
    '@import url(styles/other.css);', 'url(  )', 'url( \'\' )', 'url(\x0bx)',
]
SHEETS = ['http://example.org/wp-content/themes/t/style.css', 'http://example.org/css/s.css', 'https://x.test/a/b/c.css',
          '/rel/dir/style.css', 'style.css', '', 'http://example.org/', 'http://example.org', '//cdn.test/x/y.css',
          'http://example.org/a/./b/s.css', 'http://example.org:8080/a/s.css', 'http://example.org/a/s.css?ver=1']
VALUES = [True, False, None, 1, 0, 'x', '', [], 'true']


def programs_for(function):
    rng = random.Random(f'scripts-{function}')
    count = COUNTS[function]
    out = []
    if function == 'wp_js_dataset_name':
        while len(out) < count:
            out.append({'hex': rng.choice(DATA_NAMES).encode().hex()})
    elif function == 'wp_html_custom_data_attribute_name':
        while len(out) < count:
            out.append({'hex': rng.choice(JS_NAMES + DATA_NAMES).encode().hex()})
    elif function == 'wp_prototype_before_jquery':
        while len(out) < count:
            out.append({'handles': [rng.choice(HANDLES) for _ in range(rng.randrange(0, 7))]})
    elif function == '_wp_normalize_relative_css_links':
        while len(out) < count:
            css = ''.join(rng.choice(CSS) for _ in range(rng.randrange(1, 3)))
            out.append({'css': css.encode().hex(), 'url': rng.choice(SHEETS).encode().hex()})
    elif function == 'wp_scripts_get_suffix':
        out = [{'type': t} for t in ('', 'dev', 'x', 'DEV')]
    else:
        while len(out) < count:
            out.append({'sep': rng.choice(VALUES + ['unset']), 'demand': rng.choice(VALUES + ['unset'])})
    return out
