"""SimplePie cache keys from built-in and injected name filters."""

SOURCE = 'wp-includes/SimplePie/src/SimplePie.php'
FUNCTION = 'SimplePie\\SimplePie::get_cache_filename'
GOLDEN_SCRIPT = 'harness/php/simplepie-cache-name-golden.php'
PROGRAMS = [
    {'api': api, 'callback': fn, 'name': {'hex': name.hex()}, 'force': force}
    for api, fn, name, force in (
        ('default', None, b'https://example.test/cafe?x=1&x=2', False),
        ('default', None, b'https://example.test/feed', True),
        ('function', None, b'', False),
        ('function', 'MD5', b'\0\xff', False),
        ('function', 'strtolower', b'A\xffBC', True),
        ('interface', 'trim', b'\t\0 a \0\v', False),
        ('interface', 'strrev', b'_\0\xff', True),
        ('interface', 'strlen', b'anything', False),
    )
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
