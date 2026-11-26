"""Inputs for php-ai-client Providers\\Http: HeadersCollection, RequestOptions, Request, Response,
ApiKeyRequestAuthentication, the HTTP exceptions and the Util classes. Results come from the pinned PHP."""

AI_NS = 'WordPress\\AiClient\\'
HTTP_NS = AI_NS + 'Providers\\Http\\'
METHOD_ENUM = HTTP_NS + 'Enums\\HttpMethodEnum'
SRC = 'wp-includes/php-ai-client/src/Providers/Http/'


def hx(text):
    return {'hex': (text if isinstance(text, bytes) else text.encode('utf-8', 'surrogateescape')).hex()}


def arr(pairs):
    def conv(v):
        return hx(v) if isinstance(v, (str, bytes)) else v
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def seq(items):
    return arr(list(enumerate(items)))


# class -> (relative source path, methods)
CLASSES = {
    HTTP_NS + 'Collections\\HeadersCollection': ('Collections/HeadersCollection.php', [
        '__construct', 'get', 'getAll', 'getAsString', 'has', 'set', 'withHeader']),
    HTTP_NS + 'DTO\\RequestOptions': ('DTO/RequestOptions.php', [
        'setTimeout', 'setConnectTimeout', 'setMaxRedirects', 'getTimeout', 'getConnectTimeout',
        'allowsRedirects', 'getMaxRedirects', 'toArray', 'fromArray', 'getJsonSchema', 'validateTimeout']),
    HTTP_NS + 'DTO\\Request': ('DTO/Request.php', [
        '__construct', '__clone', 'getMethod', 'getUri', 'getHeaders', 'getHeader', 'getHeaderAsString',
        'hasHeader', 'getBody', 'getContentType', 'withHeader', 'withData', 'getData', 'getOptions',
        'withOptions', 'getJsonSchema', 'toArray', 'fromArray', 'fromPsrRequest']),
    HTTP_NS + 'DTO\\Response': ('DTO/Response.php', [
        '__construct', '__clone', 'getStatusCode', 'getHeaders', 'getHeader', 'getHeaderAsString',
        'getBody', 'hasHeader', 'isSuccessful', 'getData', 'getJsonSchema', 'toArray', 'fromArray']),
    HTTP_NS + 'DTO\\ApiKeyRequestAuthentication': ('DTO/ApiKeyRequestAuthentication.php', [
        '__construct', 'authenticateRequest', 'getApiKey', 'toArray', 'fromArray', 'getJsonSchema']),
    HTTP_NS + 'Exception\\ClientException': ('Exception/ClientException.php', [
        'getRequest', 'fromClientErrorResponse']),
    HTTP_NS + 'Exception\\NetworkException': ('Exception/NetworkException.php', [
        'getRequest', 'fromPsr18NetworkException']),
    HTTP_NS + 'Exception\\RedirectException': ('Exception/RedirectException.php', ['fromRedirectResponse']),
    HTTP_NS + 'Exception\\ResponseException': ('Exception/ResponseException.php', [
        'fromMissingData', 'fromInvalidData']),
    HTTP_NS + 'Exception\\ServerException': ('Exception/ServerException.php', ['fromServerErrorResponse']),
    HTTP_NS + 'Util\\ErrorMessageExtractor': ('Util/ErrorMessageExtractor.php', ['extractFromResponseData']),
    HTTP_NS + 'Util\\ResponseUtil': ('Util/ResponseUtil.php', ['throwIfNotSuccessful']),
}

SHORT = {full: full.rsplit('\\', 1)[1] for full in CLASSES}


def program(rng, full_cls, method):
    return GENERATORS[SHORT[full_cls]](rng, method)


# ---- shared value generators -------------------------------------------------

NAMES = ['Content-Type', 'content-type', 'CONTENT-TYPE', 'Accept', 'X-Test', 'Authorization', 'x-api-key',
         'Location', 'location', 'X-Multi', '123', '', 'a b', 'X-Ünï']


def hv(rng):
    return rng.choice([
        hx('application/json'), hx('a, b ,c'), hx(''), hx(' x '), hx('text/html; charset=utf-8'),
        hx('Bearer abc'), hx('https://example.com/next'), hx(',,'),
        seq([hx('a'), hx('b')]), seq([hx('x, y')]), seq([]), arr([('k', hx('v')), ('j', hx('w'))]),
        seq([5, hx('z')]), seq([None]),
        5, None, True, 1.5, hx('\x00x\t'),
    ])


