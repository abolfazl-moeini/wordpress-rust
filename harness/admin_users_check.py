"""wp-admin/users.php: PHP-vs-Rust responses for the users list and its
role-change and delete flows, with full database state after each write.

Setup reuses the role sessions of admin-screens-check.php. Extra state
(screen options, hidden columns) is written with WP-CLI's own commands, so
this suite adds no PHP to the oracle. Form nonces are read from the
reference's own pages: both servers share salts, sessions and the nonce
tick, so the reference's nonce is the one wprs must accept. Each write
program restores its checkpoint. All mutation is restricted to the named
disposable fixture databases.
"""
import json
import os
import re
import subprocess
import time
from urllib.parse import urlencode

import instance
from admin_terms_check import send

SCREEN_SUITE = 'admin:users'
WRITE_SUITE = 'admin:user-writes'

# (case, role, path) for GETs of users.php; {nonce:bulk} is the bulk-users nonce.
SCREENS = [
    ('list', 'administrator', '/wp-admin/users.php'),
    ('role-editor', 'administrator', '/wp-admin/users.php?role=editor'),
    ('role-author', 'administrator', '/wp-admin/users.php?role=author'),
    ('role-subscriber', 'administrator', '/wp-admin/users.php?role=subscriber'),
    ('role-none', 'administrator', '/wp-admin/users.php?role=none'),
    ('role-unused', 'administrator', '/wp-admin/users.php?role=contributorx'),
    ('search-login', 'administrator', '/wp-admin/users.php?s=wprs_cap'),
    ('search-email', 'administrator', '/wp-admin/users.php?s=%40example.test'),
    ('search-numeric', 'administrator', '/wp-admin/users.php?s=3'),
    ('search-stars', 'administrator', '/wp-admin/users.php?s=*edit*'),
    ('search-url', 'administrator', '/wp-admin/users.php?s=http%3A%2F%2Fnowhere.test'),
    ('search-none', 'administrator', '/wp-admin/users.php?s=nomatch'),
    ('search-role', 'administrator', '/wp-admin/users.php?s=wprs&role=author'),
    ('orderby-email-desc', 'administrator', '/wp-admin/users.php?orderby=email&order=desc'),
    ('orderby-login-asc', 'administrator', '/wp-admin/users.php?orderby=login&order=asc'),
    ('orderby-name', 'administrator', '/wp-admin/users.php?orderby=name'),
    ('orderby-unknown', 'administrator', '/wp-admin/users.php?orderby=frob&order=asc'),
    ('order-only', 'administrator', '/wp-admin/users.php?order=desc'),
    ('paged-past-end', 'administrator', '/wp-admin/users.php?paged=9'),
    ('message-promote', 'administrator', '/wp-admin/users.php?update=promote'),
    ('message-deleted-one', 'administrator', '/wp-admin/users.php?delete_count=1&update=del'),
    ('message-deleted-many', 'administrator', '/wp-admin/users.php?delete_count=3&update=del'),
    ('message-err-admin-del', 'administrator', '/wp-admin/users.php?delete_count=2&update=err_admin_del'),
    ('message-err-reassign', 'administrator', '/wp-admin/users.php?delete_count=0&update=err_missing_reassign'),
    ('message-err-admin-role', 'administrator', '/wp-admin/users.php?update=err_admin_role'),
    ('message-add', 'administrator', '/wp-admin/users.php?update=add&id=6'),
    ('message-add-no-id', 'administrator', '/wp-admin/users.php?update=add'),
    ('message-reset', 'administrator', '/wp-admin/users.php?reset_count=0&update=resetpassword'),
    ('message-remove', 'administrator', '/wp-admin/users.php?update=remove'),
    ('message-unknown', 'administrator', '/wp-admin/users.php?update=frob'),
    ('editor', 'editor', '/wp-admin/users.php'),
    ('author', 'author', '/wp-admin/users.php'),
    ('subscriber', 'subscriber', '/wp-admin/users.php'),
    ('search-redirect', 'administrator',
     '/wp-admin/users.php?s=wprs&_wpnonce={nonce:bulk}&_wp_http_referer=%2Fwp-admin%2Fusers.php&action=-1&new_role=&action2=-1&new_role2='),
    ('delete-screen-one', 'administrator', '/wp-admin/users.php?action=delete&user=9&_wpnonce={nonce:bulk}'),
    ('delete-screen-content', 'administrator', '/wp-admin/users.php?action=delete&user=4&_wpnonce={nonce:bulk}'),
    ('delete-screen-many', 'administrator',
     '/wp-admin/users.php?_wpnonce={nonce:bulk}&action=delete&users%5B%5D=1&users%5B%5D=4&users%5B%5D=9&users%5B%5D=5'),
    ('delete-screen-self', 'administrator', '/wp-admin/users.php?action=delete&user=1&_wpnonce={nonce:bulk}'),
    ('delete-screen-error', 'administrator',
     '/wp-admin/users.php?action=delete&users%5B%5D=9&error=true&_wpnonce={nonce:bulk}'),
    ('delete-screen-bad-nonce', 'administrator', '/wp-admin/users.php?action=delete&user=9&_wpnonce=0123456789'),
    ('delete-screen-nobody', 'administrator', '/wp-admin/users.php?action=delete&_wpnonce={nonce:bulk}'),
    ('remove-action', 'administrator', '/wp-admin/users.php?action=remove&user=9&_wpnonce={nonce:bulk}'),
]

