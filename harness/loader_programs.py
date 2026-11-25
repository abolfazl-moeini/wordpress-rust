"""Random programs for the general-template:loader suite: script-loader.php
and general-template.php functions acting on fresh WP_Scripts/WP_Styles
registries."""
import random

SCRIPTS = ['code-editor', 'csslint', 'htmlhint', 'htmlhint-kses', 'jsonlint', 'jquery-ui-datepicker', 'autosave', 'mce-view', 'word-count', 'thickbox', 'wp-format-library',
           'wp-block-directory', 'jquery']
STYLES = ['code-editor', 'classic-theme-styles', 'thickbox', 'wp-format-library', 'wp-block-directory', 'wp-admin', 'colors',
          'install', 'login', 'common']


def program(rng):
    register = []
    for handle in rng.sample(SCRIPTS, rng.randrange(0, len(SCRIPTS) + 1)):
        register.append(['script', handle, rng.choice([f'/wp-includes/js/{handle}.js', False, 'http://cdn.test/x.js']),
                         rng.choice([[], ['jquery']]) if handle != 'jquery' else [], rng.choice([False, '1.0', None]),
                         rng.random() < 0.5])
    for handle in rng.sample(STYLES, rng.randrange(0, len(STYLES) + 1)):
        register.append(['style', handle, rng.choice([f'/wp-admin/css/{handle}.css', f'/wp-includes/css/{handle}.css', False]),
                         [], rng.choice([False, '2.0']), rng.random() < 0.3])
    steps = []
    for _ in range(rng.randrange(1, 6)):
        kind = rng.choice(['datepicker', 'datepicker', 'jit', 'classic', 'format', 'directory', 'should', 'thickbox',
                           'admin_css', 'admin_css', 'code_editor', 'code_editor', 'code_editor'])
        if kind == 'thickbox':
            steps.append([kind, rng.random() < 0.5])
        elif kind == 'code_editor':
            args = {}
            if rng.random() < 0.8:
                args[rng.choice(['file', 'type'])] = rng.choice(['a.css', 'b.scss', 'c.less', 'd.html', 'e.php', 'f.js', 'g.json',
                                                                 'h.md', 'i.xml', 'j.sql', 'k.txt', 'text/css', 'text/html',
                                                                 'application/javascript', 'text/x-php', 'x.svg', 'y.ts'])
            if rng.random() < 0.3:
                args['codemirror'] = rng.choice([{'lint': False}, {'mode': 'css', 'lint': True}, {'indentUnit': 2}])
            steps.append([kind, args, rng.choice([0, 1, 2])])
        elif kind == 'admin_css':
            steps.append([kind, rng.choice(['wp-admin', 'css/colors', 'install', 'login', 'common', 'css/install', 'nope']),
                          rng.random() < 0.5, rng.random() < 0.5])
        else:
            steps.append([kind])
    return {'ops': [{'op': 'loader', 'register': register, 'steps': steps}]}


def programs(count=600, seed=2718):
    rng = random.Random(seed)
    return [program(rng) for _ in range(count)]
