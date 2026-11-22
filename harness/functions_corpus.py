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
    'wp_parse_list': 512, 'wp_parse_id_list': 512, 'wp_is_numeric_array': 256, 'wp_array_slice_assoc': 512,
    '_wp_array_get': 512, '_wp_array_set': 512, 'wp_checkdate': 512, 'wp_list_pluck': 512,
    'maybe_serialize': 512, 'maybe_unserialize': 768, 'wp_filter_object_list': 768, 'wp_list_filter': 512,
    '_wp_to_kebab_case': 768, 'number_format_i18n': 768, 'size_format': 768,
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


LIST = ['1', '2', '12', '0', '-3', '007', 'a', 'b-c', ' ', ',', ', ', ',,', '\t', '\n', '\r', '\x0b', '\x0c',
        '\x85', '\xa0', '1.5', '1e2', '+4', 'é', '\x00', '99999']
KEYS = [0, 1, 2, 3, -1, 7, 'a', 'b', 'key', '', '0', '1', '01', '-1', ' 1', '1.5', 'é']
DATE = ['1', '2', '12', '13', '0', '-1', '28', '29', '30', '31', '32', '2000', '1900', '2024', '2023', '32767',
        '32768', '02', '1.9', '1e1', ' 3', '3 ', 'a', '', '0x1', '+5', '2.']


def key(rng):
    k = rng.choice(KEYS)
    return {'hex': k.encode('latin-1').hex()} if isinstance(k, str) else k


def scalar_value(rng):
    kind = rng.random()
    if kind < .35:
        return rng.choice([0, 1, 2, 5, -3, 42, 7])
    if kind < .75:
        return {'hex': rng.choice(['a', '1', '0', '', 'x y', '2', '-4', 'abc', '1.5', ' 3']).encode().hex()}
    if kind < .85:
        return rng.choice([True, False])
    if kind < .93:
        return None
    return rng.choice([0.0, 1.5, -2.25, 3.0, 0.125])


def php_array(rng, depth=0, most=5, list_only=False):
    entries = []
    for i in range(rng.randrange(0, most)):
        k = i if list_only else key(rng)
        v = php_array(rng, depth + 1, 4) if depth < 2 and rng.random() < .3 else scalar_value(rng)
        entries.append([k, v])
    return {'array': entries}


def php_value(rng):
    return php_array(rng) if rng.random() < .6 else scalar_value(rng)


def php_serialize(value):
    """PHP serialize() of a corpus transport value (strings, ints, bools, null, floats, arrays)."""
    if isinstance(value, dict) and 'hex' in value:
        data = bytes.fromhex(value['hex'])
        return b's:%d:"' % len(data) + data + b'";'
    if isinstance(value, dict):
        body = b''.join(php_serialize(k) + php_serialize(v) for k, v in value['array'])
        return b'a:%d:{' % len(value['array']) + body + b'}'
    if value is None:
        return b'N;'
    if isinstance(value, bool):
        return b'b:%d;' % value
    if isinstance(value, int):
        return b'i:%d;' % value
    return b'd:' + repr(value).encode() + b';'


SERIAL_BITS = [b'i:', b's:', b'a:', b'b:', b'd:', b'N;', b'O:', b'E:', b'r:', b'R:', b'1', b'0', b'2', b':',
               b';', b'"', b'{', b'}', b' ', b'\n', b'+', b'-', b'.', b'e', b'INF', b'NAN', b'x']
UNSERIAL = [b'i:1;', b'i:+1;', b'i:-0;', b'i:01;', b'i:1.5;', b'i:;', b'i:99999999999999999999;', b'b:1;',
            b'b:0;', b'b:2;', b'b:;', b'd:1.5;', b'd:.5;', b'd:1.;', b'd:1e5;', b'd:-1E-2;', b'd:INF;',
            b'd:-INF;', b'd:NAN;', b'd:1;', b'N;', b's:0:"";', b's:1:"a";', b's:2:"a";', b's:1:"ab";',
            b's:3:"a;b";', b's:-1:"";', b'S:1:"a";', b'a:0:{}', b'a:1:{i:0;i:1;}', b'a:2:{i:0;i:1;}',
            b'a:1:{s:1:"1";b:1;}', b'a:2:{i:0;i:1;i:0;i:2;}', b'a:1:{i:0;a:1:{i:0;N;}}',
            b'a:2:{i:0;s:1:"x";i:1;r:2;}', b'a:2:{i:0;i:5;i:1;R:2;}', b'a:1:{d:1.5;i:1;}', b'a:1:{N;i:1;}',
            b'a:1:{b:1;i:1;}', b'a:1:{i:0;i:1;};', b'i:1;i:2;', b'i:1;x', b'b:1;}', b'E:5:"A:Foo";',
            b'a:1:{i:0;i:1;', b'a:01:{i:0;i:1;}', b'a:1:{i:0;i:1;}}']


