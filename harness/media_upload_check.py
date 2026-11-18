"""Media uploads (POST /wp/v2/media and follow-up attachment requests):
PHP-vs-Rust responses, full database state and the files written under
wp-content/uploads after each program.

Each program starts from the same transferred snapshot and is restored
afterwards; both upload directories start identical and the program's new
files are removed afterwards. Both sides receive each request in the same
wall-clock second (post dates and the year/month upload folder derive from
time()); a program whose requests straddle a second boundary is rerun.

Uploaded originals must match byte for byte. Generated image sub-sizes are
not part of this gated suite: their bytes, and so the `filesize` values in
their metadata, come from a different encoder (SPEC.md §2.3). Their
dimensions and names are reported by `media_upload_check.py --sizes` until
the owner decides how the comparator should treat them.
All mutation is restricted to the named disposable fixture databases.
"""
import base64
import json
import os
import secrets
import shutil
import subprocess
import threading
import time
from pathlib import Path

import instance
from compare import differences, normalized

SUITE = 'media:upload'
BOUNDARY = 'wprsMediaBoundary7f3a'


def raw(name, data, content_type, disposition=True, user='administrator', **extra):
    headers = {'Content-Type': content_type}
    if disposition is True:
        headers['Content-Disposition'] = f'attachment; filename="{name}"'
    elif disposition:
        headers['Content-Disposition'] = disposition
    return {'method': 'POST', 'route': '/wp/v2/media', 'headers': headers, 'body': data, 'user': user, **extra}


def multipart(fields, file=None, user='administrator', route='/wp/v2/media', file_field='file'):
    parts = []
    for name, value in fields.items():
        parts.append(f'--{BOUNDARY}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n'.encode() + value.encode() + b'\r\n')
    if file:
        name, data, mime = file
        parts.append(f'--{BOUNDARY}\r\nContent-Disposition: form-data; name="{file_field}"; filename="{name}"\r\nContent-Type: {mime}\r\n\r\n'.encode() + data + b'\r\n')
    body = b''.join(parts) + f'--{BOUNDARY}--\r\n'.encode()
    return {'method': 'POST', 'route': route, 'headers': {'Content-Type': f'multipart/form-data; boundary={BOUNDARY}'},
            'body': body, 'user': user}


def page(path, user=None):
    return {'method': 'GET', 'path': path, 'headers': {}, 'body': None, 'user': user}


def get(route, user='administrator'):
    return {'method': 'GET', 'route': route, 'headers': {}, 'body': None, 'user': user}


def async_upload(data, name, body, mime, user='administrator', post_id='0'):
    """The media-new.php uploader's POST to wp-admin/async-upload.php."""
    fields = {'name': name, 'post_id': post_id, '_wpnonce': data['users'][user]['media_nonce'],
              'type': '', 'tab': '', 'short': '1'}
    step = multipart(fields, (name, body, mime), user=None, file_field='async-upload')
    step.pop('route')
    return {**step, 'path': '/wp-admin/async-upload.php', 'timed': True,
            'cookie': data['users'][user]['auth'] + '; ' + data['users'][user]['cookie']}


def json_step(method, route, body=None, user='administrator'):
    return {'method': method, 'route': route, 'headers': {'Content-Type': 'application/json'} if body is not None else {},
            'body': json.dumps(body).encode() if body is not None else None, 'user': user}


