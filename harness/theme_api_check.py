"""theme.php stylesheet/template paths and URLs, compared with the pinned PHP
under several active themes and site URLs. Suite id `theme-api:paths`."""
import json
import os
import subprocess

THEMES = [
    {'template': 'twentytwentyfive', 'stylesheet': 'twentytwentyfive'},
    {'template': 'twentytwentyone', 'stylesheet': 'twentytwentyone'},
    {'template': 'twentytwentyone', 'stylesheet': 'child-of-21'},
    {'template': 'twentytwentyfour', 'stylesheet': 'a b/c%d'},
    {'template': 'x', 'stylesheet': 'café'},
    {'template': '', 'stylesheet': '0'},
]
NAMES = ['', '0', 'twentytwentyfive', 'child-of-21', 'a b', 'x/y']
ROOTS = ['', '0', '/themes', 'themes', '/wp-content/themes', '/abs/path', 'my root']


def paths_calls():
    out = [{'fn': fn} for fn in (
        'get_stylesheet', 'get_template', 'get_stylesheet_directory', 'get_template_directory',
        'get_stylesheet_directory_uri', 'get_template_directory_uri', 'get_stylesheet_uri',
        'get_locale_stylesheet_uri', 'locale_stylesheet', 'get_theme_roots', 'is_child_theme')]
    for name in NAMES:
        out.append({'fn': 'get_theme_root', 'name': name})
        out.append({'fn': 'get_raw_theme_root', 'name': name, 'skip': False})
        out.append({'fn': 'get_raw_theme_root', 'name': name, 'skip': True})
        for root in ROOTS:
            out.append({'fn': 'get_theme_root_uri', 'name': name, 'root': root})
    return out


def programs():
    out = []
    # WP_CONTENT_URL is fixed at boot, so the site URL options stay as they are.
    for theme in THEMES:
        out.append({'setup': theme, 'calls': paths_calls()})
    return out


def cases(native, root, local, binary, config, selected):
    return run_suite(native, root, local, binary, config, selected, 'theme-api:paths', programs())


def run_suite(native, root, local, binary, config, selected, suite, corpus):
    if selected is not None and selected != suite:
        return []
    names = ['template', 'stylesheet']
    originals = {n: native.wp('option', 'get', n, check_missing=True) for n in names}
    inputs = local / f'theme-api-check-{os.getpid()}.json'
    inputs.write_text(json.dumps(corpus))
    try:
        expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-api-check.php'), str(inputs)))
        result = subprocess.run([str(binary), 'theme-api-check', '--config', str(config), str(inputs)],
                                text=True, capture_output=True, timeout=300)
    finally:
        inputs.unlink(missing_ok=True)
        for n, v in originals.items():
            native.wp('option', 'update', n, v or '')
    if result.returncode:
        raise RuntimeError('Theme check probe failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = []
    skipped = 0
    for program, want, got in zip(corpus, expected, actual):
        for step, a, b in zip(program['calls'], want, got):
            if a == '__skip__':
                skipped += 1
                continue
            if a != b:
                differences.append({'setup': program['setup'], 'call': step, 'reference': a, 'wprs': b})
    if len(expected) != len(actual):
        differences.append({'count': [len(expected), len(actual)]})
    return [{'id': suite, 'kind': 'theme-api', 'passed': not differences,
             'programs': len(corpus) * len(corpus[0]['calls']), 'skipped_undefined': skipped,
             'differences': differences[:3000]}]