def headers(rng, bad=0.08):
    if rng.random() < bad:
        return rng.choice([hx('not-array'), None, 5, True])
    pairs = []
    for _ in range(rng.randint(0, 4)):
        name = rng.choice(NAMES)
        pairs.append((name if rng.random() < .85 else int(rng.randint(0, 3)), hv(rng)))
    return arr(pairs)


def clean_headers(rng):
    pairs = []
    for _ in range(rng.randint(0, 4)):
        pairs.append((rng.choice(NAMES[:10]), rng.choice([
            hx('application/json'), hx('a, b ,c'), hx(' x '), hx('text/html'), seq([hx('a'), hx('b')]),
            hx('Bearer abc'), hx('https://example.com/next'), seq([hx('https://a/'), hx('b')]), seq([])])))
    return arr(pairs)


def hname(rng):
    return rng.choice(NAMES + ['Content-type', 'ACCEPT', 'authorization', 5, None, True, hx('Accept')])


def enum(value):
    return {'ai_enum': [METHOD_ENUM, hx(value)]}


METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS', 'TRACE']


def uri(rng):
    return rng.choice([
        hx('https://example.com/v1/models'), hx('https://example.com/a?b=1'), hx('http://x'), hx('0'), hx(''),
        hx('/relative'), hx('https://example.com/ü'), 5, None, True,
    ])


def payload(rng):
    return rng.choice([
        arr([('a', 1), ('b', hx('two')), ('c', arr([('d', 3.5), ('e', None), ('f', True)]))]),
        arr([('model', hx('gpt')), ('messages', seq([arr([('role', hx('user')), ('content', hx('hi / there'))])]))]),
        arr([('q', hx('x y&z=1')), ('list', seq([1, 2, 3])), ('flag', False)]),
        seq([hx('a'), hx('b')]), seq([]), arr([]),
        arr([('f', 0.1), ('g', 1e25), ('h', -2.5e-7), ('i', 123456789.125)]),
        arr([('u', hx('é€😀')), ('ctl', hx('\x01\x1f"\\/'))]),
        arr([('bad', hx(b'\xff\xfe'))]),
        arr([(0, hx('x')), (5, hx('y'))]),
        arr([('n', None)]),
        hx('raw body'), hx(''), hx('0'), 12, None, True, 1.5,
    ])


ARRAY_PAYLOADS = [
    arr([('a', 1), ('b', hx('two')), ('c', arr([('d', 3.5), ('e', None), ('f', True)]))]),
    arr([('model', hx('gpt')), ('messages', seq([arr([('role', hx('user')), ('content', hx('hi / there'))])]))]),
    arr([('q', hx('x y&z=1')), ('list', seq([1, 2, 3])), ('flag', False)]),
    seq([hx('a'), hx('b')]), seq([]), arr([]),
    arr([('f', 0.1), ('g', 1e25), ('h', -2.5e-7), ('i', 123456789.125), ('j', 1e-5), ('k', 1e17), ('l', 12345678901234567890)]),
    arr([('u', hx('é€😀')), ('ctl', hx('\x01\x1f"\\/\x7f'))]),
    arr([('bad', hx(b'\xff\xfe'))]), arr([(hx(b'\xff'), 1)]),
    arr([(0, hx('x')), (5, hx('y'))]), arr([('n', None)]), arr([('o', arr([('p', seq([arr([]), seq([])]))]))]),
    arr([('s', hx('a+b c%d')), ('t', hx('é'))]),
]


def options_obj(rng):
    return rng.choice([None, {'ref': 'o'}])


