"""Inputs for wp-includes/deprecated.php helpers; results come from pinned PHP."""
import random

SOURCE = 'wp-includes/deprecated.php'
COUNTS = {
    'addslashes_gpc': 128, 'attribute_escape': 128, 'js_escape': 128, 'clean_url': 192,
    'wp_specialchars': 192, 'like_escape': 128, 'format_to_post': 64, 'wp_kses_js_entities': 192,
    'clean_pre': 128, 'funky_javascript_fix': 128, 'funky_javascript_callback': 64,
    'addslashes_strings_only': 96, 'wp_slash_strings_only': 96,
    'wp_timezone_supported': 2, 'gzip_compression': 2, 'global_terms_enabled': 2, 'is_comments_popup': 2,
    'is_plugin_page': 4, 'debug_fopen': 16, 'debug_fclose': 16, 'debug_fwrite': 16,
    'default_topic_count_text': 32, 'popuplinks': 128,
    'wp_skip_border_serialization': 64, 'wp_skip_spacing_serialization': 64,
    'wp_skip_dimensions_serialization': 64,
    'wp_tinycolor_bound01': 192, '_wp_tinycolor_bound_alpha': 128, 'wp_tinycolor_rgb_to_rgb': 128,
    'wp_tinycolor_hue_to_rgb': 192, 'wp_tinycolor_hsl_to_rgb': 192, 'wp_tinycolor_string_to_rgb': 384,
    'get_settings': 24, 'noindex': 24, 'wp_no_robots': 24, 'make_url_footnote': 128,
    'wp_convert_bytes_to_hr': 128, 'wp_htmledit_pre': 128, 'wp_richedit_pre': 128,
}
FUNCTIONS = {name: (SOURCE, count) for name, count in COUNTS.items()}

TEXTS = [
    '<a href="x">y</a>', '<A HREF=x>', '<a >z>', '<a href="a\nb">', '<a x', '<a  >', '<a>', 'a<a href=1>b<a href=2>c',
    '', 'plain', "it's", 'say "hi"', "a'b\"c", 'a & b', 'a &amp; b', '<b>bold</b>', 'x < y > z',
    '100% sure_thing', '%_%_', 'back\\slash', "tab\there\nnewline\r\nend", 'é ü 日本語 😀',
    '\xff\xfe', 'ok\x00nul', "line1\nline2", "O'Reilly & \"Sons\" <ltd>", '&#39; &#x27; &quot;',
    '&{alert(1)}', '& {a}b;', '&\t\n{x}   ;rest', '&{unclosed', 'a&{x}{y}b', '&{}', '& x{y}', '&{a}  b;',
    '&&{x};', "&{a\n}", '%u0041%u00e9%u4E2D', '%u00ZZ', '%U0041', '%u004', 'a%u0041b%u263A',
    '<br />x<br/>y<br>z', '<p>para</p>', '<p>a</p><p>b<br></p>', '</pre>', 'javascript:alert(1)',
    'http://example.com/a b?x=1&y=2', 'https://example.com/ü', 'ftp://host/f', 'mailto:a@b.co',
    'example.com/path', '//example.com', '/relative', 'http://a.com/<script>', "http://a.com/'q'",
    'data:text/html,x', 'javascript://x', 'HTTP://UPPER.COM', ' http://lead.space',
]
QUOTES = [0, 1, 2, 3, 4, '2', 'ENT_QUOTES', None, True, 8]
CHARSETS = [False, 'UTF-8', 'ISO-8859-1', 'utf8', 'utf-8', 'ISO-8859-15']
PROTOCOLS = [None, ['http'], ['https', 'mailto'], ['javascript'], [], ['ftp', 'http', 'https']]
CONTEXTS = ['display', 'db', 'raw', 'DB', '', 'x']
HEXES = ['0', '41', 'ff', 'FFFF', '263a', '00e9', '1', '0000', '7fffffff', 'abcdef01', 'DEAD']


def text(rng):
    out = b''
    for _ in range(rng.randrange(1, 4)):
        out += rng.choice(TEXTS).encode() if rng.random() < .9 else rng.choice([b'\xff', b'\xc3', b'\xe2\x82', b'\x80'])
    return out


def scalar(rng):
    return rng.choice([None, True, False, 0, 1, -7, 42, 1.5, {'hex': text(rng).hex()}, {'hex': b''.hex()}])


