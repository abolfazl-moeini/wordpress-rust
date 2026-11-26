"""Random WP_Scripts / WP_Styles programs for the general-template:deps suite."""
import random

HANDLES = ['a', 'b', 'c', 'd', 'e', 'jquery', 'jquery-core', 'wp-i18n']
SCRIPT_SRCS = ['/wp-includes/js/a.js', 'http://cdn.test/b.js', '//cdn.test/c.js', 'rel/d.js', 'http://base.test/wp-content/e.js',
               False, '', '/wp-admin/js/f.js#frag', '/wp-includes/js/l10n/x.js', '/wp-includes/js/q.js?x=1', 'https://h.test/a b.js']
STYLE_SRCS = ['/wp-includes/css/a.css', 'http://cdn.test/b.css', '//cdn.test/c.css', 'rel/d.min.css', False, '', '/wp-admin/css/e.css#f',
              'http://base.test/wp-content/x.css', True]
VERS = [False, None, '1.0', '', '0', 2, True, 'a b&c']
SCRIPT_ARGS = [None, 1, True, False, 0, {'in_footer': True}]
STYLE_ARGS = [None, 'all', 'print', 'screen and (max-width: 1px)', 0, '<x>']
DATA = [
    ('strategy', ['defer', 'async', 'bogus', '', 'defer']), ('fetchpriority', ['low', 'high', 'auto', 'bogus', '']),
    ('group', [1, 0, '1']), ('conditional', ['lt IE 9', '_required-conditional-dependency_']), ('data', ['var x = 1;', '']),
    ('alt', [True, False]), ('title', ['T', "it's", '']), ('rtl', [True, 'replace', '/x-rtl.css', False]), ('suffix', ['.min', '']),
    ('inlined_src', ['http://x.test/y.css', '']), ('module_dependencies', [['m1', {'id': 'm2'}, 3], 'bad']), ('after', [['x']]),
]


def _deps(rng, handle, extra=('zz',)):
    # Only handles earlier in HANDLES: PHP's all_deps() recurses forever on a cycle.
    # wp-i18n stays dependency-free: set_translations() makes others depend on it.
    if handle == 'wp-i18n':
        return []
    earlier = HANDLES[:HANDLES.index(handle)] + list(extra)
    return rng.sample(earlier, min(len(earlier), rng.randrange(0, 3)))


