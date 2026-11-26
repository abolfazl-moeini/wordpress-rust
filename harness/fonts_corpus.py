"""Golden inputs for WP_Font_Utils, WP_Font_Face, WP_Font_Collection, WP_Font_Library and
WP_Font_Face_Resolver::parse_settings."""
import json
import random

SCRIPT = 'harness/php/fonts-golden.php'
COUNTS = {
    'WP_Font_Utils::maybe_add_quotes': 48,
    'WP_Font_Utils::sanitize_font_family': 64,
    'WP_Font_Utils::get_font_face_slug': 64,
    'WP_Font_Utils::sanitize_from_schema': 64,
    'WP_Font_Utils::get_allowed_font_mime_types': 1,
    'WP_Font_Face::generate_and_print': 128,
    'WP_Font_Collection::__construct': 96,
    'WP_Font_Library::register_font_collection': 32,
    'WP_Font_Face_Resolver::parse_settings': 64,
}
SOURCES = {
    'WP_Font_Utils::maybe_add_quotes': 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Utils::sanitize_font_family': 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Utils::get_font_face_slug': 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Utils::sanitize_from_schema': 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Utils::get_allowed_font_mime_types': 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Face::generate_and_print': 'wp-includes/fonts/class-wp-font-face.php',
    'WP_Font_Collection::__construct': 'wp-includes/fonts/class-wp-font-collection.php',
    'WP_Font_Library::register_font_collection': 'wp-includes/fonts/class-wp-font-library.php',
    'WP_Font_Face_Resolver::parse_settings': 'wp-includes/fonts/class-wp-font-face-resolver.php',
}
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}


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


ITEMS = ['Arial', ' Arial ', 'Open Sans', '"Open Sans"', "'Open Sans'", 'sans-serif', 'generic(kai)', 'generic(a-b)',
         'generic()', 'generic(x1)', '', '   ', '"', "''", 'Helvetica Neue', 'Ünï Font', 'a', '-', 'a_b', 'sans serif',
         '"a" b', 'font\nname', '\nx', 'x\ny', '123', 'monospace ', '"quoted"', "'single'", 'Fira Code!']

FAMILIES = ['Open Sans, sans-serif', '"Open Sans", sans-serif', "'Open Sans',serif", 'Arial', 'Helvetica Neue,Arial,sans-serif',
            'a,,b', ',', ' , ', 'generic(kai), serif', '<b>Bold</b>, x', 'Tab\tName, x', '', '0', 'Foo %20 Bar',
            'a, b, c, d', '"A,B", c', "O'Reilly, serif", 'Ünï, Ç', None, False, 0]


def maybe_add_quotes_programs(count, rng):
    out = [{'item': it} for it in ITEMS]
    while len(out) < count:
        out.append({'item': ''.join(rng.choice('aB -"\'()_') for _ in range(rng.randrange(1, 10)))})
    return [{'item': hx(o['item'])} for o in out[:count]]


def family_programs(count, rng):
    out = [{'value': hx(f) if isinstance(f, str) else f} for f in FAMILIES]
    while len(out) < count:
        parts = [rng.choice(ITEMS) for _ in range(rng.randrange(1, 4))]
        out.append({'value': hx(rng.choice([', ', ',', ' , ']).join(parts))})
    return out[:count]


def slug_programs(count, rng):
    out = []
    fam = ['Open Sans', 'ÄÖÜ Font', '"Quoted; Name"', "O'Neil, serif", 'Arial,   sans-serif', '', 'A,B']
    while len(out) < count:
        pairs = []
        if rng.random() < 0.8:
            pairs.append(('fontFamily', rng.choice(fam)))
        if rng.random() < 0.6:
            pairs.append(('fontStyle', rng.choice(['normal', 'ITALIC', 'oblique 10deg', ''])))
        if rng.random() < 0.6:
            pairs.append(('fontWeight', rng.choice(['bold', 'normal', '400', '700 normal', 'BOLD bold', '200 900', 500])))
        if rng.random() < 0.6:
            pairs.append(('fontStretch', rng.choice(['condensed', 'ultra-condensed', 'extra-expanded', 'Normal', '75% 125%', 'semi-condensed'])))
        if rng.random() < 0.6:
            pairs.append(('unicodeRange', rng.choice(['u+0-ff', 'U+0025-00FF, u+4??', ' U+26 ', ''])))
        if rng.random() < 0.15:
            pairs.append(('extra', 'ignored'))
        out.append({'settings': arr(pairs)})
    return out


