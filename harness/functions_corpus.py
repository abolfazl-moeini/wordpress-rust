"""Inputs for context-free functions.php helpers; results come from pinned PHP."""
import random

SOURCE = 'wp-includes/functions.php'
COUNTS = {
    'is_serialized': 512, 'is_serialized_string': 512, 'bool_from_yn': 128, 'wp_is_stream': 256,
    'wp_normalize_path': 512, 'path_is_absolute': 256, 'path_join': 256, 'validate_file': 512,
    'wp_is_uuid': 512, 'get_status_header_desc': 256,
    'wp_get_mime_types': 1, 'wp_get_ext_types': 1, 'wp_check_filetype': 512, 'wp_ext2type': 256,
    'wp_get_default_extension_for_mime_type': 256, 'wp_is_heic_image_mime_type': 128,
    'wp_fuzzy_number_match': 256, 'human_readable_duration': 512,
}
FUNCTIONS = {name: (SOURCE, count) for name, count in COUNTS.items()}

SERIAL = ['s', 'a', 'O', 'E', 'b', 'i', 'd', 'N', 'x', ':', ';', '}', '{', '"', '0', '1', '12', '.', 'E', '+',
          '-', ' ', '\n', '\t', 'abc', 's:1:"a";', 'a:0:{}', 'i:5;', 'b:1;', 'd:1.5E+3;', 'N;', '\x00', '\x0b',
          '\x0c', 'é']
YN = ['y', 'Y', 'n', 'N', 'yes', ' ', '', 'ý', 'y\n', '1']
WRAPPERS = ['http', 'https', 'file', 'php', 'data', 'ftp', 'phar', 'glob', 'zip', 'HTTP', 'foo', 'wp', 'compress.zlib',
            '', ' http', 'sqlsrv']
PATH = ['/', '\\', '//', '\\\\', '///', 'a', 'dir', 'x.php', '.', '..', '../', '..\\', ' ', 'é', '\n', 'c:', 'C:',
        'z:', ':', '~', '%2F', '://', 'file://', 'php://', 'foo://', '\0', 'tmp', 'b']
UUID = ['0', '9', 'a', 'f', 'g', 'A', 'F', '4', '8', 'b', 'c', '-', '\n', ' ', 'x']
CODES = [0, 1, 99, 100, 101, 102, 103, 200, 204, 207, 208, 226, 300, 306, 308, 400, 404, 418, 419, 420, 421, 425,
         427, 429, 451, 500, 505, 508, 510, 511, 512, 600, -404, -200, 2**31]


MIME_COUNT = 98  # Entries in the pinned wp_get_mime_types(); picks are positions in it.
EXTS = ['jpg', 'jpeg', 'jpe', 'gif', 'png', 'tif', 'tiff', 'heic', 'heics', 'mp4', 'm4v', 'mov', 'qt', 'txt',
        'asc', 'c', 'h', 'srt', 'csv', 'htm', 'html', 'js', 'css', 'mp3', 'm4a', 'wav', 'x-wav', 'ogg', 'oga',
        'pdf', 'swf', 'exe', 'zip', 'gz', 'gzip', '7z', 'doc', 'docx', 'xls', 'pps', 'ppt', 'onetoc2', 'wp',
        'wpd', 'key', 'pages', 'php', 'svg', 'bmp', 'aiff', 'tgz', 'ram', 'ra', 'mkv', 'avif', '', 'é', 'x']
MIMES = ['image/jpeg', 'image/gif', 'image/heic', 'image/heif', 'image/heic-sequence', 'image/heif-sequence',
         'video/mp4', 'text/plain', 'text/html', 'audio/mpeg', 'audio/wav', 'application/pdf', 'application/zip',
         'application/x-gzip', 'application/msword', 'application/vnd.ms-powerpoint', 'application/javascript',
         'application/x-shockwave-flash', 'application/x-msdownload', 'application/wordperfect', 'audio/ogg',
         'image/svg+xml', 'IMAGE/JPEG', 'image/jpeg ', 'image/HEIC', 'image/heic\n', '', 'text', 'image/']
DURATION = ['0', '1', '5', '9', '00', '01', '59', '60', '99', '123', ':', ':', ':', '-', ' ', '\n', '\t', 'a',
            '\x00', '\x0c', '.']


def pieces(rng, items, most):
    return ''.join(rng.choice(items) for _ in range(rng.randrange(0, most))).encode()


def uuid(rng):
    groups = [8, 4, 4, 4, 12]
    if rng.random() < .6:
        alphabet = '0123456789abcdef'
        parts = [''.join(rng.choice(alphabet) for _ in range(n)) for n in groups]
        if rng.random() < .5:
            parts[2] = '4' + parts[2][1:]
            parts[3] = rng.choice('89ab') + parts[3][1:]
        text = '-'.join(parts)
        mutation = rng.random()
        if mutation < .15:
            at = rng.randrange(len(text))
            text = text[:at] + rng.choice(UUID) + text[at + 1:]
        elif mutation < .25:
            text += rng.choice(['\n', '\n\n', ' ', 'a', '-'])
        elif mutation < .3:
            text = text.upper()
        return text.encode()
    return pieces(rng, UUID, 40)


