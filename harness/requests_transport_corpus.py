"""Offline differential suites for WpOrg\\Requests\\Transport, Curl, and Fsockopen."""

SCRIPT = 'harness/php/requests-transport-golden.php'

PROGRAMS = {
    'WpOrg\\Requests\\Transport::test': [
        {'transport': 'curl', 'capabilities': {}},
        {'transport': 'curl', 'capabilities': {'ssl': True}},
        {'transport': 'fsockopen', 'capabilities': {}},
        {'transport': 'fsockopen', 'capabilities': {'ssl': True}},
    ],
    'WpOrg\\Requests\\Transport::request': [
        {'transport': 'curl', 'url': 123, 'headers': [], 'data': [], 'options': []},
        {'transport': 'fsockopen', 'url': 123, 'headers': [], 'data': [], 'options': []},
    ],
    'WpOrg\\Requests\\Transport::request_multiple': [
        {'transport': 'curl', 'requests': [], 'options': []},
        {'transport': 'fsockopen', 'requests': [], 'options': []},
    ],
    'WpOrg\\Requests\\Transport\\Curl::__construct': [
        {'op': 'construct'},
    ],
    'WpOrg\\Requests\\Transport\\Curl::__destruct': [
        {'op': 'destruct'},
    ],
    'WpOrg\\Requests\\Transport\\Curl::test': [
        {'capabilities': {}},
        {'capabilities': {'ssl': True}},
        {'capabilities': {'ssl': False}},
    ],
    'WpOrg\\Requests\\Transport\\Curl::format_get': [
        {'url': 'http://example.com/path', 'data': {}},
        {'url': 'http://example.com/path', 'data': {'a': '1', 'b': 'hello world'}},
        {'url': 'http://example.com/path?x=0', 'data': {'a': '1', 'b': '2'}},
        {'url': 'http://example.com/path?x=0#frag', 'data': {'y': 'z'}},
        {'url': 'http://example.com/path', 'data': {'arr': ['one', 'two']}},
    ],
    'WpOrg\\Requests\\Transport\\Curl::get_expect_header': [
        {'kind': 'str', 'len': 0},
        {'kind': 'str', 'len': 100},
        {'kind': 'str', 'len': 1048575},
        {'kind': 'str', 'len': 1048576},
        {'kind': 'arr', 'sizes': [100, 200]},
        {'kind': 'arr', 'sizes': [600000, 500000]},
        {'kind': 'nested_arr', 'sizes': [500000, 548576]},
    ],
    'WpOrg\\Requests\\Transport\\Curl::stream_headers': [
        {'chunks': ['HTTP/1.1 200 OK\r\n', 'Content-Type: text/plain\r\n', '\r\n']},
        {'chunks': ['HTTP/1.1 100 Continue\r\n', '\r\n', 'HTTP/1.1 200 OK\r\n', 'X-A: 1\r\n', '\r\n']},
    ],
    'WpOrg\\Requests\\Transport\\Curl::stream_body': [
        {'chunks': ['hello ', 'world'], 'limit': False},
        {'chunks': ['hello ', 'world'], 'limit': 8},
        {'chunks': ['abcd', 'efgh', 'ijkl'], 'limit': 5},
    ],
    'WpOrg\\Requests\\Transport\\Curl::process_response': [
        {'headers': 'HTTP/1.1 200 OK\r\n\r\n', 'response': 'body-text', 'blocking': True},
        {'headers': 'HTTP/1.1 200 OK\r\n\r\n', 'response': 'ignored', 'blocking': False},
    ],
    'WpOrg\\Requests\\Transport\\Curl::setup_handle': [
        {'url': 'http://example.com/a', 'headers': {}, 'data': [], 'options': {'type': 'GET', 'data_format': 'query', 'protocol_version': 1.1, 'timeout': 10, 'connect_timeout': 10, 'useragent': 'test', 'blocking': True}},
        {'url': 'http://example.com/b', 'headers': {'X-A': '1'}, 'data': {'k': 'v'}, 'options': {'type': 'POST', 'data_format': 'body', 'protocol_version': 1.1, 'timeout': 5.5, 'connect_timeout': 2.5, 'useragent': 'test', 'blocking': True}},
        {'url': 'http://example.com/c', 'headers': {}, 'data': {'q': '1'}, 'options': {'type': 'HEAD', 'data_format': 'query', 'protocol_version': 1.0, 'timeout': 1, 'connect_timeout': 1, 'useragent': 'test', 'blocking': False}},
    ],
    'WpOrg\\Requests\\Transport\\Curl::get_subrequest_handle': [
        {'url': 'http://example.com/sub', 'headers': {}, 'data': [], 'options': {'type': 'GET', 'data_format': 'query', 'protocol_version': 1.1, 'timeout': 10, 'connect_timeout': 10, 'useragent': 'test', 'blocking': True, 'filename': False, 'max_bytes': 1024}},
    ],
    'WpOrg\\Requests\\Transport\\Curl::request': [
        {'url': 123, 'headers': [], 'data': [], 'options': []},
        {'url': 'http://example.com/', 'headers': 'bad', 'data': [], 'options': []},
        {'url': 'http://example.com/', 'headers': [], 'data': 42, 'options': []},
        {'url': 'http://example.com/', 'headers': [], 'data': [], 'options': 'bad'},
    ],
    'WpOrg\\Requests\\Transport\\Curl::request_multiple': [
        {'requests': [], 'options': []},
        {'requests': 'not-iterable', 'options': []},
        {'requests': [{'url': 'http://example.com/'}], 'options': 'not-array'},
    ],
    'WpOrg\\Requests\\Transport\\Fsockopen::test': [
        {'capabilities': {}},
        {'capabilities': {'ssl': True}},
        {'capabilities': {'ssl': False}},
    ],
    'WpOrg\\Requests\\Transport\\Fsockopen::accept_encoding': [
        {'op': 'accept_encoding'},
    ],
    'WpOrg\\Requests\\Transport\\Fsockopen::format_get': [
        {'parts': {'path': '/items'}, 'data': {}},
        {'parts': {'path': '/items'}, 'data': {'a': '1', 'b': 'two words'}},
        {'parts': {'path': '/items', 'query': 'x=1'}, 'data': {'y': '2'}},
        {'parts': {'host': 'example.com'}, 'data': {'a': '1'}},
        {'parts': {'path': '/a/b', 'query': 'only=1'}, 'data': {}},
    ],
    'WpOrg\\Requests\\Transport\\Fsockopen::connect_error_handler': [
        {'calls': [[2, 'warn msg'], [8, 'notice msg'], [16, 'ignored']]},
        {'calls': [[1, 'fatal ignored']]},
    ],
    'WpOrg\\Requests\\Transport\\Fsockopen::verify_certificate_from_context': [
        {'errors': [[2, 'SSL handshake failed']], 'host': 'example.com'},
        {'errors': [], 'host': 'example.com'},
    ],
    'WpOrg\\Requests\\Transport\\Fsockopen::request': [
        {'url': 123, 'headers': [], 'data': [], 'options': []},
        {'url': 'http://example.com/', 'headers': 'bad', 'data': [], 'options': []},
        {'url': 'http://example.com/', 'headers': [], 'data': 42, 'options': []},
        {'url': 'http://example.com/', 'headers': [], 'data': [], 'options': 'bad'},
        {'url': 'http://:80', 'headers': [], 'data': [], 'options': []},
    ],
    'WpOrg\\Requests\\Transport\\Fsockopen::request_multiple': [
        {'requests': [], 'options': []},
        {'requests': 'not-iterable', 'options': []},
        {'requests': [{'url': 'http://example.com/'}], 'options': 'not-array'},
    ],
}

