"""SimplePie IRI state before and after an explicit destructor call."""

GOLDEN_SCRIPT = 'harness/php/simplepie-iri-lifecycle-golden.php'
FUNCTION = 'SimplePie\\IRI::__destruct'
PROGRAMS = [
    {'iri': iri} for iri in (
        None,
        'HTTP://user@example.org:80/a/../b?query#fragment',
        'https://example.org',
        'https://例え.test/é',
        '../feed.xml?',
        'file:///tmp/feed.xml',
        '//[2001:db8::1]:8080/items',
    )
]
GOLDENS = {FUNCTION: ('wp-includes/SimplePie/src/IRI.php', len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