def path(rng, nul=True):
    words = PATH if nul else [w for w in PATH if w != '\0']
    text = pieces(rng, words, 7)
    if rng.random() < .15:
        text = rng.choice(WRAPPERS).encode() + b'://' + text
    return text


def programs(function):
    rng = random.Random(20261123 + list(COUNTS).index(function))
    out = []
    for _ in range(COUNTS[function]):
        if function == 'is_serialized':
            item = {'hex': pieces(rng, SERIAL, 7).hex(), 'strict': rng.random() < .5}
        elif function == 'is_serialized_string':
            item = {'hex': pieces(rng, SERIAL, 7).hex()}
        elif function == 'bool_from_yn':
            item = {'hex': pieces(rng, YN, 3).hex()}
        elif function == 'wp_is_stream':
            item = {'hex': (pieces(rng, WRAPPERS, 2) + rng.choice([b'://', b':/', b'', b'://x'])
                            + pieces(rng, PATH, 3)).hex()}
        elif function == 'wp_normalize_path':
            item = {'hex': path(rng).hex()}
        elif function == 'path_is_absolute':
            special = [b'file:///', b'file:///tmp', b'file:///nonexistent-wprs', b'file://', b'php://memory',
                       b'C:\\x', b'c:\\', b'C:/x', b'1:\\x']
            item = {'hex': (rng.choice(special) if rng.random() < .15 else path(rng, False)).hex()}
        elif function == 'path_join':
            item = {'base': path(rng, False).hex(), 'hex': path(rng, False).hex()}
        elif function == 'validate_file':
            file = path(rng)
            allowed = [path(rng).hex() for _ in range(rng.choice([0, 0, 0, 1, 2, 3]))]
            if allowed and rng.random() < .4:
                allowed[0] = rng.choice([file, file.replace(b'/', b'\\'), file + b'/']).hex()
            item = {'hex': file.hex(), 'allowed': allowed}
        elif function == 'wp_is_uuid':
            version = rng.choice([None, None, None, 4, 4, 3, 5, '4', '4.0', ' 4', 'abc', '', '04'])
            if isinstance(version, str):
                version = {'hex': version.encode().hex()}
            item = {'hex': uuid(rng).hex(), 'version': version}
        elif function in ('wp_get_mime_types', 'wp_get_ext_types'):
            item = {}
        elif function == 'wp_check_filetype':
            stem = rng.choice(['a', 'file', 'x.tar', '.', '', 'a.b', 'dir/x', 'a.jpg', 'é'])
            ext = rng.choice(EXTS)
            ext = rng.choice([ext, ext, ext.upper(), ext.capitalize()])
            name = f'{stem}.{ext}' if rng.random() < .9 else stem + ext
            name += rng.choice(['', '', '', '', '\n', '\n\n', ' ', '.', '.php'])
            picks = []
            if rng.random() < .6:
                picks = rng.sample(range(MIME_COUNT), rng.randrange(1, 30))
            elif rng.random() < .75:
                picks = list(range(MIME_COUNT))
            item = {'hex': name.encode().hex(), 'picks': picks}
        elif function == 'wp_ext2type':
            ext = rng.choice(EXTS + ['aac', 'flac', 'numbers', 'ods', 'pptx', 'sldm', 'tar', 'rar', 'xcf', 'oxps'])
            ext = rng.choice([ext, ext.upper(), ext + rng.choice(['\n', ' ', '.'])]) if rng.random() < .4 else ext
            item = {'hex': ext.encode().hex()}
        elif function in ('wp_get_default_extension_for_mime_type', 'wp_is_heic_image_mime_type'):
            item = {'hex': rng.choice(MIMES).encode().hex()}
        elif function == 'wp_fuzzy_number_match':
            def number():
                value = rng.choice([0, 1, 2, -1, 5, 10, 100]) + rng.randrange(-16, 17) / 8
                kind = rng.random()
                if kind < .3:
                    return int(value)
                if kind < .6:
                    return float(value)
                text = rng.choice([str(value), f' {value}', f'{value}abc', 'abc', '', '.5', '5.', '1e1', '-0',
                                   f'{value} ', '0x1A', 'INF', '1e999'])
                return {'hex': text.encode().hex()}
            precision = rng.choice([1, 1, 0, 2, 0.5, 0.125, 3.0, -1])
            item = {'expected': number(), 'actual': number(), 'precision': precision}
        elif function == 'human_readable_duration':
            if rng.random() < .5:
                parts = [rng.choice(DURATION[:9]) for _ in range(rng.choice([1, 2, 2, 3, 3, 4]))]
                text = ':'.join(parts)
                if rng.random() < .3:
                    text = rng.choice(['-', ' ', '\n', ' -', '--', '\x0c']) + text + rng.choice(['', '\n', ' '])
            else:
                text = pieces(rng, DURATION, 9).decode()
            item = {'hex': text.encode().hex()}
        else:
            code = rng.choice(CODES)
            if rng.random() < .3:
                code = {'hex': rng.choice([str(code), f' {code}', f'{code}abc', 'abc', '', f'{code}.9', '0x1f4',
                                           '1e2', f'+{code}']).encode().hex()}
            item = {'code': code}
        out.append(item)
    return out
