"""Golden inputs for the media widget helpers."""
import random

COUNTS = {'WP_Widget_Media::__construct': 160}
GOLDENS = {'WP_Widget_Media::__construct': ('wp-includes/widgets/class-wp-widget-media.php', 160)}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def conv(v):
    if isinstance(v, str):
        return hx(v)
    if isinstance(v, dict):
        if len(v) == 1 and ('array' in v or 'hex' in v):
            return v
        return arr(list(v.items()))
    if isinstance(v, list):
        return arr(list(enumerate(v)))
    return v


def arr(pairs):
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


BASES = ['https://example.test/wp-admin/', 'https://other.test/admin/', 'http://x.test/wp-admin/?a=1&b=2/', 'https://example.test/wp admin/', 'javascript:alert(1)//']
TOKENS = ['one two', '  spaced   out  ', 'a-b c_d', 'Bad!Chars %20ok x%zz', '0', '0 1 00', '', ' ', 'élan vital', 'tab\tsep\nnew', 'UPPER lower 123']
HTML = [
    '<video width="640" height="360" style="width: 640px; height: 360px;"></video>',
    '<div style="width:100px;">x</div> <iframe width="560" height="315" src="a"></iframe>',
    '<span width="12px">no</span><p style="max-width: 20px; width : 30px">q</p>',
    '', 'plain', '<video  height="5" width="7" style="width:  42px"></video><video width="9"/>',
]
CONTENTS = ['', 'plain', '<!-- wp:paragraph --><p>x</p><!-- /wp:paragraph -->', '<!-- wp:calendar /-->', '<!-- wp:search {"label":"x"} /-->',
            '<!-- wp:html --><b>x</b><!-- /wp:html -->', '<!-- wp:archives /-->', '<!-- wp:latest-posts /-->', '<!-- wp:latest-comments /-->',
            '<!-- wp:tag-cloud /-->', '<!-- wp:categories /-->', '<!-- wp:audio /-->', '<!-- wp:video /-->', '<!-- wp:image /-->', '<!-- wp:gallery /-->',
            '<!-- wp:rss /-->', '<!-- wp:heading --><h2>x</h2><!-- /wp:heading -->', '<!-- wp:acme/thing /-->', 'text <!-- wp:paragraph /-->']
ATTRS = [{}, {'id': 5}, {'id': 0}, {'include': '1,2'}, {'include': ''}, {'id': '', 'include': '0'}, {'columns': 3}, {'id': '7', 'size': 'full'}]


def programs_for(name):
    rng = random.Random(f'media-widgets:{name}:v1')
    out = []
    for _ in range(COUNTS[name]):
        ops = []
        for _ in range(rng.randrange(1, 8)):
            kind = rng.choice(['ctor', 'ctor', 'ctor', 'admin', 'reset', 'desc', 'l10n_defaults', 'token_list', 'token_list', 'inject', 'inject', 'gallery', 'classname', 'classname', 'wide', 'video_ext'])
            if kind == 'ctor':
                ops.append({'op': kind, 'cls': rng.choice(['audio', 'image', 'video', 'gallery'])})
            elif kind == 'admin':
                ops.append({'op': kind, 'base': conv(rng.choice(BASES))})
            elif kind == 'video_ext':
                ops.append({'op': kind, 'list': conv(rng.choice([None, ['mp4'], ['mp4', 'webm', 'ogv'], []]))})
            elif kind == 'token_list':
                ops.append({'op': kind, 'value': conv(rng.choice(TOKENS + [['a b', 'c', '', '0', 'D!'], []]))})
            elif kind == 'inject':
                ops.append({'op': kind, 'cls': rng.choice(['video', 'text']), 'html': conv(rng.choice(HTML))})
            elif kind == 'gallery':
                ops.append({'op': kind, 'cls': rng.choice(['text', 'custom_html']), 'attrs': conv(rng.choice(ATTRS)), 'singular': rng.choice([False, True])})
            elif kind == 'classname':
                ops.append({'op': kind, 'content': conv(rng.choice(CONTENTS)), 'filter': rng.choice([False, True])})
            elif kind == 'wide':
                ops.append({'op': kind, 'is_wide': rng.choice([True, False, None, 'yes']), 'id': conv(rng.choice(['block-2', 'text-3', 'blocks', '', 'block-']))})
            else:
                ops.append({'op': kind})
        out.append({'ops': ops})
    return out
