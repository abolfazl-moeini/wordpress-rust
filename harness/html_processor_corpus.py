"""WP_HTML_Processor programs; results always come from the pinned PHP class.

Each case parses an HTML string with create_fragment (and, for some cases,
create_full_parser), records every token's observable state (type, name,
namespace, breadcrumbs, attributes, text, virtual-node provenance through the
reported closers), the last error with its unsupported-exception details, the
serialization, next_tag() queries and bookmark seeks. The HTML mixes
html5lib-style fragments: misnested formatting elements, tables and foster
parenting, templates, framesets, foreign content and markup the processor
refuses to parse.
"""
import random

FUNCTION = 'WP_HTML_Processor::next_token'
SOURCE = 'wp-includes/html-api/class-wp-html-processor.php'
COUNT = 1536
DOCTYPE_FUNCTION = 'WP_HTML_Doctype_Info::from_doctype_token'
DOCTYPE_SOURCE = 'wp-includes/html-api/class-wp-html-doctype-info.php'
DOCTYPE_COUNT = 512
HELPERS_FUNCTION = 'WP_HTML_Processor::is_special'
HELPERS_COUNT = 256
TEXT_FUNCTION = 'WP_HTML_Tag_Processor::set_modifiable_text'
TEXT_COUNT = 768

FORMATTING = ['a', 'b', 'big', 'code', 'em', 'font', 'i', 'nobr', 's', 'small', 'strike', 'strong', 'tt', 'u']
BLOCKS = ['div', 'p', 'h1', 'h2', 'h3', 'ul', 'ol', 'li', 'dl', 'dd', 'dt', 'pre', 'listing', 'blockquote',
          'section', 'nav', 'address', 'center', 'figure', 'figcaption', 'details', 'summary', 'main', 'menu',
          'search', 'article', 'aside', 'header', 'footer', 'fieldset', 'dialog', 'span']
TABLES = ['table', 'caption', 'colgroup', 'col', 'tbody', 'thead', 'tfoot', 'tr', 'td', 'th']
HEADISH = ['html', 'head', 'body', 'title', 'meta', 'link', 'base', 'script', 'style', 'noscript', 'template',
           'basefont', 'bgsound', 'noframes']
VOIDS = ['br', 'hr', 'img', 'input', 'wbr', 'area', 'embed', 'param', 'source', 'track', 'keygen']
FORMS = ['form', 'button', 'select', 'option', 'optgroup', 'textarea', 'label', 'fieldset', 'legend']
RAWS = ['iframe', 'noembed', 'xmp', 'plaintext', 'object', 'applet', 'marquee', 'frameset', 'frame', 'image',
        'ruby', 'rb', 'rt', 'rp', 'rtc']
FOREIGN = ['svg', 'math', 'g', 'path', 'circle', 'foreignObject', 'desc', 'title', 'mi', 'mo', 'mn', 'ms', 'mtext',
           'annotation-xml', 'malignmark', 'mglyph', 'clipPath', 'linearGradient', 'altGlyph', 'FEBLEND', 'text']
NAMES = ['class', 'id', 'href', 'src', 'data-x', 'title', 'type', 'color', 'face', 'size', 'encoding', 'charset',
         'http-equiv', 'content', 'definitionurl', 'viewbox', 'xlink:href', 'xml:lang', 'xmlns', 'attributename',
         'name', 'value', 'hidden', 'CLASS']
VALUES = ['', 'one', 'a b c', 'text/html', 'application/xhtml+xml', 'hidden', 'Hidden', 'text', 'red', '3',
          'utf-8', 'Content-Type', 'x&amp;y', '"q"', 'é', 'javascript:x']
TEXTS = ['hello', ' ', '\n', '  \t ', 'a &amp; b', '&nbsp;', 'x < y', '\x00', 'a\x00b', 'café', '&#x26;', '&lt;b&gt;',
         '\r\n', 'line one\nline two', '日本語']
COMMENTS = ['<!-- c -->', '<!---->', '<!-->', '<!--->', '<!-- a -- b -->', '<!-- x --!>', '<!--\x00-->']
ODDS = ['<![CDATA[x]]>', '<![CDATA[ ]]>', '<![CDATA[]]>', '<![x]>', '<!x>', '<?php echo 1; ?>', '<?xml version="1.0"?>',
        '<?x?>', '</>', '</ x>', '</3>', '<3', '<', '<!-', '<a href="x']