def value(rng, depth=0):
    if depth > 2 or rng.random() < .6:
        return scalar(rng)
    items = []
    for _ in range(rng.randrange(0, 4)):
        key = rng.choice([{'hex': text(rng).hex()}, 0, 1, 5, {'hex': b'k'.hex()}, {'hex': b'7'.hex()}])
        items.append([key, value(rng, depth + 1)])
    return {'array': items}


SKIP = b'__experimentalSkipSerialization'
SUPPORT_KEYS = [b'__experimentalBorder', b'spacing', b'__experimentalDimensions', b'color', b'other']


def supports_value(rng):
    if rng.random() < .15:
        return rng.choice([None, False, 0, {'array': []}])
    items = []
    for key in rng.sample(SUPPORT_KEYS, rng.randrange(0, 4)):
        inner = rng.choice([
            False, True, 1, 0, None, {'hex': b'x'.hex()}, {'array': []},
            {'array': [[{'hex': SKIP.hex()}, rng.choice([True, False, 1, 0, None, {'hex': b'0'.hex()}, {'hex': b'a'.hex()}, {'array': []}])]]},
            {'array': [[{'hex': b'other'.hex()}, True]]},
            {'array': [[{'hex': SKIP.hex()}, True], [{'hex': b'o'.hex()}, False]]},
        ])
        items.append([{'hex': key.hex()}, inner])
    return {'array': items}


NUMS = ['0', '1', '255', '256', '127.5', '50%', '100%', '1.0', '1.', '.5', '-5', '1e2', 'abc', '', ' 12', '12 ',
        '0.5', '99.9%', '360', '361', '359.99', '1.5', '300', '+7', '0%', '.', '-', '1.00000001', '254.9999999',
        '255.0000001', '12abc', '0x1A', '2e-1']
COLORS = ['#fff', '#FFF', 'fff', '#ffff', '#abcd', '#a1b2c3', 'A1B2C3', '#a1b2c3d4', '#00000000', '#ffffffff', '#12345',
          '#12', '#gggggg', 'transparent', 'TRANSPARENT', ' #fff ', 'rgb(255,0,0)', 'rgb(255, 128, 0)', 'RGB(10 20 30)',
          'rgb(100%,50%,0%)', 'rgb(1.5, 2.5, 3.5)', 'rgb(300,-5,0)', 'rgba(255,0,0,0.5)', 'rgba(1,2,3,1)',
          'rgba(1,2,3,2)', 'rgba(1,2,3,.25)', 'rgba(1,2,3,-1)', 'hsl(0,100%,50%)', 'hsl(120, 50%, 25%)', 'hsl(360,0%,100%)',
          'hsl(200 40% 60%)', 'hsla(240,100%,50%,0.3)', 'hsla(0,0%,0%,1)', 'hsla(10,20%,30%,5)', 'rgb(1,2)', 'rgb(1,2,3,4)',
          'rgb 1 2 3', 'rgb(a,b,c)', 'red', '', 'hsl(0,0%,50%)', 'hsl(180, 100%, 25%)', 'hsl(90,100%,75%)',
          '\t#abc\n', 'rgb(  1 , 2 , 3 )', 'rgba(255,255,255,0.0)', '#0f08', '#f0f8']


def num_value(rng):
    return rng.choice([{'hex': rng.choice(NUMS).encode().hex()}, {'hex': rng.choice(NUMS).encode().hex()},
                       rng.choice([0, 1, 255, 100, 360, 7, -3, 0.5, 1.0, 127.5, 254.99999, 300.5])])


BYTES = [0, 1, 512, 1023, 1024, 1025, 1536, 1048576, 5 * 1024 ** 3, 1024 ** 4, 1024 ** 5, -1, -1024, 2 ** 62,
         0.5, 1.5, 1e30, 1023.9999, 123456789.0, 2.5e12]


def bytes_value(rng, n):
    if n < len(BYTES):
        return BYTES[n]
    return rng.choice([rng.randrange(0, 2 ** rng.randrange(1, 60)), rng.random() * 10 ** rng.randrange(0, 16)])


OPT_VALUES = ['0', '1', '2', '', 'yes', '0.0', ' 0', 'http://example.org', 'https://a.test/blog']
LINK_TEXTS = [
    'see <a href="http://a.com/x">link</a> here', '<a href="/rel">r</a> and <A HREF="HTTPS://B.com">u</a>',
    '<a class="c" href="page.php?x=1" id="i">text <b>b</b></a> tail', '<a href="a">1</a><a href="b">2</a><a href="a">1</a>',
    'no links <b>here</b>', '<a href="x"></a>', 'multi\nline <a href="u">a\nb</a>', '<a href="">e</a>',
    '<a href="http://x/">t</a> <a href="mailto:a@b.c">m</a> <a href="HTTP://Y/z">y</a>', '<p>para <a href="//c.d/e">cd</a></p>',
    '<a name=n href="p">q</a> & <i>i</i>', '<a href="u">dup</a> dup <a href="v">dup</a>',
]


