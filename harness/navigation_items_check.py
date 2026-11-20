"""Read-only navigation-item parity probes against the pinned PHP renderer.
Run after preparing the smoke fixture: ./harness/.local/venv/bin/python harness/navigation_items_check.py
The existing theme-block oracle and Rust query-check output are compared exactly.
"""
import difflib
import json
from pathlib import Path
import subprocess
import tempfile
import runner

LINK = '<!-- wp:navigation-link {"label":"Child","url":"/?p=5","kind":"custom"} /-->'
SUBMENU = '<!-- wp:navigation-submenu {"label":"More","url":"#","description":"Explore"} -->' + LINK + '<!-- /wp:navigation-submenu -->'
HOME = '<!-- wp:home-link {"label":"Start"} /-->'
BLOCKS = [
    HOME,
    '<!-- wp:navigation {"overlayMenu":"never"} -->\n  ' + HOME + '\n  ' + SUBMENU + '\n<!-- /wp:navigation -->',
    '<!-- wp:home-link {"opensInNewTab":true,"description":"Homepage"} /-->',
    '<!-- wp:navigation-submenu {"label":"Empty"} /-->',
    SUBMENU,
    '<!-- wp:navigation-submenu {"label":"Zero"} --><!-- wp:paragraph -->0<!-- /wp:paragraph --><!-- /wp:navigation-submenu -->',
    '<!-- wp:navigation-submenu {"label":"Formatted"} -->\n ' + LINK + '\n<!-- /wp:navigation-submenu -->',
    '<!-- wp:navigation-submenu {"label":"Parent"} -->' + HOME + '<!-- /wp:navigation-submenu -->',
    '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:navigation-submenu {"label":"Outer"} -->' + SUBMENU + '<!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never"} -->' + LINK + SUBMENU + HOME + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never","showSubmenuIcon":false} -->' + SUBMENU + '<!-- /wp:navigation -->',
    '<!-- wp:social-link {"service":"feed","url":"http://example.test/feed"} /-->',
    '<!-- wp:social-link {"service":"mail","url":"mailto:a@example.test"} /-->',
    '<!-- wp:social-link {"service":"unknown","url":"#fragment","label":" Custom & label "} /-->',
    '<!-- wp:social-links {"openInNewTab":true,"showLabels":true} --><ul class="wp-block-social-links"><!-- wp:social-link {"service":"feed","url":"example.test/feed","rel":"me"} /--></ul><!-- /wp:social-links -->',
]
# core/navigation-link with inner blocks: has-child, submenu icon from context, container.
PARENT_LINK = '<!-- wp:navigation-link {"label":"Parent link","url":"#top"} -->' + LINK + '<!-- /wp:navigation-link -->'
BLOCKS += [
    PARENT_LINK,
    '<!-- wp:navigation {"overlayMenu":"never"} -->' + PARENT_LINK + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never","showSubmenuIcon":false} -->' + PARENT_LINK + '<!-- /wp:navigation -->',
    '<!-- wp:navigation-link {"label":"Empty child","url":"#top"} --><!-- wp:paragraph -->0<!-- /wp:paragraph --><!-- /wp:navigation-link -->',
    '<!-- wp:navigation-link {"url":"#top"} -->' + LINK + '<!-- /wp:navigation-link -->',
    '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:navigation-link {"label":"Outer","url":"#o"} -->' + PARENT_LINK + HOME + '<!-- /wp:navigation-link --><!-- /wp:navigation -->',
]
# PHP trim's default mask differs from ASCII whitespace trimming.
for label in ['\x00Trimmed\x00', '\fPreserved\f']:
    BLOCKS.append('<!-- wp:social-link ' + json.dumps({'service': 'feed', 'url': '#feed', 'label': label}) + ' /-->')
BLOCKS.append('<!-- wp:social-links --><ul class="wp-block-social-links"><!-- wp:social-link ' + json.dumps({'service': 'feed', 'url': '#feed', 'rel': '\fme\f'}) + ' /--></ul><!-- /wp:social-links -->')
PATHS = ['/', '/?p=5', '/?page_id=12', '/?cat=2', '/?s=Harness', '/?feed=rss2']

def main():
    count = 0
    with tempfile.TemporaryDirectory(prefix='navigation-probes-', dir=runner.LOCAL) as scratch:
        inputs = Path(scratch) / 'paths.json'
        # Independent requests avoid PHP static navigation names leaking between probes.
        for block in BLOCKS:
            for path in PATHS:
                inputs.write_text(json.dumps([path]))
                expected = json.loads(runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/theme-blocks-check.php'), str(inputs), block))
                actual = json.loads(subprocess.check_output([str(runner.BINARY), 'query-check', '--block', block, '--config', str(runner.target_config()), str(inputs)], text=True))
                if expected != actual:
                    print(block, path)
                    print('\n'.join(difflib.unified_diff(json.dumps(expected, indent=2, ensure_ascii=False).splitlines(), json.dumps(actual, indent=2, ensure_ascii=False).splitlines(), fromfile='reference', tofile='wprs'))[:12000])
                    return 1
                count += 1
    print(f'Navigation/social-item probes: {count}/{count} pass (exact markup, styles and generated CSS)')
    return 0

if __name__ == '__main__':
    raise SystemExit(main())
