"""SimplePie sanitizer text, base64, and IRI branches."""

SOURCE = 'wp-includes/SimplePie/src/Sanitize.php'
FUNCTION = 'SimplePie\\Sanitize::sanitize'
GOLDEN_SCRIPT = 'harness/php/simplepie-sanitize-text-golden.php'
PROGRAMS = [
    {'data': {'hex': data.hex()}, 'type': kind, 'base': base}
    for data, kind, base in (
        (b'', 1, ''), (b'\x00\t text \v\x00', 1, ''),
        (b'<a href="here">& hi\'</a>', 1, ''),
        ('Café & tea'.encode(), 32, ''),
        (b'bad\xff utf8', 1, ''), (b'bad\xff utf8', 0, ''),
        (b'\t ../feed?a=1&b=2 ', 16, 'https://example.test/a/b/'),
        (b'', 16, 'https://example.test/a?b=1&c=2'),
        (b'../a', 16, ''), (b'//example.test/x', 16, 'https://host.test/'),
        (b'Q2Fmw6k=', 9, ''), (b'Q!Q=A', 9, ''),
        (b'Q====', 8, ''), (b'/9==', 9, ''), (b'000', 0, ''),
    )
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
