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
nonce tick, so each pair of requests runs concurrently on one fixed second
(harness/fixed_clock.py; without the shim, just after a second boundary).
Read-only screens may share a second; form posts each get a later one.
Nothing is normalized beyond the shared comparator: a pair that straddles a
second fails.
"""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import re
import subprocess
import time

import fixed_clock
import instance
import mail_capture
from compare import differences, normalized

ROLES = ['administrator', 'editor', 'author', 'contributor', 'subscriber']
# Screens and the roles that see them; the others get the access-denied page.
PATHS = ['/wp-admin/tools.php', '/wp-admin/', '/wp-admin/index.php', '/wp-admin/edit.php',
         '/wp-admin/edit.php?post_type=page',
         # edit.php query arguments: status views, sorting, search, filters, paging.
         '/wp-admin/edit.php?post_status=publish', '/wp-admin/edit.php?post_status=draft',
         '/wp-admin/edit.php?post_status=pending', '/wp-admin/edit.php?post_status=private',
         '/wp-admin/edit.php?post_status=future', '/wp-admin/edit.php?post_status=trash',
         '/wp-admin/edit.php?all_posts=1', '/wp-admin/edit.php?show_sticky=1',
         '/wp-admin/edit.php?orderby=title&order=asc', '/wp-admin/edit.php?orderby=comment_count&order=desc',
         '/wp-admin/edit.php?s=Harness', '/wp-admin/edit.php?s=nothing-matches',
         '/wp-admin/edit.php?cat=2', '/wp-admin/edit.php?category_name=uncategorized',
         '/wp-admin/edit.php?tag=wprs-tag', '/wp-admin/edit.php?author=4', '/wp-admin/edit.php?m=202402',
         '/wp-admin/edit.php?paged=1', '/wp-admin/edit.php?paged=3',
         '/wp-admin/edit.php?post_type=page&post_status=draft', '/wp-admin/edit.php?post_type=page&post_status=trash',
         '/wp-admin/edit.php?post_type=page&orderby=title&order=desc', '/wp-admin/edit.php?post_type=page&s=Harness',
         '/wp-admin/edit.php?post_type=page&paged=2',
         '/wp-admin/edit.php?trashed=1&post_type=post&ids=1',
         '/wp-admin/edit.php?trashed=2&ids=1,2',
         '/wp-admin/edit.php?untrashed=1&ids=1',
         '/wp-admin/edit.php?updated=1&locked=1&deleted=2&skipped=1&post_type=page',
         '/wp-admin/options-reading.php', '/wp-admin/options-permalink.php', '/wp-admin/media-new.php',
         # The Media Library grid: the default mode, the mode switch (stored
         # as a user option) and the search box value.
         '/wp-admin/upload.php', '/wp-admin/upload.php?mode=grid', '/wp-admin/upload.php?s=pixel%20%22q%22',
         # The list mode (WP_Media_List_Table): switched to, then remembered,
         # with its filters, sorting, search, date, paging and author views.
         '/wp-admin/upload.php?mode=list', '/wp-admin/upload.php',
         '/wp-admin/upload.php?mode=list&attachment-filter=detached', '/wp-admin/upload.php?attachment-filter=mine',
         '/wp-admin/upload.php?attachment-filter=post_mime_type:image', '/wp-admin/upload.php?attachment-filter=trash',
         '/wp-admin/upload.php?orderby=title&order=asc', '/wp-admin/upload.php?s=att-self',
         '/wp-admin/upload.php?s=nothing-matches', '/wp-admin/upload.php?m=200101', '/wp-admin/upload.php?paged=2',
         '/wp-admin/upload.php?author=4',
         # The deprecated media.php redirects, and the grid they lead to (the
         # list mode is remembered from the paths above, so switch back).
         '/wp-admin/media.php', '/wp-admin/media.php?action=edit&attachment_id=7',
         '/wp-admin/media.php?action=editattachment', '/wp-admin/media.php?action=other',
         '/wp-admin/upload.php?mode=grid&item=7&error=deprecated']

# Screens compared for some roles only: the menu-level denial of General
# Settings (its form for administrators is not ported yet).
ROLE_PATHS = [('/wp-admin/options-general.php', ['editor', 'author', 'contributor', 'subscriber'])]

# Compared after a second setup phase adds nested, orphaned and paginated
# pages, edit locks and a featured image (admin-screens-check.php hierarchy).
HIERARCHY_PATHS = ['/wp-admin/edit.php', '/wp-admin/edit.php?post_type=page', '/wp-admin/edit.php?post_type=page&paged=2',
                   '/wp-admin/edit.php?post_type=page&orderby=title&order=asc', '/wp-admin/edit.php?post_type=page&s=child',
                   '/wp-admin/edit.php?post_type=page&post_status=trash']

# Settings form posts (options.php), after the other phases, with a final
# database-state comparison: (case name, roles, nonce valid).
FORMS = [('general', ROLES, True), ('general-bad-nonce', ['administrator'], False), ('reading', ROLES, True),
         ('general-new-admin-email', ['administrator'], True)]
# The address the new-admin-email form requests (a reserved test domain;
# mail is only captured, never sent).
NEW_ADMIN_EMAIL = 'wprs-new-admin@example.test'
# After the forms: (case name, method, path, mail expected). The wrong hash
# and the dismissal change nothing visible but the options; the second
# request mails a fresh hash (proven as above) that the confirmation then
# uses, which mails the old address.
ADMIN_EMAIL_STEPS = [
    ('confirm-wrong-hash', 'GET', '/wp-admin/options.php?adminhash=0123456789abcdef0123456789abcdef', None),
    ('dismiss', 'GET', '/wp-admin/options.php?dismiss=new_admin_email&_wpnonce={nonce}', None),
    ('request-again', 'POST', '/wp-admin/options.php', 'hash'),
    ('confirm', 'GET', '/wp-admin/options.php?adminhash={hash}', 'notice'),
]
# The permalink settings form (options-permalink.php), last: a custom
# structure with a category base, the settings-updated screen (which
# flushes the regenerated rewrite rules), a stale nonce, then a default
# structure and back to plain. (case name, method, path, form fields).
PERMALINK_STEPS = [
    ('custom', 'POST', '/wp-admin/options-permalink.php',
     {'selection': 'custom', 'permalink_structure': '//%postname%#/', 'category_base': 'topics//x', 'tag_base': ''}),
    ('custom-screen', 'GET', '/wp-admin/options-permalink.php?settings-updated=true', None),
    # The regenerated rules route a category archive under the base.
    ('custom-category-archive', 'GET', '/topics/x/uncategorized/', None),
    ('bad-nonce', 'POST', '/wp-admin/options-permalink.php',
     {'selection': '', 'permalink_structure': '', 'category_base': '', 'tag_base': ''}),
    ('day-name', 'POST', '/wp-admin/options-permalink.php',
     {'selection': '/index.php/%year%/%monthnum%/%day%/%postname%/', 'permalink_structure': '/ignored/%postname%/',
      'category_base': '', 'tag_base': 'labels'}),
    ('day-name-screen', 'GET', '/wp-admin/options-permalink.php?settings-updated=true', None),
    ('day-name-tag-archive', 'GET', '/index.php/labels/wprs-tag/', None),
    ('plain', 'POST', '/wp-admin/options-permalink.php',
     {'selection': '', 'permalink_structure': '', 'category_base': '', 'tag_base': ''}),
    ('plain-screen', 'GET', '/wp-admin/options-permalink.php', None),
]
ADMINHASH = re.compile(rb'options\.php\?adminhash=([0-9a-f]{32})')
# Screens compared after the form posts: the settings-updated notice reads and
# deletes the settings_errors transient the save left.
AFTER_FORMS_PATHS = [('/wp-admin/options-reading.php?settings-updated=true', ['administrator', 'editor'])]


def reading_form(nonce):
    from urllib.parse import urlencode
    return urlencode({'option_page': 'reading', 'action': 'update', '_wpnonce': nonce,
                      '_wp_http_referer': '/wp-admin/options-reading.php', 'show_on_front': 'page',
                      'page_on_front': '12', 'page_for_posts': '2', 'posts_per_page': '5', 'posts_per_rss': '7',
                      'rss_use_excerpt': '1', 'blog_public': '0', 'submit': 'Save Changes'}).encode()


def general_form(options, nonce, admin_email=None):
    from urllib.parse import urlencode
    return urlencode({'option_page': 'general', 'action': 'update', '_wpnonce': nonce,
                      '_wp_http_referer': '/wp-admin/options-general.php', 'blogname': 'Harness saved title',
                      'blogdescription': 'Saved & <tagline>', 'site_icon': '0', 'siteurl': options['siteurl'],
                      'home': options['home'], 'new_admin_email': admin_email or options['admin_email'], 'users_can_register': '1',
                      'default_role': 'author', 'WPLANG': '', 'timezone_string': 'UTC+8',
                      'date_format': '\\c\\u\\s\\t\\o\\m', 'date_format_custom': 'j F Y', 'time_format': 'H:i',
                      'time_format_custom': 'H:i', 'start_of_week': '0', 'submit': 'Save Changes'}).encode()


def admin_email_mail(native, root, local, expected, hashes_out=None):
    """Compare the mail a settings save sent. The admin email change mails
    a random confirmation hash: each side's emailed hash is proven against
    its stored adminhash (harness/php/admin-email-check.php), the target's
    row is aligned to the reference's and the target's hash is replaced by
    the reference's in its message before comparison."""
    errors = []
    hashes = {}
    if expected == 'hash':
        for side, path in (('reference', mail_capture.REFERENCE), ('wprs', mail_capture.TARGET)):
            found = [ADMINHASH.search(entry['message']) for entry in mail_capture.read(path)]
            found = [match.group(1).decode() for match in found if match]
            hashes[side] = found[0] if len(found) == 1 else None
        if None in hashes.values():
            errors.append({'field': 'adminhash', 'diff': 'no single confirmation link in captured mail',
                           'found': {side: value is not None for side, value in hashes.items()}})
        else:
            payload = local / 'admin-email-private.json'
            payload.unlink(missing_ok=True)
            fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
            with os.fdopen(fd, 'w') as output:
                json.dump({'hashes': hashes, 'email': NEW_ADMIN_EMAIL}, output)
            try:
                native.wp('eval-file', str(root / 'harness/php/admin-email-check.php'), 'prove', str(payload))
                verified = json.loads(payload.read_text())['verified']
            finally:
                payload.unlink(missing_ok=True)
            if not all(verified.values()):
                errors.append({'field': 'adminhash', 'verified': verified})

    def substitute(side, entry, _errors):
        if side == 'wprs' and hashes.get('wprs') and hashes.get('reference'):
            entry = {**entry, 'message': entry['message'].replace(hashes['wprs'].encode(),
                                                                  hashes['reference'].encode())}
        return entry
    errors += mail_capture.compare(substitute)
    counts = (len(mail_capture.read(mail_capture.REFERENCE)), len(mail_capture.read(mail_capture.TARGET)))
    if counts != ((1, 1) if expected else (0, 0)):
        errors.append({'field': 'mail-count', 'diff': f'reference {counts[0]}, wprs {counts[1]}'})
    mail_capture.reset()
    if hashes_out is not None:
        hashes_out.update(hashes)
    return errors


