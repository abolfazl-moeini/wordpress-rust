"""Comment submission (wp-comments-post.php): PHP-vs-Rust responses and full
database state after each program of real POSTs.

Each program starts from the same transferred snapshot and is restored
afterwards, so duplicate and flood checks see only the program's own writes.
Both sides receive each request on the same fixed second (harness/fixed_clock.py;
comment dates, moderation hashes and cookie expiry derive from time()). POSTs
each get a later second; GETs may share the previous one. Without the shim, a
program whose requests straddle a second boundary is rerun from its restored
state.
All mutation is restricted to the named disposable fixture databases.
"""
import json
import os
import shutil
import secrets
import subprocess
import threading
import time
from urllib.parse import urlencode, urlsplit

import fixed_clock
import instance
import mail_capture
from compare import differences, normalized

SUITE = 'comment:submission'
VIEW_SUITE = 'comment:commenter-view'


def programs(data):
    ids = data['ids']
    fixture = data['comments']
    post = ids['published']
    reader = {'author': 'Harness reader 0', 'email': 'reader0@example.test'}

    def form(post_id=post, **fields):
        return {'comment_post_ID': str(post_id), 'comment_parent': '0', **fields}

    def step(body, user=None, **extra):
        return {'method': 'POST', 'form': body, 'user': user, **extra}

    new = {'author': 'New visitor', 'email': 'visitor@example.test', 'url': 'https://visitor.example/'}
    return [
        ('get-method', {}, [{'method': 'GET', 'form': None, 'user': None}]),
        ('empty-body', {}, [step({})]),
        ('missing-post', {}, [step(form(999999999, comment='Hello', **new))]),
        ('require-name-email', {}, [step(form(comment='No name'))]),
        ('invalid-email', {}, [step(form(comment='Bad email', author='Someone', email='not-an-email'))]),
        ('empty-comment', {}, [step(form(comment='  ', **new))]),
        ('author-too-long', {}, [step(form(comment='Long', author='a' * 246, email='long@example.test'))]),
        ('email-too-long', {}, [step(form(comment='Long', author='Long', email='e' * 95 + '@example.test'))]),
        ('pending-consent', {}, [step(form(comment='A new visitor comment.', **new, **{'wp-comment-cookies-consent': 'yes'}))]),
        ('pending-no-consent', {}, [step(form(comment='Without cookies.', **new))]),
        ('approved-previous-author', {}, [step(form(comment='Back again.', **reader, **{'wp-comment-cookies-consent': 'yes'}))]),
        ('approved-reply', {}, [step(form(comment='A threaded reply.', **reader, comment_parent=str(fixture[0])))]),
        ('reply-unapproved-parent', {}, [step(form(comment='Reply to held.', **new, comment_parent=str(fixture[4])))]),
        ('reply-missing-parent', {}, [step(form(comment='Reply to nothing.', **new, comment_parent='999999999'))]),
        ('duplicate', {}, [step(form(comment='Comment 0', author='Harness reader 0', email='reader0@example.test'))]),
        ('flood', {}, [step(form(comment='First quick comment.', **new)),
                       step(form(comment='Second quick comment.', **new))]),
        ('draft-post', {}, [step(form(ids['draft'], comment='On a draft.', **new))]),
        ('future-post', {}, [step(form(ids['future'], comment='On a future post.', **new))]),
        ('password-post', {}, [step(form(ids['password'], comment='On a protected post.', **new))]),
        ('private-post', {}, [step(form(ids['private'], comment='On a private post.', **new))]),
        ('closed-page', {}, [step(form(ids['page'], comment='On a page.', **new))]),
        ('comment-registration', {'comment_registration': '1'}, [step(form(comment='Needs login.', **new))]),
        ('anonymous-allowed', {'require_name_email': '0'}, [step(form(comment='Anonymous words.'))]),
        ('manual-moderation', {'comment_moderation': '1'}, [step(form(comment='Held by setting.', **reader))]),
        ('moderation-key', {'moderation_keys': "\n  casino \nother"}, [step(form(comment='Visit my CASINO.', **reader))]),
        ('moderation-key-email', {'moderation_keys': 'reader0'}, [step(form(comment='Key in my email.', **reader))]),
        ('disallowed-key', {'disallowed_keys': 'forbidden#word\nspam'}, [step(form(comment='Some <b>sp</b>am here.', **reader))]),
        ('disallowed-key-author', {'disallowed_keys': 'Harness'}, [step(form(comment='Author matches.', **reader))]),
        ('max-links', {}, [step(form(comment='See <a href="https://a.example/">a</a> and <a href="https://b.example/">b</a>.', **reader))]),
        ('max-links-clickable', {}, [step(form(comment='Links https://a.example/ and https://b.example/ here.', **reader))]),
        ('max-links-off', {'comment_max_links': '0'}, [step(form(comment='Links https://a.example/ and https://b.example/ and https://c.example/.', **reader))]),
        ('previously-approved-off', {'comment_previously_approved': '0'}, [step(form(comment='Auto approved.', **new))]),
        ('kses-content', {}, [step(form(comment='<script>alert(1)</script><p onclick="x()">Para</p> <a href="https://out.example/" rel="me" target="_blank">out</a> <a href="http://127.0.0.1:8081/?p=1">in</a> <strong>bold</strong> <span class="wp-note-mention user-2 evil">@x</span>', **reader))]),
        ('entities-and-slashes', {}, [step(form(comment='Price &#128; 5 \\o/ it\'s "quoted" \\\\ back & more', author='O\'Brien "Q" \\ <i>Tag</i>', email='reader0@example.test', url='example.com/path?a=1&b=2'))]),
        ('unicode', {}, [step(form(comment='Café ünïcode — 日本語 😀', author='Zoë 😀', email='zoe@example.test', **{'wp-comment-cookies-consent': 'yes'}))]),
        ('url-javascript', {}, [step(form(comment='Script URL.', author='Js', email='js@example.test', url='javascript:alert(1)', **{'wp-comment-cookies-consent': 'yes'}))]),
        ('balance-tags', {'use_balanceTags': '1'}, [step(form(comment='<b>unclosed <i>tags', **reader))]),
        ('redirect-relative', {}, [step(form(comment='Go elsewhere.', **new, redirect_to='/?p=1'))]),
        ('redirect-external', {}, [step(form(comment='Go away.', **new, redirect_to='https://untrusted.example/x'))]),
        ('subscriber', {}, [step(form(comment='Subscriber words.'), 'subscriber')]),
        ('author-role', {}, [step(form(comment='Author role words <b>x</b> <script>y</script>.'), 'author')]),
        ('editor', {}, [step(form(comment='Editor <iframe src="x"></iframe> words.'), 'editor')]),
        ('administrator-no-nonce', {}, [step(form(comment='Admin <script>z</script> words.'), 'administrator')]),
        ('administrator-nonce', {}, [step(form(comment='Admin <iframe src="https://x.example/"></iframe> unfiltered.', _wp_unfiltered_html_comment=data['users']['administrator']['nonces']['published']), 'administrator')]),
        ('administrator-bad-nonce', {}, [step(form(comment='Admin <iframe src="y"></iframe> bad nonce.', _wp_unfiltered_html_comment='0123456789'), 'administrator')]),
        ('administrator-private', {}, [step(form(ids['private'], comment='Private admin.'), 'administrator')]),
        ('administrator-draft', {}, [step(form(ids['draft'], comment='Draft admin.'), 'administrator')]),
        ('subscriber-private', {}, [step(form(ids['private'], comment='Private subscriber.'), 'subscriber')]),
        ('subscriber-flood', {}, [step(form(comment='Subscriber one.'), 'subscriber'),
                                  step(form(comment='Subscriber two.'), 'subscriber')]),
        ('second-comment-after-wait', {}, [step(form(comment='First of two.', **new, **{'wp-comment-cookies-consent': 'yes'})),
                                           step(form(comment='Second of two.', **new, **{'wp-comment-cookies-consent': 'yes'}),
                                                carry=True, wait=16)]),
        # Notification emails (wp_notify_moderator, wp_notify_postauthor),
        # compared as captured mail at every step.
        ('notify-moderator', {'moderation_notify': '1'},
         [step(form(comment='Please hold & <b>check</b> "this".', **new))]),
        ('notify-moderator-reply', {'moderation_notify': '1'},
         [step(form(comment='Held reply.', **new, comment_parent=str(fixture[0])))]),
        ('notify-moderator-anonymous', {'moderation_notify': '1', 'require_name_email': '0'},
         [step(form(comment='No name, held.'))]),
        ('notify-moderator-unicode', {'moderation_notify': '1'},
         [step(form(comment='Café ünïcode — 日本語 😀', author='Zoë 😀', email='zoe@example.test'))]),
        ('notify-post-author', {'comments_notify': '1'},
         [step(form(comment='Approved & "notified".', **reader))]),
        ('notify-post-author-reply', {'comments_notify': '1'},
         [step(form(comment='A notified reply.', **reader, comment_parent=str(fixture[0])))]),
        ('notify-subscriber', {'comments_notify': '1', 'moderation_notify': '1'},
         [step(form(comment='Subscriber, notified.'), 'subscriber')]),
        ('notify-administrator-own-post', {'comments_notify': '1', 'moderation_notify': '1'},
         [step(form(comment='Administrator words.'), 'administrator')]),
    ]