def programs(function):
    rng = random.Random(20261201 + list(COUNTS).index(function))
    out = []
    for n in range(COUNTS[function]):
        raw = TEXTS[n].encode() if n < len(TEXTS) else text(rng)
        item = {'hex': raw.hex()}
        if function in ('addslashes_gpc', 'format_to_post', 'wp_slash_strings_only', 'addslashes_strings_only'):
            item = {'value': {'hex': raw.hex()} if n < len(TEXTS) // 2 else value(rng)}
            if function == 'addslashes_strings_only' and item['value'] is not None and isinstance(item['value'], dict) \
                    and 'array' in item['value']:
                item = {'value': scalar(rng)}
        elif function == 'clean_url':
            item['protocols'] = rng.choice(PROTOCOLS)
            item['context'] = rng.choice(CONTEXTS)
        elif function == 'wp_specialchars':
            if rng.random() < .4:
                item['args'] = None
            else:
                item['args'] = {'quote': rng.choice(QUOTES), 'charset': rng.choice(CHARSETS), 'double': rng.random() < .5}
        elif function == 'clean_pre':
            if rng.random() < .5:
                item = {'text': raw.hex()}
            else:
                item = {'m1': raw.hex(), 'm2': rng.choice(TEXTS).encode().hex()}
        elif function in ('wp_skip_border_serialization', 'wp_skip_spacing_serialization',
                          'wp_skip_dimensions_serialization'):
            item = {'supports': supports_value(rng)}
        elif function == 'is_plugin_page':
            item = {'set': n % 2 == 0}
        elif function == 'debug_fwrite':
            item = {'hex': raw.hex(), 'debug': False}
        elif function == 'default_topic_count_text':
            item = {'value': scalar(rng)}
        elif function in ('wp_timezone_supported', 'gzip_compression', 'global_terms_enabled', 'is_comments_popup'):
            item = {}
        elif function in ('get_settings', 'noindex', 'wp_no_robots', 'make_url_footnote'):
            item = {'home': rng.choice([v for v in OPT_VALUES if v]), 'blog_public': rng.choice(OPT_VALUES)}
            if function == 'get_settings':
                item['name'] = rng.choice(['home', 'blog_public', 'zzz_missing_option'])
            elif function == 'make_url_footnote':
                item['hex'] = (LINK_TEXTS[n] if n < len(LINK_TEXTS) else rng.choice(LINK_TEXTS + TEXTS)).encode().hex()
        elif function == 'wp_convert_bytes_to_hr':
            item = {'n': bytes_value(rng, n)}
        elif function == 'wp_tinycolor_bound01':
            item = {'n': num_value(rng), 'max': rng.choice([255, 360, 100])}
        elif function == '_wp_tinycolor_bound_alpha':
            item = {'n': num_value(rng)}
        elif function == 'wp_tinycolor_rgb_to_rgb':
            item = {'r': num_value(rng), 'g': num_value(rng), 'b': num_value(rng)}
        elif function == 'wp_tinycolor_hsl_to_rgb':
            item = {'h': num_value(rng), 's': num_value(rng), 'l': num_value(rng)}
        elif function == 'wp_tinycolor_hue_to_rgb':
            f = lambda: float(rng.choice([0, 1, .5, .25, .75, -.2, 1.2, 1 / 6, 1 / 3, 2 / 3, rng.random(), rng.random() * 2 - .5]))
            item = {'p': f(), 'q': f(), 't': f()}
        elif function == 'wp_tinycolor_string_to_rgb':
            item = {'hex': (COLORS[n] if n < len(COLORS) else rng.choice(COLORS)).encode().hex()}
            if n >= len(COLORS) and rng.random() < .5:
                item = {'hex': ('rgb(%s,%s,%s)' % tuple(rng.choice(NUMS[:12]) for _ in range(3))).encode().hex()} if rng.random() < .5 \
                    else {'hex': ('hsla(%s,%s,%s,%s)' % tuple(rng.choice(NUMS[:12]) for _ in range(4))).encode().hex()}
        elif function == 'funky_javascript_fix':
            item['ie'] = rng.random() < .6
        elif function == 'funky_javascript_callback':
            item = {'hex': rng.choice(HEXES).encode().hex()}
        out.append(item)
    return out
