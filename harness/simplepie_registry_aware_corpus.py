"""Registry injection through SimplePie's constructor factory."""

SOURCE = 'wp-includes/SimplePie/src/RegistryAware.php'
FUNCTION = 'SimplePie\\RegistryAware::set_registry'
GOLDEN_SCRIPT = 'harness/php/simplepie-registry-aware-golden.php'
PROGRAMS = [
    {'type': kind, 'custom': custom}
    for kind in ('Parser', 'Sanitize', 'Item', 'Source')
    for custom in (False, True)
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
