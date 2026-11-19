"""Site editor flow: the screens and REST requests the site editor
(wp-admin/site-editor.php) and the post editor make in database states the
default fixture does not have (a fresh install without a user global
styles post or wp_theme term, no stored template parts, a customised
header part), compared PHP-vs-Rust response by response and by database
state.

Each case optionally applies a named state to the reference
(harness/php/site-editor-check.php), transfers it to the target, runs the
request on both sides and restores the checkpoint.
"""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import subprocess
import time

import instance
from compare import differences, normalized
from editor_check import fetch_as

PREFIX = 'site-editor:'


def requests(data):
    """(case name, role, method, path, JSON body or None, state or None)."""
    out = []
    roles = ['administrator', 'editor', 'author', 'contributor', 'subscriber', 'anonymous']
    # The block and site editors' pattern inserter (docs/DEVIATIONS.md: no
    # Pattern Directory patterns on either side).
    for role in roles:
        out.append((f'{role}:block-patterns', role, 'GET',
                    '/?rest_route=/wp/v2/block-patterns/patterns&_locale=user', None, None))
    out.append(('administrator:block-patterns-fields', 'administrator', 'GET',
                '/?rest_route=/wp/v2/block-patterns/patterns&_fields=name,title,categories', None, None))
    out.append(('administrator:block-patterns-embed', 'administrator', 'GET',
                '/?rest_route=/wp/v2/block-patterns/patterns&context=embed', None, None))
    out.append(('administrator:block-patterns-edit', 'administrator', 'GET',
                '/?rest_route=/wp/v2/block-patterns/patterns&context=edit', None, None))
    for state in ['no-global-styles', 'fresh-theme']:
        for role in ['administrator', 'author', 'contributor']:
            out.append((f'{role}:{state}:post-new', role, 'GET', '/wp-admin/post-new.php', None, state))
        out.append((f'administrator:{state}:themes-active', 'administrator', 'GET',
                    '/?rest_route=/wp/v2/themes&context=edit&status=active', None, state))
    for state in ['no-template-parts', 'custom-header']:
        out.append((f'administrator:{state}:post-new', 'administrator', 'GET', '/wp-admin/post-new.php', None, state))
        out.append((f'author:{state}:post-new', 'author', 'GET', '/wp-admin/post-new.php', None, state))
    return out


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and not selected.startswith(PREFIX):
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'site-editor-fixture-checkpoint.json'
    prepared = local / 'site-editor-prepared-checkpoint.json'
    payload = local / 'site-editor-contract-private.json'
    admin_payload = local / 'site-editor-admin-private.json'
    state_file = local / 'site-editor-state-check.json'
    base = f'http://127.0.0.1:{port}'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    state_php = str(root / 'harness/php/site-editor-check.php')

    def snapshot(mode):
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), mode, str(state_file))
        return json.loads(state_file.read_text())

    for stale in (pristine, prepared, payload, admin_payload):
        stale.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    results = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({}, output)
        native.wp('eval-file', str(root / 'harness/php/editor-check.php'), 'setup', str(payload))
        data = json.loads(payload.read_text())
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        admin = json.loads(admin_payload.read_text())
        for role, user in admin['users'].items():
            data['users'][role]['admin_cookie'] = user['cookie']
        data['users']['anonymous']['admin_cookie'] = ''
        if not snapshot('transfer')['passed']:
            raise RuntimeError('Site editor fixture transfer differs')
        with (local / 'site-editor-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log)
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Site editor target exited; inspect site-editor-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Site editor target did not become ready')
            origins = {'reference': instance.reference_base(), 'wprs': base}
            for name, role, method, path, body, state in requests(data):
                case_id = PREFIX + name
                if selected not in (None, PREFIX, case_id):
                    continue
                user = data['users'][role]
                # Reads without a state compare responses only; screens,
                # writes and states also compare the database state.
                write = bool(state) or method != 'GET' or path.startswith('/wp-admin/')
                diffs = []
                if not write:
                    responses = {side: fetch_as(fetch, origins[side], path, user, method, body) for side in origins}
                    diffs = differences(normalized(responses['reference']), normalized(responses['wprs']))
                else:
                    # Screens embed time() (edit locks): when the two requests straddle
                    # a second boundary under load, restore and send them again.
                    for attempt in range(3):
                        native.wp('eval-file', checkpoint_php, 'save', str(prepared))
                        try:
                            if state:
                                native.wp('eval-file', state_php, 'state', state)
                                if not snapshot('transfer')['passed']:
                                    raise RuntimeError('Site editor state transfer differs')
                            # Screens and writes stamp the current time: start both
                            # sides together after a second boundary.
                            time.sleep(1.05 - time.time() % 1)
                            started = int(time.time())
                            with ThreadPoolExecutor(2) as pool:
                                futures = {side: pool.submit(fetch_as, fetch, origins[side], path, user, method, body)
                                           for side in origins}
                                responses = {side: future.result() for side, future in futures.items()}
                            ended = int(time.time())
                            diffs = differences(normalized(responses['reference']), normalized(responses['wprs']))
                            after = snapshot('compare')
                            if not after['passed']:
                                diffs.append({'field': 'database-state', 'differences': after['differences']})
                        finally:
                            native.wp('eval-file', checkpoint_php, 'restore', str(prepared))
                            prepared.unlink(missing_ok=True)
                            if not snapshot('transfer')['passed']:
                                raise RuntimeError('Site editor state restore differs')
                        if ended == started or attempt == 2:
                            break
                results.append({'id': case_id, 'kind': 'site-editor', 'path': path, 'passed': not diffs,
                                'differences': diffs, 'reference_status': responses['reference']['status'],
                                'wprs_status': responses['wprs']['status'],
                                **({'method': method} if method != 'GET' else {}),
                                **({'state': state} if state else {})})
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
            snapshot('transfer')
        finally:
            payload.unlink(missing_ok=True)
            admin_payload.unlink(missing_ok=True)
            prepared.unlink(missing_ok=True)
    return results


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case site-editor:<name>')