def request_ops(rng, name='r'):
    """Ops creating options 'o' (sometimes) and request `name`; returns (ops, ctor_ok_hint)."""
    ops = []
    if rng.random() < .35:
        ops.append(['new', 'o', 'RequestOptions'])
        for m, a in (('setTimeout', rng.choice([1.5, 30, None])), ('setMaxRedirects', rng.choice([0, 3, None]))):
            if rng.random() < .7:
                ops.append(['call', 'o', m, a])
        opts = {'ref': 'o'}
    else:
        opts = None
    mode = rng.random()
    if mode < .3:  # JSON body path
        ctor = [enum(rng.choice(['POST', 'PUT', 'PATCH', 'GET'])), hx('https://example.com/v1/x'),
                arr([('Content-Type', rng.choice([hx('application/json'), hx('Application/JSON; charset=utf-8'),
                                                  seq([hx('application/json'), hx('x')]), hx('text/plain')]))]),
                rng.choice(ARRAY_PAYLOADS)]
        if opts is not None:
            ctor.append(opts)
    elif mode < .65:  # valid, plain
        ctor = [enum(rng.choice(METHODS)), rng.choice([hx('https://example.com/v1/x'), hx('https://example.com/a?b=1'), hx('/rel')]),
                clean_headers(rng), rng.choice(ARRAY_PAYLOADS + [hx('raw'), hx(''), None])]
        if opts is not None or rng.random() < .3:
            ctor.append(opts)
    else:  # wild
        method = enum(rng.choice(METHODS)) if rng.random() < .93 else rng.choice([hx('GET'), None, 5])
        hdrs = headers(rng, bad=.04) if rng.random() < .5 else clean_headers(rng)
        ctor = [method, uri(rng) if rng.random() < .3 else hx('https://example.com/v1/x')]
        k = rng.random()
        if k < .85:
            ctor.append(hdrs)
            if k < .75:
                ctor.append(payload(rng))
                if opts is not None or k < .5:
                    ctor.append(opts)
    ops.append(['new', name, 'Request'] + ctor)
    return ops


def response_ctor(rng):
    status = rng.choice([200, 200, 201, 204, 301, 302, 400, 401, 404, 429, 500, 503, 99, 600, 0, -1, 299, 399,
                         hx('200'), 200.0, True, None, hx('abc')])
    body = rng.choice([
        None, hx(''), hx('{"error":{"message":"bad key"}}'), hx('{"error":"plain"}'), hx('{"message":"m"}'),
        hx('[{"error":{"message":"first"}}]'), hx('{"a":[1,2]}'), hx('[1,2]'), hx('"str"'), hx('123'), hx('null'),
        hx('not json'), hx('{"error":{"message":5}}'), hx('{"error":5,"message":"fallback"}'), hx('{"x":1}'),
        hx('[{"error":"s"}]'), hx('{"error":{"nomsg":1}}'), 5, hx('0'), hx('{"big":12345678901234567890}'),
        hx('{"a":{"b":{"c":1}}}'), hx(b'{"a":"\xff"}'),
    ])
    hdrs = headers(rng, bad=.03) if rng.random() < .5 else clean_headers(rng)
    if rng.random() < .3:
        return [status, hdrs]
    return [status, hdrs, body]


def response_ops(rng, name='p'):
    status = rng.choice([200, 201, 204, 301, 302, 303, 307, 308, 304, 300, 305, 400, 401, 403, 404, 418, 422, 429,
                         499, 500, 502, 503, 504, 507, 529, 599, 100, 101])
    hdrs = clean_headers(rng)
    if rng.random() < .5:
        hdrs = arr([('Location', rng.choice([hx('https://x/y'), seq([hx('https://x/z'), hx('q')]), seq([]), 5,
                                            hx(''), seq([None])]))])
    body = rng.choice([
        None, hx(''), hx('{"error":{"message":"bad key"}}'), hx('{"error":"plain"}'), hx('{"message":"m"}'),
        hx('[{"error":{"message":"first"}}]'), hx('[1,2]'), hx('not json'), hx('{"error":{"message":5}}'),
        hx('{"error":5,"message":"fallback"}'), hx('{"error":[]}'),
    ])
    return [['new', name, 'Response', status, hdrs, body]]


# ---- per-class generators ----------------------------------------------------

def hc_program(rng, method):
    ops = [['new', 'h', 'HeadersCollection'] + ([headers(rng)] if rng.random() < .93 else [])]
    pick = lambda: hname(rng)
    if method == '__construct':
        pass
    elif method in ('get', 'getAsString', 'has'):
        for _ in range(rng.randint(1, 3)):
            ops.append(['call', 'h', method, pick()])
    elif method in ('set', 'withHeader'):
        for _ in range(rng.randint(1, 3)):
            ops.append(['call', 'h', method, pick(), hv(rng)])
        if method == 'withHeader':
            ops.append(['callto', 'h2', 'h', 'withHeader', pick(), hv(rng)])
            ops.append(['call', 'h2', 'getAll'])
    elif method == 'getAll':
        pass
    ops.append(['call', 'h', 'getAll'])
    return {'ai_http': 1, 'ops': ops}


