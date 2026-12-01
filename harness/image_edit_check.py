"""Image editor AJAX and image-edit.php parity:
GET admin-ajax.php?action=imgedit-preview and
POST admin-ajax.php?action=image-editor (open, save, scale, restore).

Compares PHP-vs-Rust responses (headers, status, JSON, HTML DOM, streamed
preview image MIME/dimensions), created files under wp-content/uploads, and
attachment postmeta (`_wp_attached_file`, `_wp_attachment_metadata`,
`_wp_attachment_backup_sizes`).
"""
import base64
import json
import os
import re
import secrets
import shutil
import subprocess
import threading
import time
from pathlib import Path
from urllib.parse import urlencode

import fixed_clock
import instance
from compare import differences, normalized
from media_upload_check import (
    image_type,
    mask_media_filesizes,
    raw,
    snapshot_files,
)

SUITE = 'media:image-edit'

RAND_PARAM = re.compile(r'(&(?:amp;)?rand=)([0-9]{1,5})\b')
EDIT_SUFFIX = re.compile(r'-e([0-9]{10})([0-9]{3})(?=[.-])')
BACKUP_KEY = re.compile(r'^([a-z0-9_]+)-([0-9]{10})([0-9]{3})$')
GENERATED = re.compile(
    r'(?:(?:^|/)cropped-|(?:-e[0-9]{10}(?:[0-9]{3}|<rand>)|-[0-9]+x[0-9]+|-scaled|-rotated)\.[A-Za-z0-9]+$)'
)



def plain_php_env():
    """Environment for the PATH `php` (Herd's default version): drop the
    PHP_INI_SCAN_DIR that harness/run sets for Herd's php83, which would load
    php83's extension into another PHP version."""
    return {k: v for k, v in os.environ.items() if k != 'PHP_INI_SCAN_DIR'}

def jpeg_bytes(width, height):
    """Build a valid baseline JPEG of the given dimensions via PHP GD."""
    script = (
        f'$i = imagecreatetruecolor({width}, {height});'
        'imagefilledrectangle($i, 0, 0, 10, 10, imagecolorallocate($i, 200, 80, 40));'
        'ob_start(); imagejpeg($i, null, 85); echo base64_encode(ob_get_clean());'
    )
    out = subprocess.check_output(['php', '-r', script], text=True, env=plain_php_env())
    return base64.b64decode(out)


def png_bytes(width, height):
    """Build a valid PNG of the given dimensions via PHP GD."""
    script = (
        f'$i = imagecreatetruecolor({width}, {height});'
        'imagefilledrectangle($i, 0, 0, 10, 10, imagecolorallocate($i, 40, 120, 200));'
        'ob_start(); imagepng($i); echo base64_encode(ob_get_clean());'
    )
    out = subprocess.check_output(['php', '-r', script], text=True, env=plain_php_env())
    return base64.b64decode(out)


def ajax_post(fields, user='administrator'):
    return {
        'method': 'POST',
        'path': '/wp-admin/admin-ajax.php',
        'headers': {'Content-Type': 'application/x-www-form-urlencoded'},
        'body': urlencode(fields).encode(),
        'user': user,
    }


def ajax_get(params, user='administrator'):
    return {
        'method': 'GET',
        'path': '/wp-admin/admin-ajax.php?' + urlencode(params),
        'headers': {},
        'body': b'',
        'user': user,
    }


def fetch_raw(origin, path, headers, method, body):
    """Like runner.fetch, but preserves raw bytes for binary image responses."""
    import http.client
    from urllib.parse import urlsplit
    parts = urlsplit(origin)
    conn = http.client.HTTPConnection(parts.hostname, parts.port, timeout=30)
    try:
        conn.request(method, path, body=body, headers=headers)
        resp = conn.getresponse()
        raw_body = resp.read()
        hdrs = [(k, v) for k, v in resp.getheaders()]
        return {'status': resp.status, 'headers': hdrs, 'raw_body': raw_body}
    finally:
        conn.close()