def programs(data):
    ids = data['ids']
    image = {key: base64.b64decode(value) for key, value in data['images'].items()}
    prose = b'Hello from the media harness.\nSecond line of plain prose.\n'
    png = image['png-64x48']
    return [
        ('raw-text', [raw('notes.txt', prose, 'text/plain')]),
        ('raw-text-then-get-edit', [raw('notes.txt', prose, 'text/plain'), get('/wp/v2/media/{last}&context=edit')]),
        ('raw-text-duplicate-name', [raw('notes.txt', prose, 'text/plain'), raw('notes.txt', prose, 'text/plain')]),
        ('raw-text-special-name', [raw('My File (1).TXT', prose, 'text/plain')]),
        ('raw-png-small', [raw('pixel.png', png, 'image/png')]),
        ('raw-png-150', [raw('square.png', image['png-150x150'], 'image/png')]),
        ('raw-gif-small', [raw('anim.gif', image['gif-40x30'], 'image/gif')]),
        ('raw-jpeg-small', [raw('photo.jpg', image['jpeg-120x90'], 'image/jpeg')]),
        ('raw-webp-small', [raw('photo.webp', image['webp-100x100'], 'image/webp')]),
        ('raw-png-size-suffix-name', [raw('photo-150x150.png', png, 'image/png')]),
        ('raw-png-wrong-extension', [raw('picture.jpg', png, 'image/jpeg')]),
        ('raw-text-as-png', [raw('fake.png', prose, 'image/png')]),
        ('raw-disallowed-exe', [raw('tool.exe', b'MZ binary', 'application/octet-stream')]),
        ('raw-no-extension', [raw('README', prose, 'text/plain')]),
        ('raw-attached-to-post', [{**raw('notes.txt', prose, 'text/plain'), 'route': '/wp/v2/media&post=' + str(ids['published'])}]),
        ('raw-attached-to-page', [{**raw('notes.txt', prose, 'text/plain'), 'route': '/wp/v2/media&post=' + str(ids['page'])}]),
        ('raw-attached-to-attachment', [{**raw('notes.txt', prose, 'text/plain'), 'route': '/wp/v2/media&post=' + str(ids['attachment'])}]),
        ('raw-query-title', [{**raw('notes.txt', prose, 'text/plain'), 'route': '/wp/v2/media&title=Query%20Title&alt_text=Alt%20words'}]),
        ('raw-no-body', [raw('notes.txt', b'', 'text/plain')]),
        ('raw-no-disposition', [raw('notes.txt', prose, 'text/plain', disposition=None)]),
        ('raw-invalid-disposition', [raw('notes.txt', prose, 'text/plain', disposition='attachment')]),
        ('raw-unquoted-disposition', [raw('notes.txt', prose, 'text/plain', disposition='attachment; filename=plain.txt')]),
        ('raw-anonymous', [raw('notes.txt', prose, 'text/plain', user=None)]),
        ('raw-subscriber', [raw('notes.txt', prose, 'text/plain', user='subscriber')]),
        ('raw-author', [raw('notes.txt', prose, 'text/plain', user='author')]),
        ('multipart-text', [multipart({}, ('Report Notes.txt', prose, 'text/plain'))]),
        ('multipart-text-fields', [multipart({'title': 'Given title', 'caption': 'A caption', 'description': 'A description',
                                              'alt_text': 'Alt text'}, ('notes.txt', prose, 'text/plain'))]),
        ('multipart-png-post', [multipart({'post': str(ids['published'])}, ('Small Pixel.png', png, 'image/png'))]),
        ('multipart-no-file', [multipart({'title': 'Nothing'})]),
        ('update-fields', [raw('notes.txt', prose, 'text/plain'),
                           json_step('POST', '/wp/v2/media/{last}', {'title': 'New title', 'caption': 'New caption',
                                                                     'description': 'New description', 'alt_text': 'New alt'})]),
        ('update-raw-objects', [raw('notes.txt', prose, 'text/plain'),
                                json_step('POST', '/wp/v2/media/{last}', {'title': {'raw': 'Raw title'},
                                                                          'caption': {'raw': 'Raw caption'},
                                                                          'description': {'raw': 'Raw description'}})]),
        ('update-slug', [raw('notes.txt', prose, 'text/plain'),
                         json_step('POST', '/wp/v2/media/{last}', {'slug': 'renamed-notes'}),
                         json_step('POST', '/wp/v2/media/{last}', {'slug': 'notes'})]),
        ('update-slug-taken', [raw('notes.txt', prose, 'text/plain'), raw('pixel.png', png, 'image/png'),
                               json_step('POST', '/wp/v2/media/{last}', {'slug': 'notes'})]),
        ('update-parent', [raw('notes.txt', prose, 'text/plain'),
                           json_step('POST', '/wp/v2/media/{last}', {'post': ids['published']}),
                           json_step('POST', '/wp/v2/media/{last}', {'post': 0})]),
        ('update-invalid-parent', [raw('notes.txt', prose, 'text/plain'),
                                   json_step('POST', '/wp/v2/media/{last}', {'post': ids['attachment']})]),
        ('update-subscriber', [raw('notes.txt', prose, 'text/plain'),
                               json_step('POST', '/wp/v2/media/{last}', {'title': 'Nope'}, user='subscriber')]),
        ('update-author-others', [raw('notes.txt', prose, 'text/plain'),
                                  json_step('POST', '/wp/v2/media/{last}', {'title': 'Nope'}, user='author')]),
        ('update-missing', [json_step('POST', '/wp/v2/media/999999999', {'title': 'Missing'})]),
        ('delete-force-text', [raw('notes.txt', prose, 'text/plain'), json_step('DELETE', '/wp/v2/media/{last}&force=true')]),
        ('delete-force-png', [raw('pixel.png', png, 'image/png'), json_step('DELETE', '/wp/v2/media/{last}&force=true')]),
        ('delete-without-force', [raw('notes.txt', prose, 'text/plain'), json_step('DELETE', '/wp/v2/media/{last}')]),
        ('delete-subscriber', [raw('notes.txt', prose, 'text/plain'),
                               json_step('DELETE', '/wp/v2/media/{last}&force=true', user='subscriber')]),
        ('front-sized-post', [page('/?p=' + str(ids['sized_post']))]),
        ('front-sized-post-logged-in', [page('/?p=' + str(ids['sized_post']), user='administrator')]),
        ('front-sized-attachment', [page('/?attachment_id=' + str(ids['sized']))]),
        ('front-uploaded-attachment', [raw('pixel.png', png, 'image/png'), page('/?attachment_id={last}')]),
        ('rest-sized-view', [get('/wp/v2/media/' + str(ids['sized']), user=None)]),
        ('rest-sized-edit', [get('/wp/v2/media/' + str(ids['sized']) + '&context=edit')]),
        ('async-text', [async_upload(data, 'notes.txt', prose, 'text/plain')]),
        ('async-png', [async_upload(data, 'Pixel Shot.png', png, 'image/png')]),
        ('async-png-post', [async_upload(data, 'pixel.png', png, 'image/png', post_id=str(ids['published']))]),
        ('async-png-page', [async_upload(data, 'pixel.png', png, 'image/png', post_id=str(ids['page']))]),
        ('async-author', [async_upload(data, 'notes.txt', prose, 'text/plain', user='author')]),
        ('async-then-rest', [async_upload(data, 'notes.txt', prose, 'text/plain'), get('/wp/v2/media/{last}&context=edit')]),
        ('delete-then-get', [raw('notes.txt', prose, 'text/plain'), json_step('DELETE', '/wp/v2/media/{last}&force=true'),
                             get('/wp/v2/media/{last}')]),
    ]