SOURCES = {
    'WpOrg\\Requests\\Transport::test': 'wp-includes/Requests/src/Transport.php',
    'WpOrg\\Requests\\Transport::request': 'wp-includes/Requests/src/Transport.php',
    'WpOrg\\Requests\\Transport::request_multiple': 'wp-includes/Requests/src/Transport.php',
    'WpOrg\\Requests\\Transport\\Curl::__construct': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::__destruct': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::test': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::format_get': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::get_expect_header': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::stream_headers': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::stream_body': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::process_response': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::setup_handle': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::get_subrequest_handle': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::request': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Curl::request_multiple': 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Fsockopen::test': 'wp-includes/Requests/src/Transport/Fsockopen.php',
    'WpOrg\\Requests\\Transport\\Fsockopen::accept_encoding': 'wp-includes/Requests/src/Transport/Fsockopen.php',
    'WpOrg\\Requests\\Transport\\Fsockopen::format_get': 'wp-includes/Requests/src/Transport/Fsockopen.php',
    'WpOrg\\Requests\\Transport\\Fsockopen::connect_error_handler': 'wp-includes/Requests/src/Transport/Fsockopen.php',
    'WpOrg\\Requests\\Transport\\Fsockopen::verify_certificate_from_context': 'wp-includes/Requests/src/Transport/Fsockopen.php',
    'WpOrg\\Requests\\Transport\\Fsockopen::request': 'wp-includes/Requests/src/Transport/Fsockopen.php',
    'WpOrg\\Requests\\Transport\\Fsockopen::request_multiple': 'wp-includes/Requests/src/Transport/Fsockopen.php',
}

GOLDENS = {name: (SOURCES[name], len(progs)) for name, progs in PROGRAMS.items()}


def programs_for(function):
    return PROGRAMS[function]
