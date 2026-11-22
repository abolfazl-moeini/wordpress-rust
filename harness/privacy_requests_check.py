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
import shutil
import subprocess
import zipfile
import threading
import time
from urllib.parse import urlencode

from pathlib import Path

import instance
import fixed_clock
import mail_capture
from compare import differences, normalized

SUITE = 'admin:privacy-requests'
SCREEN = '/wp-admin/export-personal-data.php'
ERASE_SCREEN = '/wp-admin/erase-personal-data.php'
CONFIRM = re.compile(rb'request_id=(\d+)&confirm_key=([A-Za-z0-9]{20})')


def add(who, confirm=True, kind='export_personal_data', screen=SCREEN):
    form = [('username_or_email_for_privacy_request', who)]
    if confirm:
        form.append(('send_confirmation_email', '1'))
    return form + [('submit', 'Send Request'), ('_wpnonce', '{nonce}'),
                   ('_wp_http_referer', screen), ('action', 'add_%s_request' % kind),
                   ('type_of_action', kind)]


AJAX = '/wp-admin/admin-ajax.php'
# Comments by the requester the erasure anonymizes (spam is not erased).
EXPORT_NAME = re.compile(r'wp-personal-data-file-[A-Za-z0-9]{32}\.zip')
COMMENTS = {'ajax-export-email': [('commenter@example.test', '192.0.2.77', '1')],
            'ajax-export-download': [('commenter@example.test', '192.0.2.77', '1')],
            'ajax-erase-comments': [('commenter@example.test', '192.0.2.77', '1'),
                                    ('commenter@example.test', '2001:db8:85a3::8a2e:370:7334', '0'),
                                    ('commenter@example.test', '198.51.100.9', 'spam')]}


def erase_ajax(rid='{id0}', security='{erase_nonce}', page='1'):
    return ('AJAX', [('action', 'wp-privacy-erase-personal-data'), ('id', rid), ('eraser', '1'),
                     ('page', page), ('security', security)])


def bulk(action, count, screen=SCREEN):
    return [('_wpnonce', '{bulk}'), ('_wp_http_referer', screen), ('action', action),
            *[('request_id[]', '{id%d}' % i) for i in range(count)], ('action2', '-1')]