def snapshot_files(root):
    files = {}
    if root.exists():
        for path in root.rglob('*'):
            if path.is_file():
                files[str(path.relative_to(root))] = path
    return files


def cases(native, root, local, binary, config, selected, fetch):
    if selected not in (None, SUITE):
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'media-fixture-checkpoint.json'
    program_checkpoint = local / 'media-program-checkpoint.json'
    payload = local / 'media-contract-private.json'
    state = local / 'media-state-check.json'
    php = root / 'harness/php/media-upload-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    target_root = local / 'media-root'
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def snapshot(mode):
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), mode, str(state))
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Media fixture transfer differs (' + current[0] + ')')
        return result

    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    rows = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({'nonce': secrets.token_hex(4)}, output)
        # The wp-admin requests (async-upload.php) run admin.php: give the
        # reference the state that keeps its admin_init update checks and
        # event scheduling from contacting wordpress.org or writing.
        admin_payload = local / 'media-admin-private.json'
        admin_payload.unlink(missing_ok=True)
        try:
            native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        finally:
            admin_payload.unlink(missing_ok=True)
        native.wp('eval-file', str(php), 'setup', str(payload))
        data = json.loads(payload.read_text())
        uploads = {'reference': Path(data['uploads']), 'wprs': target_root / 'wp-content' / 'uploads'}
        shutil.rmtree(target_root, ignore_errors=True)
        uploads['wprs'].mkdir(parents=True)
        # Both sides start from the same uploaded files.
        for name, path in snapshot_files(uploads['reference']).items():
            target = uploads['wprs'] / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
        with (local / 'media-upload-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(target_root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log)
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Media target exited; inspect media-upload-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Media target did not become ready')
            for name, steps in programs(data):
                current[0] = name
                for _attempt in range(3):
                    native.wp('eval-file', checkpoint_php, 'save', str(program_checkpoint))
                    before = {side: set(snapshot_files(path)) for side, path in uploads.items()}
                    try:
                        snapshot('transfer')
                        errors, stable = run_program(steps, data, fetch, base)
                        if stable:
                            errors.extend(compare_files(uploads, before))
                            after = snapshot('compare')
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences'],
                                               'options': option_differences(native)})
                    finally:
                        native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
                        for side, path in uploads.items():
                            for rel, file in snapshot_files(path).items():
                                if rel not in before[side]:
                                    file.unlink()
                    if stable:
                        break
                else:
                    errors = [{'field': 'timing', 'diff': 'requests straddled a second boundary three times',
                               'elapsed': [e for e in errors if e.get('field') == 'elapsed']}]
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
            program_checkpoint.unlink(missing_ok=True)
    return [{'id': SUITE, 'kind': 'media', 'passed': all(row['passed'] for row in rows),
             'programs': len(rows), 'differences': [row for row in rows if not row['passed']]}]


