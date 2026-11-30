"""SimplePie legacy cache interface, including saving a feed object."""

SOURCE = 'wp-includes/SimplePie/src/Cache/Base.php'
FUNCTION = 'SimplePie\\Cache\\Base::save'
GOLDEN_SCRIPT = 'harness/php/simplepie-cache-base-golden.php'
PROGRAMS = [
    {'type': cache_type, 'feed': feed, 'title': title}
    for cache_type in ('spc', 'spi')
    for feed, title in ((True, 'Café'), (True, ''), (False, 'Plain text'))
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
