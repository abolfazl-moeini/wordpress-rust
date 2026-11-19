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
    # user-edit.php and user-new.php up to their forms.
    ('edit-missing-user', 'administrator', '/wp-admin/user-edit.php?user_id=9999'),
    ('edit-no-user', 'administrator', '/wp-admin/user-edit.php'),
    ('edit-editor', 'editor', '/wp-admin/user-edit.php?user_id=6'),
    ('edit-author-admin', 'author', '/wp-admin/user-edit.php?user_id=1'),
    ('new-editor', 'editor', '/wp-admin/user-new.php'),
    ('new-subscriber', 'subscriber', '/wp-admin/user-new.php'),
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


def edit(user, extra=(), nonce=None, drop=()):
    """The user-edit.php form for another user, as a browser posts it."""
    fields = [('_wpnonce', nonce or '{nonce:edit%d}' % user),
              ('_wp_http_referer', '/wp-admin/user-edit.php?user_id=%d' % user),
              ('admin_color', 'fresh'), ('admin_bar_front', '1'), ('locale', 'site-default'),
              ('role', 'subscriber'), ('first_name', 'Sub'), ('last_name', 'Scriber'), ('nickname', 'wprs_subscriber'),
              ('display_name', 'Sub Scriber'), ('email', 'wprs_subscriber@example.test'), ('url', 'https://sub.example.test/'),
              ('description', 'About <b>me</b> & <script>x</script>'), ('pass1', ''), ('pass2', ''),
              ('action', 'update'), ('user_id', str(user)), ('submit', 'Update User')]
    overrides = dict(extra)
    return [(k, overrides.pop(k, v)) for k, v in fields if k not in drop] + list(overrides.items())


def profile(extra=(), nonce='{nonce:profile}'):
    """The profile.php form of the author, as a browser posts it."""
    fields = [('_wpnonce', nonce), ('_wp_http_referer', '/wp-admin/profile.php'), ('from', 'profile'),
              ('checkuser_id', '4'), ('admin_color', 'blue'), ('comment_shortcuts', 'true'), ('locale', 'site-default'),
              ('first_name', 'Au'), ('last_name', "O'Thor"), ('nickname', 'Author "nick"'),
              ('display_name', 'Au'), ('email', 'wprs_author@example.test'), ('url', 'author.example.test/path'),
              ('description', 'Bio with C:\\dir and <a href="https://x.test/" rel="nofollow">a link</a>'),
              ('pass1', ''), ('pass2', ''), ('action', 'update'), ('user_id', '4'), ('submit', 'Update Profile')]
    overrides = dict(extra)
    return [(k, overrides.pop(k, v)) for k, v in fields] + list(overrides.items())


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
    ('dodelete-draft-content', 'administrator', 'POST', '/wp-admin/users.php', dodelete([3], [(3, 'delete')])),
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
    ('edit-user', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6)),
    ('edit-user-role-editor', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('role', 'editor')])),
    ('edit-user-no-role', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('role', '')])),
    ('edit-user-bad-role', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('role', 'frob')])),
    ('edit-user-quotes', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('first_name', 'O\'Neil "Q" \\ x'), ('last_name', '<em>Last</em>'), ('display_name', 'O\'Neil "Q"'),
              ('description', 'It\'s "quoted" C:\\x <a href="http://x.test/" title="t">l</a>')])),
    ('edit-user-url-scheme', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('url', 'sub.example.test/a b')])),
    ('edit-user-clear-url', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('url', 'http://')])),
    ('edit-user-empty-names', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('first_name', ''), ('last_name', '0'), ('display_name', ''), ('description', '')])),
    ('edit-user-flags', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('rich_editing', 'false'), ('syntax_highlighting', 'false'), ('infinite_scrolling', 'false'),
              ('comment_shortcuts', 'true'), ('admin_color', 'mid<night>')], drop=('admin_bar_front',))),
    ('edit-user-minimal', 'administrator', 'POST', '/wp-admin/user-edit.php',
     [(k, v) for k, v in edit(6) if k in ('_wpnonce', 'action', 'user_id', 'nickname', 'email')]),
    ('edit-user-multi-role', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(8, [('nickname', 'multi'),
     ('email', 'wprs_cap_multi@example.test'), ('role', 'author')])),
    ('edit-self-demote', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(1, [('role', 'subscriber'), ('nickname', 'wprs_admin'), ('email', 'reference@example.test')])),
    ('edit-user-referer', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('wp_http_referer', '/wp-admin/users.php?role=subscriber&update=promote&paged=1&user_id=3')])),
    ('edit-user-referer-query', 'administrator', 'POST',
     '/wp-admin/user-edit.php?wp_http_referer=%2Fwp-admin%2Fusers.php%3Fs%3Dwprs%26orderby%3Demail', edit(6)),
    ('edit-user-bad-nonce', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, nonce='0123456789')),
    ('edit-user-missing', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(9999)),
    ('profile-author', 'author', 'POST', '/wp-admin/profile.php', profile()),
    ('profile-author-bad-nonce', 'author', 'POST', '/wp-admin/profile.php', profile(nonce='0123456789')),
    ('new-user-bad-nonce', 'administrator', 'POST', '/wp-admin/user-new.php',
     [('action', 'createuser'), ('_wpnonce_create-user', '0123456789'), ('user_login', 'x'), ('email', 'x@example.test')]),
    ('new-user-editor', 'editor', 'POST', '/wp-admin/user-new.php',
     [('action', 'createuser'), ('_wpnonce_create-user', '0123456789')]),
]


