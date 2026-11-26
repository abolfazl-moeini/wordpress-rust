"""Differential golden inputs for wp-includes/sodium_compat."""
import random

SCRIPT = 'harness/php/sodium-golden.php'
COUNTS = {}
SOURCES = {}


def register(cls, path, methods, count):
    for method in methods:
        name = f'{cls}::{method}' if cls else method
        COUNTS[name] = count
        SOURCES[name] = f'wp-includes/sodium_compat/{path}'


def hx(data):
    if isinstance(data, str):
        data = data.encode('utf-8')
    return {'hex': data.hex()}


def arr(pairs):
    def conv(v):
        return hx(v) if isinstance(v, (str, bytes)) else v
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def seq(items):
    return arr(list(enumerate(items)))


def obj(kind='plain'):
    return {'obj': kind}


NON_STRINGS = [None, True, False, 0, 1, -5, 42, 1.5, seq([]), seq([1, 2]), obj('plain'), obj('arrayaccess')]

# Slice 1: Core/Util.php (29 methods) + Core/Base64/{Original,UrlSafe}.php (14 methods)
register('ParagonIE_Sodium_Core_Util', 'src/Core/Util.php', [
    'abs', 'andStrings', 'bin2hex', 'bin2hexUpper', 'chrToInt', 'compare',
    'declareScalarType', 'hashEquals', 'hash_update', 'hex2bin', 'intArrayToString',
    'intToChr', 'isMbStringOverride', 'load64_le', 'load_3', 'load_4', 'memcmp',
    'mul', 'numericTo64BitInteger', 'store32_le', 'store64_le', 'store_3', 'store_4',
    'stringToIntArray', 'strlen', 'substr', 'verify_16', 'verify_32', 'xorStrings',
], 64)

register('ParagonIE_Sodium_Core_Base64_Original', 'src/Core/Base64/Original.php', [
    'encode', 'encodeUnpadded', 'doEncode', 'decode', 'decodeNoPadding',
    'decode6Bits', 'encode6Bits',
], 64)

register('ParagonIE_Sodium_Core_Base64_UrlSafe', 'src/Core/Base64/UrlSafe.php', [
    'encode', 'encodeUnpadded', 'doEncode', 'decode', 'decodeNoPadding',
    'decode6Bits', 'encode6Bits',
], 64)

GOLDENS = {name: (SOURCES[name], COUNTS[name]) for name in COUNTS}


def rand_bytes(rng, min_len=0, max_len=64):
    return bytes(rng.getrandbits(8) for _ in range(rng.randint(min_len, max_len)))


