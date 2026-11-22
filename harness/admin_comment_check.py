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
import shutil
import subprocess
import threading
import time
from urllib.parse import urlencode

import instance
import fixed_clock
import mail_capture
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
    ('all-editor', 'editor', ''),
    ('spam-editor', 'editor', 'comment_status=spam'),
    ('all-author', 'author', ''),
    ('moderated-author', 'author', 'comment_status=moderated'),
    ('all-contributor', 'contributor', ''),
    ('all-subscriber', 'subscriber', ''),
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
    ('referer-param-backslash', 'administrator', 'trashcomment', 'delete',
     {'_wp_http_referer': '/wp-admin/edit-comments.php?s=a\\b\\\\c'}, None),
    ('bad-nonce-referer-backslash', 'administrator', 'trashcomment', None,
     {'_wp_http_referer': '/wp-admin/edit-comments.php?s=a\\b\\\\c'}, None),
    ('referer-header', 'administrator', 'spamcomment', 'delete', {}, '{home}/wp-admin/edit-comments.php?comment_status=moderated'),
    ('referer-comment-php', 'administrator', 'trashcomment', 'delete',
     {'_wp_http_referer': '/wp-admin/comment.php?action=editcomment&c=1'}, None),
    ('noredir-original', 'administrator', 'trashcomment', 'delete',
     {'noredir': '1', '_wp_original_http_referer': '/wp-admin/edit.php?post_type=page'}, '{home}/wp-admin/edit-comments.php'),
    ('editor-trash', 'editor', 'trashcomment', 'delete', {}, None),
    ('trashed-post', 'administrator', 'trashcomment', 'delete', {}, None),
    ('unknown-action', 'administrator', 'frobcomment', 'delete', {}, None),
    ('approve-notify', 'administrator', 'approvecomment', 'approve', {}, None),
    ('approve-notify-pingback', 'administrator', 'approvecomment', 'approve', {}, None),
    ('approve-notify-trackback', 'administrator', 'approvecomment', 'approve', {}, None),
    ('approve-own-post-notify', 'administrator', 'approvecomment', 'approve', {}, None),
    ('unapprove-notify', 'administrator', 'unapprovecomment', 'approve', {}, None),
    # The Moderate Comment confirmation screen and its redirects, and
    # comment_footer_die() for the moderation actions.
    ('confirm-approve-pending', 'administrator', 'approve', 'approve', {}, None),
    ('confirm-trash-approved', 'administrator', 'trash', 'delete', {}, None),
    ('confirm-dt-spam-reply', 'administrator', 'editcomment', 'delete', {'dt': 'spam'}, None),
    ('confirm-cdc-spam', 'administrator', 'cdc', 'delete', {}, None),
    ('confirm-mac-trashed', 'administrator', 'mac', 'approve', {}, None),
    ('confirm-same', 'administrator', 'approve', 'approve', {}, None),
    ('confirm-missing', 'administrator', 'delete', 'delete', {}, None),
    ('confirm-denied', 'author', 'trash', 'delete', {}, None),
    ('moderate-missing', 'administrator', 'trashcomment', 'delete', {}, None),
    ('moderate-denied', 'author', 'trashcomment', 'delete', {}, None),
]
# Captured mail each program sends on both sides (wp_set_comment_status's
# post author notification); every other program sends none.
MAIL = {'approve-notify': 1, 'approve-notify-pingback': 1, 'approve-notify-trackback': 1, 'bulk-approve-notify': 2}