def mask_edit_strings(value):
    """Mask only the 3 random digits of `-e<10-ts><3-rand>`, `&rand=<1..99999>`,
    and encoder-dependent filesize fields on cropped-* JS attachment responses."""
    if isinstance(value, str):
        value = RAND_PARAM.sub(r'\1<rand>', value)
        value = EDIT_SUFFIX.sub(r'-e\1<rand>', value)
        return value
    if isinstance(value, list):
        return [mask_edit_strings(item) for item in value]
    if isinstance(value, dict):
        is_cropped = isinstance(value.get('filename'), str) and value['filename'].startswith('cropped-')
        out = {}
        for k, v in value.items():
            if is_cropped and k in ('filesizeInBytes', 'filesizeHumanReadable'):
                out[k] = '<filesize>'
            else:
                out[k] = mask_edit_strings(v)
        return out
    return value


def content_type_of(headers):
    for k, v in headers:
        if k.lower() == 'content-type':
            return v
    return ''


def compare_step_responses(ref, act):
    """Compare one pair of responses (binary image, JSON with optional HTML, or text/HTML)."""
    ref_ct = content_type_of(ref['headers'])
    act_ct = content_type_of(act['headers'])
    if ref_ct.startswith('image/') or act_ct.startswith('image/'):
        if not (ref_ct.startswith('image/') and act_ct.startswith('image/')):
            return [{
                'field': 'image-response',
                'reference': {'status': ref['status'], 'content_type': ref_ct, 'img': image_type(ref['raw_body'])},
                'wprs': {'status': act['status'], 'content_type': act_ct,
                         'body': act['raw_body'][:300].decode('utf-8', errors='replace')},
            }]
        ref_n = normalized({'status': ref['status'], 'headers': ref['headers'], 'body': ''})
        act_n = normalized({'status': act['status'], 'headers': act['headers'], 'body': ''})
        errs = list(differences(ref_n, act_n))
        ref_img = image_type(ref['raw_body'])
        act_img = image_type(act['raw_body'])
        if ref_img is None or ref_img != act_img:
            errs.append({'field': 'image-body', 'reference': ref_img, 'wprs': act_img})
        return errs

    ref_text = ref['raw_body'].decode('utf-8', errors='replace')
    act_text = act['raw_body'].decode('utf-8', errors='replace')

    # Verify rand= values are in 1..99999 on both sides before masking.
    for side, txt in (('reference', ref_text), ('wprs', act_text)):
        for m in RAND_PARAM.finditer(txt):
            val = int(m.group(2))
            if not (1 <= val <= 99999):
                return [{'field': 'rand', 'side': side, 'value': val}]

    ref_n = normalized({'status': ref['status'], 'headers': ref['headers'], 'body': mask_edit_strings(ref_text)})
    act_n = normalized({'status': act['status'], 'headers': act['headers'], 'body': mask_edit_strings(act_text)})
    if isinstance(ref_n['body'], (dict, list)):
        ref_n['body'] = mask_edit_strings(mask_media_filesizes(ref_n['body']))
    if isinstance(act_n['body'], (dict, list)):
        act_n['body'] = mask_edit_strings(mask_media_filesizes(act_n['body']))

    # If JSON has `data.html`, compare it structurally as HTML5 too.
    if (isinstance(ref_n['body'], dict) and isinstance(act_n['body'], dict)
            and isinstance(ref_n['body'].get('data'), dict) and isinstance(act_n['body'].get('data'), dict)
            and isinstance(ref_n['body']['data'].get('html'), str) and isinstance(act_n['body']['data'].get('html'), str)):
        ref_html = normalized({'status': 200, 'headers': [('content-type', 'text/html; charset=UTF-8')],
                               'body': ref_n['body']['data']['html']})
        act_html = normalized({'status': 200, 'headers': [('content-type', 'text/html; charset=UTF-8')],
                               'body': act_n['body']['data']['html']})
        errs = list(differences(ref_html, act_html))
        ref_n['body'] = {**ref_n['body'], 'data': {**ref_n['body']['data'], 'html': '<compared-as-html>'}}
        act_n['body'] = {**act_n['body'], 'data': {**act_n['body']['data'], 'html': '<compared-as-html>'}}
        errs.extend(differences(ref_n, act_n))
        return errs

    return list(differences(ref_n, act_n))


def canonical_upload_rel(rel):
    return EDIT_SUFFIX.sub(r'-e\1<rand>', rel)