def program(rng, kind):
    steps = []
    for handle in rng.sample(HANDLES, rng.randrange(2, 6)):
        deps = _deps(rng, handle, ())
        if kind == 'scripts':
            steps.append(['add', handle, rng.choice(SCRIPT_SRCS), deps, rng.choice(VERS), rng.choice(SCRIPT_ARGS)])
        else:
            steps.append(['add', handle, rng.choice(STYLE_SRCS), deps, rng.choice(VERS), rng.choice(STYLE_ARGS)])
    steps.append(['enqueue', rng.sample(HANDLES, rng.randrange(1, 4))])
    biased = rng.random() < 0.5
    for _ in range(rng.randrange(1, 4) if biased else 0):
        h = rng.choice(HANDLES)
        if kind == 'scripts':
            name, values = rng.choice([('strategy', ['defer', 'async', 'async']), ('fetchpriority', ['low', 'high', 'auto'])])
            steps.append(['add_data', h, name, rng.choice(values)])
        else:
            steps.append(['add_data', h, rng.choice(['rtl', 'alt', 'title', 'suffix']), rng.choice([True, 'replace', 'T', '.min'])])
    concat_ok = kind == 'styles' or rng.random() < 0.5
    use_concat = rng.random() < 0.25 and not biased
    for _ in range(rng.randrange(3, 18)):
        op = rng.random()
        handle = rng.choice(HANDLES)
        if op < 0.3:
            deps = _deps(rng, handle)
            if kind == 'scripts':
                steps.append(['add', handle, rng.choice(SCRIPT_SRCS), deps, rng.choice(VERS), rng.choice(SCRIPT_ARGS)])
            else:
                steps.append(['add', handle, rng.choice(STYLE_SRCS), deps, rng.choice(VERS), rng.choice(STYLE_ARGS)])
        elif op < 0.45:
            h = rng.choice([handle, handle + '?ver=9', handle + '?a?b'])
            steps.append(['enqueue', [h] + rng.sample(HANDLES, rng.randrange(0, 2))])
        elif op < 0.5:
            steps.append([rng.choice(['dequeue', 'remove']), [handle]])
        elif op < 0.62:
            name, values = rng.choice(DATA)
            if kind == 'scripts' and not concat_ok and name in ('strategy', 'after', 'before'):
                name, values = 'title', ['T']
            steps.append(['add_data', handle, name, rng.choice(values)])
        elif op < 0.68:
            if kind == 'scripts' and not concat_ok:
                steps.append(['localize', handle, rng.choice(['obj', 'my_l10n']),
                              rng.choice([{'a': 'x &amp; y', 'n': 5, 'b': True, 'arr': [1, '&lt;'], 'l10n_print_after': 'z()'},
                                          'plain &quot;q&quot;', False, ['&#8230;'], {'k': None}])])
            elif kind == 'scripts':
                steps.append(['localize', handle, 'obj', {'a': 1}])
            else:
                steps.append(['add_inline_style', handle, rng.choice(['p{color:red}', '', 'a</style>b', 'x'])])
        elif op < 0.74:
            if kind == 'scripts' and not concat_ok:
                steps.append(['add_inline_script', handle, rng.choice(['f();', '', 'g("</script>")']), rng.choice(['after', 'before', 'x'])])
            elif kind == 'scripts':
                # Not wp-i18n itself: it would depend on itself, and PHP recurses forever.
                steps.append(['set_translations', rng.choice(HANDLES[:-1]), rng.choice(['default', 5])])
            else:
                steps.append(['print_inline_style', handle, rng.choice([True, False])])
        elif op < 0.8:
            steps.append(['query', handle, rng.choice(['registered', 'enqueued', 'to_do', 'done', 'queue', 'bogus', 'scripts', 'printed'])])
        elif op < 0.84:
            steps.append(['get_data', handle, rng.choice([d[0] for d in DATA] + ['before'])])
        elif op < 0.9:
            if kind == 'scripts':
                steps.append(rng.choice([['print_extra_script', handle, rng.choice([True, False])],
                                         ['get_inline_script_data', handle, rng.choice(['after', 'before'])],
                                         ['get_inline_script_tag', handle, rng.choice(['after', 'before'])]]))
            else:
                steps.append(['get_etag', rng.sample(HANDLES, 3)])
        elif op < 0.93:
            steps.append(['all_deps', rng.sample(HANDLES, 2), False, rng.choice([False, 0, 1])])
        else:
            steps.append(['get_etag', rng.sample(HANDLES, 2)])
    if use_concat and concat_ok:
        steps.append(['set', 'do_concat', True])
    if kind == 'styles' and rng.random() < 0.4:
        steps.append(['set', 'text_direction', 'rtl'])
    final = rng.choice([['do_items', False, False], ['do_items', [rng.choice(HANDLES)], False], ['do_head_items'],
                        ['do_footer_items'], ['do_items', False, 0], ['do_items', False, 1]])
    if kind == 'styles' and final[0] == 'do_head_items':
        final = ['do_items', False, False]
    steps.append(final)
    if use_concat and concat_ok:
        steps.append(['print_concat'])
    if rng.random() < 0.5:
        steps.append(['do_items', False, False])
    if rng.random() < 0.3:
        steps.append(['reset'])
    return {'op': 'deps', 'kind': kind, 'steps': steps}


def programs(count=1600):
    rng = random.Random(20261210)
    return [program(rng, rng.choice(['scripts', 'styles'])) for _ in range(count)]
