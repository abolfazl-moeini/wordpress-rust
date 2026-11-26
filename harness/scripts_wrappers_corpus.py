"""Golden inputs for the WP_Scripts deprecated wrappers and the dependency warning message."""
import random

SCRIPT = 'harness/php/scripts-wrappers-golden.php'
COUNTS = {
    'WP_Scripts::print_inline_script': 32,
    'WP_Scripts::print_scripts_l10n': 32,
    'WP_Dependencies::get_dependency_warning_message': 16,
}
SOURCES = {
    'WP_Scripts::print_inline_script': 'wp-includes/class-wp-scripts.php',
    'WP_Scripts::print_scripts_l10n': 'wp-includes/class-wp-scripts.php',
    'WP_Dependencies::get_dependency_warning_message': 'wp-includes/class-wp-dependencies.php',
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


HANDLES = ['wprs-sw-a', 'wprs-sw-b', 'wprs-sw-c']
DATA = ['console.log(1);', 'a();\nb();', '', '0', '\nlead\n', 'var x = "</script>";', 'ünï();']


def scenario(rng, with_localize):
    handles = HANDLES[: rng.randrange(1, 4)]
    inline = []
    for _ in range(rng.randrange(0, 4)):
        inline.append({'handle': rng.choice(handles), 'position': rng.choice(['before', 'after', 'weird']),
                       'data': hx(rng.choice(DATA))})
    localize = []
    if with_localize:
        for _ in range(rng.randrange(0, 3)):
            l10n = rng.choice([
                [('a', 'A &amp; B'), ('b', 1)], [('k', "it's <b>")], [('n', None)], [('l10n_print_after', 'after()'), ('x', 'y')],
            ])
            localize.append({'handle': rng.choice(handles), 'object': rng.choice(['obj', 'my_data']),
                             'l10n': arr(l10n)})
    return {'handles': handles, 'inline': inline, 'localize': localize}


def inline_programs(count, rng):
    out = []
    while len(out) < count:
        sc = scenario(rng, False)
        sc['call'] = {'handle': rng.choice(sc['handles'] + ['wprs-sw-missing']),
                      'position': rng.choice(['before', 'after', 'weird'])}
        out.append(sc)
    return out


def l10n_programs(count, rng):
    out = []
    while len(out) < count:
        sc = scenario(rng, True)
        sc['call'] = {'handle': rng.choice(sc['handles'] + ['wprs-sw-missing'])}
        out.append(sc)
    return out


def warning_programs(count, rng):
    out = []
    for handle, missing in [('h', ['a']), ('h', ['a', 'b']), ('with "quote"', ['x y', "z'"]), ('', []), ('ü', ['ü', '']),
                            ('<b>', ['<i>', '&amp;'])]:
        out.append({'handle': hx(handle), 'missing': seq(missing)})
    while len(out) < count:
        out.append({'handle': hx(rng.choice(['h1', 'jquery', 'wp-i18n'])),
                    'missing': seq(rng.sample(['a', 'b', 'c', 'd e'], rng.randrange(0, 4)))})
    return out


def programs_for(name):
    rng = random.Random(f'scripts-wrappers:{name}:v1')
    count = COUNTS[name]
    return {
        'WP_Scripts::print_inline_script': inline_programs,
        'WP_Scripts::print_scripts_l10n': l10n_programs,
        'WP_Dependencies::get_dependency_warning_message': warning_programs,
    }[name](count, rng)