def compare_uploads(uploads, before):
    new = {}
    for side, root in uploads.items():
        side_map = {}
        for rel, path in snapshot_files(root).items():
            if rel not in before[side]:
                side_map[canonical_upload_rel(rel)] = path
        new[side] = side_map
    if sorted(new['reference']) != sorted(new['wprs']):
        return [{'field': 'uploads', 'reference': sorted(new['reference']), 'wprs': sorted(new['wprs'])}]
    errors = []
    for rel, ref_path in new['reference'].items():
        act_path = new['wprs'][rel]
        ref_bytes, act_bytes = ref_path.read_bytes(), act_path.read_bytes()
        if ref_bytes == act_bytes:
            continue
        if GENERATED.search(rel):
            kinds = image_type(ref_bytes), image_type(act_bytes)
            if kinds[0] is not None and kinds[0] == kinds[1]:
                continue
            errors.append({'field': 'uploads', 'file': rel, 'reference': kinds[0], 'wprs': kinds[1]})
            continue
        errors.append({'field': 'uploads', 'file': rel, 'diff': 'file contents differ'})
    return errors


def canonicalize_meta_value(meta_key, value):
    if meta_key == '_wp_attached_file' and isinstance(value, str):
        return EDIT_SUFFIX.sub(r'-e\1<rand>', value)
    if meta_key == '_wp_attachment_metadata' and isinstance(value, dict):
        out = {}
        edited = isinstance(value.get('file'), str) and (
            bool(EDIT_SUFFIX.search(value['file']))
            or bool(GENERATED.search(value['file']))
        )
        for k, v in value.items():
            if k == 'file' and isinstance(v, str):
                out[k] = EDIT_SUFFIX.sub(r'-e\1<rand>', v)
            elif k == 'filesize' and edited:
                out[k] = '<filesize>'
            elif k == 'sizes' and isinstance(v, dict):
                sizes = {}
                for sname, sentry in v.items():
                    if isinstance(sentry, dict):
                        se = dict(sentry)
                        if isinstance(se.get('file'), str):
                            se['file'] = EDIT_SUFFIX.sub(r'-e\1<rand>', se['file'])
                        if 'filesize' in se:
                            se['filesize'] = '<filesize>'
                        sizes[sname] = se
                    else:
                        sizes[sname] = sentry
                out[k] = sizes
            else:
                out[k] = v
        return out
    if meta_key == '_wp_attachment_backup_sizes' and isinstance(value, dict):
        out = {}
        for bkey, bval in value.items():
            ckey = BACKUP_KEY.sub(r'\1-\2<rand>', bkey)
            if isinstance(bval, dict):
                bv = dict(bval)
                if isinstance(bv.get('file'), str):
                    bv['file'] = EDIT_SUFFIX.sub(r'-e\1<rand>', bv['file'])
                if 'filesize' in bv and (ckey != 'full-orig' and not ckey.endswith('-orig')
                                         or (isinstance(bval.get('file'), str) and GENERATED.search(bval['file']))):
                    bv['filesize'] = '<filesize>'
                out[ckey] = bv
            else:
                out[ckey] = bval
        return out
    return value


def compare_attachment_meta(root, local, native, ref_id, act_id):
    """Compare _wp_attached_file, _wp_attachment_metadata and _wp_attachment_backup_sizes."""
    if not ref_id or not act_id:
        return []
    keys = (
        "'_wp_attached_file','_wp_attachment_metadata',"
        "'_wp_attachment_backup_sizes','_wp_attachment_context','_wp_attachment_image_alt'"
    )
    sql = (
        f"SELECT 'reference', meta_key, HEX(meta_value) FROM {instance.REFERENCE_DB}.wp_postmeta "
        f"WHERE post_id = {int(ref_id)} AND meta_key IN ({keys}) ORDER BY meta_id;"
        f"SELECT 'wprs', meta_key, HEX(meta_value) FROM {instance.TARGET_DB}.wp_postmeta "
        f"WHERE post_id = {int(act_id)} AND meta_key IN ({keys}) ORDER BY meta_id;"
    )
    raw_rows = native.sql(sql)
    by_side = {'reference': {}, 'wprs': {}}
    for line in raw_rows.splitlines():
        if not line.strip():
            continue
        side, mkey, hexval = line.split('\t', 2)
        by_side[side][mkey] = hexval
    php_code = (
        f"require '{root / 'harness/php/stored-values.php'}';"
        "$in = json_decode(file_get_contents('php://stdin'), true);"
        "$out = ['reference' => [], 'wprs' => []];"
        "foreach ($in['reference'] as $k => $b) {"
        "  $s = hex2bin($b);"
        "  $u = @unserialize($s, ['allowed_classes' => false]);"
        "  $out['reference'][$k] = ($u !== false || $s === 'b:0;') ? $u : $s;"
        "}"
        "foreach ($in['wprs'] as $k => $b) {"
        "  $out['wprs'][$k] = wprs_decode_stored(hex2bin($b));"
        "}"
        "echo json_encode($out);"
    )
    decoded = json.loads(subprocess.check_output(
        ['php', '-r', php_code], input=json.dumps(by_side), text=True, env=plain_php_env()))
    ref_m = {k: canonicalize_meta_value(k, v) for k, v in decoded['reference'].items()}
    act_m = {k: canonicalize_meta_value(k, v) for k, v in decoded['wprs'].items()}
    if ref_m != act_m:
        return [{'field': 'attachment-postmeta', 'reference': ref_m, 'wprs': act_m}]
    return []


