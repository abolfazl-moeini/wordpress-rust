"""core/legacy-widget parity probes against the pinned PHP renderer.
Widget options are written to the disposable reference database, copied to the
target by the fixture transfer, and removed again (with a second transfer) in
finally. Run after preparing the smoke fixture:
    ./harness/run python harness/legacy_widget_check.py
Each markup renders on a fresh request pair per path; the theme-block oracle and
the Rust query-check output are compared exactly.
"""
import base64
import difflib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import runner

native = runner.native
OPTIONS = {
    'widget_search': {'2': {'title': 'Find here'}, '3': {'title': ''}, '_multiwidget': 1},
    'widget_text': {'4': {'title': 'Words', 'text': '<b>hi</b>\n\nthere', 'filter': True, 'visual': True},
                    '17': {'title': '', 'text': 'plain', 'filter': False}, '_multiwidget': 1},
    'widget_meta': {'5': {'title': 'Meta'}, '_multiwidget': 1},
    'widget_block': {'6': {'content': '<!-- wp:paragraph --><p>Block widget</p><!-- /wp:paragraph -->'},
                     '18': {'content': '<!-- wp:search {"label":"Q"} /-->'}, '_multiwidget': 1},
    'widget_recent-posts': {'7': {'title': 'Recent', 'number': 2, 'show_date': True}, '_multiwidget': 1},
    'widget_archives': {'8': {'title': 'Arch', 'count': 1, 'dropdown': 0}, '19': {'title': 'Dd', 'dropdown': 1},
                        '_multiwidget': 1},
    'widget_categories': {'9': {'title': 'Cats', 'count': 1, 'hierarchical': 0, 'dropdown': 0}, '_multiwidget': 1},
    'widget_calendar': {'10': {'title': 'Cal'}, '_multiwidget': 1},
    'widget_pages': {'11': {'title': 'Pgs', 'sortby': 'post_title', 'exclude': ''}, '_multiwidget': 1},
    'widget_tag_cloud': {'12': {'title': 'Tags', 'taxonomy': 'post_tag'}, '_multiwidget': 1},
    'widget_custom_html': {'14': {'title': 'Html', 'content': '<p>Custom</p>'}, '_multiwidget': 1},
    'widget_recent-comments': {'15': {'title': 'Rc', 'number': 3}, '_multiwidget': 1},
    'sidebars_widgets': {
        'wp_inactive_widgets': ['search-2', 'text-4', 'meta-5', 'block-6', 'recent-posts-7', 'archives-8',
                                'categories-9', 'calendar-10', 'pages-11', 'tag_cloud-12', 'custom_html-14',
                                'recent-comments-15', 'text-17', 'block-18', 'archives-19'],
        'sidebar-1': ['search-3'], 'array_version': 3},
}
PATHS = ['/', '/?p=1', '/?cat=1', '/?s=Harness', '/?s=%22q%22+%26+%3Cb%3E+%27x%27']


def php_serialize(value):
    if value is None:
        return 'N;'
    if isinstance(value, bool):
        return f'b:{int(value)};'
    if isinstance(value, int):
        return f'i:{value};'
    if isinstance(value, str):
        return f's:{len(value.encode())}:"{value}";'
    if isinstance(value, dict):
        body = ''.join(php_serialize(int(k) if k.isdigit() else k) + php_serialize(v) for k, v in value.items())
        return f'a:{len(value)}:{{{body}}}'
    raise TypeError(value)


def signed(instance, tamper=False):
    serialized = php_serialize(instance)
    hash_ = native.wp('eval', 'echo wp_hash(base64_decode("' + base64.b64encode(serialized.encode()).decode() + '"));').strip()
    if tamper:
        hash_ = '0' * len(hash_)
    return {'encoded': base64.b64encode(serialized.encode()).decode(), 'hash': hash_}


def block(attrs):
    return '<!-- wp:legacy-widget ' + json.dumps(attrs) + ' /-->'


