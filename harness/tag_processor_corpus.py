"""WP_HTML_Tag_Processor programs; results always come from the pinned PHP class.

Each program tokenizes an HTML fragment (via next_token or next_tag queries),
records every token's observable state, applies edits at chosen tokens and
returns the updated HTML. Fragments mix well-formed and malformed markup,
every comment/PI/doctype form, raw-text elements and truncated input.
"""
import random

FUNCTION = 'WP_HTML_Tag_Processor::next_token'
SOURCE = 'wp-includes/html-api/class-wp-html-tag-processor.php'
COUNT = 2048

TAGS = ['div', 'p', 'span', 'a', 'img', 'br', 'DIV', 'Img', 'pre', 'listing', 'svg', 'math', 'x-custom', 'li', 'p1', 'h1']
RAW = ['script', 'style', 'textarea', 'title', 'iframe', 'noembed', 'noframes', 'xmp', 'SCRIPT', 'TextArea']
NAMES = ['class', 'id', 'href', 'src', 'data-x', 'title', 'CLASS', 'Class', 'style', 'hidden', 'aria-label',
         'data-wp-on--click', 'x', 'action', 'srcset', 'xlink:href', '=weird', 'a\x00b']
VALUES = ['', 'one', 'one two', ' one  two ', 'a&amp;b', '&quot;q&quot;', 'x"y', "x'y", 'javascript:alert(1)',
          'https://example.com/?a=1&b=2', 'wp-block', 'é', 'tab\there', 'line\nbreak', '&#x26;', 'one one two']
TEXT = ['hello', ' ', '\n', '&amp;', '&nbsp;', '&#32;', 'a < b', 'a<b', '\x00', '\x00\x00x', 'café', '&notit;',
        '&lt;', '\r\n', '  \t', '< ', '&', '<3', '</>', '</ x>', '<?', '<!', '<!-', '<!--']


def attribute(rng):
    name = rng.choice(NAMES)
    kind = rng.randrange(6)
    value = rng.choice(VALUES)
    if kind == 0:
        return f' {name}'
    if kind == 1:
        return f' {name}="{value.replace(chr(34), "&quot;")}"'
    if kind == 2:
        return f" {name}='{value.replace(chr(39), '&#39;')}'"
    if kind == 3:
        return f' {name}={value.replace(" ", "").replace(">", "") or "v"}'
    if kind == 4:
        return f' {name} = "{value.replace(chr(34), "")}"'
    return f'/{name}="{value.replace(chr(34), "")}"'


def piece(rng, depth=0):
    kind = rng.randrange(20)
    if kind < 5:
        tag = rng.choice(TAGS)
        attrs = ''.join(attribute(rng) for _ in range(rng.randrange(4)))
        closer = rng.choice(['>', '>', '/>', ' />', ' >'])
        return f'<{tag}{attrs}{closer}'
    if kind < 7:
        return f'</{rng.choice(TAGS)}{rng.choice(["", " x=1", "  "])}>'
    if kind < 10:
        return rng.choice(TEXT)
    if kind == 10:
        return rng.choice(['<!-- c -->', '<!---->', '<!-->', '<!--->', '<!-- a -- b -->', '<!-- x --!>',
                           '<!--\x00-->', '<!---- -->', '<!-- unclosed'])
    if kind == 11:
        return rng.choice(['<!DOCTYPE html>', '<!doctype HTML PUBLIC "x">', '<!DOCTYPE>', '<!doctypo>'])
    if kind == 12:
        return rng.choice(['<![CDATA[x]]>', '<![CDATA[]]>', '<![CDATA[x]>', '<!x>', '<!>'])
    if kind == 13:
        return rng.choice(['<?php echo 1; ?>', '<?xml version="1.0"?>', '<?wp-x data?>', '<?x?>', '<?_t a>',
                           '<?xml-stylesheet x?>', '<?1nope?>', '<? x>', '<?target', '<?a:b c?>'])
    if kind == 14:
        return rng.choice(['</>', '</ funky>', '</3>', '</#x>', '</%>'])
    if kind == 15:
        tag = rng.choice(RAW)
        body = rng.choice(['x', '', 'a</b>c', '</' + tag[:3] + '>', '<!--', '<!-- <script> -->', '-->',
                           '</' + tag.upper() + ' x>', '&amp;', '\n\nline', '\x00'])
        close = rng.choice([f'</{tag}>', f'</{tag.lower()}>', f'</{tag} >', f'</{tag}/>', '', f'</{tag}x>'])
        return f'<{tag}{attribute(rng) if rng.random() < .3 else ""}>{body}{close}'
    if kind == 16:
        return '<script><!--<script></script>-->x</script>'
    if kind == 17:
        return rng.choice(['<pre>\nx</pre>', '<listing>\n\nx</listing>', '<textarea>\nx</textarea>'])
    if kind == 18:
        return rng.choice(['<a href=x', '<div class="unterminated', '<img', '<', '<a ', '<a b'])
    return rng.choice(['<p class="wp-block-paragraph">t</p>', '<div class="a b  a"><span>s</span></div>',
                       '<p>Reference fixture: café &amp; more.</p>'])


OPS = ['add_class', 'remove_class', 'set_attribute', 'remove_attribute', 'set_modifiable_text', 'set_bookmark']
CLASSES = ['wp-block-paragraph', 'a', 'b', 'A', 'one', 'two', 'x y', '']


def programs():
    rng = random.Random(20261117)
    out = []
    for i in range(COUNT):
        count = 1 + rng.randrange(8)
        parts = [piece(rng) for _ in range(count)]
        html = ''.join(parts)
        if i % 13 == 0:
            html = html[: rng.randrange(len(html) + 1)]
        ops = {}
        for _ in range(rng.randrange(5)):
            index = str(rng.randrange(6))
            op = rng.choice(OPS)
            if op in ('add_class', 'remove_class'):
                args = [rng.choice(CLASSES)]
            elif op == 'set_attribute':
                value = rng.choice([True, False, rng.choice(VALUES)])
                args = [rng.choice(NAMES + ['data-new', 'new"bad', '']), value]
            elif op == 'remove_attribute':
                args = [rng.choice(NAMES)]
            elif op == 'set_modifiable_text':
                args = [rng.choice(['new text', '<b>&amp;', '-->', ' x ', '', '--!>'])]
            else:
                args = ['m' + str(rng.randrange(3))]
            ops.setdefault(index, []).append([op] + args)
        query = None
        if i % 5 == 1:
            query = {'tag_name': rng.choice(['p', 'DIV', 'a', None]),
                     'class_name': rng.choice([None, 'a', 'wp-block-paragraph']),
                     'match_offset': rng.choice([1, 1, 2]), 'tag_closers': rng.choice(['skip', 'visit'])}
        out.append({'hex': html.encode('utf-8', 'surrogatepass').hex(), 'query': query, 'ops': ops,
                    'subdivide': i % 7 == 3, 'seek': rng.choice([None, 'm0', 'm1'])})
    return out
