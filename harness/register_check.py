"""User registration (wp-login.php?action=register with users_can_register
on): the Register links on the login screens, the Registration Form,
register_new_user's errors and success, and wp_new_user_notification's two
emails, compared PHP-vs-Rust response by response, message by message
(harness/mail_capture.py) and as full database state.

Each program turns users_can_register on in the reference, transfers the
fixture and restores its own checkpoint. A successful registration stores
two random values, proven before alignment (harness/php/register-check.php):
the emailed reset key (verified against each side's user_activation_key, in
the same second) and the never-shown password's hash (shape and
distinctness only). The target row is then aligned to the reference and the
target's key replaced by the reference's in its message. All mutation is
restricted to the named disposable fixture databases.
"""
import json
import os
import re
import shutil
import subprocess
import threading
import time
from urllib.parse import urlencode

import instance
import fixed_clock
import mail_capture
from compare import differences, normalized

SUITE = 'login:register'
KEY = re.compile(rb'[?&]key=([A-Za-z0-9]{20})&action=rp')
REGISTER = '/wp-login.php?action=register'


def form(user_login, user_email, redirect_to=None):
    fields = {'user_login': user_login, 'user_email': user_email}
    if redirect_to is not None:
        fields['redirect_to'] = redirect_to
    fields['wp-submit'] = 'Register'
    return {'method': 'POST', 'path': REGISTER, 'form': fields}


def get(path):
    return {'method': 'GET', 'path': path}


# (name, steps, login whose registration is proven or None, mails per step)
PROGRAMS = [
    ('login-screen-link', [get('/wp-login.php')], None, [0]),
    ('lostpassword-link', [get('/wp-login.php?action=lostpassword')], None, [0]),
    ('form', [get(REGISTER)], None, [0]),
    ('form-redirect-to', [get(REGISTER + '&redirect_to=%2Fafter-register')], None, [0]),
    ('success', [form('wprs_newcomer', 'newcomer@example.test'),
                 get('/wp-login.php?checkemail=registered')], 'wprs_newcomer', [2, 0]),
    ('success-redirect-to', [form('wprs_redirected', 'redirected@example.test', '/after-register')],
     'wprs_redirected', [2]),
    # sanitize_user() trims, so validate_username() rejects the padded login.
    ('padded-username', [form('  wprs_padded  ', 'padded@example.test')], None, [0]),
    ('empty-fields', [form('', '')], None, [0]),
    ('invalid-username', [form('wprs<bad>', 'bad@example.test')], None, [0]),
    ('existing-username', [form('wprs_author', 'fresh@example.test')], None, [0]),
    ('existing-email', [form('wprs_fresh', 'wprs_author@example.test')], None, [0]),
    ('invalid-email', [form('wprs_fresh', 'not-an-email')], None, [0]),
]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'register-fixture-checkpoint.json'
    program_checkpoint = local / 'register-program-checkpoint.json'
    payload = local / 'register-contract-private.json'
    state = local / 'register-state-check.json'
    php = root / 'harness/php/register-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def oracle(mode, data):
        payload.write_text(json.dumps(data))
        native.wp('eval-file', str(php), mode, str(payload))
        result = json.loads(payload.read_text())
        return result.get('verified') if isinstance(result, dict) else None

    snapshot_php = root / 'harness/php/snapshot.php'

    def chain(*steps):
        """Run several harness scripts in one WP-CLI process (chain.php)."""
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))

    def checked(mode):
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Registration fixture transfer differs (' + current[0] + ')')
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

    for stale in (payload, program_checkpoint):
        stale.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    results = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({}, output)
        with (local / 'register-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Registration target exited; inspect register-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Registration target did not become ready')
            for name, steps, login, mails in PROGRAMS:
                current[0] = name
                for _attempt in range(3):
                    prepare_program_checkpoint()
                    try:
                        payload.write_text(json.dumps({}))
                        chain([php, 'enable', payload], [snapshot_php, 'transfer', state])
                        checked('transfer')
                        errors, stable = run_program(steps, login, mails, oracle, fetch, base)
                        if stable:
                            chain([snapshot_php, 'compare', state], [checkpoint_php, 'restore', program_checkpoint])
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


def emailed_key(path):
    for entry in mail_capture.read(path):
        found = KEY.search(entry['message'])
        if found:
            return found.group(1).decode()
    return None


def run_program(steps, login, mails, oracle, fetch, base):
    origins = {'reference': instance.reference_base(), 'wprs': base}
    errors = []
    for index, step in enumerate(steps):
        mail_capture.reset()
        headers = {'Cookie': 'wordpress_test_cookie=WP%20Cookie%20check'}
        body = None
        if step['method'] == 'POST':
            body = urlencode(step['form']).encode()
            headers['Content-Type'] = 'application/x-www-form-urlencoded'
        fixed_clock.step(distinct=step['method'] != 'GET')
        started = time.time()
        responses = {}

        def send(side):
            responses[side] = fetch(origins[side], step['path'], dict(headers), step['method'], body)
        threads = [threading.Thread(target=send, args=(side,)) for side in origins]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        if not fixed_clock.active() and int(time.time()) != int(started):
            return errors, False
        for side in origins:
            if side not in responses:
                raise RuntimeError('Registration request failed')
        keys = {}
        if login is not None and mails[index]:
            keys = {'reference': emailed_key(mail_capture.REFERENCE), 'wprs': emailed_key(mail_capture.TARGET)}
            if None in keys.values():
                errors.append({'step': index, 'field': 'reset-key', 'diff': 'no set-password link in captured mail',
                               'found': {s: k is not None for s, k in keys.items()}})
                keys = {}
            else:
                verified = oracle('prove', {'login': login, 'keys': keys})
                if not all(verified.values()):
                    errors.append({'step': index, 'field': 'registration-proof', 'verified': verified})

        def substitute(side, entry, _errors):
            if side == 'wprs' and keys:
                entry = {**entry, 'message': entry['message'].replace(keys['wprs'].encode(), keys['reference'].encode())}
            return entry
        errors.extend({'step': index, **d} for d in mail_capture.compare(substitute))
        if mail_capture.count() != mails[index]:
            errors.append({'step': index, 'field': 'mail-count', 'expected': mails[index],
                           'reference': mail_capture.count()})
        errors.extend({'step': index, **d}
                      for d in differences(normalized(responses['reference']), normalized(responses['wprs'])))
    return errors, True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
