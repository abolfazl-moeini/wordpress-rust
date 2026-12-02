#!/usr/bin/env python3
"""Read-only HTTP comparison for shipped assets and standalone load endpoints.
Run under harness/.local/with-lock; uses the existing reference and target config.
"""
import argparse
import instance
import hashlib
from email.utils import parsedate_to_datetime
import importlib.machinery
import importlib.util
import json
from pathlib import Path
import subprocess
import time
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[1]


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def fetch(base, path, method='GET', headers=None, follow=True):
    opener = urllib.request.build_opener() if follow else urllib.request.build_opener(NoRedirect)
    try:
        response = opener.open(urllib.request.Request(base + path, method=method, headers=headers or {}), timeout=30)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        return response.status, response.headers, response.read()


def check(config, port):
    loader = importlib.machinery.SourceFileLoader('asset_native', str(ROOT / 'harness/native'))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    native = importlib.util.module_from_spec(spec)
    loader.exec_module(native)
    native.available(port)
    expected_registry = json.loads(subprocess.check_output([native.PHP, str(ROOT / 'harness/php/asset-registry.php'),
                                                           str(ROOT / 'reference/wordpress')], text=True))
    assert expected_registry == json.loads((ROOT / 'crates/wprs-scripts/data/asset-registry.json').read_text())
    paths = ['/wp-admin/css/login.min.css?ver=7.1.4', '/wp-admin/images/wordpress-logo.svg',
             '/wp-includes/js/jquery/jquery.min.js?ver=3.7.1', '/wp-includes/js/dist/hooks.min.js',
             '/wp-includes/css/dashicons.min.css', '/wp-includes/fonts/dashicons.woff2',
             '/wp-includes/blocks/paragraph/block.json', '/wp-includes/blocks/paragraph/style.min.css',
             '/wp-includes/images/w-logo-blue.png', '/wp-includes/js/wp-emoji-release.min.js',
             '/wp-content/themes/twentytwentyfive/style.css',
             '/wp-content/themes/twentytwentyfive/assets/fonts/manrope/Manrope-VariableFont_wght.woff2']
    for endpoint, handles in [('scripts', 'jquery-core,jquery-migrate,utils,wp-hooks,wp-i18n'),
                              ('styles', 'dashicons,buttons,forms,l10n,login,wp-tooltip')]:
        prefix = '/wp-admin/load-' + endpoint + '.php'
        paths.extend([prefix + '?load=' + handles, prefix + '?load[1]=login&load[0]=dashicons,',
                      prefix + '?load=jquery,jquery-core,jquery-core,unknown', prefix + '?load=../../login',
                      prefix + '?load=unknown', prefix, prefix + '?load=' + handles + '&dir=rtl&c=1'])
    for kind in ["scripts", "styles"]:
        paths.extend("/wp-admin/load-" + kind + ".php?load=" + handle for handle in expected_registry[kind])
    failures = []
    comparisons = 0
    base = f'http://127.0.0.1:{port}'
    with (instance.DIR / 'assets-server.log').open('w') as log:
        server = subprocess.Popen([str(ROOT / 'target/debug/wprs'), 'serve', '--config', str(config),
                                   '--root', str(ROOT / 'assets'), '--listen', f'127.0.0.1:{port}'], cwd=ROOT, stdout=log, stderr=log)
        try:
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Asset target exited; inspect assets-server.log')
                try:
                    if fetch(base, '/__wprs/health')[0] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Asset target did not become ready')
            for path in paths:
                reference = fetch(instance.reference_base(), path)
                actual = fetch(base, path)
                comparisons += 1
                selected_headers = ['Content-Type'] + (['ETag', 'Cache-Control'] if '/load-' in path else [])
                if (reference[0] != actual[0] or reference[2] != actual[2]
                        or any(reference[1].get(name) != actual[1].get(name) for name in selected_headers)):
                    failures.append({'path': path, 'reference_status': reference[0], 'wprs_status': actual[0],
                                     'reference_sha256': hashlib.sha256(reference[2]).hexdigest(),
                                     'wprs_sha256': hashlib.sha256(actual[2]).hexdigest(),
                                     'headers': {name: [reference[1].get(name), actual[1].get(name)] for name in selected_headers}})
                if '/load-' in path:
                    expires = [parsedate_to_datetime(headers['Expires']).timestamp() for headers in [reference[1], actual[1]]]
                    if abs(expires[0] - expires[1]) > 5:
                        failures.append({'path': path, 'error': 'cache expiration differs'})
                head = fetch(base, path, method='HEAD')
                comparisons += 1
                if head[0] != actual[0] or head[2] or head[1].get('Content-Length') != str(len(actual[2])):
                    failures.append({'path': path, 'error': 'HEAD differs from GET metadata'})
                etag = actual[1].get('ETag')
                if etag:
                    for header in [etag, etag.replace('"', '\\"')]:
                        comparisons += 1
                        ref304 = fetch(instance.reference_base(), path, headers={'If-None-Match': header})
                        got304 = fetch(base, path, headers={'If-None-Match': header})
                        if ref304[0] != 304 or got304[0] != 304 or got304[2]:
                            failures.append({'path': path, 'error': 'conditional request differs'})
            for path in ['/wp-includes/js/%2e%2e/wprs-theme/Cargo.toml', '/wp-includes/js/private.php',
                         '/wp-includes/wprs-theme/src/lib.rs', '/wp-content/plugins/unknown/code.js',
                         '/wp-includes/js/missing.js', '/wp-content/themes/twentytwentyfive/theme.json']:
                comparisons += 1
                # Not served: an empty 404, or the canonical redirect the
                # reference gives a path that is not a file (docs/DEVIATIONS.md,
                # "Asset paths that are not files").
                if fetch(base, path, follow=False)[0] not in (301, 404):
                    failures.append({'path': path, 'error': 'private or missing asset was not refused'})
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
    result = {'comparisons': comparisons, 'passed': not failures, 'differences': failures,
              'registry': {'scripts': len(expected_registry['scripts']), 'styles': len(expected_registry['styles'])}}
    return result


def cases(config, selected):
    suite = 'assets:public'
    if selected is not None and selected != suite:
        return []
    return [{'id': suite, 'kind': 'assets', **check(config, instance.ports()[1] + 10000)}]


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--config', type=Path, required=True)
    parser.add_argument('--port', type=int, default=18080)
    args = parser.parse_args()
    result = check(args.config, args.port)
    print(json.dumps(result, indent=2))
    raise SystemExit(0 if result["passed"] else 1)