def serialized_text(rng):
    kind = rng.random()
    if kind < .45:
        text = php_serialize(php_value(rng))
    elif kind < .75:
        text = rng.choice(UNSERIAL)
    else:
        text = b''.join(rng.choice(SERIAL_BITS) for _ in range(rng.randrange(0, 9)))
    if rng.random() < .15:
        text = text[:rng.randrange(0, len(text) + 1)]
    if rng.random() < .15:
        text = rng.choice([b' ', b'\n', b'\t', b'\x00', b'\x0b', b'\r', b'\x0c']) + text
    if rng.random() < .15:
        text = text + rng.choice([b' ', b'\n', b'\t', b'\x00', b'\x0b', b'\r', b'\x0c'])
    return text


def filter_row(rng):
    """A row for WP_List_Util::filter(): arrays mostly, scalars sometimes, over a small key set."""
    if rng.random() < .1:
        return scalar_value(rng)
    return {'array': [[rng.choice(FILTER_KEYS), filter_value(rng)] for _ in range(rng.randrange(0, 4))]}


FILTER_KEYS = [0, 1, 'a', 'b', 'name', '1']
FILTER_STRINGS = ['', '0', '1', '1.0', '01', ' 1', '1 ', '1e0', 'a', 'A', 'abc', 'null', '0.0', '-0', 'x1',
                  '10', '9', 'true', '1abc', ' ', '0x1', '.5', '+1']


def filter_value(rng):
    kind = rng.random()
    if kind < .45:
        return {'hex': rng.choice(FILTER_STRINGS).encode().hex()}
    if kind < .65:
        return rng.choice([0, 1, -1, 10, 9])
    if kind < .75:
        return rng.choice([True, False])
    if kind < .82:
        return None
    if kind < .9:
        return rng.choice([0.0, 1.0, 0.5, -0.0, 10.0, 1e20])
    return {'array': [[rng.choice([0, 1, 'a']), filter_value(rng) if rng.random() < .3 else
                       rng.choice([0, 1, None, {'hex': '31'}])] for _ in range(rng.randrange(0, 3))]}

KEBAB = ['foo', 'Bar', 'BAZ', 'camelCase', 'XMLHttpRequest', 'fontSize', 'color--primary', 'spacing|20', 'a1b',
         '1st', '2nd', '3RD', '4th', '11th', '21ST', '3rdParty', '123', 'x2', 'A', 'z', 'é', 'É', 'ß', 'ñ', 'Ü',
         '×', '÷', 'Ω', 'ω', '日本', '😀', "'", "'s", ' ', '-', '_', '.', '/', ':', '@', '[', '`', '{', '~', '\n',
         '\t', '\u00a0', '\u2003', '\u2028', '\u200b', '\ufeff', '\u3000', '\u00bf', '\u00c0', '\u00d7', '\u00f7',
         '\u00ff', '\u0100', '\u0660', 'Ⅻ']


def number_value(rng):
    """An int, float or numeric string around the size_format unit boundaries."""
    kind = rng.random()
    scale = 1024 ** rng.randrange(0, 9)
    base = rng.choice([0, 1, 1, 2, 999, 1000, 1023, 1024, 1025, 1536, 1048575, 0.5, 0.999, 1.005, 1.955, 0.285,
                       2.675, 5.055, 1.5, 123.456, 1023.995, 1e-7, 7, 99.5])
    value = base * scale if rng.random() < .7 else base
    if rng.random() < .15:
        value = -value
    if kind < .45:
        return int(value) if abs(value) < 2 ** 63 else float(value)
    if kind < .85:
        return float(value) if rng.random() < .8 else rng.choice([1e15 + 0.5, 4503599627370497.5, 1e16, 1e20, 1e30,
                                                                   -0.0, 0.0, 1.7976931348623157e308, 5e-324])
    text = rng.choice([str(int(value)) if abs(value) < 2 ** 63 else repr(float(value)), repr(float(value)),
                       f' {int(value)}', f'{int(value)} ', '1e3', '1.5e3', '0', '0.0', '-0', '.5', '5.'])
    return {'hex': text.encode().hex()}


