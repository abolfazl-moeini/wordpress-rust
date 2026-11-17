"""Read-only parity probes for the widget-style dynamic blocks (archives,
calendar, categories, tag cloud, latest comments) against the pinned PHP
renderers. Run after preparing the smoke fixture:
    ./harness/.local/venv/bin/python harness/widget_blocks_check.py [block ...]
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


ARCHIVE_TYPES = ['monthly', 'yearly', 'daily', 'weekly', 'postbypost', 'alpha', '', 'bogus']
BLOCKS = {
    'archives': [block('archives')]
    + [block('archives', {'type': t}) for t in ARCHIVE_TYPES]
    + [block('archives', {'type': t, 'showPostCounts': True}) for t in ARCHIVE_TYPES[:4]]
    + [block('archives', {'type': t, 'displayAsDropdown': True}) for t in ARCHIVE_TYPES]
    + [
        block('archives', {'displayAsDropdown': True, 'showLabel': False, 'showPostCounts': True}),
        block('archives', {'displayAsDropdown': True}) + block('archives', {'displayAsDropdown': True, 'type': 'yearly'}),
        block('archives', {'align': 'wide', 'className': 'custom', 'anchor': 'arch'}),
        block('archives', {'fontSize': 'small', 'style': {'spacing': {'padding': {'top': '1rem'}}, 'typography': {'lineHeight': '2'}}}),
    ],
    'calendar': [
        block('calendar'),
        block('calendar', {'month': 2, 'year': 2024}),
        block('calendar', {'align': 'wide', 'className': 'custom', 'anchor': 'cal'}),
        block('calendar', {'fontSize': 'small', 'style': {'spacing': {'margin': {'top': '1rem'}}}}),
        block('calendar') + block('calendar'),
    ],
}
PATHS = {
    'archives': ['/', '/?p=1', '/?m=2024', '/?year=2024&monthnum=1', '/?year=2024&monthnum=1&day=1',
                 '/?year=2024', '/?m=2024&w=1', '/?cat=1', '/?p=999'],
    'calendar': ['/', '/?p=1', '/?m=2024', '/?m=202402', '/?m=20240215', '/?year=2024&monthnum=2',
                 '/?year=2001&monthnum=1', '/?m=2001&w=1', '/?m=2024&w=9', '/?w=3', '/?s=zzznomatch',
                 '/?cat=1', '/?p=999', '/?m=1999'],
}


def main(names):
    count = 0
    with tempfile.TemporaryDirectory(prefix='widget-block-probes-', dir=runner.LOCAL) as scratch:
        inputs = Path(scratch) / 'paths.json'
        for name in names:
            for markup in BLOCKS[name]:
                # One request per invocation: wp_unique_id() counters persist
                # across the oracle's simulated requests.
                for path in PATHS[name]:
                    inputs.write_text(json.dumps([path]))
                    expected = json.loads(runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/theme-blocks-check.php'), str(inputs), markup))
                    actual = json.loads(subprocess.check_output([str(runner.BINARY), 'query-check', '--block', markup, '--config', str(runner.target_config()), str(inputs)], text=True))
                    if expected != actual:
                        print(markup, path)
                        print('\n'.join(difflib.unified_diff(json.dumps(expected, indent=2, ensure_ascii=False).splitlines(), json.dumps(actual, indent=2, ensure_ascii=False).splitlines(), fromfile='reference', tofile='wprs'))[:12000])
                        return 1
                    count += 1
    print(f'Widget block probes ({", ".join(names)}): {count}/{count} pass (exact markup, styles and generated CSS)')
    return 0


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:] or list(BLOCKS)))
