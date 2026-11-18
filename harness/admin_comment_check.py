"""wp-admin/comment.php moderation actions: PHP-vs-Rust responses and full
database state after each action link.

Each program adds the comments it needs to the reference, mints that comment's
nonces for the role sessions admin-screens-check.php created, transfers the
snapshot and sends the same GET to both servers in the same second (trash and
spam record time()). Each program restores its own checkpoint. All mutation
is restricted to the named disposable fixture databases.
"""
import json
import os
import subprocess
import threading
import time
from urllib.parse import urlencode

import instance
from compare import differences, normalized

SUITE = 'admin:comment-moderation'
SCREEN_SUITE = 'admin:edit-comments'

# (case, role, query string) for GETs of the comments list screen.
SCREENS = [
    ('all-administrator', 'administrator', ''),
    ('all-explicit', 'administrator', 'comment_status=all'),
    ('mine', 'administrator', 'comment_status=mine&user_id=1'),
    ('moderated', 'administrator', 'comment_status=moderated'),
    ('approved', 'administrator', 'comment_status=approved'),
    ('spam', 'administrator', 'comment_status=spam'),
    ('trash', 'administrator', 'comment_status=trash'),
    ('unknown-status', 'administrator', 'comment_status=frob'),
    ('user-filter', 'administrator', 'user_id=1'),
    ('empty-view', 'administrator', 'comment_status=spam&user_id=1'),
    ('post', 'administrator', 'p={post}'),
    ('post-moderated', 'administrator', 'comment_status=moderated&p={post}'),
    ('post-mine', 'administrator', 'comment_status=mine&user_id=1&p={post}'),
    ('post-empty', 'administrator', 'comment_status=trash&p={page}'),
    ('notice-trashed', 'administrator', 'trashed=1&ids=5'),
    ('notice-spammed', 'administrator', 'comment_status=moderated&spammed=2&ids=3,4'),
    ('notice-approved', 'administrator', 'p={post}&approved=1'),
    ('notice-unapproved', 'administrator', 'unapproved=1'),
    ('notice-several', 'administrator', 'deleted=1&untrashed=3&unspammed=1'),
    ('notice-zero', 'administrator', 'trashed=0&ids=7'),
    ('notice-error-1', 'administrator', 'error=1'),
    ('notice-error-2', 'administrator', 'error=2&approved=1'),
    ('notice-error-other', 'administrator', 'error=9'),
]