DOCTYPES = ['<!DOCTYPE html>', '<!doctype html>', '<!DOCTYPE>', '<!DOCTYPE html PUBLIC "-//W3C//DTD HTML 4.01//EN">',
            '<!DOCTYPE html PUBLIC "-//W3C//DTD HTML 4.01//EN" "http://www.w3.org/TR/html4/strict.dtd">',
            '<!DOCTYPE html SYSTEM "about:legacy-compat">', '<!DOCTYPE foo>',
            '<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "x">',
            '<!DOCTYPE html PUBLIC "-//IETF//DTD HTML 2.0//EN">']


def attributes(rng):
    out = ''
    for _ in range(rng.choice([0, 0, 0, 1, 1, 2])):
        name = rng.choice(NAMES)
        kind = rng.randrange(4)
        value = rng.choice(VALUES).replace('"', '&quot;')
        if kind == 0:
            out += f' {name}'
        elif kind == 1:
            out += f' {name}="{value}"'
        elif kind == 2:
            out += f" {name}='{value}'"
        else:
            out += f' {name}={value.replace(" ", "") or "v"}'
    return out


def open_tag(rng, pool):
    tag = rng.choice(pool)
    closer = rng.choice(['>', '>', '>', '>', '/>'])
    return tag, f'<{tag}{attributes(rng)}{closer}'


SNIPPETS = [
    '<p><b>1<p>2</b>3</p>', '<a href=1><div>x</a>y</div>', '<table><tr><td>x</td></tr></table>',
    '<table><tbody><tr><td>a<table><tr><td>b</td></tr></table>c</td></tr></tbody></table>', '<b><table><td></b>',
    '<ul><li>a<li>b</ul>', '<dl><dt>a<dd>b<dt>c</dl>', '<ol><li><p>x<li>y</ol>',
    '<svg><path d="M0"/><foreignObject><div>x</div></foreignObject><desc><b>x</b></desc></svg>',
    '<math><mi>x</mi><mo>+</mo><annotation-xml encoding="text/html"><p>x</p></annotation-xml></math>',
    '<math><annotation-xml encoding="svg"><svg><title>t</title></svg></annotation-xml></math>',
    '<svg><p>breakout</p></svg>', '<svg><font color=red>x</font></svg>', '<svg><br></svg>', '<svg><script>x</script></svg>',
    '<svg xmlns:xlink="a"><a xlink:href="x" viewBox="0 0 1 1"><clipPath/><linearGradient gradientUnits=x/></a></svg>',
    '<math definitionurl=a><mglyph/><malignmark/><mtext><b>x</b></mtext></math>', '<svg><![CDATA[x]]><!--c--></svg>',
    '<template><tr><td>x</td></tr></template>', '<template><template><p>x</p></template></template>',
    '<select><option>a<option>b<optgroup><option>c</select>', '<form><form>x</form></form>', '<form><div></form></div>',
    '<button><button>x</button>', '<h1>a<h2>b</h2></h1>', '<nobr>a<nobr>b</nobr>', '<p>a<div>b</p>c</div>',
    '<frameset><frame><frameset><frame></frameset></frameset>', '<head><title>t</title><meta charset=x></head><body>',
    '<html lang=x><body class=y><p>z</p></body></html>', '<textarea>\n x</textarea>', '<pre>\nx</pre><listing>\nq</listing>',
    '<script>x<b></script><style>p{}</style><noscript><b>x</b></noscript>', '<!DOCTYPE html><html><head></head><body></body></html>',
    '<plaintext>x', '<image src=x>', '<noembed>x</noembed><iframe>x</iframe><xmp><b></xmp>',
    '<ruby>a<rb>b<rt>c<rtc>d<rp>e</ruby>', '<applet><b></applet>x</b>', '<marquee><i>a</marquee>b</i>',
    '<object><param><p>a</object>', '<table><caption><b>c</caption><colgroup><col></colgroup></table>',
    '<table><form><input type=hidden><input></table>', '<table>x<tr>', '<table><tr><td><p>a</table>b',
    '<i><b><p>x</i>y</b>', '<em><div><em>x</div></em>', '<a><a>x</a></a>', '<b><i><u>x</b>y</i>z</u>',
    '<div><span></div></span>', '<center><b>x</center></b>', '<body><body class=x><html lang=y>', '<head><head><body>',
    '<li><ul><li>x</ul>', '<p><ul><li>x</ul></p>', '<hr><br><img><input><wbr><embed>', '<input type=hidden><input type=HIDDEN>',
    '<font size=1><b>x</font>', '<select><input></select>', '<select><select>', '<option><option>',
    '<tr><td>x', '<td>x<tr>', '<caption>c<col>', '<col><td>', '<thead><tr><th>h<tbody><tr><td>d',
    '<a href="x" class="a b" id=i data-x>link</a>', '<div class="one two">x</div><p class="one">y</p>',
    '&amp;&notit;&lt;&#32;&#x41;&bogus', '<!--c--><?pi x?><![CDATA[y]]>', '<main><search><dialog>x</dialog></search></main>',
    '<details><summary>s</summary>d</details>', '<menu><li>a</menu>', '<figure><figcaption>c</figcaption></figure>',
]