def num(rng):
    return rng.choice([None, 0, 1, 5, 30, -1, 1.5, 0.0, -0.5, hx('2.5'), hx('abc'), hx(''), True, False,
                       seq([]), seq([1]), 1e25, hx('1e3'), hx(' 7'), hx('7 ')])


def ro_program(rng, method):
    ops = [['new', 'o', 'RequestOptions']]
    setters = ['setTimeout', 'setConnectTimeout', 'setMaxRedirects']
    if method in setters:
        for _ in range(rng.randint(1, 3)):
            ops.append(['call', 'o', rng.choice(setters) if rng.random() < .3 else method, num(rng)])
    elif method == 'validateTimeout':
        ops.append(['call', 'o', method, num(rng), rng.choice([hx('timeout'), hx('connectTimeout'), hx(''), 5, None])])
        return {'ai_http': 1, 'ops': ops}
    elif method in ('fromArray',):
        ops = []
        keys = ['timeout', 'connectTimeout', 'maxRedirects']
        pairs = [(k, num(rng)) for k in keys if rng.random() < .7]
        payload_ = rng.choice([arr(pairs), arr(pairs), arr([]), hx('x'), None, seq([1, 2])])
        ops.append(['static', 'RequestOptions', rng.choice(['fromArray', 'fromArray', 'isArrayShape']) if rng.random() < .0 else 'fromArray', payload_])
        return {'ai_http': 1, 'ops': ops}
    elif method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'RequestOptions', 'getJsonSchema']]}
    else:
        for m in setters:
            if rng.random() < .6:
                ops.append(['call', 'o', m, rng.choice([None, 0, 2, 7.5, 30])])
        ops.append(['call', 'o', method])
    ops.append(['call', 'o', 'toArray'])
    for m in ('getTimeout', 'getConnectTimeout', 'allowsRedirects', 'getMaxRedirects'):
        if rng.random() < .5:
            ops.append(['call', 'o', m])
    return {'ai_http': 1, 'ops': ops}


