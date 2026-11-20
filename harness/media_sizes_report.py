"""Diagnostic, not part of the gate: uploads images that need intermediate
sizes (and one past the 2560px big-image threshold) to both servers and
reports how the results differ.

Generated sub-size files are encoded by Imagick on the reference and by the
`image` crate in wprs, so their bytes differ (SPEC.md §2.3), and with them
the `filesize` recorded for each size (and for a `-scaled` copy). This report
shows whether everything else matches: file names, dimensions, MIME types,
the stored metadata and the REST response. It changes nothing in the
comparator; it is the evidence for the owner decision recorded in the
media slice report.

Usage: WPRS_HARNESS_SHARED=<main checkout>/harness/.local \
    "$WPRS_HARNESS_SHARED/venv/bin/python" harness/media_sizes_report.py
(from the worktree root, with the instance prepared by ./harness/run).
"""
import base64
import json
import os
import secrets
import shutil
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import instance  # noqa: E402
import fixed_clock
import runner  # noqa: E402
from media_upload_check import snapshot_files  # noqa: E402

IMAGES = [('png-800x600', 'wide.png', 'image/png'), ('jpeg-1600x1200', 'photo.jpg', 'image/jpeg'),
          ('jpeg-3000x2000', 'huge.jpg', 'image/jpeg')]


def dimensions(data):
    """( width, height ) from a PNG or JPEG header."""
    if data.startswith(b'\x89PNG'):
        return struct.unpack('>II', data[16:24])
    at = 2
    while at < len(data):
        while data[at] == 0xff:
            at += 1
        marker = data[at]
        at += 1
        if marker in (0xc0, 0xc1, 0xc2, 0xc3):
            height, width = struct.unpack('>HH', data[at + 3:at + 7])
            return width, height
        at += struct.unpack('>H', data[at:at + 2])[0]
    return None


def masked(value):
    """The value with every `filesize` member replaced by a marker."""
    if isinstance(value, dict):
        return {k: ('<filesize>' if k == 'filesize' else masked(v)) for k, v in value.items()}
    if isinstance(value, list):
        return [masked(v) for v in value]
    return value


