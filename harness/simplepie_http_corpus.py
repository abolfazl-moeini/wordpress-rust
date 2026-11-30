"""Feed HTTP fetch, cache hit, conditional refresh and status errors."""

SOURCE = 'wp-includes/SimplePie/src/SimplePie.php'
FUNCTION = 'SimplePie\\SimplePie::fetch_data'
GOLDEN_SCRIPT = 'harness/php/simplepie-http-golden.php'
PROGRAMS = [
    {'path': '/rss', 'steps': [[0, 1], [30, 1], [61, 1], [80, 1]], 'cache': True},
    {'path': '/rss', 'steps': [[0, 1], [30, 2]], 'cache': True},
    {'path': '/refresh', 'steps': [[0, 1], [61, 1], [80, 1]], 'cache': True},
    {'path': '/rss', 'steps': [[0, 1], [30, 1]], 'cache': False},
    {'path': '/latin', 'steps': [[0, 1], [30, 1]], 'cache': True},
    {'path': '/redirect', 'steps': [[0, 1]], 'cache': True},
    {'path': '/missing', 'steps': [[0, 1]], 'cache': True},
    {'path': '/partial', 'steps': [[0, 1]], 'cache': True},
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
