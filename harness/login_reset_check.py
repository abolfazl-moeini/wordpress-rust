"""Password reset (wp-login.php?action=rp / resetpass): the reset-key cookie
and redirect, check_password_reset_key, the reset form and reset_password,
compared PHP-vs-Rust response by response and as full database state.

Each program gets a fresh reset key from get_password_reset_key() on the
reference, transferred to the target, and is restored afterwards. Two values
are random by design and are proven before alignment, never masked blindly:
the form's data-pw suggestion (wp_generate_password(16): exactly 16
characters from its alphabet on each side) and the new salted user_pass
hash (wp_check_password of the submitted password must hold on both sides,
and the hashes must differ). All mutation is restricted to the named
disposable fixture databases.
"""
import html
import json
import os
import re
import shutil
import subprocess
import threading
import time
from urllib.parse import quote, urlencode

import instance
import fixed_clock
from compare import differences, normalized

SUITE = 'login:password-reset'
PASSWORD_CHARS = set('abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*()')
DATA_PW = re.compile(r'data-pw="([^"]*)"')


def addslashes(text):
    return text.replace('\\', '\\\\').replace("'", "\\'").replace('"', '\\"').replace('\0', '\\0')


def programs():
    rp = {'method': 'GET', 'path': '/wp-login.php?action=rp&key={key}&login={login}'}
    form = {'method': 'GET', 'path': '/wp-login.php?action=rp'}

    def submit(pass1, pass2=None, rp_key='{key}', **extra):
        body = {'pass1': pass1, 'pass2': pass1 if pass2 is None else pass2, 'rp_key': rp_key,
                'wp-submit': 'Save Password', **extra}
        return {'method': 'POST', 'path': '/wp-login.php?action=resetpass', 'form': body}

    secret = 'Correct-Horse-7-Battery'
    tricky = 'pa\'ss"wo\\rd é'
    return [
        ('reset', 'fresh', [rp, form, submit(secret)], secret),
        ('reset-slashed-password', 'fresh', [rp, form, submit(tricky)], tricky),
        ('reset-weak-checkbox', 'fresh', [rp, submit(secret, pw_weak='on')], secret),
        ('mismatch', 'fresh', [rp, form, submit(secret, 'Other-Password-9')], None),
        ('spaces-only', 'fresh', [rp, submit('   ', '   ')], None),
        ('empty-password', 'fresh', [rp, submit('', '')], None),
        ('wrong-rp-key', 'fresh', [rp, submit(secret, rp_key='0123456789abcdef')], None),
        ('bad-key', 'fresh', [{'method': 'GET', 'path': '/wp-login.php?action=rp&key=notTheKey&login={login}'}, form], None),
        ('unknown-login', 'fresh', [{'method': 'GET', 'path': '/wp-login.php?action=rp&key={key}&login=nobody'}, form], None),
        ('expired-key', 'expired', [rp, form], None),
        ('key-without-expiration', 'no-expiration', [rp, form], None),
        ('no-stored-key', 'none', [rp, form], None),
        ('no-cookie', 'fresh', [form], None),
        ('resetpass-without-cookie', 'fresh', [submit(secret)], None),
        ('key-in-query-only', 'fresh', [{'method': 'GET', 'path': '/wp-login.php?key={key}&login={login}'}, form], None),
    ]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'reset-fixture-checkpoint.json'
    program_checkpoint = local / 'reset-program-checkpoint.json'
    payload = local / 'reset-contract-private.json'
    state = local / 'reset-state-check.json'
    php = root / 'harness/php/login-reset-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    snapshot_php = root / 'harness/php/snapshot.php'

    def chain(*steps):
        """Run several harness scripts in one WP-CLI process (chain.php)."""
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))

    def checked(mode):
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Reset fixture transfer differs (' + current[0] + ')')
        return result

    def snapshot(mode):
        native.wp('eval-file', str(snapshot_php), mode, str(state))
        return checked(mode)

    def prepare_program_checkpoint():
        # Every program starts from the fixture state (each restores it), so
        # its checkpoint is a private copy of the one saved at setup:
        # rest-write-state.php deletes the checkpoint it restores.
        program_checkpoint.unlink(missing_ok=True)
        fd = os.open(program_checkpoint, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'wb') as output, pristine.open('rb') as source:
            shutil.copyfileobj(source, output)

    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    results = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({}, output)
        with (local / 'reset-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Reset target exited; inspect reset-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Reset target did not become ready')
            for name, activation, steps, password in programs():
                current[0] = name
                for attempt in range(3):
                    prepare_program_checkpoint()
                    try:
                        payload.write_text(json.dumps({'case': {'activation': activation,
                                                                'password': addslashes(password or '')}}))
                        chain([php, 'before', payload], [snapshot_php, 'transfer', state])
                        data = json.loads(payload.read_text())
                        checked('transfer')
                        errors, stable = run_program(steps, data, fetch, base)
                        if stable:
                            steps_after = [[php, 'canonicalize', payload]] if password is not None else []
                            steps_after += [[snapshot_php, 'compare', state],
                                            [checkpoint_php, 'restore', program_checkpoint]]
                            chain(*steps_after)
                            if password is not None:
                                verified = json.loads(payload.read_text())['verified']
                                if not all(verified.values()):
                                    errors.append({'field': 'password-hash', 'verified': verified})
                            after = checked('compare')
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences']})
                    finally:
                        # The restore deletes the checkpoint it applied; a
                        # chain that stopped before it leaves it in place.
                        if program_checkpoint.exists():
                            native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
                    if stable:
                        break
                else:
                    errors = [{'field': 'timing', 'diff': 'requests straddled a second boundary three times'}]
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
            native.wp('eval-file', checkpoint_php, 'restore', str(pristine))
            current[0] = 'restore'
            snapshot('transfer')
        finally:
            payload.unlink(missing_ok=True)
            program_checkpoint.unlink(missing_ok=True)
    return [{'id': SUITE, 'kind': 'login', 'passed': all(row['passed'] for row in results),
             'programs': len(results), 'differences': [row for row in results if not row['passed']]}]


