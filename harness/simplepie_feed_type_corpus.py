"""SimplePie feed type and namespaced feed/channel/image members."""

GOLDEN_SCRIPT = 'harness/php/simplepie-feed-type-golden.php'
FUNCTION = 'SimplePie\\SimplePie::get_type'
SOURCE = 'wp-includes/SimplePie/src/SimplePie.php'
ATOM_03 = 'http://purl.org/atom/ns#'
ATOM_10 = 'http://www.w3.org/2005/Atom'
RSS_090 = 'http://my.netscape.com/rdf/simple/0.9/'
RSS_10 = 'http://purl.org/rss/1.0/'
RDF = 'http://www.w3.org/1999/02/22-rdf-syntax-ns#'


def rss(version, extras=''):
    return (f'<rss{version}><channel><title>Café &amp; tea</title>'
            '<image><title>Logo</title></image><item><title>First</title></item>'
            f'{extras}</channel></rss>')


DOCUMENTS = [
    (ns, f'<feed xmlns="{ns}"><title>Atom</title><entry><title>Item</title></entry></feed>')
    for ns in (ATOM_03, ATOM_10)
] + [
    (ns, f'<rdf:RDF xmlns:rdf="{RDF}" xmlns="{ns}">'
         '<channel><title>RDF feed</title></channel><item><title>Item</title></item>'
         '<image><title>Image</title></image></rdf:RDF>')
    for ns in (RSS_090, RSS_10)
] + [
    ('', rss(attribute)) for attribute in (
        '', ' version="0.91"', ' version="0.92"', ' version="0.93"',
        ' version="0.94"', ' version="2.0"', ' version=" 02.0 "',
        ' version="unexpected"',
    )
] + [
    ('', rss(' version="0.91"', f'<skipHours><hour>{hour}</hour></skipHours>'))
    for hour in ('0', '24', '12')
] + [
    ('', '<root><title>Plain XML</title></root>'),
    ('', f'<rdf:RDF xmlns:rdf="{RDF}"/>'),
    ('', f'<rdf:RDF xmlns:rdf="{RDF}"><item xmlns="{RSS_090}"/>'
         f'<item xmlns="{RSS_10}"/></rdf:RDF>'),
]
PROGRAMS = [{'namespace': ns, 'xml': xml} for ns, xml in DOCUMENTS]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
