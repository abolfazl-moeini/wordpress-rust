"""Tools > Export Personal Data (wp-admin/export-personal-data.php): the
requests list and the Add Data Export Request form, whose POST creates a
user_request and, with the confirmation box checked, sends
wp_send_user_request()'s email. Compared PHP-vs-Rust response by response,
message by message (harness/mail_capture.py) and as full database state.

Each program creates the requests it needs in the reference with core's
wp_create_user_request() (harness/php/confirm-action-check.php
setup-requests), transfers the fixture and restores its own checkpoint.
The emailed confirmation key is random: each side's key is proven against
that side's stored post_password hash before the target's is aligned
(prove-request), and the target's key is replaced by the reference's in its
message. Requests go to both servers in the same second. All mutation is
restricted to the named disposable fixture databases.
"""
import json
import os
import re
import subprocess
import threading
import time
from urllib.parse import urlencode

import instance
import mail_capture
from compare import differences, normalized

SUITE = 'admin:privacy-requests'
SCREEN = '/wp-admin/export-personal-data.php'
CONFIRM = re.compile(rb'request_id=(\d+)&confirm_key=([A-Za-z0-9]{20})')


def add(who, confirm=True):
    form = [('username_or_email_for_privacy_request', who)]
    if confirm:
        form.append(('send_confirmation_email', '1'))
    return form + [('submit', 'Send Request'), ('_wpnonce', '{nonce}'),
                   ('_wp_http_referer', SCREEN), ('action', 'add_export_personal_data_request'),
                   ('type_of_action', 'export_personal_data')]


# (program, role, existing requests [(email, status)], POST form or None, mails)
PROGRAMS = [
    ('screen-empty', 'administrator', [], None, 0),
    ('screen-editor', 'editor', [], None, 0),
    ('screen-requests', 'administrator',
     [('pending@example.test', 'pending'), ('confirmed@example.test', 'confirmed')], None, 0),
    ('add-email', 'administrator', [], add('wprs-requester@example.test'), 1),
    ('add-login', 'administrator', [], add('wprs_author'), 1),
    ('add-confirmed', 'administrator', [], add('wprs-confirmed@example.test', confirm=False), 0),
    ('add-unknown', 'administrator', [], add('nobody-here'), 0),
    ('add-duplicate', 'administrator', [('wprs-requester@example.test', 'pending')],
     add('wprs-requester@example.test'), 0),
]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'privacy-fixture-checkpoint.json'
    program_checkpoint = local / 'privacy-program-checkpoint.json'
    payload = local / 'privacy-contract-private.json'
    admin_payload = local / 'privacy-admin-private.json'
    state = local / 'privacy-state-check.json'
    php = str(root / 'harness/php/confirm-action-check.php')
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def snapshot(mode):
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), mode, str(state))
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Privacy request fixture transfer differs (' + current[0] + ')')
        return result

    def oracle(mode, data):
        payload.unlink(missing_ok=True)
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump(data, output)
        try:
            native.wp('eval-file', php, mode, str(payload))
            return json.loads(payload.read_text())
        finally:
            payload.unlink(missing_ok=True)

    for stale in (payload, admin_payload, program_checkpoint):
        stale.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    results = []
    server = None
    try:
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        users = json.loads(admin_payload.read_text())['users']
        snapshot('transfer')
        with (local / 'privacy-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log)
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Privacy request target exited; inspect privacy-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Privacy request target did not become ready')
            admin_cookie = {'Cookie': users['administrator']['cookie']}
            page = fetch(instance.reference_base(), SCREEN, dict(admin_cookie))
            found = re.search(r'name="_wpnonce" value="([0-9a-f]+)" /><input type="hidden" name="_wp_http_referer"',
                              page['body'])
            nonce = found.group(1) if found else '0123456789'
            for name, role, existing, form, mails in PROGRAMS:
                current[0] = name
                errors, stable = [], False
                for _attempt in range(3):
                    native.wp('eval-file', checkpoint_php, 'save', str(program_checkpoint))
                    try:
                        if existing:
                            oracle('setup-requests', {'requests': existing})
                        snapshot('transfer')
                        headers = {'Cookie': users[role]['cookie']}
                        body = None
                        method = 'GET'
                        if form is not None:
                            method = 'POST'
                            body = urlencode([(k, v.replace('{nonce}', nonce)) for k, v in form]).encode()
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                        mail_capture.reset()
                        errors, stable, responses = send(fetch, base, SCREEN, headers, method, body)
                        if stable:
                            errors += request_mail(oracle, mails, responses)
                            after = snapshot('compare')
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences']})
                    finally:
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
            for path in (payload, admin_payload, program_checkpoint):
                path.unlink(missing_ok=True)
            mail_capture.reset()
    return [{'id': SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in results),
             'programs': len(results), 'differences': [row for row in results if not row['passed']]}]


def request_mail(oracle, mails, responses):
    """Prove and align the emailed confirmation key, then compare the mail
    and both responses."""
    errors = []
    keys = {}
    request_id = None
    for side, path in (('reference', mail_capture.REFERENCE), ('wprs', mail_capture.TARGET)):
        for entry in mail_capture.read(path):
            found = CONFIRM.search(entry['message'])
            if found:
                request_id = int(found.group(1))
                keys[side] = found.group(2).decode()
    if mails and set(keys) != {'reference', 'wprs'}:
        errors.append({'field': 'confirm-key', 'found': sorted(keys)})
        keys = {}
    elif keys:
        verified = oracle('prove-request', {'request_id': request_id, 'keys': keys})['verified']
        if not all(verified.values()):
            errors.append({'field': 'confirm-key', 'verified': verified})

    def substitute(side, entry, _errors):
        if side == 'wprs' and keys:
            entry = {**entry, 'message': entry['message'].replace(keys['wprs'].encode(), keys['reference'].encode())}
        return entry
    errors += mail_capture.compare(substitute)
    if mail_capture.count() != mails:
        errors.append({'field': 'mail-count', 'expected': mails, 'reference': mail_capture.count()})
    errors += differences(normalized(responses['reference']), normalized(responses['wprs']))
    return errors


def send(fetch, base, path, headers, method, body):
    """Send the same request to both servers in the same second; returns
    (errors, stable, responses)."""
    origins = {'reference': instance.reference_base(), 'wprs': base}
    responses = {}
    time.sleep(1.1 - time.time() % 1)
    started = int(time.time())

    def run(side):
        responses[side] = fetch(origins[side], path, dict(headers), method, body)
    threads = [threading.Thread(target=run, args=(side,)) for side in origins]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if int(time.time()) != started:
        return [], False, responses
    for side in origins:
        if side not in responses:
            raise RuntimeError('Privacy request failed')
    return [], True, responses


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