def proven_password_suggestion(response, errors, index, side):
    """Validate the data-pw suggestion and replace just that attribute value."""
    found = DATA_PW.findall(response['body'])
    for value in found:
        text = html.unescape(value)
        if len(text) != 16 or set(text) - PASSWORD_CHARS:
            errors.append({'step': index, 'field': 'data-pw', 'side': side})
    return {**response, 'body': DATA_PW.sub('data-pw="validated-suggestion"', response['body'])}


def run_program(steps, data, fetch, base):
    origins = {'reference': instance.reference_base(), 'wprs': base}
    jars = {side: {} for side in origins}
    errors = []
    for index, step in enumerate(steps):
        path = step['path'].replace('{key}', quote(data['key'], safe='')).replace('{login}', quote(data['login'], safe=''))
        body = None
        headers = {side: {} for side in origins}
        if step['method'] == 'POST':
            form = {k: v.replace('{key}', data['key']) for k, v in step['form'].items()}
            body = urlencode(form).encode()
            for side in origins:
                headers[side]['Content-Type'] = 'application/x-www-form-urlencoded'
        for side in origins:
            cookies = {'wordpress_test_cookie': 'WP%20Cookie%20check', **jars[side]}
            headers[side]['Cookie'] = '; '.join(f'{k}={v}' for k, v in cookies.items())
        fixed_clock.step(distinct=step['method'] != 'GET')
        started = time.time()
        responses = {}

        def send(side):
            responses[side] = fetch(origins[side], path, headers[side], step['method'], body)
        threads = [threading.Thread(target=send, args=(side,)) for side in origins]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        if not fixed_clock.active() and int(time.time()) != int(started):
            return errors, False
        for side in origins:
            if side not in responses:
                raise RuntimeError('Reset request failed')
            for key, value in responses[side]['headers']:
                if key.lower() == 'set-cookie':
                    cookie, _, cookie_value = value.split(';', 1)[0].partition('=')
                    if cookie == 'wordpress_test_cookie':
                        continue
                    if 'Max-Age=0' in value:
                        jars[side].pop(cookie, None)
                    else:
                        jars[side][cookie] = cookie_value
        compared = [normalized(proven_password_suggestion(responses[side], errors, index, side))
                    for side in ('reference', 'wprs')]
        errors.extend({'step': index, **d} for d in differences(*compared))
    return errors, True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
