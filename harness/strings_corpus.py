"""Inputs for the formatting.php string helpers; results come from pinned PHP."""
import random

SOURCE = 'wp-includes/formatting.php'
COUNTS = {
    'trailingslashit': 256, 'untrailingslashit': 256, 'backslashit': 256, 'zeroise': 256,
    'sanitize_hex_color': 256, 'sanitize_hex_color_no_hash': 256, 'maybe_hash_hex_color': 256,
    'tag_escape': 256, 'sanitize_mime_type': 256, 'sanitize_locale_name': 256, 'seems_utf8': 512,
    'wp_basename': 512, 'url_shorten': 256, 'convert_invalid_entities': 256,
    'remove_accents': 768, 'utf8_uri_encode': 512,
    'wp_kses_hair_parse': 512, 'wp_kses_attr_parse': 512, 'wp_kses_one_attr': 768, 'wp_kses_uri_attributes': 6,
}
KSES = {'wp_kses_hair_parse', 'wp_kses_attr_parse', 'wp_kses_one_attr', 'wp_kses_uri_attributes'}
FUNCTIONS = {name: ('wp-includes/kses.php' if name in KSES else SOURCE, count) for name, count in COUNTS.items()}

PATH = ['/', '\\', '//', '\\/', 'a', 'dir', 'file.jpg', '.', '..', ' ', '+', '%2F', '%5C', '%20', 'é', '日本',
        '\n', '\0', 'x.php', '.jpg', '?q=1', '#f', 'C:', '~']
LETTERS = ['a', 'Z', '0', '7', '9', '.', ' ', '\\', '\n', '\t', '\x01', '\x7f', 'é', '"', "'", '$', '{', 'n', 'x']
HEX = ['#', '##', 'fff', 'FFF', 'abc', 'a1B2c3', '0', '000', 'ffff', 'g', 'G', ' ', '\n', '\r', '-', '12', '3',
       'abcdef', 'ABCDEF0', 'é']
TAGS = ['div', 'DiV', 'h1', 'my-el', 'x:y', '_', '<', '>', ' ', 'é', '\0', 'script', '/', '"', 'A', '9', '-', ':']
MIME = ['image/jpeg', 'TEXT/HTML', '; charset=utf-8', 'application/vnd.ms-excel', '+xml', '*', '/', '.', ' ',
        'é', '"', '<', '\n', 'x-', '%', '_', '=', ',']
LOCALE = ['en_US', 'de-DE', 'pt_BR', '.formal', '../', 'x', ' ', 'é', '\0', '@', 'ja', '_', '-', '%2F', 'ZH']
URL = ['https://', 'http://', 'www.', 'example.com', '/', '\\', 'path', '?q=1', '#x', 'HTTPS://', 'ftp://',
       'wwww.', 'a', 'é', ' ', 'http:/', 'httpS://']
ENTITY = ['&#128;', '&#129;', '&#130;', '&#141;', '&#150;', '&#159;', '&#160;', '&#127;', '&#1', '&#12', '&#100;',
          '&#1500;', '&#13;', '&#140;', '&#15', 'x', ' ', '&', ';', '#', '&#x80;', '&#0128;']

ACCENTS = ['a', 'Z', ' ', '-', 'l', 'l·l', '·', 'é', 'e\u0301', 'A\u030a', 'o\u0308', 'Ä', 'ä', 'Ö', 'ö', 'Ü', 'ü',
           'ß', 'ẞ', 'Æ', 'æ', 'Ø', 'ø', 'Å', 'å', 'Đ', 'đ', 'Ł', 'ŉ', 'ſ', 'Ǎ', 'ǜ', 'Ə', 'ș', 'Ț', 'ạ', 'Ỹ', 'ự',
           '€', '£', '¥', '©', 'ª', 'º', 'Þ', 'ð', 'Œ', 'ĳ', 'ﬁ', 'Ω', 'Я', '日', '😀', '\u0301', 'ǅ', 'Ĳ']
LATIN1 = [b'\x80', b'\x83', b'\x8a', b'\x8c', b'\x9c', b'\x9f', b'\xa2', b'\xb5', b'\xc0', b'\xc6', b'\xc7',
          b'\xd0', b'\xd7', b'\xdf', b'\xe9', b'\xf0', b'\xf7', b'\xfe', b'\xff', b'\xa0', b'a', b' ', b'\xed\xa0\x80']