def main():
    native, local, root = runner.native, runner.LOCAL, runner.ROOT
    runner.prepare_instance()
    runner.transfer()
    port = instance.ports()[1]
    native.available(port)
    base = f'http://127.0.0.1:{port}'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    pristine = local / 'media-sizes-checkpoint.json'
    payload = local / 'media-sizes-private.json'
    target_root = local / 'media-sizes-root'
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    report = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({'nonce': secrets.token_hex(4)}, output)
        native.wp('eval-file', str(root / 'harness/php/media-upload-check.php'), 'setup', str(payload))
        data = json.loads(payload.read_text())
        uploads = {'reference': Path(data['uploads']), 'wprs': target_root / 'wp-content' / 'uploads'}
        shutil.rmtree(target_root, ignore_errors=True)
        uploads['wprs'].mkdir(parents=True)
        for name, path in snapshot_files(uploads['reference']).items():
            (uploads['wprs'] / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, uploads['wprs'] / name)
        log = (local / 'media-sizes-server.log').open('w')
        server = subprocess.Popen([str(runner.BINARY), 'serve', '--config', str(runner.target_config()),
                                   '--root', str(target_root), '--listen', f'127.0.0.1:{port}'],
                                  cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
        for _ in range(100):
            try:
                if runner.fetch(base, '/__wprs/health')['status'] == 200:
                    break
            except OSError:
                time.sleep(.05)
        admin = data['users']['administrator']
        program = local / 'media-sizes-program.json'
        native.wp('eval-file', checkpoint_php, 'save', str(program))
        for key, name, mime in IMAGES:
            body = base64.b64decode(data['images'][key])
            native.wp('eval-file', str(root / 'harness/php/snapshot.php'), 'transfer', str(local / 'media-sizes-state.json'))
            before = {side: set(snapshot_files(path)) for side, path in uploads.items()}
            headers = {'Content-Type': mime, 'Content-Disposition': f'attachment; filename="{name}"',
                       'Cookie': admin['cookie'], 'X-WP-Nonce': admin['nonce']}
            responses = {}
            fixed_clock.step()

            def send(side, origin):
                responses[side] = runner.fetch(origin, '/?rest_route=/wp/v2/media', headers, 'POST', body)
            threads = [threading.Thread(target=send, args=item)
                       for item in (('reference', instance.reference_base()), ('wprs', base))]
            for thread in threads:
                thread.start()
            for thread in threads:
                thread.join()
            row = {'image': key}
            bodies = {side: json.loads(responses[side]['body']) for side in responses}
            ids = {side: bodies[side].get('id') for side in bodies}
            new_files = {side: [file for rel, file in snapshot_files(path).items() if rel not in before[side]]
                         for side, path in uploads.items()}
            if not all(isinstance(i, int) for i in ids.values()):
                for files in new_files.values():
                    for file in files:
                        file.unlink()
                report.append({'image': key, 'status': {side: responses[side]['status'] for side in responses},
                               'error': {side: bodies[side] for side in bodies if not isinstance(ids[side], int)}})
                native.wp('eval-file', checkpoint_php, 'restore', str(program))
                native.wp('eval-file', checkpoint_php, 'save', str(program))
                continue
            meta = {
                'reference': json.loads(native.wp('eval', f"echo wp_json_encode(get_post_meta({ids['reference']}, '_wp_attachment_metadata', true));")),
                'wprs': json.loads(native.sql(f"SELECT meta_value FROM {instance.TARGET_DB}.wp_postmeta WHERE post_id={int(ids['wprs'])} AND meta_key='_wp_attachment_metadata'").strip()),
            }
            files = {side: {rel: path for rel, path in snapshot_files(uploads[side]).items() if rel not in before[side]}
                     for side in uploads}
            row['status'] = {side: responses[side]['status'] for side in responses}
            row['metadata_equal_except_filesize'] = masked(meta['reference']) == masked(meta['wprs'])
            row['metadata_equal'] = meta['reference'] == meta['wprs']
            row['response_equal_except_filesize'] = masked(bodies['reference']) == masked(bodies['wprs'])
            row['files'] = sorted(files['reference'])
            row['file_names_equal'] = sorted(files['reference']) == sorted(files['wprs'])
            row['dimensions_equal'] = all(
                dimensions(files['reference'][rel].read_bytes()) == dimensions(files['wprs'][rel].read_bytes())
                for rel in files['reference'] if rel in files['wprs'])
            row['byte_identical'] = sorted(rel for rel in files['reference'] if rel in files['wprs']
                                           and files['reference'][rel].read_bytes() == files['wprs'][rel].read_bytes())
            row['filesizes'] = {
                size: [meta['reference'].get('sizes', {}).get(size, {}).get('filesize'),
                       meta['wprs'].get('sizes', {}).get(size, {}).get('filesize')]
                for size in meta['reference'].get('sizes', {})}
            if not row['metadata_equal_except_filesize']:
                row['metadata'] = meta
            report.append(row)
            for side, path in uploads.items():
                for rel, file in snapshot_files(path).items():
                    if rel not in before[side]:
                        file.unlink()
            native.wp('eval-file', checkpoint_php, 'restore', str(program))
            native.wp('eval-file', checkpoint_php, 'save', str(program))
    finally:
        if server is not None:
            server.terminate()
            server.wait(timeout=10)
        native.wp('eval-file', checkpoint_php, 'restore', str(pristine))
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), 'transfer', str(local / 'media-sizes-state.json'))
        payload.unlink(missing_ok=True)
        (local / 'media-sizes-program.json').unlink(missing_ok=True)
    print(json.dumps(report, indent=1))


if __name__ == '__main__':
    main()