# (program, role, existing requests [(email, status)], POST form, GET path or
# None, mails)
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
    ('bulk-resend', 'administrator', [('pending@example.test', 'pending'), ('confirmed@example.test', 'confirmed')],
     bulk('resend', 2), 2),
    ('bulk-complete', 'administrator', [('confirmed@example.test', 'confirmed')], bulk('complete', 1), 0),
    ('row-complete-link', 'administrator', [('confirmed@example.test', 'confirmed')],
     SCREEN + '?action=complete&request_id%5B0%5D={id0}&_wpnonce={bulk}', 0),
    ('bulk-delete', 'administrator', [('pending@example.test', 'pending'), ('confirmed@example.test', 'confirmed')],
     bulk('delete', 2), 0),
    ('screen-cleanup', 'administrator', [('stale@example.test', 'expired')], None, 0),
    ('screen-filter-confirmed', 'administrator',
     [('pending@example.test', 'pending'), ('confirmed@example.test', 'confirmed')],
     SCREEN + '?filter-status=request-confirmed', 0),
    ('screen-filter-none', 'administrator', [('confirmed@example.test', 'confirmed')],
     SCREEN + '?filter-status=request-pending', 0),
    ('retry', 'administrator', [('failed@example.test', 'failed')],
     [('_wpnonce', '{bulk}'), ('_wp_http_referer', SCREEN), ('action', '-1'),
      ('privacy_action_email_retry[{id0}]', 'Retry'), ('action2', '-1')], 1),
    ('bulk-delete-missing', 'administrator', [('pending@example.test', 'pending')],
     [('_wpnonce', '{bulk}'), ('_wp_http_referer', SCREEN), ('action', 'delete'), ('request_id[]', '{id0}'),
      ('request_id[]', '999999'), ('action2', '-1')], 0),
]
# The same programs on erase-personal-data.php (remove_personal_data).
ERASE = 'remove_personal_data'
ERASE_PROGRAMS = [
    ('erase-screen-empty', 'administrator', [], None, 0),
    ('erase-screen-editor', 'editor', [], None, 0),
    ('erase-screen-requests', 'administrator',
     [('pending@example.test', 'pending'), ('confirmed@example.test', 'confirmed')], None, 0),
    ('erase-add-email', 'administrator', [], add('wprs-requester@example.test', kind=ERASE, screen=ERASE_SCREEN), 1),
    ('erase-add-confirmed', 'administrator', [],
     add('wprs-confirmed@example.test', confirm=False, kind=ERASE, screen=ERASE_SCREEN), 0),
    ('erase-bulk-resend', 'administrator', [('pending@example.test', 'pending')],
     bulk('resend', 1, ERASE_SCREEN), 1),
    ('erase-bulk-complete', 'administrator', [('confirmed@example.test', 'confirmed')],
     bulk('complete', 1, ERASE_SCREEN), 0),
    # wp_ajax_wp_privacy_erase_personal_data (admin-ajax.php): the requester
    # has no comments, so the one core eraser is done on page 1, the request
    # completes and the fulfillment email goes out.
    ('ajax-erase-confirmed', 'administrator', [('confirmed@example.test', 'confirmed')], erase_ajax(), 1),
    ('ajax-erase-pending', 'administrator', [('pending@example.test', 'pending')], erase_ajax(), 1),
    ('ajax-erase-comments', 'administrator', [('commenter@example.test', 'confirmed')], erase_ajax(), 1),
    ('ajax-erase-bad-nonce', 'administrator', [('confirmed@example.test', 'confirmed')],
     erase_ajax(security='0123456789'), 0),
    ('ajax-erase-missing-id', 'administrator', [('confirmed@example.test', 'confirmed')], erase_ajax(rid=''), 0),
    ('ajax-erase-page-zero', 'administrator', [('confirmed@example.test', 'confirmed')], erase_ajax(page='0'), 0),
]
# wp_ajax_wp_privacy_export_personal_data: one Ajax request per core
# exporter (user, comments, media); the last builds the export zip and
# either mails its link or returns its URL.
def export_steps(send_as_email=True, exporters=(1, 2, 3)):
    return ('STEPS', [[('action', 'wp-privacy-export-personal-data'), ('id', '{id0}'), ('exporter', str(e)),
                       ('page', '1'), ('security', '{export_nonce}'),
                       ('sendAsEmail', 'true' if send_as_email else 'false')] for e in exporters])


