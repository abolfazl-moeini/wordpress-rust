"""SimplePie Locator feed type checks for local files and response MIME types."""

SOURCE = 'wp-includes/SimplePie/src/Locator.php'
FUNCTION = 'SimplePie\\Locator::is_feed'
GOLDEN_SCRIPT = 'harness/php/simplepie-locator-golden.php'
PROGRAMS = [
    {'uri': 'remote', 'content_type': mime, 'body': '<html><title>Home</title></html>'}
    for mime in (
        None, 'application/rss+xml', 'application/atom+xml', 'text/rdf', 'application/rdf+xml',
        'application/x-rss+xml', 'text/xml', 'application/xml', 'application/other+xml',
        'application/json', 'application/octet-stream', 'text/html',
    )
] + [
    {'uri': 'remote', 'content_type': 'text/html', 'body': html}
    for html in ('<!-- comment --><rss/>', '<?xml version="1.0"?><feed/>', '<html/>')
] + [
    {'uri': uri, 'content_type': 'text/html', 'body': '<html/>'}
    for uri in ('file', 'directory', 'missing')
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