LOCALES = ['en_US', 'de_DE', 'de_CH_informal', 'de', 'deu', 'da_DK', 'da', 'ca', 'ca_ES', 'sr_RS', 'bs_BA', 'fr_FR',
           'd', 'DE_de']
URI = [b'a', b'Z', b'0', b' ', b'-', b'_', b'.', b'~', b'%', b'/', b'?', b'&', b'+', b'"', b'\x7f', b'\x00',
       'é'.encode(), '€'.encode(), '😀'.encode(), '日'.encode(), b'\x80', b'\xbf', b'\xc3', b'\xe2\x82', b'\xf0\x9f',
       b'\xff', b'\xf8']
ATTR = ['a', 'href', 'HREF', 'src', 'title', 'class', 'style', 'data-x', 'data-', 'data-wp-bind--value', 'id', 'x:y',
        '_n', '9', '-a', 'on', 'onclick', 'width', 'alt', 'target', 'rel', 'dir', 'lang', '[[x]]', '[x]', '[', ']',
        '=', ' = ', ' ', '  ', '\t', '\n', '"', "'", '"v"', "'v'", '"a b"', 'v', 'javascript:x', '"http://e.com/"',
        '"javascript:alert(1)"', '<', '>', '&', '&amp;', '/', '\0', 'é', '"color:red"', '"rtl"', '"_blank"', '"100"',
        '"[x]"', '0']
ELEMENTS = ['a', 'A', 'img', 'div', 'span', 'p', 'abbr', 'script', 'foo', 'input', 'td', 'ol', '', 'object']
URIS = [None, None, [], ['href'], ['href', 'title', 'data-x'], {'k': 'src'}]

NAMES = ['href', 'Title', 'data-x', 'x:y', '_n', 'a.b', '[[x]]', '[x]', '[[x y]]', '[x', '9a', '-a', 'é', 'checked']
VALUES = ['"v"', "'v'", 'v', '""', "''", '"a b"', "'a\"b'", '"a\'b"', 'v"', "v'", '"', '[x]', '"\n"', 'a=b', '=',
          '"<b>"', 'é']


def hair(rng):
    """Mostly well-formed attribute strings, with an occasional malformed piece."""
    names = NAMES if rng.random() < .3 else NAMES[:9] + NAMES[13:]
    values = VALUES if rng.random() < .3 else ['"v"', "'v'", 'v', '""', "''", '"a b"', "'a\"b'", '"a\'b"',
                                                '"\n"', 'a=b', '"<b>"', 'é', '[x]']
    out = rng.choice(['', '', '', '', ' ', '\n'])
    for _ in range(rng.randrange(0, 5)):
        out += rng.choice(names)
        if rng.random() < .7:
            out += rng.choice(['=', ' =', '= ', ' = ', '=\t']) + rng.choice(values)
        out += rng.choice([' ', ' ', '', '\n', '  ', '\t'] if rng.random() < .2 else [' ', '\n', '  ', '\t'])
    return out.encode()


def pieces(rng, items, most):
    return ''.join(rng.choice(items) for _ in range(rng.randrange(0, most))).encode()


def utf8_bytes(rng):
    out = bytearray()
    for _ in range(rng.randrange(0, 8)):
        kind = rng.random()
        if kind < .3:
            out += rng.choice(['a', 'é', '€', '😀', '日']).encode()
        elif kind < .5:
            out.append(rng.choice([0x80, 0xbf, 0xc0, 0xc3, 0xe2, 0xed, 0xf0, 0xf4, 0xf8, 0xfc, 0xfd, 0xfe, 0xff]))
        else:
            lead = rng.choice([0xc2, 0xe0, 0xf0, 0xf8, 0xfc])
            width = {0xc2: 1, 0xe0: 2, 0xf0: 3, 0xf8: 4, 0xfc: 5}[lead]
            out.append(lead)
            out += bytes(rng.choice([0x80, 0xbf, 0x41]) for _ in range(rng.randrange(0, width + 1)))
    return bytes(out)