def view_programs(data):
    """Post, then read the redirect target (and the post) as the commenter:
    commenter cookies, moderation preview links and logged-in authors."""
    ids = data['ids']
    post = ids['published']
    consent = {'wp-comment-cookies-consent': 'yes'}
    reader = {'author': 'Harness reader 0', 'email': 'reader0@example.test'}
    new = {'author': 'New visitor', 'email': 'visitor@example.test', 'url': 'https://visitor.example/'}

    def form(**fields):
        return {'comment_post_ID': str(post), 'comment_parent': '0', **fields}

    def submit(body, user=None, **extra):
        return {'method': 'POST', 'form': body, 'user': user, **extra}

    follow = {'method': 'GET', 'form': None, 'user': None, 'follow': True, 'carry': True}
    page = {'method': 'GET', 'form': None, 'user': None, 'path': f'/?p={post}', 'carry': True}
    return [
        ('pending-with-cookies', {}, [submit(form(comment='Held <b>bold</b> words.', **new, **consent)), follow, page]),
        ('pending-preview-link', {}, [submit(form(comment='Preview <b>bold</b> words.', **new)), follow]),
        ('pending-bad-hash', {}, [submit(form(comment='Bad hash words.', **new)),
                                  {**follow, 'mangle': True}]),
        ('approved-with-cookies', {}, [submit(form(comment='Approved again.', **reader, **consent)), follow, page]),
        ('special-cookie-values', {}, [submit(form(comment='Special <i>values</i>.', author='Zoë "Q" & <b>B</b> \\ O\'Neil',
                                                   email='zo+tag@example.test', url='https://zoe.example/a?b=1&c=2', **consent)),
                                       follow]),
        ('pending-reply-with-cookies', {}, [submit(form(comment='Held reply.', comment_parent=str(data['comments'][0]), **new, **consent)), follow]),
        ('subscriber-pending', {}, [submit(form(comment='Subscriber held.'), 'subscriber'), {**follow, 'user': 'subscriber'}]),
        ('administrator-approved', {}, [submit(form(comment='Admin approved.'), 'administrator'), {**follow, 'user': 'administrator'}]),
        ('author-role-pending', {}, [submit(form(comment='Author held.'), 'author'), {**follow, 'user': 'author'}]),
    ]


