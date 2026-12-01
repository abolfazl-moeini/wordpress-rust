"""Real login POSTs, signed-cookie proofs and persistent-session replay.
All mutation is restricted to the named disposable fixture databases; the
existing private checkpoint and full snapshot restore run in finally.
"""
from html import unescape
import json
import os
import re
import secrets
import subprocess
import time
from urllib.parse import unquote, urlencode, urlsplit

from admin_terms_check import send
import fixed_clock
import instance
from compare import differences, normalized


LOGOUT_PROGRAMS = {'editor-session', 'subscriber-remember', 'administrator-session'}


def privacy_settings_logout(fetch, base, cookie):
    """Save the published Sample Page and follow the browser's logout redirect."""
    settings = '/wp-admin/options-privacy.php'
    headers = {'Cookie': cookie}
    page = fetch(instance.reference_base(), settings, headers)['body']
    nonce = re.search(r'value="set-privacy-page" />\s*<.*?name="_wpnonce" value="([a-f0-9]+)"', page, re.S)
    logout = re.search(r"""href=['"][^'"]*(/wp-login\.php\?action=logout&_wpnonce=[a-f0-9]+)['"]""", unescape(page))
    errors, stable = send(
        fetch, base, settings, {**headers, 'Content-Type': 'application/x-www-form-urlencoded'}, 'POST',
        urlencode({'action': 'set-privacy-page', 'page_for_privacy_policy': '2',
                   '_wpnonce': nonce.group(1), '_wp_http_referer': settings, 'submit': 'Use This Page'}).encode())
    problems = ['privacy-save-' + error['field'] for error in errors]
    if not stable:
        problems.append('privacy save crossed a second boundary')
    origin_pairs = [('reference', instance.reference_base()), ('wprs', base)]
    responses = {side: fetch(origin, logout.group(1), headers)
                 for side, origin in origin_pairs}
    problems.extend('privacy-logout-' + error['field']
                    for error in differences(*(normalized(responses[side]) for side, _ in origin_pairs)))
    pages = {}
    for side, origin in origin_pairs:
        if responses[side]['status'] != 302:
            problems.append('privacy logout did not redirect')
            return problems
        location = next(value for key, value in responses[side]['headers'] if key.lower() == 'location')
        url = urlsplit(location)
        pages[side] = fetch(origin, url.path + '?' + url.query)
    if 'class="privacy-policy-link"' not in pages['reference']['body']:
        problems.append('the saved policy link did not appear in PHP')
    problems.extend('privacy-login-form-' + error['field']
                    for error in differences(*(normalized(pages[side]) for side, _ in origin_pairs)))
    return problems


