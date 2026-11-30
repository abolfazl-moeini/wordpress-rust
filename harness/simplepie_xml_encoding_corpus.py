"""SimplePie XML encoding detection around BOMs and declarations."""

GOLDEN_SCRIPT = 'harness/php/simplepie-xml-encoding-golden.php'
FUNCTION = 'SimplePie\\Misc::xml_encoding'

DECLARATION = '<?xml version="1.0" encoding="ISO-8859-1"?><rss/>'
PROGRAMS = [
    {'xml': xml.hex()} for xml in (
        b'', b'<rss/>', b' <!-- hi --> <?xml version="1.0"?>',
        b'<?xml version="1.0"?>', b'<?xml version="bogus" encoding="UTF-16"?>',
        b'<?xml version="1.0" encoding="ISO-8859-1"',
        DECLARATION.encode(),
        b'\xef\xbb\xbf' + DECLARATION.encode(),
        *[DECLARATION.encode(codec) for codec in (
            'utf-16', 'utf-32', 'utf-16-be', 'utf-16-le', 'utf-32-be', 'utf-32-le',
        )],
        b'\xfe\xff' + DECLARATION.encode('utf-16-be'),
        b'\0\0\xfe\xff' + DECLARATION.encode('utf-32-be'),
        '<?xml'.encode('utf-16-le'),
        '<?xml?>'.encode('utf-32-be'),
    )
]
GOLDENS = {FUNCTION: ('wp-includes/SimplePie/src/Misc.php', len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