EXPORT_PROGRAMS = [
    ('ajax-export-first-page', 'administrator', [('commenter@example.test', 'confirmed')], export_steps(exporters=(1,)), 0),
    ('ajax-export-email', 'administrator', [('commenter@example.test', 'confirmed')], export_steps(), 1),
    ('ajax-export-download', 'administrator', [('commenter@example.test', 'confirmed')],
     export_steps(send_as_email=False), 0),
    ('ajax-export-bad-nonce', 'administrator', [('commenter@example.test', 'confirmed')],
     ('STEPS', [[('action', 'wp-privacy-export-personal-data'), ('id', '{id0}'), ('exporter', '1'),
                 ('page', '1'), ('security', '0123456789')]]), 0),
    ('ajax-export-media', 'administrator', [('admin@example.test', 'confirmed')],
     export_steps(send_as_email=False, exporters=(3,)), 0),
]
ERASE_EXPORT_PROGRAMS = [
    ('ajax-erase-export-request', 'administrator', [('confirmed@example.test', 'confirmed')], erase_ajax(), 0),
]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'privacy-fixture-checkpoint.json'
    program_checkpoint = local / 'privacy-program-checkpoint.json'
    setup_state = local / 'privacy-setup-checkpoint.json'
    payload = local / 'privacy-contract-private.json'
    admin_payload = local / 'privacy-admin-private.json'
    state = local / 'privacy-state-check.json'
    php = str(root / 'harness/php/confirm-action-check.php')
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    snapshot_php = str(root / 'harness/php/snapshot.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def chain(*steps):
        """Run several harness scripts in one WP-CLI process (chain.php)."""
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))

    def checked(mode):
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Privacy request fixture transfer differs (' + current[0] + ')')
        return result

    def snapshot(mode):
        native.wp('eval-file', snapshot_php, mode, str(state))
        return checked(mode)

    def private_write(path, write):
        path.unlink(missing_ok=True)
        fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'wb') as output:
            write(output)

    def oracle(mode, data, *then):
        """Run one contract mode; `then` steps run after it in the same
        WP-CLI process."""
        private_write(payload, lambda output: output.write(json.dumps(data).encode()))
        try:
            if then:
                chain([php, mode, payload], *then)
            else:
                native.wp('eval-file', php, mode, str(payload))
            return json.loads(payload.read_text())
        finally:
            payload.unlink(missing_ok=True)

    def prepare_program_checkpoint():
        # Every program starts from the same state (each restores it), so
        # its checkpoint is a private copy of the one saved once:
        # rest-write-state.php deletes the checkpoint it restores.
        with setup_state.open('rb') as source:
            private_write(program_checkpoint, lambda output: shutil.copyfileobj(source, output))

    def compare_and_restore():
        chain([snapshot_php, 'compare', state], [checkpoint_php, 'restore', program_checkpoint])
        return checked('compare')

    for stale in (payload, admin_payload, program_checkpoint, setup_state):
        stale.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    results = []
    server = None
    try:
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        users = json.loads(admin_payload.read_text())['users']
        snapshot('transfer')
        # The target writes uploads (the export archives) under its own
        # scratch root, never the checkout.
        target_root = local / 'privacy-root'
        shutil.rmtree(target_root, ignore_errors=True)
        (target_root / 'wp-content' / 'uploads').mkdir(parents=True)
        export_dirs = {'reference': Path(oracle('exports-dir', {})['dir']),
                       'wprs': target_root / 'wp-content' / 'uploads' / 'wp-personal-data-exports'}
        with (local / 'privacy-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(target_root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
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
            found = re.findall(r'name="_wpnonce" value="([0-9a-f]+)" /><input type="hidden" name="_wp_http_referer"',
                               page['body'])
            # The add form's personal-data-request nonce, then the table's
            # bulk-privacy_requests nonce.
            nonce, bulk_nonce = (found + ['0123456789', '0123456789'])[:2]
            programs = [(p, SCREEN, 'export_personal_data') for p in PROGRAMS]
            programs += [(p, ERASE_SCREEN, ERASE) for p in ERASE_PROGRAMS]
            programs += [(p, ERASE_SCREEN, 'export_personal_data') for p in ERASE_EXPORT_PROGRAMS]
            programs += [(p, SCREEN, 'export_personal_data') for p in EXPORT_PROGRAMS]
            native.wp('eval-file', checkpoint_php, 'save', str(setup_state))
            for (name, role, existing, form, mails), screen, kind in programs:
                current[0] = name
                errors, stable = [], False
                for _attempt in range(3):
                    prepare_program_checkpoint()
                    try:
                        comments = COMMENTS.get(name, [])
                        # The nonce fetches below read the reference between
                        # its setup and the transfer (the screen can write:
                        # the expired-request cleanup), so only programs
                        # without them run setup and transfer in one chain.
                        fetches = isinstance(form, tuple) and form[0] in ('STEPS', 'AJAX') and bool(existing)
                        transferred = bool(existing) and not fetches
                        then = [[snapshot_php, 'transfer', state]] if transferred else []
                        ids = oracle('setup-requests', {'requests': existing, 'type': kind,
                                                        'comments': comments}, *then)['ids'] if existing else []
                        if transferred:
                            checked('transfer')

                        erase_nonce = '0123456789'
                        export_nonce = '0123456789'
                        if isinstance(form, tuple) and form[0] == 'STEPS' and ids:
                            listing = fetch(instance.reference_base(), SCREEN, dict(admin_cookie))
                            found = re.search(r'data-request-id="%d" data-nonce="([0-9a-f]+)"' % ids[0], listing['body'])
                            export_nonce = found.group(1) if found else export_nonce
                        if isinstance(form, tuple) and form[0] == 'AJAX' and ids:
                            listing = fetch(instance.reference_base(), ERASE_SCREEN, dict(admin_cookie))
                            found = re.search(r'data-request-id="%d" data-nonce="([0-9a-f]+)"' % ids[0], listing['body'])
                            if found:
                                erase_nonce = found.group(1)
                            elif kind == 'export_personal_data':
                                listing = fetch(instance.reference_base(), SCREEN, dict(admin_cookie))
                                found = re.search(r'data-request-id="%d" data-nonce="([0-9a-f]+)"' % ids[0], listing['body'])
                                erase_nonce = found.group(1) if found else erase_nonce

                        def fill(value):
                            value = value.replace('{nonce}', nonce).replace('{bulk}', bulk_nonce)
                            value = value.replace('{erase_nonce}', erase_nonce).replace('{export_nonce}', export_nonce)
                            for i, request_id in enumerate(ids):
                                value = value.replace('{id%d}' % i, str(request_id))
                            return value
                        if not transferred:
                            snapshot('transfer')
                        headers = {'Cookie': users[role]['cookie']}
                        body = None
                        method = 'GET'
                        path = screen
                        stepped = isinstance(form, tuple) and form[0] == 'STEPS'
                        if stepped:
                            for directory in export_dirs.values():
                                shutil.rmtree(directory, ignore_errors=True)
                            mail_capture.reset()
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                            errors, stable = [], True
                            for index, step in enumerate(form[1]):
                                body = urlencode([(fill(k), fill(v)) for k, v in step]).encode()
                                step_errors, stable, responses = send(fetch, base, AJAX, headers, 'POST', body)
                                if not stable:
                                    break
                                # The archive exists after the last (third) exporter.
                                last = index == len(form[1]) - 1 and ('exporter', '3') in step
                                if last:
                                    archive_errors, names = export_archives(oracle, export_dirs, ids[0])
                                    step_errors += archive_errors
                                    step_errors += request_mail(oracle, mails, responses, names)
                                else:
                                    step_errors += differences(normalized(responses['reference']), normalized(responses['wprs']))
                                errors += [{'step': index, **e} for e in step_errors]
                            if stable:
                                after = compare_and_restore()
                                if not after['passed']:
                                    errors.append({'field': 'database-state', 'differences': after['differences']})
                            for directory in export_dirs.values():
                                shutil.rmtree(directory, ignore_errors=True)
                        elif isinstance(form, tuple):
                            method, path = 'POST', AJAX
                            body = urlencode([(fill(k), fill(v)) for k, v in form[1]]).encode()
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                        elif isinstance(form, str):
                            path = fill(form)
                        elif form is not None:
                            method = 'POST'
                            body = urlencode([(fill(k), fill(v)) for k, v in form]).encode()
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                        if not stepped:
                            mail_capture.reset()
                            errors, stable, responses = send(fetch, base, path, headers, method, body)
                            if stable:
                                errors += request_mail(oracle, mails, responses)
                                after = compare_and_restore()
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
            for path in (payload, admin_payload, program_checkpoint, setup_state):
                path.unlink(missing_ok=True)
            mail_capture.reset()
    return [{'id': SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in results),
             'programs': len(results), 'differences': [row for row in results if not row['passed']]}]


