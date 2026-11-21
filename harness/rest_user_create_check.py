"""Compare successful REST creates, a fresh HTTP read and the database state."""
from concurrent.futures import ThreadPoolExecutor
import json
import mail_capture
import subprocess
import time
from urllib.parse import quote

from compare import differences, normalized
import instance


SUITE = 'rest:user-create'
# PUT /wp/v2/users/<editor>: (body, roles after the update)
UPDATES = {
    'update-profile': ({
        'name': 'Jo "Co" Editor', 'first_name': 'Jo & Co', 'last_name': "D'Arcy",
        'nickname': '  <b>JD</b>  ', 'description': '<b>Bio</b><script>text</script>',
        'url': 'https://example.test/?a=1&b=2', 'locale': 'en_US',
    }, ['author', 'editor']),
    'update-clear-profile': ({'name': '', 'first_name': '', 'nickname': '', 'description': '', 'url': ''},
                             ['author', 'editor']),
    'update-roles': ({'roles': ['author', 'contributor']}, ['author', 'contributor']),
    'update-empty-roles': ({'roles': []}, []),
    'update-email': ({'email': 'rest_editor_new@example.test'}, ['author', 'editor']),
    'update-slug': ({'slug': 'rest-editor-renamed'}, ['author', 'editor']),
    'update-password': ({'password': 'New-only password 2027!'}, ['author', 'editor']),
    'update-credentials': ({'password': "It's a new one 2027!", 'email': 'Rest_Editor_Both@example.test',
                            'slug': 'rest-editor-both', 'name': 'Both Changed'}, ['author', 'editor']),
    'update-preferences': ({'meta': {'persisted_preferences': {
        '_modified': '2026-11-20T10:00:00.000Z', 'core': {'editorMode': 'text', 'fixedToolbar': True}}}},
        ['author', 'editor']),
    'update-preferences-profile': ({'first_name': 'Pref', 'meta': {'persisted_preferences': {
        'core/edit-post': {'welcomeGuide': False}}}}, ['author', 'editor']),
    'update-preferences-empty-string': ({'meta': {'persisted_preferences': ''}}, ['author', 'editor']),
    'update-preferences-invalid-date-profile': ({'first_name': 'Saved before meta', 'meta': {
        'persisted_preferences': {'_modified': 'bad date'}}}, ['author', 'editor']),
    'update-me-preferences-sanitize-date': ({'meta': {'persisted_preferences': {
        '_modified': '2026-11-20 10:00:00.12345678901234567890123456789Z\n', 'core': {'data': [True, None, 4]},
    }}}, ['administrator']),
    # A null value resets the meta: with stored preferences (seeded first) and without any.
    'update-preferences-delete': ({'meta': {'persisted_preferences': None}}, ['author', 'editor']),
    'update-preferences-delete-absent': ({'meta': {'persisted_preferences': None}}, ['author', 'editor']),
    'update-preferences-delete-profile': ({'first_name': 'Gone', 'meta': {'persisted_preferences': None}},
                                          ['author', 'editor']),
    # PUT /wp/v2/users/me as the administrator.
    'update-me-profile': ({
        'name': 'Admin "Co" <b>Boss</b>', 'first_name': 'Ad & Co', 'last_name': "O'Min",
        'nickname': '  <i>AD</i>  ', 'description': '<b>Bio</b><script>text</script>',
        'url': 'https://example.test/?a=1&b=2',
    }, ['administrator']),
    'update-me-preferences-delete': ({'meta': {'persisted_preferences': None}}, ['administrator']),
    'update-me-email': ({'email': 'rest_admin_new@example.test'}, ['administrator']),
    'update-me-slug': ({'slug': 'rest-admin-renamed'}, ['administrator']),
    'update-me-roles': ({'roles': ['administrator']}, ['administrator']),
    # Changing your own password re-issues the auth cookies (wp_update_user).
    'update-me-password': ({'password': "Me-only 'password' 2027!"}, ['administrator']),
}
# Updates that first store these preferences (on both servers, after the checkpoint).
UPDATE_SEED = {'update-preferences-delete': {'meta': {'persisted_preferences': {
                   '_modified': '2026-11-20T09:00:00.000Z', 'core': {'editorMode': 'visual'}}}},
               'update-me-preferences-delete': {'meta': {'persisted_preferences': {'core': {'a': 1}}}},
               'update-preferences-delete-profile': {'meta': {'persisted_preferences': {
                   'core/edit-post': {'welcomeGuide': True}}}}}
