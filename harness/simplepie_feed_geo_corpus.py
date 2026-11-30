"""Feed geometry from W3C Basic Geo and GeoRSS in pinned SimplePie."""

SOURCE = 'wp-includes/SimplePie/src/SimplePie.php'
FUNCTION = 'SimplePie\\SimplePie::get_latitude'
GOLDEN_SCRIPT = 'harness/php/simplepie-feed-geo-golden.php'
DECL = 'xmlns:geo="http://www.w3.org/2003/01/geo/wgs84_pos#" xmlns:georss="http://www.georss.org/georss"'
PROGRAMS = [
    {'xml': f'<rss version="2.0" {DECL}><channel>{geo}</channel></rss>'}
    for geo in (
        '',
        '<geo:lat>-32.4</geo:lat><geo:long>115.9</geo:long>',
        '<geo:lon>1.25</geo:lon><geo:long>2.5</geo:long>',
        '<georss:point>-2.5 3.5</georss:point>',
        '<geo:lat>2.1junk</geo:lat><georss:point>-2.5 3.5</georss:point>',
        '<geo:lat>no</geo:lat><geo:lon>0</geo:lon>',
        '<georss:point> \t-2.5 3.5\n</georss:point>',
        '<georss:point>-2 3</georss:point>',
        '<georss:point>-2.5  3.5</georss:point>',
        '<georss:point>\u00a0-2.5 3.5\u00a0</georss:point>',
    )
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