def program(rng, deep):
    if rng.random() < 0.55:
        html = ''
        if rng.random() < 0.2:
            html += rng.choice(DOCTYPES)
        for _ in range(rng.randrange(1, 5 if deep else 3)):
            html += rng.choice(SNIPPETS)
            if rng.random() < 0.3:
                html += rng.choice(TEXTS)
        if rng.random() < 0.08:
            html = html[: rng.randrange(len(html) + 1)]
        return html
    pools = [FORMATTING, BLOCKS, BLOCKS, TABLES, HEADISH, VOIDS, FORMS, RAWS, FOREIGN]
    # Each case leans on a few pools so that interactions show up often.
    favourites = rng.sample(pools, rng.randrange(1, 4))
    html = ''
    open_tags = []
    if rng.random() < 0.15:
        html += rng.choice(DOCTYPES)
    for _ in range(rng.randrange(4, 36 if deep else 18)):
        kind = rng.random()
        if kind < 0.5:
            tag, text = open_tag(rng, rng.choice(favourites))
            html += text
            if not text.endswith('/>') and tag.lower() not in VOIDS:
                open_tags.append(tag)
        elif kind < 0.78 and open_tags:
            tag = open_tags.pop() if rng.random() < 0.8 else open_tags.pop(rng.randrange(len(open_tags)))
            html += f'</{tag}>'
        elif kind < 0.81:
            html += f'</{rng.choice(FORMATTING + BLOCKS + TABLES + HEADISH + FORMS)}>'
        elif kind < 0.92:
            html += rng.choice(TEXTS)
        elif kind < 0.96:
            html += rng.choice(COMMENTS)
        else:
            html += rng.choice(ODDS)
    if rng.random() < 0.08:
        html = html[: rng.randrange(len(html) + 1)]
    return html


QUERIES = [
    {'tag_name': 'p'}, {'tag_name': 'DIV'}, {'tag_name': 'a', 'tag_closers': 'visit'},
    {'breadcrumbs': ['HTML', 'BODY', 'DIV']}, {'breadcrumbs': ['div', 'p']}, {'breadcrumbs': ['*', 'li']},
    {'breadcrumbs': ['table', 'tr', 'td'], 'match_offset': 2}, {'breadcrumbs': ['p'], 'class_name': 'a'},
    {'breadcrumbs': []}, {'class_name': 'one'}, 'div', 'li',
]


BIG = ['<b>' * 10100, '<div>' * 10040, '<p>x</p>' * 5000 + '<i>a</i>' * 3000]


INVALID = [b'\xff', b'\xc3', b'\xe2\x82', b'\xf0\x9f', b'\x80', b'\xed\xa0\x80', b'\xef\xbf\xbe', b'\xf4\x90\x80\x80',
           b'\xc0\x80', b'\xe0\x80\x80']


def invalid_utf8(rng, data):
    """Insert malformed UTF-8 after `=`, quotes, `>` or spaces (text, attribute names and values)."""
    data = bytearray(data)
    for _ in range(rng.randrange(1, 4)):
        spots = [i for i, ch in enumerate(data) if ch in b'=\"> ']
        if not spots:
            break
        at = rng.choice(spots) + 1
        data[at:at] = rng.choice(INVALID)
    return bytes(data)