def util_programs(rng, method, n):
    if method == 'abs':
        fixed = [
            [0], [1], [-1], [42], [-42], [32767], [-32768],
            [0x7fffffff], [-0x80000000], [0x7fffffffffffffff], [-0x7fffffffffffffff],
            [-1, 16], [1, 16], [-32768, 16], [-1, 32], [-100, 32], [100, 32],
            [-1, 64], [0, 64], [-123456789, 0], [123456789, 0], [-5, 8], [5, 8],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            v = rng.randint(-(1 << 62), (1 << 62))
            if rng.random() < 0.5:
                out.append({'args': [v]})
            else:
                out.append({'args': [v, rng.choice([0, 16, 32, 64])]})
        return out[:n]

    if method == 'andStrings':
        fixed = [
            [hx(b''), hx(b'')],
            [hx(b'\xff\x00\xaa\x55'), hx(b'\x0f\xf0\x55\xaa')],
            [hx(b'hello'), hx(b'world')],
            [hx(b'a'), hx(b'ab')],
            [hx(b''), hx(b'x')],
            [None, hx(b'a')],
            [hx(b'a'), 123],
            [obj('plain'), hx(b'a')],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            if len(out) % 9 == 0:
                out.append({'args': [rng.choice(NON_STRINGS), hx(b'ab')]})
            elif len(out) % 9 == 1:
                out.append({'args': [hx(b'ab'), rng.choice(NON_STRINGS)]})
            elif len(out) % 7 == 0:
                out.append({'args': [hx(rand_bytes(rng, 1, 16)), hx(rand_bytes(rng, 17, 32))]})
            else:
                ln = rng.randint(0, 64)
                out.append({'args': [hx(rand_bytes(rng, ln, ln)), hx(rand_bytes(rng, ln, ln))]})
        return out[:n]

    if method in ('bin2hex', 'bin2hexUpper', 'stringToIntArray', 'strlen'):
        fixed = [
            hx(b''), hx(b'\x00'), hx(b'\xff'), hx(b'\x00\x01\x09\x0a\x0f\x10\x7f\x80\xfe\xff'),
            hx(b'Hello, World!'), hx(bytes(range(256))),
            hx(b'foobar'), hx(b'\xde\xad\xbe\xef\xca\xfe\xba\xbe'),
        ] + NON_STRINGS
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 64))]})
        return out[:n]

    if method == 'chrToInt':
        fixed = [hx(bytes([b])) for b in (0, 1, 9, 10, 32, 48, 65, 97, 127, 128, 254, 255)]
        fixed += [hx(b''), hx(b'ab'), hx(b'\x00\x00')] + NON_STRINGS
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(bytes([rng.randint(0, 255)]))]})
        return out[:n]

    if method == 'compare':
        fixed = [
            [hx(b''), hx(b'')],
            [hx(b'\x00'), hx(b'\x00')],
            [hx(b'\x00'), hx(b'\x01')],
            [hx(b'\x01'), hx(b'\x00')],
            [hx(b'\xff\x00'), hx(b'\x00\x01')],  # little-endian: 0x00ff < 0x0100
            [hx(b'\x00\x01'), hx(b'\xff\x00')],
            [hx(b'\x01\x00'), hx(b'\x01')],      # null-padded equal
            [hx(b'\x01\x02'), hx(b'\x01')],
            [hx(b'\x01\x02'), hx(b'\x01\x03'), 1],  # compare only first 1 byte
            [hx(b'\x01\x02'), hx(b'\x01\x03'), 2],
            [hx(b'\x01\x02'), hx(b'\x01\x02'), 0],
            [hx(b'\x01'), hx(b'\x01\x02'), 1],   # length mismatch with explicit len -> SodiumException
            [hx(b'\x01'), hx(b'\x01'), 5],       # len > strlen -> chrToInt exception
            [None, hx(b'a')],
            [hx(b'a'), 42],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            ln = rng.randint(1, 32)
            a = rand_bytes(rng, ln, ln)
            b = a if rng.random() < 0.25 else rand_bytes(rng, ln, ln)
            if rng.random() < 0.5:
                out.append({'args': [hx(a), hx(b)]})
            else:
                out.append({'args': [hx(a), hx(b), rng.randint(0, ln)]})
        return out[:n]

    if method == 'declareScalarType':
        fixed = [
            [],
            [1],
            [None, hx('null'), 1],
            [1, hx('null'), 2],
            [42, hx('int'), 1],
            [hx('123'), hx('integer'), 1],
            [True, hx('int'), 1],
            [True, hx('bool'), 1],
            [0, hx('boolean'), 2],
            [hx('abc'), hx('string'), 1],
            [123, hx('string'), 1],
            [None, hx('string'), 3],
            [1.5, hx('float'), 1],
            [hx('3.25'), hx('double'), 1],
            [42, hx('decimal'), 2],
            [obj('plain'), hx('object'), 1],
            [hx('notobj'), hx('object'), 2],
            [seq([1, 2]), hx('array'), 1],
            [obj('arrayaccess'), hx('array'), 1],
            [obj('plain'), hx('array'), 2],
            [hx('notarr'), hx('array'), 3],
            [hx('x'), hx('unknown_type'), 1],
            [hx('x'), hx('STRING'), 1],
            [None, hx('NULL')],
        ]
        types = ['null', 'int', 'integer', 'bool', 'boolean', 'string', 'float', 'double', 'decimal', 'object', 'array', 'bogus']
        vals = [None, True, False, 0, 7, -3, 2.5, hx(''), hx('0'), hx('42'), hx('hi'), seq([]), seq([1]), obj('plain'), obj('arrayaccess')]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.choice(vals), hx(rng.choice(types)), rng.randint(0, 5)]})
        return out[:n]

    if method in ('hashEquals', 'memcmp', 'verify_16', 'verify_32'):
        fixed = [
            [hx(b''), hx(b'')],
            [hx(b'a'), hx(b'a')],
            [hx(b'a'), hx(b'b')],
            [hx(b'a'), hx(b'ab')],
            [hx(b'0' * 16), hx(b'0' * 16)],
            [hx(b'0' * 16 + b'A'), hx(b'0' * 16 + b'B')],
            [hx(b'0' * 15 + b'A'), hx(b'0' * 15 + b'B')],
            [hx(b'0' * 32), hx(b'0' * 32)],
            [hx(b'0' * 32 + b'A'), hx(b'0' * 32 + b'B')],
            [hx(b'0' * 31 + b'A'), hx(b'0' * 31 + b'B')],
            [None, hx(b'a')],
            [hx(b'a'), None],
            [123, hx(b'123')],
            [hx(b'123'), 123],
            [obj('plain'), hx(b'')],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            ln = rng.choice([0, 1, 15, 16, 17, 31, 32, 33, 48])
            a = rand_bytes(rng, ln, ln)
            if rng.random() < 0.4:
                b = a
            elif rng.random() < 0.7 and ln > 0:
                idx = rng.randrange(ln)
                b = a[:idx] + bytes([a[idx] ^ 1]) + a[idx + 1:]
            else:
                b = rand_bytes(rng, 0, 40)
            out.append({'args': [hx(a), hx(b)]})
        return out[:n]

    if method == 'hash_update':
        fixed = [
            {'algo': 'sha256', 'chunks': []},
            {'algo': 'sha256', 'chunks': [hx(b'')]},
            {'algo': 'sha256', 'chunks': [hx(b'abc')]},
            {'algo': 'sha256', 'chunks': [hx(b'a'), hx(b'b'), hx(b'c')]},
            {'algo': 'sha512', 'chunks': []},
            {'algo': 'sha512', 'chunks': [hx(b'abc')]},
            {'algo': 'sha512', 'chunks': [hx(b'hello '), hx(b'world'), hx(b'!')]},
        ]
        out = list(fixed)
        while len(out) < n:
            algo = rng.choice(['sha256', 'sha512'])
            chunks = [hx(rand_bytes(rng, 0, 80)) for _ in range(rng.randint(1, 5))]
            out.append({'algo': algo, 'chunks': chunks})
        return out[:n]

    if method == 'hex2bin':
        fixed = [
            [hx(b'')],
            [hx(b'00')],
            [hx(b'ff')],
            [hx(b'FF')],
            [hx(b'0123456789abcdefABCDEF')],
            [hx(b'a')],
            [hx(b'abc')],
            [hx(b'abc'), hx(b''), True],
            [hx(b'abc'), hx(b''), False],
            [hx(b'ab:cd:ef'), hx(b':')],
            [hx(b'ab cd\nef'), hx(b' \n')],
            [hx(b'a:bc'), hx(b':')],        # ignored char mid-byte -> RangeException!
            [hx(b'00 11'), hx(b'0')],       # "0" is falsy in PHP!
            [hx(b'zz')],
            [hx(b'ab/cd')],
            [hx(b'ab@cd')],
            [hx(b'ab`cd')],
            [None],
            [123],
            [hx(b'ab'), 123],
            [hx(b'ab'), None],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            raw = rand_bytes(rng, 0, 32)
            h = raw.hex()
            if rng.random() < 0.5:
                h = h.upper()
            if rng.random() < 0.25 and len(h) >= 2:
                # insert spaces at even boundaries
                h = ' '.join(h[i:i + 2] for i in range(0, len(h), 2))
                out.append({'args': [hx(h), hx(' '), rng.choice([True, False])]})
            elif rng.random() < 0.15:
                out.append({'args': [hx(h + 'a'), hx(''), rng.choice([True, False])]})
            else:
                out.append({'args': [hx(h)]})
        return out[:n]

    if method == 'intArrayToString':
        fixed = [
            [seq([])],
            [seq([0])],
            [seq([255])],
            [seq([0, 1, 127, 128, 255, 256, -1, 513])],
            [seq([72, 101, 108, 108, 111])],
            [arr([('a', 65), ('b', 66)])],
        ] + [[x] for x in [None, True, 42, 1.5, hx('abc'), obj('plain')]]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [seq([rng.randint(-300, 600) for _ in range(rng.randint(0, 32))])]})
        return out[:n]

    if method == 'intToChr':
        fixed = [0, 1, 65, 97, 127, 128, 255, 256, -1, -256, 1000, True, False, hx('65')]
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.randint(-1000, 1000)]})
        return out[:n]

    if method == 'isMbStringOverride':
        return [{'args': []} for _ in range(n)]

    if method in ('load_3', 'load_4', 'load64_le'):
        fixed = [
            hx(b''), hx(b'a'), hx(b'ab'), hx(b'abc'), hx(b'abcd'),
            hx(b'abcde'), hx(b'abcdef'), hx(b'abcdefg'), hx(b'abcdefgh'),
            hx(b'\x00' * 8), hx(b'\xff' * 8), hx(b'\x01\x02\x03\x04\x05\x06\x07\x08\x09'),
            hx(b'\xff\xff\xff\xff\xff\xff\xff\x7f'),
            hx(b'\x00\x00\x00\x00\x00\x00\x00\x80'),
        ] + NON_STRINGS
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 16))]})
        return out[:n]

    if method == 'mul':
        fixed = [
            [0, 0], [1, 1], [-1, 1], [1, -1], [-1, -1],
            [7, 6], [-7, 6], [7, -6], [-7, -6],
            [0xffff, 0xffff], [0x7fffffff, 2], [-0x7fffffff, 2],
            [123456, 654321, 32], [123, 456, 16], [-123, 456, 16],
            [1000, -1000, 0], [1000, -1000, -5],
            [1 << 30, 1 << 30], [-(1 << 30), 1 << 30],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            a = rng.randint(-(1 << 30), 1 << 30)
            b = rng.randint(-(1 << 30), 1 << 30)
            if rng.random() < 0.5:
                out.append({'args': [a, b]})
            else:
                out.append({'args': [a, b, rng.choice([0, 16, 32, 63])]})
        return out[:n]

    if method == 'numericTo64BitInteger':
        fixed = [
            0, 1, -1, 42, -42, 0xffffffff, 0x100000000, 0x123456789abcdef,
            -0x100000000, -0x123456789abcdef, 0.0, 0.5, -0.5, 1.5, -1.5,
            4294967296.0, 4294967296.5, -4294967296.5, 1e15, -1e15,
            (1 << 62) - 1, -(1 << 62),
        ]
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            if rng.random() < 0.7:
                out.append({'args': [rng.randint(-(1 << 52), 1 << 52)]})
            else:
                out.append({'args': [rng.uniform(-1e14, 1e14)]})
        return out[:n]

    if method in ('store_3', 'store32_le', 'store_4', 'store64_le'):
        fixed = [
            0, 1, -1, 0xff, 0x100, 0xffff, 0xabcdef, 0x01020304, 0x7fffffff,
            0xffffffff, -0x80000000, 0x0102030405060708, 0x7fffffffffffffff,
            -0x7fffffffffffffff, 1.5, hx('42'), hx(' -100 '), hx('notnum'),
            None, True, False, seq([]), obj('plain'),
        ]
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.randint(-(1 << 62), 1 << 62)]})
        return out[:n]

    if method == 'substr':
        fixed = [
            [hx(b'')], [hx(b'abcdef')], [hx(b'abcdef'), 0], [hx(b'abcdef'), 2],
            [hx(b'abcdef'), 2, 3], [hx(b'abcdef'), 2, 0], [hx(b'abcdef'), 2, None],
            [hx(b'abcdef'), -2], [hx(b'abcdef'), -2, 1], [hx(b'abcdef'), -10, 3],
            [hx(b'abcdef'), 10], [hx(b'abcdef'), 10, 3], [hx(b'abcdef'), 1, -1],
            [hx(b'abcdef'), -4, -1], [hx(b'abcdef'), -1, -2], [hx(b'abcdef'), 0, 100],
            [hx(b'\x00\x01\x02\x03\x04'), 1, 3],
            [None, 0, 1], [123, 0, 1], [seq([]), 0],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            b = rand_bytes(rng, 0, 32)
            st = rng.randint(-10, 35)
            ln = rng.choice([None, 0, rng.randint(-10, 35)])
            out.append({'args': [hx(b), st] if ln is None and rng.random() < 0.3 else [hx(b), st, ln]})
        return out[:n]

    if method == 'xorStrings':
        fixed = [
            [hx(b''), hx(b'')],
            [hx(b'a'), hx(b'')],
            [hx(b''), hx(b'a')],
            [hx(b'\xff\x00\xaa\x55'), hx(b'\x0f\xf0\x55\xaa')],
            [hx(b'hello'), hx(b'world!')],
            [hx(b'longer string'), hx(b'short')],
            [None, hx(b'a')],
            [hx(b'a'), 123],
            [obj('plain'), hx(b'a')],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            if len(out) % 10 == 0:
                out.append({'args': [rng.choice(NON_STRINGS), hx(b'a')]})
            elif len(out) % 10 == 1:
                out.append({'args': [hx(b'a'), rng.choice(NON_STRINGS)]})
            else:
                out.append({'args': [hx(rand_bytes(rng, 0, 48)), hx(rand_bytes(rng, 0, 48))]})
        return out[:n]

    raise KeyError(method)


def base64_programs(rng, url_safe, method, n):
    rfc4648_raw = [b'', b'f', b'fo', b'foo', b'foob', b'fooba', b'foobar',
                   b'\x00', b'\x00\x00', b'\x00\x00\x00', b'\xff', b'\xff\xff', b'\xff\xff\xff',
                   b'\xfb\xff\xbf', b'\xfb\xef\xbe', bytes(range(256))]
    if method in ('encode', 'encodeUnpadded'):
        out = [{'args': [hx(b)]} for b in rfc4648_raw] + [{'args': [x]} for x in NON_STRINGS[:8]]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 64))]})
        return out[:n]

    if method == 'doEncode':
        out = []
        for b in rfc4648_raw:
            out.append({'args': [hx(b), True]})
            out.append({'args': [hx(b), False]})
        out += [{'args': [x, True]} for x in NON_STRINGS[:6]]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 48)), rng.choice([True, False])]})
        return out[:n]

    import base64 as py_b64
    enc = (py_b64.urlsafe_b64encode if url_safe else py_b64.b64encode)
    other_enc = (py_b64.b64encode if url_safe else py_b64.urlsafe_b64encode)

    if method == 'decode':
        fixed = [
            [hx(b'')], [hx(b''), True], [hx(b''), False],
            [hx(b'Zg=='), True], [hx(b'Zg=='), False], [hx(b'Zg'), True], [hx(b'Zg'), False],
            [hx(b'Zm8='), True], [hx(b'Zm8'), True], [hx(b'Zm9v'), True],
            [hx(b'Zm9vYmFy'), True],
            # Padding edge cases
            [hx(b'='), True], [hx(b'='), False],
            [hx(b'=='), True], [hx(b'=='), False],
            [hx(b'==='), True], [hx(b'==='), False],
            [hx(b'===='), True], [hx(b'===='), False],
            [hx(b'Z'), True], [hx(b'Z'), False],
            [hx(b'Zg='), True], [hx(b'Zg='), False],
            [hx(b'Zg==='), True], [hx(b'Zg==='), False],
            # Cross-alphabet rejection (+/ vs -_)
            [hx(other_enc(b'\xfb\xff\xbf')), True],
            [hx(enc(b'\xfb\xff\xbf')), True],
            # Invalid characters
            [hx(b'Zm9v!'), False], [hx(b'Zm 9v'), True], [hx(b'Zm9v\n'), False],
            [hx(b'@@@@'), True], [hx(b'Z=g='), True],
            [None], [123, True], [seq([]), False],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            raw = rand_bytes(rng, 0, 48)
            e = enc(raw)
            if rng.random() < 0.35:
                e = e.rstrip(b'=')
            out.append({'args': [hx(e), rng.choice([True, False])]})
        return out[:n]

    if method == 'decodeNoPadding':
        fixed = [
            hx(b''), hx(b'Zg'), hx(b'Zm8'), hx(b'Zm9v'), hx(b'Zm9vYmFy'),
            hx(b'Zg=='), hx(b'Zm8='), hx(b'===='), hx(b'='), hx(b'Z'),
            hx(b'Zg='), hx(enc(b'\xfb\xff\xbf').rstrip(b'=')),
            hx(enc(b'\xfb\xff\xbf')), hx(other_enc(b'\xfb\xff\xbf').rstrip(b'=')),
            hx(b'!!!!'),
        ] + NON_STRINGS
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            raw = rand_bytes(rng, 0, 48)
            e = enc(raw)
            if rng.random() < 0.7:
                e = e.rstrip(b'=')
            out.append({'args': [hx(e)]})
        return out[:n]

    if method == 'decode6Bits':
        # Test full range of ASCII + boundary chars around every range
        chars = [
            0, 1, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0x35, 0x39, 0x3a, 0x3d,
            0x40, 0x41, 0x4d, 0x5a, 0x5b, 0x5e, 0x5f, 0x60, 0x61, 0x6d, 0x7a, 0x7b,
            0x7f, 0x80, 0xff, -1, 256,
        ]
        out = [{'args': [c]} for c in chars]
        while len(out) < n:
            out.append({'args': [rng.randint(0, 255)]})
        return out[:n]

    if method == 'encode6Bits':
        # Cover all 64 valid 6-bit values (0..63)
        return [{'args': [i]} for i in range(n)]

    raise KeyError(method)


def programs_for(function):
    rng = random.Random(f'sodium:{function}')
    n = COUNTS[function]
    if function.startswith('ParagonIE_Sodium_Core_Util::'):
        return util_programs(rng, function.split('::', 1)[1], n)
    if function.startswith('ParagonIE_Sodium_Core_Base64_Original::'):
        return base64_programs(rng, False, function.split('::', 1)[1], n)
    if function.startswith('ParagonIE_Sodium_Core_Base64_UrlSafe::'):
        return base64_programs(rng, True, function.split('::', 1)[1], n)
    raise KeyError(function)