def cases(native, root, local, binary, config, selected, fetch):
    suite = 'login:password-sign-on'
    if selected is not None and selected != suite:
        return []
    port = instance.ports()[1]
    native.available(port)
    checkpoint = local / 'login-fixture-checkpoint.json'
    payload = local / 'login-contract-private.json'
    state = local / 'login-state-check.json'
    php = root / 'harness/php/login-post-check.php'
    admin_payload = local / 'login-privacy-admin-private.json'
    base = f'http://127.0.0.1:{port}'
    def write(data):
        payload.write_text(json.dumps(data))
    def oracle(mode):
        native.wp('eval-file', str(php), mode, str(payload))
    current_program = "setup"
    def snapshot(mode):
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), mode, str(state))
        result = json.loads(state.read_text())
        if not result['passed']:
            raise RuntimeError('Login fixture state differs (' + current_program + '): ' + ','.join(row['kind'] + ':' + row.get('table', '') for row in result['differences']))
    native.wp('eval-file', str(root / 'harness/php/rest-write-state.php'), 'save', str(checkpoint))
    results = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({'password': secrets.token_urlsafe(24)}, output)
        oracle('setup')
        data = json.loads(payload.read_text())
        users = data['users']
        password = data['password']
        invalid = [
            ('empty-body', {}, False),
            ('empty-fields', {'log': '', 'pwd': ''}, False),
            ('empty-user', {'log': '', 'pwd': 'wrong'}, False),
            ('empty-password', {'log': users['editor']['login'], 'pwd': '', 'rememberme': 'forever'}, False),
            ('unknown-user', {'log': 'wprs_nonexistent_login_827', 'pwd': 'wrong'}, False),
            ('unknown-email', {'log': 'missing-login@example.test', 'pwd': 'wrong'}, False),
            ('wrong-password', {'log': users['editor']['login'], 'pwd': 'wrong'}, False),
            ('wrong-email-password', {'log': users['editor']['email'], 'pwd': 'wrong'}, False),
            ('missing-test-cookie', {'log': users['editor']['login'], 'pwd': 'wrong', 'testcookie': '1'}, False),
        ]
        programs = [(name, 'editor', body, success, False) for name, body, success in invalid]
        for role in ('administrator', 'editor', 'subscriber'):
            for remember in [False, True]:
                body = {'log': users[role]['login'], 'pwd': password, 'testcookie': '1'}
                if remember:
                    body['rememberme'] = 'forever'
                programs.append((role + ('-remember' if remember else '-session'), role, body, True, False))
        programs.extend([
            ('valid-no-test-cookie', 'editor', {'log': users['editor']['login'], 'pwd': password, 'testcookie': '1'}, True, False),
            ('email-login', 'editor', {'log': users['editor']['email'], 'pwd': password, 'testcookie': '1'}, True, False),
            ('trimmed-login', 'editor', {'log': '  ' + users['editor']['login'] + '  ', 'pwd': '  ' + password + '\n', 'testcookie': '1'}, True, False),
            ('external-redirect', 'editor', {'log': users['editor']['login'], 'pwd': password, 'redirect_to': 'https://untrusted.example/after', 'testcookie': '1'}, True, False),
            ('relative-redirect', 'editor', {'log': users['editor']['login'], 'pwd': password, 'redirect_to': '/?p=5', 'testcookie': '1'}, True, False),
            ('admin-email-confirmation', 'administrator', {'log': users['administrator']['login'], 'pwd': password, 'testcookie': '1'}, True, True),
            # A login POST carrying stale auth cookies authenticates by its
            # credentials alone (wp_authenticate_cookie needs both empty).
            ('logged-in-again', 'editor', {'log': users['editor']['login'], 'pwd': password, 'testcookie': '1'}, True, False),
            ('logged-in-wrong-password', 'editor', {'log': users['editor']['login'], 'pwd': 'wrong', 'testcookie': '1'}, False, False),
            ('privacy-policy', 'privacy_admin', {'log': users['privacy_admin']['login'], 'pwd': password, 'testcookie': '1'}, True, False),
        ])
        snapshot('transfer')
        with (local / 'login-post-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Login target exited; inspect login-post-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Login target did not become ready')
            for name, role, body, success, confirmation in programs:
                current_program = name
                data = json.loads(payload.read_text())
                data['case'] = {'id': users[role]['id'], 'remember': bool(body.get('rememberme')), 'confirm_email': confirmation}
                write(data)
                oracle('before')
                if name == 'privacy-policy':
                    native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
                snapshot('transfer')
                errors = []
                if name == 'privacy-policy':
                    cookie = json.loads(admin_payload.read_text())['users']['administrator']['cookie']
                    try:
                        errors.extend(privacy_settings_logout(fetch, base, cookie))
                    finally:
                        fixed_clock.release()
                    snapshot('compare')
                data = json.loads(payload.read_text())
                data['start'] = int(time.time())
                headers = {'Content-Type': 'application/x-www-form-urlencoded'}
                if name not in {'missing-test-cookie', 'valid-no-test-cookie'}:
                    headers['Cookie'] = 'wordpress_test_cookie=WP%20Cookie%20check'
                if name.startswith('logged-in-'):
                    headers['Cookie'] += '; ' + data['stale_cookie']
                responses = {side: fetch(origin, '/wp-login.php', headers, 'POST', urlencode(body).encode())
                             for side, origin in [('reference', instance.reference_base()), ('wprs', base)]}
                data['end'] = int(time.time())
                data['responses'] = responses
                write(data)
                reference, actual = responses['reference'], responses['wprs']
                if success:
                    expected_status = 200 if name == 'valid-no-test-cookie' else 302
                    if reference['status'] != expected_status or actual['status'] != expected_status:
                        errors.append('successful login did not redirect')
                    else:
                        # PHP proves each random token's HMAC, cookie flags,
                        # expiration, hashed storage and retained old sessions.
                        oracle('validate')
                        data = json.loads(payload.read_text())
                        want, got = normalized(reference), normalized(actual)
                        # All cookie fields were independently proven above;
                        # align just those proven random/time-dependent values.
                        def proven_cookie_headers(values):
                            aligned = []
                            for value in values:
                                pair, separator, attrs = value.partition(';')
                                cookie_name = pair.split('=', 1)[0]
                                if cookie_name != 'wordpress_test_cookie':
                                    pair = cookie_name + '=validated-signed-payload'
                                    attrs = re.sub(r'expires=[^;]+', 'expires=validated-expiry', attrs)
                                    attrs = re.sub(r'Max-Age=[0-9]+', 'Max-Age=validated-max-age', attrs)
                                aligned.append(pair + separator + attrs)
                            return aligned
                        for observed in [want, got]:
                            observed['headers']['set-cookie'] = proven_cookie_headers(observed['headers']['set-cookie'])
                        errors.extend('response-' + d['field'] for d in differences(want, got))
                        for tamper in [False, True]:
                            replay = {}
                            for side, origin in [('reference', instance.reference_base()), ('wprs', base)]:
                                cookies = []
                                for key, value in responses[side]['headers']:
                                    if key.lower() == 'set-cookie':
                                        pair = value.split(';', 1)[0]
                                        if tamper and pair.startswith('wordpress_') and not pair.startswith('wordpress_test_cookie='):
                                            pair = pair[:-1] + ('0' if pair[-1] != '0' else '1')
                                        cookies.append(pair)
                                replay[side] = fetch(origin, '/?rest_route=/wp/v2/posts/5&context=edit',
                                                     {'Cookie': '; '.join(cookies), 'X-WP-Nonce': data['nonce'][side]})
                            normalized_replay = [normalized(replay[side]) for side in ['reference', 'wprs']]
                            for side, observed in zip(['reference', 'wprs'], normalized_replay):
                                nonce = observed['headers'].get('x-wp-nonce')
                                if nonce:
                                    if nonce != [data['nonce'][side]]:
                                        errors.append('REST nonce differs from PHP proof')
                                    observed['headers']['x-wp-nonce'] = ['validated-session-nonce']
                            errors.extend(('tampered-' if tamper else 'replay-') + d['field']
                                          for d in differences(*normalized_replay))
                            if tamper and replay['wprs']['status'] < 400:
                                errors.append('tampered cookies authenticated')
                            if not tamper and role != 'subscriber' and replay['wprs']['status'] != 200:
                                errors.append('new session was not accepted by REST')
                        if name in LOGOUT_PROGRAMS:
                            # wp_logout with the new session: destroys only that
                            # verifier on each side and clears every auth cookie.
                            time.sleep(1.05 - time.time() % 1)
                            logout = {}
                            for side, origin in [('reference', instance.reference_base()), ('wprs', base)]:
                                pairs = [value.split(';', 1)[0] for key, value in responses[side]['headers']
                                         if key.lower() == 'set-cookie']
                                logout[side] = fetch(origin, '/wp-login.php?action=logout&_wpnonce=' + data['logout_nonce'][side],
                                                     {'Cookie': '; '.join(pairs)})
                            if logout['reference']['status'] != 302 or logout['wprs']['status'] != 302:
                                errors.append('logout did not redirect')
                            errors.extend('logout-' + d['field']
                                          for d in differences(normalized(logout['reference']), normalized(logout['wprs'])))
                            oracle('logged-out')
                        # Align only the newly generated, proven session state,
                        # then compare every other database row and schema field.
                        oracle('canonicalize')
                else:
                    if reference['status'] != 200 or actual['status'] != 200:
                        errors.append('failed login did not render a form')
                    errors.extend('response-' + d['field'] for d in differences(normalized(reference), normalized(actual)))
                snapshot('compare')
                results.append({'id': name, 'passed': not errors, 'errors': errors})
    finally:
        if server is not None:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
        try:
            native.wp('eval-file', str(root / 'harness/php/rest-write-state.php'), 'restore', str(checkpoint))
            snapshot('transfer')
        finally:
            payload.unlink(missing_ok=True)
            admin_payload.unlink(missing_ok=True)
    return [{'id': suite, 'kind': 'login', 'passed': all(row['passed'] for row in results),
             'programs': len(results), 'differences': [row for row in results if not row['passed']]}]
