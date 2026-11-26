"""Inputs for the WpOrg\\Requests classes (wp-includes/Requests/src); results come from the pinned PHP classes."""
import random

SCRIPT = 'harness/php/requests-golden.php'
NS = 'WpOrg\\Requests\\'
COUNTS = {}
SOURCES = {}


def register(cls, path, methods, count):
    for method in methods:
        name = f'{NS}{cls}::{method}'
        COUNTS[name] = count
        SOURCES[name] = f'wp-includes/Requests/src/{path}'


def hx(text):
    return {'hex': (text if isinstance(text, bytes) else text.encode('utf-8', 'surrogateescape')).hex()}


def arr(pairs):
    def conv(v):
        return hx(v) if isinstance(v, (str, bytes)) else v
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def seq(items):
    return arr(list(enumerate(items)))


def obj(kind):
    return {'obj': kind}


NON_STRINGS = [None, True, False, 0, 5, -3, 1.5, seq([]), seq([hx('a')]), obj('plain'), obj('arrayaccess'), obj('traversable')]

IPV6 = ['::', '::1', '1::', '1::2', 'fe80::1', '2001:db8::ff00:42:8329', '2001:0db8:0000:0000:0000:ff00:0042:8329',
        '2001:db8:0:0:0:ff00:42:8329', '1:2:3:4:5:6:7:8', '1:2:3:4:5:6:7::', '::2:3:4:5:6:7:8', '1:2:3::5:6:7:8', '1::3:4:5:6:7:8',
        '0:0:0:0:0:0:0:0', '0:0:0:0:0:0:0:1', '1:0:0:0:0:0:0:0', '1:0:0:2:0:0:0:3', '0:0:1:0:0:0:0:3', '1:0:0:2:0:0:3:0', '0:1:0:1:0:1:0:1',
        '::ffff:192.0.2.1', '::192.0.2.1', '1:2:3:4:5:6:1.2.3.4', '1:2::5:6:1.2.3.4', '::1.2.3.4', '1.2.3.4', 'a.b', '::a.b.c.d',
        '1:2:3:4:5:6:7:8:9', '1:2:3:4:5:6:7:8::', '::1:2:3:4:5:6:7:8', '1:2:3:4:5::6:7:8', '1:2:3:4:5:6:7::8', '1:2:3:4:5:6::7:8',
        '1::2::3', ':::', '::::', '', ':', '1', 'zzzz::1', 'gggg:1:2:3:4:5:6:7', '12345::1', '12345:1:2:3:4:5:6:7', '00001:2:3:4:5:6:7:8',
        '0001:0002:0003:0004:0005:0006:0007:0008', 'ABCD:EF01:2345:6789:ABCD:EF01:2345:6789', 'AbCd::1', 'FFFF:0:0:0:0:0:0:0',
        '1:2:3:4:5:6:256.1.1.1', '1:2:3:4:5:6:01.2.3.4', '1:2:3:4:5:6:1.2.3', '1:2:3:4:5:6:1.2.3.4.5', '1:2:3:4:5:6:-1.2.3.4',
        '1:2:3:4:5:6:1.2.3.04', '1:2:3:4:5:6:1.2.3.+4', '1:2:3:4:5:6:1.2.3. 4', '1:2:3:4:5:6:1.2.3.4e0', '1:2:3:4:5:6:1.2.3.', '1:2:3:4:5:6:1.2.3.0',
        '1:2:3:4:5:6:255.255.255.255', ' 1::2', '1::2 ', '1::\n', '+1::2', '-1::2', '0x1::2', '1:2:3:4:5:6:7:0000', '1:2:3:4:5:6:7:00000',
        '0:0:0:0:0:0:0:ffff', '00:00:00:00:00:00:00:00', '1:002:3:4:5:6:7:8', '1:02:3:4:5:6:7:8', '1:a0:3:4:5:6:7:8', '1:00a:3:4:5:6:7:8',
        '::0', '0::', '0::0', '0:0::0:0', '1:0::1', '1::0:1', '0:0:1::', '::1:0:0', '1:0:0::', 'fe80:0:0:0:1:0:0:1', '1:0:0:1:0:0:0:1',
        '1:0000:0000:1:0000:0000:0000:1', '2001:db8::', '::ffff:0:0', '64:ff9b::192.0.2.33', '::ffff:1.2.3.4:5']


def mixed(rng, pool, count, non_strings=True):
    out = []
    for i in range(count):
        if non_strings and i % 9 == 4:
            out.append(rng.choice(NON_STRINGS + [obj('stringable')]))
        else:
            out.append(hx(pool[i % len(pool)]) if i < len(pool) else hx(rng.choice(pool)))
    return out