def resolve(value, nonces):
    return re.sub(r'\{nonce:([a-z0-9]+)\}', lambda m: nonces[m.group(1)], value)


def scrape(fetch, path, headers, field='_wpnonce'):
    """A nonce field's value from the reference's own page."""
    page = fetch(instance.reference_base(), path, dict(headers))
    found = re.search(r'name="%s" value="([0-9a-f]+)"' % re.escape(field), page['body'])
    if not found:
        raise RuntimeError(f'No {field} on the reference page {path}')
    return found.group(1)


def user_nonces(fetch, users, nonces):
    """The users.php, user-edit.php and profile.php form nonces."""
    admin = {'Cookie': users['administrator']['cookie']}
    nonces['bulk'] = scrape(fetch, '/wp-admin/users.php', admin)
    nonces['delete'] = scrape(fetch, resolve('/wp-admin/users.php?action=delete&user=9&_wpnonce={nonce:bulk}',
                                             nonces), admin)
    for user in (1, 6, 8):
        nonces['edit%d' % user] = scrape(fetch, '/wp-admin/user-edit.php?user_id=%d' % user, admin)
    nonces['edit9999'] = '0123456789'
    nonces['profile'] = scrape(fetch, '/wp-admin/profile.php', {'Cookie': users['author']['cookie']})
    # No reference screen prints a remove-users nonce on a single site; a
    # stale value exercises the nonce failure.
    nonces['remove'] = '0123456789'


def screen_options(native):
    """Four users per page and two hidden columns for the administrator."""
    native.wp('user', 'meta', 'update', '1', 'wp_users_per_page', '4')
    native.wp('user', 'meta', 'update', '1', 'manageuserscolumnshidden', '["email","role"]', '--format=json')


def cases(native, root, local, binary, config, selected, fetch):
    return run(native, root, local, binary, config, selected, fetch, name='users', screen_suite=SCREEN_SUITE,
               write_suite=WRITE_SUITE, screen_list=SCREENS, option_screens=OPTION_SCREENS,
               option_setup=screen_options, programs=PROGRAMS, nonce_setup=user_nonces)


