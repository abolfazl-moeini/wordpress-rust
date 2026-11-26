"""Golden inputs for the WP_Theme block-pattern file and cache methods."""
import random

SCRIPT = 'harness/php/theme-patterns-golden.php'
COUNTS = {
    'WP_Theme::get_block_patterns': 96,
    'WP_Theme::cache_add': 16,
}
GOLDENS = {name: ('wp-includes/class-wp-theme.php', count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': (text if isinstance(text, bytes) else text.encode('utf-8')).hex()}


def conv(v):
    if isinstance(v, (str, bytes)):
        return hx(v)
    if isinstance(v, dict):
        if len(v) == 1 and ('array' in v or 'hex' in v):
            return v
        return arr(list(v.items()))
    if isinstance(v, list):
        return seq(v)
    return v


def arr(pairs):
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def seq(items):
    return arr(list(enumerate(items)))


STYLE = '/*\nTheme Name: Pattern Test\nVersion: 1.2.3\n*/\n'


def pattern_file(rng):
    headers = []
    title = rng.choice(['Hero', 'Two Columns', '', '0', 'Ünï "q" & <b>'])
    if title or rng.random() < 0.3:
        headers.append(('Title', title))
    slug = rng.choice(['theme/hero', 'theme/two-col', '', 'bad slug!', 'a/b_c-d', 'UPPER/Case', '[x]/y', 'ünï/slug'])
    if slug or rng.random() < 0.3:
        headers.append(('Slug', slug))
    for name, choices in [
        ('Description', ['A hero', 'Desc & <b>x</b>']),
        ('Viewport Width', ['800', '0', 'abc', '1200px', '-5']),
        ('Inserter', ['yes', 'no', 'TRUE', 'false', 'maybe', '0', '']),
        ('Categories', ['featured, text', 'a,b,,c', ' ', 'one']),
        ('Keywords', ['x y, z', ',', 'k']),
        ('Block Types', ['core/post-content', 'core/a, core/b']),
        ('Post Types', ['page, post', 'page']),
        ('Template Types', ['404', 'single, page']),
    ]:
        if rng.random() < 0.35:
            headers.append((name, rng.choice(choices)))
    body = '<?php\n/**\n' + ''.join(f' * {k}: {v}\n' for k, v in headers) + ' */\n?>\n<!-- wp:paragraph --><p>x</p><!-- /wp:paragraph -->\n'
    return body


def patterns_programs(count, rng):
    out = []
    while len(out) < count:
        files = []
        names = rng.sample(['hero.php', 'two-col.php', 'sub/inner.php', 'sub/deep/leaf.php', 'notes.txt', 'z.php',
                            '.hidden.php', 'node_modules/x.php', 'vendor/y.php', 'A.php', 'ünï.php'], rng.randrange(0, 6))
        for n in names:
            content = pattern_file(rng) if n.endswith('.php') else 'plain'
            files.append([hx('patterns/' + n), hx(content)])
        style = rng.choice([STYLE, STYLE, STYLE, None, '/* Theme Name: NoVersion */'])
        ops = rng.choice([['get'], ['get', 'get'], ['get', 'read', 'delete', 'get'], ['read', 'get', 'get', 'delete', 'read']])
        out.append({'files': files if files or rng.random() < 0.5 else files,
                    'style_css': None if style is None else hx(style), 'ops': ops,
                    'dev': rng.choice([False, False, True]),
                    'ttl': rng.choice([None, None, 60, 0, -5])})
    return out


def cache_programs(count, rng):
    out = []
    while len(out) < count:
        ops = []
        for _ in range(rng.randrange(2, 7)):
            k = rng.choice(['a', 'b', 'headers'])
            if rng.random() < 0.5:
                ops.append({'op': 'add', 'key': hx(k), 'data': rng.choice([hx('v'), 1, True, arr([('x', 1)]), hx('')])})
            else:
                ops.append({'op': 'get', 'key': hx(k)})
        out.append({'files': [], 'style_css': hx(STYLE), 'ops': ops})
    return out


def programs_for(name):
    rng = random.Random(f'theme-patterns:{name}:v1')
    count = COUNTS[name]
    return {'WP_Theme::get_block_patterns': patterns_programs, 'WP_Theme::cache_add': cache_programs}[name](count, rng)
