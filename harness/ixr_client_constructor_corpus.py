"""Golden cases for IXR client construction and legacy reinitialization."""

GOLDEN_SCRIPT = 'harness/php/ixr-client-constructor-golden.php'

CLIENT = 'IXR_Client::IXR_Client'
MULTICALL = 'IXR_ClientMulticall::IXR_ClientMulticall'
HTTP_CLIENT = 'WP_HTTP_IXR_Client::__construct'

PROGRAMS = [
    {'server': 'http://example.test:8123?count=2', 'path': False, 'port': 90, 'timeout': 3},
    {'server': 'example.test', 'path': '/rpc', 'port': 8080, 'timeout': False},
    {'server': '//example.test/path?0', 'path': '0', 'port': 78, 'timeout': 12},
]
GOLDENS = {
    CLIENT: ('wp-includes/IXR/class-IXR-client.php', len(PROGRAMS)),
    MULTICALL: ('wp-includes/IXR/class-IXR-clientmulticall.php', len(PROGRAMS)),
    HTTP_CLIENT: ('wp-includes/class-wp-http-ixr-client.php', len(PROGRAMS)),
}


def programs_for(function):
    assert function in GOLDENS
    return PROGRAMS
