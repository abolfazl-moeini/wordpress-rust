"""Inputs for the pure shortcodes.php helpers; results come from pinned PHP."""
import random

SOURCE = 'wp-includes/shortcodes.php'
COUNTS = {
    'get_shortcode_regex': 128, 'get_shortcode_atts_regex': 1, 'shortcode_parse_atts': 1024,
    'unescape_invalid_shortcodes': 256, 'get_shortcode_tags_in_content': 512, 'has_shortcode': 512,
    'strip_shortcodes': 1024, 'do_shortcodes_in_html_tags': 1024, 'do_shortcode': 1024,
    'add_shortcode': 256, 'remove_shortcode': 256, 'remove_all_shortcodes': 128, 'shortcode_exists': 256,
    'shortcode_atts': 512,
    '_filter_do_shortcode_context': 1, 'apply_shortcodes': 256, 'do_shortcode_tag': 512,
}
FUNCTIONS = {name: (SOURCE, count) for name, count in COUNTS.items()}

# Valid add_shortcode() names, including regex metacharacters for preg_quote().
TAGS = ['gallery', 'caption', 'a', 'a-b', 'x_y', 'foo', 'foobar', 'a.b', 'c+d', 'q?', 'é', '0', 'b(1)', 'h*', 'p|q']
ATTS = [' ', '  ', 'x="1"', "y='2'", 'z=3', '"q"', "'r'", 'X=4', 'A-b="c d"', 'n_1=\'e\'', '0=x', '5=five', '-2=m',
        '\\', '\\n', '\\x41', '\\101', '\\q', '<b>', '</b>', '<i', '>', '=', '"', "'", 'é', ' ', '​',
        '\t', '\n', 'url="http://x/?a=1&b=2"', 'flag', '0', '""', "''", 'k = "v"', 'k= v']
TEXT = ['[', ']', '[/', '/]', '[[', ']]', ' ', 'x="1"', 'y=\'2\'', '"q"', 'text', '0', '\n', '<b>', '</b>',
        '<a href="[foo]">', '<img alt="]">', '<p [a]>', '&#91;', '&#93;', '&#091;', '<!--[if IE]>', '<![CDATA[x]]>',
        '<!-- [foo] -->', '-', '/', '=', 'é', '&', '<', '>']


def pieces(rng, items, most):
    return ''.join(rng.choice(items) for _ in range(rng.randrange(0, most)))


def content(rng, registered):
    out = ''
    for _ in range(rng.randrange(0, 8)):
        kind = rng.random()
        tag = rng.choice(registered + ['nope', 'fo', 'foob'])
        if kind < .35:
            out += f'[{tag}{pieces(rng, ATTS, 3)}]'
        elif kind < .5:
            out += f'[{tag}{pieces(rng, ATTS, 2)}]{pieces(rng, TEXT, 3)}[/{tag}]'
        elif kind < .6:
            out += f'[{tag}/]' if rng.random() < .5 else f'[{tag} /]'
        elif kind < .7:
            out += f'[[{tag}]]' if rng.random() < .5 else f'[[{tag}]x[/{tag}]]'
        else:
            out += pieces(rng, TEXT, 3)
    return out


# The golden registers wprs_shortcode_echo(): `r` is returned as is, other
# tags render as {tag|content} (~ for a self-closing tag).
RESULTS = ['http://x/', 'javascript:alert(1)', 'x" onclick="y', "x' y='z", '', ' ', '<b>', 'a b', '&amp;',
           'mailto:a@b', '/rel', '#f', 'é', 'data:x', 'HTTP://X/?a=1&b=2', 'on', '"', "'", '[', ']']
ELEMENTS = ['a', 'img', 'div', 'p', 'span', 'input', 'A', 'b', 'x-y']
NAMES = ['href', 'src', 'title', 'class', 'onclick', 'style', 'alt', 'data-x', 'value', 'HREF']


