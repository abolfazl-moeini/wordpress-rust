"""Golden corpus for wp_xmlrpc_server::_multisite_getUsersBlogs."""

GOLDEN_SCRIPT = 'harness/php/xmlrpc-multisite-golden.php'

_BLOGS = [
    {
        'isAdmin': True,
        'url': 'https://example.com/',
        'blogid': '1',
        'blogName': 'Root Site',
        'xmlrpc': 'https://example.com/xmlrpc.php',
    },
    {
        'isAdmin': False,
        'url': 'https://sub.example.com/',
        'blogid': '2',
        'blogName': 'Sub Site',
        'xmlrpc': 'https://sub.example.com/xmlrpc.php',
    },
]

CASES = [
    {
        'domain': 'example.com',
        'site_path': '/',
        'http_host': 'example.com',
        'request_uri': '/xmlrpc.php',
        'blogs': _BLOGS,
    },
    {
        'domain': 'example.com',
        'site_path': '/',
        'http_host': 'sub.example.com',
        'request_uri': '/xmlrpc.php',
        'blogs': _BLOGS,
    },
    {
        'domain': 'example.com',
        'site_path': '/network/',
        'http_host': 'example.com',
        'request_uri': '/network/xmlrpc.php',
        'blogs': _BLOGS,
    },
    {
        'domain': 'example.com',
        'site_path': '/',
        'http_host': 'unknown.test',
        'request_uri': '/xmlrpc.php',
        'blogs': _BLOGS,
    },
    {
        'domain': 'example.com',
        'site_path': '/',
        'http_host': 'example.com',
        'request_uri': '/xmlrpc.php',
        'ixr_error': {
            'code': 403,
            'message': 'Incorrect username or password.',
        },
    },
]

GOLDENS = {
    'wp_xmlrpc_server::_multisite_getUsersBlogs': (
        'wp-includes/class-wp-xmlrpc-server.php',
        len(CASES),
    ),
}


def cases(function):
    assert function == 'wp_xmlrpc_server::_multisite_getUsersBlogs'
    return CASES
