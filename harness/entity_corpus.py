"""Compact byte/entity cases for the existing pinned-PHP golden mechanism."""
import random


def programs(function):
    rng = random.Random(20261116)
    if function == 'valid_unicode':
        values = [None, False, True, '', '9suffix', '10.9', '13e0', [], [1],
                  '1114111', '1114112', -1, -9, 0, 8, 9, 10, 11, 12, 13, 14,
                  31, 32, 0xd7ff, 0xd800, 0xdfff, 0xe000, 0xfdd0, 0xfffd,
                  0xfffe, 0xffff, 0x10000, 0x1ffff, 0x10ffff, 0x110000,
                  9.9, 13.1, -9.9, '  +9tail', '0x9']
        while len(values) < 2048:
            n = rng.randrange(-256, 0x120000)
            values.append(rng.choice([n, str(n), n + 0.9, str(n) + 'tail']))
        return values
    # This independent list is for test coverage; the oracle decides all outputs.
    from html.entities import entitydefs
    texts = [b'', b'plain\xff', b'&', b'&&&', b'&amp;', b'&amp;#x2E;', b'&#x2E;',
             b'&amp;amp;', b'&amp;#09;', b'&#09;', b'&unknown;', b'&AMP;',
             b'&apos;', b'&NotEqualTilde;', b'&a1;', b'&abcdefgh12;',
             b'&abcdefghi;', b'&a;', b'&sup123;', b'&sup2', b'&sup2;',
             b'&#0;', b'&#000;', b'&#x000;', b'&#X000;', b'&#-9;', b'&#x+9;',
             b'&#000000000000000000000000000000009;', b'&#X000000000000000000D800;',
             b'&#xabcdef0;', b'&#12345678;', b'&#1234567;', b'\0&#09;\xff',
             b'&amp;lt;&lt;&GT;&gt;', b'&#x26;#x2E;', b'&amp;#x26;#x2E;']
    texts.extend(f'&{name};'.encode() for name in [*entitydefs, 'apos'])
    for point in [0, 1, 8, 9, 10, 11, 13, 14, 31, 32, 0xd7ff, 0xd800, 0xdfff,
                  0xe000, 0xfdd0, 0xfffd, 0xfffe, 0xffff, 0x10000, 0x1ffff,
                  0x10ffff, 0x110000, 0xffffff]:
        texts.extend([f'&#{point};'.encode(), f'&#000{point};'.encode(),
                      f'&#x{point:x};'.encode(), f'&#X000{point:X};'.encode()])
    values = [{'hex': text.hex(), 'context': context}
              for text in texts for context in ['html', 'xml']]
    while len(values) < 2048:
        point = rng.randrange(0x120000)
        text = rng.choice([f'&#{point};', f'&#X000{point:X};', f'&#x{point:x};',
                           f'&amp;#{point};', f'&#{point}', '&bogus;', '&sup2;'])
        content = ('prefix ' + text + ' &amp; ' + text + ' suffix').encode()
        values.append({'hex': content.hex(), 'context': rng.choice(['html', 'xml', 'XML', 'other', ''])})
    return values