def cases(native, root, local, binary, config, selected, fetch):
    suites = [suite for suite in (SUITE, VIEW_SUITE) if selected is None or selected == suite]
    if not suites:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'comment-fixture-checkpoint.json'
    program_checkpoint = local / 'comment-program-checkpoint.json'
    setup_state = local / 'comment-setup-checkpoint.json'
    payload = local / 'comment-contract-private.json'
    state = local / 'comment-state-check.json'
    php = root / 'harness/php/comment-post-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def oracle(mode):
        native.wp('eval-file', str(php), mode, str(payload))

    snapshot_php = root / 'harness/php/snapshot.php'

    def chain(*steps):
        """Run several harness scripts in one WP-CLI process (chain.php)."""
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))

    def checked(mode):
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Comment fixture transfer differs (' + current[0] + ')')
        return result

    def snapshot(mode):
        native.wp('eval-file', str(snapshot_php), mode, str(state))
        return checked(mode)

    def prepare_program_checkpoint():
        # Every program starts from the same state (each restores it), so
        # its checkpoint is a private copy of the one saved once:
        # rest-write-state.php deletes the checkpoint it restores.
        program_checkpoint.unlink(missing_ok=True)
        fd = os.open(program_checkpoint, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'wb') as output, setup_state.open('rb') as source:
            shutil.copyfileobj(source, output)

    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    results = {suite: [] for suite in suites}
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({'nonce': secrets.token_hex(4)}, output)
        oracle('setup')
        data = json.loads(payload.read_text())
        native.wp('eval-file', checkpoint_php, 'save', str(setup_state))
        with (local / 'comment-post-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Comment target exited; inspect comment-post-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Comment target did not become ready')
            selected_programs = [(suite, program) for suite, source in ((SUITE, programs), (VIEW_SUITE, view_programs))
                                 if suite in suites for program in source(data)]
            for suite, (name, options, steps) in selected_programs:
                current[0] = name
                for attempt in range(3):
                    prepare_program_checkpoint()
                    try:
                        data['case'] = {'options': options}
                        payload.write_text(json.dumps(data))
                        chain([php, 'before', payload], [snapshot_php, 'transfer', state])
                        checked('transfer')
                        errors, stable = run_program(steps, data, fetch, base)
                        if stable:
                            chain([snapshot_php, 'compare', state],
                                  [checkpoint_php, 'restore', program_checkpoint])
                            after = checked('compare')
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
                # Messages the reference sent at each step (all compared).
                results[suite].append({'id': name, 'passed': not errors, 'errors': errors,
                                       'mails': list(data.get('mails', []))})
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
            program_checkpoint.unlink(missing_ok=True)
            setup_state.unlink(missing_ok=True)
    return [{'id': suite, 'kind': 'comment', 'passed': all(row['passed'] for row in rows),
             'programs': len(rows), 'differences': [row for row in rows if not row['passed']],
             'mails': {row['id']: row['mails'] for row in rows if any(row['mails'])}}
            for suite, rows in results.items()]