def edit_ops(rng):
    ops = []
    for _ in range(rng.randrange(0, 3)):
        index = rng.randrange(0, 10)
        kind = rng.choice(['add_class', 'remove_class', 'set_attribute', 'remove_attribute', 'has_class'])
        if kind in ('add_class', 'remove_class', 'has_class'):
            ops.append([index, kind, rng.choice(['x', 'a', 'one', 'wp-block', 'x y'])])
        elif kind == 'set_attribute':
            ops.append([index, kind, rng.choice(['data-q', 'class', 'id', 'hidden']),
                        rng.choice([True, False, '1', 'a b', 'x"y', ''])])
        else:
            ops.append([index, kind, rng.choice(['class', 'id', 'href', 'data-x'])])
    return ops


def programs():
    rng = random.Random(20261126)
    out = []
    for i in range(COUNT - len(BIG)):
        html = program(rng, deep=i % 3 == 0)
        data = html.encode('utf-8', 'surrogatepass')
        if i % 5 == 4:
            data = invalid_utf8(rng, data)
        out.append({
            'hex': data.hex(),
            'full': i % 4 == 1,
            'query': rng.choice(QUERIES),
            'seek_from': rng.randrange(0, 6),
            'seek_to': rng.randrange(0, 12),
            'ops': edit_ops(rng),
        })
    # Deep documents walked to the end: PHP stops at 10,000 bookmarks
    # (exceeded-max-bookmarks) but releases the bookmarks of finished tokens.
    for html in BIG:
        out.append({'hex': html.encode().hex(), 'full': False, 'query': {'tag_name': 'zzz'},
                    'seek_from': 3, 'seek_to': 9, 'ops': []})
    return out


DOCTYPE_PUBLIC = ['-//W3C//DTD HTML 4.01//EN', '-//W3C//DTD HTML 4.01 Transitional//EN', '-//W3C//DTD HTML 4.0 Frameset//',
                  '-//W3C//DTD XHTML 1.0 Transitional//EN', 'HTML', '-//IETF//DTD HTML//', "-//O'Reilly and Associates//DTD HTML 2.0//",
                  '', 'x', '-//W3C//DTD HTML 4.01 FRAMESET//EN', '+//Silmaril//dtd html Pro v0r11 19970101//']
DOCTYPE_SYSTEM = ['', 'about:legacy-compat', 'http://www.w3.org/TR/html4/strict.dtd',
                  'http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd', 'x y']


def doctype_programs():
    rng = random.Random(20261127)
    out = []
    fixed = ['<!DOCTYPE html>', '<!doctype html>', '<!DOCTYPE>', '<!DOCTYPE >', '<!DOCTYPE html', '<!DOCTYPE  html  >',
             '<!DOCTYPE HTML PUBLIC>', '<!DOCTYPE html PUBLIC "x', '<!DOCTYPE html PUBLICx>', '<!DOCTYPE html SYSTEM>',
             '<!DOCTYPE html SYSTEM "x">', '<!DOCTYPE html PUBLIC "a" "b" c>', '<!DOCTYPE html PUBLIC \'a"b\'>',
             '<!DOCTYPE\x00>', '<!DOCTYPE a\x00b PUBLIC "p\x00q">', '<!DOCTYPE html\r\n>', '<!DOCTYPE\thtml\f>',
             '<!DOCTYPE html>>', '<!DOCTYPE', '<!DOCTYP>', '', 'x', '<!DOCTYPE html PUBLIC "a"', '<!DOCTYPE html FOO "a">',
             '<!DOCTYPE html PUBLIC  \'a\'  \'b\' >', '<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01//EN">']
    for text in fixed:
        out.append({'hex': text.encode().hex()})
    while len(out) < DOCTYPE_COUNT:
        name = rng.choice(['html', 'HTML', 'Html', 'svg', '', 'a b'])
        parts = f'<!DOCTYPE {name}'.rstrip()
        kind = rng.randrange(4)
        pub = rng.choice(DOCTYPE_PUBLIC)
        sysid = rng.choice(DOCTYPE_SYSTEM)
        q = rng.choice(['"', "'"])
        if kind == 1:
            parts += f' PUBLIC {q}{pub}{q}'
        elif kind == 2:
            parts += f' {rng.choice(["PUBLIC", "public"])} {q}{pub}{q} {q}{sysid}{q}'
        elif kind == 3:
            parts += f' SYSTEM {q}{sysid}{q}'
        parts += rng.choice(['>', ' >', '>', '\n>'])
        out.append({'hex': parts.encode().hex()})
    return out