# Compared after the screen options phase: four users per page and two
# hidden columns for the administrator.
OPTION_SCREENS = [
    ('per-page', 'administrator', '/wp-admin/users.php'),
    ('per-page-2', 'administrator', '/wp-admin/users.php?paged=2'),
    ('per-page-3', 'administrator', '/wp-admin/users.php?paged=3'),
    ('per-page-past-end', 'administrator', '/wp-admin/users.php?paged=4'),
    ('per-page-search', 'administrator', '/wp-admin/users.php?s=wprs&paged=2&orderby=email&order=asc'),
    ('per-page-excerpt', 'administrator', '/wp-admin/users.php?role=author', 'posts_list_mode%3Dexcerpt'),
]


def promote(users, role, extra=()):
    fields = [('_wpnonce', '{nonce:bulk}'), ('_wp_http_referer', '/wp-admin/users.php'), ('action', '-1'),
              ('new_role', role), ('changeit', 'Change'), *[('users[]', str(u)) for u in users],
              ('action2', '-1'), ('new_role2', '')]
    overrides = dict(extra)
    return '/wp-admin/users.php?' + urlencode([(k, overrides.pop(k, v)) for k, v in fields] + list(overrides.items()),
                                              safe='{}:')


def dodelete(users, options, reassign=(), nonce='{nonce:delete}'):
    fields = [('_wpnonce', nonce), ('_wp_http_referer', '/wp-admin/users.php?action=delete&user=%d' % users[0])]
    fields += [('users[]', str(u)) for u in users]
    fields += [('delete_option[%d]' % u, o) for u, o in options]
    fields += [('reassign_user[%d]' % u, str(r)) for u, r in reassign]
    fields += [('action', 'dodelete'), ('submit', 'Confirm Deletion')]
    return fields


# (program, role, method, path, form)
PROGRAMS = [
    ('promote-editor', 'administrator', 'GET', promote([6, 9], 'editor'), None),
    ('promote-none', 'administrator', 'GET', promote([6], 'none'), None),
    ('promote-same-role', 'administrator', 'GET', promote([3], 'editor'), None),
    ('promote-multi-role', 'administrator', 'GET', promote([8, 10], 'contributor'), None),
    ('promote-self-subscriber', 'administrator', 'GET', promote([1, 6], 'subscriber'), None),
    ('promote-self-editor-ok', 'administrator', 'GET', promote([1], 'administrator'), None),
    ('promote-self-none', 'administrator', 'GET', promote([1], 'none'), None),
    ('promote-bad-role', 'administrator', 'GET', promote([6], 'frob'), None),
    ('promote-empty-role', 'administrator', 'GET', promote([6], ''), None),
    ('promote-no-users', 'administrator', 'GET', promote([], 'editor'), None),
    ('promote-bad-nonce', 'administrator', 'GET', promote([6], 'editor', [('_wpnonce', '0123456789')]), None),
    ('dodelete-no-content', 'administrator', 'POST', '/wp-admin/users.php', dodelete([9], [(9, 'delete')])),
    ('dodelete-reassign', 'administrator', 'POST', '/wp-admin/users.php',
     dodelete([4], [(4, 'reassign')], [(4, 3)])),
    ('dodelete-many', 'administrator', 'POST', '/wp-admin/users.php',
     dodelete([9, 5, 1], [(9, 'delete'), (5, 'reassign')], [(5, 2)])),
    ('dodelete-missing-reassign', 'administrator', 'POST', '/wp-admin/users.php',
     dodelete([4, 9], [(4, 'reassign'), (9, 'delete')], [(4, '')])),
    ('dodelete-other-option', 'administrator', 'POST', '/wp-admin/users.php', dodelete([9], [(9, 'frob')])),
    ('dodelete-no-option', 'administrator', 'POST', '/wp-admin/users.php', dodelete([9, 4], [])),
    ('dodelete-no-users', 'administrator', 'POST', '/wp-admin/users.php',
     [('_wpnonce', '{nonce:delete}'), ('action', 'dodelete')]),
    ('dodelete-bad-nonce', 'administrator', 'POST', '/wp-admin/users.php',
     dodelete([9], [(9, 'delete')], nonce='0123456789')),
    ('resetpassword-self', 'administrator', 'GET', '/wp-admin/users.php?action=resetpassword&users=1&_wpnonce={nonce:bulk}', None),
    ('resetpassword-none', 'administrator', 'GET', '/wp-admin/users.php?action=resetpassword&_wpnonce={nonce:bulk}', None),
    ('doremove', 'administrator', 'POST', '/wp-admin/users.php',
     [('_wpnonce', '{nonce:remove}'), ('users[]', '9'), ('action', 'doremove')]),
]


