"""Offline differential suites for WpOrg\\Requests core classes, interfaces, and Session methods."""

SCRIPT = 'harness/php/requests-ext-golden.php'

OK_200 = 'HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nX-Test: yes\r\n\r\nhello world'
CREATED_201 = 'HTTP/1.1 201 Created\r\nX-Created: 1\r\n\r\ncreated'
NO_CONTENT_204 = 'HTTP/1.1 204 No Content\r\n\r\n'
REDIRECT_301 = 'HTTP/1.1 301 Moved Permanently\r\nLocation: http://example.com/final\r\n\r\n'
REDIRECT_302_REL = 'HTTP/1.1 302 Found\r\nLocation: /next/page\r\n\r\n'
REDIRECT_303 = 'HTTP/1.1 303 See Other\r\nLocation: http://example.com/after-post\r\n\r\n'
BAD_RAW = 'NOT AN HTTP RESPONSE'

PROGRAMS = {
    'WpOrg\\Requests\\Capability': [
        {'op': 'capability'},
    ],
    'WpOrg\\Requests\\Auth::register': [
        {'args': ['alice', 'secret']},
        {'args': None},
    ],
    'WpOrg\\Requests\\Proxy::register': [
        {'args': '127.0.0.1:8080'},
        {'args': ['127.0.0.1:8080', 'bob', 'pw']},
    ],
    'WpOrg\\Requests\\HookManager::register': [
        {'hook': 'requests.before_request', 'priority': 0},
        {'hook': 'requests.after_request', 'priority': 10},
        {'hook': 123, 'priority': 0},
    ],
    'WpOrg\\Requests\\HookManager::dispatch': [
        {'register': [['ev', 5], ['ev', 1]], 'dispatch': 'ev', 'params': ['a', 2]},
        {'register': [], 'dispatch': 'missing', 'params': []},
        {'register': [], 'dispatch': 42, 'params': []},
    ],
    'WpOrg\\Requests\\Auth\\Basic::curl_before_send': [
        {'args': ['alice', 'secret'], 'handle': 'curl'},
        {'args': ['', ''], 'handle': 'curl'},
        {'args': ['alice', 'secret'], 'handle': 'null'},
        {'args': ['alice', 'secret'], 'handle': 'int'},
    ],
    'WpOrg\\Requests\\Proxy\\Http::curl_before_send': [
        {'args': '127.0.0.1:8080', 'handle': 'curl'},
        {'args': ['127.0.0.1:8080', 'user', 'pass'], 'handle': 'curl'},
        {'args': '127.0.0.1:8080', 'handle': 'null'},
        {'args': '127.0.0.1:8080', 'handle': 'string'},
    ],
    'WpOrg\\Requests\\Autoload::register': [
        {'op': 'register'},
    ],
    'WpOrg\\Requests\\Autoload::load': [
        {'class': 'stdClass'},
        {'class': 'WP_Post'},
        {'class': 'Foo\\Requests\\Bar'},
        {'class': 'Requests'},
        {'class': 'REQUESTS'},
        {'class': 'WpOrg\\Requests\\Iri'},
        {'class': 'WpOrg\\Requests\\Response\\Headers'},
        {'class': 'WpOrg\\Requests\\DoesNotExist'},
        {'class': 'wporg\\requests\\iri'},
        {'class': 'Requests_Iri'},
        {'class': 'REQUESTS_RESPONSE'},
        {'class': 'Requests_Exception_HTTP_404'},
        {'class': 'Requests_Unknown_Class'},
    ],
    'WpOrg\\Requests\\Requests::__construct': [
        {'op': 'construct_check'},
    ],
    'WpOrg\\Requests\\Requests::add_transport': [
        {'transport': 'WpOrg\\Requests\\Transport\\Curl'},
        {'transport': 'Wprs_Mock_Transport'},
    ],
    'WpOrg\\Requests\\Requests::get_transport_class': [
        {'capabilities': {}},
        {'capabilities': {'ssl': True}},
        {'capabilities': {'ssl': False}},
        {'capabilities': {'unknown_cap': True}},
    ],
    'WpOrg\\Requests\\Requests::get_transport': [
        {'capabilities': {}},
        {'capabilities': {'ssl': True}},
        {'capabilities': {'unknown_cap': True}},
    ],
    'WpOrg\\Requests\\Requests::has_capabilities': [
        {'capabilities': {}},
        {'capabilities': {'ssl': True}},
        {'capabilities': {'ssl': False}},
        {'capabilities': {'unknown_cap': True}},
    ],
    'WpOrg\\Requests\\Requests::get_certificate_path': [
        {'op': 'default_suffix'},
        {'set': '/tmp/custom-ca.pem'},
        {'set': False},
    ],
    'WpOrg\\Requests\\Requests::set_certificate_path': [
        {'path': '/tmp/test-ca.pem'},
        {'path': True},
        {'path': False},
        {'path': 123},
        {'path': None},
    ],
    'WpOrg\\Requests\\Requests::get_default_options': [
        {'multirequest': False},
        {'multirequest': True},
    ],
    'WpOrg\\Requests\\Requests::set_defaults': [
        {'url': 'http://example.com/path', 'type': 'get', 'options': {}},
        {'url': 'https://example.com/api', 'type': 'post', 'options': {}},
        {'url': 'http://example.com/', 'type': 'delete', 'options': {}},
        {'url': 'http://example.com/', 'type': 'put', 'options': {'data_format': 'query'}},
        {'url': 'ftp://example.com/file', 'type': 'GET', 'options': {}},
        {'url': 'http://example.com/', 'type': 'GET', 'options': {'auth': ['u', 'p']}},
        {'url': 'http://example.com/', 'type': 'GET', 'options': {'proxy': '127.0.0.1:8080'}},
        {'url': 'http://example.com/', 'type': 'GET', 'options': {'cookies': {'sid': 'abc'}}},
        {'url': 'http://bücher.example/test', 'type': 'GET', 'options': {'idn': True}},
        {'url': 'http://example.com/test', 'type': 'GET', 'options': {'idn': False}},
    ],
    'WpOrg\\Requests\\Requests::request': [
        {'url': 'http://example.com/a', 'headers': {'X-A': '1'}, 'data': [], 'type': 'GET', 'options': {}, 'responses': [OK_200]},
        {'url': 'http://example.com/b', 'headers': {}, 'data': {'k': 'v'}, 'type': 'POST', 'options': {}, 'responses': [CREATED_201]},
        {'url': 'http://example.com/r1', 'headers': {}, 'data': [], 'type': 'GET', 'options': {}, 'responses': [REDIRECT_301, OK_200]},
        {'url': 'http://example.com/dir/page', 'headers': {}, 'data': [], 'type': 'GET', 'options': {}, 'responses': [REDIRECT_302_REL, OK_200]},
        {'url': 'http://example.com/submit', 'headers': {}, 'data': {'x': '1'}, 'type': 'POST', 'options': {}, 'responses': [REDIRECT_303, OK_200]},
        {'url': 'http://example.com/loop', 'headers': {}, 'data': [], 'type': 'GET', 'options': {'redirects': 1}, 'responses': [REDIRECT_301, REDIRECT_301, OK_200]},
        {'url': 'http://example.com/nofollow', 'headers': {}, 'data': [], 'type': 'GET', 'options': {'follow_redirects': False}, 'responses': [REDIRECT_301]},
        {'url': 'http://example.com/noblock', 'headers': {}, 'data': [], 'type': 'GET', 'options': {'blocking': False}, 'responses': [OK_200]},
        {'url': 123, 'headers': {}, 'data': [], 'type': 'GET', 'options': {}, 'responses': [OK_200]},
        {'url': 'http://example.com/', 'headers': {}, 'data': [], 'type': 99, 'options': {}, 'responses': [OK_200]},
        {'url': 'http://example.com/', 'headers': {}, 'data': [], 'type': 'GET', 'options': 'bad', 'responses': [OK_200]},
        {'url': 'ftp://example.com/', 'headers': {}, 'data': [], 'type': 'GET', 'options': {}, 'responses': [OK_200]},
    ],
    'WpOrg\\Requests\\Requests::get': [
        {'url': 'http://example.com/get', 'headers': {'Accept': 'text/plain'}, 'options': {}, 'responses': [OK_200]},
        {'url': 'http://example.com/get-redir', 'headers': {}, 'options': {}, 'responses': [REDIRECT_301, OK_200]},
    ],
    'WpOrg\\Requests\\Requests::head': [
        {'url': 'http://example.com/head', 'headers': {}, 'options': {}, 'responses': [NO_CONTENT_204]},
    ],
    'WpOrg\\Requests\\Requests::delete': [
        {'url': 'http://example.com/del', 'headers': {'X-Del': '1'}, 'options': {}, 'responses': [NO_CONTENT_204]},
    ],
    'WpOrg\\Requests\\Requests::trace': [
        {'url': 'http://example.com/trace', 'headers': {}, 'options': {}, 'responses': [OK_200]},
    ],
    'WpOrg\\Requests\\Requests::post': [
        {'url': 'http://example.com/post', 'headers': {'Content-Type': 'application/json'}, 'data': {'a': '1'}, 'options': {}, 'responses': [CREATED_201]},
    ],
    'WpOrg\\Requests\\Requests::put': [
        {'url': 'http://example.com/put', 'headers': {}, 'data': 'raw-body', 'options': {}, 'responses': [OK_200]},
    ],
    'WpOrg\\Requests\\Requests::options': [
        {'url': 'http://example.com/opt', 'headers': {}, 'data': [], 'options': {}, 'responses': [NO_CONTENT_204]},
    ],
    'WpOrg\\Requests\\Requests::patch': [
        {'url': 'http://example.com/patch', 'headers': {'If-Match': '"v1"'}, 'data': {'k': 'v'}, 'options': {}, 'responses': [OK_200]},
    ],
    'WpOrg\\Requests\\Requests::parse_multiple': [
        {'raw': OK_200, 'request': {'url': 'http://example.com/1', 'headers': {}, 'data': [], 'options': {'blocking': True, 'filename': False, 'follow_redirects': False, 'redirected': 0, 'redirects': 10}}},
        {'raw': BAD_RAW, 'request': {'url': 'http://example.com/2', 'headers': {}, 'data': [], 'options': {'blocking': True, 'filename': False, 'follow_redirects': False, 'redirected': 0, 'redirects': 10}}},
    ],
    'WpOrg\\Requests\\Requests::request_multiple': [
        {
            'requests': {
                'first': {'url': 'http://example.com/1'},
                'second': {'url': 'http://example.com/2', 'type': 'POST', 'data': {'x': 'y'}},
            },
            'options': {},
            'responses': [OK_200, CREATED_201],
        },
        {
            'requests': [
                {'url': 'http://example.com/ok'},
                {'url': 'http://example.com/bad'},
            ],
            'options': {},
            'responses': [OK_200, BAD_RAW],
        },
        {'requests': 'not-iterable', 'options': {}, 'responses': []},
        {'requests': [], 'options': 'not-array', 'responses': []},
    ],
    'WpOrg\\Requests\\Session::request': [
        {'base_url': 'http://example.com/api/', 'base_headers': {'X-Base': '1'}, 'base_data': {'b': '2'}, 'base_options': {}, 'url': 'items', 'headers': {'X-Req': '2'}, 'data': {'r': '3'}, 'type': 'POST', 'options': {}, 'responses': [CREATED_201]},
        {'base_url': None, 'base_headers': {}, 'base_data': [], 'base_options': {}, 'url': 'http://example.com/direct', 'headers': {}, 'data': [], 'type': 'GET', 'options': {}, 'responses': [OK_200]},
    ],
    'WpOrg\\Requests\\Session::get': [
        {'base_url': 'http://example.com/v1/', 'base_headers': {'X-App': 'wprs'}, 'url': 'users', 'headers': {}, 'options': {}, 'responses': [OK_200]},
    ],
    'WpOrg\\Requests\\Session::head': [
        {'base_url': 'http://example.com/v1/', 'base_headers': {}, 'url': 'ping', 'headers': {}, 'options': {}, 'responses': [NO_CONTENT_204]},
    ],
    'WpOrg\\Requests\\Session::delete': [
        {'base_url': 'http://example.com/v1/', 'base_headers': {}, 'url': 'users/1', 'headers': {}, 'options': {}, 'responses': [NO_CONTENT_204]},
    ],
    'WpOrg\\Requests\\Session::post': [
        {'base_url': 'http://example.com/v1/', 'base_headers': {}, 'url': 'users', 'headers': {'X-Id': '9'}, 'data': {'name': 'ada'}, 'options': {}, 'responses': [CREATED_201]},
    ],
    'WpOrg\\Requests\\Session::put': [
        {'base_url': 'http://example.com/v1/', 'base_headers': {}, 'url': 'users/1', 'headers': {}, 'data': {'name': 'grace'}, 'options': {}, 'responses': [OK_200]},
    ],
    'WpOrg\\Requests\\Session::patch': [
        {'base_url': 'http://example.com/v1/', 'base_headers': {}, 'url': 'users/1', 'headers': {'If-Match': '"e1"'}, 'data': {'active': '1'}, 'options': {}, 'responses': [OK_200]},
    ],
    'WpOrg\\Requests\\Session::request_multiple': [
        {
            'base_url': 'http://example.com/v1/',
            'base_headers': {'X-Sess': '1'},
            'requests': {
                'a': {'url': 'one'},
                'b': {'url': 'two', 'type': 'POST', 'data': {'k': 'v'}},
            },
            'options': {},
            'responses': [OK_200, CREATED_201],
        },
        {'base_url': 'http://example.com/', 'base_headers': {}, 'requests': 42, 'options': {}, 'responses': []},
        {'base_url': 'http://example.com/', 'base_headers': {}, 'requests': [], 'options': 42, 'responses': []},
    ],
}

