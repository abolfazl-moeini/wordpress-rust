"""Anonymous admin-entry flow: redirect, reauth form and expired cookie attributes."""
from email.utils import parsedate_to_datetime
import subprocess
import time
from urllib.parse import urlsplit

import instance
from compare import differences, normalized


def cases(native, root, local, binary, config, selected, fetch):
    suite = 'admin:anonymous-entry'
    if selected is not None and selected != suite:
        return []
    # Per-instance port: 18081 for the main checkout, offset for worktrees.
    port = instance.ports()[1] + 10001
    native.available(port)
    base = f'http://127.0.0.1:{port}'
    paths = ['/wp-admin/', '/wp-admin/index.php', '/wp-admin/edit.php?post_type=page',
             '/wp-admin/post.php?post=5&action=edit', '/wp-admin/profile.php',
             '/wp-admin/options-general.php']
    results = []
    with (local / 'admin-server.log').open('w') as log:
        server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                   '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log)
        try:
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Admin test server exited; inspect admin-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Admin test server did not become ready')
            for path in paths:
                reference = fetch(instance.reference_base(), path)
                actual = fetch(base, path)
                results.append({'path': path, 'differences': differences(normalized(reference), normalized(actual))})
                if reference['status'] != 302:
                    raise RuntimeError('Reference admin redirect was not 302')
                location = next(value for name, value in reference['headers'] if name.lower() == 'location')
                parts = urlsplit(location)
                follow = parts.path + ('?' + parts.query if parts.query else '')
                reference = fetch(instance.reference_base(), follow)
                actual = fetch(base, follow)
                # Cookie names, values, flags, paths and ordering must match.
                # Compare the live clock expression (time()-YEAR_IN_SECONDS)
                # within five seconds, then align only that validated timestamp.
                expected_cookies = [v for k, v in reference['headers'] if k.lower() == 'set-cookie']
                actual_cookies = [v for k, v in actual['headers'] if k.lower() == 'set-cookie']
                adjusted = iter(actual_cookies)
                cookie_failures = []
                aligned_headers = []
                for name, value in reference['headers']:
                    if name.lower() != 'set-cookie':
                        aligned_headers.append((name, value))
                        continue
                    got = next(adjusted, '')
                    if '; expires=' in value and '; expires=' in got:
                        expiry = value.split('; expires=', 1)[1].split(';', 1)[0]
                        got_expiry = got.split('; expires=', 1)[1].split(';', 1)[0]
                        if abs((parsedate_to_datetime(expiry) - parsedate_to_datetime(got_expiry)).total_seconds()) > 5:
                            cookie_failures.append('cookie expiry is outside the clock bound')
                        else:
                            value = value.replace('; expires=' + expiry + ';', '; expires=' + got_expiry + ';', 1)
                    aligned_headers.append((name, value))
                if len(expected_cookies) != 18 or len(actual_cookies) != 18:
                    cookie_failures.append('expected one test cookie and 17 expired cookies')
                reference['headers'] = aligned_headers
                diffs = differences(normalized(reference), normalized(actual))
                results.append({'path': follow, 'differences': diffs, 'cookie_failures': cookie_failures})
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
    failed = [row for row in results if row['differences'] or row.get('cookie_failures')]
    return [{'id': suite, 'kind': 'admin', 'passed': not failed, 'programs': len(results), 'differences': failed}]
