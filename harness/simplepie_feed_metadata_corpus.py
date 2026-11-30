"""Language, titles, and RSS image dimensions from parsed feeds."""

SOURCE = 'wp-includes/SimplePie/src/SimplePie.php'
FUNCTION = 'SimplePie\\SimplePie::get_language'
GOLDEN_SCRIPT = 'harness/php/simplepie-feed-metadata-golden.php'
DC = 'http://purl.org/dc/elements/1.1/'
RSS = '<rss version="2.0" xmlns:dc="' + DC + '"><channel>{}</channel></rss>'
ATOM = '<feed xmlns="http://www.w3.org/2005/Atom" xml:lang="en-nz">{}</feed>'
PROGRAMS = [
    {'xml': xml, 'encoding': encoding, 'content_language': language}
    for xml, encoding, language in (
        (RSS.format('<title> Café &amp; tea </title><language> fr </language>'
                    '<image><title>Logo &amp; Text</title><url>logo.png</url></image>'),
         'ISO-8859-1', None),
        (RSS.format('<dc:title>DC</dc:title><dc:language>de</dc:language>'
                    '<image><url>logo.png</url><width>120px</width><height>48</height></image>'),
         'UTF-8', 'en'),
        (RSS.format('<image><title>Logo</title><width>0</width></image>'), '', None),
        (RSS.format(''), 'UTF-8', 'en-GB'),
        (ATOM.format('<title type="text"> A &amp; B </title>'), 'US-ASCII', 'fr'),
        (ATOM.format('<title type="other">Unescaped &amp; text</title>'), 'UTF-8', None),
        ('<feed xmlns="http://purl.org/atom/ns#" xml:lang="de"><title type="text">Atom 0.3</title></feed>',
         'UTF-8', None),
        ('<rss version="0.92"><channel><title>RSS 0.92</title><image><url>logo.png</url></image></channel></rss>',
         'UTF-8', None),
    )
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