def programs(data):
    jpg_800 = jpeg_bytes(800, 600)
    png_800 = png_bytes(800, 600)
    prose = b'Plain text attachment for image editor error checks.\n'
    get_att = ajax_post({'action': 'get-attachment', 'id': '{last}'})

    return [
        ('imgedit-preview-basic', [
            raw('wide.jpg', jpg_800, 'image/jpeg'),
            get_att,
            ajax_get({'action': 'imgedit-preview', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}'}),
        ]),
        ('imgedit-preview-history', [
            raw('wide.jpg', jpg_800, 'image/jpeg'),
            get_att,
            ajax_get({'action': 'imgedit-preview', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                      'history': json.dumps([{'r': 90}])}),
            ajax_get({'action': 'imgedit-preview', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                      'history': json.dumps([{'f': 1}, {'f': 2}])}),
            ajax_get({'action': 'imgedit-preview', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                      'history': json.dumps([{'c': {'x': 50, 'y': 50, 'w': 200, 'h': 150}}])}),
            ajax_get({'action': 'imgedit-preview', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                      'history': json.dumps([{'r': 90}, {'r': -90}])}),
        ]),
        ('imgedit-preview-errors', [
            raw('notes.txt', prose, 'text/plain'),
            get_att,
            ajax_get({'action': 'imgedit-preview', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}'}),
            ajax_get({'action': 'imgedit-preview', '_ajax_nonce': '0123456789', 'postid': '{last}'}),
            ajax_get({'action': 'imgedit-preview'}),
            ajax_get({'action': 'imgedit-preview', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}'},
                     user='subscriber'),
            ajax_post({'action': 'imgedit-preview', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}'}),
        ]),
        ('image-editor-open', [
            raw('wide.jpg', jpg_800, 'image/jpeg'),
            get_att,
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}', 'do': 'open'}),
            raw('notes.txt', prose, 'text/plain'),
            get_att,
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}', 'do': 'open'}),
        ]),
        ('image-editor-save-rotate-and-restore', [
            raw('wide.jpg', jpg_800, 'image/jpeg'),
            get_att,
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                       'do': 'save', 'target': 'all', 'history': json.dumps([{'r': -90}])}),
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}', 'do': 'open'}),
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}', 'do': 'restore'}),
        ]),
        ('image-editor-save-crop-edit-attachment', [
            raw('wide.png', png_800, 'image/png'),
            get_att,
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                       'do': 'save', 'target': 'all', 'context': 'edit-attachment',
                       'history': json.dumps([{'c': {'x': 0, 'y': 0, 'w': 300, 'h': 200, 'r': 1}}])}),
        ]),
        ('image-editor-crop-form-coordinates', [
            raw('wide.png', png_800, 'image/png'),
            get_att,
            ajax_get({'action': 'imgedit-preview', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                      'history': json.dumps([{'c': {'x': 25, 'y': 10, 'w': '300', 'h': '200', 'r': 1}}])}),
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                       'do': 'save', 'target': 'all', 'context': 'edit-attachment',
                       'history': json.dumps([{'c': {'x': 25, 'y': 10, 'w': '300', 'h': '200', 'r': 1}}])}),
        ]),
        ('image-editor-scale', [
            raw('wide.jpg', jpg_800, 'image/jpeg'),
            get_att,
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                       'do': 'scale', 'fwidth': '900', 'fheight': '675'}),
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                       'do': 'scale', 'fwidth': '400', 'fheight': '100'}),
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}',
                       'do': 'scale', 'fwidth': '400', 'fheight': '300'}),
        ]),
        ('image-editor-errors', [
            raw('wide.jpg', jpg_800, 'image/jpeg'),
            get_att,
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}', 'do': 'save'}),
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}', 'do': 'restore'}),
            ajax_post({'action': 'image-editor', '_ajax_nonce': '0123456789', 'postid': '{last}', 'do': 'open'}),
            ajax_post({'action': 'image-editor', 'do': 'open'}),
            ajax_post({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}', 'do': 'open'},
                      user='subscriber'),
            ajax_get({'action': 'image-editor', '_ajax_nonce': '{edit_nonce}', 'postid': '{last}', 'do': 'open'}),
        ]),
        ('crop-image-default', [
            raw('wide.jpg', jpg_800, 'image/jpeg'),
            get_att,
            ajax_post({
                'action': 'crop-image',
                'nonce': '{edit_nonce}',
                'id': '{last}',
                'context': 'custom_header',
                'cropDetails[x1]': '100',
                'cropDetails[y1]': '50',
                'cropDetails[width]': '400',
                'cropDetails[height]': '300',
                'cropDetails[dst_width]': '200',
                'cropDetails[dst_height]': '150',
            }),
        ]),
        ('crop-image-site-icon', [
            raw('icon.png', png_bytes(600, 600), 'image/png'),
            get_att,
            ajax_post({
                'action': 'crop-image',
                'nonce': '{edit_nonce}',
                'id': '{last}',
                'context': 'site-icon',
                'cropDetails[x1]': '44',
                'cropDetails[y1]': '44',
                'cropDetails[width]': '512',
                'cropDetails[height]': '512',
                'cropDetails[dst_width]': '512',
                'cropDetails[dst_height]': '512',
            }),
            # Second crop of the newly created site-icon attachment: skips new attachment
            # and deletes temporary cropped file.
            ajax_post({
                'action': 'crop-image',
                'nonce': '{edit_nonce}',
                'id': '{last}',
                'context': 'site-icon',
                'cropDetails[x1]': '0',
                'cropDetails[y1]': '0',
                'cropDetails[width]': '512',
                'cropDetails[height]': '512',
                'cropDetails[dst_width]': '512',
                'cropDetails[dst_height]': '512',
            }),
        ]),
        ('crop-image-errors', [
            raw('notes.txt', prose, 'text/plain'),
            get_att,
            ajax_post({
                'action': 'crop-image',
                'nonce': '{edit_nonce}',
                'id': '{last}',
                'context': 'custom-logo',
                'cropDetails[x1]': '0',
                'cropDetails[y1]': '0',
                'cropDetails[width]': '100',
                'cropDetails[height]': '100',
                'cropDetails[dst_width]': '100',
                'cropDetails[dst_height]': '100',
            }),
            ajax_post({
                'action': 'crop-image',
                'nonce': '0123456789',
                'id': '{last}',
                'context': 'custom-logo',
            }),
            ajax_post({
                'action': 'crop-image',
                'nonce': '{edit_nonce}',
                'id': '{last}',
                'context': 'custom-logo',
            }, user='subscriber'),
            ajax_get({
                'action': 'crop-image',
                'nonce': '{edit_nonce}',
                'id': '{last}',
                'context': 'custom-logo',
            }),
        ]),
    ]