def export_archives(oracle, export_dirs, request_id):
    """The export zip on each side: one archive whose name is
    wp-personal-data-file-<32 letters/digits>.zip (random, so only its shape
    is proven), with the same entries and unzipped contents. Then the
    target's _export_file_name meta is aligned to the reference's. Returns
    (errors, {side: name})."""
    errors = []
    names = {}
    contents = {}
    for side, directory in export_dirs.items():
        archives = sorted(p.name for p in directory.glob('*.zip')) if directory.exists() else []
        if len(archives) != 1 or not EXPORT_NAME.fullmatch(archives[0]):
            errors.append({'field': 'export-archive', 'side': side, 'found': archives})
            continue
        names[side] = archives[0]
        with zipfile.ZipFile(directory / archives[0]) as archive:
            contents[side] = [(info.filename, archive.read(info.filename)) for info in archive.infolist()]
        others = sorted(p.name for p in directory.iterdir() if p.name not in (archives[0], 'index.php'))
        if others:
            errors.append({'field': 'export-leftovers', 'side': side, 'found': others})
    if set(contents) == {'reference', 'wprs'}:
        if [n for n, _ in contents['reference']] != [n for n, _ in contents['wprs']]:
            errors.append({'field': 'export-entries', 'reference': [n for n, _ in contents['reference']],
                           'wprs': [n for n, _ in contents['wprs']]})
        else:
            for (name, left), (_, right) in zip(contents['reference'], contents['wprs']):
                if left != right:
                    errors.append({'field': 'export-content', 'entry': name,
                                   'reference': left.decode(errors='replace')[:4000],
                                   'wprs': right.decode(errors='replace')[:4000]})
        verified = oracle('align-export', {'request_id': request_id, 'names': names})['verified']
        if not all(verified.values()):
            errors.append({'field': 'export-file-name', 'verified': verified})
    return errors, names