register('Ipv6', 'Ipv6.php', ['uncompress', 'compress', 'check_ipv6'], 160)
register('Utility\\InputValidator', 'Utility/InputValidator.php',
         ['is_string_or_stringable', 'is_numeric_array_key', 'is_stringable_object', 'has_array_access', 'is_iterable', 'is_curl_handle'], 48)
register('Ssl', 'Ssl.php', ['verify_reference_name', 'match_domain', 'verify_certificate'], 192)
register('Port', 'Port.php', ['get'], 48)
DICT_METHODS = ['__construct', 'offsetExists', 'offsetGet', 'offsetSet', 'offsetUnset', 'getIterator', 'getAll']
register('Utility\\CaseInsensitiveDictionary', 'Utility/CaseInsensitiveDictionary.php', DICT_METHODS, 96)
HEADERS_METHODS = ['offsetGet', 'offsetSet', 'getValues', 'flatten', 'getIterator']
register('Response\\Headers', 'Response/Headers.php', HEADERS_METHODS, 96)
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}

KEYS = ['0', '1', '-1', '-0', '12', '12\n', '\n12', ' 1', '1 ', '1.5', 'a', '', '-', '--1', '+1', '1e3', '0x1', '٣', '99999999999999999999']


REFERENCES = ['example.com', '*.example.com', '*.com', '*', '*.', 'a.*.com', 'a*.example.com', '*a.example.com', 'www.example.com', 'EXAMPLE.com',
              'example.com.', '.example.com', 'a..b', '', '0', 'a.0.b', '0.a.b', 'a b.com', 'a\tb.com', 'a\nb.com', 'a\x0bb.com', 'a\x0cb.com',
              '*.*.com', '*.a.com', '*.a.b.com', 'xn--bcher-kva.example', 'bücher.example', '127.0.0.1', '*.0.0.1', '1.2.3.4', 'a.b.c.d.e', 'localhost',
              '*.localhost', 'a-b.example.com', '0.0', '*.0', '*.0.com', 'a.', 'a.b.', '\n', ' ']
HOSTS = ['example.com', 'www.example.com', 'WWW.example.com', 'a.b.example.com', 'com', '127.0.0.1', '1.2.3.4', '4.3.2.1', '1.2.3.04', '1.2.3', '1.2.3.4.5',
         '999.1.1.1', 'localhost', '', 'example.com.', '.example.com', 'bücher.example', 'xn--bcher-kva.example', '*.example.com', 'a.0.b', '0']


def cert(altnames=None, cn=None, odd=None):
    ext = [('subjectAltName', altnames)] if altnames is not None else []
    subject = [('CN', cn)] if cn is not None else []
    pairs = []
    if ext or odd == 'empty-ext':
        pairs.append(('extensions', arr(ext)))
    if subject or odd == 'empty-subject':
        pairs.append(('subject', arr(subject)))
    return arr(pairs)


ALTNAMES = ['DNS:example.com', 'DNS:*.example.com', 'DNS: www.example.com ', 'DNS:example.com, DNS:www.example.com', 'IP Address:1.2.3.4',
            'IP Address:1.2.3.4, DNS:a.example.com', 'dns:example.com', 'DNS:', 'DNS:*', 'DNS:*.com', ' DNS:example.com', 'DNS:a.b.example.com',
            'email:x@y, DNS:*.example.com', '', '0', 'URI:http://x', 'DNS:example.com,DNS:*.b.com', 'DNS:  ,DNS:example.com']
CNS = ['example.com', '*.example.com', 'www.example.com', '', '0', '*', 'a.b.example.com', 'EXAMPLE.COM', '*.com', '1.2.3.4']
PORT_TYPES = ['http', 'HTTPS', 'acap', 'Dict', 'ftp', '', 'class', 'CLASS', 'http ', ' http', 'https\n', '80', 'self::HTTP', 'Http', 'dict', 'ACAP']


OFFSETS = ['Content-Type', 'content-type', 'CONTENT-TYPE', 'X-A', 'x-a', 'Set-Cookie', 'set-cookie', 'ÄB', 'äb', '', '5', '05', 5, 0, -1, '-1', None, ' a', 'a ']
VALUES = [hx('text/html'), hx('a'), hx(''), hx('0'), 1, 0, None, True, False, hx('b, c'), seq([hx('a'), hx('b')]), seq([]), seq([1, None, True, False])]
DATA_POOL = [arr([]), arr([('Content-Type', 'text/html'), ('X-A', 'a')]), arr([('A', 'x'), ('a', 'y'), ('B', 'z')]), arr([(5, 'five'), ('6', 'six')]),
             arr([('K', None), ('L', 0)]), arr([('M', seq([hx('p'), hx('q')]))]), arr([('', 'empty')]), arr([(0, 'zero'), (1, True)])]