def decimals_value(rng):
    return rng.choice([0, 0, 0, 1, 2, 2, 3, 5, 10, 15, -1, -3, 1.7, True, None, {'hex': '32'}, {'hex': '616263'},
                       {'hex': '2d34'}])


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
        elif function in ('wp_parse_list', 'wp_parse_id_list'):
            if rng.random() < .5:
                value = {'hex': pieces(rng, LIST, 9).hex()}
            elif rng.random() < .2:
                value = rng.choice([0, 5, -7, 1.5, True, False])
            else:
                value = {'array': [[key(rng), php_value(rng) if rng.random() < .3 else
                                    rng.choice([{'hex': pieces(rng, LIST, 3).hex()}, rng.randrange(-20, 20),
                                                rng.choice([1.5, -2.0, 3.75]), True, False, None])]
                                   for _ in range(rng.randrange(0, 7))]}
            item = {'value': value}
        elif function == 'wp_is_numeric_array':
            item = {'value': php_array(rng, list_only=rng.random() < .3) if rng.random() < .85 else scalar_value(rng)}
        elif function == 'wp_array_slice_assoc':
            keys = [rng.choice([key(rng), key(rng), None, True, False, 2.0]) for _ in range(rng.randrange(0, 6))]
            item = {'array': php_array(rng, most=7), 'keys': {'array': [[i, k] for i, k in enumerate(keys)]}}
        elif function in ('_wp_array_get', '_wp_array_set'):
            array = php_array(rng, most=6) if rng.random() < .9 else scalar_value(rng)
            path = [rng.choice([key(rng), key(rng), key(rng), None, True, 1.5]) for _ in range(rng.randrange(0, 4))]
            path = {'array': [[i, k] for i, k in enumerate(path)]} if rng.random() < .93 else key(rng)
            item = {'array': array, 'path': path, 'value': scalar_value(rng)}
        elif function == 'wp_checkdate':
            def part():
                if rng.random() < .3:
                    return rng.choice([1, 2, 12, 13, 0, -1, 29, 30, 31, 2000, 1900, 2024, 32767, 32768, 2.5])
                return {'hex': rng.choice(DATE).encode().hex()}
            item = {'month': part(), 'day': part(), 'year': part(), 'source': {'hex': '2024-01-01'.encode().hex()}}
        elif function == 'wp_list_pluck':
            field, index = key(rng), rng.choice([None, None, key(rng), key(rng), {'hex': ''}, 0])
            rows = []
            for i in range(rng.randrange(0, 6)):
                row = php_array(rng, depth=2, most=4)
                if rng.random() < .85:
                    row['array'].append([field, scalar_value(rng)])
                if index is not None and rng.random() < .6:
                    row['array'].append([index, rng.choice([key(rng), True, False, None, 3])])
                rows.append([key(rng) if rng.random() < .4 else i, row])
            item = {'list': {'array': rows} if rng.random() < .95 else scalar_value(rng), 'field': field,
                    'index_key': index}
        elif function == 'maybe_serialize':
            if rng.random() < .5:
                item = {'value': {'hex': serialized_text(rng).hex()}}
            else:
                item = {'value': php_value(rng)}
        elif function == 'maybe_unserialize':
            item = {'value': {'hex': serialized_text(rng).hex()} if rng.random() < .93 else php_value(rng)}
        elif function in ('wp_filter_object_list', 'wp_list_filter'):
            rows = [[rng.choice(KEYS[:9]) if rng.random() < .3 else i, filter_row(rng)]
                    for i in range(rng.randrange(0, 7))]
            args = [[rng.choice(FILTER_KEYS), filter_value(rng)] for _ in range(rng.choice([0, 1, 1, 2, 2, 3]))]
            operator = rng.choice(['and', 'AND', 'or', 'OR', 'not', 'NOT', 'Not', 'xor', '', ' and'])
            item = {'list': {'array': [[k if isinstance(k, int) else {'hex': k.encode().hex()}, v]
                                       for k, v in rows]} if rng.random() < .95 else scalar_value(rng),
                    'args': {'array': [[k if isinstance(k, int) else {'hex': k.encode().hex()}, v]
                                       for k, v in args]},
                    'operator': {'hex': operator.encode().hex()}}
            if function == 'wp_filter_object_list':
                item['field'] = rng.choice([False, False, False, {'hex': '61'}, {'hex': '6e616d65'}, 0, 1,
                                            {'hex': ''}, {'hex': '30'}, None, True])
        elif function == '_wp_to_kebab_case':
            item = {'hex': ''.join(rng.choice(KEBAB) for _ in range(rng.randrange(0, 8))).encode().hex()}
        elif function in ('number_format_i18n', 'size_format'):
            value = number_value(rng)
            if function == 'size_format' and rng.random() < .08:
                value = rng.choice([True, False, None, {'hex': '616263'}, {'hex': '3561626339'}, {'hex': ''},
                                    {'hex': '3078314130'}, {'hex': '312e35656b'}])
            item = {'value': value, 'decimals': decimals_value(rng)}
        else:
            code = rng.choice(CODES)
            if rng.random() < .3:
                code = {'hex': rng.choice([str(code), f' {code}', f'{code}abc', 'abc', '', f'{code}.9', '0x1f4',
                                           '1e2', f'+{code}']).encode().hex()}
            item = {'code': code}
        out.append(item)
    return out