def fn(name):
    return {'fn': name}


def schema_programs(count, rng):
    leaf = ['sanitize_text_field', 'sanitize_title', 'sanitize_url', 'strtoupper', 'font_family', 'kebab', 'src']
    out = []
    schemas = [
        arr([('a', fn('sanitize_text_field')), ('b', fn('strtoupper')), ('c', None)]),
        arr([('list', arr([(0, fn('sanitize_title'))])), ('x', fn('sanitize_text_field'))]),
        arr([('nested', arr([('k', fn('strtoupper')), ('v', fn('sanitize_text_field'))])),
             ('items', arr([(0, arr([('n', fn('sanitize_text_field')), ('u', fn('sanitize_url'))]))]))]),
        arr([('fam', fn('font_family')), ('slug', fn('kebab')), ('src', fn('src'))]),
        arr([('empty_list', arr([]))]),
    ]
    values = [
        ('a', ['<b>x</b> ', '', 'Z', 5, None, ['arr'], 'ok']),
        ('b', ['abc', '0', '', 'ünï']),
        ('c', ['keep', 0, [1], None]),
        ('list', [['A B', 'c d'], ['x'], [], 'str', {'k': 'v'}, ['0', '', 'ok']]),
        ('x', ['  t  ', '']),
        ('nested', [{'k': 'a', 'v': ' b ', 'z': 1}, {'k': ''}, 'scalar', {}]),
        ('items', [[{'n': ' a ', 'u': 'http://example.com/a b', 'q': 1}], [{'n': ''}], [], [{'u': 'javascript:alert(1)'}]]),
        ('fam', ['Open Sans, serif', '', 'Arial']),
        ('slug', ['Some Name', 'Ünï Name', '']),
        ('src', [['a.woff2', ' b.woff '], 'c.ttf', [], ['']]),
        ('empty_list', [[], ['x'], 'y']),
        ('unknown', [1, 'x']),
    ]
    while len(out) < count:
        schema = rng.choice(schemas)
        pairs = []
        for k, vs in rng.sample(values, rng.randrange(1, 6)):
            pairs.append((k, rng.choice(vs)))
        out.append({'tree': arr(pairs), 'schema': schema})
    # Non-array inputs
    out[0] = {'tree': hx('x'), 'schema': schemas[0]}
    out[1] = {'tree': arr([('a', 'x')]), 'schema': hx('nope')}
    return out


def font_face(rng, family=None, **extra):
    pairs = []
    if family is not None:
        pairs.append(('font-family', family))
    srcs = rng.choice([
        'https://x.test/a.woff2', ['https://x.test/a.ttf', 'https://x.test/a.woff2', 'https://x.test/a.woff'],
        ['data:font/woff2;base64,AAAA', 'https://x.test/a.eot', 'https://x.test/a.otf'],
        ['https://x.test/a.woff2?v=1', 'https://x.test/b'], ['  data:x', 'https://x.test/dir.woff2/'],
        ['https://x.test/a.woff2', 'https://x.test/b.woff2'], 'https://x.test/noext', ['https://x.test/.woff'],
    ])
    pairs.append(('src', srcs))
    for k, choices in [('font-style', ['italic', 'normal', 'oblique 10deg']), ('font-weight', ['700', 400, '200 900', 0, '']),
                       ('font-display', ['swap', 'block', 'bogus', 'auto', 5]),
                       ('font-stretch', ['75%', 'condensed']), ('unicode-range', ['U+0-FF']),
                       ('font-variation-settings', [{'wght': 500, 'wdth': 100}, 'normal', {}]),
                       ('ascent-override', ['90%']), ('size-adjust', ['100%']), ('font-variant', ['small-caps']),
                       ('font-feature-settings', ['"liga" 0']), ('line-gap-override', ['normal']),
                       ('descent-override', ['20%']), ('bogus-prop', ['x']), ('fontFamily', ['camel'])]:
        if rng.random() < 0.3:
            pairs.append((k, rng.choice(choices)))
    for k, v in extra.items():
        pairs = [(a, b) for a, b in pairs if a != k] + [(k, v)]
    return arr(pairs)


