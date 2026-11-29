"""Raw-data SimplePie initialization as run with pinned WordPress PHP."""

from simplepie_feed_type_corpus import DOCUMENTS, rss

GOLDEN_SCRIPT = 'harness/php/simplepie-raw-feed-golden.php'
FUNCTION = 'SimplePie\\SimplePie::init'
SOURCE = 'wp-includes/SimplePie/src/SimplePie.php'
DECLARATION = '<?xml version="1.0" encoding="{}"?>'
RSS = rss(' version="2.0"')

PROGRAMS = [
    {'xml': xml.encode().hex(), 'override': False} for _, xml in DOCUMENTS
] + [
    {'xml': ((DECLARATION.format(label) if label else '') + RSS).encode(codec).hex(),
     'override': override}
    for codec, label, override in (
        ('utf-8-sig', '', False),
        ('utf-16', 'UTF-16', False),
        ('utf-32', 'UTF-32', False),
        ('utf-32-be', 'UTF-32BE', False),
        ('latin-1', 'ISO-8859-1', False),
        ('latin-1', '', 'windows-1252'),
        ('latin-1', 'ISO-8859-1', 'unknown-charset'),
        ('utf-8', 'UTF-8', 'bogus'),
    )
] + [
    {'xml': data.hex() if data is not None else None, 'override': False}
    for data in (None, b'', b'0', b'<rss><channel></rss>', b'<rss><channel><title>Open', b'<rss><channel><title>a\xffb</title></channel></rss>')
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
