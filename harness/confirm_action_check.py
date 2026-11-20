"""Personal data request confirmation (wp-login.php?action=confirmaction):
the wp_die errors, wp_validate_user_request_key, the request's status change
and confirmed timestamp, the "Action Confirmed" email to the administrator
and the confirmation page, compared PHP-vs-Rust response by response,
message by message (harness/mail_capture.py) and as full database state.

Each program creates its request in the reference with core's
wp_create_user_request() and wp_generate_user_request_key()
(harness/php/confirm-action-check.php), transfers the fixture and restores
its own checkpoint, so both sides validate the same stored key. Requests are
sent to both servers in the same second (the confirmed timestamp and
post_modified are time()). All mutation is restricted to the named
disposable fixture databases.
"""
import json
import os
import shutil
import subprocess
import threading
import time
from urllib.parse import urlencode

import instance
import fixed_clock
import mail_capture
from compare import differences, normalized

SUITE = 'login:confirm-action'

# (program, query arguments with {id}/{key} placeholders, mails expected)
PROGRAMS = [
    ('missing-request-id', {'confirm_key': '{key}'}, 0),
    ('missing-key', {'request_id': '{id}'}, 0),
    ('export', {'request_id': '{id}', 'confirm_key': '{key}'}, 1),
    ('erase', {'request_id': '{id}', 'confirm_key': '{key}'}, 1),
    ('wrong-key', {'request_id': '{id}', 'confirm_key': 'not-the-key'}, 0),
    ('empty-key', {'request_id': '{id}', 'confirm_key': ''}, 0),
    ('expired-key', {'request_id': '{id}', 'confirm_key': '{key}'}, 0),
    ('already-confirmed', {'request_id': '{id}', 'confirm_key': '{key}'}, 0),
]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'confirm-fixture-checkpoint.json'
    program_checkpoint = local / 'confirm-program-checkpoint.json'
    payload = local / 'confirm-contract-private.json'
    state = local / 'confirm-state-check.json'
    php = root / 'harness/php/confirm-action-check.php'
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
            raise RuntimeError('Confirm-action fixture transfer differs (' + current[0] + ')')
        return result

    def snapshot(mode):
        native.wp('eval-file', str(snapshot_php), mode, str(state))
        return checked(mode)

    def prepare_program_checkpoint():
        # Every program starts from the same state (each restores it), so
        # its checkpoint is a private copy of the one saved once:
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
        with (local / 'confirm-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Confirm-action target exited; inspect confirm-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Confirm-action target did not become ready')
            for name, query, mails in PROGRAMS:
                current[0] = name
                errors, stable = [], False
                for _attempt in range(3):
                    prepare_program_checkpoint()
                    try:
                        payload.unlink(missing_ok=True)
                        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
                        with os.fdopen(fd, 'w') as output:
                            json.dump({'program': name}, output)
                        chain([php, 'before', payload], [snapshot_php, 'transfer', state])
                        data = json.loads(payload.read_text())
                        checked('transfer')
                        args = {k: v.replace('{id}', str(data['request_id'])).replace('{key}', data['key'])
                                for k, v in query.items()}
                        path = '/wp-login.php?' + urlencode({'action': 'confirmaction', **args})
                        errors, stable = send(fetch, base, path, mails)
                        if stable:
                            chain([snapshot_php, 'compare', state],
                                  [checkpoint_php, 'restore', program_checkpoint])
                            after = checked('compare')
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences']})
                    finally:
                        payload.unlink(missing_ok=True)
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


def send(fetch, base, path, mails):
    """GET the same path from both servers in the same second; returns
    (errors, stable)."""
    origins = {'reference': instance.reference_base(), 'wprs': base}
    headers = {'Cookie': 'wordpress_test_cookie=WP%20Cookie%20check'}
    mail_capture.reset()
    fixed_clock.step()
    started = int(time.time())
    responses = {}

    def run(side):
        responses[side] = fetch(origins[side], path, dict(headers), 'GET', None)
    threads = [threading.Thread(target=run, args=(side,)) for side in origins]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if not fixed_clock.active() and int(time.time()) != started:
        return [], False
    for side in origins:
        if side not in responses:
            raise RuntimeError('Confirm-action request failed')
    errors = list(mail_capture.compare())
    if mail_capture.count() != mails:
        errors.append({'field': 'mail-count', 'expected': mails, 'reference': mail_capture.count()})
    errors += differences(normalized(responses['reference']), normalized(responses['wprs']))
    return errors, True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