def option_differences(native):
    """Diagnostic only: the wp_options rows that differ between the two
    databases by name and autoload, and each table's next ID; values are
    stored differently (JSON vs serialize) and are not compared here."""
    rows = {}
    for side, database in (('reference', instance.REFERENCE_DB), ('wprs', instance.TARGET_DB)):
        output = native.sql(f'SELECT option_name, autoload FROM {database}.wp_options')
        rows[side] = set(output.splitlines())
    names = lambda side: sorted({row.split('\t')[0] for row in rows[side] - rows['wprs' if side == 'reference' else 'reference']})
    result = {'reference_only': names('reference'), 'wprs_only': names('wprs')}
    for side, database in (('reference', instance.REFERENCE_DB), ('wprs', instance.TARGET_DB)):
        result[side + '_next_id'] = native.sql(
            f"SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA='{database}' AND TABLE_NAME='wp_options'").strip()
    return result


def compare_files(uploads, before):
    """The new files under uploads: same relative names, same bytes."""
    new = {side: {rel: path for rel, path in snapshot_files(root).items() if rel not in before[side]}
           for side, root in uploads.items()}
    errors = []
    if sorted(new['reference']) != sorted(new['wprs']):
        errors.append({'field': 'uploads', 'reference': sorted(new['reference']), 'wprs': sorted(new['wprs'])})
        return errors
    for rel, path in new['reference'].items():
        if path.read_bytes() != new['wprs'][rel].read_bytes():
            errors.append({'field': 'uploads', 'file': rel, 'diff': 'file contents differ'})
    return errors


def run_program(steps, data, fetch, base):
    """Send each step to both servers at once; returns (errors, stable)."""
    origins = {'reference': instance.reference_base(), 'wprs': base}
    errors = []
    last = {}
    for index, step in enumerate(steps):
        headers = dict(step['headers'])
        user = step.get('user')
        if step.get('cookie'):
            headers['Cookie'] = step['cookie']
        if user:
            headers['Cookie'] = data['users'][user]['cookie']
            if 'path' not in step:
                headers['X-WP-Nonce'] = data['users'][user]['nonce']
        time.sleep(1.01 - time.time() % 1)
        started = time.time()
        responses = {}

        elapsed = {}

        def send(side):
            if 'path' in step:
                path = step['path'].replace('{last}', str(last.get(side, 0)))
            else:
                path = '/?rest_route=' + step['route'].replace('{last}', str(last.get(side, 0)))
            responses[side] = fetch(origins[side], path, headers, step['method'], step['body'])
            elapsed[side] = round(time.time() - started, 3)
        threads = [threading.Thread(target=send, args=(side,)) for side in origins]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        # Writes and REST responses depend on time(); a front-end page
        # read (`path` steps) does not and may take longer than a second.
        if ('path' not in step or step.get('timed')) and int(time.time()) != int(started):
            errors.append({'step': index, 'field': 'elapsed', 'seconds': elapsed})
            return errors, False
        for side in origins:
            if side not in responses:
                raise RuntimeError('Media request failed')
            if responses[side]['body'].strip().isdigit():
                last[side] = int(responses[side]['body'].strip())
            try:
                body = json.loads(responses[side]['body'])
                if isinstance(body, dict) and isinstance(body.get('id'), int):
                    last[side] = body['id']
            except ValueError:
                pass
        errors.extend({'step': index, **d} for d in differences(normalized(responses['reference']),
                                                                 normalized(responses['wprs'])))
    return errors, True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
