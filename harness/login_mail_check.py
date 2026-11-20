"""Lost-password and password-change mail (wp-login.php?action=lostpassword
POST, retrieve_password, the emailed reset link, reset_password and
wp_password_change_notification), compared PHP-vs-Rust response by
response, message by message (harness/mail_capture.py) and as full
database state.

Two values are random by design and are proven before alignment, never
masked blindly:
- the emailed reset key (wp_generate_password(20, false)): each side's key
  must be 20 letters/digits, verify against that side's stored
  user_activation_key (wp_verify_fast_hash) with the same timestamp, and the
  two keys must differ. Then the target's user_activation_key is set to the
  reference's, the target's key is replaced by the reference's in its
  message, and each side follows its own emailed link;
- the new salted user_pass hash, as in login:password-reset.
All mutation is restricted to the named disposable fixture databases.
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
import mail_capture
from compare import differences, normalized

SUITE = 'login:password-mail'
PASSWORD_CHARS = set('abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*()')
DATA_PW = re.compile(r'data-pw="([^"]*)"')
KEY = re.compile(rb'[?&]key=([A-Za-z0-9]{20})&action=rp')


def programs():
    lost = '/wp-login.php?action=lostpassword'

    def request(user_login, redirect_to=''):
        return {'method': 'POST', 'path': lost, 'form': {'user_login': user_login, 'redirect_to': redirect_to,
                                                          'wp-submit': 'Get New Password'}, 'key': True}

    follow = [{'method': 'GET', 'path': '/wp-login.php?login={login}&key={key}&action=rp&wp_lang=en_US'},
              {'method': 'GET', 'path': '/wp-login.php?action=rp&wp_lang=en_US'}]
    secret = 'Correct-Horse-7-Battery'
    reset = {'method': 'POST', 'path': '/wp-login.php?action=resetpass',
             'form': {'pass1': secret, 'pass2': secret, 'rp_key': '{key}', 'wp-submit': 'Save Password'}}
    return [
        # (name, login whose rows are proven, steps, new password or None)
        ('by-login', 'wprs_subscriber', [request('wprs_subscriber')], None),
        ('by-email', 'wprs_author', [request('wprs_author@example.test')], None),
        ('by-email-uppercase', 'wprs_editor', [request('  WPRS_EDITOR@EXAMPLE.TEST ')], None),
        ('redirect-to', 'wprs_contributor', [request('wprs_contributor', '/custom-after')], None),
        ('administrator', 'wprs_admin', [request('wprs_admin')], None),
        ('reset-notifies-admin', 'wprs_subscriber', [request('wprs_subscriber'), *follow, reset], secret),
        ('reset-administrator', 'wprs_admin', [request('wprs_admin'), *follow, reset], secret),
        ('checkemail-page', 'wprs_author', [request('wprs_author'),
                                            {'method': 'GET', 'path': '/wp-login.php?checkemail=confirm'}], None),
    ]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'mail-fixture-checkpoint.json'
    program_checkpoint = local / 'mail-program-checkpoint.json'
    payload = local / 'mail-contract-private.json'
    state = local / 'mail-state-check.json'
    php = root / 'harness/php/login-mail-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def oracle(mode, data):
        payload.write_text(json.dumps(data))
        native.wp('eval-file', str(php), mode, str(payload))
        return json.loads(payload.read_text())['verified']

    snapshot_php = root / 'harness/php/snapshot.php'

    def chain(*steps):
        """Run several harness scripts in one WP-CLI process (chain.php)."""
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))

    def checked(mode):
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Mail fixture transfer differs (' + current[0] + ')')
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
        with (local / 'mail-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Mail target exited; inspect mail-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Mail target did not become ready')
            for name, login, steps, password in programs():
                current[0] = name
                for attempt in range(3):
                    prepare_program_checkpoint()
                    try:
                        snapshot('transfer')
                        errors, stable = run_program(steps, login, oracle, fetch, base)
                        if stable:
                            steps_after = []
                            if password is not None:
                                payload.write_text(json.dumps({'login': login, 'password': password}))
                                steps_after.append([php, 'canonicalize', payload])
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
            mail_capture.reset()
    return [{'id': SUITE, 'kind': 'login', 'passed': all(row['passed'] for row in results),
             'programs': len(results), 'differences': [row for row in results if not row['passed']]}]


def proven_password_suggestion(response, errors, index, side):
    """Validate the data-pw suggestion and replace just that attribute value."""
    for value in DATA_PW.findall(response['body']):
        text = html.unescape(value)
        if len(text) != 16 or set(text) - PASSWORD_CHARS:
            errors.append({'step': index, 'field': 'data-pw', 'side': side})
    return {**response, 'body': DATA_PW.sub('data-pw="validated-suggestion"', response['body'])}


def emailed_key(side):
    path = mail_capture.REFERENCE if side == 'reference' else mail_capture.TARGET
    for entry in mail_capture.read(path):
        found = KEY.search(entry['message'])
        if found:
            return found.group(1).decode()
    return None


def run_program(steps, login, oracle, fetch, base):
    origins = {'reference': instance.reference_base(), 'wprs': base}
    jars = {side: {} for side in origins}
    keys = {side: None for side in origins}
    errors = []
    for index, step in enumerate(steps):
        mail_capture.reset()
        body = {}
        paths = {}
        headers = {side: {} for side in origins}
        for side in origins:
            key = keys[side] or ''
            paths[side] = step['path'].replace('{key}', quote(key, safe='')).replace('{login}', quote(login, safe=''))
            if step['method'] == 'POST':
                form = {k: v.replace('{key}', key) for k, v in step['form'].items()}
                body[side] = urlencode(form).encode()
                headers[side]['Content-Type'] = 'application/x-www-form-urlencoded'
            cookies = {'wordpress_test_cookie': 'WP%20Cookie%20check', **jars[side]}
            headers[side]['Cookie'] = '; '.join(f'{k}={v}' for k, v in cookies.items())
        fixed_clock.step(distinct=step['method'] != 'GET')
        started = time.time()
        responses = {}

        def send(side):
            responses[side] = fetch(origins[side], paths[side], headers[side], step['method'], body.get(side))
        threads = [threading.Thread(target=send, args=(side,)) for side in origins]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        if not fixed_clock.active() and int(time.time()) != int(started):
            return errors, False
        for side in origins:
            if side not in responses:
                raise RuntimeError('Mail program request failed')
            for name, value in responses[side]['headers']:
                if name.lower() == 'set-cookie':
                    cookie, _, cookie_value = value.split(';', 1)[0].partition('=')
                    if cookie == 'wordpress_test_cookie':
                        continue
                    if 'Max-Age=0' in value:
                        jars[side].pop(cookie, None)
                    else:
                        jars[side][cookie] = cookie_value
        known = {side: None for side in origins}
        if step.get('key'):
            found = {side: emailed_key(side) for side in origins}
            if None in found.values():
                errors.append({'step': index, 'field': 'reset-key', 'diff': 'no reset link in captured mail',
                               'found': {s: k is not None for s, k in found.items()}})
            else:
                verified = oracle('prove', {'login': login, 'keys': found})
                if not all(verified.values()):
                    errors.append({'step': index, 'field': 'reset-key', 'verified': verified})
                known = dict(found)
                # The target now stores the reference's key, so both sides
                # follow the reference's emailed link from here on.
                keys = {side: found['reference'] for side in origins}

        def substitute(side, entry, _errors):
            if side == 'wprs' and known['wprs'] and known['reference']:
                entry = {**entry, 'message': entry['message'].replace(known['wprs'].encode(), known['reference'].encode())}
            return entry
        errors.extend({'step': index, **d} for d in mail_capture.compare(substitute))
        compared = []
        for side in ('reference', 'wprs'):
            response = proven_password_suggestion(responses[side], errors, index, side)
            if side == 'wprs' and known['wprs'] and known['reference']:
                # The proven key also appears in the reset form and the
                # wp-resetpass cookie.
                response = {**response, 'body': response['body'].replace(known['wprs'], known['reference']),
                            'headers': [(n, v.replace(known['wprs'], known['reference']))
                                        for n, v in response['headers']]}
            compared.append(normalized(response))
        errors.extend({'step': index, **d} for d in differences(*compared))
    return errors, True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