def run_program(steps, data, base):
    origins = {'reference': instance.reference_base(), 'wprs': base}
    errors = []
    last = {}
    edit_nonce = {}
    for index, step in enumerate(steps):
        headers = dict(step['headers'])
        user = step.get('user')
        if user:
            if 'path' in step:
                headers['Cookie'] = data['users'][user]['auth'] + '; ' + data['users'][user]['cookie']
            else:
                headers['Cookie'] = data['users'][user]['cookie']
                headers['X-WP-Nonce'] = data['users'][user]['nonce']
        fixed_clock.step(distinct=True)
        responses = {}

        def send(side):
            lid = str(last.get(side, 0))
            en = edit_nonce.get(side, '')
            if 'path' in step:
                path = step['path'].replace('{last}', lid).replace('%7Blast%7D', lid)
                path = path.replace('{edit_nonce}', en).replace('%7Bedit_nonce%7D', en)
            else:
                path = '/?rest_route=' + step['route'].replace('{last}', lid)
            body = step['body']
            if isinstance(body, bytes):
                body = (body.replace(b'%7Blast%7D', lid.encode()).replace(b'{last}', lid.encode())
                        .replace(b'%7Bedit_nonce%7D', en.encode()).replace(b'{edit_nonce}', en.encode()))
            responses[side] = fetch_raw(origins[side], path, headers, step['method'], body)

        threads = [threading.Thread(target=send, args=(side,)) for side in origins]
        for t in threads:
            t.start()
        for t in threads:
            t.join()

        for side in origins:
            try:
                parsed = json.loads(responses[side]['raw_body'])
                if isinstance(parsed, dict):
                    if isinstance(parsed.get('id'), int):
                        last[side] = parsed['id']
                    if (parsed.get('success') is True and isinstance(parsed.get('data'), dict)):
                        if isinstance(parsed['data'].get('id'), int):
                            last[side] = parsed['data']['id']
                        if (isinstance(parsed['data'].get('nonces'), dict)
                                and isinstance(parsed['data']['nonces'].get('edit'), str)):
                            edit_nonce[side] = parsed['data']['nonces']['edit']
            except ValueError:
                pass

        for diff in compare_step_responses(responses['reference'], responses['wprs']):
            errors.append({'step': index, **diff})
    return errors, last