# (program, role, action, nonce kind or None for a bad nonce, extra query, Referer header)
PROGRAMS = [
    ('trash-approved', 'administrator', 'trashcomment', 'delete', {}, None),
    ('untrash-approved', 'administrator', 'untrashcomment', 'delete', {}, None),
    ('untrash-no-meta', 'administrator', 'untrashcomment', 'delete', {}, None),
    ('spam-approved', 'administrator', 'spamcomment', 'delete', {}, None),
    ('spam-pending', 'administrator', 'spamcomment', 'delete', {}, None),
    ('unspam-pending', 'administrator', 'unspamcomment', 'delete', {}, None),
    ('approve-pending', 'administrator', 'approvecomment', 'approve', {}, None),
    ('approve-already', 'administrator', 'approvecomment', 'approve', {}, None),
    ('unapprove-approved', 'administrator', 'unapprovecomment', 'approve', {}, None),
    ('delete-approved', 'administrator', 'deletecomment', 'delete', {}, None),
    ('delete-trashed-with-reply', 'administrator', 'deletecomment', 'delete', {}, None),
    ('delete-spam', 'administrator', 'deletecomment', 'delete', {}, None),
    ('bad-nonce', 'administrator', 'trashcomment', None, {}, None),
    ('referer-param', 'administrator', 'trashcomment', 'delete',
     {'_wp_http_referer': '/wp-admin/edit-comments.php?comment_status=all&paged=2&approved=1'}, None),
    ('referer-header', 'administrator', 'spamcomment', 'delete', {}, '{home}/wp-admin/edit-comments.php?comment_status=moderated'),
    ('referer-comment-php', 'administrator', 'trashcomment', 'delete',
     {'_wp_http_referer': '/wp-admin/comment.php?action=editcomment&c=1'}, None),
    ('noredir-original', 'administrator', 'trashcomment', 'delete',
     {'noredir': '1', '_wp_original_http_referer': '/wp-admin/edit.php?post_type=page'}, '{home}/wp-admin/edit-comments.php'),
    ('editor-trash', 'editor', 'trashcomment', 'delete', {}, None),
    ('trashed-post', 'administrator', 'trashcomment', 'delete', {}, None),
    ('unknown-action', 'administrator', 'frobcomment', 'delete', {}, None),
]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected not in (SUITE, SCREEN_SUITE):
        return []
    suites = [suite for suite in (SUITE, SCREEN_SUITE) if selected is None or selected == suite]
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'moderation-fixture-checkpoint.json'
    program_checkpoint = local / 'moderation-program-checkpoint.json'
    payload = local / 'moderation-contract-private.json'
    admin_payload = local / 'moderation-admin-private.json'
    state = local / 'moderation-state-check.json'
    php = root / 'harness/php/admin-comment-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def oracle(mode):
        native.wp('eval-file', str(php), mode, str(payload))

    def snapshot(mode):
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), mode, str(state))
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Moderation fixture transfer differs (' + current[0] + ')')
        return result

    for stale in (payload, admin_payload):
        stale.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    rows = []
    screen_rows = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({}, output)
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        users = json.loads(admin_payload.read_text())['users']
        oracle('setup')
        data = json.loads(payload.read_text())
        with (local / 'moderation-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log)
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Moderation target exited; inspect moderation-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Moderation target did not become ready')
            screen_rows = []
            if SCREEN_SUITE in suites:
                current[0] = 'screens'
                native.wp('eval-file', checkpoint_php, 'save', str(program_checkpoint))
                oracle('screens')
                snapshot('transfer')
                for name, role, query in SCREENS:
                    query = query.replace('{post}', str(data['ids']['published'])).replace('{page}', str(data['ids']['page']))
                    path = '/wp-admin/edit-comments.php' + ('?' + query if query else '')
                    errors, stable = [], False
                    for _attempt in range(3):
                        errors, stable = send(fetch, base, path, {'Cookie': users[role]['cookie']},
                                              dump=local / f'edit-comments-{name}' if os.environ.get('WPRS_DUMP') else None)
                        if stable:
                            break
                    screen_rows.append({'id': name, 'passed': stable and not errors, 'errors': errors})
                native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
            for name, role, action, nonce, extra, referer in (PROGRAMS if SUITE in suites else []):
                current[0] = name
                for _attempt in range(3):
                    native.wp('eval-file', checkpoint_php, 'save', str(program_checkpoint))
                    try:
                        data['case'] = {'program': name}
                        payload.write_text(json.dumps(data))
                        oracle('before')
                        data = json.loads(payload.read_text())
                        snapshot('transfer')
                        query = {'action': action, 'c': str(data['target']),
                                 '_wpnonce': data['nonces'][role][nonce] if nonce else '0123456789', **extra}
                        headers = {'Cookie': users[role]['cookie']}
                        if referer:
                            headers['Referer'] = referer.replace('{home}', data['home'])
                        errors, stable = send(fetch, base, '/wp-admin/comment.php?' + urlencode(query), headers)
                        if stable:
                            after = snapshot('compare')
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences']})
                    finally:
                        native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
                    if stable:
                        break
                else:
                    errors = [{'field': 'timing', 'diff': 'requests straddled a second boundary three times'}]
                rows.append({'id': name, 'passed': not errors, 'errors': errors})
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
            admin_payload.unlink(missing_ok=True)
            program_checkpoint.unlink(missing_ok=True)
    out = []
    if SUITE in suites:
        out.append({'id': SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in rows),
                    'programs': len(rows), 'differences': [row for row in rows if not row['passed']]})
    if SCREEN_SUITE in suites:
        out.append({'id': SCREEN_SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in screen_rows),
                    'programs': len(screen_rows), 'differences': [row for row in screen_rows if not row['passed']]})
    return out


def send(fetch, base, path, headers, dump=None):
    """GET the same path from both servers at once; returns (errors, stable)."""
    origins = {'reference': instance.reference_base(), 'wprs': base}
    responses = {}
    time.sleep(1.1 - time.time() % 1)
    started = int(time.time())

    def run(side):
        responses[side] = fetch(origins[side], path, dict(headers), 'GET', None)
    threads = [threading.Thread(target=run, args=(side,)) for side in origins]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if int(time.time()) != started:
        return [], False
    for side in origins:
        if side not in responses:
            raise RuntimeError('Moderation request failed')
        if dump is not None:
            dump.with_suffix(f'.{side}.html').write_text(responses[side]['body'])
    return list(differences(normalized(responses['reference']), normalized(responses['wprs']))), True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