def run(native, root, local, binary, config, selected, fetch, *, name, screen_suite, write_suite, screen_list,
        option_screens, option_setup, programs, nonce_setup):
    """Screens, then screens after `option_setup`, then write programs with
    database-state comparison; each against a fresh fixture transfer."""
    prefix = name
    SCREEN_SUITE, WRITE_SUITE, SCREENS, OPTION_SCREENS, PROGRAMS = (
        screen_suite, write_suite, screen_list, option_screens, programs)
    suites = [suite for suite in (SCREEN_SUITE, WRITE_SUITE) if selected is None or selected == suite]
    if not suites:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / f'{name}-fixture-checkpoint.json'
    program_checkpoint = local / f'{name}-program-checkpoint.json'
    admin_payload = local / f'{name}-admin-private.json'
    state = local / f'{name}-state-check.json'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def snapshot(mode):
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), mode, str(state))
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError(f'{name} screen fixture transfer differs (' + current[0] + ')')
        return result

    admin_payload.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    screen_rows, rows = [], []
    server = None
    try:
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        users = json.loads(admin_payload.read_text())['users']
        # The edit forms list downloadable languages: a stored empty list
        # keeps the reference from asking wordpress.org (SPEC 6.21).
        native.wp('option', 'update', '_site_transient_timeout_available_translations', '2000000000', '--autoload=no')
        native.wp('option', 'update', '_site_transient_available_translations', '[]', '--format=json', '--autoload=no')
        snapshot('transfer')
        with (local / f'{name}-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log)
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError(f'{name} screen target exited; inspect {name}-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError(f'{name} screen target did not become ready')
            nonces = {}
            nonce_setup(fetch, users, nonces)
            # Rendering the edit forms fills the reference's block style
            # caches; start the comparisons from equal databases again.
            snapshot('transfer')

            def screens(items):
                for case, role, path, *settings in items:
                    cookie = users[role]['cookie']
                    if settings:
                        cookie = re.sub(r'(wp-settings-\d+=)[^;]*', lambda m: m.group(1) + settings[0], cookie)
                    errors, stable = [], False
                    for _attempt in range(3):
                        errors, stable = send(fetch, base, resolve(path, nonces), {'Cookie': cookie},
                                              dump=local / f'{prefix}-{case}' if os.environ.get('WPRS_DUMP') else None)
                        if stable:
                            break
                    screen_rows.append({'id': case, 'passed': stable and not errors, 'errors': errors})

            if SCREEN_SUITE in suites:
                current[0] = 'screens'
                screens(SCREENS)
                after = snapshot('compare')
                if not after['passed'] and os.environ.get('WPRS_DEBUG_DUMP'):
                    import subprocess as sp
                    for db in ('wprs_reference_w90e65a62', 'wprs_test_w90e65a62'):
                        sp.run(f"/Users/cullen/developer/wordpress-rust/harness/.local/tools/mysql-8.0.40-macos14-arm64/bin/mysql --defaults-file=/Users/cullen/developer/wordpress-rust/harness/.local/root.cnf {db} -e 'select option_name, option_value, autoload from wp_options order by option_name' > {local}/dbg-{db}.txt 2>&1", shell=True)
                if not after['passed']:
                    screen_rows.append({'id': 'screens-database-state', 'passed': False,
                                        'errors': [{'field': 'database-state', 'differences': after['differences']}]})
                current[0] = 'screen options'
                native.wp('eval-file', checkpoint_php, 'save', str(program_checkpoint))
                try:
                    option_setup(native)
                    snapshot('transfer')
                    screens(OPTION_SCREENS)
                finally:
                    native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
                    snapshot('transfer')
            # A program may carry a sixth element: a setup step run on the
            # reference (with the users payload) before the fixture transfer,
            # or a dict of options: 'setup' (that step), 'after' (follow-up
            # (role, path) GETs sent to both servers once the program's own
            # request is answered; their differences are reported too) and
            # 'before_compare' (a step run before the state comparison).
            for case, role, method, path, form, *extra in (PROGRAMS if WRITE_SUITE in suites else []):
                current[0] = case
                options = extra[0] if extra and isinstance(extra[0], dict) else {'setup': extra[0] if extra else None}
                for _attempt in range(3):
                    native.wp('eval-file', checkpoint_php, 'save', str(program_checkpoint))
                    try:
                        if options.get('setup'):
                            options['setup'](native, users)
                        snapshot('transfer')
                        headers = {'Cookie': users[role]['cookie']}
                        body = None
                        if form is not None:
                            body = urlencode([(key, resolve(value, nonces)) for key, value in form]).encode()
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                        errors, stable = send(fetch, base, resolve(path, nonces), headers, method, body,
                                              dump=local / f'{prefix}-write-{case}' if os.environ.get('WPRS_DUMP') else None)
                        for index, (next_role, next_path) in enumerate(options.get('after', [])):
                            if not stable:
                                break
                            more, stable = send(fetch, base, resolve(next_path, nonces),
                                                {'Cookie': users[next_role]['cookie']},
                                                dump=local / f'{prefix}-write-{case}-after{index}'
                                                if os.environ.get('WPRS_DUMP') else None)
                            errors.extend({**error, 'request': next_path} for error in more)
                        if stable and options.get('before_compare'):
                            options['before_compare'](native)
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
                rows.append({'id': case, 'passed': not errors, 'errors': errors})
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
