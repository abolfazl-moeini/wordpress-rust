"""Golden inputs for the embed template helpers."""
import random

COUNTS = {'print_embed_sharing_button': 200}
GOLDENS = {'print_embed_sharing_button': ('wp-includes/embed.php', 200)}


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


TITLES = ['Hello', 'A <b>bold</b> & "quoted" title', '', 'Tom & Jerry', 'Ünï', '0']
LINKS = ['https://example.test/hello/', 'https://example.test/?p=5', 'https://example.test/a b/', 'javascript:x', 'https://example.test/?a=1&b=2']
NAMES = ['My Site', 'Fish & <i>Chips</i>', '', 'Quote "site"']
ICONS = [{}, {32: 'https://example.test/i32.png', 64: 'https://example.test/i64.png'}, {32: 'https://example.test/i.png', 64: 'https://example.test/i.png'},
         {32: 'https://example.test/i.png?a=1&b=2'}, {32: '', 64: 'https://example.test/x2.png'}, {32: 'https://example.test/only32.png', 64: ''}]
TEXTS = ['', ' [&hellip;]', '...', '<blockquote class="wp-embedded-content" data-secret="x">q</blockquote>', '<blockquote class="x">q</blockquote>', '<blockquote  wp-embedded-content>', 'plain', '<blockquote\nclass="wp-embedded-content">']
EXCERPTS = ['', 'An excerpt.', '<p>With <em>markup</em></p>', 'Tom & Jerry']


def programs_for(name):
    rng = random.Random(f'embed-template:{name}:v1')
    out = []
    for _ in range(COUNTS[name]):
        out.append({
            'fn': rng.choice(['excerpt_more', 'sharing', 'sharing', 'comments', 'comments', 'comments', 'excerpt', 'site_title', 'site_title', 'host_js', 'host_js', 'noop', 'enqueue']),
            'is_404': rng.random() < 0.2,
            'is_embed': rng.random() < 0.7,
            'post': conv({'id': rng.choice([1, 5, 42]), 'title': rng.choice(TITLES), 'comment_count': rng.choice(['0', '1', '2', '15', '1234', '1234567']), 'comment_status': rng.choice(['open', 'closed'])}),
            'permalink': conv(rng.choice(LINKS)),
            'icons': conv({str(k): v for k, v in rng.choice(ICONS).items()}) if False else conv({k: v for k, v in rng.choice(ICONS).items()}),
            'name': conv(rng.choice(NAMES)),
            'hook': rng.random() < 0.3,
            'open_filter': rng.choice([None, None, 'yes', 'no']),
            'excerpt': conv(rng.choice(EXCERPTS)),
            'host_js': rng.random() < 0.5,
            'text': conv(rng.choice(TEXTS)),
        })
    return out