def markups():
    by_id = [block({'id': i}) for i in (
        'text-4', 'meta-5', 'block-6', 'recent-posts-7', 'archives-8', 'categories-9', 'calendar-10',
        'pages-11', 'tag_cloud-12', 'custom_html-14', 'recent-comments-15', 'text-17', 'block-18', 'archives-19',
        'search-3', 'search-99', 'bogus', '')]
    by_id += [block({'id': 5}), block({'id': True}), block({'id': None, 'idBase': 'meta'}),
              block({'id': 'meta-5', 'idBase': 'text'}),
              block({'id': 'meta-5', 'className': 'x'}) + block({'id': 'meta-5'})]
    by_base = [block({'idBase': base}) for base in (
        'meta', 'text', 'block', 'recent-posts', 'archives', 'categories', 'calendar', 'pages',
        'tag_cloud', 'custom_html', 'recent-comments', 'unknown', '', 'Search')]
    by_base += [block({'idBase': 'meta', 'instance': signed({'title': 'Signed'})}),
                block({'idBase': 'meta', 'instance': signed({'title': 'Bad'}, tamper=True)}),
                block({'idBase': 'text', 'instance': signed({'title': 'T', 'text': 'x <i>y</i>', 'filter': True})}),
                block({'idBase': 'text', 'instance': signed({'title': 'T', 'text': 'x', 'filter': False})}),
                block({'idBase': 'block', 'instance': signed({'content': '<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->'})}),
                block({'idBase': 'archives', 'instance': signed({'title': 'A', 'dropdown': 1, 'count': 1})}),
                block({'idBase': 'categories', 'instance': signed({'title': 'C', 'dropdown': 1})}),
                block({'idBase': 'recent-posts', 'instance': signed({'number': 1, 'show_date': True})}),
                block({'idBase': 'recent-comments', 'instance': signed({'number': 1})}),
                block({'idBase': 'meta', 'instance': signed({})}),
                block({'idBase': 'search', 'instance': signed({'title': 'Find'})}),
                block({'idBase': 'search', 'instance': signed({})}),
                block({'idBase': 'search', 'instance': signed({'title': '<b>Q</b> & "x"'})}),
                block({'idBase': 'meta', 'instance': {'encoded': 'eA==', 'hash': 'nope'}}),
                block({'idBase': 'meta', 'instance': 'plain'}),
                block({'idBase': 'meta'}) + block({'idBase': 'meta'})]
    return by_id + by_base


def main():
    runner.prepare_instance()
    saved = {name: native.wp('option', 'get', name, '--format=json', check_missing=True) for name in OPTIONS}
    count = 0
    try:
        for name, value in OPTIONS.items():
            native.wp('option', 'update', name, json.dumps(value), '--format=json')
        runner.transfer()
        with tempfile.TemporaryDirectory(prefix='legacy-widget-probes-', dir=runner.LOCAL) as scratch:
            inputs = Path(scratch) / 'paths.json'
            for markup in markups():
                for path in PATHS:
                    inputs.write_text(json.dumps([path]))
                    expected = json.loads(native.wp('eval-file', str(runner.ROOT / 'harness/php/theme-blocks-check.php'), str(inputs), markup))
                    actual = json.loads(subprocess.check_output([str(runner.BINARY), 'query-check', '--block', markup, '--config', str(runner.target_config()), str(inputs)], text=True))
                    if expected != actual:
                        print(markup, path)
                        print('\n'.join(list(difflib.unified_diff(
                            json.dumps(expected, indent=2, ensure_ascii=False).splitlines(),
                            json.dumps(actual, indent=2, ensure_ascii=False).splitlines(),
                            fromfile='reference', tofile='rust', lineterm=''))[:60]))
                        return 1
                    count += 1
    finally:
        for name, old in saved.items():
            if old:
                native.wp('option', 'update', name, old, '--format=json')
            else:
                native.wp('option', 'delete', name)
        runner.transfer()
    print(f'Legacy widget probes: {count}/{count} pass (exact markup, styles and generated CSS)')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
