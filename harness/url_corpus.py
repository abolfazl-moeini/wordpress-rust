"""Byte URL boundary inputs for the existing native oracle infrastructure."""
import random


def parser_programs():
    seeds = [b'', b'http://example.com', b'http://example.com/', b'http://u:p@example.com:80/a?b#c',
             b'http://@a', b'http://a@b@c', b'http://:p@a', b'http://a:', b'http://a:0',
             b'http://a:8x', b'http://a:+80', b'http://a: 8', b'http://a:-0', b'http://a:-1',
             b'http://a:65535', b'http://a:65536', b'http://a:000000', b'http://a:8\0x',
             b'http:', b':', b':1', b'http:80', b'http:65536', b'http:000000', b'http:8x',
             b'example.com:80/a', b'1:2', b'1:two', b'://a', b'///a', b'//', b'//a',
             b'/a:b?c#d', b'/a:80', b'/x:y', b'/?x:y', b'//[::1]:80/a[b]?c[d]#e[f]',
             b'http://[::1]', b'http://[::1]:0', b'http://[::1]:8x', b'http://[]',
             b'http://[a[b]]/p', b'http://[]:80', b'http://[::1', b'http://a:b:c',
             b'file:///a/b', b'file://localhost/a', b'file:///C:/a', b'file:///', b'file://',
             b'file:/a', b'file:C:/a', b'http:/a', b'http:///a', b'http:////a',
             b'http://a/?#', b'http://a?#', b'?', b'#', b'?#', b'foo?', b'foo#',
             b'mailto:user@example.com', b'urn:example:x', b'https://a\t:b\n@c/d\r?x\0#y\x7f',
             b'\xff://host', b'http://\xff/\xfe?\xfd#\xfc', 'https://例え.テスト/é'.encode()]
    values = [{'hex': text.hex(), 'component': component} for text in seeds
              for component in [-1, 0, 1, 2, 3, 4, 5, 6, 7, -2, 99]]
    rng = random.Random(20261116)
    while len(values) < 4096:
        text = rng.choice(seeds) + rng.choice([b'', b':', b'@', b'/', b'?', b'#'])
        text += bytes(rng.randrange(256) for _ in range(rng.randrange(16)))
        values.append({'hex': text.hex(), 'component': rng.choice([-1, -1, 0, 1, 2, 3, 4, 5, 6, 7])})
    return values


PROTOCOL_FUNCTIONS = ('_deep_replace', 'wp_kses_no_null', 'wp_kses_decode_entities',
                      'wp_kses_bad_protocol', 'wp_kses_bad_protocol_once', 'wp_kses_bad_protocol_once2')


