"""wp-cron.php: PHP-vs-Rust responses and full database state after one
request to each server.

Each program rewrites the cron option in the reference (fixture events are
kept but moved twenty years ahead, so nothing on init reschedules them), adds
the due events and rows it needs, and transfers that snapshot to the target.
Both sides then receive the request in the same wall-clock second, since
rescheduled timestamps derive from time(); a program whose requests straddle
a second boundary is rerun from its restored state. The lock transient set
and deleted during a run never survives it, so its microtime() value is not
compared. All mutation is restricted to the named disposable fixture databases.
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
from compare import differences, normalized

SUITE = 'cron:wp-cron'

# (program, method, query string, form fields or None)
PROGRAMS = [
    ('nothing-due', 'GET', '', None),
    ('post-fields', 'POST', '', {'a': '1'}),
    ('post-empty-body', 'POST', '', {}),
    ('publish-future-due', 'GET', '', None),
    ('publish-future-due-string-arg', 'GET', '', None),
    ('publish-future-early', 'GET', '', None),
    ('publish-missing-post', 'GET', '', None),
    ('publish-already-published', 'GET', '', None),
    ('publish-draft', 'GET', '', None),
    ('transients-daily', 'GET', '', None),
    ('recurring-overdue', 'GET', '', None),
    ('recurring-due-now', 'GET', '', None),
    ('unknown-schedule', 'GET', '', None),
    ('custom-single', 'GET', '', None),
    ('multiple-due', 'GET', '', None),
    ('locked-fresh', 'GET', '', None),
    ('locked-stale', 'GET', '', None),
    ('doing-param-no-lock', 'GET', 'doing_wp_cron=1700000000.5000000000000000000000', None),
    ('doing-param-matching', 'GET', 'doing_wp_cron=1700000000.5000000000000000000000', None),
    ('doing-param-mismatch', 'GET', 'doing_wp_cron=1700000001', None),
    ('scheduled-delete', 'GET', '', None),
    ('auto-draft-delete', 'GET', '', None),
    ('scheduled-delete-expired', 'GET', '', None),
    ('auto-draft-expired', 'GET', '', None),
    ('scheduled-delete-comments', 'GET', '', None),
    ('recovery-keys', 'GET', '', None),
    ('recovery-keys-missing', 'GET', '', None),
    ('privacy-exports-absent', 'GET', '', None),
    ('privacy-cleanup-requests', 'GET', '', None),
    ('site-health-scheduled-check', 'GET', '', None),
    ('update-comment-type-batch', 'GET', '', None),
    ('update-comment-type-done', 'GET', '', None),
    ('update-comment-type-locked', 'GET', '', None),
    ('split-shared-term-batch', 'GET', '', None),
    ('split-shared-term-done', 'GET', '', None),
    ('split-shared-term-locked', 'GET', '', None),
    ('update-user-counts', 'GET', '', None),
    ('do-pings-empty', 'GET', '', None),
    ('publish-future-with-default-pings', 'GET', '', None),
    ('importer-cleanup', 'GET', '', None),
    ('upgrader-cleanup-missing', 'GET', '', None),
    ('delete-temp-updater-backups', 'GET', '', None),
    ('delete-temp-updater-backups-locked', 'GET', '', None),
    # The reference answers wp-cron.php; the target runs the same events
    # from its in-process scheduler with no request at all.
    ('scheduler-single', 'SCHEDULER', '', None),
]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'cron-fixture-checkpoint.json'
    program_checkpoint = local / 'cron-program-checkpoint.json'
    setup_state = local / 'cron-setup-checkpoint.json'
    payload = local / 'cron-contract.json'
    state = local / 'cron-state-check.json'
    php = root / 'harness/php/cron-check.php'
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
            raise RuntimeError('Cron fixture transfer differs (' + current[0] + ')')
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
    rows = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({}, output)
        oracle('setup')
        data = json.loads(payload.read_text())
        native.wp('eval-file', checkpoint_php, 'save', str(setup_state))
        with (local / 'cron-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Cron target exited; inspect cron-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Cron target did not become ready')
            for name, method, query, form in PROGRAMS:
                current[0] = name
                for _attempt in range(3):
                    prepare_program_checkpoint()
                    try:
                        data['case'] = {'program': name}
                        payload.write_text(json.dumps(data))
                        chain([php, 'before', payload], [snapshot_php, 'transfer', state])
                        checked('transfer')
                        if method == 'SCHEDULER':
                            errors, stable = run_scheduler(local, binary, config, root, fetch)
                        else:
                            errors, stable, statuses = run_request(method, query, form, fetch, base)
                        if stable:
                            steps = []
                            if name == 'site-health-scheduled-check':
                                steps.append([php, 'mirror-site-health', payload])
                            steps.extend([
                                [snapshot_php, 'compare', state],
                                [checkpoint_php, 'restore', program_checkpoint],
                            ])
                            chain(*steps)
                            if name == 'site-health-scheduled-check':
                                health_error = json.loads(payload.read_text()).get('site_health_error')
                                if health_error is not None:
                                    health_error['http_status'] = statuses
                                    print(f'{SUITE}/{name}: {json.dumps(health_error)}', flush=True)
                                    errors.append(health_error)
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
                    errors = [{'field': 'timing', 'diff': 'setup and request straddled a second boundary three times'}]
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
            setup_state.unlink(missing_ok=True)
    return [{'id': SUITE, 'kind': 'cron', 'passed': all(row['passed'] for row in rows),
             'programs': len(rows), 'differences': [row for row in rows if not row['passed']]}]


def run_scheduler(local, binary, config, root, fetch):
    """wp-cron.php on the reference; on the target, a second server with the
    scheduler enabled (no DISABLE_WP_CRON) whose first tick runs at startup."""
    scheduled = local / 'wprs-scheduler.toml'
    text = config.read_text().replace('DISABLE_WP_CRON = true\n', '')
    fd = os.open(scheduled, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, 'w') as output:
        output.write(text)
    response = fetch(instance.reference_base(), '/wp-cron.php', {}, 'GET', None)
    if response['status'] != 200 or response['body'] != '':
        return [{'field': 'reference', 'diff': f"wp-cron.php answered {response['status']}"}], True
    log_path = local / 'cron-scheduler.log'
    with log_path.open('w') as log:
        server = subprocess.Popen([str(binary), 'serve', '--config', str(scheduled), '--root', str(root),
                                   '--listen', '127.0.0.1:0'], cwd=root, stdout=log, stderr=log)
        try:
            # Two scheduler ticks never happen within a minute; the first one
            # runs right after startup.
            time.sleep(4)
        finally:
            server.terminate()
            server.wait(timeout=10)
    errors = []
    if 'Scheduled events were not run' in log_path.read_text():
        errors.append({'field': 'scheduler', 'diff': log_path.read_text()[-2000:]})
    return errors, True


def run_request(method, query, form, fetch, base):
    """Send the request to both servers at once.
    Stable means program setup and both requests fell in one second."""
    origins = {'reference': instance.reference_base(), 'wprs': base}
    path = '/wp-cron.php' + ('?' + query if query else '')
    headers = {}
    body = None
    if form is not None:
        body = urlencode(form).encode()
        headers['Content-Type'] = 'application/x-www-form-urlencoded'
    responses = {}
    fixed_clock.step()
    started = int(time.time())

    def send(side):
        responses[side] = fetch(origins[side], path, dict(headers), method, body)
    threads = [threading.Thread(target=send, args=(side,)) for side in origins]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if not fixed_clock.active() and int(time.time()) != started:
        return [], False, {}
    for side in origins:
        if side not in responses:
            raise RuntimeError('Cron request failed')
    statuses = {side: responses[side]['status'] for side in origins}
    return list(differences(normalized(responses['reference']), normalized(responses['wprs']))), True, statuses


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
