"""Media uploads (POST /wp/v2/media and follow-up attachment requests):
PHP-vs-Rust responses, full database state and the files written under
wp-content/uploads after each program.

Each program starts from the same transferred snapshot and is restored
afterwards; both upload directories start identical and the program's new
files are removed afterwards. Both sides receive each request in the same
wall-clock second (post dates and the year/month upload folder derive from
time()); a program whose requests straddle a second boundary is rerun.

Uploaded originals must match byte for byte. Generated image sub-sizes
(`-WxH` and `-scaled` files) come from a different encoder (SPEC.md §2.3;
owner-approved rule in harness/NORMALISE.md): their names, dimensions and
MIME types must match, and the `filesize` values recorded for them in
`_wp_attachment_metadata` and REST `media_details` are masked.
When the attachment's file is a generated copy (`original_image` is set:
`-scaled` or `-rotated`), the REST response's own `filesize` and the media
modal's `filesizeInBytes`/`filesizeHumanReadable` are that copy's size and are
masked too (integrator decision 2026-11-20, harness/NORMALISE.md).
All mutation is restricted to the named disposable fixture databases.
"""
import base64
import hashlib
from urllib.parse import quote
import json
import os
import re
import secrets
import shutil
import struct
import subprocess
import threading
import time
from pathlib import Path

import fixed_clock
import instance
from compare import differences, normalized

SUITE = 'media:upload'
GRID = {'action': 'query-attachments', 'post_id': '0', 'query[orderby]': 'date', 'query[order]': 'DESC',
        'query[posts_per_page]': '80', 'query[paged]': '1'}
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


def raw_route(name, data, content_type, route, user='administrator'):
    return {**raw(name, data, content_type, user=user), 'route': route}


def local(step):
    """The step with a localhost Host header (client-side media processing)."""
    return {**step, 'headers': {**step['headers'], 'Host': 'localhost'}}


def id3v2_tag(frames, version=3):
    """An ID3v2.3/2.4 tag of text frames: (frame id, text, encoding 0 to 3)."""
    def size(n, synchsafe):
        if synchsafe:
            return bytes([(n >> 21) & 0x7f, (n >> 14) & 0x7f, (n >> 7) & 0x7f, n & 0x7f])
        return struct.pack('>I', n)
    body = b''
    for fid, text, enc in frames:
        data = bytes([enc]) + text.encode(['latin-1', 'utf-16', 'utf-16-be', 'utf-8'][enc])
        body += fid.encode() + size(len(data), version == 4) + b'\x00\x00' + data
    return b'ID3' + bytes([version, 0, 0]) + size(len(body), True) + body


def upload_url(name):
    """The uploads URL a file uploaded now gets (year/month folders)."""
    return time.strftime('http://127.0.0.1:8081/wp-content/uploads/%Y/%m/') + name


def mp3_frames(header, count):
    """An untagged MPEG-1 Layer III stream of identical unpadded frames."""
    bitrates = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320]
    rates = [44100, 48000, 32000]
    length = 144 * bitrates[header[0] >> 4] * 1000 // rates[(header[0] >> 2) & 3]
    return (b'\xff\xfb' + header + bytes(length - 4)) * count


def pcm_wav(channels=1, sample_rate=8000, bits_per_sample=16, data_len=16000,
            avg_bytes_per_sec=None, extra_fmt=b''):
    """A minimal RIFF/WAVE PCM file (fmt + data chunks only)."""
    block_align = channels * (bits_per_sample // 8)
    if avg_bytes_per_sec is None:
        avg_bytes_per_sec = sample_rate * block_align
    fmt = struct.pack('<HHIIHH', 1, channels, sample_rate, avg_bytes_per_sec, block_align, bits_per_sample) + extra_fmt
    pad = b'\x00' if (data_len & 1) else b''
    body = (b'WAVE'
            + b'fmt ' + struct.pack('<I', len(fmt)) + fmt
            + b'data' + struct.pack('<I', data_len) + bytes(data_len) + pad)
    return b'RIFF' + struct.pack('<I', len(body)) + body


def mp3_xing(tag, headers, flags=3, first=b'\x90\x00', mono=False):
    """An MPEG-1 Layer III stream led by a Xing/Info header frame (no LAME
    tag) over frames whose two header bytes are given one by one."""
    bitrates = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320]
    rates = [44100, 48000, 32000]

    def length(h):
        return 144 * bitrates[h[0] >> 4] * 1000 // rates[(h[0] >> 2) & 3]
    body = b''.join(b'\xff\xfb' + h + bytes(length(h) - 4) for h in headers)
    head = b'\xff\xfb' + first + bytes(17 if mono else 32) + tag + flags.to_bytes(4, 'big')
    if flags & 1:
        head += (len(headers) + 1).to_bytes(4, 'big')
    if flags & 2:
        head += (length(first) + len(body)).to_bytes(4, 'big')
    return head + bytes(length(first) - len(head)) + body


def mp3_vbri(headers, quality=75, first=b'\x90\x00', nbytes=None, nframes=None):
    """An MPEG-1 Layer III stream led by a Fraunhofer VBRI header frame
    (hardcoded at offset 36, an empty seek table) over the given frames."""
    bitrates = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320]

    def length(h):
        return 144 * bitrates[h[0] >> 4] * 1000 // 44100
    body = b''.join(b'\xff\xfb' + h + bytes(length(h) - 4) for h in headers)
    total = length(first) + len(body)
    head = (b'\xff\xfb' + first + bytes(32) + b'VBRI' + (1).to_bytes(2, 'big') + bytes(2)
            + quality.to_bytes(2, 'big') + (total if nbytes is None else nbytes).to_bytes(4, 'big')
            + (len(headers) + 1 if nframes is None else nframes).to_bytes(4, 'big')
            + bytes(2) + (1).to_bytes(2, 'big') + (1).to_bytes(2, 'big') + (1).to_bytes(2, 'big'))
    return head + bytes(length(first) - len(head)) + body


def mp3_lame(headers, first=b'\x90\x00', mono=False, tag=b'Xing', version=b'LAME3.99r', method=1, quality=0,
             lowpass=0, abrmin=0, flags=0, srcfreq=1, noise=1, stereo=3, ath=2, preset=0):
    """An MPEG-1 Layer III stream led by a Xing/Info header frame that carries
    a LAME tag (revision 0) over frames whose two header bytes are given."""
    stream = mp3_xing(tag, headers, first=first, mono=mono)
    at = (21 if mono else 36) + 120 - 1  # the quality byte, then LAME's 0x9C..0xBF
    lame = bytes([quality]) + version.ljust(9, b'\0')[:9] + bytes([method, lowpass]) + bytes(8)
    lame += bytes([flags & 0xf0 | ath, abrmin]) + bytes(3)
    lame += bytes([noise & 3 | (stereo & 7) << 2 | (srcfreq & 3) << 6, 0]) + preset.to_bytes(2, 'big')
    return stream[:at] + lame + stream[at + len(lame):]


def id3v2_raw_tag(frames, version=3):
    """An ID3v2.3/2.4 tag of frames given as (frame id, body bytes)."""
    def size(n, synchsafe):
        if synchsafe:
            return bytes([(n >> 21) & 0x7f, (n >> 14) & 0x7f, (n >> 7) & 0x7f, n & 0x7f])
        return struct.pack('>I', n)
    body = b''
    for fid, data in frames:
        body += fid.encode() + size(len(data), version == 4) + b'\x00\x00' + data
    return b'ID3' + bytes([version, 0, 0]) + size(len(body), True) + body


def id3v1_tag(title=b'', artist=b'', album=b'', year=b'', comment=b'', genre=0, track=None):
    """A 128-byte ID3v1 (or, with a track, ID3v1.1) tag."""
    comment = comment.ljust(28, b'\0') + bytes([0, track]) if track is not None else comment.ljust(30, b'\0')
    return (b'TAG' + title.ljust(30, b'\0') + artist.ljust(30, b'\0') + album.ljust(30, b'\0')
            + year.ljust(4, b'\0') + comment + bytes([genre]))


def ape_tag(items, header=True):
    """An APEv2 tag: optional header, items (key, value) and footer."""
    body = b''.join(len(v).to_bytes(4, 'little') + bytes(4) + k + b'\0' + v for k, v in items)
    size = (len(body) + 32).to_bytes(4, 'little')
    count = len(items).to_bytes(4, 'little')

    def edge(flags):
        return b'APETAGEX' + (2000).to_bytes(4, 'little') + size + count + flags.to_bytes(4, 'little') + bytes(8)
    top = 0x80000000 if header else 0
    return (edge(top | 0x20000000) if header else b'') + body + edge(top | 0x40000000)


def lyrics3_tag(version=2, fields=((b'ETT', b'Hello'), (b'EAR', b'Me'))):
    """A Lyrics3 v1 (fixed 5100 bytes) or v2 tag."""
    if version == 1:
        return (b'LYRICSBEGIN' + b'la la').ljust(5100 - 9, b' ') + b'LYRICSEND'
    body = b'LYRICSBEGIN' + b''.join(k + b'%05d' % len(v) + v for k, v in fields)
    return body + b'%06d' % len(body) + b'LYRICS200'


def apic_frame(picture, mime=b'image/png', kind=3, description=b'', encoding=0):
    """An APIC frame body: encoding, MIME type, picture type, description, data."""
    term = b'\x00\x00' if encoding in (1, 2) else b'\x00'
    return bytes([encoding]) + mime + b'\x00' + bytes([kind]) + description + term + picture


GIF_1X1 = base64.b64decode('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7')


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


def ajax(data, fields, user='administrator', query=''):
    """A logged-in admin-ajax.php POST, as the media modal sends it."""
    from urllib.parse import urlencode
    return {'method': 'POST', 'path': '/wp-admin/admin-ajax.php' + query, 'timed': True,
            'headers': {'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8'},
            'body': urlencode(fields).encode(), 'user': None,
            'cookie': data['users'][user]['auth'] + '; ' + data['users'][user]['cookie']}


def admin_page(data, path, user='administrator'):
    """A logged-in wp-admin screen GET; it embeds time(), so it is timed."""
    return {'method': 'GET', 'path': path, 'timed': True, 'headers': {}, 'body': None, 'user': None,
            'cookie': data['users'][user]['auth'] + '; ' + data['users'][user]['cookie']}


def upload_fetch(data, attachment_id, user='administrator', fetch='3'):
    """media-new.php's follow-up POST for an uploaded item's markup ($_REQUEST
    carries the query string; the multipart body has no fields)."""
    return {'method': 'POST', 'path': f'/wp-admin/async-upload.php?attachment_id={attachment_id}&fetch={fetch}',
            'timed': True, 'headers': {'Content-Type': 'multipart/form-data; boundary=' + BOUNDARY},
            'body': f'--{BOUNDARY}--\r\n'.encode(), 'user': None,
            'cookie': data['users'][user]['auth'] + '; ' + data['users'][user]['cookie']}


def upload_attachment(data, name, body, mime, user='administrator', post_id=None, nonce=None):
    """The media modal's plupload POST: action=upload-attachment."""
    fields = {'name': name, 'action': 'upload-attachment',
              '_wpnonce': data['users'][user]['media_nonce'] if nonce is None else nonce}
    if post_id is not None:
        fields['post_id'] = post_id
    step = multipart(fields, (name, body, mime), user=None, file_field='async-upload')
    step.pop('route')
    return {**step, 'path': '/wp-admin/async-upload.php', 'timed': True,
            'cookie': data['users'][user]['auth'] + '; ' + data['users'][user]['cookie']}

def admin_form(data, path, fields, user='administrator'):
    """A logged-in wp-admin form POST (application/x-www-form-urlencoded)."""
    from urllib.parse import urlencode
    return {'method': 'POST', 'path': path, 'timed': True,
            'headers': {'Content-Type': 'application/x-www-form-urlencoded'},
            'body': urlencode(fields).encode(), 'user': None,
            'cookie': data['users'][user]['auth'] + '; ' + data['users'][user]['cookie']}


def attachment_form(data, ids, user='administrator', **changes):
    """The attachment edit screen's Update submission for the sized fixture."""
    sized = str(ids['sized'])
    fields = {'_wpnonce': data['users'][user]['sized_update_nonce'], '_wp_http_referer': f'/wp-admin/post.php?post={sized}&action=edit',
              'user_ID': str(data['users'][user]['id']), 'action': 'editpost', 'originalaction': 'editpost',
              'post_author': '0', 'post_type': 'attachment', 'original_post_status': 'inherit', 'referredby': '',
              '_wp_original_http_referer': '', 'post_ID': sized, 'post_title': 'Sized fixture',
              '_wp_attachment_image_alt': 'A sized fixture', 'excerpt': '', 'content': '',
              'attachment_url': 'http://127.0.0.1:8081/wp-content/uploads/2020/01/sized.jpg',
              'original_publish': 'Update', 'save': 'Update', 'advanced_view': '1', 'comment_status': 'open',
              'post_name': 'sized-fixture'}
    fields.update(changes)
    return admin_form(data, '/wp-admin/post.php', {k: v for k, v in fields.items() if v is not None}, user=user)


def upload_form(data, ids, name, user='administrator', **changes):
    """The edit screen's Update submission for the program's first upload
    (ids['next_upload']), an audio attachment with an empty description."""
    upload = str(ids['next_upload'])
    fields = {'_wpnonce': data['users'][user]['next_update_nonce'], '_wp_http_referer': f'/wp-admin/post.php?post={upload}&action=edit',
              'user_ID': str(data['users'][user]['id']), 'action': 'editpost', 'originalaction': 'editpost',
              'post_author': '0', 'post_type': 'attachment', 'original_post_status': 'inherit', 'referredby': '',
              '_wp_original_http_referer': '', 'post_ID': upload, 'post_title': name, 'excerpt': '', 'content': '',
              'attachment_url': f'http://127.0.0.1:8081/wp-content/uploads/{name}.mp3', '_thumbnail_id': '-1',
              'id3_artist': '', 'id3_album': '', 'original_publish': 'Update', 'save': 'Update', 'advanced_view': '1',
              'comment_status': 'open', 'post_name': name}
    fields.update(changes)
    return admin_form(data, '/wp-admin/post.php', {k: v for k, v in fields.items() if v is not None}, user=user)


def json_step(method, route, body=None, user='administrator'):
    return {'method': method, 'route': route, 'headers': {'Content-Type': 'application/json'} if body is not None else {},
            'body': json.dumps(body).encode() if body is not None else None, 'user': user}


# EXIF and IPTC test images built from the generated JPEGs.
def _exif_tiff(entries_ifd0, entries_exif, big_endian=False):
    """A TIFF structure (EXIF APP1 payload after 'Exif\\0\\0').

    entries: list of (tag, type, value) where type is 2 (ASCII), 3 (SHORT),
    4 (LONG), 5 (RATIONAL as (num, den)) or 7 (UNDEFINED bytes)."""
    e = '>' if big_endian else '<'
    sizes = {2: 1, 3: 2, 4: 4, 5: 8, 7: 1}

    def encode(kind, value):
        if kind == 2:
            data = value.encode() + b'\0'
            return len(data), data
        if kind == 3:
            return 1, struct.pack(e + 'H', value)
        if kind == 4:
            return 1, struct.pack(e + 'I', value)
        if kind == 5:
            return 1, struct.pack(e + 'II', *value)
        return len(value), value

    def ifd(entries, offset, next_ifd=0):
        entries = sorted(entries)
        head = struct.pack(e + 'H', len(entries))
        data_at = offset + 2 + 12 * len(entries) + 4
        body, extra = b'', b''
        for tag, kind, value in entries:
            count, data = encode(kind, value)
            if len(data) <= 4:
                field = data.ljust(4, b'\0')
            else:
                field = struct.pack(e + 'I', data_at + len(extra))
                extra += data + (b'\0' if len(data) % 2 else b'')
            body += struct.pack(e + 'HHI', tag, kind, count) + field
        return head + body + struct.pack(e + 'I', next_ifd) + extra

    header = (b'MM' if big_endian else b'II') + struct.pack(e + 'HI', 42, 8)
    if entries_exif:
        # Measure IFD0 with a placeholder pointer, then place the Exif IFD after it.
        probe = ifd(entries_ifd0 + [(0x8769, 4, 0)], 8)
        exif_at = 8 + len(probe)
        ifd0 = ifd(entries_ifd0 + [(0x8769, 4, exif_at)], 8)
        return header + ifd0 + ifd(entries_exif, exif_at)
    return header + ifd(entries_ifd0, 8)


def _jpeg_segment(marker, payload):
    return bytes([0xFF, marker]) + struct.pack('>H', len(payload) + 2) + payload


def with_exif(jpeg, ifd0, exif=(), big_endian=False):
    """The JPEG with an EXIF APP1 segment right after SOI."""
    app1 = _jpeg_segment(0xE1, b'Exif\0\0' + _exif_tiff(list(ifd0), list(exif), big_endian))
    return jpeg[:2] + app1 + jpeg[2:]


