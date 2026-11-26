"""Golden inputs for the pure helpers of _WP_Editors."""
import random

SCRIPT = 'harness/php/editor-golden.php'
COUNTS = {
    '_WP_Editors::get_translation': 1,
    '_WP_Editors::wp_mce_translation': 24,
    '_WP_Editors::parse_settings': 64,
    '_WP_Editors::_parse_init': 48,
    '_WP_Editors::default_settings': 8,
    '_WP_Editors::get_mce_locale': 12,
    '_WP_Editors::get_baseurl': 2,
}
GOLDENS = {name: ('wp-includes/class-wp-editor.php', count) for name, count in COUNTS.items()}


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


LOCALES = ['en_US', 'de_DE', 'fr_FR', 'pt_BR', 'zh_CN', 'ja', 'EN_us', 'a']


def translation_programs(count, rng):
    return [{}][:count]


def mce_translation_programs(count, rng):
    out = []
    while len(out) < count:
        out.append({'arg': hx(rng.choice(['', '', 'de', 'fr_x', "o'k"])), 'json_only': rng.choice([False, True]),
                    'extra': rng.choice([False, True]), 'rtl': rng.choice([False, False, True]),
                    'locale': hx(rng.choice(LOCALES))})
    return out


def parse_settings_programs(count, rng):
    out = []
    ids = ['content', 'my_editor', 'a[b]', 'x-1', '', 'content2']
    while len(out) < count:
        pairs = []
        for k, choices in [('wpautop', [True, False, 0, 1]), ('media_buttons', [True, False]),
                           ('textarea_name', ['custom', '']), ('textarea_rows', [5, '7', 0]),
                           ('teeny', [True, False]), ('quicktags', [True, False, 0, []]),
                           ('tinymce', [True, False, 0, [], [('wp_autoresize_on', True)], [('toolbar1', 'bold')]]),
                           ('editor_height', [0, 10, 49, 50, 300, '600', 5000, 5001, 99999, '30', 12.5, None, '']),
                           ('default_editor', ['html', 'tinymce', '']), ('tabindex', [3, '']),
                           ('editor_class', ['a b', '']), ('editor_css', ['<style>x</style>', ''])]:
            if rng.random() < 0.4:
                v = rng.choice(choices)
                if isinstance(v, list) and v and isinstance(v[0], tuple):
                    v = arr(v)
                elif isinstance(v, list) and v and isinstance(v[0], str):
                    v = arr([(v[0], v[1])]) if False else seq(v)
                pairs.append((k, v))
        out.append({'id': hx(rng.choice(ids)), 'settings': arr(pairs), 'richedit': rng.choice([True, True, False]),
                    'hook': rng.choice([False, False, True]),
                    'ed_size': rng.choice([0, 0, 0, 20, 400, 9999])})
    # id 'content' with ed_size cases
    return out


def parse_init_programs(count, rng):
    out = []
    values = [True, False, '', '0', 'plain', '{a:1}', '[1,2]', 'function(){}', '(function(){})', 'function (a) {}',
              '{a:1', 'x]', 5, 0, 1.5, None, 'quote"d', ['a'], '{}', '[]', 'functions(', ' function(']
    while len(out) < count:
        pairs = []
        for _ in range(rng.randrange(0, 6)):
            pairs.append((rng.choice(['theme', 'skin', 'a b', 'toolbar1', '3', 'plugins', 'k']), rng.choice(values)))
        out.append({'init': arr(pairs)})
    return out


def default_settings_programs(count, rng):
    return [{'locale': hx(l)} for l in (LOCALES * 2)[:count]]


def mce_locale_programs(count, rng):
    return [{'locale': hx(l)} for l in (LOCALES + ['', 'x_Y', 'ZH_cn', 'pt'])[:count]]


def baseurl_programs(count, rng):
    return [{}, {'locale': hx('de_DE')}][:count]


def programs_for(name):
    rng = random.Random(f'editor:{name}:v1')
    count = COUNTS[name]
    return {
        '_WP_Editors::get_translation': translation_programs,
        '_WP_Editors::wp_mce_translation': mce_translation_programs,
        '_WP_Editors::parse_settings': parse_settings_programs,
        '_WP_Editors::_parse_init': parse_init_programs,
        '_WP_Editors::default_settings': default_settings_programs,
        '_WP_Editors::get_mce_locale': mce_locale_programs,
        '_WP_Editors::get_baseurl': baseurl_programs,
    }[name](count, rng)