def face_programs(count, rng):
    out = []
    families = ['Open Sans', 'Roboto', '"Quoted Name"', "'Single Q'", 'a<b>c', 'Ünï', 'A&B']
    bad = [
        ('font-family', ''), ('font-family', 5), ('font-family', ['x']), ('src', ''), ('src', 5), ('src', []),
        ('src', ['']), ('src', ['ok.woff', 5]), ('src', [None]), ('font-weight', []), ('font-weight', 1.5),
        ('font-weight', None), ('font-weight', True),
    ]
    while len(out) < count:
        fonts = []
        for _ in range(rng.randrange(1, 4)):
            faces = []
            for _ in range(rng.randrange(1, 4)):
                f = font_face(rng, rng.choice(families))
                if rng.random() < 0.25:
                    k, v = rng.choice(bad)
                    pairs = [(a, b) for a, b in f['array'] if a != hx(k)] if False else None
                    f = font_face(rng, rng.choice(families), **{k: v})
                faces.append(f)
            fonts.append(faces)
        out.append({'fonts': seq([seq(faces) for faces in fonts])})
    out[0] = {'fonts': arr([])}
    out[1] = {'fonts': seq([seq([])])}
    return out


def collection_data(rng):
    families = [{
        'font_family_settings': {
            'name': rng.choice(['Open Sans', ' Roboto <b>', '']),
            'slug': rng.choice(['open-sans', 'Open Sans!', 'ÜBER Font']),
            'fontFamily': rng.choice(['Open Sans, sans-serif', '"Roboto", serif']),
            'preview': rng.choice(['https://x.test/p.svg', 'javascript:x', '']),
            'fontFace': [{'fontFamily': 'Open Sans', 'fontStyle': 'normal', 'fontWeight': '400', 'src': rng.choice(
                ['https://x.test/a.woff2', ['https://x.test/a.woff2', ' b ']]), 'preview': 'https://x.test/p.svg', 'extra': 'x'}],
        },
        'categories': rng.choice([['sans-serif'], ['Sans Serif', 'mono'], [], ['']]),
    }]
    data = {'name': rng.choice(['My Collection', ' <i>Name</i> ']), 'font_families': families}
    if rng.random() < 0.6:
        data['description'] = rng.choice(['Desc', '<b>x</b>', ''])
    if rng.random() < 0.5:
        data['categories'] = [{'name': 'Sans', 'slug': 'sans-serif'}, {'name': 'Mono!', 'slug': 'Mono Space'}]
    return data


def collection_programs(count, rng):
    out = []
    slugs = ['my-collection', 'My Collection', 'bad slug!', 'ünï', 'ok_1', 'UPPER']
    while len(out) < count:
        slug = rng.choice(slugs)
        mode = rng.choice(['inline', 'inline', 'file', 'file_missing', 'url', 'url'])
        data = collection_data(rng)
        if mode == 'inline':
            args = dict(data)
            if rng.random() < 0.25:
                args.pop(rng.choice(['name', 'font_families']), None)
            if rng.random() < 0.15:
                args['font_families'] = []
            out.append({'slug': hx(slug), 'args': arr(list(args.items())), 'twice': rng.choice([False, True])})
        elif mode.startswith('file'):
            head = {'name': data['name']}
            if 'description' in data:
                head['description'] = data['description']
            if 'categories' in data:
                head['categories'] = data['categories']
            head['font_families'] = '__TMP__/collection.json' if mode == 'file' else '__TMP__/missing.json'
            body = rng.choice([json.dumps({'font_families': data['font_families']}), '', '{bad', '[]',
                               json.dumps({'font_families': []}), json.dumps({'name': 'x'}), json.dumps(data)])
            out.append({'slug': hx(slug), 'args': arr(list(head.items())), 'file_content': hx(body),
                        'twice': rng.choice([False, True])})
        else:
            url = rng.choice(['https://93.184.216.34/f.json', 'https://93.184.216.34/f.json', 'http://93.184.216.34/other.json',
                              'http://10.0.0.1/f.json', 'ftp://93.184.216.34/f.json', 'not a url'])
            head = {'name': data['name'], 'font_families': url}
            if 'description' in data:
                head['description'] = data['description']
            kind = rng.choice(['cached', 'error', 'bad_code', 'empty_body', 'bad_json', 'ok', 'ok'])
            if kind == 'cached':
                scenario = {'kind': 'cached', 'data': {'font_families': data['font_families']}}
            elif kind == 'error':
                scenario = {'kind': 'error'}
            else:
                body = {'bad_code': json.dumps({'font_families': data['font_families']}), 'empty_body': '[]',
                        'bad_json': '{oops', 'ok': json.dumps({'font_families': data['font_families']})}[kind]
                scenario = {'kind': 'http', 'code': 404 if kind == 'bad_code' else 200, 'body': hx(body)}
            if kind == 'cached':
                scenario = {'kind': 'cached', 'data': arr([('font_families', data['font_families'])])}
            out.append({'slug': hx(slug), 'args': arr(list(head.items())), 'url': hx(url), 'scenario': scenario,
                        'twice': rng.choice([False, True])})
    return out