SOURCES = {
    'WpOrg\\Requests\\Capability': 'wp-includes/Requests/src/Capability.php',
    'WpOrg\\Requests\\Auth::register': 'wp-includes/Requests/src/Auth.php',
    'WpOrg\\Requests\\Proxy::register': 'wp-includes/Requests/src/Proxy.php',
    'WpOrg\\Requests\\HookManager::register': 'wp-includes/Requests/src/HookManager.php',
    'WpOrg\\Requests\\HookManager::dispatch': 'wp-includes/Requests/src/HookManager.php',
    'WpOrg\\Requests\\Auth\\Basic::curl_before_send': 'wp-includes/Requests/src/Auth/Basic.php',
    'WpOrg\\Requests\\Proxy\\Http::curl_before_send': 'wp-includes/Requests/src/Proxy/Http.php',
    'WpOrg\\Requests\\Autoload::register': 'wp-includes/Requests/src/Autoload.php',
    'WpOrg\\Requests\\Autoload::load': 'wp-includes/Requests/src/Autoload.php',
    'WpOrg\\Requests\\Requests::__construct': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::add_transport': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::get_transport_class': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::get_transport': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::has_capabilities': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::get_certificate_path': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::set_certificate_path': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::get_default_options': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::set_defaults': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::request': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::get': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::head': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::delete': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::trace': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::post': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::put': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::options': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::patch': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::parse_multiple': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Requests::request_multiple': 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Session::request': 'wp-includes/Requests/src/Session.php',
    'WpOrg\\Requests\\Session::get': 'wp-includes/Requests/src/Session.php',
    'WpOrg\\Requests\\Session::head': 'wp-includes/Requests/src/Session.php',
    'WpOrg\\Requests\\Session::delete': 'wp-includes/Requests/src/Session.php',
    'WpOrg\\Requests\\Session::post': 'wp-includes/Requests/src/Session.php',
    'WpOrg\\Requests\\Session::put': 'wp-includes/Requests/src/Session.php',
    'WpOrg\\Requests\\Session::patch': 'wp-includes/Requests/src/Session.php',
    'WpOrg\\Requests\\Session::request_multiple': 'wp-includes/Requests/src/Session.php',
}

GOLDENS = {name: (SOURCES[name], len(progs)) for name, progs in PROGRAMS.items()}


def programs_for(function):
    return PROGRAMS[function]
