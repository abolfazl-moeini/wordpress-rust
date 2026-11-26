"""Request-environment helpers of wp-includes/load.php; results always come from the pinned PHP."""
import base64
import random

SOURCE = 'wp-includes/load.php'
SCRIPT = 'harness/php/load-env-golden.php'
COUNTS = {
    'wp_fix_server_vars': 512,
    'wp_populate_basic_auth_from_authorization_header': 256,
    'is_ssl': 128,
    'wp_is_json_request': 256,
    'wp_is_jsonp_request': 128,
    'wp_is_json_media_type': 256,
    'wp_is_xml_request': 128,
}
GOLDENS = {name: (SOURCE, count) for name, count in COUNTS.items()}

MEDIA = ['application/json', 'APPLICATION/JSON', 'application/vnd.api+json', 'application/json; charset=utf-8',
         'text/html, application/json', 'application/json+oembed', 'application/jsonx', 'xapplication/json', 'application/ld+json',
         'text/plain', '', 'application/x-www-form-urlencoded', 'application/a&b^c+json', 'application/json,text/html',
         ' application/json', 'application/!#$+json;q=1', 'text/xml', 'application/rss+xml', 'application/xml+oembed', 'text/xml+oembed',
         'application/atom+xml', 'application/rdf+xml', 'text/xml; charset=utf-8', 'application/json\n']


def _auth(rng):
    user = rng.choice(['admin', 'a:b', '', 'é', 'user'])
    pw = rng.choice(['secret', '', 'p:w', 'x' * 30])
    raw = (user + ':' + pw).encode()
    if rng.random() < 0.1:
        raw = b'nocolon'
    token = base64.b64encode(raw).decode()
    if rng.random() < 0.2:
        token = token.rstrip('=')
    return rng.choice(['Basic ', 'basic ', 'BASIC ', 'Bearer ', 'Basic  ']) + token + rng.choice(['', '', '=', '!', ' '])


def _server(rng):
    s = {}
    for name, values in [
        ('SERVER_SOFTWARE', ['Apache', 'Microsoft-IIS/10.0', 'nginx', '']),
        ('REQUEST_URI', ['/a/b?x=1', '', '/index.php', '/p?q\n']),
        ('HTTP_X_ORIGINAL_URL', ['/orig?x']), ('HTTP_X_REWRITE_URL', ['/rewrite']),
        ('PATH_INFO', ['/info', '/index.php', '']), ('ORIG_PATH_INFO', ['/orig-info']),
        ('SCRIPT_NAME', ['/index.php', '/cgi-bin/php.cgi', '/info']), ('QUERY_STRING', ['a=1&b=2', '', '0']),
        ('SCRIPT_FILENAME', ['/var/www/index.php', '/usr/bin/php.cgi']), ('PATH_TRANSLATED', ['/var/www/translated.php']),
        ('PHP_SELF', ['/index.php', '', '0']), ('HTTPS', ['on', 'ON', '1', 'off', '', 1, 0]), ('SERVER_PORT', ['443', '80', 443]),
        ('HTTP_ACCEPT', MEDIA), ('CONTENT_TYPE', MEDIA), ('PHP_AUTH_USER', ['pre']), ('PHP_AUTH_PW', ['prepw']),
    ]:
        if rng.random() < 0.4:
            s[name] = rng.choice(values)
    if rng.random() < 0.5:
        s[rng.choice(['HTTP_AUTHORIZATION', 'REDIRECT_HTTP_AUTHORIZATION'])] = _auth(rng)
    return s


def programs_for(function):
    rng = random.Random(f'load-{function}')
    out = []
    count = COUNTS[function]
    while len(out) < count:
        if function == 'wp_is_json_media_type':
            out.append({'media': rng.choice(MEDIA)})
        elif function == 'wp_is_jsonp_request':
            g = {}
            if rng.random() < 0.8:
                g['_jsonp'] = rng.choice(['cb', 'my_func', 'a.b', 'bad-name', '', 'x(1)', '$jq', 'a[0]', 5, ['x']])
            out.append({'get': g, 'enabled': rng.random() < 0.8})
        else:
            out.append({'server': _server(rng)})
    return out