def req_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'Request', 'getJsonSchema']]}
    if method == 'fromArray':
        body = payload(rng)
        d = arr([
            ('method', rng.choice([hx(m) for m in METHODS] + [hx('get'), hx('FOO'), 5, None, hx('')])),
            ('uri', uri(rng) if rng.random() < .4 else hx('https://example.com/p?x=1')),
            ('headers', clean_headers(rng) if rng.random() < .85 else headers(rng)),
        ] + ([('body', body)] if rng.random() < .6 else [])
          + ([('options', rng.choice([arr([('timeout', 2.5), ('maxRedirects', 3)]), arr([]), arr([('timeout', -1)]),
                                     arr([('timeout', hx('3'))]), hx('bad'), None]))] if rng.random() < .5 else []))
        if rng.random() < .1:
            d = rng.choice([arr([]), hx('x'), None, arr([('method', hx('GET'))])])
        ops = [['static', 'Request', rng.choice(['fromArray', 'fromArray', 'isArrayShape']), d]]
        ops_ = ops + [['staticto', 'r', 'Request', 'fromArray', d], ['call', 'r', 'toArray']]
        return {'ai_http': 1, 'ops': ops_}
    if method == 'fromPsrRequest':
        m = rng.choice(METHODS + ['get', 'FOO'])
        h = arr([(n, seq([hx(v) for v in rng.choice([['a'], ['a', 'b'], ['application/json']])]))
                 for n in rng.sample(['Accept', 'X-A', 'content-type'], rng.randint(0, 2))])
        b = rng.choice([hx(''), hx('0'), hx('{"a":1}'), hx('body')])
        u = rng.choice([hx('https://example.com/x?y=1'), hx('http://a.b/'), hx('/rel'), hx('')])
        return {'ai_http': 1, 'ops': [['staticto', 'r', 'Request', 'fromPsrRequest', {'psr_request': [m and hx(m), u, h, b]}],
                                      ['call', 'r', 'toArray']]}
    ops = request_ops(rng)
    if method in ('__construct', '__clone'):
        if method == '__clone':
            ops.append(['clone', 'r2', 'r'])
            ops.append(['call', 'r2', 'withHeader', hx('X-New'), hx('v')])
            ops.append(['call', 'r', 'getHeaders'])
        ops.append(['call', 'r', 'toArray'])
    elif method in ('getHeader', 'getHeaderAsString', 'hasHeader'):
        for _ in range(rng.randint(1, 3)):
            ops.append(['call', 'r', method, hname(rng)])
    elif method == 'withHeader':
        ops.append(['callto', 'r2', 'r', 'withHeader', hname(rng), hv(rng)])
        ops.append(['call', 'r2', 'getHeaders'])
        ops.append(['call', 'r', 'getHeaders'])
    elif method == 'withData':
        ops.append(['callto', 'r2', 'r', 'withData', payload(rng)])
        ops.append(['call', 'r2', 'getBody'])
        ops.append(['call', 'r2', 'getData'])
    elif method == 'withOptions':
        ops.append(['new', 'o2', 'RequestOptions'])
        ops.append(['call', 'o2', 'setTimeout', rng.choice([1.5, 9, None])])
        ops.append(['callto', 'r2', 'r', 'withOptions', rng.choice([{'ref': 'o2'}, None, hx('x'), 5])])
        ops.append(['call', 'r2', 'getOptions'])
        ops.append(['call', 'r', 'getOptions'])
    else:
        ops.append(['call', 'r', method])
        if method in ('getBody', 'getUri', 'getContentType', 'toArray', 'getData', 'getMethod', 'getHeaders'):
            ops.append(['call', 'r', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def resp_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'Response', 'getJsonSchema']]}
    if method == 'fromArray':
        sc = rng.choice([200, 404, 99, 600, hx('200'), None, 200.5])
        d = arr([('statusCode', sc), ('headers', clean_headers(rng) if rng.random() < .8 else headers(rng))]
                + ([('body', rng.choice([hx('{"a":1}'), hx(''), None, 5, hx('x')]))] if rng.random() < .6 else []))
        if rng.random() < .1:
            d = rng.choice([arr([]), hx('x'), None, arr([('statusCode', 200)])])
        return {'ai_http': 1, 'ops': [['static', 'Response', 'fromArray', d],
                                      ['static', 'Response', 'isArrayShape', d]]}
    ops = [['new', 'p', 'Response'] + response_ctor(rng)]
    if method in ('getHeader', 'getHeaderAsString', 'hasHeader'):
        for _ in range(rng.randint(1, 3)):
            ops.append(['call', 'p', method, hname(rng)])
    elif method == '__clone':
        ops.append(['clone', 'p2', 'p'])
        ops.append(['call', 'p2', 'toArray'])
    elif method != '__construct':
        ops.append(['call', 'p', method])
    ops.append(['call', 'p', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def key_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'ApiKeyRequestAuthentication', 'getJsonSchema']]}
    if method == 'fromArray':
        d = rng.choice([arr([('apiKey', hx('k-1'))]), arr([('apiKey', 5)]), arr([('apiKey', None)]), arr([]),
                        arr([('apiKey', hx(''))]), hx('x'), arr([('apiKey', hx('k')), ('extra', 1)])])
        return {'ai_http': 1, 'ops': [['staticto', 'a', 'ApiKeyRequestAuthentication', 'fromArray', d],
                                      ['static', 'ApiKeyRequestAuthentication', 'isArrayShape', d],
                                      ['call', 'a', 'toArray']]}
    ops = [['new', 'a', 'ApiKeyRequestAuthentication', rng.choice([hx('secret'), hx(''), hx('a b'), 5, None, True, hx('ü')])]]
    if method == 'authenticateRequest':
        ops += request_ops(rng)
        ops.append(['callto', 'r2', 'a', 'authenticateRequest', rng.choice([{'ref': 'r'}, {'ref': 'r'}, None, hx('x')])])
        ops.append(['call', 'r2', 'getHeaders'])
    elif method != '__construct':
        ops.append(['call', 'a', method])
    ops.append(['call', 'a', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def exc_response_ops(rng):
    return response_ops(rng, 'p')


def client_program(rng, method):
    ops = exc_response_ops(rng)
    if method == 'fromClientErrorResponse':
        ops.append(['staticto', 'e', 'ClientException', 'fromClientErrorResponse', rng.choice([{'ref': 'p'}] * 6 + [None, hx('x')])])
        ops.append(['static', 'ClientException', 'fromClientErrorResponse', {'ref': 'p'}])
    else:
        ops.append(['staticto', 'e', 'ClientException', 'fromClientErrorResponse', {'ref': 'p'}])
        ops.append(['call', 'e', 'getRequest'])
    return {'ai_http': 1, 'ops': ops}


def network_program(rng, method):
    m = rng.choice(METHODS)
    h = arr([(n, seq([hx('v')])) for n in rng.sample(['Accept', 'X-A', 'content-type'], rng.randint(0, 2))])
    psr = {'psr_request': [hx(m), rng.choice([hx('https://example.com/x?y=1'), hx('http://a.b/')]), h,
                           rng.choice([hx(''), hx('payload')])]}
    thr = {'throwable': [rng.choice(['RuntimeException', 'InvalidArgumentException', 'Exception']),
                         rng.choice([hx('timed out'), hx(''), hx('cURL error 28: x')])]}
    ops = [['staticto', 'e', 'NetworkException', 'fromPsr18NetworkException', psr, thr]]
    if method == 'getRequest':
        ops.append(['call', 'e', 'getRequest'])
    else:
        ops.append(['staticto', 'e2', 'NetworkException', 'fromPsr18NetworkException', psr,
                    rng.choice([thr, None, hx('x')])])
    return {'ai_http': 1, 'ops': ops}


def redirect_program(rng, method):
    ops = exc_response_ops(rng)
    ops.append(['staticto', 'e', 'RedirectException', 'fromRedirectResponse', rng.choice([{'ref': 'p'}] * 6 + [None, hx('x')])])
    return {'ai_http': 1, 'ops': ops}


def server_program(rng, method):
    ops = exc_response_ops(rng)
    ops.append(['staticto', 'e', 'ServerException', 'fromServerErrorResponse', rng.choice([{'ref': 'p'}] * 6 + [None, hx('x')])])
    return {'ai_http': 1, 'ops': ops}


def respexc_program(rng, method):
    s = lambda: rng.choice([hx('OpenAI'), hx('Google'), hx(''), hx('a"b'), 5, None, True])
    if method == 'fromMissingData':
        return {'ai_http': 1, 'ops': [['staticto', 'e', 'ResponseException', 'fromMissingData', s(), s()]]}
    return {'ai_http': 1, 'ops': [['staticto', 'e', 'ResponseException', 'fromInvalidData', s(), s(),
                                   rng.choice([hx('must be a string'), hx(''), 5, None])]]}


def extract_program(rng, method):
    msg = rng.choice([hx('m'), hx(''), 5, None, True, seq([]), arr([('x', 1)])])
    data = rng.choice([
        arr([('error', arr([('message', msg)]))]), arr([('error', msg)]), arr([('message', msg)]),
        seq([arr([('error', arr([('message', msg)]))])]), seq([arr([('error', msg)])]), seq([msg]),
        arr([('error', arr([('message', msg)])), ('message', hx('outer'))]),
        arr([('error', hx('flat')), ('message', hx('outer'))]), arr([('error', None), ('message', hx('outer'))]),
        arr([('error', 5), ('message', hx('outer'))]), arr([]), seq([]), hx('str'), None, 5, True, 1.5,
        seq([arr([('error', arr([('nomsg', 1)]))]), hx('x')]), seq([None, arr([('message', hx('mm'))])]),
        arr([(0, arr([('error', arr([('message', hx('zero'))]))])), ('message', hx('outer'))]),
    ])
    return {'ai_http': 1, 'ops': [['static', 'ErrorMessageExtractor', 'extractFromResponseData', data]]}


def util_program(rng, method):
    ops = response_ops(rng, 'p')
    ops.append(['static', 'ResponseUtil', 'throwIfNotSuccessful', rng.choice([{'ref': 'p'}] * 7 + [None, hx('x')])])
    return {'ai_http': 1, 'ops': ops}


GENERATORS = {
    'HeadersCollection': hc_program,
    'RequestOptions': ro_program,
    'Request': req_program,
    'Response': resp_program,
    'ApiKeyRequestAuthentication': key_program,
    'ClientException': client_program,
    'NetworkException': network_program,
    'RedirectException': redirect_program,
    'ResponseException': respexc_program,
    'ServerException': server_program,
    'ErrorMessageExtractor': extract_program,
    'ResponseUtil': util_program,
}
