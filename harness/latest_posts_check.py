"""Read-only core/latest-posts parity probes against the pinned PHP renderer.
Run after preparing the smoke fixture: ./harness/.local/venv/bin/python harness/latest_posts_check.py
The existing theme-block oracle and Rust query-check output are compared exactly.
"""
import difflib
import json
from pathlib import Path
import subprocess
import tempfile
import runner


def block(attrs=None):
    return '<!-- wp:latest-posts ' + json.dumps(attrs) + ' /-->' if attrs else '<!-- wp:latest-posts /-->'


BLOCKS = [
    block(),
    block({'postsToShow': 2}),
    block({'postsToShow': 3, 'order': 'asc', 'orderBy': 'title'}),
    block({'displayAuthor': True, 'displayPostDate': True}),
    block({'displayPostContent': True}),
    block({'displayPostContent': True, 'excerptLength': 5}),
    block({'displayPostContent': True, 'excerptLength': 100}),
    block({'displayPostContent': True, 'displayPostContentRadio': 'excerpt', 'excerptLength': 3, 'postsToShow': 10}),
    block({'postLayout': 'grid', 'columns': 2}),
    block({'layout': {'type': 'grid', 'columnCount': 4}}),
    block({'layout': {'type': 'grid', 'columnCount': 3, 'minimumColumnWidth': '12rem'}}),
    block({'layout': {'type': 'grid'}}),
    block({'categories': [{'id': 1}]}),
    block({'categories': [{'id': 999}]}),
    block({'categories': '1'}),
    block({'categories': '999'}),
    block({'categories': '0'}),
    block({'categories': ''}),
    block({'categories': '-1'}),
    block({'categories': 'abc'}),
    block({'categories': ' 1 '}),
    block({'categories': '1abc'}),
    block({'categories': '2', 'displayAuthor': True, 'displayPostDate': True}),
    block({'selectedAuthor': 1}),
    block({'selectedAuthor': 999}),
    block({'displayFeaturedImage': True}),
    block({'categories': [{'id': 1}, {'id': '1'}, {'id': 3}], 'selectedAuthor': 1, 'displayAuthor': True}),
    block({'postsToShow': 0}),
    block({'postsToShow': -1, 'displayPostDate': True, 'order': 'asc'}),
    block({'align': 'wide', 'className': 'custom'}),
    block({'fontSize': 'small', 'style': {'spacing': {'padding': {'top': '1rem'}}}}),
]
PATHS = ['/', '/?p=1', '/?page_id=2', '/?s=Harness', '/?cat=1', '/?p=999']


def main():
    count = 0
    with tempfile.TemporaryDirectory(prefix='latest-posts-probes-', dir=runner.LOCAL) as scratch:
        inputs = Path(scratch) / 'paths.json'
        for markup in BLOCKS:
            for path in PATHS:
                inputs.write_text(json.dumps([path]))
                expected = json.loads(runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/theme-blocks-check.php'), str(inputs), markup))
                actual = json.loads(subprocess.check_output([str(runner.BINARY), 'query-check', '--block', markup, '--config', str(runner.target_config()), str(inputs)], text=True))
                if expected != actual:
                    print(markup, path)
                    print('\n'.join(difflib.unified_diff(json.dumps(expected, indent=2, ensure_ascii=False).splitlines(), json.dumps(actual, indent=2, ensure_ascii=False).splitlines(), fromfile='reference', tofile='wprs'))[:12000])
                    return 1
                count += 1
    print(f'Latest-posts probes: {count}/{count} pass (exact markup, styles and generated CSS)')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