def helper_programs():
    names = ['div', 'DIV', 'p', 'html', 'svg', 'mi', 'br', 'IMG', 'wbr', 'x-custom', '', 'li', 'basefont', 'textarea',
             'foreignObject', 'MATH', 'tr', 'nobr', 'search', 'Param', 'keygen', 'source', 'track', 'select', 'object']
    labels = ['utf-8', 'UTF-8', ' utf8 ', 'unicode-1-1-utf-8', 'x-unicode20utf8', 'latin1', '', 'utf-16', '\tutf-8\n',
              'UNICODE11UTF8', 'unicode20utf8', 'utf_8']
    out = []
    for name in names:
        out.append({'name': name, 'label': labels[len(out) % len(labels)]})
    for label in labels:
        out.append({'name': 'div', 'label': label})
    rng = random.Random(20261128)
    while len(out) < HELPERS_COUNT:
        out.append({'name': rng.choice(names), 'label': rng.choice(labels)})
    return out


GOLDENS = {
    TEXT_FUNCTION: ('wp-includes/html-api/class-wp-html-tag-processor.php', TEXT_COUNT),
    FUNCTION: (SOURCE, COUNT),
    DOCTYPE_FUNCTION: (DOCTYPE_SOURCE, DOCTYPE_COUNT),
    HELPERS_FUNCTION: (SOURCE, HELPERS_COUNT),
}


def programs_for(function):
    return {FUNCTION: programs, DOCTYPE_FUNCTION: doctype_programs, HELPERS_FUNCTION: helper_programs,
            TEXT_FUNCTION: text_programs}[function]()


TEXT_DOCS = [
    '<script>a</script>', '<script type="module">m</script>', '<script type="text/html"><b></b></script>',
    '<script type="application/json">{}</script>', '<script language=js>x</script>', '<script language>y</script>',
    '<script type=" text/JavaScript ">z</script>', '<script type="importmap">{}</script>', '<script type="weird/x">w</script>',
    '<script type>t</script>', '<script language="vbscript">v</script>', '<script type=""></script>', '<script></script>',
    '<style>p{}</style>', '<style></style>', '<textarea>\nx</textarea>', '<textarea></textarea>', '<title>t</title>', '<title></title>',
    '<iframe>x</iframe>', '<noembed>n</noembed>', '<xmp>x</xmp>', '<noframes>f</noframes>', '<div>d</div>', '<p>text</p>',
    'plain text', '<!-- c -->', '<!---->', '<!-->', '<!x>', '<![CDATA[c]]>', '<?php echo 1; ?>', '<?x y?>', '<?x?>', '</div>',
    '<svg><title>t</title><script>s</script></svg>', '<math><script>x</script></math>', '<img>', '<!DOCTYPE html>', '<br/>',
    '<a href=x>l</a>', '<SCRIPT>U</SCRIPT>', '<StyLe>x</StyLe>', '<TEXTAREA>a</TEXTAREA>', 'a &amp; b',
]
TEXT_VALUES = [
    '', 'x', 'plain text', '<script>', '</SCRIPT>', '</script >', 'a</scriptx>b', '<scriptx', '<Script/>', '</style>', '</STYLE', 'a</Style>b',
    '</textarea', '</TEXTAREA>', '</title ', '</iframe>', '</XMP>', '</noembed', '</noframes', '\nx', '\rx', '\n', '\r\nx', 'x\n',
    '-->', '--!>', '> x', '->', ' lead', 'trail ', 'a>b', '<!-- x -->', 'a & b', '"q" \'s\'', '<b>', '\x00', 'é ☃', '?>', '< x',
    '<script\t', '</script/', '<script\n>', 'x<', '<', '</',
]


def text_programs():
    rng = random.Random(20261207)
    out = []
    while len(out) < TEXT_COUNT:
        html = ''.join(rng.choice(TEXT_DOCS) for _ in range(rng.randrange(1, 4)))
        out.append({'hex': html.encode().hex(), 'index': rng.randrange(0, 4), 'text': rng.choice(TEXT_VALUES),
                    'again': rng.choice(TEXT_VALUES) if rng.random() < 0.3 else None,
                    'namespace': rng.choice(['html', 'html', 'html', 'svg'])})
    return out