# Bulk programs on edit-comments.php: (program, role, nonce kind or None, query
# items with {t0}/{t1}/{t2} for the program's comments, Referer header).
LIST = '/wp-admin/edit-comments.php'
BULK_PROGRAMS = [
    ('bulk-approve', 'administrator', 'bulk',
     [('action', 'approve'), ('delete_comments[]', '{t0}'), ('delete_comments[]', '{t1}'),
      ('_wp_http_referer', LIST + '?comment_status=moderated')], None),
    ('bulk-unapprove', 'administrator', 'bulk',
     [('action', 'unapprove'), ('delete_comments[]', '{t0}'), ('delete_comments[]', '{t1}'),
      ('_wp_http_referer', LIST + '?approved=3&comment_status=approved')], None),
    ('bulk-spam', 'administrator', 'bulk',
     [('action', 'spam'), ('delete_comments[]', '{t0}'), ('delete_comments[]', '{t1}'), ('_wp_http_referer', LIST)], None),
    ('bulk-spam-held', 'administrator', 'bulk',
     [('action', 'spam'), ('delete_comments[]', '{t1}'), ('delete_comments[]', '{t0}'), ('_wp_http_referer', LIST)], None),
    ('bulk-trash', 'administrator', 'bulk',
     [('action', 'trash'), ('delete_comments[]', '{t0}'), ('delete_comments[]', '{t1}'), ('_wp_http_referer', LIST)], None),
    ('bulk-delete', 'administrator', 'bulk',
     [('action', 'delete'), ('delete_comments[]', '{t0}'), ('delete_comments[]', '{t1}'), ('delete_comments[]', '{t2}'),
      ('_wp_http_referer', LIST + '?comment_status=trash')], None),
    ('bulk-undo-unspam', 'administrator', 'bulk',
     [('doaction', 'undo'), ('action', 'unspam'), ('ids', '{t0},{t1}')], '{home}/wp-admin/edit-comments.php?spammed=2&ids=1'),
    ('bulk-undo-untrash', 'administrator', 'bulk',
     [('doaction', 'undo'), ('action', 'untrash'), ('ids', '{t0},{t1}')], '{home}/wp-admin/edit-comments.php'),
    ('bulk-empty-trash', 'administrator', 'bulk',
     [('comment_status', 'trash'), ('pagegen_timestamp', '2030-01-01 00:00:00'), ('action', '-1'), ('delete_all', 'Empty Trash'),
      ('_wp_http_referer', LIST + '?comment_status=trash')], None),
    ('bulk-empty-spam', 'administrator', 'bulk',
     [('comment_status', 'spam'), ('pagegen_timestamp', '2030-01-01 00:00:00'), ('action', '-1'), ('delete_all', 'Empty Spam'),
      ('_wp_http_referer', LIST + '?comment_status=spam')], None),
    ('bulk-editor-trash', 'editor', 'bulk',
     [('action', 'trash'), ('delete_comments[]', '{t0}'), ('delete_comments[]', '{t1}'), ('_wp_http_referer', LIST)], None),
    ('bulk-bad-nonce', 'administrator', None,
     [('action', 'trash'), ('delete_comments[]', '{t0}'), ('_wp_http_referer', LIST)], None),
    ('bulk-unknown-action', 'administrator', 'bulk',
     [('action', 'frob'), ('delete_comments[]', '{t0}'), ('_wp_http_referer', LIST)], None),
    ('bulk-no-ids', 'administrator', 'bulk',
     [('action', 'trash'), ('_wp_http_referer', LIST + '?comment_status=all')], None),
    ('bulk-paged', 'administrator', 'bulk',
     [('action', 'trash'), ('paged', '3'), ('delete_comments[]', '{t1}'), ('_wp_http_referer', LIST + '?paged=3')], None),
    ('bulk-no-action', 'administrator', 'bulk',
     [('comment_status', 'all'), ('action', '-1'), ('s', ''), ('_wp_http_referer', LIST)], None),
    ('bulk-approve-notify', 'administrator', 'bulk',
     [('action', 'approve'), ('delete_comments[]', '{t0}'), ('delete_comments[]', '{t1}'),
      ('_wp_http_referer', LIST + '?comment_status=moderated')], None),
]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected not in (SUITE, SCREEN_SUITE):
        return []
    suites = [suite for suite in (SUITE, SCREEN_SUITE) if selected is None or selected == suite]
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'moderation-fixture-checkpoint.json'
    program_checkpoint = local / 'moderation-program-checkpoint.json'
    # Every program starts from the same post-setup state (each restores it),
    # so it is saved once; each program restores a private copy because
    # rest-write-state.php deletes the checkpoint it restores.
    setup_state = local / 'moderation-setup-checkpoint.json'
    payload = local / 'moderation-contract-private.json'
    admin_payload = local / 'moderation-admin-private.json'
    state = local / 'moderation-state-check.json'
    php = root / 'harness/php/admin-comment-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']
    snapshot_php = str(root / 'harness/php/snapshot.php')
    # The next program's checkpoint, before step and fixture transfer run in
    # the previous program's compare+restore chain.
    next_checkpoint = local / 'moderation-next-checkpoint.json'
    ready = local / 'moderation-ready-check.json'

    def chain(*steps):
        # One WP-CLI process for several harness scripts (harness/php/chain.php):
        # a WordPress boot less per step.
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))

    def checked(mode, path=state):
        result = json.loads(path.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Moderation fixture transfer differs (' + current[0] + ')')
        return result

    def prepare_program_checkpoint(target=program_checkpoint):
        target.unlink(missing_ok=True)
        fd = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'wb') as output, setup_state.open('rb') as source:
            shutil.copyfileobj(source, output)

    def oracle(mode):
        native.wp('eval-file', str(php), mode, str(payload))

    def snapshot(mode):
        native.wp('eval-file', snapshot_php, mode, str(state))
        return checked(mode)

    for stale in (payload, admin_payload, setup_state, next_checkpoint, ready):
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
        native.wp('eval-file', checkpoint_php, 'save', str(setup_state))
        with (local / 'moderation-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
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
                prepare_program_checkpoint()
                chain([php, 'screens', payload], [snapshot_php, 'transfer', state])
                checked('transfer')
                for name, role, query in SCREENS:
                    query = query.replace('{post}', str(data['ids']['published'])).replace('{page}', str(data['ids']['page']))
                    path = '/wp-admin/edit-comments.php' + ('?' + query if query else '')
                    errors, stable = [], False
                    for _attempt in range(3):
                        # A screen GET writes nothing dated: it may share the
                        # previous step's second (NORMALISE.md "Fixed clock").
                        errors, stable = send(fetch, base, path, {'Cookie': users[role]['cookie']}, distinct=False,
                                              dump=local / f'edit-comments-{name}' if os.environ.get('WPRS_DUMP') else None)
                        if stable:
                            break
                    screen_rows.append({'id': name, 'passed': stable and not errors, 'errors': errors})
                native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
            programs = [(p, r, None, n, q, h) for p, r, n, q, h in BULK_PROGRAMS] + PROGRAMS
            programs = programs if SUITE in suites else []
            # True once the previous program's chain has restored the setup
            # state, run this program's before step on it and transferred the
            # result: what this program's first attempt would run first. Its
            # checkpoint is then already in place (prepared before that chain).
            prepared = False
            for index, (name, role, action, nonce, extra, referer) in enumerate(programs):
                current[0] = name
                following = programs[index + 1][0] if index + 1 < len(programs) else None
                for _attempt in range(3):
                    restored = False
                    try:
                        if prepared:
                            prepared = False
                            data = json.loads(payload.read_text())
                            checked('transfer', ready)
                        else:
                            prepare_program_checkpoint()
                            data['case'] = {'program': name}
                            payload.write_text(json.dumps(data))
                            chain([php, 'before', payload], [snapshot_php, 'transfer', state])
                            data = json.loads(payload.read_text())
                            checked('transfer')
                        wpnonce = data['nonces'][role][nonce] if nonce else '0123456789'
                        if action is None:
                            targets = {f'{{t{i}}}': str(t) for i, t in enumerate(data.get('targets', []))}
                            items = []
                            for key, value in extra:
                                for mark, target in targets.items():
                                    value = value.replace(mark, target)
                                items.append((key, value))
                            path = LIST + '?' + urlencode([('_wpnonce', wpnonce)] + items)
                        else:
                            query = {'action': action, 'c': str(data['target']), '_wpnonce': wpnonce, **extra}
                            path = '/wp-admin/comment.php?' + urlencode(query)
                        headers = {'Cookie': users[role]['cookie']}
                        if referer:
                            headers['Referer'] = referer.replace('{home}', data['home'])
                        mail_capture.reset()
                        errors, stable = send(fetch, base, path, headers)
                        if stable:
                            errors.extend(mail_capture.compare())
                            sent = mail_capture.count()
                            if sent != MAIL.get(name, 0):
                                errors.append({'field': 'mail-count', 'expected': MAIL.get(name, 0), 'reference': sent})
                            steps = [[snapshot_php, 'compare', state], [checkpoint_php, 'restore', program_checkpoint]]
                            if following:
                                # The next program's first attempt, chained:
                                # its checkpoint (the setup state), a cache
                                # flush (the restore bypasses the object
                                # cache), its before step and its transfer.
                                prepare_program_checkpoint(next_checkpoint)
                                data['case'] = {'program': following}
                                payload.write_text(json.dumps(data))
                                steps += [[root / 'harness/php/cache-flush.php'], [php, 'before', payload],
                                          [snapshot_php, 'transfer', ready]]
                            try:
                                chain(*steps)
                            finally:
                                # The restore deletes the checkpoint it applied.
                                restored = not program_checkpoint.exists()
                            if following:
                                next_checkpoint.rename(program_checkpoint)
                                prepared = True
                            after = checked('compare')
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences']})
                    finally:
                        if not restored:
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
            setup_state.unlink(missing_ok=True)
            next_checkpoint.unlink(missing_ok=True)
            ready.unlink(missing_ok=True)
            mail_capture.reset()
    out = []
    if SUITE in suites:
        out.append({'id': SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in rows),
                    'programs': len(rows), 'differences': [row for row in rows if not row['passed']]})
    if SCREEN_SUITE in suites:
        out.append({'id': SCREEN_SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in screen_rows),
                    'programs': len(screen_rows), 'differences': [row for row in screen_rows if not row['passed']]})
    return out


def send(fetch, base, path, headers, dump=None, distinct=True):
    """GET the same path from both servers at once; returns (errors, stable)."""
    origins = {'reference': instance.reference_base(), 'wprs': base}
    responses = {}
    fixed_clock.step(distinct)
    started = int(time.time())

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
            raise RuntimeError('Moderation request failed')
        if dump is not None:
            dump.with_suffix(f'.{side}.html').write_text(responses[side]['body'])
    return list(differences(normalized(responses['reference']), normalized(responses['wprs']))), True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