def protocol_programs(function):
    seeds = [b'', b'0', b'http://a', b'HTTPS://a', b'javascript:alert(1)',
             b'feed:http://a', b'feed:feed:http://a', b'feed:feed:feed:http://a',
             b'feed:0', b'feed:', b'feed:javascript:a', b'http&#58//a',
             b'http&#058;//a', b'http&#x03A//a', b'http&colon;//a',
             b'http&#580//a', b'http&#x3af//a', b'/?:javascript:a',
             b'java\tscript:a', b'java\x00script:a', b'http:\x0c a \x0c',
             b'&#106;avascript:a', b'&#x68;ttp:a', b'&#38;#x68;ttp:a',
             b'&#256;&#257;&#65535;', b'&#x100;&#Xff;&#xFFFF;',
             b'\\0a\\\\000b\\c', b'%0%0dA%0D%0a', b'ababa', bytes(range(256))]
    allowed = [[], ['http', 'https', 'feed'], ['HTTP', 'Feed', 'javascript'],
               ['mailto', 'ftp'], ['', '0'], ['http', 'http', 'https']]
    values = []
    rng = random.Random(20261117)
    for i in range(512):
        text = seeds[i % len(seeds)]
        if i >= len(seeds) * 3:
            text = rng.choice(seeds) + rng.choice([b':', b'&#58;', b'&colon;', b'']) + rng.choice(seeds)
        values.append({'hex': text.hex(), 'allowed': allowed[(i // len(seeds)) % len(allowed)],
                       'count': [-1, 0, 1, 2, 3, 8][i % 6], 'remove': bool(i % 2),
                       'search': [s.hex() for s in ([b'%0d', b'%0a', b'%0D', b'%0A']
                                  if i % 2 else [b'ab', b'ba', b'', b'\\0'])]})
    return values


def escape_programs():
    seeds = [b'', b' ', b'\x00\t\n a b\r', b'\x0ca', b'%0d', b'%0%0da', b'MAILTO:a%0d%0A',
             b'example.com', b'example.com/a b?c=d&e=f', b'https;//a', b'javascript:alert(1)',
             b'HTTPS://a', b'/x?a=b&c=d', b'#anchor', b'?query', b'foo.php', b'FOO.PHPx',
             b'foo_bar.php', b'http://[::1]/a[b]?c[d]#e[f]', b'//u:p@[::1]:80/a[b]',
             b'http://a:65536/[b]', b'http://a/http://a/[b]', b'[a]', b'feed:feed:http://a',
             b'http&#58;//a', b'http://a/?x=\'&a=&copy;&unknown;', b'http://\xff/\xfe',
             b'http://a/<>"{}^`\\', b'0', b'http:', b'///[a]', b'http://@a/[]']
    protocols = [None, ['http', 'https', 'feed', 'mailto'], [], ['https'],
                 {'4': 'https', '9': 'http'}, ['HTTP'], ['javascript', 'feed'], False]
    rng = random.Random(20261118)
    values = []
    for i in range(1024):
        text = seeds[i % len(seeds)]
        if i >= 256:
            text += rng.choice([b'', b'/[x]', b'?x=&y=\'', b'%0d%0A', b':javascript:x'])
        value = {'hex': text.hex(), 'protocols': protocols[(i // len(seeds)) % len(protocols)],
                 'context': ['display', 'db', 'other'][i % 3]}
        if i % 11 == 0:
            value['filter'] = [None, False, 0, 'replaced', ['array']][(i // 11) % 5]
        values.append(value)
    return values


def generate_protocol_requests(native, root):
    import json
    import subprocess
    replacements = [None, False, True, 0, 'https', [], ['https', 'http', 'https'],
                    {'7': 'https', '9': 'https', 'foo': 'http'}, ['', None, False, 0, '0', True, 1, '1']]
    cases = []
    for value in replacements:
        for loaded_first in [False, True]:
            program = ([{'loaded': True}] if loaded_first else []) + [
                {'read': True}, {'filter': value}, {'read': True}, {'read': True},
                {'loaded': True}, {'filter': ['custom']}, {'read': True},
                {'reset': True}, {'read': True}]
            process = subprocess.run([native.PHP, str(root / 'harness/php/url-request.php'),
                                      str(root / 'reference/wordpress')], input=json.dumps(program),
                                     text=True, capture_output=True, check=True)
            if process.stderr:
                raise RuntimeError('URL request oracle diagnostics: ' + process.stderr)
            cases.append({'id': f'golden:wp_allowed_protocols:{len(cases):04}', 'input': program,
                          'expected': json.loads(process.stdout)})
    document = {'reference_version': json.loads((root / 'reference/REFERENCE_VERSION').read_text())['version'],
                'function': 'wp_allowed_protocols', 'reference': 'wp-includes/functions.php::wp_allowed_protocols'}
    (root / 'harness/golden/wp_allowed_protocols.json').write_text(
        json.dumps(document, separators=(',', ':'))[:-1] + ',\n"cases":[\n' + ',\n'.join(
            json.dumps(c, separators=(',', ':')) for c in cases) + '\n]}\n')
    return len(cases)