# Invalid nested meta is reported after the user's profile is updated.
UPDATE_ERRORS = {'update-preferences-invalid-date-profile': 400}
# Notices wp_update_user() sends for each update (password, email).
UPDATE_MAIL = {'update-me-email': 1, 'update-me-password': 1, 'update-email': 1, 'update-password': 1, 'update-credentials': 2}
# DELETE /wp/v2/users/<editor> or /users/me: ((target, query), status). reassign=0
# gives the content to author 0 (absint(0) is not null); the error cases change nothing.
DELETES = {
    'delete-reassign': (('editor', '&force=true&reassign=1'), 200),
    'delete-reassign-zero': (('editor', '&force=true&reassign=0'), 200),
    'delete-me': (('me', '&force=true&reassign={editor}'), 200),
    'delete-no-force': (('editor', '&reassign=1'), 501),
    'delete-force-false': (('editor', '&force=false&reassign=1'), 501),
    'delete-missing-reassign': (('editor', '&force=true'), 400),
    'delete-reassign-self': (('editor', '&force=true&reassign={editor}'), 400),
    'delete-reassign-unknown': (('editor', '&force=true&reassign=999999'), 400),
}
PASSWORD = 'Test-only password 2026!'
PROGRAMS = {
    'default-role': ({}, ['subscriber']),
    'no-roles': ({'roles': []}, []),
    # wp_insert_user() hashes the wp_slash()ed password: quotes count (REST refuses backslashes).
    'password-quotes': ({'password': 'It\'s a "tricky" pass 2026!'}, ['subscriber']),
    'preferences-ignore-unregistered': ({'meta': {'unregistered': 44,
                                                    'persisted_preferences': ['visual']}}, ['subscriber']),
    'preferences': ({'meta': {'persisted_preferences': {'_modified': '2026-11-20T10:00:00.000Z',
                                                        'core': {'fixedToolbar': True}}}}, ['subscriber']),
    'profile-and-roles': ({
        'slug': 'admin', 'first_name': 'Jo & Co', 'last_name': "D'Arcy",
        'nickname': '  <b>JD</b>  ', 'description': '<b>Bio</b><script>text</script>',
        'url': 'https://example.test/?a=1&b=2', 'locale': 'en_US',
        'roles': ['editor', 'author', 'editor'],
    }, ['editor', 'author']),
}