def resolve(value, nonces):
    return re.sub(r'\{nonce:([a-z]+)\}', lambda m: nonces[m.group(1)], value)


def scrape(fetch, path, headers, field='_wpnonce'):
    """A nonce field's value from the reference's own page."""
    page = fetch(instance.reference_base(), path, dict(headers))
    found = re.search(r'name="%s" value="([0-9a-f]+)"' % re.escape(field), page['body'])
    if not found:
        raise RuntimeError(f'No {field} on the reference page {path}')
    return found.group(1)


def cases(native, root, local, binary, config, selected, fetch):
    suites = [suite for suite in (SCREEN_SUITE, WRITE_SUITE) if selected is None or selected == suite]
    if not suites:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'users-fixture-checkpoint.json'
    program_checkpoint = local / 'users-program-checkpoint.json'
    admin_payload = local / 'users-admin-private.json'
    state = local / 'users-state-check.json'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def snapshot(mode):
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), mode, str(state))
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Users screen fixture transfer differs (' + current[0] + ')')
        return result

    admin_payload.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    screen_rows, rows = [], []
    server = None
    try:
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        users = json.loads(admin_payload.read_text())['users']
        snapshot('transfer')
        with (local / 'users-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log)
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Users screen target exited; inspect users-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Users screen target did not become ready')
            admin = {'Cookie': users['administrator']['cookie']}
            nonces = {'bulk': scrape(fetch, '/wp-admin/users.php', admin)}
            nonces['delete'] = scrape(fetch, resolve('/wp-admin/users.php?action=delete&user=9&_wpnonce={nonce:bulk}',
                                                     nonces), admin)
            # No reference screen prints a remove-users nonce on a single
            # site; a stale value exercises the nonce failure.
            nonces['remove'] = '0123456789'

            def screens(items):
                for name, role, path, *settings in items:
                    cookie = users[role]['cookie']
                    if settings:
                        cookie = re.sub(r'(wp-settings-\d+=)[^;]*', lambda m: m.group(1) + settings[0], cookie)
                    errors, stable = [], False
                    for _attempt in range(3):
                        errors, stable = send(fetch, base, resolve(path, nonces), {'Cookie': cookie},
                                              dump=local / f'users-{name}' if os.environ.get('WPRS_DUMP') else None)
                        if stable:
                            break
                    screen_rows.append({'id': name, 'passed': stable and not errors, 'errors': errors})

            if SCREEN_SUITE in suites:
                current[0] = 'screens'
                screens(SCREENS)
                after = snapshot('compare')
                if not after['passed']:
                    screen_rows.append({'id': 'screens-database-state', 'passed': False,
                                        'errors': [{'field': 'database-state', 'differences': after['differences']}]})
                current[0] = 'screen options'
                native.wp('eval-file', checkpoint_php, 'save', str(program_checkpoint))
                try:
                    native.wp('user', 'meta', 'update', '1', 'wp_users_per_page', '4')
                    native.wp('user', 'meta', 'update', '1', 'manageuserscolumnshidden', '["email","role"]',
                              '--format=json')
                    snapshot('transfer')
                    screens(OPTION_SCREENS)
                finally:
                    native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
                    snapshot('transfer')
            for name, role, method, path, form in (PROGRAMS if WRITE_SUITE in suites else []):
                current[0] = name
                for _attempt in range(3):
                    native.wp('eval-file', checkpoint_php, 'save', str(program_checkpoint))
                    try:
                        snapshot('transfer')
                        headers = {'Cookie': users[role]['cookie']}
                        body = None
                        if form is not None:
                            body = urlencode([(key, resolve(value, nonces)) for key, value in form]).encode()
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                        errors, stable = send(fetch, base, resolve(path, nonces), headers, method, body,
                                              dump=local / f'user-write-{name}' if os.environ.get('WPRS_DUMP') else None)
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
            admin_payload.unlink(missing_ok=True)
            program_checkpoint.unlink(missing_ok=True)
            pristine.unlink(missing_ok=True)
    out = []
    if WRITE_SUITE in suites:
        out.append({'id': WRITE_SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in rows),
                    'programs': len(rows), 'differences': [row for row in rows if not row['passed']]})
    if SCREEN_SUITE in suites:
        out.append({'id': SCREEN_SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in screen_rows),
                    'programs': len(screen_rows), 'differences': [row for row in screen_rows if not row['passed']]})
    return out


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SCREEN_SUITE)
