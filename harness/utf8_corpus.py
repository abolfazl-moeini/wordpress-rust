"""Byte-level boundary corpus shared by the existing native golden generator."""
import random


def programs(function):
    if function == '_is_utf8_charset':
        values = [None, False, True, 0, 1, [], {}, ['UTF-8'], 'UTF-8', 'UTF8',
                  'utf-8', 'utf8', 'Utf-8', ' utf-8', 'utf-8 ', 'UTF-8\0',
                  'latin1', 'utf8mb4', 'ＵＴＦ８', 'UTF_8', '', 'UTF--8']
        for mask in range(16):
            for slug in ['utf8', 'utf-8']:
                values.append(''.join(c.upper() if mask & (1 << (i % 4)) else c
                                      for i, c in enumerate(slug)))
        rng = random.Random(20261116)
        while len(values) < 2048:
            slug = rng.choice(['utf8', 'UTF-8', 'latin1', 'utf8mb4'])
            values.append(rng.choice([slug, '\0' + slug, slug + '\0', ' ' + slug,
                                      slug + '\n', {'charset': slug}, [slug]]))
        return values
    values = [b'', b'ASCII\0\x7f', 'é中😀'.encode()]
    values.extend(bytes([b]) for b in range(256))
    # Valid code-point boundaries, noncharacters, surrogates and overlong forms.
    for point in [0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xfdd0,
                  0xfffd, 0xfffe, 0xffff, 0x10000, 0x10ffff]:
        encoded = chr(point).encode()
        values.append(encoded)
        values.extend(encoded[:i] for i in range(1, len(encoded)))
    for prefix in [b'\xc0\xaf', b'\xe0\x80\xaf', b'\xf0\x80\x80\xaf',
                   b'\xed\xa0\x80', b'\xed\xbf\xbf', b'\xf4\x90\x80\x80',
                   b'\xf5\x80\x80\x80', b'\xe2\x8c', b'\xf0\x90\x80']:
        values.extend([prefix, b'.' + prefix + b'.', prefix * 2])
    # Every lead-byte/second-byte boundary, including truncated valid prefixes.
    for first in [0xc1, 0xc2, 0xdf, 0xe0, 0xe1, 0xed, 0xef, 0xf0, 0xf1, 0xf4, 0xf5]:
        for second in [0, 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xff]:
            values.extend([bytes([first, second]), bytes([first, second, 0x80, 0x80])])
    rng = random.Random(20261116)
    while len(values) < 2048:
        values.append(bytes(rng.randrange(256) for _ in range(rng.randrange(1, 40))))
    return [value.hex() for value in values]