def cases(native, root, local, binary, config, selected, fetch):
    programs = [(name, *program) for name, program in {**PROGRAMS, **UPDATES, **DELETES}.items()
                if selected in (None, SUITE, f'{SUITE}:{name}')]
    if not programs:
        return []
    from runner import case_headers

    corpus = json.loads((local / 'corpus.json').read_text())['cases']
    credentials = next(case for case in corpus if case['id'] == 'http:rest-users-admin')
    headers = {**case_headers(credentials), 'Content-Type': 'application/json'}
    checkpoint = local / 'rest-user-create-fixture-checkpoint.json'
    payload = local / 'rest-user-create-private.json'
    state = local / 'rest-user-create-state.json'
    target = instance.wprs_base()
    reference = instance.reference_base()
    native.available(instance.ports()[1])
    results = []

    def wp_check(script, mode, file):
        native.wp('eval-file', str(root / 'harness/php' / script), mode, str(file))

    with (local / 'rest-user-create-server.log').open('w') as log:
        server = subprocess.Popen([str(binary), 'serve', '--config', str(config),
                                   '--listen', instance.wprs_listen()], cwd=root, stdout=log, stderr=log)
        try:
            for _ in range(100):
                if server.poll() is not None:
                    break
                try:
                    if fetch(target, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            if server.poll() is not None or fetch(target, '/__wprs/health')['status'] != 200:
                raise RuntimeError('REST user create target did not start; inspect rest-user-create-server.log')

            for case, fields, roles in programs:
                if case in DELETES:
                    results.append(delete_case(native, fetch, wp_check, case, fields, roles, headers,
                                               reference, target, checkpoint, state))
                    continue
                if case in UPDATES:
                    results.append(update_case(native, fetch, wp_check, case, fields, roles, headers,
                                               reference, target, checkpoint, state, payload))
                    continue
                login = 'rest_new_' + case.replace('-', '_')
                body = json.dumps({'username': login, 'email': f'{login}@example.test',
                                   'password': PASSWORD, **fields}).encode()
                wp_check('rest-write-state.php', 'save', checkpoint)
                try:
                    with ThreadPoolExecutor(2) as pool:
                        time.sleep(1.05 - time.time() % 1)
                        replies = [pool.submit(fetch, base, '/?rest_route=/wp/v2/users', headers, 'POST', body)
                                   for base in (reference, target)]
                        expected, actual = [normalized(reply.result()) for reply in replies]
                    errors = differences(expected, actual)
                    for side, response in [('reference', expected), ('wprs', actual)]:
                        if response['status'] != 201 or response['body'].get('roles') != roles:
                            errors.append({'field': 'creation', 'side': side, 'status': response['status']})
                    if expected['status'] == actual['status'] == 201:
                        slug = quote(expected['body']['slug'])
                        path = f'/?rest_route=/wp/v2/users&context=edit&slug={slug}'
                        read_ref, read_target = [normalized(fetch(base, path, headers)) for base in (reference, target)]
                        errors += differences(read_ref, read_target)
                        if read_ref['status'] != 200 or len(read_ref['body']) != 1:
                            errors.append({'field': 'new-user-reread', 'status': read_ref['status']})
                        password = {**{'password': PASSWORD}, **fields}['password']
                        slashed = password.replace('\\', '\\\\').replace("'", "\\'").replace('"', '\\"')
                        native.private_file(payload, json.dumps({'login': login, 'password': slashed}))
                        wp_check('login-mail-check.php', 'canonicalize', payload)
                        proof = json.loads(payload.read_text())['verified']
                        if all(proof.values()):
                            wp_check('snapshot.php', 'compare', state)
                            snapshot = json.loads(state.read_text())
                            if not snapshot['passed']:
                                errors.append({'field': 'database-state', 'differences': snapshot['differences']})
                        else:
                            errors.append({'field': 'password-hash', 'verified': proof})
                    results.append({'id': f'{SUITE}:{case}', 'kind': 'state',
                                    'passed': not errors, 'differences': errors})
                finally:
                    payload.unlink(missing_ok=True)
                    wp_check('rest-write-state.php', 'restore', checkpoint)
                    wp_check('snapshot.php', 'transfer', state)
                    if not json.loads(state.read_text())['passed']:
                        raise RuntimeError('REST user create fixture restore differs')
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
    return results


def mask_hmac(value):
    """A non-clearing wordpress_* Set-Cookie with the HMAC of its payload masked."""
    pair, separator, attrs = value.partition(';')
    name, _, payload = pair.partition('=')
    if name.startswith('wordpress_') and payload != '%20':
        payload = payload.rsplit('%7C', 1)[0] + '%7C{hmac}'
    return name + '=' + payload + separator + attrs


def cookie_replay(fetch, reference, target, headers, cookies):
    """Each side must accept its own new logged-in cookie and refuse the old one."""
    errors = []
    statuses = {}
    for side, base in (('reference', reference), ('wprs', target)):
        fresh = [pair.split(';', 1)[0] for pair in cookies[side]
                 if pair.startswith('wordpress_logged_in_') and not pair.startswith(pair.split('=', 1)[0] + '=%20')]
        if len(fresh) < 1:
            errors.append({'field': 'new-cookie', 'side': side, 'cookies': cookies[side]})
            continue
        statuses[side] = []
        for cookie in (fresh[0], headers['Cookie']):
            replay = fetch(base, '/?rest_route=/wp/v2/users/me', {**headers, 'Cookie': cookie}, 'GET')
            statuses[side].append(replay['status'])
    if statuses.get('reference') != statuses.get('wprs') or statuses.get('wprs', [0])[0] != 200:
        errors.append({'field': 'cookie-replay', 'statuses': statuses})
    return errors


def update_case(native, fetch, wp_check, case, fields, roles, headers, reference, target, checkpoint, state, payload):
    """One update of the fixture editor on both servers, compared with a fresh read and the database."""
    listing = normalized(fetch(reference, '/?rest_route=/wp/v2/users&roles=editor&context=edit', headers))
    user_id = listing['body'][0]['id']
    login = listing['body'][0]['username']
    if case.startswith('update-me'):
        login = normalized(fetch(reference, '/?rest_route=/wp/v2/users/me&context=edit', headers))['body']['username']
    path = f'/?rest_route=/wp/v2/users/{"me" if case.startswith("update-me") else user_id}'
    body = json.dumps(fields).encode()
    wp_check('rest-write-state.php', 'save', checkpoint)
    mail_capture.reset()
    try:
        if case in UPDATE_SEED:
            seed = json.dumps(UPDATE_SEED[case]).encode()
            for base in (reference, target):
                if fetch(base, path, headers, 'PUT', seed)['status'] != 200:
                    raise RuntimeError(f'{case}: seeding preferences failed on {base}')
        with ThreadPoolExecutor(2) as pool:
            time.sleep(1.05 - time.time() % 1)
            replies = [pool.submit(fetch, base, path, headers, 'PUT', body) for base in (reference, target)]
            expected, actual = [normalized(reply.result()) for reply in replies]
        cookies = {'reference': list(expected['headers'].get('set-cookie', [])),
                   'wprs': list(actual['headers'].get('set-cookie', []))}
        if case == 'update-me-password':
            # The signed cookie payloads hold an HMAC over the (randomly
            # salted) password hash fragment, so they differ by design; the
            # structure, names, paths and expirations stay exact and each
            # side's new cookie is proven by replaying it below.
            for response in (expected, actual):
                response['headers']['set-cookie'] = [mask_hmac(value) for value in response['headers']['set-cookie']]
        errors = differences(expected, actual)
        status = UPDATE_ERRORS.get(case, 200)
        for side, response in [('reference', expected), ('wprs', actual)]:
            if response['status'] != status or (status == 200 and response['body'].get('roles') != roles):
                errors.append({'field': 'update', 'side': side, 'status': response['status'], 'roles': response['body'].get('roles')})
        if case == 'update-me-password':
            errors += cookie_replay(fetch, reference, target, headers, cookies)
        if expected['status'] == actual['status'] == status:
            read_path = path if status == 200 else (
                f'/?rest_route=/wp/v2/users&context=edit&slug={quote(listing["body"][0]["slug"])}')
            read_ref, read_target = [normalized(fetch(base, read_path, headers, 'GET'))
                                     for base in (reference, target)]
            errors += differences(read_ref, read_target)
            if status != 200 and (read_ref['status'] != 200 or len(read_ref['body']) != 1
                                  or read_ref['body'][0]['first_name'] != fields['first_name']):
                errors.append({'field': 'profile-saved-before-meta', 'status': read_ref['status']})
            errors += mail_capture.compare()
            if mail_capture.count() != UPDATE_MAIL.get(case, 0):
                errors.append({'field': 'mail-count', 'expected': UPDATE_MAIL.get(case, 0),
                               'reference': mail_capture.count()})
            if 'password' in fields:
                # WP_REST_Users_Controller passes wp_slash()ed data, and
                # wp_update_user() hashes the slashed password (as wp-login.php
                # compares the slashed $_POST value): quotes are hashed escaped.
                slashed = fields['password'].replace('\\', '\\\\').replace("'", "\\'").replace('"', '\\"')
                native.private_file(payload, json.dumps({'login': login, 'password': slashed}))
                wp_check('login-mail-check.php', 'canonicalize', payload)
                proof = json.loads(payload.read_text())['verified']
                payload.unlink(missing_ok=True)
                if not all(proof.values()):
                    errors.append({'field': 'password-hash', 'verified': proof})
            wp_check('snapshot.php', 'compare', state)
            snapshot = json.loads(state.read_text())
            if not snapshot['passed']:
                errors.append({'field': 'database-state', 'differences': snapshot['differences']})
        return {'id': f'{SUITE}:{case}', 'kind': 'state', 'passed': not errors, 'differences': errors}
    finally:
        mail_capture.reset()
        payload.unlink(missing_ok=True)
        wp_check('rest-write-state.php', 'restore', checkpoint)
        wp_check('snapshot.php', 'transfer', state)
        if not json.loads(state.read_text())['passed']:
            raise RuntimeError('REST user update fixture restore differs')


def delete_case(native, fetch, wp_check, case, request, status, headers, reference, target, checkpoint, state):
    """One DELETE on both servers, compared with a fresh read and the database."""
    target_user, query = request
    listing = normalized(fetch(reference, '/?rest_route=/wp/v2/users&roles=editor&context=edit', headers))
    user_id = listing['body'][0]['id']
    route = '/me' if target_user == 'me' else f'/{user_id}'
    path = f'/?rest_route=/wp/v2/users{route}' + query.format(editor=user_id)
    wp_check('rest-write-state.php', 'save', checkpoint)
    try:
        with ThreadPoolExecutor(2) as pool:
            time.sleep(1.05 - time.time() % 1)
            replies = [pool.submit(fetch, base, path, headers, 'DELETE') for base in (reference, target)]
            expected, actual = [normalized(reply.result()) for reply in replies]
        errors = differences(expected, actual)
        for side, response in [('reference', expected), ('wprs', actual)]:
            if response['status'] != status:
                errors.append({'field': 'delete', 'side': side, 'status': response['status']})
        if expected['status'] == actual['status'] == 200:
            gone = f'/?rest_route=/wp/v2/users/{user_id}' if target_user == 'editor' else None
            if gone:
                read_ref, read_target = [normalized(fetch(base, gone, headers, 'GET'))
                                         for base in (reference, target)]
                errors += differences(read_ref, read_target)
        wp_check('snapshot.php', 'compare', state)
        snapshot = json.loads(state.read_text())
        if not snapshot['passed']:
            errors.append({'field': 'database-state', 'differences': snapshot['differences']})
        return {'id': f'{SUITE}:{case}', 'kind': 'state', 'passed': not errors, 'differences': errors}
    finally:
        wp_check('rest-write-state.php', 'restore', checkpoint)
        wp_check('snapshot.php', 'transfer', state)
        if not json.loads(state.read_text())['passed']:
            raise RuntimeError('REST user delete fixture restore differs')
