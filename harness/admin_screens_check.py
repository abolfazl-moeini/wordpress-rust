"""Authenticated wp-admin screens, compared per logged-in role.

Each role user gets a persisted far-future session and real `auth`/`logged_in`
cookies (harness/php/admin-screens-check.php), plus the state a running site
keeps after its own scheduled work (fresh update transients, the daily events
admin.php schedules). With that, a screen GET writes nothing and contacts no
remote service on the reference; the one write left on purpose is the
contributor's first Quick Draft auto-draft, which the final database
comparison checks. All mutation is restricted to the named
disposable fixture databases; the checkpoint restore and full transfer run in
finally.

utils' userSettings localization embeds time(), and nonces depend on the
nonce tick, so each pair of requests starts together just after a second
boundary and runs concurrently. Nothing is normalized beyond the shared
comparator: a pair that straddles a second fails.
"""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import subprocess
import time

import instance
from compare import differences, normalized

ROLES = ['administrator', 'editor', 'author', 'contributor', 'subscriber']
# Screens and the roles that see them; the others get the access-denied page.
PATHS = ['/wp-admin/tools.php', '/wp-admin/', '/wp-admin/index.php', '/wp-admin/edit.php',
         '/wp-admin/edit.php?post_type=page']


def cases(native, root, local, binary, config, selected, fetch):
    ids = [f'admin:screen:{role}:{path}' for path in PATHS for role in ROLES]
    if selected is not None and selected not in ids:
        return []
    port = instance.ports()[1]
    native.available(port)
    base = f'http://127.0.0.1:{port}'
    checkpoint = local / 'admin-screens-checkpoint.json'
    payload = local / 'admin-screens-private.json'
    state = local / 'admin-screens-state.json'
    php = root / 'harness/php/admin-screens-check.php'
    results = []
    server = None
    native.wp('eval-file', str(root / 'harness/php/rest-write-state.php'), 'save', str(checkpoint))
    try:
        payload.unlink(missing_ok=True)
        native.wp('eval-file', str(php), 'setup', str(payload))
        users = json.loads(payload.read_text())['users']
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), 'transfer', str(state))
        if not json.loads(state.read_text())['passed']:
            raise RuntimeError('Admin screen fixture transfer differs')
        with (local / 'admin-screens-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log)
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Admin screen target exited; inspect admin-screens-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Admin screen target did not become ready')
            with ThreadPoolExecutor(2) as pool:
                for path in PATHS:
                    for role in ROLES:
                        case_id = f'admin:screen:{role}:{path}'
                        if selected is not None and selected != case_id:
                            continue
                        headers = {'Cookie': users[role]['cookie'], 'User-Agent': 'wprs-harness-admin'}
                        time.sleep(1.02 - time.time() % 1)
                        reference, actual = pool.map(lambda origin: fetch(origin, path, headers),
                                                     [instance.reference_base(), base])
                        diffs = differences(normalized(reference), normalized(actual))
                        results.append({'id': case_id, 'kind': 'admin', 'passed': not diffs, 'path': path,
                                        'reference_status': reference['status'], 'wprs_status': actual['status'],
                                        'differences': diffs})
            # Both databases must still match: every request was read-only
            # apart from the auto-draft each side created.
            native.wp('eval-file', str(root / 'harness/php/snapshot.php'), 'compare', str(state))
            snapshot = json.loads(state.read_text())
            if not snapshot['passed']:
                for row in results:
                    row['passed'] = False
                    row['differences'].append({'field': 'database-state', 'differences': snapshot['differences']})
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
            native.wp('eval-file', str(root / 'harness/php/snapshot.php'), 'transfer', str(state))
        finally:
            payload.unlink(missing_ok=True)
            if os.path.exists(state):
                state.unlink()
    return results