def programs(function):
    rng = random.Random(20261122 + list(COUNTS).index(function))
    out = []
    for _ in range(COUNTS[function]):
        if function in ('trailingslashit', 'untrailingslashit'):
            item = {'hex': pieces(rng, PATH, 6).hex()}
        elif function == 'backslashit':
            item = {'hex': pieces(rng, LETTERS, 8).hex()}
        elif function == 'zeroise':
            number = rng.choice([rng.randrange(-1000, 100000), pieces(rng, LETTERS + ['5', '-'], 5).hex()])
            item = {'number': number, 'threshold': rng.choice([-4, -1, 0, 1, 2, 3, 4, 6, 10])}
        elif function.endswith('hex_color') or function == 'sanitize_hex_color_no_hash':
            item = {'hex': pieces(rng, HEX, 4).hex()}
        elif function == 'seems_utf8':
            item = {'hex': utf8_bytes(rng).hex()}
        elif function == 'wp_basename':
            path = pieces(rng, PATH, 7)
            suffix = rng.choice([b'', b'.jpg', b'.php', b'g', b'%2F', b' x', path[-3:], path])
            item = {'hex': path.hex(), 'suffix': suffix.hex()}
        elif function == 'url_shorten':
            item = {'hex': pieces(rng, URL, 9).hex(), 'length': rng.choice([None, 0, 1, 2, 3, 4, 10, 20, 35])}
        elif function == 'convert_invalid_entities':
            item = {'hex': pieces(rng, ENTITY, 8).hex()}
        elif function == 'remove_accents':
            if rng.random() < .2:
                text = b''.join(rng.choice(LATIN1) for _ in range(rng.randrange(0, 8)))
            else:
                text = pieces(rng, ACCENTS, 9)
            item = {'hex': text.hex(), 'locale': rng.choice(LOCALES)}
        elif function == 'utf8_uri_encode':
            text = b''.join(rng.choice(URI) for _ in range(rng.randrange(0, 9)))
            item = {'hex': text.hex(), 'length': rng.choice([0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 9, 12, -1]),
                    'ascii': rng.random() < .4}
        elif function == 'wp_kses_hair_parse':
            item = {'hex': (pieces(rng, ATTR, 10) if rng.random() < .3 else hair(rng)).hex()}
        elif function == 'wp_kses_attr_parse':
            front = rng.choice(['<'] * 6 + ['< ', '<\n', '', '</', '< / ', '<x', ' <'])
            name = rng.choice(['a', 'img', 'DIV', 'h1', 'a', 'img', 'my-el', '', '9', 'br '])
            back = rng.choice(['>'] * 6 + ['', '/>', ' />', ' / >', '>x', '>\n', '/', ' /'])
            attrs = pieces(rng, ATTR, 8) if rng.random() < .15 else hair(rng)
            item = {'hex': (front.encode() + name.encode() + rng.choice([b' ', b' ', b'']) + attrs + back.encode()).hex()}
        elif function == 'wp_kses_one_attr':
            if rng.random() < .6:
                name = rng.choice(['href', 'HREF', 'src', 'title', 'class', 'data-x', 'data-a_b', 'data-X', 'id',
                                   'onclick', 'width', 'target', 'dir', 'alt', 'rel', 'cite', 'x', '[x]', 'data-wp-bind--x'])
                value = rng.choice(['"v"', "'v'", 'v', '""', '"', "'a", '"javascript:alert(1)"', 'javascript:x',
                                    '"http://e.com/?a=1&b=2"', '"<b>"', '"a\'b"', '"rtl"', '"ltr"', '"x"', '"100"',
                                    '"é"', '"&amp;"', "'&quot;'", '"mailto:a@b"', '"#top"', '"\0x"', '"[y]"'])
                text = (rng.choice(['', ' ', '\n ', '\t']) + name + rng.choice(['=', ' = ', '=\n', '']) + value
                        + rng.choice(['', ' ', '\n', '  ']))
                text = text.encode()
            else:
                text = pieces(rng, ATTR, 6)
            element = rng.choice(ELEMENTS if rng.random() < .4 else ['a', 'A', 'img', 'blockquote', 'div'])
            item = {'hex': text.hex(), 'element': element.encode().hex()}
        elif function == 'wp_kses_uri_attributes':
            item = {} if (uris := URIS[len(out)]) is None else {'uris': uris}
        else:
            words = {'tag_escape': TAGS, 'sanitize_mime_type': MIME, 'sanitize_locale_name': LOCALE}[function]
            item = {'hex': pieces(rng, words, 6).hex(),
                    'filter': rng.choice([None, None, None, '', 'filtered'.encode().hex()])}
        out.append(item)
    return out