def request_mail(oracle, mails, responses, names=None):
    """Prove and align the emailed confirmation key, then compare the mail
    and both responses. `names` are proven export archive names: the
    target's is replaced by the reference's in its mail and response."""
    errors = []
    # request_id -> {side: key}
    keys = {}
    for side, path in (('reference', mail_capture.REFERENCE), ('wprs', mail_capture.TARGET)):
        for entry in mail_capture.read(path):
            found = CONFIRM.search(entry['message'])
            if found:
                keys.setdefault(int(found.group(1)), {})[side] = found.group(2).decode()
    for request_id, pair in list(keys.items()):
        if set(pair) != {'reference', 'wprs'}:
            errors.append({'field': 'confirm-key', 'request': request_id, 'found': sorted(pair)})
            del keys[request_id]
            continue
        verified = oracle('prove-request', {'request_id': request_id, 'keys': pair})['verified']
        if not all(verified.values()):
            errors.append({'field': 'confirm-key', 'request': request_id, 'verified': verified})

    def substitute(side, entry, _errors):
        if side == 'wprs':
            message = entry['message']
            for pair in keys.values():
                message = message.replace(pair['wprs'].encode(), pair['reference'].encode())
            if names and set(names) == {'reference', 'wprs'}:
                message = message.replace(names['wprs'].encode(), names['reference'].encode())
            entry = {**entry, 'message': message}
        return entry
    errors += mail_capture.compare(substitute)
    if names and set(names) == {'reference', 'wprs'}:
        wprs = responses['wprs']
        responses = {**responses, 'wprs': {**wprs, 'body': wprs['body'].replace(names['wprs'], names['reference'])}}
    if mail_capture.count() != mails:
        errors.append({'field': 'mail-count', 'expected': mails, 'reference': mail_capture.count()})
    errors += differences(normalized(responses['reference']), normalized(responses['wprs']))
    return errors


def send(fetch, base, path, headers, method, body):
    """Send the same request to both servers in the same second; returns
    (errors, stable, responses)."""
    origins = {'reference': instance.reference_base(), 'wprs': base}
    responses = {}
    fixed_clock.step()
    started = int(time.time())

    def run(side):
        responses[side] = fetch(origins[side], path, dict(headers), method, body)
    threads = [threading.Thread(target=run, args=(side,)) for side in origins]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if not fixed_clock.active() and int(time.time()) != started:
        return [], False, responses
    for side in origins:
        if side not in responses:
            raise RuntimeError('Privacy request failed')
    return [], True, responses


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