def run_program(steps, data, fetch, base):
    """Send each step to both servers at once; returns (errors, stable)."""
    origins = {'reference': instance.reference_base(), 'wprs': base}
    jars = {'reference': {}, 'wprs': {}}
    locations = {}
    errors = []
    mails = data.setdefault('mails', [])
    mails.clear()
    for index, step in enumerate(steps):
        if step.get('wait'):
            time.sleep(step['wait'])
        cookies = {side: {} for side in origins}
        if step.get('user'):
            name, value = data['users'][step['user']]['cookie'].split('=', 1)
            for side in origins:
                cookies[side][name] = value
        if step.get('carry'):
            for side in origins:
                cookies[side].update(jars[side])
        body = None
        headers = {side: {} for side in origins}
        if step['form'] is not None:
            body = urlencode(step['form']).encode()
            for side in origins:
                headers[side]['Content-Type'] = 'application/x-www-form-urlencoded'
        for side in origins:
            if cookies[side]:
                headers[side]['Cookie'] = '; '.join(f'{k}={v}' for k, v in cookies[side].items())
        paths = {side: step.get('path', '/wp-comments-post.php') for side in origins}
        if step.get('follow'):
            for side in origins:
                if side not in locations:
                    raise RuntimeError('No redirect to follow')
                target = urlsplit(locations[side])
                paths[side] = target.path + ('?' + target.query if target.query else '')
                if step.get('mangle'):
                    paths[side] = paths[side].replace('moderation-hash=', 'moderation-hash=0')
        mail_capture.reset()
        fixed_clock.step(distinct=step['method'] != 'GET')
        started = time.time()
        responses = {}

        def send(side):
            responses[side] = fetch(origins[side], paths[side], headers[side], step['method'], body)
        threads = [threading.Thread(target=send, args=(side,)) for side in origins]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        if not fixed_clock.active() and int(time.time()) != int(started):
            return errors, False
        for side in origins:
            if side not in responses:
                raise RuntimeError('Comment request failed')
            location = [value for key, value in responses[side]['headers'] if key.lower() == 'location']
            if location:
                locations[side] = location[0]
            for key, value in responses[side]['headers']:
                if key.lower() == 'set-cookie':
                    pair = value.split(';', 1)[0]
                    cookie, _, cookie_value = pair.partition('=')
                    if 'Max-Age=0' in value:
                        jars[side].pop(cookie, None)
                    else:
                        jars[side][cookie] = cookie_value
        errors.extend({'step': index, **d} for d in differences(normalized(responses['reference']),
                                                                 normalized(responses['wprs'])))
        errors.extend({'step': index, **d} for d in mail_capture.compare())
        mails.append(mail_capture.count())
    return errors, True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
