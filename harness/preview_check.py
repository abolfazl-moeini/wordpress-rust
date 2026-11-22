"""Draft, future and autosave previews (?preview=true, preview_id and
preview_nonce) for each role, compared PHP-vs-Rust response by response.

The setup adds administrator autosaves for the published post and the draft
and role sessions to the reference, transfers it and restores both
afterwards. Requests are read-only; each pair is sent at once in the same
second (previewed drafts show current_time() as their date).
"""
import json
import os
import subprocess
import threading
import time

import instance
import fixed_clock
from compare import differences, normalized

SUITE = 'preview:drafts'


def requests(data):
    ids = data['ids']
    out = []
    for role in ['administrator', 'editor', 'author', 'subscriber', 'anonymous']:
        nonces = data['users'][role]['nonces']
        for kind in ['draft', 'future', 'published', 'private']:
            out.append((f'{role}:{kind}-preview', role, f'/?p={ids[kind]}&preview=true'))
        out.append((f'{role}:draft-plain', role, f'/?p={ids["draft"]}'))
        for kind in ['draft', 'published', 'footnotes']:
            out.append((f'{role}:{kind}-autosave', role,
                        f'/?p={ids[kind]}&preview=true&preview_id={ids[kind]}&preview_nonce={nonces[kind]}'))
        out.append((f'{role}:footnotes-plain', role, f'/?p={ids["footnotes"]}'))
        out.append((f'{role}:bad-nonce', role, f'/?p={ids["draft"]}&preview=true&preview_id={ids["draft"]}&preview_nonce=0123456789'))
    return out


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'preview-fixture-checkpoint.json'
    payload = local / 'preview-contract-private.json'
    state = local / 'preview-state-check.json'
    base = f'http://127.0.0.1:{port}'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')

    def snapshot(mode):
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), mode, str(state))
        result = json.loads(state.read_text())
        if not result['passed']:
            raise RuntimeError('Preview fixture state differs (' + mode + ')')

    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    results = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({}, output)
        native.wp('eval-file', str(root / 'harness/php/preview-check.php'), 'setup', str(payload))
        data = json.loads(payload.read_text())
        snapshot('transfer')
        with (local / 'preview-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Preview target exited; inspect preview-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Preview target did not become ready')
            origins = {'reference': instance.reference_base(), 'wprs': base}
            for name, role, path in requests(data):
                cookie = data['users'][role]['cookie']
                headers = {'Cookie': cookie} if cookie else {}
                for attempt in range(3):
                    fixed_clock.step(distinct=False)
                    started = time.time()
                    responses = {}

                    def send(side):
                        responses[side] = fetch(origins[side], path, headers)
                    threads = [threading.Thread(target=send, args=(side,)) for side in origins]
                    for thread in threads:
                        thread.start()
                    for thread in threads:
                        thread.join()
                    if fixed_clock.active() or int(time.time()) == int(started):
                        break
                if set(responses) != set(origins):
                    raise RuntimeError('Preview request failed')
                diffs = differences(normalized(responses['reference']), normalized(responses['wprs']))
                results.append({'id': name, 'path': path, 'passed': not diffs, 'differences': diffs,
                                'reference_status': responses['reference']['status'],
                                'wprs_status': responses['wprs']['status']})
        snapshot('compare')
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
    return [{'id': SUITE, 'kind': 'preview', 'passed': all(row['passed'] for row in results),
             'programs': len(results), 'differences': [row for row in results if not row['passed']]}]


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