def library_programs(count, rng):
    out = []
    slugs = ['one', 'two', 'Bad Slug', 'one']
    while len(out) < count:
        ops = []
        for _ in range(rng.randrange(2, 8)):
            kind = rng.choice(['register', 'register', 'unregister', 'get', 'all', 'instance'])
            slug = rng.choice(slugs)
            if kind == 'register':
                args = {'name': rng.choice(['N', '', ' <b>x</b>']), 'font_families': rng.choice(
                    [[{'font_family_settings': {'name': 'A', 'slug': 'a', 'fontFamily': 'A'}}], [], 'https://93.184.216.34/f.json'])}
                ops.append({'op': 'register', 'slug': hx(slug), 'args': arr(list(args.items()))})
            elif kind in ('all', 'instance'):
                ops.append({'op': kind})
            else:
                ops.append({'op': kind, 'slug': hx(slug)})
        out.append({'ops': ops})
    return out


def resolver_programs(count, rng):
    out = []
    names = ['Open Sans, sans-serif', '"Roboto", serif', "'Quoted'", 'Plain', ',x', '', ' spaced , y', 'Ünï']
    while len(out) < count:
        groups = []
        for origin in rng.sample(['theme', 'custom', 'default'], rng.randrange(1, 3)):
            defs = []
            for _ in range(rng.randrange(0, 3)):
                d = {}
                if rng.random() < 0.9:
                    d['fontFamily'] = rng.choice(names)
                if rng.random() < 0.85:
                    faces = []
                    for _ in range(rng.randrange(1, 3)):
                        face = {'fontStyle': 'normal', 'fontWeight': rng.choice(['400', '700 900'])}
                        if rng.random() < 0.8:
                            face['src'] = rng.choice(['file:./assets/a.woff2', ['file:./a.woff2', 'https://x.test/b.woff'],
                                                      '/abs/path.ttf', ['file:./file:./x.ttf'], 'file:.//lead.woff'])
                        for k in ['fontDisplay', 'fontStretch', 'unicodeRange', 'ascentOverride', 'font-family']:
                            if rng.random() < 0.2:
                                face[k] = 'v'
                        faces.append(face)
                    d['fontFace'] = faces
                defs.append(d)
            groups.append((origin, defs))
        settings = {'typography': {'fontFamilies': dict(groups)}}
        out.append({'settings': arr([('typography', arr([('fontFamilies', arr(groups))]))])})
    out[0] = {'settings': arr([])}
    return out


def mime_programs(count, rng):
    return [{}][:count]


def programs_for(name):
    rng = random.Random(f'fonts:{name}:v1')
    count = COUNTS[name]
    return {
        'WP_Font_Utils::maybe_add_quotes': maybe_add_quotes_programs,
        'WP_Font_Utils::sanitize_font_family': family_programs,
        'WP_Font_Utils::get_font_face_slug': slug_programs,
        'WP_Font_Utils::sanitize_from_schema': schema_programs,
        'WP_Font_Utils::get_allowed_font_mime_types': mime_programs,
        'WP_Font_Face::generate_and_print': face_programs,
        'WP_Font_Collection::__construct': collection_programs,
        'WP_Font_Library::register_font_collection': library_programs,
        'WP_Font_Face_Resolver::parse_settings': resolver_programs,
    }[name](count, rng)