def code(rng, registered):
    tag = rng.choice(registered + ['nope'])
    att = ''
    if rng.random() < .6:
        r = rng.choice(RESULTS).replace('"', '&quot;' if rng.random() < .5 else '')
        att = f' r="{r}"' if "'" in r or rng.random() < .5 else f" r='{r}'"
    kind = rng.random()
    if kind < .6:
        return f'[{tag}{att}]'
    if kind < .8:
        return f'[{tag}{att}]{rng.choice(["", "x", "<i>", "a b"])}[/{tag}]'
    if kind < .9:
        return f'[[{tag}{att}]]'
    return f'[{tag}{att} /]'


def attribute(rng, registered):
    sc = code(rng, registered) if rng.random() < .8 else rng.choice(['[', ']', '[]', 'x'])
    name = rng.choice(NAMES)
    pre, post = rng.choice(['', 'x', ' ', 'http://a/']), rng.choice(['', 'y', ' '])
    return rng.choice([f'{name}="{pre}{sc}{post}"', f"{name}='{pre}{sc}{post}'", f'{name}={sc}', sc,
                       f'{sc}="v"', f'{name}', f'{name}="v{sc}"x', f'{name}="[{sc}"'])


def html(rng, registered):
    out = ''
    for _ in range(rng.randrange(1, 6)):
        kind = rng.random()
        if kind < .55:
            attrs = ''.join(' ' + attribute(rng, registered) for _ in range(rng.randrange(0, 4)))
            out += f'<{rng.choice(ELEMENTS)}{attrs}{rng.choice([">", " />", "/>", ">", ""])}'
        elif kind < .62:
            out += f'</{rng.choice(ELEMENTS)} {code(rng, registered)}>'
        elif kind < .7:
            out += f'<{rng.choice(["", " ", "  "])}{code(rng, registered)}{rng.choice(["", " x", " <y"])}>'
        elif kind < .76:
            out += rng.choice(['<!-- ', '<![CDATA[ ']) + code(rng, registered) + rng.choice([' -->', ']]>'])
        elif kind < .9:
            out += code(rng, registered)
        else:
            out += pieces(rng, TEXT, 3)
    return out


def programs(function):
    rng = random.Random(20261123 + list(COUNTS).index(function))
    out = []
    for _ in range(COUNTS[function]):
        registered = rng.sample(TAGS, rng.randrange(1, 7))
        if function == 'get_shortcode_regex':
            item = {'tagnames': [t.encode().hex() for t in registered]}
        elif function == 'get_shortcode_atts_regex':
            item = {}
        elif function == 'shortcode_parse_atts':
            raw = pieces(rng, ATTS, 9).encode()
            if rng.random() < .03:
                raw += b'\xff'
            item = {'hex': raw.hex()}
        elif function == 'unescape_invalid_shortcodes':
            item = {'hex': pieces(rng, TEXT, 9).encode().hex()}
        elif function == '_filter_do_shortcode_context':
            item = {}
        elif function in ('do_shortcodes_in_html_tags', 'do_shortcode', 'apply_shortcodes'):
            text = html(rng, registered).encode()
            if rng.random() < .02:
                text += b'\xff'
            item = {'registered': [t.encode().hex() for t in registered], 'hex': text.hex(),
                    'ignore_html': rng.random() < .2, 'callback': 'echo'}
        else:
            item = {'registered': [t.encode().hex() for t in registered], 'hex': content(rng, registered).encode().hex()}
            if function == 'has_shortcode':
                item['tag'] = rng.choice(registered + ['nope', 'fo']).encode().hex()
        out.append(item)
    return out


# Registry names: valid, numeric (integer array keys) and reserved-character names.
NAMES_REG = [b'foo', b'Foo', b'bar', b'a-b', b'x_y', b'0', b'1', b'01', b'-1', b'1.5', b'\xc3\xa9', b'\xff', b'a\x7f',
             b'', b' ', b'\t', b'\x0b', b'\x00', b'a b', b' foo', b'foo ', b'a/b', b'a=b', b'[x]', b'<x>', b'a&b',
             b'a\x00', b'a\x1f', b'a!b', b'a"b', b"a'b", b'a.b']
