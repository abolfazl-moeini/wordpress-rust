"""Read-only parity probes for core dynamic blocks ported after the widget
blocks (breadcrumbs, reusable blocks, media and interactive 7.x blocks)
against the pinned PHP renderers. Run after preparing the smoke fixture:
    ./harness/.local/venv/bin/python harness/dynamic_blocks_check.py [block ...]
The theme-block oracle and Rust query-check output are compared exactly.
"""
import difflib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import runner


def block(name, attrs=None):
    return f'<!-- wp:{name} ' + json.dumps(attrs) + ' /-->' if attrs else f'<!-- wp:{name} /-->'


BLOCKS = {
    'breadcrumbs': [
        block('breadcrumbs'),
        block('breadcrumbs', {'showOnHomePage': True}),
        block('breadcrumbs', {'showHomeItem': False}),
        block('breadcrumbs', {'showCurrentItem': False}),
        block('breadcrumbs', {'showHomeItem': False, 'showCurrentItem': False, 'showOnHomePage': True}),
        block('breadcrumbs', {'separator': '\\ "x" >'}),
        block('breadcrumbs', {'separator': 5, 'prefersTaxonomy': True}),
        block('breadcrumbs', {'align': 'wide', 'className': 'custom', 'anchor': 'crumbs'}),
        block('breadcrumbs', {'fontSize': 'small', 'style': {'spacing': {'padding': {'top': '1rem'}}, 'color': {'text': '#112233'}}}),
    ],
}
PATHS = {
    'breadcrumbs': ['/', '/?paged=2', '/?p=1', '/?p=5', '/?p=11', '/?page_id=2', '/?page_id=12', '/?cat=1', '/?cat=2',
                    '/?cat=1&paged=2', '/?tag=wprs-tag', '/?m=2024', '/?m=202402', '/?m=20240229',
                    '/?year=2024&monthnum=2&day=29', '/?year=2024&paged=2', '/?s=Harness',
                    '/?s=a+b+c+d+e+f+g+h+i+j+k+l', '/?s=zzznomatch&paged=2', '/?p=999', '/?author=1',
                    '/?p=1&page=2', '/?p=1&cpage=2'],
}

# Unit-family paths (WPRS_FAMILY=unit): page and category hierarchies, a
# static front page pair and posts in nested categories.
UNIT_PATHS = {
    'breadcrumbs': ['/?page_id=1986', '/?page_id=1986&page=2', '/?page_id=172', '/?page_id=1813', '/?page_id=1991',
                    '/?cat=68', '/?cat=61', '/?cat=68&paged=2', '/?p=1152', '/?p=1151', '/?p=1152&cpage=2',
                    '/?tag=8bit', '/?author=6', '/?author=6&paged=2'],
}


def main(names):
    import instance
    paths = UNIT_PATHS if instance.FAMILY == 'unit' else PATHS
    count = 0
    with tempfile.TemporaryDirectory(prefix='dynamic-block-probes-', dir=runner.LOCAL) as scratch:
        inputs = Path(scratch) / 'paths.json'
        for name in names:
            for markup in BLOCKS[name]:
                # One request per invocation: wp_unique_id() counters persist
                # across the oracle's simulated requests.
                for path in paths.get(name, []):
                    inputs.write_text(json.dumps([path]))
                    expected = json.loads(runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/theme-blocks-check.php'), str(inputs), markup))
                    actual = json.loads(subprocess.check_output([str(runner.BINARY), 'query-check', '--block', markup, '--config', str(runner.target_config()), str(inputs)], text=True))
                    if expected != actual:
                        print(markup, path)
                        print('\n'.join(difflib.unified_diff(json.dumps(expected, indent=2, ensure_ascii=False).splitlines(), json.dumps(actual, indent=2, ensure_ascii=False).splitlines(), fromfile='reference', tofile='wprs'))[:12000])
                        return 1
                    count += 1
    print(f'Dynamic block probes ({", ".join(names)}): {count}/{count} pass (exact markup, styles and generated CSS)')
    return 0


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:] or list(BLOCKS)))
