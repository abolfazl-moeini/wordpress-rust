"""Source-directed escaping corpus; shared compact golden infrastructure."""
import random
from html.entities import entitydefs

CHARSETS = ['UTF-8', 'utf8', 'Utf-8', 'ISO-8859-1', 'ISO8859-1', 'ISO-8859-15',
            'ISO8859-15', 'cp1252', 'Windows-1252', '1252', 'BIG5', '950',
            'GB2312', '936', 'BIG5-HKSCS', 'Shift_JIS', 'SJIS', '932', 'SJIS-win',
            'CP932', 'EUCJP', 'EUC-JP', 'eucJP-win', 'KOI8-R', 'koi8-ru', 'koi8r',
            'cp1251', 'Windows-1251', 'win-1251', 'iso8859-5', 'iso-8859-5',
            'cp866', '866', 'ibm866', 'MacRoman', '', 'UTF-8\0ignored']
QUOTES = [0, 2, 3, 16, 19, 1, 4, 2.0, 3.0, False, True, None, '', '0', '2',
          'single', 'double', 'SINGLE', [], [2], {'quote': 2}]


def programs(function):
    rng = random.Random(20261116)
    if function == '_canonical_charset':
        values = [None, False, True, 0, 1, 1252, 2.0, *CHARSETS, 'latin1', 'utf8mb4',
                  ' UTF-8', 'UTF-8 ', 'iso8859-1\0suffix']
        while len(values) < 2048:
            text = rng.choice(CHARSETS)
            values.append(''.join(c.upper() if rng.randrange(2) else c.lower() for c in text))
        return values
    texts = [b'', b'plain', b'\xff', b'\xff&', b'a\0b', b'<tag a="b">\' &',
             b'&#039; &#34; &#x27; &#X0022; &apos; &AMP;', b'&bogus; &amp; &#x2E; &amp;#x2E;',
             b'&amp;amp; &lt; &gt; &quot;', b'&#0; &#xD800; &#xFFFF; &#x110000;',
             b'\xe2\x8c', b'\xed\xa0\x80', 'é中😀'.encode()]
    texts.append(' '.join('&' + name + ';' for name in [*entitydefs, 'apos']).encode())
    if function == '_wp_specialchars':
        cases = [{'hex': text.hex(), 'quote': quote, 'charset': charset, 'double': double}
                 for text in texts[:1] + texts[5:6]
                 for quote in QUOTES for charset in CHARSETS[:3] for double in [False, True]]
        cases.extend({'hex': texts[5].hex(), 'quote': 3, 'charset': charset, 'double': False}
                     for charset in CHARSETS)
        for charset in ['UTF-8', 'BIG5', 'GB2312', 'SJIS', 'EUC-JP']:
            for byte in range(256):
                cases.append({'hex': (bytes([byte]) + b'&').hex(), 'quote': 3, 'charset': charset, 'double': False})
            for first in [0x80, 0x81, 0x8e, 0x8f, 0x9f, 0xa0, 0xa1, 0xdf, 0xe0, 0xfc, 0xfe, 0xff]:
                for second in [0, 0x26, 0x3c, 0x40, 0x7e, 0x7f, 0x80, 0xa0, 0xa1, 0xdf, 0xfc, 0xfe, 0xff]:
                    cases.append({'hex': (bytes([first, second]) + b'&').hex(), 'quote': 3, 'charset': charset, 'double': False})
        for text in texts:
            for quote in [0, 2, 3, 16, 'single']:
                cases.append({'hex': text.hex(), 'quote': quote, 'charset': 'UTF-8', 'double': False})
        for charset in [False, None, 0, 1252]:
            cases.append({'hex': texts[5].hex(), 'quote': 3, 'charset': charset, 'double': False})
        while len(cases) < 4096:
            text = rng.choice(texts) + bytes(rng.randrange(256) for _ in range(rng.randrange(8)))
            cases.append({'hex': text.hex(), 'quote': rng.choice(QUOTES), 'charset': rng.choice(CHARSETS), 'double': bool(rng.randrange(2))})
        assert len(cases) == 4096
        return cases
    cases = [{'hex': text.hex()} for text in texts]
    for text in texts:
        for replacement in [None, False, 0, 1, '', 'filtered<&', [1, False], {'filter': True}]:
            cases.append({'hex': text.hex(), 'filter': replacement})
    while len(cases) < 2048:
        text = rng.choice(texts) + ''.join(rng.choices('abé😀&<>"\'\0;', k=rng.randrange(32))).encode()
        if rng.randrange(4) == 0:
            text += bytes([rng.randrange(128, 256)])
        case = {'hex': text.hex()}
        if rng.randrange(5) == 0:
            case['filter'] = rng.choice([None, False, 0, 'changed', {'value': 1}])
        cases.append(case)
    for value in [None, False, True, 0, 1, -1, 1.5, '0']:
        for mode in range(4):
            case = {'value': value}
            if mode:
                case['filter'] = [None, False, {'filtered': 1}][mode - 1]
            cases.append(case)
    return cases