EMPHASIS = {'add_shortcode': 'add', 'remove_shortcode': 'remove', 'remove_all_shortcodes': 'remove_all',
            'shortcode_exists': 'exists'}
ATT_KEYS = [b'id', b'size', b'0', b'1', b'Size', b'a-b', b'', b' ', b'\xc3\xa9', b'01', b'-1', b'x']
ATT_VALUES = [{'hex': ''}, {'hex': '30'}, {'hex': '78'}, {'hex': '3c623e'}, 0, 1, -1, True, False, None, 1.5]
SHORTCODE_NAMES = [b'', b'0', b'00', b'foo', b'x', b'a-b', b'\xc3\xa9', b'gallery', b' ']


def registry_ops(rng, function):
    ops = []
    for _ in range(rng.randrange(1, 12)):
        op = EMPHASIS[function] if rng.random() < .4 else rng.choice(['add', 'add', 'remove', 'exists', 'remove_all'])
        if op == 'remove_all' and rng.random() < .7 and function != 'remove_all_shortcodes':
            op = 'add'
        item = {'op': op}
        if op != 'remove_all':
            item['tag'] = rng.choice(NAMES_REG).hex()
        ops.append(item)
    return {'ops': ops}


def att_pairs(rng, most):
    return [[rng.choice(ATT_KEYS).hex(), rng.choice(ATT_VALUES)] for _ in range(rng.randrange(0, most))]


def atts_program(rng):
    atts = rng.choice([{'hex': ''}, {'hex': '78'}, None, 0]) if rng.random() < .15 else att_pairs(rng, 6)
    return {'pairs': att_pairs(rng, 6), 'atts': atts, 'shortcode': rng.choice(SHORTCODE_NAMES).hex()}


def tag_program(rng):
    tag = rng.choice(TAGS)
    raw_atts = pieces(rng, ATTS, 5)
    escaped = rng.random() < .15
    p1 = '[' if escaped or rng.random() < .1 else rng.choice(['', 'x'])
    p6 = ']' if escaped or rng.random() < .1 else rng.choice(['', 'y'])
    has_content = rng.random() < .5
    inner = pieces(rng, TEXT, 3) if has_content else None
    p4 = '' if has_content else ('/' if rng.random() < .3 else '')
    if has_content:
        whole = f'{p1}[{tag}{raw_atts}]{inner}[/{tag}]{p6}'
        m = [whole, p1, tag, raw_atts, p4, inner, p6]
    else:
        whole = f'{p1}[{tag}{raw_atts}{p4}]{p6}'
        m = [whole, p1, tag, raw_atts, p4] + (['', p6] if p6 else [])
    mode = rng.choice(['echo', 'echo', 'echo', 'empty', 'invalid', 'missing'])
    pre = rng.choice([None, None, None, b'PRE'.hex(), b''.hex()])
    post = rng.choice([None, None, None, b'POST'.hex(), b''.hex()])
    return {'m': [x.encode().hex() for x in m], 'tag': tag.encode().hex(), 'mode': mode, 'pre': pre, 'post': post}


_programs = programs


def programs(function):
    if function in EMPHASIS:
        rng = random.Random(20261123 + list(COUNTS).index(function))
        return [registry_ops(rng, function) for _ in range(COUNTS[function])]
    if function == 'shortcode_atts':
        rng = random.Random(20261123 + list(COUNTS).index(function))
        return [atts_program(rng) for _ in range(COUNTS[function])]
    if function == 'do_shortcode_tag':
        rng = random.Random(20261123 + list(COUNTS).index(function))
        return [tag_program(rng) for _ in range(COUNTS[function])]
    return _programs(function)