def cases(native, root, local, binary, config, selected, fetch):
    if selected not in (None, SUITE):
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'image-edit-fixture-checkpoint.json'
    program_checkpoint = local / 'image-edit-checkpoint.json'
    setup_state = local / 'image-edit-setup-checkpoint.json'
    payload = local / 'image-edit-private.json'
    state = local / 'image-edit-state-check.json'
    php = root / 'harness/php/media-upload-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    snapshot_php = str(root / 'harness/php/snapshot.php')
    target_root = local / 'image-edit-root'
    base = f'http://127.0.0.1:{port}'

    def restore_and_transfer(checkpoint):
        steps = [[checkpoint_php, 'restore', checkpoint], [snapshot_php, 'transfer', state]]
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))
        return json.loads(state.read_text())

    setup_state.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    rows = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({'nonce': secrets.token_hex(4)}, output)
        admin_payload = local / 'image-edit-admin-private.json'
        admin_payload.unlink(missing_ok=True)
        try:
            native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        finally:
            admin_payload.unlink(missing_ok=True)
        native.wp('eval-file', str(php), 'setup', str(payload))
        data = json.loads(payload.read_text())
        native.wp('eval-file', checkpoint_php, 'save', str(setup_state))

        uploads = {'reference': Path(data['uploads']), 'wprs': target_root / 'wp-content' / 'uploads'}
        shutil.rmtree(target_root, ignore_errors=True)
        uploads['wprs'].mkdir(parents=True)
        for name, path in snapshot_files(uploads['reference']).items():
            target = uploads['wprs'] / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)

        with (local / 'image-edit-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(target_root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Image-edit target exited; inspect image-edit-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Image-edit target did not become ready')

            synced = False
            for name, steps in programs(data):
                program_checkpoint.unlink(missing_ok=True)
                fd = os.open(program_checkpoint, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
                with os.fdopen(fd, 'wb') as output, setup_state.open('rb') as source:
                    shutil.copyfileobj(source, output)
                before = {side: set(snapshot_files(path)) for side, path in uploads.items()}
                try:
                    if not synced:
                        native.wp('eval-file', snapshot_php, 'transfer', str(state))
                    synced = False
                    errors, last = run_program(steps, data, base)
                    errors.extend(compare_uploads(uploads, before))
                    errors.extend(compare_attachment_meta(root, local, native, last.get('reference'), last.get('wprs')))
                finally:
                    synced = restore_and_transfer(program_checkpoint)['passed']
                    for side, path in uploads.items():
                        for rel, file in snapshot_files(path).items():
                            if rel not in before[side]:
                                file.unlink()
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
            if not restore_and_transfer(pristine)['passed']:
                raise RuntimeError('Image-edit fixture transfer differs (restore)')
        finally:
            payload.unlink(missing_ok=True)
            program_checkpoint.unlink(missing_ok=True)
            setup_state.unlink(missing_ok=True)
    return [{'id': SUITE, 'kind': 'media', 'passed': all(row['passed'] for row in rows),
             'programs': len(rows), 'differences': [row for row in rows if not row['passed']]}]


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