def cases(native, root, local, binary, config, selected, fetch):
    ids = [f'admin:screen:{role}:{path}' for path, roles in [(p, ROLES) for p in PATHS] + ROLE_PATHS for role in roles]
    ids += [f'admin:hierarchy:{role}:{path}' for path in HIERARCHY_PATHS for role in ROLES]
    ids += [f'admin:form:{role}:{name}' for name, roles, _ in FORMS for role in roles]
    ids += [f'admin:screen:{role}:{path}' for path, roles in AFTER_FORMS_PATHS for role in roles]
    ids += [f'admin:email:administrator:{name}' for name, *_ in ADMIN_EMAIL_STEPS]
    ids += [f'admin:permalink:administrator:{name}' for name, *_ in PERMALINK_STEPS]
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
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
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
                for path, roles in [(p, ROLES) for p in PATHS] + ROLE_PATHS:
                    for role in roles:
                        case_id = f'admin:screen:{role}:{path}'
                        if selected is not None and selected != case_id:
                            continue
                        headers = {'Cookie': users[role]['cookie'], 'User-Agent': 'wprs-harness-admin'}
                        fixed_clock.step(distinct=False)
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
            hierarchy = [f'admin:hierarchy:{role}:{path}' for path in HIERARCHY_PATHS for role in ROLES]
            if selected is None or selected in hierarchy:
                native.wp('eval-file', str(php), 'hierarchy', str(payload))
                native.wp('eval-file', str(root / 'harness/php/snapshot.php'), 'transfer', str(state))
                if not json.loads(state.read_text())['passed']:
                    raise RuntimeError('Admin hierarchy fixture transfer differs')
                second = []
                with ThreadPoolExecutor(2) as pool:
                    for path in HIERARCHY_PATHS:
                        for role in ROLES:
                            case_id = f'admin:hierarchy:{role}:{path}'
                            if selected is not None and selected != case_id:
                                continue
                            headers = {'Cookie': users[role]['cookie'], 'User-Agent': 'wprs-harness-admin'}
                            fixed_clock.step(distinct=False)
                            reference, actual = pool.map(lambda origin: fetch(origin, path, headers),
                                                         [instance.reference_base(), base])
                            diffs = differences(normalized(reference), normalized(actual))
                            second.append({'id': case_id, 'kind': 'admin', 'passed': not diffs, 'path': path,
                                           'reference_status': reference['status'], 'wprs_status': actual['status'],
                                           'differences': diffs})
                native.wp('eval-file', str(root / 'harness/php/snapshot.php'), 'compare', str(state))
                snapshot = json.loads(state.read_text())
                if not snapshot['passed']:
                    for row in second:
                        row['passed'] = False
                        row['differences'].append({'field': 'database-state', 'differences': snapshot['differences']})
                results.extend(second)
            forms = [f'admin:form:{role}:{name}' for name, roles, _ in FORMS for role in roles]
            forms += [f'admin:screen:{role}:{path}' for path, roles in AFTER_FORMS_PATHS for role in roles]
            forms += [f'admin:email:administrator:{name}' for name, *_ in ADMIN_EMAIL_STEPS]
            forms += [f'admin:permalink:administrator:{name}' for name, *_ in PERMALINK_STEPS]
            if selected is None or selected in forms:
                options = json.loads(payload.read_text())['options']
                third = []
                with ThreadPoolExecutor(2) as pool:
                    for name, roles, valid in FORMS:
                        for role in roles:
                            case_id = f'admin:form:{role}:{name}'
                            if selected is not None and selected != case_id:
                                continue
                            if name.startswith('reading'):
                                body = reading_form(users[role]['nonces']['reading-options'] if valid else '0123456789')
                            else:
                                nonce = users[role]['nonces']['general-options'] if valid else '0123456789'
                                body = general_form(options, nonce,
                                                    NEW_ADMIN_EMAIL if name == 'general-new-admin-email' else None)
                            headers = {'Cookie': users[role]['cookie'], 'User-Agent': 'wprs-harness-admin',
                                       'Content-Type': 'application/x-www-form-urlencoded'}
                            mail_capture.reset()
                            fixed_clock.step()
                            reference, actual = pool.map(
                                lambda origin: fetch(origin, '/wp-admin/options.php', headers, 'POST', body),
                                [instance.reference_base(), base])
                            diffs = differences(normalized(reference), normalized(actual))
                            diffs += admin_email_mail(native, root, local,
                                                      'hash' if name == 'general-new-admin-email' else None)
                            third.append({'id': case_id, 'kind': 'admin', 'passed': not diffs, 'path': '/wp-admin/options.php',
                                          'reference_status': reference['status'], 'wprs_status': actual['status'],
                                          'differences': diffs})
                    for path, roles in AFTER_FORMS_PATHS:
                        for role in roles:
                            case_id = f'admin:screen:{role}:{path}'
                            if selected is not None and selected != case_id:
                                continue
                            headers = {'Cookie': users[role]['cookie'], 'User-Agent': 'wprs-harness-admin'}
                            fixed_clock.step(distinct=False)
                            reference, actual = pool.map(lambda origin: fetch(origin, path, headers),
                                                         [instance.reference_base(), base])
                            diffs = differences(normalized(reference), normalized(actual))
                            third.append({'id': case_id, 'kind': 'admin', 'passed': not diffs, 'path': path,
                                          'reference_status': reference['status'], 'wprs_status': actual['status'],
                                          'differences': diffs})
                    # The admin email change link (options.php?adminhash) and
                    # its dismissal, after the request above.
                    hashes = {}
                    for name, method, path, mail in ADMIN_EMAIL_STEPS:
                        case_id = f'admin:email:administrator:{name}'
                        # The steps depend on each other: a selected step runs them all.
                        if selected is not None and not selected.startswith('admin:email:'):
                            continue
                        role = 'administrator'
                        body = None
                        headers = {'Cookie': users[role]['cookie'], 'User-Agent': 'wprs-harness-admin'}
                        if method == 'POST':
                            body = general_form(options, users[role]['nonces']['general-options'], NEW_ADMIN_EMAIL)
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                        path = path.replace('{hash}', hashes.get('reference') or 'missing').replace(
                            '{nonce}', users[role]['nonces']['dismiss-new-admin-email'])
                        mail_capture.reset()
                        fixed_clock.step()
                        reference, actual = pool.map(lambda origin: fetch(origin, path, headers, method, body),
                                                     [instance.reference_base(), base])
                        diffs = differences(normalized(reference), normalized(actual))
                        diffs += admin_email_mail(native, root, local, mail, hashes if mail == 'hash' else None)
                        third.append({'id': case_id, 'kind': 'admin', 'passed': not diffs, 'path': path.split('?')[0],
                                      'reference_status': reference['status'], 'wprs_status': actual['status'],
                                      'differences': diffs})
                    # The permalink form; the steps depend on each other.
                    for name, method, path, fields in PERMALINK_STEPS:
                        case_id = f'admin:permalink:administrator:{name}'
                        if selected is not None and not selected.startswith('admin:permalink:'):
                            continue
                        role = 'administrator'
                        headers = {'Cookie': users[role]['cookie'], 'User-Agent': 'wprs-harness-admin'}
                        body = None
                        if method == 'POST':
                            from urllib.parse import urlencode
                            nonce = '0123456789' if name == 'bad-nonce' else users[role]['nonces']['update-permalink']
                            body = urlencode({'_wpnonce': nonce, '_wp_http_referer': '/wp-admin/options-permalink.php',
                                              **fields, 'submit': 'Save Changes'}).encode()
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                        time.sleep(1.02 - time.time() % 1)
                        reference, actual = pool.map(lambda origin: fetch(origin, path, headers, method, body),
                                                     [instance.reference_base(), base])
                        diffs = differences(normalized(reference), normalized(actual))
                        third.append({'id': case_id, 'kind': 'admin', 'passed': not diffs, 'path': path.split('?')[0],
                                      'reference_status': reference['status'], 'wprs_status': actual['status'],
                                      'differences': diffs})
                native.wp('eval-file', str(root / 'harness/php/snapshot.php'), 'compare', str(state))
                snapshot = json.loads(state.read_text())
                if not snapshot['passed']:
                    for row in third:
                        row['passed'] = False
                        row['differences'].append({'field': 'database-state', 'differences': snapshot['differences']})
                results.extend(third)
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