def with_iptc(jpeg, records):
    """The JPEG with a Photoshop APP13 IPTC block: records are (dataset, value)."""
    iptc = b''
    for dataset, value in records:
        data = value.encode()
        iptc += b'\x1c\x02' + bytes([dataset]) + struct.pack('>H', len(data)) + data
    resource = b'8BIM' + struct.pack('>H', 0x0404) + b'\0\0' + struct.pack('>I', len(iptc)) + iptc
    if len(iptc) % 2:
        resource += b'\0'
    app13 = _jpeg_segment(0xED, b'Photoshop 3.0\0' + resource)
    return jpeg[:2] + app13 + jpeg[2:]


def programs(data):
    ids = data['ids']
    image = {key: base64.b64decode(value) for key, value in data['images'].items()}
    video = {name: (Path(__file__).resolve().parent / 'media' / f'{name}.mp4').read_bytes() for name in ('64x48', '320x240', '160x90', '48x64', '64x48-aac-mono', '320x240-aac-stereo', '64x48-tail', '96x64-tail', '64x48-rot90', '64x48-rot180', '64x48-portrait', '64x48-lavf', '64x48-tags', '96x64-tail-tags', '64x48-aac-tags')}
    prose = b'Hello from the media harness.\nSecond line of plain prose.\n'
    prose_md5 = hashlib.md5(prose).hexdigest()
    png = image['png-64x48']
    thumb, medium = image['jpeg-150x150'], image['jpeg-300x225']
    exif_ifd0 = [(0x010E, 2, 'A lakeside morning'), (0x0110, 2, 'Test Camera X100'),
                 (0x013B, 2, 'Jane Photographer'), (0x8298, 2, '2026 Jane Photographer'), (0x0112, 3, 1)]
    exif_ifd = [(0x829A, 5, (1, 125)), (0x829D, 5, (28, 10)), (0x8827, 3, 200),
                (0x9004, 2, '2024:01:02 03:04:05'), (0x920A, 5, (50, 1))]
    exif_jpeg = with_exif(medium, exif_ifd0, exif_ifd)
    exif_be_jpeg = with_exif(medium, exif_ifd0, exif_ifd, big_endian=True)
    exif_comment_jpeg = with_exif(medium, [(0x0110, 2, 'Pocket Cam')],
                                  [(0x9286, 7, b'ASCII\0\0\0Shot at dawn by the lake'), (0x920A, 5, (45, 10)),
                                   (0x829A, 5, (1, 3))])
    iptc_jpeg = with_iptc(medium, [(105, 'Harbour at noon'), (120, 'Boats in the harbour'), (80, 'Sam Byline'),
                                   (116, 'Press Agency'), (25, 'harbour'), (25, 'boats')])
    return [
        ('raw-png-800-sizes', [raw('wide.png', image['png-800x600'], 'image/png')]),
        ('raw-jpeg-1600-sizes', [raw('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg')]),
        ('raw-jpeg-1600-then-get-edit', [raw('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg'),
                                         get('/wp/v2/media/{last}&context=edit')]),
        ('delete-force-sized-jpeg', [raw('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg'),
                                     json_step('DELETE', '/wp/v2/media/{last}&force=true')]),
        ('async-png-800-sizes', [async_upload(data, 'wide.png', image['png-800x600'], 'image/png')]),
        # Client-side media processing: the client makes the sub-sizes.
        ('raw-jpeg-no-sub-sizes', [{**raw('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg'),
                                    'route': '/wp/v2/media&generate_sub_sizes=false'}]),
        ('raw-jpeg-no-sub-sizes-localhost', [{**raw('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg'),
                                              'route': '/wp/v2/media&generate_sub_sizes=false&convert_format=false',
                                              'headers': {'Content-Type': 'image/jpeg', 'Host': 'localhost',
                                                          'Content-Disposition': 'attachment; filename="photo.jpg"'}}]),
        ('raw-jpeg-3000-no-sub-sizes', [{**raw('huge.jpg', image['jpeg-3000x2000'], 'image/jpeg'),
                                         'route': '/wp/v2/media&generate_sub_sizes=0'}]),
        ('multipart-png-no-sub-sizes', [multipart({'generate_sub_sizes': 'false', 'convert_format': 'false'},
                                                  ('wide.png', image['png-800x600'], 'image/png'))]),
        ('raw-png-sub-sizes-true', [{**raw('wide.png', image['png-800x600'], 'image/png'),
                                     'route': '/wp/v2/media&generate_sub_sizes=true'}]),
        # Client-side media processing (localhost): sideloaded sub-sizes and finalize.
        ('sideload-finalize', [
            local(raw_route('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg', '/wp/v2/media&generate_sub_sizes=false')),
            local(raw_route('photo-150x150.jpg', thumb, 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=thumbnail')),
            # The editor's sideloadToServer(): FormData with image_size[N].
            local(multipart({'image_size[0]': 'medium', 'image_size[1]': 'medium_large'},
                            ('photo-300x225.jpg', medium, 'image/jpeg'),
                            route='/wp/v2/media/{last}/sideload&_locale=user')),
            local(json_step('POST', '/wp/v2/media/{last}/finalize', {'sub_sizes': [
                {'image_size': 'thumbnail', 'width': 150, 'height': 150, 'file': 'photo-150x150.jpg',
                 'mime_type': 'image/jpeg', 'filesize': len(thumb)},
                {'image_size': ['medium', 'medium_large'], 'width': 300, 'height': 225, 'file': 'photo-300x225.jpg',
                 'mime_type': 'image/jpeg', 'filesize': len(medium)}]})),
            local(get('/wp/v2/media/{last}&context=edit')),
            local(json_step('DELETE', '/wp/v2/media/{last}&force=true'))]),
        ('editor-client-upload', [
            # The editor's uploadToServer() with client-side processing.
            local(multipart({'generate_sub_sizes': 'false', 'convert_format': 'false'},
                            ('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg'),
                            route='/wp/v2/media&_embed=wp:featuredmedia&_locale=user')),
            local(multipart({'image_size': 'thumbnail', 'convert_format': 'false'},
                            ('photo-150x150.jpg', thumb, 'image/jpeg'),
                            route='/wp/v2/media/{last}/sideload&_locale=user')),
            local(json_step('POST', '/wp/v2/media/{last}/finalize&_locale=user', {'sub_sizes': [
                {'image_size': 'thumbnail', 'width': 150, 'height': 150, 'file': 'photo-150x150.jpg',
                 'mime_type': 'image/jpeg', 'filesize': len(thumb)}]}))]),
        ('sideload-scaled-finalize', [
            local(raw_route('huge.jpg', image['jpeg-3000x2000'], 'image/jpeg', '/wp/v2/media&generate_sub_sizes=false')),
            local(raw_route('huge-scaled.jpg', image['jpeg-1600x1200'], 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=scaled')),
            local(json_step('POST', '/wp/v2/media/{last}/finalize', {'sub_sizes': [
                {'image_size': 'scaled', 'width': 1600, 'height': 1200, 'file': 'huge-scaled.jpg',
                 'filesize': len(image['jpeg-1600x1200']), 'original_image': 'huge.jpg'}]})),
            local(json_step('DELETE', '/wp/v2/media/{last}&force=true'))]),
        ('sideload-original-mismatch', [
            local(raw_route('huge.jpg', image['jpeg-3000x2000'], 'image/jpeg', '/wp/v2/media&generate_sub_sizes=false')),
            local(raw_route('huge-rotated.jpg', medium, 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=original'))]),
        ('sideload-errors', [
            local(raw_route('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg', '/wp/v2/media&generate_sub_sizes=false')),
            local(raw_route('photo-150x150.jpg', thumb, 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=bogus')),
            local(raw_route('photo-150x150.jpg', thumb, 'image/jpeg', '/wp/v2/media/{last}/sideload')),
            local(raw_route('photo-300x225.jpg', medium, 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=thumbnail')),
            local(raw_route('photo-150x150.jpg', thumb, 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=thumbnail',
                            user='subscriber')),
            local(raw_route('photo-150x150.jpg', thumb, 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=thumbnail',
                            user='author')),
            local(raw_route('notes.txt', prose, 'text/plain', '/wp/v2/media/{last}/sideload&image_size=thumbnail')),
            local(json_step('POST', '/wp/v2/media/{last}/finalize', {'sub_sizes': [
                {'image_size': 'thumbnail', 'width': 150, 'height': 150, 'file': 'other.jpg'}]})),
            local(json_step('POST', '/wp/v2/media/{last}/finalize', {'sub_sizes': [
                {'image_size': ['thumbnail', 'scaled'], 'file': 'photo.jpg'}]})),
            local(json_step('POST', '/wp/v2/media/{last}/finalize', {'sub_sizes': [{'image_size': 'nope'}]})),
            local(json_step('POST', '/wp/v2/media/{last}/finalize', {})),
            local(json_step('POST', '/wp/v2/media/999999/finalize', {}))]),
        ('sideload-text-attachment', [
            local(raw('notes.txt', prose, 'text/plain')),
            local(raw_route('photo-150x150.jpg', thumb, 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=thumbnail'))]),
        ('sideload-without-finalize', [
            local(raw_route('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg', '/wp/v2/media&generate_sub_sizes=false')),
            local(raw_route('photo-150x150.jpg', thumb, 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=thumbnail')),
            local(raw_route('photo-150x150.jpg', thumb, 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=thumbnail'))]),
        # The Media Library grid and media modal (admin-ajax.php query-attachments).
        ('ajax-query-attachments', [raw('photo.jpg', medium, 'image/jpeg'),
                                    raw('notes.txt', prose, 'text/plain'),
                                    ajax(data, GRID)]),
        ('ajax-query-attachments-roles', [ajax(data, GRID, user='author'), ajax(data, GRID, user='subscriber')]),
        ('ajax-query-attachments-images', [raw('wide.png', image['png-800x600'], 'image/png'),
                                           ajax(data, {**GRID, 'query[post_mime_type]': 'image'})]),
        ('ajax-query-attachments-paged', [ajax(data, {**GRID, 'query[posts_per_page]': '1', 'query[paged]': '2'}),
                                          ajax(data, {**GRID, 'query[paged]': '9'})]),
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
        ('update-locale-user', [raw('notes.txt', prose, 'text/plain'),
                                json_step('POST', '/wp/v2/media/{last}&_locale=user', {'caption': 'Locale caption'})]),
        ('multipart-embed-featuredmedia', [multipart({}, ('Small Pixel.png', png, 'image/png'),
                                                     route='/wp/v2/media&_embed=wp:featuredmedia&_locale=user')]),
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
        # upload.php list mode (WP_Media_List_Table) with real files: the
        # 60x60 thumbnail choice, srcset, "ago" dates and filename search.
        ('upload-list', [admin_page(data, '/wp-admin/upload.php?mode=list')]),
        ('upload-list-after-jpeg', [raw('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg'),
                                    admin_page(data, '/wp-admin/upload.php?mode=list')]),
        ('upload-list-small-png', [raw('pixel.png', png, 'image/png'),
                                   admin_page(data, '/wp-admin/upload.php?mode=list&attachment-filter=post_mime_type:image')]),
        ('upload-list-author', [raw('wide.png', image['png-800x600'], 'image/png', user='author'),
                                admin_page(data, '/wp-admin/upload.php?mode=list', user='author')]),
        ('upload-list-search-filename', [multipart({'title': 'Given title'}, ('notes.txt', prose, 'text/plain')),
                                         admin_page(data, '/wp-admin/upload.php?mode=list&s=notes')]),
        ('upload-list-attached', [async_upload(data, 'pixel.png', png, 'image/png', post_id=str(ids['published'])),
                                  admin_page(data, '/wp-admin/upload.php?mode=list&orderby=parent&order=desc')]),
        # post.php?action=edit for attachments (edit-form-advanced.php).
        ('edit-attachment-jpeg', [raw('photo.jpg', image['jpeg-1600x1200'], 'image/jpeg'),
                                  admin_page(data, '/wp-admin/post.php?post={last}&action=edit')]),
        ('edit-attachment-png', [async_upload(data, 'Pixel Shot.png', png, 'image/png', post_id=str(ids['published'])),
                                 admin_page(data, '/wp-admin/post.php?post={last}&action=edit')]),
        ('edit-attachment-text', [raw('notes.txt', prose, 'text/plain'),
                                  admin_page(data, '/wp-admin/post.php?post={last}&action=edit')]),
        ('edit-attachment-author', [raw('wide.png', image['png-800x600'], 'image/png', user='author'),
                                    admin_page(data, '/wp-admin/post.php?post={last}&action=edit', user='author')]),
        ('edit-attachment-sized', [admin_page(data, '/wp-admin/post.php?post=' + str(ids['sized']) + '&action=edit')]),
        ('edit-attachment-sized-author', [admin_page(data, '/wp-admin/post.php?post=' + str(ids['sized']) + '&action=edit',
                                                     user='author')]),
        ('edit-attachment-subscriber', [raw('notes.txt', prose, 'text/plain'),
                                        admin_page(data, '/wp-admin/post.php?post={last}&action=edit', user='subscriber')]),
        ('edit-attachment-missing', [admin_page(data, '/wp-admin/post.php?post=999999&action=edit')]),
        # EXIF and IPTC metadata (wp_read_image_metadata): image_meta, and the
        # title and caption defaults of the REST and async uploaders.
        ('raw-jpeg-exif', [raw('camera.jpg', exif_jpeg, 'image/jpeg'), get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-be', [raw('camera.jpg', exif_be_jpeg, 'image/jpeg'), get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-comment', [raw('camera.jpg', exif_comment_jpeg, 'image/jpeg'),
                                   get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-iptc', [raw('press.jpg', iptc_jpeg, 'image/jpeg'), get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-iptc-exif', [raw('press.jpg', with_exif(iptc_jpeg, exif_ifd0, exif_ifd), 'image/jpeg'),
                                get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-titled', [{**raw('camera.jpg', exif_jpeg, 'image/jpeg'), 'route': '/wp/v2/media&title=Given'},
                                  get('/wp/v2/media/{last}&context=edit')]),
        ('async-jpeg-exif', [async_upload(data, 'camera.jpg', exif_jpeg, 'image/jpeg'),
                             get('/wp/v2/media/{last}&context=edit')]),
        ('async-jpeg-iptc', [async_upload(data, 'press.jpg', iptc_jpeg, 'image/jpeg'),
                             get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-orientation-1', [raw('upright.jpg', with_exif(image['jpeg-300x225'], [(0x0112, 3, 1)]), 'image/jpeg'),
                                         get('/wp/v2/media/{last}&context=edit')]),
        # EXIF orientations 2-8: wp_create_image_subsizes() saves a -rotated
        # copy (dimensions swapped for 5-8) and sub-sizes from the turned
        # original; over the threshold the -scaled copy is turned instead;
        # generate_sub_sizes=false turns nothing; post-process turns its
        # source by the file's own orientation.
        ('raw-jpeg-exif-orientation-2', [raw('turned.jpg', with_exif(image['jpeg-300x225'], [(0x0112, 3, 2)]), 'image/jpeg'),
                                         get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-orientation-3', [raw('turned.jpg', with_exif(image['jpeg-300x225'], [(0x0112, 3, 3)]), 'image/jpeg'),
                                         get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-orientation-4', [raw('turned.jpg', with_exif(image['jpeg-300x225'], [(0x0112, 3, 4)]), 'image/jpeg'),
                                         get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-orientation-5', [raw('turned.jpg', with_exif(image['jpeg-300x225'], [(0x0112, 3, 5)]), 'image/jpeg'),
                                         get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-orientation-6', [raw('turned.jpg', with_exif(image['jpeg-300x225'], [(0x0112, 3, 6)]), 'image/jpeg'),
                                         get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-orientation-7', [raw('turned.jpg', with_exif(image['jpeg-300x225'], [(0x0112, 3, 7)]), 'image/jpeg'),
                                         get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-orientation-8', [raw('turned.jpg', with_exif(image['jpeg-300x225'], [(0x0112, 3, 8)]), 'image/jpeg'),
                                         get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-orientation-6-scaled', [raw('turned.jpg', with_exif(image['jpeg-2600x80'], [(0x0112, 3, 6)]), 'image/jpeg'),
                                                get('/wp/v2/media/{last}&context=edit')]),
        ('raw-jpeg-exif-orientation-6-no-sub-sizes', [{**raw('turned.jpg', with_exif(image['jpeg-300x225'], [(0x0112, 3, 6)]), 'image/jpeg'),
                                                       'route': '/wp/v2/media&generate_sub_sizes=false'},
                                                      json_step('POST', '/wp/v2/media/{last}/post-process',
                                                                {'action': 'create-image-subsizes'})]),
        # Non-ASCII upload names: remove_accents() in sanitize_file_name()
        # and sanitize_title(), the raw title kept from the name.
        ('multipart-accented-name', [multipart({}, ('Café crème.png', png, 'image/png')),
                                     get('/wp/v2/media/{last}&context=edit')]),
        ('multipart-accented-titled', [multipart({'title': 'Ærøskøbing harbour'}, ('pixel.png', png, 'image/png')),
                                       get('/wp/v2/media/{last}&context=edit')]),
        ('async-accented-name', [async_upload(data, 'Ångström Ünïcode.txt', prose, 'text/plain'),
                                 get('/wp/v2/media/{last}&context=edit')]),
        ('async-quoted-name', [async_upload(data, '“Quoted” «notes».txt', prose, 'text/plain'),
                               get('/wp/v2/media/{last}&context=edit')]),
        ('async-accented-name-twice', [async_upload(data, 'Résumé.txt', prose, 'text/plain'),
                                       async_upload(data, 'Résumé.txt', prose, 'text/plain'),
                                       get('/wp/v2/media/{last}&context=edit')]),
        # async-upload.php: the fetch=3 item markup and wp_ajax_upload_attachment.
        ('async-fetch-image', [async_upload(data, 'wide.png', image['png-800x600'], 'image/png'),
                               upload_fetch(data, '{last}')]),
        ('async-fetch-text', [async_upload(data, 'notes.txt', prose, 'text/plain'), upload_fetch(data, '{last}')]),
        ('async-fetch-author', [async_upload(data, 'notes.txt', prose, 'text/plain', user='author'),
                                upload_fetch(data, '{last}', user='author')]),
        ('ajax-upload-attachment', [upload_attachment(data, 'wide.png', image['png-800x600'], 'image/png')]),
        ('ajax-upload-attachment-post', [upload_attachment(data, 'pixel.png', png, 'image/png',
                                                           post_id=str(ids['published']))]),
        ('ajax-upload-attachment-post-zero', [upload_attachment(data, 'pixel.png', png, 'image/png', post_id='0')]),
        ('ajax-upload-attachment-text', [upload_attachment(data, 'notes.txt', prose, 'text/plain', user='author')]),
        ('ajax-upload-attachment-bad-type', [upload_attachment(data, 'script.exe', prose, 'application/octet-stream')]),
        ('ajax-upload-attachment-no-nonce', [{**upload_attachment(data, 'pixel.png', png, 'image/png'),
                                              'body': upload_attachment(data, 'pixel.png', png, 'image/png',
                                                                        nonce='')['body']}]),
        ('ajax-upload-attachment-subscriber', [upload_attachment(data, 'pixel.png', png, 'image/png', user='subscriber')]),
        # The media modal's save-attachment (wp_ajax_save_attachment).
        ('ajax-save-attachment', [ajax(data, {'action': 'save-attachment', 'id': str(ids['sized']),
                                              'nonce': data['users']['administrator']['sized_update_nonce'],
                                              'changes[title]': 'Renamed fixture', 'changes[caption]': 'New caption',
                                              'changes[description]': 'New description', 'changes[alt]': '  Spaced   alt  '}),
                                  get('/wp/v2/media/' + str(ids['sized']) + '&context=edit')]),
        ('ajax-save-attachment-parent', [ajax(data, {'action': 'save-attachment', 'id': str(ids['sized']),
                                                     'nonce': data['users']['administrator']['sized_update_nonce'],
                                                     'changes[parent]': str(ids['published'])}),
                                         get('/wp/v2/media/' + str(ids['sized']) + '&context=edit')]),
        ('ajax-save-attachment-same-alt', [ajax(data, {'action': 'save-attachment', 'id': str(ids['sized']),
                                                       'nonce': data['users']['administrator']['sized_update_nonce'],
                                                       'changes[alt]': 'A sized fixture', 'changes[status]': 'trash'})]),
        ('ajax-save-attachment-bad-nonce', [ajax(data, {'action': 'save-attachment', 'id': str(ids['sized']),
                                                        'changes[title]': 'Nope'})]),
        ('ajax-save-attachment-no-changes', [ajax(data, {'action': 'save-attachment', 'id': str(ids['sized']),
                                                         'nonce': data['users']['administrator']['sized_update_nonce']})]),
        ('ajax-save-attachment-author', [ajax(data, {'action': 'save-attachment', 'id': str(ids['sized']),
                                                     'nonce': data['users']['author']['sized_update_nonce'],
                                                     'changes[title]': 'Not mine'}, user='author')]),
        ('ajax-save-attachment-not-attachment', [ajax(data, {'action': 'save-attachment', 'id': str(ids['sized_post']),
                                                             'nonce': data['users']['administrator']['sized_update_nonce'],
                                                             'changes[title]': 'Nope'})]),
        # post.php?action=delete for attachments (wp_delete_attachment, force).
        ('post-delete-attachment', [admin_page(data, '/wp-admin/post.php?post=' + str(ids['sized']) + '&action=delete&_wpnonce='
                                               + data['users']['administrator']['sized_delete_nonce']),
                                    get('/wp/v2/media/' + str(ids['sized']))]),
        ('post-delete-attachment-referer', [{**admin_page(data, '/wp-admin/post.php?post=' + str(ids['sized'])
                                                          + '&action=delete&_wpnonce='
                                                          + data['users']['administrator']['sized_delete_nonce']),
                                             'headers': {'Referer': 'http://127.0.0.1:8081/wp-admin/upload.php?mode=list'}}]),
        ('post-delete-attachment-bad-nonce', [admin_page(data, '/wp-admin/post.php?post=' + str(ids['sized'])
                                                         + '&action=delete&_wpnonce=0123456789')]),
        ('post-delete-attachment-author', [admin_page(data, '/wp-admin/post.php?post=' + str(ids['sized']) + '&action=delete&_wpnonce='
                                                      + data['users']['author']['sized_delete_nonce'], user='author')]),
        # post.php editpost for attachments (edit_post, redirect_post) and
        # the edit screen's "Media file updated." notice.
        ('post-editpost-attachment', [attachment_form(data, ids, post_title='Renamed fixture', excerpt='A caption',
                                                      content='A description', _wp_attachment_image_alt='  New   alt ',
                                                      comment_status=None, ping_status='open'),
                                      get('/wp/v2/media/' + str(ids['sized']) + '&context=edit')]),
        ('post-editpost-attachment-slug-author', [attachment_form(data, ids, post_name='renamed-slug',
                                                                  post_author_override=str(data['users']['author']['id'])),
                                                  get('/wp/v2/media/' + str(ids['sized']) + '&context=edit')]),
        ('post-editpost-attachment-bad-nonce', [attachment_form(data, ids, _wpnonce='0123456789')]),
        ('post-editpost-attachment-author', [attachment_form(data, ids, user='author', post_title='Not mine')]),
        ('post-edit-attachment-message', [admin_page(data, '/wp-admin/post.php?post=' + str(ids['sized']) + '&action=edit&message=1')]),
        ('post-edit-attachment-message-out-of-range', [admin_page(data, '/wp-admin/post.php?post=' + str(ids['sized'])
                                                                  + '&action=edit&message=11')]),
        # upload.php list-mode bulk actions (delete, attach, detach), the
        # filter-submit redirect and the result notices.
        ('upload-bulk-delete', [admin_page(data, '/wp-admin/upload.php?mode=list&action=delete&media%5B%5D=' + str(ids['sized'])
                                           + '&_wpnonce=' + data['users']['administrator']['bulk_media_nonce']),
                                get('/wp/v2/media/' + str(ids['sized']))]),
        ('upload-bulk-delete-referer', [{**admin_page(data, '/wp-admin/upload.php?mode=list&action=delete&media%5B%5D='
                                                      + str(ids['sized']) + '&_wpnonce='
                                                      + data['users']['administrator']['bulk_media_nonce']),
                                         'headers': {'Referer': 'http://127.0.0.1:8081/wp-admin/upload.php?mode=list&paged=1&deleted=3'}}]),
        ('upload-bulk-bad-nonce', [admin_page(data, '/wp-admin/upload.php?mode=list&action=delete&media%5B%5D='
                                              + str(ids['sized']) + '&_wpnonce=0123456789')]),
        ('upload-bulk-no-action', [admin_page(data, '/wp-admin/upload.php?mode=list&action=-1&media%5B%5D=' + str(ids['sized'])
                                              + '&_wpnonce=' + data['users']['administrator']['bulk_media_nonce'])]),
        ('upload-bulk-attach', [admin_page(data, '/wp-admin/upload.php?mode=list&found_post_id=' + str(ids['published'])
                                           + '&media%5B%5D=' + str(ids['sized']) + '&_wpnonce='
                                           + data['users']['administrator']['bulk_media_nonce']),
                                get('/wp/v2/media/' + str(ids['sized']) + '&context=edit')]),
        ('upload-bulk-detach', [async_upload(data, 'pixel.png', png, 'image/png', post_id=str(ids['published'])),
                                admin_page(data, '/wp-admin/upload.php?mode=list&parent_post_id=' + str(ids['published'])
                                           + '&media%5B%5D={last}&_wpnonce=' + data['users']['administrator']['bulk_media_nonce']),
                                get('/wp/v2/media/{last}&context=edit')]),
        ('upload-bulk-author-delete', [admin_page(data, '/wp-admin/upload.php?mode=list&action=delete&media%5B%5D='
                                                  + str(ids['sized']) + '&_wpnonce=' + data['users']['author']['bulk_media_nonce'],
                                                  user='author')]),
        ('upload-filter-redirect', [admin_page(data, '/wp-admin/upload.php?mode=list&m=0&filter_action=Filter'
                                               '&_wp_http_referer=%2Fwp-admin%2Fupload.php%3Fmode%3Dlist&_wpnonce='
                                               + data['users']['administrator']['bulk_media_nonce'])]),
        ('upload-filter-redirect-array', [admin_page(data, '/wp-admin/upload.php?mode=list&m=0&filter_action=Filter'
                                                    '&_wp_http_referer%5B%5D=%2Fwp-admin%2Fupload.php&_wpnonce='
                                                    + data['users']['administrator']['bulk_media_nonce'])]),
        ('upload-list-deleted-notice', [admin_page(data, '/wp-admin/upload.php?mode=list&deleted=2')]),
        ('upload-list-detach-notice', [admin_page(data, '/wp-admin/upload.php?mode=list&detach=1&paged=1')]),
        ('upload-list-message-notice', [admin_page(data, '/wp-admin/upload.php?mode=list&message=1')]),
        ('upload-grid-attached-notice', [admin_page(data, '/wp-admin/upload.php?mode=grid&attached=1203')]),
        ('upload-grid-posted-notice', [admin_page(data, '/wp-admin/upload.php?mode=grid&posted=1')]),
        # The media modal's get-attachment and delete-post actions, and the
        # query-attachments search, parent and author arguments.
        ('ajax-get-attachment', [ajax(data, {'action': 'get-attachment', 'id': str(ids['sized'])})]),
        ('ajax-get-attachment-missing', [ajax(data, {'action': 'get-attachment', 'id': '999999'}),
                                         ajax(data, {'action': 'get-attachment', 'id': str(ids['sized_post'])}),
                                         ajax(data, {'action': 'get-attachment'})]),
        ('ajax-get-attachment-subscriber', [ajax(data, {'action': 'get-attachment', 'id': str(ids['sized'])}, user='subscriber')]),
        ('ajax-delete-post-attachment', [ajax(data, {'action': 'delete-post', 'id': str(ids['sized']),
                                                     '_wpnonce': data['users']['administrator']['sized_delete_nonce']}),
                                         get('/wp/v2/media/' + str(ids['sized']))]),
        ('ajax-delete-post-bad-nonce', [ajax(data, {'action': 'delete-post', 'id': str(ids['sized']), '_wpnonce': '0123456789'})]),
        ('ajax-delete-post-author', [ajax(data, {'action': 'delete-post', 'id': str(ids['sized']),
                                                 '_ajax_nonce': data['users']['author']['sized_delete_nonce']}, user='author')]),
        ('ajax-query-attachments-search', [raw('harbour-view.png', png, 'image/png'),
                                           ajax(data, {**GRID, 'query[s]': 'harbour'}),
                                           ajax(data, {**GRID, 'query[s]': 'sized'}),
                                           ajax(data, {**GRID, 'query[s]': 'no-such-media'})]),
        ('ajax-query-attachments-parent-author', [async_upload(data, 'pixel.png', png, 'image/png', post_id=str(ids['published'])),
                                                  raw('wide.png', image['png-800x600'], 'image/png', user='author'),
                                                  ajax(data, {**GRID, 'query[post_parent]': str(ids['published'])}),
                                                  ajax(data, {**GRID, 'query[author]': str(data['users']['author']['id'])})]),
        # POST /wp/v2/media/{id}/post-process (wp_update_image_subsizes): the
        # sub-sizes a generate_sub_sizes=false upload skipped, a no-op for a
        # complete upload, and the action argument's validation.
        ('rest-post-process-missing-sizes', [{**raw('photo.jpg', medium, 'image/jpeg'),
                                              'route': '/wp/v2/media&generate_sub_sizes=false'},
                                             json_step('POST', '/wp/v2/media/{last}/post-process',
                                                       {'action': 'create-image-subsizes'})]),
        ('rest-post-process-complete', [raw('wide.png', image['png-800x600'], 'image/png'),
                                        json_step('POST', '/wp/v2/media/{last}/post-process',
                                                  {'action': 'create-image-subsizes'})]),
        ('rest-post-process-text', [raw('notes.txt', prose, 'text/plain'),
                                    json_step('POST', '/wp/v2/media/{last}/post-process', {'action': 'create-image-subsizes'})]),
        ('rest-post-process-bad-action', [json_step('POST', '/wp/v2/media/' + str(ids['sized']) + '/post-process',
                                                    {'action': 'other'}),
                                          json_step('POST', '/wp/v2/media/' + str(ids['sized']) + '/post-process', {})]),
        ('rest-post-process-missing', [json_step('POST', '/wp/v2/media/999999/post-process', {'action': 'create-image-subsizes'})]),
        ('rest-post-process-author', [json_step('POST', '/wp/v2/media/' + str(ids['sized']) + '/post-process',
                                                {'action': 'create-image-subsizes'}, user='author')]),
        # POST admin-ajax.php?action=media-create-image-subsizes (wp_ajax_media_create_image_subsizes):
        # missing sub-sizes, legacy support, failed-upload cleanup, and error paths.
        ('ajax-media-create-subsizes-missing', [
            {**raw('wide.png', image['png-800x600'], 'image/png'),
             'route': '/wp/v2/media&generate_sub_sizes=false'},
            ajax(data, {'action': 'media-create-image-subsizes', 'attachment_id': '{last}',
                        '_wpnonce': data['users']['administrator']['media_nonce']}),
        ]),
        ('ajax-media-create-subsizes-legacy', [
            {**raw('wide.png', image['png-800x600'], 'image/png'),
             'route': '/wp/v2/media&generate_sub_sizes=false'},
            ajax(data, {'action': 'media-create-image-subsizes', 'attachment_id': '{last}',
                        '_legacy_support': '1',
                        '_ajax_nonce': data['users']['administrator']['media_nonce']}),
        ]),
        ('ajax-media-create-subsizes-cleanup', [
            {**raw('wide.png', image['png-800x600'], 'image/png'),
             'route': '/wp/v2/media&generate_sub_sizes=false'},
            ajax(data, {'action': 'media-create-image-subsizes', 'attachment_id': '{last}',
                        '_wp_upload_failed_cleanup': '1',
                        '_wpnonce': data['users']['administrator']['media_nonce']}),
        ]),
        ('ajax-media-create-subsizes-cleanup-old', [
            ajax(data, {'action': 'media-create-image-subsizes', 'attachment_id': str(ids['sized']),
                        '_wp_upload_failed_cleanup': '1',
                        '_wpnonce': data['users']['administrator']['media_nonce']}),
        ]),
        ('ajax-media-create-subsizes-errors', [
            ajax(data, {'action': 'media-create-image-subsizes', 'attachment_id': str(ids['sized']),
                        '_wpnonce': '0123456789'}),
            ajax(data, {'action': 'media-create-image-subsizes', 'attachment_id': str(ids['sized']),
                        '_wpnonce': data['users']['subscriber']['media_nonce']}, user='subscriber'),
            ajax(data, {'action': 'media-create-image-subsizes',
                        '_wpnonce': data['users']['administrator']['media_nonce']}),
            ajax(data, {'action': 'media-create-image-subsizes', 'attachment_id': '999999',
                        '_wpnonce': data['users']['administrator']['media_nonce']}),
            raw('notes.txt', prose, 'text/plain'),
            ajax(data, {'action': 'media-create-image-subsizes', 'attachment_id': '{last}',
                        '_wpnonce': data['users']['administrator']['media_nonce']}),
            admin_page(data, '/wp-admin/admin-ajax.php?action=media-create-image-subsizes'),
        ]),
        # query-attachments post__in / post__not_in lists (the gallery
        # frame's selection order) and orderby=post__in.
        ('ajax-query-attachments-post-in', [raw('pixel.png', png, 'image/png'),
                                            ajax(data, {**GRID, 'query[post__in][]': str(ids['sized']),
                                                        'query[orderby]': 'post__in'}),
                                            ajax(data, {**GRID, 'query[post__not_in][]': str(ids['sized'])})]),
        # The [gallery] shortcode on the front end (gallery_shortcode, html5):
        # explicit ids with each link mode, and the post's attached images.
        ('front-gallery-shortcode-ids', [json_step('POST', '/wp/v2/posts', {
                                             'title': 'Gallery ids', 'status': 'publish',
                                             'content': '[gallery ids="' + str(ids['sized']) + '" columns="2"]\n\n'
                                                        '[gallery ids="' + str(ids['sized']) + '" link="file" size="medium"]\n\n'
                                                        '[gallery ids="' + str(ids['sized']) + '" link="none"]'}),
                                         page('/?p={last}')]),
        ('front-gallery-shortcode-children', [json_step('POST', '/wp/v2/posts', {
                                                  'title': 'Gallery children', 'status': 'publish',
                                                  'content': '[gallery]'}),
                                              {**raw('wide.png', image['png-800x600'], 'image/png'),
                                               'route': '/wp/v2/media&post={last}'},
                                              page('/?name=gallery-children')]),
        ('front-gallery-shortcode-empty', [json_step('POST', '/wp/v2/posts', {
                                               'title': 'Gallery empty', 'status': 'publish',
                                               'content': '[gallery ids="999999"]\n\n[gallery ids="999998" orderby="rand"]'}),
                                           page('/?p={last}')]),
        # [gallery] options: exclude, item/icon/caption tags (invalid ones
        # fall back to dl/dt/dd), orderby/order handed to WP_Query (an unknown
        # order is DESC), attached to the post after it is created (post id =
        # the first upload id + 2).
        ('front-gallery-shortcode-options', [
            {**raw('alpha.png', image['png-800x600'], 'image/png')},
            {**raw('bravo.png', png, 'image/png')},
            json_step('POST', '/wp/v2/posts', {
                'title': 'Gallery options', 'status': 'publish',
                'content': f'[gallery exclude="{ids["next_upload"]}" itemtag="li" icontag="span" captiontag="p"]\n\n'
                           '[gallery orderby="ID" order="desc" itemtag="script" icontag="b" captiontag="nope"]\n\n'
                           '[gallery orderby="title" order="bogus" columns="2" link="file"]\n\n'
                           '[gallery orderby="post_date" order="ASC" size="full" link="none"]\n\n'
                           '[gallery orderby="post__in"]'}),
            json_step('POST', f'/wp/v2/media/{ids["next_upload"]}', {'post': ids['next_upload'] + 2, 'caption': 'Alpha caption'}),
            json_step('POST', f'/wp/v2/media/{ids["next_upload"] + 1}', {'post': ids['next_upload'] + 2, 'caption': 'Bravo "caption"'}),
            page('/?p=' + str(ids['next_upload'] + 2))]),
        ('front-gallery-shortcode-include-orders', [
            {**raw('alpha.png', image['png-800x600'], 'image/png')},
            {**raw('bravo.png', png, 'image/png')},
            json_step('POST', '/wp/v2/posts', {
                'title': 'Gallery include orders', 'status': 'publish',
                'content': f'[gallery ids="{ids["next_upload"] + 1},{ids["next_upload"]}"]\n\n'
                           f'[gallery ids="{ids["next_upload"] + 1},{ids["next_upload"]}" orderby="ID" order="DESC"]\n\n'
                           f'[gallery include="{ids["next_upload"]},{ids["next_upload"] + 1}" orderby="title" order="ASC" itemtag="div"]\n\n'
                           f'[gallery ids="{ids["next_upload"]},{ids["next_upload"] + 1}" orderby="menu_order" order="x"]'}),
            page('/?p=' + str(ids['next_upload'] + 2))]),
        # [gallery] parent visibility & password checks (draft, private, and
        # password-protected parents for visitors and admins).
        ('front-gallery-shortcode-parents', [
            json_step('POST', '/wp/v2/posts', {'title': 'Gallery draft parent', 'status': 'draft'}),
            {**raw('draft.png', png, 'image/png'), 'route': '/wp/v2/media&post={last}'},
            json_step('POST', '/wp/v2/posts', {'title': 'Gallery private parent', 'status': 'private'}),
            {**raw('private.png', png, 'image/png'), 'route': '/wp/v2/media&post={last}'},
            json_step('POST', '/wp/v2/posts', {'title': 'Gallery secret parent', 'status': 'publish', 'password': 'secret'}),
            {**raw('secret.png', png, 'image/png'), 'route': '/wp/v2/media&post={last}'},
            json_step('POST', '/wp/v2/posts', {
                'title': 'Gallery parent checks', 'status': 'publish',
                'content': f'[gallery id="{ids["next_upload"]}"]\n\n'
                           f'[gallery id="{ids["next_upload"] + 2}"]\n\n'
                           f'[gallery id="{ids["next_upload"] + 4}"]'}),
            page('/?p=' + str(ids['next_upload'] + 6)),
            page('/?p=' + str(ids['next_upload'] + 6), user='administrator')]),
        # [gallery] in feeds (including link="none" passing shortcode attrs)
        # and wp_get_attachment_link's filename fallback when title is empty.
        ('front-gallery-shortcode-feed-and-file', [
            {**raw('my.photo.png', image['png-800x600'], 'image/png')},
            json_step('POST', f'/wp/v2/media/{ids["next_upload"]}', {'title': ''}),
            json_step('POST', '/wp/v2/posts', {
                'title': 'Gallery feed and filename', 'status': 'publish',
                'content': f'[gallery ids="{ids["next_upload"]}" size="none"]\n\n'
                           f'[gallery ids="{ids["next_upload"]}" size="none" link="file"]\n\n'
                           f'[gallery ids="{ids["next_upload"]}" link="none"]\n\n'
                           f'[gallery ids="{ids["next_upload"]}" link="file" size="medium"]\n\n'
                           f'[gallery ids="{ids["next_upload"]}"]'}),
            page('/?p=' + str(ids['next_upload'] + 1)),
            page('/?feed=rss2')]),
        # The site-logo block: the site_logo option as the custom logo, the
        # width attribute resizing the image (srcset follows), isLink false
        # removing the anchor, and _blank adding target and aria-label.
        ('front-site-logo-block', [
            {**raw('logo.png', image['png-800x600'], 'image/png')},
            json_step('POST', '/wp/v2/settings', {'site_logo': ids['next_upload']}),
            json_step('POST', '/wp/v2/posts', {
                'title': 'Site logo block', 'status': 'publish',
                'content': '<!-- wp:site-logo /-->\n\n'
                           '<!-- wp:site-logo {"width":100} /-->\n\n'
                           '<!-- wp:site-logo {"isLink":false} /-->\n\n'
                           '<!-- wp:site-logo {"width":333.5,"isLink":true,"linkTarget":"_blank","align":"wide"} /-->\n\n'
                           '<!-- wp:site-logo {"width":0,"isLink":false,"className":"x"} /-->'}),
            page('/?p=' + str(ids['next_upload'] + 1))]),
        # A logo with alt text (kept instead of the site title), and the
        # same post once the option is cleared (no logo: empty output).
        ('front-site-logo-alt', [
            {**raw('logo.png', image['png-800x600'], 'image/png')},
            json_step('POST', f'/wp/v2/media/{ids["next_upload"]}', {'alt_text': 'Harbour "logo"'}),
            json_step('POST', '/wp/v2/settings', {'site_logo': ids['next_upload']}),
            json_step('POST', '/wp/v2/posts', {
                'title': 'Site logo alt', 'status': 'publish',
                'content': '<!-- wp:site-logo {"width":40} /-->\n\nafter'}),
            page('/?p=' + str(ids['next_upload'] + 1)),
            json_step('POST', '/wp/v2/settings', {'site_logo': 999999}),
            page('/?p=' + str(ids['next_upload'] + 1))]),
        # GET /wp/v2/media collection filters: media_type, mime_type and the
        # search that also matches file names (parent=0 leaves out att-self,
        # whose parent cycle is a PHP fatal error).
        ('rest-media-type-filters', [raw('notes.txt', prose, 'text/plain'), raw('harbour-view.png', png, 'image/png'),
                                     get('/wp/v2/media&parent=0&media_type=image', user=None),
                                     get('/wp/v2/media&parent=0&media_type[]=text&media_type[]=image', user=None),
                                     get('/wp/v2/media&parent=0&mime_type=image/png', user=None),
                                     get('/wp/v2/media&parent=0&mime_type=image/x-unknown', user=None),
                                     get('/wp/v2/media&parent=0&media_type=bogus', user=None)]),
        ('rest-media-search', [raw('harbour-view.png', png, 'image/png'),
                               get('/wp/v2/media&parent=0&search=harbour', user=None),
                               get('/wp/v2/media&parent=0&search=sized', user=None),
                               get('/wp/v2/media&parent=0&search=nothing-here', user=None)]),
        # [video] and [audio] without sources on a post with no attached
        # media: null output.
        ('front-media-shortcodes-empty', [json_step('POST', '/wp/v2/posts', {
                                              'title': 'Media shortcodes', 'status': 'publish',
                                              'content': 'Before\n\n[video]\n\n[audio]\n\nAfter'}),
                                          page('/?p={last}')]),
        # [audio] with a source: the mediaelement markup, late styles and
        # footer scripts; a source of another type is a plain link.
        ('front-media-audio-src', [json_step('POST', '/wp/v2/posts', {
                                       'title': 'Audio source', 'status': 'publish',
                                       'content': 'Before\n\n[audio src="http://example.org/song.mp3"]\n\n[audio src="http://example.org/notes.txt"]\n\nAfter'}),
                                   page('/?p={last}')]),
        # Boolean, preload and type attributes, a source with a query
        # string, and the logged-in page with the toolbar.
        # Untagged constant-bitrate MP3 uploads (wp_read_audio_metadata):
        # REST raw and multipart, the admin uploader, and other frame shapes.
        ('raw-mp3-cbr', [raw('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg'), get('/wp/v2/media/{last}'),
                         page('/?attachment_id={last}')]),
        ('raw-mp3-mono-48k', [raw('mono.mp3', mp3_frames(b'\x54\xc0', 75), 'audio/mpeg')]),
        ('raw-mp3-joint-320k', [raw('joint.mp3', mp3_frames(b'\xe8\x40', 130), 'audio/mpeg')]),
        ('raw-mp3-one-frame', [raw('blip.mp3', mp3_frames(b'\xe8\x00', 1), 'audio/mpeg')]),
        # Under 170 bytes getID3's tag probes throw: only the file size.
        ('raw-mp3-under-170-bytes', [raw('p144.mp3', mp3_frames(b'\x18\x00', 1), 'audio/mpeg')]),
        ('raw-mp3-under-128-bytes', [raw('p96.mp3', mp3_frames(b'\x14\x00', 1), 'audio/mpeg')]),
        ('raw-mp3-two-small-frames', [raw('blips.mp3', mp3_frames(b'\x10\x00', 2), 'audio/mpeg')]),
        ('async-mp3-post', [async_upload(data, 'tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg', post_id=str(ids['published'])),
                            admin_page(data, '/wp-admin/upload.php?mode=list')]),
        # The uploader's audio description ("tone".) on the edit screen.
        ('async-mp3-edit', [async_upload(data, 'tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                            admin_page(data, '/wp-admin/post.php?post={last}&action=edit')]),
        # Audio attachments in the media modal: length, ID3 keys and icon.
        ('ajax-query-attachments-audio', [raw('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                          raw('long.mp3', mp3_frames(b'\xe8\x40', 1600), 'audio/mpeg'),
                                          raw('p96.mp3', mp3_frames(b'\x14\x00', 1), 'audio/mpeg'),
                                          ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('attachment-edit-audio', [raw('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                   admin_page(data, '/wp-admin/post.php?post={last}&action=edit')]),
        # Saving the audio edit screen: ID3 fields into the metadata.
        ('attachment-save-audio', [raw('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                   upload_form(data, ids, 'tone', id3_artist='The Band', id3_album='First Light'),
                                   admin_page(data, '/wp-admin/post.php?post={last}&action=edit'),
                                   ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('attachment-save-audio-blank', [raw('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                         upload_form(data, ids, 'tone', id3_artist=None, id3_album=None)]),
        # The media modal's save-attachment with ID3 fields for audio.
        ('ajax-save-attachment-audio', [raw('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                        ajax(data, {'action': 'save-attachment', 'id': str(ids['next_upload']),
                                                    'nonce': data['users']['administrator']['next_update_nonce'],
                                                    'changes[artist]': 'Solo Act', 'changes[title]': 'Renamed tone'}),
                                        ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('front-media-playlist', [raw('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                  json_step('POST', '/wp/v2/posts', {
                                      'title': 'Playlist', 'status': 'publish',
                                      'content': f'Songs\n\n[playlist ids="{ids["next_upload"]}"]'}),
                                  page('/?p={last}')]),
        # Two tracks in ids order, attribute variants (images="false" is
        # still truthy for the images), and an attached-children playlist.
        ('front-media-playlist-attrs', [raw('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                        raw('long.mp3', mp3_frames(b'\xe8\x40', 70), 'audio/mpeg'),
                                        json_step('POST', '/wp/v2/posts', {
                                            'title': 'Playlist attributes', 'status': 'publish',
                                            'content': f'[playlist ids="{ids["next_upload"] + 1},{ids["next_upload"]}" style="dark" tracklist="false" images="false" artists="0"]'}),
                                        page('/?p={last}')]),
        ('front-media-playlist-children', [json_step('POST', '/wp/v2/posts', {
                                               'title': 'Children playlist', 'slug': 'children-playlist', 'status': 'publish',
                                               'content': '[playlist]\n\n[playlist type="audio" order="DESC"]'}),
                                           raw_route('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg', '/wp/v2/media&post={last}'),
                                           page('/?name=children-playlist'),
                                           page('/?name=children-playlist', user='administrator')]),
        # Untagged single-track H.264 MP4 uploads (wp_read_video_metadata).
        ('raw-mp4-h264', [raw('clip.mp4', video['64x48'], 'video/mp4'), get('/wp/v2/media/{last}')]),
        ('raw-mp4-sizes', [raw('wide.mp4', video['320x240'], 'video/mp4'), raw('short.mp4', video['160x90'], 'video/mp4'),
                           raw('tall.mp4', video['48x64'], 'video/mp4')]),
        # Movie atom after the media data (ffmpeg without faststart): the
        # bitrate counts the movie atom as part of the data.
        ('raw-mp4-moov-last', [raw('clip.mp4', video['64x48-tail'], 'video/mp4'), get('/wp/v2/media/{last}'),
                               raw('live.mp4', video['96x64-tail'], 'video/mp4'), get('/wp/v2/media/{last}')]),
        # Rotated tracks: getID3 reports the sample entry's size whatever the
        # tkhd matrix and display size say.
        ('raw-mp4-rotated', [raw('r90.mp4', video['64x48-rot90'], 'video/mp4'), get('/wp/v2/media/{last}'),
                             raw('r180.mp4', video['64x48-rot180'], 'video/mp4'), get('/wp/v2/media/{last}'),
                             raw('phone.mp4', video['64x48-portrait'], 'video/mp4'), get('/wp/v2/media/{last}')]),
        # MP4 with an AAC audio track: the nested `audio` array and the
        # video bitrate left after the audio's.
        ('raw-mp4-aac-mono', [raw('clip.mp4', video['64x48-aac-mono'], 'video/mp4'), get('/wp/v2/media/{last}')]),
        ('raw-mp4-aac-stereo', [raw('talk.mp4', video['320x240-aac-stereo'], 'video/mp4'), get('/wp/v2/media/{last}'),
                                admin_page(data, '/wp-admin/post.php?post={last}&action=edit')]),
        ('ajax-query-attachments-video-aac', [raw('clip.mp4', video['64x48-aac-mono'], 'video/mp4'),
                                              raw('talk.mp4', video['320x240-aac-stereo'], 'video/mp4'),
                                              ajax(data, {**GRID, 'query[post_mime_type]': 'video'})]),
        # Tagged MP4s (ffmpeg's default encoder tag, iTunes-style items): the
        # ilst items never reach wp_read_video_metadata()'s result.
        ('raw-mp4-tagged', [raw('lavf.mp4', video['64x48-lavf'], 'video/mp4'), get('/wp/v2/media/{last}'),
                            raw('tags.mp4', video['64x48-tags'], 'video/mp4'), get('/wp/v2/media/{last}'),
                            raw('tail.mp4', video['96x64-tail-tags'], 'video/mp4'), get('/wp/v2/media/{last}'),
                            raw('talk.mp4', video['64x48-aac-tags'], 'video/mp4'), get('/wp/v2/media/{last}')]),
        # [video] without a source on a post with attached video.
        ('front-media-video-attached', [json_step('POST', '/wp/v2/posts', {
                                            'title': 'Attached video', 'slug': 'attached-video-shortcode', 'status': 'publish',
                                            'content': '[video]\n\n[video width="320" height="180" autoplay="1"]'}),
                                        raw_route('clip.mp4', video['320x240'], 'video/mp4', '/wp/v2/media&post={last}'),
                                        page('/?name=attached-video-shortcode')]),
        # Video attachments in the media modal: size, length and icon.
        ('ajax-query-attachments-video', [raw('clip.mp4', video['64x48'], 'video/mp4'),
                                          raw('tall.mp4', video['48x64'], 'video/mp4'),
                                          ajax(data, {**GRID, 'query[post_mime_type]': 'video'})]),
        ('attachment-edit-video', [raw('clip.mp4', video['320x240'], 'video/mp4'),
                                   admin_page(data, '/wp-admin/post.php?post={last}&action=edit')]),
        # A video playlist: per-track dimensions, the last rescaled height
        # for the player.
        ('front-media-playlist-video', [raw('wide.mp4', video['320x240'], 'video/mp4'),
                                        raw('short.mp4', video['160x90'], 'video/mp4'),
                                        json_step('POST', '/wp/v2/posts', {
                                            'title': 'Video playlist', 'status': 'publish',
                                            'content': f'[playlist type="video" ids="{ids["next_upload"]},{ids["next_upload"] + 1}"]'}),
                                        page('/?p={last}')]),
        # A post with a featured image in REST: the has-post-thumbnail class
        # and the featuredmedia link, as a visitor and in the edit context.
        ('rest-post-featured-media', [get(f'/wp/v2/posts/{ids["sized_post"]}', user=None),
                                      get(f'/wp/v2/posts/{ids["sized_post"]}&context=edit'),
                                      get(f'/wp/v2/posts&include={ids["sized_post"]}&_fields=id,class_list,_links', user=None)]),
        # A big upload: the -scaled copy in REST and in the media modal
        # (originalImageURL/Name; the copy's sizes masked).
        ('raw-jpeg-3000-scaled', [raw('huge.jpg', image['jpeg-3000x2000'], 'image/jpeg'),
                                  get('/wp/v2/media/{last}&context=edit'),
                                  ajax(data, {**GRID, 'query[post_mime_type]': 'image'})]),
        ('attachment-edit-scaled', [raw('huge.jpg', image['jpeg-3000x2000'], 'image/jpeg'),
                                    admin_page(data, '/wp-admin/post.php?post={last}&action=edit')]),
        # post-process for a big upload without sub-sizes (no -scaled copy:
        # generate_sub_sizes=0 also disables the threshold), and for one with
        # a sideloaded -scaled copy: the sub-sizes come from the original.
        ('rest-post-process-big', [{**raw('band.jpg', image['jpeg-2600x80'], 'image/jpeg'),
                                    'route': '/wp/v2/media&generate_sub_sizes=0'},
                                   json_step('POST', '/wp/v2/media/{last}/post-process',
                                             {'action': 'create-image-subsizes'})]),
        ('rest-post-process-scaled-copy', [
            local(raw_route('band.jpg', image['jpeg-2600x80'], 'image/jpeg', '/wp/v2/media&generate_sub_sizes=false')),
            local(raw_route('band-scaled.jpg', image['jpeg-300x225'], 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=scaled')),
            local(json_step('POST', '/wp/v2/media/{last}/post-process', {'action': 'create-image-subsizes'}))]),
        ('rest-post-process-finalized-copy', [
            local(raw_route('band.jpg', image['jpeg-2600x80'], 'image/jpeg', '/wp/v2/media&generate_sub_sizes=false')),
            local(raw_route('band-scaled.jpg', image['jpeg-300x225'], 'image/jpeg', '/wp/v2/media/{last}/sideload&image_size=scaled')),
            local(json_step('POST', '/wp/v2/media/{last}/finalize', {'sub_sizes': [
                {'image_size': 'scaled', 'width': 300, 'height': 225, 'file': 'band-scaled.jpg',
                 'filesize': len(image['jpeg-300x225']), 'original_image': 'band.jpg'}]})),
            local(json_step('POST', '/wp/v2/media/{last}/post-process', {'action': 'create-image-subsizes'}))]),
        # async-upload.php's error notice (uniqid() ids masked).
        ('async-upload-error', [async_upload(data, 'run.exe', b'MZ' + bytes(64), 'application/octet-stream')]),
        ('async-upload-error-accented', [async_upload(data, 'Café <b>.exe', b'MZ' + bytes(64), 'application/octet-stream')]),
        # POST /wp/v2/media/{id}/edit (the REST image editor): modifiers,
        # the legacy arguments, a second edit of an edited image, and the
        # errors. Edited files compare by type and dimensions.
        ('rest-edit-rotate', [raw('photo.jpg', image['jpeg-300x225'], 'image/jpeg'),
                              json_step('POST', '/wp/v2/media/{last}/edit', {
                                  'src': upload_url('photo.jpg'),
                                  'modifiers': [{'type': 'rotate', 'args': {'angle': 90}}]})]),
        ('rest-edit-crop-flip', [raw('wide.png', image['png-800x600'], 'image/png'),
                                 json_step('POST', '/wp/v2/media/{last}/edit', {
                                     'src': upload_url('wide.png'),
                                     'modifiers': [{'type': 'crop', 'args': {'left': 10, 'top': 12.5, 'width': 50, 'height': 50.4}},
                                                   {'type': 'flip', 'args': {'flip': {'horizontal': True, 'vertical': False}}}]})]),
        ('rest-edit-legacy', [raw('photo.jpg', image['jpeg-300x225'], 'image/jpeg'),
                              json_step('POST', '/wp/v2/media/{last}/edit', {
                                  'src': upload_url('photo.jpg'), 'rotation': 180,
                                  'x': 0, 'y': 0, 'width': 50, 'height': 100})]),
        ('rest-edit-twice', [raw('photo.jpg', image['jpeg-300x225'], 'image/jpeg'),
                             json_step('POST', '/wp/v2/media/{last}/edit', {
                                 'src': upload_url('photo.jpg'),
                                 'modifiers': [{'type': 'rotate', 'args': {'angle': 270}}]}),
                             json_step('POST', '/wp/v2/media/{last}/edit', {
                                 'src': upload_url('photo-edited.jpg'),
                                 'modifiers': [{'type': 'flip', 'args': {'flip': {'horizontal': False, 'vertical': True}}}]}),
                             get('/wp/v2/media&media_type=image&per_page=3')]),
        ('rest-edit-errors', [raw('photo.jpg', image['jpeg-300x225'], 'image/jpeg'),
                              json_step('POST', '/wp/v2/media/{last}/edit', {'src': upload_url('photo.jpg')}),
                              json_step('POST', '/wp/v2/media/{last}/edit', {'modifiers': [{'type': 'rotate', 'args': {'angle': 90}}]}),
                              json_step('POST', '/wp/v2/media/{last}/edit', {
                                  'src': upload_url('other.jpg'), 'modifiers': [{'type': 'rotate', 'args': {'angle': 90}}]}),
                              json_step('POST', '/wp/v2/media/{last}/edit', {
                                  'src': upload_url('photo.jpg'), 'modifiers': [{'type': 'rotate', 'args': {'angle': 90}}]}, user=None),
                              json_step('POST', '/wp/v2/media/{last}/edit', {
                                  'src': upload_url('photo.jpg'), 'modifiers': [{'type': 'rotate', 'args': {'angle': 90}}]}, user='subscriber')]),
        ('rest-edit-text', [raw('notes.txt', prose, 'text/plain'),
                            json_step('POST', '/wp/v2/media/{last}/edit', {
                                'src': upload_url('notes.txt'), 'modifiers': [{'type': 'rotate', 'args': {'angle': 90}}]})]),
        ('rest-edit-post-fields', [
            {**raw('photo.jpg', image['jpeg-300x225'], 'image/jpeg'),
             'route': '/wp/v2/media&alt_text=Original%20alt&title=Original%20title&type=image'},
            json_step('POST', '/wp/v2/media/{last}/edit', {
                'src': upload_url('photo.jpg'),
                'modifiers': [{'type': 'rotate', 'args': {'angle': 90}}],
                'title': {'raw': 'Edited title'},
                'caption': 'Edited caption',
                'description': {'raw': 'Edited description'},
                'alt_text': '  Edited <b>alt</b>  ',
                'post': ids['published']}),
            json_step('POST', f'/wp/v2/media/{ids["next_upload"]}/edit', {
                'src': upload_url('photo.jpg'),
                'modifiers': [{'type': 'flip', 'args': {'flip': {'horizontal': True, 'vertical': False}}}],
                'alt_text': ''})]),
        ('rest-create-url', [
            json_step('POST', '/wp/v2/media', {'url': 123}),
            json_step('POST', '/wp/v2/media', {'url': 'http://10.0.0.1/photo.png'}),
            json_step('POST', '/wp/v2/media', {'url': 'ftp://example.org/photo.png'}),
            json_step('POST', '/wp/v2/media', {'url': 'https://example.org/'}),
            json_step('POST', '/wp/v2/media', {'url': 'https://example.org/script.php'}),
            json_step('POST', '/wp/v2/media', {'url': 'https://example.org/photo.jpg'}),
            json_step('POST', '/wp/v2/media', {'url': 'https://example.org/photo.jpg'}, user='subscriber')]),
        # Auto-embeds through the internal handlers: audio and video file
        # URLs on their own line or in their own paragraph become [audio] /
        # [video] shortcodes; a URL inside a sentence stays text.
        ('front-media-autoembed-files', [json_step('POST', '/wp/v2/posts', {
                                             'title': 'Auto-embeds', 'status': 'publish',
                                             'content': 'Listen:\n\nhttp://example.org/song.mp3\n\n<p>https://example.org/clip.mp4</p>\n\n<p> http://example.org/CLIP.WEBM </p>\n\nSee http://example.org/a.mp3 here.'}),
                                         page('/?p={last}')]),
        # oEmbed offline (ADR 0015): a provider URL and a discovery URL fail
        # with outbound HTTP blocked, `{{unknown}}` is cached for the post
        # (the REST create renders twice: write, then the cached failure),
        # and the URL stays as text.
        ('front-media-oembed-offline', [json_step('POST', '/wp/v2/posts', {
                                            'title': 'Embeds', 'status': 'publish',
                                            'content': 'Watch:\n\nhttps://www.youtube.com/watch?v=dQw4w9WgXcQ&amp;t=5\n\n<p>https://example.org/article</p>'}),
                                        page('/?p={last}')]),
        # Local-URL oEmbed (wp_filter_pre_oembed_result): embedding a local
        # published post URL resolves without an HTTP loopback request.
        ('front-media-oembed-local', [json_step('POST', '/wp/v2/posts', {
                                          'title': 'Local Embeds', 'status': 'publish',
                                          'content': f'See:\n\nhttp://127.0.0.1:8081/?p={ids["published"]}\n\n[embed]http://127.0.0.1:8081/?page_id={ids["page"]}[/embed]'}),
                                      page('/?p={last}')]),
        # GET /oembed/1.0/embed for this site's posts (the html's secret is
        # masked): widths clamped to 200-600, a page, and the 404s.
        ('rest-oembed-embed', [get('/oembed/1.0/embed&url=' + quote(f'http://127.0.0.1:8081/?p={ids["published"]}', safe=''), user=None),
                               get('/oembed/1.0/embed&maxwidth=320&url=' + quote(f'http://127.0.0.1:8081/?p={ids["published"]}', safe=''), user=None),
                               get('/oembed/1.0/embed&maxwidth=50&url=' + quote(f'http://127.0.0.1:8081/?p={ids["published"]}', safe=''), user=None),
                               get('/oembed/1.0/embed&maxwidth=9000&url=' + quote(f'http://127.0.0.1:8081/?page_id={ids["page"]}', safe=''), user=None),
                               get('/oembed/1.0/embed', user=None),
                               get('/oembed/1.0/embed&url=' + quote('http://127.0.0.1:8081/?p=999999', safe=''), user=None),
                               get('/oembed/1.0/embed&url=' + quote('https://example.org/?p=5', safe=''), user=None)]),
        ('rest-oembed-embed-xml', [get('/oembed/1.0/embed&format=xml&url=' + quote(f'http://127.0.0.1:8081/?p={ids["published"]}', safe=''), user=None),
                                   get('/oembed/1.0/embed&format=xml&url=' + quote('http://127.0.0.1:8081/?p=999999', safe=''), user=None)]),
        # The post embed template (?embed=true): wp_rand() ids and the embed
        # code's secret are masked (harness/NORMALISE.md).
        ('front-embed-post', [page(f'/?p={ids["published"]}&embed=true')]),
        ('front-embed-long-excerpt', [json_step('POST', '/wp/v2/posts', {
                                          'title': 'Long "quoted" story', 'status': 'publish',
                                          'content': '<!-- wp:paragraph -->\n<p>word0 word1 word2 word3 word4 word5 word6 word7 word8 word9 word10 word11 word12 word13 word14 word15 word16 word17 word18 word19 word20 word21 word22 word23 word24 word25 word26 word27 word28 word29 word30 word31 word32 word33 word34 word35 word36 word37 word38 word39 word40 word41 word42 word43 word44 word45 word46 word47 word48 word49 word50 word51 word52 word53 word54 word55 word56 word57 word58 word59 word60 word61 word62 word63 word64 word65 word66 word67 word68 word69</p>\n<!-- /wp:paragraph -->'}),
                                      page('/?p={last}&embed=true')]),
        ('front-embed-closed-page', [json_step('POST', '/wp/v2/pages', {
                                         'title': 'Quiet page', 'status': 'publish', 'comment_status': 'closed',
                                         'content': 'A short page.'}),
                                     page('/?page_id={last}&embed=true')]),
        # The [embed] shortcode (WP_Embed::run_shortcode): a provider URL
        # fails offline and becomes a link (linkifunknown), file URLs go to
        # the audio/video handlers (with the video's dimensions), src, an
        # escaped [[embed]] and an empty one.
        ('front-media-embed-shortcode', [json_step('POST', '/wp/v2/posts', {
                                             'title': 'Embed shortcodes', 'status': 'publish',
                                             'content': '[embed]https://www.youtube.com/watch?v=abc&amp;t=1[/embed]\n\n[embed width="320" height="180"]http://example.org/v.mp4[/embed]\n\n[embed]http://example.org/a.mp3[/embed]\n\n[embed src="https://example.org/page" /]\n\n[[embed]https://example.org/x[/embed]]\n\n[embed][/embed]'}),
                                         page('/?p={last}')]),
        # ID3v2-tagged MP3s: the tags in the metadata (wp_add_id3_tag_data),
        # the uploader's title and description from them, the modal's
        # artist/album; a 2.4 UTF-8 tag with a plain track number.
        ('raw-mp3-id3v2', [raw('tagged.mp3', id3v2_tag([('TIT2', 'Morning Song', 0), ('TPE1', 'The Band', 0),
                                                         ('TALB', 'First Light', 0), ('TYER', '2024', 0),
                                                         ('TRCK', '3/10', 0), ('TCON', 'Pop', 0)])
                                       + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                           get('/wp/v2/media/{last}&context=edit')]),
        ('async-mp3-id3v2', [async_upload(data, 'tagged.mp3', id3v2_tag([('TIT2', 'Morning Song', 0), ('TPE1', 'The Band', 0),
                                                                          ('TALB', 'First Light', 0), ('TYER', '2024', 0),
                                                                          ('TRCK', '3/10', 0), ('TCON', 'Pop', 0)])
                                          + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                             ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('async-mp3-id3v24', [async_upload(data, 'café.mp3', id3v2_tag([('TIT2', 'Café Song', 3), ('TPE1', 'Zoë', 3),
                                                                         ('TRCK', '7', 3)], version=4)
                                           + mp3_frames(b'\x90\x00', 38), 'audio/mpeg')]),
        # ID3v2.3 text in UTF-16 with and without a byte order mark, values
        # separated by nulls (the first non-empty one is used), genres split
        # at "/" and ";", and titles with parentheses.
        ('raw-mp3-id3v2-utf16', [raw('utf16.mp3', id3v2_tag([('TIT2', 'Song (Remix) — Über', 1), ('TPE1', 'Café', 2),
                                                             ('TALB', '\x00First\x00Second', 1), ('TCON', 'Rock/pop/funk; Jazz', 0),
                                                             ('TRCK', '0\x003/12', 0)])
                                             + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                 get('/wp/v2/media/{last}&context=edit')]),
        ('async-mp3-id3v2-utf16', [async_upload(data, 'utf16.mp3', id3v2_tag([('TIT2', 'Song (Remix) — Über', 1),
                                                                               ('TPE1', 'Café', 2), ('TCON', ' Jazz ', 1)])
                                                + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                   ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        # Genre references: "(n)" and bare numbers looked up in getID3's
        # ID3v1 table (R&B through wp_kses_post), "((" unescaped.
        ('async-mp3-id3v2-genre-refs', [async_upload(data, 'genres.mp3', id3v2_tag([('TIT2', 'Refs', 0), ('TCON', '(14)Eurodisco', 0)])
                                                     + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                        ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v24-genre-refs', [raw('genres.mp3', id3v2_tag([('TCON', '(55)((I think...)', 3)], version=4)
                                                     + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                       get('/wp/v2/media/{last}&context=edit')]),
        # Every named text frame becomes metadata (length aside), unnamed
        # ones are ignored, and a 2.4 recording time supplies the year.
        ('raw-mp3-id3v24-text-frames', [raw('frames.mp3', id3v2_tag([('TIT2', 'Frames', 3), ('TPE2', 'The Ensemble', 3),
                                                                      ('TCOM', 'A. Composer', 3), ('TPOS', '1/2', 3),
                                                                      ('TQQQ', 'unnamed', 3), ('TLEN', '1000', 3),
                                                                      ('TDRC', '2021-05-01', 3), ('TBPM', '120', 3)], version=4)
                                                    + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                        get('/wp/v2/media/{last}&context=edit')]),
        # COMM frames: the first non-empty comment text, whatever its
        # description, is the comment.
        ('async-mp3-id3v2-comment', [async_upload(data, 'comment.mp3', id3v2_tag([('TIT2', 'Commented', 0),
                                                                                   ('COMM', 'engdesc\x000', 0),
                                                                                   ('COMM', 'eng\x00Recorded live, 2024.', 0),
                                                                                   ('COMM', 'engother\x00Second', 0)])
                                                  + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                     ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        # Xing/Info header frames without a LAME tag: bitrate and length come
        # from the header's frame and byte counts, and a stream whose frames
        # share one bitrate within 1% of that is CBR.
        ('raw-mp3-xing-vbr', [raw('vbr.mp3', mp3_xing(b'Xing', [b'\x90\x00', b'\xb0\x00', b'\x50\x00', b'\xa0\x00'] * 10),
                                  'audio/mpeg'),
                              get('/wp/v2/media/{last}&context=edit')]),
        ('async-mp3-info-cbr-id3', [async_upload(data, 'info.mp3', id3v2_tag([('TIT2', 'Info CBR', 0)])
                                                 + mp3_xing(b'Info', [b'\x90\x00'] * 38), 'audio/mpeg'),
                                    ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-xing-no-bytes', [raw('nobytes.mp3', id3v2_tag([('TIT2', 'No bytes', 0)])
                                       + mp3_xing(b'Xing', [b'\x90\x00', b'\xb0\x00'] * 10, flags=1), 'audio/mpeg'),
                                   get('/wp/v2/media/{last}&context=edit')]),
        ('raw-mp3-xing-mono-vbr', [raw('monovbr.mp3', mp3_xing(b'Xing', [b'\x54\xc0', b'\x74\xc0', b'\x34\xc0'] * 12,
                                                              first=b'\x54\xc0', mono=True), 'audio/mpeg'),
                                   get('/wp/v2/media/{last}&context=edit')]),
        # LAME tags after the Xing/Info header: the encoder, the VBR method
        # and the settings it implies, and the options getID3 guesses.
        ('async-mp3-lame-cbr-id3', [async_upload(data, 'lamecbr.mp3', id3v2_tag([('TIT2', 'LAME CBR', 0)])
                                                 + mp3_lame([b'\x90\x00'] * 38, tag=b'Info', srcfreq=2), 'audio/mpeg'),
                                    ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-lame-vbr-preset', [raw('lamevbr.mp3', mp3_lame([b'\x90\x00', b'\xb0\x00', b'\x50\x00', b'\xa0\x00'] * 10,
                                                                method=3, preset=1001, lowpass=160, abrmin=32),
                                     'audio/mpeg'),
                                 get('/wp/v2/media/{last}&context=edit')]),
        ('raw-mp3-lame-abr', [raw('lameabr.mp3', mp3_lame([b'\x90\x00', b'\xb0\x00'] * 19, method=2, abrmin=160),
                                  'audio/mpeg'),
                              get('/wp/v2/media/{last}&context=edit')]),
        ('raw-mp3-lame-mono-v', [raw('lamemono.mp3', mp3_lame([b'\x54\xc0', b'\x74\xc0', b'\x34\xc0'] * 12, first=b'\x54\xc0',
                                                             mono=True, method=4, quality=30, version=b'LAME3.100'),
                                     'audio/mpeg'),
                                 get('/wp/v2/media/{last}&context=edit')]),
        # TXXX/WXXX/URL frames add comments (text, url_user, url_file, ...);
        # PRIV and unnamed frames add none.
        ('async-mp3-id3v2-user-frames', [async_upload(data, 'userframes.mp3', id3v2_raw_tag([
                                              ('TIT2', b'\x00User frames'),
                                              ('TXXX', b'\x00skip\x000'),
                                              ('TXXX', b'\x00mood\x00Calm  '),
                                              ('WXXX', b'\x00site\x00http://example.org/a?b=1'),
                                              ('PRIV', b'owner\x00\x01\x02\x03'),
                                              ('WOAF', b'  http://example.org/file  '),
                                              ('WCOP', b'http://example.org/copy'),
                                              ('WQQQ', b'http://example.org/unnamed')])
                                              + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                         ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v24-user-frames', [raw('userframes24.mp3', id3v2_raw_tag([
                                            ('TIT2', b'\x03Wide user frames'),
                                            ('TXXX', b'\x03d\x00Zo\xc3\xab \xe2\x9c\x93'),
                                            ('WXXX', b'\x03d\x00http://example.org/x'),
                                            ('WPUB', b'http://example.org/pub')], version=4)
                                            + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                        get('/wp/v2/media/{last}&context=edit')]),
        # UFID, PCNT and POPM keep their values in the frame array: no comment.
        ('async-mp3-id3v2-id-count-frames', [async_upload(data, 'idframes.mp3', id3v2_raw_tag([
                                                 ('TIT2', b'\x00Counted'),
                                                 ('UFID', b'http://musicbrainz.org\x00' + bytes(range(16))),
                                                 ('PCNT', b'\x00\x00\x01\x2c'),
                                                 ('POPM', b'me@example.org\x00\xc4\x00\x00\x00\x07'),
                                                 ('TALB', b'\x00Album')])
                                                 + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                             ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v24-id-count-frames', [raw('idframes24.mp3', id3v2_raw_tag([
                                                ('TIT2', b'\x03Counted 2.4'),
                                                ('POPM', b'\x00\x80\x01'),
                                                ('PCNT', b'\x05'),
                                                ('UFID', b'owner\x00id')], version=4)
                                                + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                            get('/wp/v2/media/{last}&context=edit')]),
        # RBUF, POSS, ENCR, GRID and SEEK keep their values in the frame array: no comment.
        ('async-mp3-id3v2-registration-frames', [async_upload(data, 'regframes.mp3', id3v2_raw_tag([
                                                     ('TIT2', b'\x00Registered'),
                                                     ('RBUF', b'\x00\x10\x00\x01\x00\x00\x00\x09'),
                                                     ('POSS', b'\x02\x00\x00\x01\x00'),
                                                     ('ENCR', b'owner\x00\x05xyz'),
                                                     ('GRID', b'owner\x00\x80grp'),
                                                     ('TALB', b'\x00Album')])
                                                     + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                                 ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v24-seek-frames', [raw('seekframes24.mp3', id3v2_raw_tag([
                                                ('TIT2', b'\x03Seekable'),
                                                ('SEEK', b'\x00\x00\x10\x00'),
                                                ('RBUF', b'\x00\x00\x01\x01\x00\x00\x00\x00'),
                                                ('GRID', b'o\x00\x01')], version=4)
                                                + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                            get('/wp/v2/media/{last}&context=edit')]),
        # AENC, OWNE and COMR keep their values in the frame array: no comment.
        ('async-mp3-id3v2-commerce-frames', [async_upload(data, 'commerce.mp3', id3v2_raw_tag([
                                                  ('TIT2', b'\x00Commerce'),
                                                  ('AENC', b'owner\x00\x00\x01\x00\x02key'),
                                                  ('OWNE', b'\x00USD1.00\x0020201231Seller'),
                                                  ('COMR', b'\x00USD1.00/EUR0.90\x0020201231http://x.test\x00\x01'
                                                           b'Seller\x00\x00image/png\x00\x89PNG'),
                                                  ('TALB', b'\x00Album')])
                                                  + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                              ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v24-signature-frames', [raw('signature24.mp3', id3v2_raw_tag([
                                                 ('TIT2', b'\x03Signed'),
                                                 ('SIGN', b'\x05sigdata'),
                                                 ('ASPI', b'\x00\x00\x00\x10\x00\x00\x01\x00\x00\x03\x08\x01\x02\x03'),
                                                 ('OWNE', b'\x02USD1.00\x0020201231\xff\xfeS\x00')], version=4)
                                                 + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                             get('/wp/v2/media/{last}&context=edit')]),
        # ETCO, SYTC, MLLT and RGAD keep their values in the frame array: no comment.
        ('async-mp3-id3v2-timing-frames', [async_upload(data, 'timing.mp3', id3v2_raw_tag([
                                                ('TIT2', b'\x00Timed'),
                                                ('ETCO', b'\x02\x01\x00\x00\x03\xe8\x02\x00\x00\x07\xd0'),
                                                ('SYTC', b'\x02\x78\x00\x00\x00\x00\xff\x10\x00\x00\x03\xe8'),
                                                ('MLLT', b'\x00\x10\x00\x04\x00\x00\x00\x03\xe8\x08\x08\x01\x02\x03\x04'),
                                                ('RGAD', b'\x3f\x80\x00\x00\x20\x32\x40\x1e'),
                                                ('TALB', b'\x00Album')])
                                                + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                            ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v24-timing-frames', [raw('timing24.mp3', id3v2_raw_tag([
                                              ('TIT2', b'\x03Timed 2.4'),
                                              ('RGAD', b'\x3f\x80\x00\x00\x20\x32\x40\x1e'),
                                              ('ETCO', b'\x01\x01\x00\x00\x00\x00'),
                                              ('MLLT', b'\x00\x10\x00\x04\x00\x00\x00\x03\xe8\x00\x00')], version=4)
                                              + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                          get('/wp/v2/media/{last}&context=edit')]),
        # getID3 only parses SEEK, SIGN and ASPI in ID3v2.4: in 2.3 they are ignored.
        ('raw-mp3-id3v23-ignored-frames', [raw('ignored23.mp3', id3v2_raw_tag([
                                               ('TIT2', b'\x00Ignored'),
                                               ('SEEK', b'\x00\x00\x10\x00'),
                                               ('SIGN', b'\x05sigdata'),
                                               ('ASPI', b'\x00\x00\x00\x10\x00\x00\x01\x00\xff\xff\xff\x00')])
                                               + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                           get('/wp/v2/media/{last}&context=edit')]),
        # RVAD, EQUA and RVRB (2.3) and RVA2, EQU2 and RVRB (2.4) keep their values in
        # the frame array: no comment. RVA2/EQU2 are ignored in 2.3 and RVAD/EQUA in 2.4.
        ('async-mp3-id3v23-volume-frames', [async_upload(data, 'volume.mp3', id3v2_raw_tag([
                                                ('TIT2', b'\x00Volume'),
                                                ('RVAD', b'\x03\x08\x10\x20\x30\x40'),
                                                ('EQUA', b'\x08\x80\x64\x10\x01\xc8\x20'),
                                                ('RVRB', b'\x00\x10\x00\x20\x01\x02\x03\x04\x05\x06\x07\x08'),
                                                ('RVA2', b'track\x00\x01\x00\x10\x04\x0f'),
                                                ('TALB', b'\x00Album')])
                                                + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                            ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v24-volume-frames', [raw('volume24.mp3', id3v2_raw_tag([
                                              ('TIT2', b'\x03Volume 2.4'),
                                              ('RVA2', b'track\x00\x01\x00\x10\x04\x0f\x02\xff\xf0\x01\x0a'),
                                              ('EQU2', b'\x01eq\x00'),
                                              ('RVRB', b'\x00\x10\x00\x20\x01\x02\x03\x04\x05\x06\x07\x08'),
                                              ('RVAD', b'\x03\x08\x10\x20\x30\x40'),
                                              ('EQUA', b'\x08\x80\x64\x10\x01\xc8\x20')], version=4)
                                              + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                          get('/wp/v2/media/{last}&context=edit')]),
        # GEOB, SYLT and CHAP (no sub-frames) keep their values in the frame array: no comment.
        ('async-mp3-id3v23-object-frames', [async_upload(data, 'object.mp3', id3v2_raw_tag([
                                                ('TIT2', b'\x00Objects'),
                                                ('GEOB', b'\x00text/plain\x00a.txt\x00desc\x00DATA'),
                                                ('SYLT', b'\x00eng\x02\x01desc\x00hello\x00\x00\x00\x03\xe8world\x00\x00\x00\x07\xd0'),
                                                ('CHAP', b'ch1\x00' + b'\x00' * 8 + b'\xff' * 8),
                                                ('TALB', b'\x00Album')])
                                                + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                            ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v24-object-frames', [raw('object24.mp3', id3v2_raw_tag([
                                              ('TIT2', b'\x03Objects 2.4'),
                                              ('GEOB', b'\x03application/x\x00f.bin\x00d\x00\x01\x02'),
                                              ('GEOB', b'\x02x\x00\x00a\x00\x00\x00b\x00\x00xyz'),
                                              ('SYLT', b'\x03eng\x02\x01\x00abc\x00\x00\x00\x00\x01'),
                                              ('CHAP', b'ch2\x00' + b'\x00\x00\x03\xe8' + b'\x00\x00\x07\xd0' + b'\x00' * 8)],
                                             version=4)
                                              + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                          get('/wp/v2/media/{last}&context=edit')]),
        # USER, USLT, MCDI and LINK add comments (terms_of_use, unsynchronised_lyric,
        # music_cd_identifier, linked_information); WordPress mends "yright notice.".
        ('async-mp3-id3v23-terms-lyrics-frames', [async_upload(data, 'terms.mp3', id3v2_raw_tag([
                                                     ('TIT2', b'\x00Terms'),
                                                     ('USER', b'\x00engyright notice. All rights reserved'),
                                                     ('USLT', b'\x00engverse\x00la la la\nsecond line'),
                                                     ('MCDI', b'CDTOC-123'),
                                                     ('LINK', b'TALBhttp://example.com/album\x00extra'),
                                                     ('TALB', b'\x00Album')])
                                                     + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                                 ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v24-terms-lyrics-frames', [raw('terms24.mp3', id3v2_raw_tag([
                                                   ('TIT2', b'\x03Terms 2.4'),
                                                   ('USER', b'\x01eng\xff\xfeT\x00e\x00r\x00m\x00s\x00\x00\x00'),
                                                   ('USER', b'\x03engsecond'),
                                                   ('USLT', b'\x03eng\x00caf\xc3\xa9 lyrics\x00'),
                                                   ('MCDI', b'0'),
                                                   ('LINK', b'TIT2\x00none'),
                                                   ('LINK', b'TPE1http://example.com/artist')],
                                                  version=4)
                                                   + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                               get('/wp/v2/media/{last}&context=edit')]),
        # ID3v1 tags after a constant-bitrate stream: ID3v1.0 and 1.1 fields,
        # the ID3v2 comments taking precedence, an empty tag, and the
        # "Unknown" genre.
        ('raw-mp3-id3v1', [raw('v1.mp3', mp3_frames(b'\x90\x00', 38)
                               + id3v1_tag(b'Old Title ', b'The Artist', b'The Album', b'2020', b'A comment', 17),
                               'audio/mpeg'),
                           get('/wp/v2/media/{last}&context=edit')]),
        ('async-mp3-id3v11', [async_upload(data, 'v11.mp3', mp3_frames(b'\x90\x00', 38)
                                           + id3v1_tag(b'Track', b'', b'', b'1999', b'cm', 14, track=7),
                                           'audio/mpeg'),
                              ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v1-empty', [raw('v1empty.mp3', mp3_frames(b'\x90\x00', 38) + id3v1_tag(genre=255), 'audio/mpeg'),
                                 get('/wp/v2/media/{last}&context=edit')]),
        ('raw-mp3-id3v2-over-id3v1', [raw('both.mp3', id3v2_tag([('TIT2', 'From v2', 0)]) + mp3_frames(b'\x90\x00', 38)
                                          + id3v1_tag(b'From v1', b'Artist', genre=0), 'audio/mpeg'),
                                      get('/wp/v2/media/{last}&context=edit')]),
        # ID3v1 text is ISO-8859-1 bytes; the comments keep them unconverted.
        ('raw-mp3-id3v1-latin1', [raw('latin1.mp3', mp3_frames(b'\x90\x00', 38)
                                      + id3v1_tag(b'Caf\xe9 Title', b'Ren\xe9e', b'', b'2020', b'', 17),
                                      'audio/mpeg'),
                                  get('/wp/v2/media/{last}&context=edit')]),
        # Bytes that happen to be valid UTF-8 are kept as they are; ID3v2
        # comments hide an ID3v1 tag's Latin-1 bytes.
        ('raw-mp3-id3v1-utf8-bytes', [raw('utf8v1.mp3', mp3_frames(b'\x90\x00', 38)
                                          + id3v1_tag(b'Caf\xc3\xa9', b'Ren\xc3\xa9e', b'', b'2020', b'', 17),
                                          'audio/mpeg'),
                                      get('/wp/v2/media/{last}&context=edit')]),
        ('raw-mp3-id3v2-over-latin1-v1', [raw('v2latin1.mp3', id3v2_tag([('TIT2', 'From v2', 0)])
                                              + mp3_frames(b'\x90\x00', 38)
                                              + id3v1_tag(b'Caf\xe9', b'', b'', b'', b'', 0), 'audio/mpeg'),
                                          get('/wp/v2/media/{last}&context=edit')]),
        # ID3v1 tags after Xing/Info streams (with and without a byte count
        # or a LAME tag): the tag ends the audio data, so the header's byte
        # count still matches.
        ('raw-mp3-xing-vbr-id3v1', [raw('vbrv1.mp3', mp3_xing(b'Xing', [b'\x90\x00', b'\xb0\x00', b'\x50\x00', b'\xa0\x00'] * 10)
                                        + id3v1_tag(b'Title', b'Artist', b'', b'2001', b'Hi', 17), 'audio/mpeg'),
                                    get('/wp/v2/media/{last}&context=edit')]),
        ('raw-mp3-xing-bare-id3v1', [raw('barev1.mp3', mp3_xing(b'Xing', [b'\x90\x00', b'\xb0\x00'] * 10, flags=1)
                                         + id3v1_tag(b'No byte count', genre=13, track=3), 'audio/mpeg'),
                                     get('/wp/v2/media/{last}&context=edit')]),
        ('async-mp3-lame-id3v1', [async_upload(data, 'lamev1.mp3', mp3_lame([b'\x90\x00'] * 38, tag=b'Info', srcfreq=2)
                                               + id3v1_tag(b'Lame', b'Encoder', b'CBR', b'2010', b'', 0), 'audio/mpeg'),
                                 ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-id3v2-lame-id3v1', [raw('lamev2v1.mp3', id3v2_tag([('TIT2', 'From v2', 0)])
                                          + mp3_lame([b'\x90\x00', b'\xb0\x00'] * 19, method=3)
                                          + id3v1_tag(b'From v1'), 'audio/mpeg'),
                                      get('/wp/v2/media/{last}&context=edit')]),
        # Fraunhofer VBRI header frames: the codec, "VBR q<quality>" options
        # and a bitrate from the header's counts; constant frames read as CBR.
        ('raw-mp3-vbri-vbr', [raw('vbri.mp3', mp3_vbri([b'\x90\x00', b'\xb0\x00', b'\x50\x00', b'\xa0\x00'] * 10),
                                  'audio/mpeg'),
                              get('/wp/v2/media/{last}&context=edit')]),
        ('async-mp3-vbri-cbr-id3', [async_upload(data, 'vbricbr.mp3', id3v2_tag([('TIT2', 'VBRI CBR', 0)])
                                                 + mp3_vbri([b'\x90\x00'] * 38, quality=80), 'audio/mpeg'),
                                    ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        ('raw-mp3-vbri-no-bytes', [raw('vbrinobytes.mp3', mp3_vbri([b'\x90\x00', b'\xb0\x00'] * 10, quality=0, nbytes=0),
                                       'audio/mpeg'),
                                   get('/wp/v2/media/{last}&context=edit')]),
        # APEv2 tags at the end of the file (with and without a header, with
        # an ID3v1 tag behind): WordPress reads none of their items, but the
        # tag ends the audio data.
        ('raw-mp3-ape-header', [raw('apehdr.mp3', mp3_frames(b'\x90\x00', 38)
                                    + ape_tag([(b'Title', b'Hello'), (b'Artist', b'Me')]), 'audio/mpeg'),
                                get('/wp/v2/media/{last}&context=edit')]),
        ('raw-mp3-ape-footer-only-id3v1', [raw('apev1.mp3', mp3_frames(b'\x90\x00', 38)
                                               + ape_tag([(b'Title', b'Hello')], header=False)
                                               + id3v1_tag(b'From v1', b'Artist', b'', b'2001', b'Hi', 17, track=2),
                                               'audio/mpeg'),
                                           get('/wp/v2/media/{last}&context=edit')]),
        ('async-mp3-ape-xing-id3v2', [async_upload(data, 'apexing.mp3', id3v2_tag([('TIT2', 'APE Xing', 0)])
                                                   + mp3_xing(b'Xing', [b'\x90\x00', b'\xb0\x00'] * 10)
                                                   + ape_tag([(b'replaygain_track_gain', b'-6.50 dB')]), 'audio/mpeg'),
                                     ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        # Lyrics3 v1/v2 tags at the end of the file (alone, or before an ID3v1
        # tag): WordPress reads none of their fields, but the tag ends the
        # audio data.
        ('raw-mp3-lyrics3-v2', [raw('ly2.mp3', mp3_frames(b'\x90\x00', 38) + lyrics3_tag(2), 'audio/mpeg'),
                                get('/wp/v2/media/{last}&context=edit')]),
        ('raw-mp3-lyrics3-v1-id3v1', [raw('ly1.mp3', mp3_frames(b'\x90\x00', 38) + lyrics3_tag(1)
                                          + id3v1_tag(b'From v1', b'Artist', b'', b'2001', b'Hi', 17, track=2),
                                          'audio/mpeg'),
                                      get('/wp/v2/media/{last}&context=edit')]),
        ('async-mp3-lyrics3-v2-xing-id3v2', [async_upload(data, 'lyxing.mp3', id3v2_tag([('TIT2', 'Lyrics Xing', 0)])
                                                         + mp3_xing(b'Xing', [b'\x90\x00', b'\xb0\x00'] * 10)
                                                         + lyrics3_tag(2), 'audio/mpeg'),
                                            ajax(data, {**GRID, 'query[post_mime_type]': 'audio'})]),
        # Embedded pictures (APIC): the first one becomes the cover, an image
        # attachment named after the audio file and the audio's featured image;
        # the same picture later reuses that attachment (_cover_hash).
        ('async-mp3-id3v2-apic-png', [async_upload(data, 'cover.mp3', id3v2_raw_tag([
                                          ('TIT2', b'\x00With cover'),
                                          ('APIC', apic_frame(png, b'image/png', 3, b'Front'))])
                                          + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                      ajax(data, GRID)]),
        ('raw-mp3-id3v24-apic-jpeg', [raw('cover24.mp3', id3v2_raw_tag([
                                          ('TIT2', b'\x03Wide cover'),
                                          ('APIC', apic_frame(medium, b'image/jpeg', 3, 'Zo\u00eb'.encode(), 3))],
                                          version=4) + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                      get('/wp/v2/media/{last}&context=edit'),
                                      get('/wp/v2/media?per_page=10&orderby=id&order=desc&context=edit')]),
        ('raw-mp3-apic-same-cover-twice', [raw('one.mp3', id3v2_raw_tag([
                                               ('APIC', apic_frame(png, b'image/png', 3))])
                                               + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                           raw('two.mp3', id3v2_raw_tag([
                                               ('TIT2', b'\x00Second'),
                                               ('APIC', apic_frame(png, b'image/png', 4, b'Back'))])
                                               + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                           get('/wp/v2/media?per_page=10&orderby=id&order=desc&context=edit')]),
        ('async-mp3-apic-gif-utf16-two-pictures', [async_upload(data, 'gif.cover.mp3', id3v2_raw_tag([
                                                       ('TIT2', b'\x00Gif cover'),
                                                       ('APIC', apic_frame(GIF_1X1, b'image/gif', 3, 'Cover'.encode('utf-16'), 1)),
                                                       ('APIC', apic_frame(png, b'image/png', 4, b'Back'))])
                                                       + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                                   ajax(data, GRID)]),
        # Readers of the cover: the playlist's track image and thumbnail, the
        # attachment page of the audio, and its admin edit screen.
        ('front-media-playlist-apic-cover', [raw('playlist-cover.mp3', id3v2_raw_tag([
                                                 ('TIT2', b'\x00Covered track'),
                                                 ('TPE1', b'\x00Covered artist'),
                                                 ('APIC', apic_frame(png, b'image/png', 3))])
                                                 + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                             json_step('POST', '/wp/v2/posts', {
                                                 'title': 'Cover playlist', 'status': 'publish',
                                                 'content': f'[playlist ids="{ids["next_upload"]}"]'}),
                                             page('/?p={last}')]),
        ('admin-mp3-apic-edit-screen', [raw('edit-cover.mp3', id3v2_raw_tag([
                                            ('TIT2', b'\x00Edit cover'),
                                            ('APIC', apic_frame(png, b'image/png', 3))])
                                            + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                        admin_page(data, '/wp-admin/post.php?post={last}&action=edit'),
                                        get('/wp/v2/media/{last}?context=edit')]),
        ('front-mp3-apic-attachment-page', [raw('page-cover.mp3', id3v2_raw_tag([
                                                ('TIT2', b'\x00Page cover'),
                                                ('APIC', apic_frame(png, b'image/png', 3))])
                                                + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                            page('/?attachment_id={last}'),
                                            page('/?attachment_id=' + str(ids['next_upload'] + 1)),
                                            get('/wp/v2/media/' + str(ids['next_upload'] + 1) + '?context=edit')]),
        ('admin-mp3-apic-list-table', [raw('list-cover.mp3', id3v2_raw_tag([
                                           ('TIT2', b'\x00List cover'),
                                           ('APIC', apic_frame(png, b'image/png', 3))])
                                           + mp3_frames(b'\x90\x00', 38), 'audio/mpeg'),
                                       admin_page(data, '/wp-admin/upload.php?mode=list')]),
        # [audio] without a source on a post with attached audio.
        ('front-media-audio-attached', [json_step('POST', '/wp/v2/posts', {
                                            'title': 'Attached audio', 'slug': 'attached-audio-shortcode', 'status': 'publish',
                                            'content': '[audio]\n\n[audio loop="1"]'}),
                                        raw_route('tone.mp3', mp3_frames(b'\x90\x00', 38), 'audio/mpeg', '/wp/v2/media&post={last}'),
                                        page('/?name=attached-audio-shortcode')]),
        # [video] with sources, attributes, inner content and a source of
        # another type, next to [audio].
        ('front-media-video-src', [json_step('POST', '/wp/v2/posts', {
                                       'title': 'Video source', 'status': 'publish',
                                       'content': 'Intro\n\n[video webm="http://example.org/v.webm" ogv="http://example.org/v.ogv" width="0" class=""]<track kind="captions" src="http://example.org/c.vtt">\n\t</track>\n[/video]\n\n[video src="http://example.org/clip.mp4" poster="http://example.org/p.jpg?a=1&b=2" width="800" height="450" loop="yes" muted="1" preload="auto"]\n\n[video src="http://example.org/doc.pdf"]\n\n[audio src="http://example.org/a.mp3"]'}),
                                   page('/?p={last}'),
                                   page('/?p={last}', user='administrator')]),
        ('front-media-audio-attrs', [json_step('POST', '/wp/v2/posts', {
                                         'title': 'Audio attributes', 'status': 'publish',
                                         'content': '[audio mp3="http://example.org/a.mp3" ogg="http://example.org/a.ogg" loop="on" autoplay="1" muted="FALSE" preload="metadata" class="my-player" style=""]\n\n[audio src="http://example.org/b.wav?x=1&y=2" preload="sometimes" muted="true"]\n\n[audio wav="http://example.org/c.txt"]'}),
                                     page('/?p={last}'),
                                     page('/?p={last}', user='administrator')]),
        ('raw-content-md5', [
            with_content_md5(raw('checksum.txt', prose, 'text/plain'), '0'),
            with_content_md5(raw('checksum.txt', prose, 'text/plain'), ''),
            with_content_md5(raw('checksum.txt', prose, 'text/plain'), prose_md5.upper()),
            with_content_md5(raw('checksum.txt', prose, 'text/plain'), f'{prose_md5}  '),
        ]),
        ('multipart-content-md5', [
            with_content_md5(multipart({}, ('checksum.txt', prose, 'text/plain')), hashlib.md5(b'other file').hexdigest()),
            with_content_md5(multipart({}, ('checksum.txt', prose, 'text/plain')), prose_md5),
        ]),
        ('delete-edited-image-backups', [
            # Upload the backup into the dated parent's directory. The
            # same filename in the current upload directory must survive.
            raw_route('edited-original.jpg', image['jpeg-120x90'], 'image/jpeg',
                      f'/wp/v2/media&post={ids["sized_post"]}'),
            raw('edited-original.jpg', image['jpeg-120x90'], 'image/jpeg'),
            json_step('DELETE', f'/wp/v2/media/{ids["edited_backup"]}&force=true'),
            get(f'/wp/v2/media/{ids["edited_backup"]}'),
        ]),
        # PCM WAV uploads (finfo audio/x-wav, wp_read_audio_metadata RIFF/WAVE,
        # media_handle_upload and playlist rendering).
        ('raw-wav-pcm', [
            raw('tone-mono.wav', pcm_wav(1, 8000, 16, 16000), 'audio/wav'),
            get('/wp/v2/media/{last}?context=edit'),
            raw('tone-stereo.wav', pcm_wav(2, 44100, 16, 400, extra_fmt=b'\x00\x00'), 'audio/wav'),
            get('/wp/v2/media/{last}?context=edit'),
            raw('tone-4ch.wav', pcm_wav(4, 48000, 24, 5760), 'audio/wav'),
            get('/wp/v2/media/{last}?context=edit'),
            raw('tone-half-ratio.wav', pcm_wav(1, 8000, 16, 200, avg_bytes_per_sec=8000), 'audio/wav'),
            get('/wp/v2/media/{last}?context=edit'),
        ]),
        ('multipart-wav-pcm', [
            multipart({'title': 'Uploaded WAV'}, ('sample.wav', pcm_wav(1, 8000, 16, 32000), 'audio/wav')),
            get('/wp/v2/media/{last}?context=edit'),
        ]),
        ('admin-wav-upload', [
            async_upload(data, 'admin-tone.wav', pcm_wav(1, 8000, 16, 16000), 'audio/wav'),
            get('/wp/v2/media/{last}?context=edit'),
        ]),
        ('front-wav-playlist', [
            raw('track.wav', pcm_wav(1, 8000, 16, 16000), 'audio/wav'),
            json_step('POST', '/wp/v2/posts', {
                'title': 'WAV playlist', 'status': 'publish',
                'content': f'[playlist ids="{ids["next_upload"]}"]',
            }),
            page('/?p={last}'),
        ]),
    ]


def theme_option_programs(data):
    ids = data['ids']
    return [
        ('delete-theme-site-logo', [
            json_step('DELETE', f'/wp/v2/media/{ids["site_logo"]}&force=true'),
            get(f'/wp/v2/media/{ids["site_logo"]}'),
            get(f'/wp/v2/media/{ids["custom_logo"]}'),
        ]),
        ('delete-shadowed-custom-logo', [
            json_step('DELETE', f'/wp/v2/media/{ids["custom_logo"]}&force=true'),
            get(f'/wp/v2/media/{ids["site_logo"]}'),
        ]),
    ]


def attachment_comment_programs(data):
    ids = data['ids']
    return [
        ('delete-attachment-comments', [
            json_step('DELETE', f'/wp/v2/media/{ids["commented_attachment"]}&force=true'),
            get(f'/wp/v2/comments/{ids["attachment_comment"]}'),
            get(f'/wp/v2/comments/{ids["attachment_reply"]}'),
            get(f'/wp/v2/comments/{ids["external_reply"]}&_fields=id,parent'),
        ]),
    ]


def attachment_menu_programs(data):
    ids = data['ids']
    return [
        ('delete-attachment-menu-items', [
            json_step('DELETE', f'/wp/v2/media/{ids["menu_attachment"]}&force=true'),
            get(f'/wp/v2/menu-items/{ids["published_attachment_link"]}&_fields=id'),
            get(f'/wp/v2/menu-items/{ids["draft_attachment_link"]}&context=edit&_fields=id'),
            get(f'/wp/v2/menu-items/{ids["custom_attachment_link"]}&_fields=id,type,object_id'),
            get(f'/wp/v2/menus/{ids["attachment_menu"]}&_fields=id,count'),
            get(f'/wp/v2/categories/{ids["attachment_category"]}&_fields=id,count'),
            get(f'/wp/v2/tags/{ids["attachment_tag"]}&_fields=id,count'),
        ]),
    ]


def with_content_md5(step, checksum):
    step['headers']['Content-MD5'] = checksum
    return step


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
    # Every program starts from the same post-setup state (each restores it),
    # so it is saved once; each program restores a private copy because
    # rest-write-state.php deletes the checkpoint it restores.
    setup_state = local / 'media-setup-checkpoint.json'
    payload = local / 'media-contract-private.json'
    state = local / 'media-state-check.json'
    compared = local / 'media-compare-check.json'
    php = root / 'harness/php/media-upload-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    target_root = local / 'media-root'
    base = f'http://127.0.0.1:{port}'
    current = ['setup']
    snapshot_php = str(root / 'harness/php/snapshot.php')

    def checked(mode):
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Media fixture transfer differs (' + current[0] + ')')
        return result

    def snapshot(mode):
        native.wp('eval-file', snapshot_php, mode, str(state))
        return checked(mode)

    def restore_and_transfer(checkpoint, compare=False):
        # One WP-CLI process for the state comparison (when asked), the
        # restore and the fixture transfer after it (harness/php/chain.php):
        # WordPress boots less per program. The comparison is written to
        # `compared`, the transfer to `state`.
        steps = [[checkpoint_php, 'restore', checkpoint], [snapshot_php, 'transfer', state]]
        if compare:
            compared.unlink(missing_ok=True)
            steps.insert(0, [snapshot_php, 'compare', compared])
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))
        return json.loads(state.read_text())

    def all_programs(data):
        yield from programs(data)
        # Keep fixtures for attachment deletion out of the regular programs.
        for mode, programs_for_mode in [
            ('theme-options', theme_option_programs),
            ('attachment-comments', attachment_comment_programs),
            ('attachment-menu-items', attachment_menu_programs),
        ]:
            current[0] = mode + ' setup'
            native.wp('eval-file', str(php), mode, str(payload))
            setup_state.unlink()
            native.wp('eval-file', checkpoint_php, 'save', str(setup_state))
            snapshot('transfer')
            yield from programs_for_mode(json.loads(payload.read_text()))

    setup_state.unlink(missing_ok=True)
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
        native.wp('eval-file', checkpoint_php, 'save', str(setup_state))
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
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                       env={**os.environ, **fixed_clock.env()})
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
            # True while the target already holds the transferred setup state
            # (the previous program's restore transferred it).
            synced = False
            for name, steps in all_programs(data):
                current[0] = name
                for _attempt in range(3):
                    program_checkpoint.unlink(missing_ok=True)
                    fd = os.open(program_checkpoint, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
                    with os.fdopen(fd, 'wb') as output, setup_state.open('rb') as source:
                        shutil.copyfileobj(source, output)
                    before = {side: set(snapshot_files(path)) for side, path in uploads.items()}
                    restored = False
                    try:
                        if not synced:
                            snapshot('transfer')
                        synced = False
                        errors, stable = run_program(steps, data, fetch, base, native)
                        if stable:
                            if name == 'front-media-oembed-local':
                                align_oembed_secrets(native)
                            errors.extend(compare_files(uploads, before))
                            # Read before the chained restore rewrites the
                            # options; reported only when the states differ.
                            options = option_rows(native)
                            # A failed transfer here is raised by the next
                            # program's own transfer, under that program's name.
                            synced = restore_and_transfer(program_checkpoint, compare=True)['passed']
                            restored = True
                            after = json.loads(compared.read_text())
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences'],
                                               'options': option_differences(options)})
                    finally:
                        if not restored:
                            synced = restore_and_transfer(program_checkpoint)['passed']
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
            current[0] = 'restore'
            if not restore_and_transfer(pristine)['passed']:
                raise RuntimeError('Media fixture transfer differs (restore)')
        finally:
            payload.unlink(missing_ok=True)
            compared.unlink(missing_ok=True)
            program_checkpoint.unlink(missing_ok=True)
            setup_state.unlink(missing_ok=True)
    return [{'id': SUITE, 'kind': 'media', 'passed': all(row['passed'] for row in rows),
             'programs': len(rows), 'differences': [row for row in rows if not row['passed']]}]


def option_rows(native):
    """Each database's wp_options names and autoload values, and the table's
    next ID, in one MySQL client call: {side: (set of rows, next ID)}."""
    sides = (('reference', instance.REFERENCE_DB), ('wprs', instance.TARGET_DB))
    output = native.sql(''.join(
        f"SELECT '{side}', 'row', option_name, autoload FROM {database}.wp_options;"
        f"SELECT '{side}', 'next', AUTO_INCREMENT FROM information_schema.TABLES "
        f"WHERE TABLE_SCHEMA='{database}' AND TABLE_NAME='wp_options';" for side, database in sides))
    result = {side: (set(), '') for side, _ in sides}
    for line in output.splitlines():
        side, kind, value = line.split('\t', 2)
        if kind == 'row':
            result[side][0].add(value)
        else:
            result[side] = (result[side][0], value.strip())
    return result


def option_differences(rows):
    """Diagnostic only (from option_rows): the wp_options rows that differ
    between the two databases by name and autoload, and each table's next ID;
    values are stored differently (JSON vs serialize) and are not compared
    here."""
    names = lambda side: sorted({row.split('\t')[0] for row in
                                 rows[side][0] - rows['wprs' if side == 'reference' else 'reference'][0]})
    return {'reference_only': names('reference'), 'wprs_only': names('wprs'),
            'reference_next_id': rows['reference'][1], 'wprs_next_id': rows['wprs'][1]}


# Generated image files: `name-300x225.jpg`, `name-scaled.jpg`,
# `name-rotated.jpg`, `name-edited.jpg` / `name-edited-2.jpg`.
GENERATED = re.compile(r'-(?:[0-9]+x[0-9]+|scaled|rotated|edited(?:-[0-9]+)?)\.[A-Za-z0-9]+$')


def image_type(data):
    """( MIME type, width, height ) from an image header, or None."""
    if data.startswith(b'\x89PNG\r\n\x1a\n') and len(data) >= 24:
        return ('image/png', *struct.unpack('>II', data[16:24]))
    if data[:6] in (b'GIF87a', b'GIF89a') and len(data) >= 10:
        return ('image/gif', *struct.unpack('<HH', data[6:10]))
    if data[:4] == b'RIFF' and data[8:12] == b'WEBP' and len(data) >= 30:
        chunk = data[12:16]
        if chunk == b'VP8 ':
            width, height = struct.unpack('<HH', data[26:30])
            return ('image/webp', width & 0x3fff, height & 0x3fff)
        if chunk == b'VP8L':
            bits = int.from_bytes(data[21:25], 'little')
            return ('image/webp', (bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1)
        if chunk == b'VP8X':
            return ('image/webp', int.from_bytes(data[24:27], 'little') + 1, int.from_bytes(data[27:30], 'little') + 1)
        return None
    if data[:2] == b'\xff\xd8':
        at = 2
        while at + 9 < len(data):
            if data[at] != 0xff:
                return None
            while at < len(data) and data[at] == 0xff:
                at += 1
            marker = data[at]
            at += 1
            if marker in (0xd8, 0x01) or 0xd0 <= marker <= 0xd7:
                continue
            if marker in (0xc0, 0xc1, 0xc2, 0xc3, 0xc5, 0xc6, 0xc7, 0xc9, 0xca, 0xcb, 0xcd, 0xce, 0xcf):
                height, width = struct.unpack('>HH', data[at + 3:at + 7])
                return ('image/jpeg', width, height)
            at += struct.unpack('>H', data[at:at + 2])[0]
    return None


def compare_files(uploads, before):
    """The new files under uploads: same relative names; same bytes, except
    generated sub-sizes, which must have the same MIME type and dimensions."""
    new = {side: {rel: path for rel, path in snapshot_files(root).items() if rel not in before[side]}
           for side, root in uploads.items()}
    errors = []
    if sorted(new['reference']) != sorted(new['wprs']):
        errors.append({'field': 'uploads', 'reference': sorted(new['reference']), 'wprs': sorted(new['wprs'])})
        return errors
    for rel, path in new['reference'].items():
        expected, actual = path.read_bytes(), new['wprs'][rel].read_bytes()
        if expected == actual:
            continue
        if GENERATED.search(rel):
            kinds = image_type(expected), image_type(actual)
            if kinds[0] is not None and kinds[0] == kinds[1]:
                continue
            errors.append({'field': 'uploads', 'file': rel, 'diff': 'generated image type or dimensions differ',
                           'reference': kinds[0], 'wprs': kinds[1]})
            continue
        errors.append({'field': 'uploads', 'file': rel, 'diff': 'file contents differ'})
    return errors


def mask_media_filesizes(value):
    """REST `media_details`: `filesize` inside `sizes.*`, and the top-level
    `filesize` when `original_image` is set (a `-scaled` or `-rotated` copy),
    are encoder output and replaced by a marker on both sides, as are the
    attachment's own REST `filesize` and the media modal's
    `filesizeInBytes`/`filesizeHumanReadable` for such a copy
    (harness/NORMALISE.md)."""
    if isinstance(value, list):
        return [mask_media_filesizes(item) for item in value]
    if not isinstance(value, dict):
        return value
    result = {}
    details = value.get('media_details')
    generated_copy = isinstance(details, dict) and ('original_image' in details or 'parent_image' in details)
    edited_file = isinstance(value.get('filename'), str) and bool(GENERATED.search(value['filename'])) \
        and '-edited' in value['filename']
    for key, item in value.items():
        if key == 'filesize' and generated_copy:
            # The REST attachment's own filesize: the generated copy's.
            result[key] = '<filesize>'
            continue
        if key in ('filesizeInBytes', 'filesizeHumanReadable') and ('originalImageURL' in value or edited_file):
            # wp_prepare_attachment_for_js() for a generated copy.
            result[key] = '<filesize>'
            continue
        if key == 'media_details' and isinstance(item, dict):
            item = dict(item)
            if 'filesize' in item and ('original_image' in item or 'parent_image' in item):
                item['filesize'] = '<filesize>'
            if isinstance(item.get('sizes'), dict):
                item['sizes'] = {name: ({**size, 'filesize': '<filesize>'} if isinstance(size, dict) and 'filesize' in size else size)
                                 for name, size in item['sizes'].items()}
            result[key] = item
        else:
            result[key] = mask_media_filesizes(item)
    return result


FILESIZE_ROW = re.compile(rb'(<div class="misc-pub-section misc-pub-filesize">\s*File size: <strong>)[^<]*(</strong>)')


UNIQID = re.compile(rb'\b(dismiss-|error-description-)[0-9a-f]{13}\b')


def masked_response(response):
    body = response.get('body')
    raw = body.encode() if isinstance(body, str) else body
    if isinstance(raw, bytes) and UNIQID.search(raw):
        # async-upload.php's error notice ids: uniqid() wall-clock values
        # (harness/NORMALISE.md).
        raw = UNIQID.sub(rb'\1<uniqid>', raw)
        response = {**response, 'body': raw.decode() if isinstance(body, str) else raw}
        body = response['body']
    if isinstance(body, str):
        body = body.encode()
        masked = FILESIZE_ROW.sub(rb'\1<filesize>\2', body).decode() if b'misc-pub-original-image' in body else None
    else:
        masked = FILESIZE_ROW.sub(rb'\1<filesize>\2', body) if isinstance(body, bytes) and b'misc-pub-original-image' in body else None
    if masked is not None:
        # The attachment edit screen of a generated copy: its File size row
        # is the copy's size (harness/NORMALISE.md).
        response = {**response, 'body': masked}
    result = normalized(response)
    if isinstance(result['body'], (dict, list)):
        result['body'] = mask_media_filesizes(result['body'])
    return result


# Upload-time fields of an attachment: the REST ISO dates, and the
# wp_prepare_attachment_for_js() millisecond timestamps.
UPLOAD_TIME_FIELDS = ('date', 'date_gmt', 'modified', 'modified_gmt')
UPLOAD_TIME_COLUMNS = ('post_date', 'post_date_gmt', 'post_modified', 'post_modified_gmt')


def is_upload(step):
    """An upload request: a POST that creates an attachment."""
    if step['method'] != 'POST':
        return False
    if 'path' in step:
        return step['path'].startswith('/wp-admin/async-upload.php') and 'fetch=' not in step['path']
    route = step['route'].split('&', 1)[0]
    return route == '/wp/v2/media' or route.endswith('/sideload')


def seconds(value):
    """A comparable second count for an upload-time value, or None."""
    from datetime import datetime
    if isinstance(value, int) and not isinstance(value, bool):
        return value / 1000
    if isinstance(value, str):
        for form in ('%Y-%m-%dT%H:%M:%S', '%Y-%m-%d %H:%M:%S'):
            try:
                return datetime.strptime(value, form).timestamp()
            except ValueError:
                pass
    return None


def align_upload_times(reference, actual):
    """The live-clock contract for an upload that straddled a second: each
    upload-time field of the wprs attachment that is within two seconds of
    the reference value takes the reference value. Everything else stays."""
    if not isinstance(reference, dict) or not isinstance(actual, dict):
        return actual
    actual = dict(actual)
    for key in UPLOAD_TIME_FIELDS:
        if key in reference and key in actual and type(reference[key]) is type(actual[key]):
            a, b = seconds(reference[key]), seconds(actual[key])
            if a is not None and b is not None and abs(a - b) <= 2:
                actual[key] = reference[key]
    if isinstance(reference.get('data'), dict) and isinstance(actual.get('data'), dict):
        actual['data'] = align_upload_times(reference['data'], actual['data'])
    return actual


def align_oembed_secrets(native):
    """Align the random 10-char wp_generate_password() oEmbed secret in
    wp_postmeta._oembed_* rows when the rest of the cached HTML matches."""
    pattern = re.compile(r'(#\?secret=|data-secret=")([A-Za-z0-9]{10})')
    rows = {}
    for side, db in (('reference', instance.REFERENCE_DB), ('wprs', instance.TARGET_DB)):
        out = native.sql(
            f"SELECT post_id, meta_key, HEX(meta_value) FROM {db}.wp_postmeta "
            "WHERE meta_key LIKE '\\_oembed\\_%' AND meta_key NOT LIKE '\\_oembed\\_time\\_%'"
        )
        rows[side] = {}
        for line in out.splitlines():
            parts = line.split('\t')
            if len(parts) == 3:
                rows[side][(int(parts[0]), parts[1])] = bytes.fromhex(parts[2]).decode('utf-8', 'replace')
    for key, wprs_val in rows['wprs'].items():
        ref_val = rows['reference'].get(key)
        if not ref_val or ref_val == wprs_val:
            continue
        if pattern.sub(r'\1__SECRET__', ref_val) != pattern.sub(r'\1__SECRET__', wprs_val):
            continue
        ref_secrets = [m.group(2) for m in pattern.finditer(ref_val)]
        if not ref_secrets:
            continue
        it = iter(ref_secrets)
        aligned = pattern.sub(lambda match: match.group(1) + next(it), wprs_val)
        post_id, meta_key = key
        hex_val = aligned.encode('utf-8').hex()
        meta_key_hex = meta_key.encode('utf-8').hex()
        native.sql(
            f"UPDATE {instance.TARGET_DB}.wp_postmeta "
            f"SET meta_value = UNHEX('{hex_val}') "
            f"WHERE post_id = {post_id} AND meta_key = UNHEX('{meta_key_hex}')"
        )


def align_upload_rows(native, attachment_ids):
    """The same contract for the new attachment's row in the wprs database:
    each upload-time column within two seconds of the reference row's value
    takes it. Only this instance's target database is written."""
    reference_id, wprs_id = attachment_ids
    if not (isinstance(reference_id, int) and isinstance(wprs_id, int)):
        return
    columns = ', '.join(UPLOAD_TIME_COLUMNS)
    rows = {}
    for side, database, post_id in (('reference', instance.REFERENCE_DB, reference_id),
                                    ('wprs', instance.TARGET_DB, wprs_id)):
        output = native.sql(f"SELECT {columns} FROM {database}.wp_posts WHERE ID = {post_id} AND post_type = 'attachment'")
        lines = [line for line in output.splitlines() if line.strip()]
        if len(lines) != 1:
            return
        rows[side] = lines[0].split('\t')
    updates = []
    for column, expected, found in zip(UPLOAD_TIME_COLUMNS, rows['reference'], rows['wprs']):
        a, b = seconds(expected), seconds(found)
        if expected != found and a is not None and b is not None and abs(a - b) <= 2:
            updates.append(f"{column} = '{expected}'")
    if updates:
        native.sql(f"UPDATE {instance.TARGET_DB}.wp_posts SET {', '.join(updates)} WHERE ID = {wprs_id}")


def run_program(steps, data, fetch, base, native=None):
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
        # Both requests read the same second (harness/fixed_clock.py). A
        # REST or front-end GET writes nothing dated, so it may share the
        # previous step's second; wp-admin screens may write and keep their own.
        fixed_clock.step(distinct=step['method'] != 'GET' or step.get('path', '').startswith('/wp-admin/'))
        started = time.time()
        responses = {}

        elapsed = {}

        def send(side):
            if 'path' in step:
                path = step['path'].replace('{last}', str(last.get(side, 0)))
            else:
                path = '/?rest_route=' + step['route'].replace('{last}', str(last.get(side, 0)))
            body = step['body']
            if isinstance(body, bytes) and (b'{last}' in body or b'%7Blast%7D' in body):
                replacement = str(last.get(side, 0)).encode()
                body = body.replace(b'%7Blast%7D', replacement).replace(b'{last}', replacement)
            responses[side] = fetch(origins[side], path, headers, step['method'], body)
            elapsed[side] = round(time.time() - started, 3)
        threads = [threading.Thread(target=send, args=(side,)) for side in origins]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        # Writes and REST responses depend on time(); a front-end page
        # read (`path` steps) does not and may take longer than a second.
        straddled = not fixed_clock.active() and int(time.time()) != int(started)
        upload = is_upload(step) and native is not None
        if ('path' not in step or step.get('timed')) and straddled and not upload:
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
        expected, actual = masked_response(responses['reference']), masked_response(responses['wprs'])
        if straddled and upload:
            # The upload-time live-clock contract (harness/NORMALISE.md).
            actual['body'] = align_upload_times(expected['body'], actual['body'])
            align_upload_rows(native, (last.get('reference'), last.get('wprs')))
        errors.extend({'step': index, **d} for d in differences(expected, actual))
    return errors, True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
