"""Golden inputs for the TinyMCE script registration and printing helpers."""
import random

SCRIPT = 'harness/php/tinymce-golden.php'
COUNTS = {
    'wp_register_tinymce_scripts': 16,
    'wp_register_development_scripts': 8,
    'wp_tinymce_inline_scripts': 48,
    '_WP_Editors::wp_fullscreen_html': 1,
    '_WP_Editors::print_default_editor_scripts': 32,
}
SOURCES = {
    'wp_register_tinymce_scripts': 'wp-includes/script-loader.php',
    'wp_register_development_scripts': 'wp-includes/script-loader.php',
    'wp_tinymce_inline_scripts': 'wp-includes/script-loader.php',
    '_WP_Editors::wp_fullscreen_html': 'wp-includes/class-wp-editor.php',
    '_WP_Editors::print_default_editor_scripts': 'wp-includes/class-wp-editor.php',
}
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


HOOKS = ['plugins', 'captions', 'buttons', 'external', 'settings', 'before_init']
LOCALES = ['en_US', 'de_DE', 'pt_BR', 'ja']


def register_programs(count, rng):
    return [{'concat': rng.choice([True, False]), 'compress': rng.choice([True, False]),
             'force': rng.choice([False, True]), 'debug': rng.choice([False, True])} for _ in range(count)]


def development_programs(count, rng):
    return [{'react': rng.choice([True, False]), 'debug': rng.choice([False, True])} for _ in range(count)]


def inline_programs(count, rng):
    out = []
    while len(out) < count:
        out.append({'hooks': rng.sample(HOOKS, rng.randrange(0, 5)), 'library': rng.choice([True, True, False]),
                    'debug': rng.choice([False, True])})
    return out


def fullscreen_programs(count, rng):
    return [{}][:count]


def default_programs(count, rng):
    out = []
    while len(out) < count:
        calls = rng.choice([['default'], ['default', 'default'], ['link', 'default'], ['tinymce', 'default', 'link'],
                            ['link'], ['tinymce', 'tinymce']])
        out.append({'calls': calls, 'richedit': rng.choice([True, False]), 'rtl': rng.choice([False, True]),
                    'debug': rng.choice([False, True]), 'locale': hx(rng.choice(LOCALES))})
    return out


def programs_for(name):
    rng = random.Random(f'tinymce:{name}:v1')
    count = COUNTS[name]
    return {
        'wp_register_tinymce_scripts': register_programs,
        'wp_register_development_scripts': development_programs,
        'wp_tinymce_inline_scripts': inline_programs,
        '_WP_Editors::wp_fullscreen_html': fullscreen_programs,
        '_WP_Editors::print_default_editor_scripts': default_programs,
    }[name](count, rng)
