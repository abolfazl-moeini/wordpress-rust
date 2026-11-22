"""Inputs for the pure shortcodes.php helpers; results come from pinned PHP."""
import random

SOURCE = 'wp-includes/shortcodes.php'
COUNTS = {
    'get_shortcode_regex': 128, 'get_shortcode_atts_regex': 1, 'shortcode_parse_atts': 1024,
    'unescape_invalid_shortcodes': 256, 'get_shortcode_tags_in_content': 512, 'has_shortcode': 512,
    'strip_shortcodes': 1024, 'do_shortcodes_in_html_tags': 1024, 'do_shortcode': 1024,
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
        elif function in ('do_shortcodes_in_html_tags', 'do_shortcode'):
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