BAD_DATA = [None, True, 5, 1.5, hx('str'), obj('plain')]


def off(rng):
    o = rng.choice(OFFSETS)
    return hx(o) if isinstance(o, str) else o


def dict_program(rng, function, headers):
    focus = function.split('::')[1]
    data = rng.choice(BAD_DATA) if (focus == '__construct' and rng.random() < .25) else rng.choice(DATA_POOL)
    ops = []
    kinds = ['set', 'get', 'exists', 'unset', 'getall', 'iter'] + (['values', 'flatten'] if headers else [])
    focus_op = {'offsetExists': 'exists', 'offsetGet': 'get', 'offsetSet': 'set', 'offsetUnset': 'unset', 'getIterator': 'iter',
                'getAll': 'getall', 'getValues': 'values', 'flatten': 'flatten', '__construct': 'getall'}[focus]
    for _ in range(rng.randint(2, 7)):
        kind = rng.choice(kinds)
        if kind == 'set':
            ops.append(['set', off(rng) if rng.random() < .92 else None, rng.choice(VALUES)])
        elif kind in ('get', 'exists', 'unset'):
            ops.append([kind, off(rng)])
        elif kind == 'values':
            ops.append(['values', off(rng) if rng.random() < .85 else rng.choice([True, 1.5, seq([])])])
        elif kind == 'flatten':
            ops.append(['flatten', rng.choice(VALUES)])
        else:
            ops.append([kind])
    at = rng.randint(0, len(ops))
    if focus_op == 'set':
        ops.insert(at, ['set', off(rng), rng.choice(VALUES)])
    elif focus_op in ('get', 'exists', 'unset'):
        ops.insert(at, [focus_op, off(rng)])
    elif focus_op == 'values':
        ops.insert(at, ['values', off(rng)])
    elif focus_op == 'flatten':
        ops.insert(at, ['flatten', rng.choice(VALUES)])
    else:
        ops.insert(at, [focus_op])
    return {'headers': headers, 'data': data, 'ops': ops}


def programs_for(function):
    rng = random.Random(f'requests-{function}')
    cls, method = function.rsplit('::', 1)
    cls = cls.split('\\', 2)[2]
    n = COUNTS[function]
    if cls == 'Ipv6':
        items = mixed(rng, IPV6, n)
        return [{'args': [item]} for item in items]
    if cls == 'Utility\\InputValidator':
        pool = [hx(k) for k in KEYS] + [0, 1, -7, None, True, 1.5, seq([]), arr([('a', 1)]), obj('plain'), obj('stringable'),
                                         obj('arrayaccess'), obj('traversable'), obj('curlhandle'), hx('abc')]
        return [{'args': [pool[i % len(pool)]]} for i in range(n)]
    if cls == 'Utility\\CaseInsensitiveDictionary':
        return [dict_program(rng, function, False) for _ in range(n)]
    if cls == 'Response\\Headers':
        return [dict_program(rng, function, True) for _ in range(n)]
    if cls == 'Ssl' and method == 'verify_reference_name':
        return [{'args': [hx(REFERENCES[i % len(REFERENCES)])]} if i % 11 != 3 else {'args': [rng.choice(NON_STRINGS + [obj('stringable')])]} for i in range(n)]
    if cls == 'Ssl' and method == 'match_domain':
        out = []
        for i in range(n):
            if i % 13 == 5:
                out.append({'args': [rng.choice(NON_STRINGS + [obj('stringable')]), hx(rng.choice(REFERENCES))]})
            elif i % 13 == 6:
                out.append({'args': [hx(rng.choice(HOSTS)), rng.choice(NON_STRINGS + [obj('stringable')])]})
            else:
                out.append({'args': [hx(rng.choice(HOSTS)), hx(rng.choice(REFERENCES))]})
        return out
    if cls == 'Ssl' and method == 'verify_certificate':
        out = []
        for i in range(n):
            host = hx(rng.choice(HOSTS))
            if i % 17 == 4:
                out.append({'args': [rng.choice(NON_STRINGS + [obj('stringable')]), cert(hx(rng.choice(ALTNAMES)))]})
                continue
            if i % 17 == 5:
                out.append({'args': [host, rng.choice([None, True, 5, 1.5, hx('str'), obj('plain')])]})
                continue
            alt = hx(rng.choice(ALTNAMES)) if rng.random() < .7 else None
            cn = hx(rng.choice(CNS)) if rng.random() < .7 else None
            out.append({'args': [host, cert(alt, cn, rng.choice([None, None, 'empty-ext', 'empty-subject']))]})
        return out
    if cls == 'Port':
        pool = [hx(t) for t in PORT_TYPES] + NON_STRINGS
        return [{'args': [pool[i % len(pool)]]} for i in range(n)]
    raise KeyError(function)
