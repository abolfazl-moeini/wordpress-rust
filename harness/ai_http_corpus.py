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


MODELS_DTO = AI_NS + 'Providers\\Models\\DTO\\'
EXTRA = {
    MODELS_DTO + 'RequiredOption': ('Providers/Models/DTO/RequiredOption.php', [
        '__construct', 'getName', 'getValue', 'getJsonSchema', 'toArray', 'fromArray']),
    MODELS_DTO + 'SupportedOption': ('Providers/Models/DTO/SupportedOption.php', [
        '__construct', 'getName', 'isSupportedValue', 'normalizeValue', 'normalizeArrayForComparison',
        'getSupportedValues', 'getJsonSchema', 'toArray', 'fromArray']),
    MODELS_DTO + 'ModelMetadata': ('Providers/Models/DTO/ModelMetadata.php', [
        '__construct', 'getId', 'getName', 'getSupportedCapabilities', 'getSupportedOptions', 'getJsonSchema',
        'toArray', 'fromArray', '__clone']),
    AI_NS + 'Providers\\DTO\\ProviderMetadata': ('Providers/DTO/ProviderMetadata.php', [
        '__construct', 'getId', 'getName', 'getDescription', 'getType', 'getCredentialsUrl',
        'getAuthenticationMethod', 'getLogoPath', 'getJsonSchema', 'toArray', 'fromArray']),
    AI_NS + 'Providers\\DTO\\ProviderModelsMetadata': ('Providers/DTO/ProviderModelsMetadata.php', [
        '__construct', '__clone', 'getProvider', 'getModels', 'getJsonSchema', 'toArray', 'fromArray']),
    AI_NS + 'Results\\DTO\\TokenUsage': ('Results/DTO/TokenUsage.php', [
        '__construct', 'getPromptTokens', 'getCompletionTokens', 'getTotalTokens', 'getThoughtTokens',
        'getJsonSchema', 'toArray', 'fromArray']),
    AI_NS + 'Messages\\DTO\\MessagePart': ('Messages/DTO/MessagePart.php', [
        '__construct', 'getChannel', 'getType', 'getThoughtSignature', 'getText', 'getFile',
        'getFunctionCall', 'getFunctionResponse', 'getJsonSchema', 'toArray', 'fromArray', '__clone']),
    AI_NS + 'Messages\\DTO\\Message': ('Messages/DTO/Message.php', [
        '__construct', 'getRole', 'getParts', 'withPart', 'validateParts', 'getJsonSchema',
        'toArray', 'fromArray', '__clone']),
    AI_NS + 'Messages\\DTO\\ModelMessage': ('Messages/DTO/ModelMessage.php', ['__construct']),
    AI_NS + 'Messages\\DTO\\UserMessage': ('Messages/DTO/UserMessage.php', ['__construct']),
    AI_NS + 'Results\\DTO\\Candidate': ('Results/DTO/Candidate.php', [
        '__construct', 'getMessage', 'getFinishReason', 'getJsonSchema', 'toArray', 'fromArray', '__clone']),
    AI_NS + 'Results\\DTO\\GenerativeAiResult': ('Results/DTO/GenerativeAiResult.php', [
        '__construct', 'getId', 'getCandidates', 'getTokenUsage', 'getProviderMetadata', 'getModelMetadata',
        'getAdditionalData', 'getCandidateCount', 'hasMultipleCandidates', 'toText', 'toFile', 'toImageFile',
        'toAudioFile', 'toVideoFile', 'toMessage', 'toTexts', 'toFiles', 'toImageFiles', 'toAudioFiles',
        'toVideoFiles', 'toMessages', 'getJsonSchema', 'toArray', 'fromArray', '__clone']),
    AI_NS + 'Operations\\DTO\\GenerativeAiOperation': ('Operations/DTO/GenerativeAiOperation.php', [
        '__construct', '__clone', 'getId', 'getState', 'getResult', 'getJsonSchema', 'toArray', 'fromArray']),
    MODELS_DTO + 'ModelRequirements': ('Providers/Models/DTO/ModelRequirements.php', [
        '__construct', 'getRequiredCapabilities', 'getRequiredOptions', 'areMetBy', 'fromPromptData',
        'toRequiredOptions', 'includeInRequiredOptions', 'getJsonSchema', 'toArray', 'fromArray']),
    AI_NS + 'Builders\\MessageBuilder': ('Builders/MessageBuilder.php', [
        '__construct', '__clone', 'usingRole', 'usingUserRole', 'usingModelRole', 'withText', 'withFile',
        'withFunctionCall', 'withFunctionResponse', 'withMessageParts', 'get']),
    AI_NS + 'Builders\\PromptBuilder': ('Builders/PromptBuilder.php', [
        '__construct', '__clone', 'withText', 'withFile', 'withFunctionResponse', 'withMessageParts', 'withHistory',
        'usingModel', 'usingModelPreference', 'usingModelConfig', 'usingProvider', 'usingSystemInstruction',
        'usingMaxTokens', 'usingTemperature', 'usingTopP', 'usingTopK', 'usingStopSequences', 'usingCandidateCount',
        'usingFunctionDeclarations', 'usingPresencePenalty', 'usingFrequencyPenalty', 'usingWebSearch',
        'usingRequestOptions', 'usingTopLogprobs', 'asOutputMimeType', 'asOutputSchema', 'asOutputModalities',
        'asOutputFileType', 'asOutputMediaOrientation', 'asOutputMediaAspectRatio', 'asOutputSpeechVoice',
        'asJsonResponse', 'inferCapabilityFromOutputModalities', 'appendPartToMessages',
        'normalizePreferenceIdentifier', 'createProviderModelPreferenceKey', 'createModelPreferenceKey',
        'parseMessage', 'validateMessages', 'isMessagesList', 'includeOutputModalities']),
    'SimplePie\\HTTP\\RawTextResponse': ('wp-includes/SimplePie/src/HTTP/RawTextResponse.php', [
        '__construct', 'get_permanent_uri', 'get_final_requested_uri', 'get_status_code', 'get_headers', 'has_header',
        'get_header', 'with_header', 'get_header_line', 'get_body_content']),
    'SimplePie\\HTTP\\Psr7Response': ('wp-includes/SimplePie/src/HTTP/Psr7Response.php', [
        '__construct', 'get_permanent_uri', 'get_final_requested_uri', 'get_status_code', 'get_headers', 'has_header',
        'get_header', 'with_header', 'get_header_line', 'get_body_content']),
    'SimplePie\\File': ('wp-includes/SimplePie/src/File.php', [
        '__construct', 'get_permanent_uri', 'get_final_requested_uri', 'get_status_code', 'get_headers', 'has_header',
        'get_header', 'with_header', 'get_header_line', 'get_body_content', 'maybe_update_headers', 'set_headers',
        'flatten_headers', 'fromResponse']),
    'SimplePie\\Registry': ('wp-includes/SimplePie/src/Registry.php', ['__construct', 'register', 'get_class', 'create']),
    'SimplePie\\Sanitize': ('wp-includes/SimplePie/src/Sanitize.php', [
        '__construct', 'remove_div', 'set_image_handler', 'set_registry', 'pass_cache_data', 'pass_file_data',
        'strip_htmltags', 'encode_instead_of_strip', 'rename_attributes', 'strip_attributes', 'add_attributes',
        'strip_comments', 'set_output_encoding', 'set_url_replacements', 'set_https_domains', 'is_https_domain',
        'https_url']),
    'SimplePie\\Cache': ('wp-includes/SimplePie/src/Cache.php', [
        '__construct', 'get_handler', 'create', 'register', 'parse_URL']),
    'SimplePie\\Cache\\File': ('wp-includes/SimplePie/src/Cache/File.php', [
        '__construct', 'save', 'load', 'mtime', 'touch', 'unlink']),
    'SimplePie\\Cache\\CallableNameFilter': ('wp-includes/SimplePie/src/Cache/CallableNameFilter.php', [
        '__construct', 'filter']),
    'SimplePie\\Cache\\BaseDataCache': ('wp-includes/SimplePie/src/Cache/BaseDataCache.php', [
        '__construct', 'get_data', 'set_data', 'delete_data']),
    'SimplePie\\Cache\\Psr16': ('wp-includes/SimplePie/src/Cache/Psr16.php', [
        '__construct', 'get_data', 'set_data', 'delete_data']),
    'SimplePie\\Parse\\Date': ('wp-includes/SimplePie/src/Parse/Date.php', [
        '__construct', 'get', 'parse', 'add_callback', 'date_w3cdtf', 'remove_rfc2822_comments',
        'date_rfc2822', 'date_rfc850', 'date_asctime', 'date_strtotime']),
    'SimplePie_Decode_HTML_Entities': ('wp-includes/SimplePie/library/SimplePie/Decode/HTML/Entities.php', [
        '__construct', 'parse', 'consume', 'consume_range', 'unconsume', 'entity']),
    'SimplePie\\HTTP\\FileClient': ('wp-includes/SimplePie/src/HTTP/FileClient.php', [
        '__construct', 'request']),
    'SimplePie\\HTTP\\Psr18Client': ('wp-includes/SimplePie/src/HTTP/Psr18Client.php', [
        '__construct', 'getHttpClient', 'getRequestFactory', 'getUriFactory', 'request']),
    'SimplePie\\Misc': ('wp-includes/SimplePie/src/Misc.php', [
        'parse_date', 'entities_decode', 'get_element', 'silence_errors']),
    'SimplePie\\Source': ('wp-includes/SimplePie/src/Source.php', [
        '__construct', 'set_registry', '__toString', 'get_source_tags', 'get_base', 'sanitize',
        'get_item', 'get_title', 'get_category', 'get_categories', 'get_author', 'get_authors',
        'get_contributor', 'get_contributors', 'get_link', 'get_permalink', 'get_links',
        'get_description', 'get_copyright', 'get_language', 'get_latitude', 'get_longitude',
        'get_image_url']),
    'SimplePie\\Parser': ('wp-includes/SimplePie/src/Parser.php', [
        'set_registry', 'parse', 'get_error_code', 'get_error_string',
        'get_current_line', 'get_current_column', 'get_current_byte', 'get_data',
        'tag_open', 'cdata', 'tag_close', 'split_ns']),
    'SimplePie\\Item': ('wp-includes/SimplePie/src/Item.php', [
        '__construct', 'set_registry', '__toString', 'get_item_tags', 'get_base', 'sanitize',
        'get_feed', 'get_id', 'get_title', 'get_description', 'get_content', 'get_thumbnail',
        'get_category', 'get_categories', 'get_author', 'get_authors', 'get_contributor',
        'get_contributors', 'get_copyright', 'get_date', 'get_updated_date', 'get_local_date',
        'get_gmdate', 'get_updated_gmdate', 'get_permalink', 'get_link', 'get_links',
        'get_enclosure', 'get_enclosures', 'get_latitude', 'get_longitude', 'get_source',
        'set_sanitize']),
    AI_NS + 'Providers\\ProviderRegistry': ('Providers/ProviderRegistry.php', [
        'registerProvider', 'getRegisteredProviderIds', 'hasProvider', 'getProviderClassName',
        'getProviderId', 'isProviderConfigured', 'findModelsMetadataForSupport',
        'findProviderModelsMetadataForSupport', 'getProviderModel', 'bindModelDependencies',
        'setHttpTransporter', 'setProviderRequestAuthentication', 'getProviderRequestAuthentication']),
    AI_NS + 'AiClient': ('AiClient.php', [
        'defaultRegistry', 'setEventDispatcher', 'getEventDispatcher', 'setCache', 'getCache',
        'isConfigured', 'prompt', 'message', 'generateResult', 'generateTextResult',
        'generateImageResult', 'convertTextToSpeechResult', 'generateSpeechResult', 'generateVideoResult']),
    AI_NS + 'Events\\BeforeGenerateResultEvent': ('Events/BeforeGenerateResultEvent.php', [
        '__construct', 'getMessages', 'getModel', 'getCapability', '__clone']),
    AI_NS + 'Events\\AfterGenerateResultEvent': ('Events/AfterGenerateResultEvent.php', [
        '__construct', 'getMessages', 'getModel', 'getCapability', 'getResult', '__clone']),
}

SHORT = {full: full.rsplit('\\', 1)[-1] for full in list(CLASSES) + list(EXTRA)}
SHORT['SimplePie\\File'] = 'SpFile'
SHORT['SimplePie\\Registry'] = 'SpRegistry'
SHORT['SimplePie\\Sanitize'] = 'SpSanitize'
SHORT['SimplePie\\Cache'] = 'SpCache'
SHORT['SimplePie\\Cache\\File'] = 'SpCacheFile'
SHORT['SimplePie\\Cache\\CallableNameFilter'] = 'SpCallableNameFilter'
SHORT['SimplePie\\Cache\\BaseDataCache'] = 'SpBaseDataCache'
SHORT['SimplePie\\Cache\\Psr16'] = 'SpPsr16'
SHORT['SimplePie\\Parse\\Date'] = 'SpDate'
SHORT['SimplePie_Decode_HTML_Entities'] = 'SpDecodeEntities'
SHORT['SimplePie\\HTTP\\FileClient'] = 'SpFileClient'
SHORT['SimplePie\\HTTP\\Psr18Client'] = 'SpPsr18Client'
SHORT['SimplePie\\Misc'] = 'SpMisc'
SHORT['SimplePie\\Source'] = 'SpSource'
SHORT['SimplePie\\Parser'] = 'SpParser'
SHORT['SimplePie\\Item'] = 'SpItem'


def program(rng, full_cls, method):
    return GENERATORS[SHORT[full_cls]](rng, method)


def source(full_cls):
    if full_cls in EXTRA:
        path = EXTRA[full_cls][0]
        return path if path.startswith('wp-includes/') else 'wp-includes/php-ai-client/src/' + path
    return SRC.replace('wp-includes/php-ai-client/src/', 'wp-includes/php-ai-client/src/') + CLASSES[full_cls][0]


def all_methods():
    for table in (CLASSES, EXTRA):
        for cls, (_path, methods) in table.items():
            for m in methods:
                yield cls, m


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



# ---- Models / Providers / Results DTOs ---------------------------------------

OPT_ENUM = AI_NS + 'Providers\\Models\\Enums\\OptionEnum'
CAP_ENUM = AI_NS + 'Providers\\Models\\Enums\\CapabilityEnum'
PROV_TYPE = AI_NS + 'Providers\\Enums\\ProviderTypeEnum'
AUTH_ENUM = HTTP_NS + 'Enums\\RequestAuthenticationMethod'
MOD_ENUM = AI_NS + 'Messages\\Enums\\ModalityEnum'
OPTIONS = ['inputModalities', 'outputModalities', 'systemInstruction', 'candidateCount', 'maxTokens', 'temperature', 'topP',
           'topK', 'stopSequences', 'webSearch', 'outputMimeType', 'customOptions', 'logprobs']
CAPS = ['text_generation', 'image_generation', 'chat_history', 'embedding_generation', 'speech_generation']
PTYPES = ['cloud', 'server', 'client']
AUTHS = ['api_key']


def e(cls, value):
    return {'ai_enum': [cls, hx(value)]}


def opt_enum(rng):
    return e(OPT_ENUM, rng.choice(OPTIONS)) if rng.random() < .94 else rng.choice([hx('temperature'), None, 5])


def scalar_value(rng):
    return rng.choice([hx('a'), hx('b'), hx(''), hx('10'), hx('9'), 1, 2, 0, -3, 1.5, 2.5, True, False, None,
                       e(MOD_ENUM, 'text'), e(MOD_ENUM, 'image')])


def homogeneous_list(rng):
    kind = rng.choice(['str', 'int', 'enum', 'float', 'bool', 'strenum', 'nested'])
    n = rng.randint(0, 4)
    if kind == 'str':
        return seq([hx(rng.choice(['a', 'b', 'c', 'text', 'image', 'x y', ''])) for _ in range(n)])
    if kind == 'int':
        return seq([rng.choice([1, 2, 3, 10, 0, -1]) for _ in range(n)])
    if kind == 'float':
        return seq([rng.choice([1.5, 2.5, 0.25]) for _ in range(n)])
    if kind == 'bool':
        return seq([rng.choice([True, False]) for _ in range(n)])
    if kind == 'enum':
        return seq([e(MOD_ENUM, rng.choice(['text', 'image', 'audio'])) for _ in range(n)])
    if kind == 'strenum':
        return seq([rng.choice([e(MOD_ENUM, 'text'), hx('text'), hx('image'), e(MOD_ENUM, 'image')]) for _ in range(n)])
    return seq([seq([hx(rng.choice(['a', 'b'])) for _ in range(rng.randint(0, 2))]) for _ in range(n)])


def supported_values(rng):
    k = rng.random()
    if k < .15:
        return None
    if k < .22:
        return arr([('a', hx('x'))])
    if k < .27:
        return rng.choice([hx('bad'), 5])
    if k < .5:
        return seq([scalar_value(rng) for _ in range(rng.randint(0, 4))])
    return seq([homogeneous_list(rng) if rng.random() < .5 else scalar_value(rng) for _ in range(rng.randint(0, 3))])


def required_value(rng):
    return rng.choice([scalar_value(rng), homogeneous_list(rng), homogeneous_list(rng), arr([('k', hx('v'))])])


def ro_new(rng, name='ro'):
    return ['new', name, 'RequiredOption', opt_enum(rng), required_value(rng)]


def so_new(rng, name='so'):
    return ['new', name, 'SupportedOption', opt_enum(rng), supported_values(rng)]


def required_option_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'RequiredOption', 'getJsonSchema']]}
    if method == 'fromArray':
        d = rng.choice([arr([('name', hx(rng.choice(OPTIONS))), ('value', required_value(rng))]),
                        arr([('name', hx('bogus')), ('value', 1)]), arr([('name', hx('temperature'))]),
                        arr([('name', 5), ('value', None)]), arr([]), hx('x'), None])
        return {'ai_http': 1, 'ops': [['staticto', 'o', 'RequiredOption', 'fromArray', d],
                                      ['static', 'RequiredOption', 'isArrayShape', d], ['call', 'o', 'toArray']]}
    ops = [ro_new(rng)]
    if method not in ('__construct',):
        ops.append(['call', 'ro', method])
    ops.append(['call', 'ro', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def supported_option_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'SupportedOption', 'getJsonSchema']]}
    if method == 'normalizeValue':
        return {'ai_http': 1, 'ops': [['static', 'SupportedOption', 'normalizeValue', rng.choice([scalar_value(rng), homogeneous_list(rng)])]]}
    if method == 'normalizeArrayForComparison':
        return {'ai_http': 1, 'ops': [['static', 'SupportedOption', 'normalizeArrayForComparison',
                                       rng.choice([homogeneous_list(rng), homogeneous_list(rng), arr([('k', hx('b')), ('j', hx('a'))]), hx('x'), None])]]}
    if method == 'fromArray':
        d = rng.choice([arr([('name', hx(rng.choice(OPTIONS))), ('supportedValues', supported_values(rng))]),
                        arr([('name', hx(rng.choice(OPTIONS)))]), arr([('name', hx('bogus'))]), arr([]), hx('x'),
                        arr([('name', hx('topP')), ('supportedValues', None)])])
        return {'ai_http': 1, 'ops': [['staticto', 'o', 'SupportedOption', 'fromArray', d],
                                      ['static', 'SupportedOption', 'isArrayShape', d], ['call', 'o', 'toArray']]}
    ops = [so_new(rng)]
    if method == 'isSupportedValue':
        for _ in range(rng.randint(2, 4)):
            ops.append(['call', 'so', 'isSupportedValue', rng.choice([scalar_value(rng), homogeneous_list(rng), homogeneous_list(rng)])])
        # probe a value taken from the supported list itself
    elif method != '__construct':
        ops.append(['call', 'so', method])
    ops.append(['call', 'so', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def so_list(rng, prefix=''):
    ops, names = [], []
    for i in range(rng.randint(0, 3)):
        ops.append(so_new(rng, f'{prefix}so{i}'))
        names.append({'ref': f'{prefix}so{i}'})
    return ops, names


def caps_list(rng):
    return [e(CAP_ENUM, rng.choice(CAPS)) for _ in range(rng.randint(0, 3))]


def mm_new(rng, name='mm', prefix=''):
    ops, opts = so_list(rng, prefix)
    caps = seq(caps_list(rng)) if rng.random() < .9 else rng.choice([arr([('k', e(CAP_ENUM, 'text_generation'))]), seq([hx('text_generation')]), hx('x')])
    args = [rng.choice([hx('model-1'), hx('gpt'), hx(''), 5, None]) if rng.random() < .15 else hx('model-1'),
            rng.choice([hx('Model One'), hx('')]) if rng.random() < .8 else None,
            caps, seq(opts) if rng.random() < .9 else arr([('x', opts[0] if opts else 1)])]
    ops.append(['new', name, 'ModelMetadata'] + args)
    return ops


def model_metadata_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'ModelMetadata', 'getJsonSchema']]}
    if method == 'fromArray':
        opt = lambda: arr([('name', hx(rng.choice(OPTIONS))), ('supportedValues', supported_values(rng))])
        d = arr([('id', hx('m1')), ('name', hx('M')),
                 ('supportedCapabilities', seq([hx(rng.choice(CAPS + ['bogus'])) if rng.random() < .9 else rng.choice([5, None, True]) for _ in range(rng.randint(0, 3))])),
                 ('supportedOptions', seq([opt() if rng.random() < .85 else rng.choice([hx('x'), None]) for _ in range(rng.randint(0, 2))]))])
        if rng.random() < .15:
            d = rng.choice([arr([]), hx('x'), None, arr([('id', hx('a')), ('name', hx('b')), ('supportedCapabilities', hx('no')), ('supportedOptions', seq([]))]),
                            arr([('id', 5), ('name', hx('b')), ('supportedCapabilities', seq([])), ('supportedOptions', seq([]))])])
        return {'ai_http': 1, 'ops': [['staticto', 'o', 'ModelMetadata', 'fromArray', d],
                                      ['static', 'ModelMetadata', 'isArrayShape', d], ['call', 'o', 'toArray']]}
    ops = mm_new(rng)
    if method == '__clone':
        ops.append(['clone', 'mm2', 'mm'])
        ops.append(['call', 'mm2', 'toArray'])
    elif method != '__construct':
        ops.append(['call', 'mm', method])
    ops.append(['call', 'mm', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


PROV_IDS = ['openai', 'my-provider_1', 'A', 'bad id', '', 'ok\n', '\nbad', 'x' * 20, 'ünï', 'a-b_c']


def pm_args(rng):
    return [rng.choice([hx(x) for x in PROV_IDS]) if rng.random() < .85 else rng.choice([5, None, True]),
            rng.choice([hx('OpenAI'), hx(''), 5, None]) if rng.random() < .2 else hx('OpenAI'),
            e(PROV_TYPE, rng.choice(PTYPES)) if rng.random() < .93 else rng.choice([hx('cloud'), None]),
            rng.choice([None, hx('https://x/creds'), hx(''), 5]),
            rng.choice([None, e(AUTH_ENUM, 'api_key'), hx('api_key'), 5]),
            rng.choice([None, hx('A description'), hx(''), 7]),
            rng.choice([None, hx('/logo.png'), hx('')])]


def provider_metadata_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'ProviderMetadata', 'getJsonSchema']]}
    if method == 'fromArray':
        d = arr([('id', hx(rng.choice(PROV_IDS[:5] + ['abc']))), ('name', hx('N')), ('type', hx(rng.choice(PTYPES + ['bogus'])))]
                + ([('credentialsUrl', rng.choice([hx('u'), None, 5]))] if rng.random() < .5 else [])
                + ([('authenticationMethod', rng.choice([hx('api_key'), None, hx('bogus'), 5]))] if rng.random() < .5 else [])
                + ([('description', rng.choice([hx('d'), None]))] if rng.random() < .5 else [])
                + ([('logoPath', rng.choice([hx('/l'), None]))] if rng.random() < .5 else []))
        if rng.random() < .1:
            d = rng.choice([arr([]), hx('x'), None, arr([('id', hx('a')), ('name', hx('b'))])])
        return {'ai_http': 1, 'ops': [['staticto', 'o', 'ProviderMetadata', 'fromArray', d],
                                      ['static', 'ProviderMetadata', 'isArrayShape', d], ['call', 'o', 'toArray']]}
    args = pm_args(rng) if rng.random() < .45 else [hx('prov-1'), hx('P'), e(PROV_TYPE, 'cloud')] + rng.choice([[], [None], [hx('u'), e(AUTH_ENUM, 'api_key'), hx('d'), hx('/l')]])
    ops = [['new', 'pm', 'ProviderMetadata'] + args]
    if method != '__construct':
        ops.append(['call', 'pm', method])
    ops.append(['call', 'pm', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def pmm_new(rng, name='pmm'):
    ops = [['new', 'pm', 'ProviderMetadata', hx('prov-1'), hx('P'), e(PROV_TYPE, rng.choice(PTYPES)), hx('u'), e(AUTH_ENUM, 'api_key')]]
    mm_names = []
    for i in range(rng.randint(0, 2)):
        mops = mm_new(rng, f'mm{i}', prefix=f'm{i}_')
        ops += mops
        mm_names.append({'ref': f'mm{i}'})
    prov = {'ref': 'pm'} if rng.random() < .92 else rng.choice([None, hx('x')])
    models = seq(mm_names) if rng.random() < .9 else arr([('k', mm_names[0] if mm_names else 1)])
    ops.append(['new', name, 'ProviderModelsMetadata', prov, models])
    return ops


def provider_models_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'ProviderModelsMetadata', 'getJsonSchema']]}
    if method == 'fromArray':
        model = lambda: arr([('id', hx('m1')), ('name', hx('M')), ('supportedCapabilities', seq([hx('text_generation')])),
                             ('supportedOptions', seq([arr([('name', hx('temperature')), ('supportedValues', seq([1, 2]))])]))])
        d = arr([('provider', arr([('id', hx('prov')), ('name', hx('P')), ('type', hx('cloud'))]) if rng.random() < .9 else hx('x')),
                 ('models', seq([model() if rng.random() < .9 else hx('x') for _ in range(rng.randint(0, 2))]) if rng.random() < .9 else hx('x'))])
        if rng.random() < .1:
            d = rng.choice([arr([]), hx('x'), None])
        return {'ai_http': 1, 'ops': [['staticto', 'o', 'ProviderModelsMetadata', 'fromArray', d],
                                      ['static', 'ProviderModelsMetadata', 'isArrayShape', d], ['call', 'o', 'toArray']]}
    ops = pmm_new(rng)
    if method == '__clone':
        ops.append(['clone', 'p2', 'pmm'])
        ops.append(['call', 'p2', 'toArray'])
    elif method != '__construct':
        ops.append(['call', 'pmm', method])
    ops.append(['call', 'pmm', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def tok(rng):
    return rng.choice([0, 1, 10, 100, -1, hx('5'), 2.0, 1.5, True, None, hx('abc'), 9223372036854775807, seq([])])


def token_usage_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'TokenUsage', 'getJsonSchema']]}
    if method == 'fromArray':
        d = arr([('promptTokens', tok(rng)), ('completionTokens', tok(rng)), ('totalTokens', tok(rng))]
                + ([('thoughtTokens', tok(rng))] if rng.random() < .5 else []))
        if rng.random() < .15:
            d = rng.choice([arr([]), hx('x'), None, arr([('promptTokens', 1)])])
        return {'ai_http': 1, 'ops': [['staticto', 'o', 'TokenUsage', 'fromArray', d],
                                      ['static', 'TokenUsage', 'isArrayShape', d], ['call', 'o', 'toArray']]}
    args = [rng.choice([1, 5, 10, 0]) for _ in range(3)] if rng.random() < .5 else [tok(rng) for _ in range(3)]
    if rng.random() < .5:
        args.append(rng.choice([None, 3, 0, hx('2'), 1.5, hx('x')]))
    ops = [['new', 't', 'TokenUsage'] + args]
    if method != '__construct':
        ops.append(['call', 't', method])
    ops.append(['call', 't', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


CHANNEL_ENUM = AI_NS + 'Messages\\Enums\\MessagePartChannelEnum'
ROLE_ENUM = AI_NS + 'Messages\\Enums\\MessageRoleEnum'
FINISH_ENUM = AI_NS + 'Results\\Enums\\FinishReasonEnum'


def ai_enum(cls, val):
    return {'ai_enum': [cls, hx(val)]}


def build_part(rng, name, ops, force_kind=None):
    kind = force_kind or rng.choice(['text', 'file', 'fc', 'fr', 'bad'])
    if kind == 'text':
        content = rng.choice([hx('hello'), hx(''), hx('line\n2')])
    elif kind == 'file':
        ops.append(['new', name + '_f', 'File', rng.choice([hx('https://example.com/a.png'), hx('data:text/plain;base64,aGk=')])])
        content = {'ref': name + '_f'}
    elif kind == 'fc':
        ops.append(['new', name + '_fc', 'FunctionCall', hx('call-1'), hx('search'), arr([('q', 'rust')])])
        content = {'ref': name + '_fc'}
    elif kind == 'fr':
        ops.append(['new', name + '_fr', 'FunctionResponse', hx('call-1'), hx('search'), arr([('ok', True)])])
        content = {'ref': name + '_fr'}
    else:
        content = rng.choice([123, None, True, seq([]), ai_enum(ROLE_ENUM, 'user')])
    ch = rng.choice([None, ai_enum(CHANNEL_ENUM, 'content'), ai_enum(CHANNEL_ENUM, 'thought')])
    sig = rng.choice([None, hx('sig-1'), hx('')])
    args = [content]
    if rng.random() < .6:
        args.append(ch)
        if rng.random() < .5:
            args.append(sig)
    ops.append(['new', name, 'MessagePart'] + args)


def part_arr(rng):
    kind = rng.choice(['text', 'file', 'fc', 'fr', 'empty', 'bad_ch', 'bad_sig'])
    pairs = []
    if rng.random() < .5:
        pairs.append(('channel', rng.choice(['content', 'thought'])))
    if rng.random() < .4:
        pairs.append(('thoughtSignature', rng.choice(['sig-a', '', None])))
    if kind == 'text':
        pairs.append(('text', rng.choice(['hi', '', 42])))
    elif kind == 'file':
        pairs.append(('file', arr([('fileType', 'remote'), ('mimeType', 'image/png'), ('url', 'https://example.com/x.png')])))
    elif kind == 'fc':
        pairs.append(('functionCall', arr([('id', 'c1'), ('name', 'fn'), ('args', arr([('a', 1)]))])))
    elif kind == 'fr':
        pairs.append(('functionResponse', arr([('id', 'c1'), ('name', 'fn'), ('response', 'ok')])))
    elif kind == 'bad_ch':
        pairs = [('channel', 'nope'), ('text', 'hi')]
    elif kind == 'bad_sig':
        pairs = [('text', 'hi'), ('thoughtSignature', 123)]
    return arr(pairs)


def message_part_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'MessagePart', 'getJsonSchema']]}
    if method == 'fromArray':
        d = rng.choice([part_arr(rng), part_arr(rng), hx('x'), None, arr([])])
        return {'ai_http': 1, 'ops': [['staticto', 'p', 'MessagePart', 'fromArray', d],
                                      ['static', 'MessagePart', 'isArrayShape', d], ['call', 'p', 'toArray']]}
    ops = []
    build_part(rng, 'p', ops)
    if method == '__clone':
        ops.extend([['clone', 'p2', 'p'], ['call', 'p2', 'toArray'], ['call', 'p', 'toArray']])
    elif method != '__construct':
        ops.append(['call', 'p', method])
        ops.append(['call', 'p', 'toArray'])
    else:
        ops.append(['call', 'p', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def build_msg(rng, name, ops, cls='Message', force_role=None):
    role_str = force_role or rng.choice(['user', 'model'])
    n_parts = rng.choice([0, 1, 2])
    parts = []
    for i in range(n_parts):
        if rng.random() < .15:
            parts.append(rng.choice([None, 5, hx('str'), ai_enum(ROLE_ENUM, 'user')]))
        else:
            pname = f'{name}_p{i}'
            fk = rng.choice(['text', 'file', 'fc', 'fr']) if rng.random() < .85 else 'bad'
            build_part(rng, pname, ops, force_kind=fk)
            parts.append({'ref': pname})
    parts_arg = seq(parts) if rng.random() < .9 else rng.choice([None, hx('x')])
    if cls == 'Message':
        role_arg = ai_enum(ROLE_ENUM, role_str) if rng.random() < .9 else rng.choice([None, hx('user')])
        ops.append(['new', name, 'Message', role_arg, parts_arg])
    else:
        ops.append(['new', name, cls, parts_arg])


def message_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'Message', 'getJsonSchema']]}
    if method == 'fromArray':
        d = arr([('role', rng.choice(['user', 'model', 'bad', 1])),
                 ('parts', seq([part_arr(rng) for _ in range(rng.choice([0, 1, 2]))]))])
        if rng.random() < .2:
            d = rng.choice([arr([]), hx('x'), None, arr([('role', 'user'), ('parts', 'nope')]),
                            arr([('role', 'user'), ('parts', seq(['not-arr']))])])
        cls = rng.choice(['Message', 'ModelMessage', 'UserMessage'])
        return {'ai_http': 1, 'ops': [['staticto', 'm', cls, 'fromArray', d],
                                      ['static', cls, 'isArrayShape', d], ['call', 'm', 'toArray']]}
    ops = []
    build_msg(rng, 'm', ops)
    if method == '__clone':
        ops.extend([['clone', 'm2', 'm'], ['call', 'm2', 'toArray'], ['call', 'm', 'toArray']])
    elif method == 'withPart':
        build_part(rng, 'extra', ops, force_kind=rng.choice(['text', 'fc', 'fr']))
        arg = {'ref': 'extra'} if rng.random() < .85 else rng.choice([None, hx('x')])
        ops.extend([['callto', 'm2', 'm', 'withPart', arg], ['call', 'm2', 'toArray'], ['call', 'm', 'toArray']])
    elif method == 'validateParts':
        ops.extend([['call', 'm', 'validateParts'], ['call', 'm', 'toArray']])
    elif method != '__construct':
        ops.extend([['call', 'm', method], ['call', 'm', 'toArray']])
    else:
        ops.append(['call', 'm', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def model_message_program(rng, method):
    ops = []
    build_msg(rng, 'm', ops, cls='ModelMessage')
    ops.extend([['call', 'm', 'getRole'], ['call', 'm', 'toArray']])
    return {'ai_http': 1, 'ops': ops}


def user_message_program(rng, method):
    ops = []
    build_msg(rng, 'm', ops, cls='UserMessage')
    ops.extend([['call', 'm', 'getRole'], ['call', 'm', 'toArray']])
    return {'ai_http': 1, 'ops': ops}


def candidate_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'Candidate', 'getJsonSchema']]}
    if method == 'fromArray':
        md = arr([('role', rng.choice(['model', 'user', 'bad'])), ('parts', seq([part_arr(rng)]))])
        d = arr([('message', md), ('finishReason', rng.choice(['stop', 'length', 'content_filter', 'tool_calls', 'error', 'bad']))])
        if rng.random() < .2:
            d = rng.choice([arr([]), hx('x'), None, arr([('message', 'nope'), ('finishReason', 'stop')])])
        return {'ai_http': 1, 'ops': [['staticto', 'c', 'Candidate', 'fromArray', d],
                                      ['static', 'Candidate', 'isArrayShape', d], ['call', 'c', 'toArray']]}
    ops = []
    cls = rng.choice(['Message', 'ModelMessage', 'UserMessage'])
    build_msg(rng, 'm', ops, cls=cls, force_role=rng.choice(['model', 'model', 'user']))
    msg_arg = {'ref': 'm'} if rng.random() < .9 else rng.choice([None, hx('x')])
    fr_arg = ai_enum(FINISH_ENUM, rng.choice(['stop', 'length', 'content_filter', 'tool_calls', 'error'])) if rng.random() < .9 else rng.choice([None, hx('stop')])
    ops.append(['new', 'c', 'Candidate', msg_arg, fr_arg])
    if method == '__clone':
        ops.extend([['clone', 'c2', 'c'], ['call', 'c2', 'toArray'], ['call', 'c', 'toArray']])
    elif method != '__construct':
        ops.extend([['call', 'c', method], ['call', 'c', 'toArray']])
    else:
        ops.append(['call', 'c', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


STATE_ENUM = AI_NS + 'Operations\\Enums\\OperationStateEnum'
PROV_TYPE_ENUM = AI_NS + 'Providers\\Enums\\ProviderTypeEnum'


def build_cand(rng, name, ops):
    parts = []
    for i in range(rng.choice([0, 1, 2])):
        pname = f'{name}_p{i}'
        kind = rng.choice(['text', 'img', 'aud', 'vid', 'doc', 'thought'])
        if kind == 'text':
            ops.append(['new', pname, 'MessagePart', hx(rng.choice(['hello', 'world', ''])),
                        ai_enum(CHANNEL_ENUM, 'content')])
        elif kind == 'thought':
            ops.append(['new', pname, 'MessagePart', hx('thinking...'), ai_enum(CHANNEL_ENUM, 'thought')])
        elif kind == 'img':
            ops.append(['new', pname + '_f', 'File', hx('https://example.com/a.png')])
            ops.append(['new', pname, 'MessagePart', {'ref': pname + '_f'}])
        elif kind == 'aud':
            ops.append(['new', pname + '_f', 'File', hx('https://example.com/a.mp3')])
            ops.append(['new', pname, 'MessagePart', {'ref': pname + '_f'}])
        elif kind == 'vid':
            ops.append(['new', pname + '_f', 'File', hx('https://example.com/a.mp4')])
            ops.append(['new', pname, 'MessagePart', {'ref': pname + '_f'}])
        else:
            ops.append(['new', pname + '_f', 'File', hx('https://example.com/a.pdf')])
            ops.append(['new', pname, 'MessagePart', {'ref': pname + '_f'}])
        parts.append({'ref': pname})
    ops.append(['new', name + '_m', 'ModelMessage', seq(parts)])
    ops.append(['new', name, 'Candidate', {'ref': name + '_m'},
                ai_enum(FINISH_ENUM, rng.choice(['stop', 'length']))])


def build_result(rng, name, ops):
    n_cands = rng.choice([0, 1, 1, 2])
    cands = []
    for i in range(n_cands):
        if rng.random() < .1:
            cands.append(rng.choice([None, hx('bad'), ai_enum(FINISH_ENUM, 'stop')]))
        else:
            cname = f'{name}_c{i}'
            build_cand(rng, cname, ops)
            cands.append({'ref': cname})
    ops.append(['new', name + '_tu', 'TokenUsage', 10, 20, 30])
    ops.append(['new', name + '_pm', 'ProviderMetadata', hx('p1'), hx('Prov'), ai_enum(PROV_TYPE_ENUM, 'cloud')])
    ops.append(['new', name + '_mm', 'ModelMetadata', hx('m1'), hx('Mod'), seq([]), seq([])])
    args = [rng.choice([hx('res-1'), hx(''), 123, None]),
            seq(cands) if rng.random() < .9 else hx('not-arr'),
            {'ref': name + '_tu'} if rng.random() < .9 else None,
            {'ref': name + '_pm'} if rng.random() < .9 else None,
            {'ref': name + '_mm'} if rng.random() < .9 else None]
    if rng.random() < .5:
        args.append(rng.choice([arr([('k', 'v')]), arr([]), hx('bad')]))
    ops.append(['new', name, 'GenerativeAiResult'] + args)


def result_arr(rng):
    cand = arr([('message', arr([('role', 'model'), ('parts', seq([arr([('text', 'ok')])]))])),
                ('finishReason', 'stop')])
    tu = arr([('promptTokens', 1), ('completionTokens', 2), ('totalTokens', 3)])
    pm = arr([('id', 'p1'), ('name', 'P'), ('type', 'cloud')])
    mm = arr([('id', 'm1'), ('name', 'M'), ('supportedCapabilities', seq([])), ('supportedOptions', seq([]))])
    pairs = [('id', rng.choice(['r1', 5])),
             ('candidates', rng.choice([seq([cand]), seq([]), 'bad', seq(['bad'])])),
             ('tokenUsage', tu), ('providerMetadata', pm), ('modelMetadata', mm)]
    if rng.random() < .5:
        pairs.append(('additionalData', rng.choice([arr([('x', 1)]), 'bad', None])))
    return arr(pairs)


def gen_result_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'GenerativeAiResult', 'getJsonSchema']]}
    if method == 'fromArray':
        d = rng.choice([result_arr(rng), result_arr(rng), arr([]), hx('x'), None])
        return {'ai_http': 1, 'ops': [['staticto', 'r', 'GenerativeAiResult', 'fromArray', d],
                                      ['static', 'GenerativeAiResult', 'isArrayShape', d], ['call', 'r', 'toArray']]}
    ops = []
    build_result(rng, 'r', ops)
    if method == '__clone':
        ops.extend([['clone', 'r2', 'r'], ['call', 'r2', 'toArray'], ['call', 'r', 'toArray']])
    elif method != '__construct':
        ops.extend([['call', 'r', method], ['call', 'r', 'toArray']])
    else:
        ops.append(['call', 'r', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def gen_op_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'GenerativeAiOperation', 'getJsonSchema']]}
    if method == 'fromArray':
        st = rng.choice(['starting', 'processing', 'succeeded', 'failed', 'canceled', 'bad', 1])
        pairs = [('id', rng.choice(['op-1', 5])), ('state', st)]
        if rng.random() < .6:
            pairs.append(('result', rng.choice([result_arr(rng), None, 'bad'])))
        d = arr(pairs) if rng.random() < .85 else rng.choice([arr([]), hx('x'), None])
        return {'ai_http': 1, 'ops': [['staticto', 'o', 'GenerativeAiOperation', 'fromArray', d],
                                      ['static', 'GenerativeAiOperation', 'isArrayShape', d], ['call', 'o', 'toArray']]}
    ops = []
    has_res = rng.random() < .6
    if has_res:
        build_result(rng, 'res', ops)
    st = ai_enum(STATE_ENUM, rng.choice(['starting', 'processing', 'succeeded', 'failed', 'canceled']))
    args = [rng.choice([hx('op-1'), hx(''), None]), st if rng.random() < .9 else None]
    if has_res:
        args.append({'ref': 'res'} if rng.random() < .85 else hx('bad'))
    ops.append(['new', 'o', 'GenerativeAiOperation'] + args)
    if method == '__clone':
        ops.extend([['clone', 'o2', 'o'], ['call', 'o2', 'toArray'], ['call', 'o', 'toArray']])
    elif method != '__construct':
        ops.extend([['call', 'o', method], ['call', 'o', 'toArray']])
    else:
        ops.append(['call', 'o', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


CAP_ENUM = AI_NS + 'Providers\\Models\\Enums\\CapabilityEnum'
OPT_ENUM = AI_NS + 'Providers\\Models\\Enums\\OptionEnum'


def build_mc_arr(rng):
    pairs = []
    if rng.random() < .4:
        pairs.append(('outputModalities', seq([rng.choice(['text', 'image'])])))
    if rng.random() < .4:
        pairs.append(('systemInstruction', 'Be helpful'))
    if rng.random() < .3:
        pairs.append(('candidateCount', 2))
    if rng.random() < .4:
        pairs.append(('maxTokens', 100))
    if rng.random() < .4:
        pairs.append(('temperature', 0.7))
    if rng.random() < .3:
        pairs.append(('topP', 0.9))
    if rng.random() < .3:
        pairs.append(('topK', 40))
    if rng.random() < .3:
        pairs.append(('outputMimeType', 'application/json'))
    if rng.random() < .3:
        pairs.append(('outputSchema', arr([('type', 'object')])))
    if rng.random() < .3:
        pairs.append(('stopSequences', seq(['END'])))
    if rng.random() < .2:
        pairs.append(('presencePenalty', 0.1))
    if rng.random() < .2:
        pairs.append(('frequencyPenalty', 0.2))
    if rng.random() < .2:
        pairs.append(('logprobs', True))
    if rng.random() < .2:
        pairs.append(('topLogprobs', 3))
    if rng.random() < .3:
        pairs.append(('functionDeclarations', seq([arr([('name', 'f'), ('description', 'd')])])))
    if rng.random() < .3:
        pairs.append(('webSearch', arr([('allowedDomains', seq(['example.com']))])))
    if rng.random() < .3:
        pairs.append(('outputFileType', 'inline'))
    if rng.random() < .2:
        pairs.append(('outputMediaOrientation', 'landscape'))
    if rng.random() < .2:
        pairs.append(('outputMediaAspectRatio', '16:9'))
    if rng.random() < .3:
        pairs.append(('customOptions', arr([('foo', 'bar'), ('n', 1)])))
    return arr(pairs)


def model_req_program(rng, method):
    if method == 'getJsonSchema':
        return {'ai_http': 1, 'ops': [['static', 'ModelRequirements', 'getJsonSchema']]}
    if method == 'fromArray':
        caps = seq([rng.choice(['text_generation', 'chat_history', 'bad']) for _ in range(rng.choice([0, 1, 2]))])
        opts = seq([arr([('name', rng.choice(['temperature', 'maxTokens'])), ('value', rng.choice([0.5, 100]))])
                    for _ in range(rng.choice([0, 1]))])
        d = arr([('requiredCapabilities', caps), ('requiredOptions', opts)])
        if rng.random() < .2:
            d = rng.choice([arr([]), hx('x'), None, arr([('requiredCapabilities', 'bad'), ('requiredOptions', seq([]))])])
        return {'ai_http': 1, 'ops': [['staticto', 'mr', 'ModelRequirements', 'fromArray', d],
                                      ['static', 'ModelRequirements', 'isArrayShape', d], ['call', 'mr', 'toArray']]}
    if method == 'toRequiredOptions':
        ops = [['staticto', 'mc', 'ModelConfig', 'fromArray', build_mc_arr(rng)],
               ['static', 'ModelRequirements', 'toRequiredOptions', {'ref': 'mc'} if rng.random() < .9 else None]]
        return {'ai_http': 1, 'ops': ops}
    if method == 'includeInRequiredOptions':
        ops = [['new', 'ro1', 'RequiredOption', ai_enum(OPT_ENUM, 'temperature'), 0.5],
               ['new', 'ro2', 'RequiredOption', ai_enum(OPT_ENUM, rng.choice(['temperature', 'maxTokens'])), 0.8],
               ['static', 'ModelRequirements', 'includeInRequiredOptions',
                seq([{'ref': 'ro1'}]) if rng.random() < .9 else None,
                {'ref': 'ro2'} if rng.random() < .9 else None]]
        return {'ai_http': 1, 'ops': ops}
    if method == 'fromPromptData':
        ops = [['staticto', 'mc', 'ModelConfig', 'fromArray', build_mc_arr(rng)]]
        msgs = []
        for i in range(rng.choice([0, 1, 2])):
            mname = f'msg{i}'
            parts = []
            for j in range(rng.choice([1, 2])):
                pname = f'{mname}_p{j}'
                kind = rng.choice(['text', 'img', 'aud', 'vid', 'doc', 'fc', 'fr'])
                if kind == 'text':
                    ops.append(['new', pname, 'MessagePart', hx('hi')])
                elif kind == 'img':
                    ops.append(['new', pname + '_f', 'File', hx('https://example.com/a.png')])
                    ops.append(['new', pname, 'MessagePart', {'ref': pname + '_f'}])
                elif kind == 'aud':
                    ops.append(['new', pname + '_f', 'File', hx('https://example.com/a.mp3')])
                    ops.append(['new', pname, 'MessagePart', {'ref': pname + '_f'}])
                elif kind == 'vid':
                    ops.append(['new', pname + '_f', 'File', hx('https://example.com/a.mp4')])
                    ops.append(['new', pname, 'MessagePart', {'ref': pname + '_f'}])
                elif kind == 'doc':
                    ops.append(['new', pname + '_f', 'File', hx('https://example.com/a.pdf')])
                    ops.append(['new', pname, 'MessagePart', {'ref': pname + '_f'}])
                elif kind == 'fc':
                    ops.append(['new', pname + '_fc', 'FunctionCall', hx('1'), hx('fn')])
                    ops.append(['new', pname, 'MessagePart', {'ref': pname + '_fc'}])
                else:
                    ops.append(['new', pname + '_fr', 'FunctionResponse', hx('1'), hx('fn'), hx('ok')])
                    ops.append(['new', pname, 'MessagePart', {'ref': pname + '_fr'}])
                parts.append({'ref': pname})
            role = 'model' if any('fc' in str(op) for op in ops[-3:]) else 'user'
            ops.append(['new', mname, 'Message', ai_enum(ROLE_ENUM, role), seq(parts)])
            msgs.append({'ref': mname})
        ops.append(['staticto', 'mr', 'ModelRequirements', 'fromPromptData',
                    ai_enum(CAP_ENUM, rng.choice(['text_generation', 'image_generation'])),
                    seq(msgs), {'ref': 'mc'}])
        ops.append(['call', 'mr', 'toArray'])
        return {'ai_http': 1, 'ops': ops}
    ops = [['new', 'ro', 'RequiredOption', ai_enum(OPT_ENUM, rng.choice(['temperature', 'maxTokens'])),
            rng.choice([0.5, 100, True])]]
    caps_list = seq([ai_enum(CAP_ENUM, rng.choice(['text_generation', 'chat_history']))]) if rng.random() < .85 else arr([('k', ai_enum(CAP_ENUM, 'text_generation'))])
    opts_list = seq([{'ref': 'ro'}]) if rng.random() < .85 else arr([('k', {'ref': 'ro'})])
    ops.append(['new', 'mr', 'ModelRequirements', caps_list, opts_list])
    if method == 'areMetBy':
        ops.append(['new', 'so', 'SupportedOption', ai_enum(OPT_ENUM, rng.choice(['temperature', 'maxTokens'])),
                    rng.choice([None, seq([0.5, 0.7]), seq([100])])])
        ops.append(['new', 'mm', 'ModelMetadata', hx('m1'), hx('M'),
                    seq([ai_enum(CAP_ENUM, rng.choice(['text_generation', 'chat_history']))]),
                    seq([{'ref': 'so'}])])
        ops.append(['call', 'mr', 'areMetBy', {'ref': 'mm'} if rng.random() < .9 else None])
    elif method != '__construct':
        ops.append(['call', 'mr', method])
    ops.append(['call', 'mr', 'toArray'])
    return {'ai_http': 1, 'ops': ops}


def msg_builder_program(rng, method):
    ops = []
    init_kind = rng.choice(['none', 'str', 'empty_str', 'part', 'file', 'fc', 'fr', 'arr_ok', 'arr_bad', 'int'])
    role = rng.choice([None, ai_enum(ROLE_ENUM, 'user'), ai_enum(ROLE_ENUM, 'model')])
    if init_kind == 'none':
        ops.append(['new', 'b', 'MessageBuilder', None, role])
    elif init_kind == 'str':
        ops.append(['new', 'b', 'MessageBuilder', hx('hello'), role])
    elif init_kind == 'empty_str':
        ops.append(['new', 'b', 'MessageBuilder', hx('   '), role])
    elif init_kind == 'part':
        ops.append(['new', 'p0', 'MessagePart', hx('p0')])
        ops.append(['new', 'b', 'MessageBuilder', {'ref': 'p0'}, role])
    elif init_kind == 'file':
        ops.append(['new', 'f0', 'File', hx('https://example.com/a.png')])
        ops.append(['new', 'b', 'MessageBuilder', {'ref': 'f0'}, role])
    elif init_kind == 'fc':
        ops.append(['new', 'fc0', 'FunctionCall', hx('1'), hx('fn')])
        ops.append(['new', 'b', 'MessageBuilder', {'ref': 'fc0'}, role])
    elif init_kind == 'fr':
        ops.append(['new', 'fr0', 'FunctionResponse', hx('1'), hx('fn'), hx('ok')])
        ops.append(['new', 'b', 'MessageBuilder', {'ref': 'fr0'}, role])
    elif init_kind == 'arr_ok':
        ops.append(['new', 'b', 'MessageBuilder', arr([('text', 'from-arr')]), role])
    elif init_kind == 'arr_bad':
        ops.append(['new', 'b', 'MessageBuilder', arr([('nope', 1)]), role])
    else:
        ops.append(['new', 'b', 'MessageBuilder', 42, role])
    if method == '__clone':
        ops.extend([['clone', 'b2', 'b'], ['call', 'b2', 'usingUserRole'], ['call', 'b2', 'get']])
    elif method == 'usingRole':
        ops.append(['call', 'b', 'usingRole', rng.choice([ai_enum(ROLE_ENUM, 'user'), ai_enum(ROLE_ENUM, 'model'), None])])
    elif method in ('usingUserRole', 'usingModelRole'):
        ops.append(['call', 'b', method])
    elif method == 'withText':
        ops.append(['call', 'b', 'withText', rng.choice([hx('world'), hx(''), hx(' \t\n '), None, 123])])
    elif method == 'withFile':
        if rng.random() < .4:
            ops.append(['new', 'f1', 'File', hx('https://example.com/b.png')])
            ops.append(['call', 'b', 'withFile', {'ref': 'f1'}])
        else:
            ops.append(['call', 'b', 'withFile', rng.choice([hx('https://example.com/b.png'), hx('data:text/plain;base64,aGk='), hx('bad'), 123]), rng.choice([None, hx('image/png')])])
    elif method == 'withFunctionCall':
        ops.append(['new', 'fc1', 'FunctionCall', hx('2'), hx('g')])
        ops.append(['call', 'b', 'withFunctionCall', {'ref': 'fc1'} if rng.random() < .85 else None])
    elif method == 'withFunctionResponse':
        ops.append(['new', 'fr1', 'FunctionResponse', hx('2'), hx('g'), hx('r')])
        ops.append(['call', 'b', 'withFunctionResponse', {'ref': 'fr1'} if rng.random() < .85 else None])
    elif method == 'withMessageParts':
        ops.append(['new', 'mp1', 'MessagePart', hx('a')])
        ops.append(['new', 'mp2', 'MessagePart', hx('b')])
        ops.append(['call', 'b', 'withMessageParts', {'ref': 'mp1'}, {'ref': 'mp2'} if rng.random() < .85 else None])
    ops.append(['call', 'b', 'get'])
    return {'ai_http': 1, 'ops': ops}


def before_event_program(rng, method):
    ops = [['new', 'dm', 'DummyModel', hx('m1')]]
    msgs = []
    for i in range(rng.choice([0, 1, 2])):
        if rng.random() < .15:
            msgs.append(None)
        else:
            build_msg(rng, f'em{i}', ops, cls='UserMessage')
            msgs.append({'ref': f'em{i}'})
    cap = rng.choice([None, ai_enum(CAP_ENUM, 'text_generation'), hx('bad')])
    ops.append(['new', 'ev', 'BeforeGenerateResultEvent',
                seq(msgs) if rng.random() < .9 else hx('bad'),
                {'ref': 'dm'} if rng.random() < .9 else None,
                cap])
    if method == '__clone':
        ops.extend([['clone', 'ev2', 'ev'], ['call', 'ev2', 'getMessages'], ['call', 'ev', 'getModel']])
    elif method != '__construct':
        ops.append(['call', 'ev', method])
    return {'ai_http': 1, 'ops': ops}


def after_event_program(rng, method):
    ops = [['new', 'dm', 'DummyModel', hx('m1')]]
    msgs = []
    for i in range(rng.choice([0, 1])):
        build_msg(rng, f'em{i}', ops, cls='UserMessage')
        msgs.append({'ref': f'em{i}'})
    build_result(rng, 'res', ops)
    cap = rng.choice([None, ai_enum(CAP_ENUM, 'text_generation')])
    ops.append(['new', 'ev', 'AfterGenerateResultEvent',
                seq(msgs) if rng.random() < .9 else hx('bad'),
                {'ref': 'dm'} if rng.random() < .9 else None,
                cap,
                {'ref': 'res'} if rng.random() < .9 else None])
    if method == '__clone':
        ops.extend([['clone', 'ev2', 'ev'], ['call', 'ev2', 'getResult'], ['call', 'ev', 'getModel']])
    elif method != '__construct':
        ops.append(['call', 'ev', method])
    return {'ai_http': 1, 'ops': ops}



# ---- PromptBuilder -------------------------------------------------------------

MODALITY_ENUM = AI_NS + 'Messages\\Enums\\ModalityEnum'
FILETYPE_ENUM = AI_NS + 'Files\\Enums\\FileTypeEnum'
ORIENT_ENUM = AI_NS + 'Files\\Enums\\MediaOrientationEnum'


def pb_prompt(rng, ops):
    """Builder constructor prompt argument (creating helper objects as needed)."""
    k = rng.choice(['none', 'text', 'blank', 'part', 'msg', 'msgs', 'arr_msg', 'arr_part', 'parts', 'bad', 'bad_arr', 'empty_arr'])
    if k == 'none':
        return None
    if k == 'text':
        return hx(rng.choice(['hello', 'multi\nline']))
    if k == 'blank':
        return hx('  ')
    if k == 'part':
        build_part(rng, 'ip', ops, force_kind=rng.choice(['text', 'file', 'fc']))
        return {'ref': 'ip'}
    if k == 'msg':
        build_msg(rng, 'im', ops, cls=rng.choice(['Message', 'UserMessage', 'ModelMessage']))
        return {'ref': 'im'}
    if k == 'msgs':
        names = []
        for i in range(rng.randint(1, 3)):
            build_msg(rng, f'im{i}', ops, cls=rng.choice(['Message', 'UserMessage', 'ModelMessage']))
            names.append({'ref': f'im{i}'})
        return seq(names)
    if k == 'arr_msg':
        return arr([('role', rng.choice([hx('user'), hx('model'), hx('bogus')])),
                    ('parts', seq([arr([('text', hx('t'))])]))])
    if k == 'arr_part':
        return arr([('text', hx('from-part-arr'))])
    if k == 'parts':
        build_part(rng, 'ip0', ops, force_kind='text')
        return seq([hx('plain'), {'ref': 'ip0'}, arr([('text', hx('arr'))])][:rng.randint(1, 3)])
    if k == 'bad_arr':
        return rng.choice([seq([5]), seq([hx('a'), None]), arr([('x', 1)]), seq([arr([('nope', 1)])])])
    if k == 'empty_arr':
        return seq([])
    return rng.choice([5, True, 1.5])


def pb_new(rng, ops, name='pb'):
    ops.append(['new', 'reg', 'ProviderRegistry'])
    prompt = pb_prompt(rng, ops)
    args = [{'ref': 'reg'} if rng.random() < .96 else rng.choice([None, hx('x')]), prompt]
    if rng.random() < .3:
        ops.append(['new', 'disp', 'DummyDispatcher'])
        args.append({'ref': 'disp'} if rng.random() < .85 else hx('bad'))
    ops.append(['new', name, 'PromptBuilder'] + args)


def pb_value(rng):
    return rng.choice([hx('x'), hx(''), 5, 1.5, None, True, hx('12'), hx('0.5'), -1, 0])


def pb_int(rng):
    return rng.choice([1, 5, 100, 0, -1, hx('7'), 2.0, 2.5, None, hx('abc'), True, seq([])])


def pb_float(rng):
    return rng.choice([0.5, 1, 0, 1.5, 2, -0.1, hx('0.7'), None, hx('x'), True, seq([])])


def pb_modalities(rng, n=None):
    out = []
    for _ in range(n if n is not None else rng.randint(0, 3)):
        out.append(ai_enum(MODALITY_ENUM, rng.choice(['text', 'image', 'audio', 'video', 'document'])))
    if rng.random() < .08:
        out.append(rng.choice([hx('text'), None, 5]))
    return out


def pb_msg_refs(rng, ops, prefix='h'):
    refs = []
    for i in range(rng.randint(0, 3)):
        build_msg(rng, f'{prefix}{i}', ops, cls=rng.choice(['Message', 'UserMessage', 'ModelMessage']))
        refs.append({'ref': f'{prefix}{i}'})
    if rng.random() < .1:
        refs.append(rng.choice([None, hx('x')]))
    return refs


def pb_pref(rng, ops):
    k = rng.choice(['str', 'str', 'pad', 'empty', 'tuple', 'tuple', 'model', 'bad', 'badtuple', 'int'])
    if k == 'str':
        return hx(rng.choice(['gpt-x', 'claude']))
    if k == 'pad':
        return hx('  spaced  ')
    if k == 'empty':
        return hx(rng.choice(['', '   ']))
    if k == 'tuple':
        return seq([hx(rng.choice(['openai', ' p '])), hx(rng.choice(['m1', ' m2 ']))])
    if k == 'badtuple':
        return rng.choice([seq([hx('a')]), seq([hx('a'), hx('b'), hx('c')]), arr([('x', hx('a')), ('y', hx('b'))]),
                           seq([hx(''), hx('b')]), seq([hx('a'), 5]), seq([None, hx('m')])])
    if k == 'model':
        ops.append(['new', 'dm', 'DummyModel', hx(rng.choice(['dm-1', 'dm-2']))])
        return {'ref': 'dm'}
    if k == 'int':
        return rng.choice([5, None, True, 1.5])
    return rng.choice([5, None])


def pb_program(rng, method):
    ops = []
    pb_new(rng, ops)
    call = lambda m, *a: ops.append(['call', 'pb', m] + list(a))
    probes = True
    if method == '__construct':
        pass
    elif method == '__clone':
        ops.append(['clone', 'pb2', 'pb'])
        ops.append(['call', 'pb2', 'withText', hx('extra')])
        ops.append(['call', 'pb', 'validateMessages'])
    elif method == 'withText':
        for _ in range(rng.randint(1, 3)):
            call('withText', rng.choice([hx('w'), hx(''), hx(' '), None, 5, seq([])]))
    elif method == 'withFile':
        for _ in range(rng.randint(1, 2)):
            if rng.random() < .4:
                ops.append(['new', 'wf', 'File', hx('https://example.com/b.png')])
                call('withFile', {'ref': 'wf'}, rng.choice([None, hx('image/png')]))
            else:
                call('withFile', rng.choice([hx('https://example.com/b.png'), hx('data:text/plain;base64,aGk='), hx('bad file'), 123, None]),
                     rng.choice([None, hx('image/png'), hx('bad'), 5]))
    elif method == 'withFunctionResponse':
        ops.append(['new', 'fr', 'FunctionResponse', hx('1'), hx('fn'), hx('ok')])
        call('withFunctionResponse', rng.choice([{'ref': 'fr'}] * 4 + [None, hx('x')]))
    elif method == 'withMessageParts':
        names = []
        for i in range(rng.randint(0, 3)):
            build_part(rng, f'mp{i}', ops, force_kind=rng.choice(['text', 'file', 'fc', 'fr']))
            names.append({'ref': f'mp{i}'})
        if rng.random() < .1:
            names.append(rng.choice([None, hx('x')]))
        call('withMessageParts', *names)
    elif method == 'withHistory':
        call('withHistory', *pb_msg_refs(rng, ops))
    elif method == 'usingModel':
        ops.append(['new', 'dm', 'DummyModel', hx('dm-1')])
        if rng.random() < .5:
            call('usingMaxTokens', rng.choice([10, 20]))
        call('usingModel', rng.choice([{'ref': 'dm'}] * 4 + [None, hx('x')]))
    elif method == 'usingModelPreference':
        call('usingModelPreference', *[pb_pref(rng, ops) for _ in range(rng.choice([0, 1, 1, 2, 3]))])
    elif method == 'usingModelConfig':
        ops.append(['staticto', 'mc', 'ModelConfig', 'fromArray', build_mc_arr(rng)])
        if rng.random() < .5:
            call('usingTemperature', rng.choice([0.1, 0.9]))
        call('usingModelConfig', rng.choice([{'ref': 'mc'}] * 5 + [None, hx('x')]))
    elif method == 'usingProvider':
        call('usingProvider', rng.choice([hx('openai'), hx(''), 5, None, True, seq([])]))
    elif method == 'usingSystemInstruction':
        call('usingSystemInstruction', pb_value(rng))
    elif method in ('usingMaxTokens', 'usingTopK', 'usingCandidateCount'):
        call(method, pb_int(rng))
    elif method in ('usingTemperature', 'usingTopP', 'usingPresencePenalty', 'usingFrequencyPenalty'):
        call(method, pb_float(rng))
    elif method == 'usingStopSequences':
        call('usingStopSequences', *[rng.choice([hx('END'), hx(''), 5, None, True]) if rng.random() < .8 else hx('STOP')
                                     for _ in range(rng.randint(0, 3))])
    elif method == 'usingFunctionDeclarations':
        names = []
        for i in range(rng.randint(0, 2)):
            ops.append(['new', f'fd{i}', 'FunctionDeclaration', hx(f'fn{i}'), hx('desc'),
                        rng.choice([None, arr([('type', hx('object'))])])])
            names.append({'ref': f'fd{i}'})
        if rng.random() < .1:
            names.append(rng.choice([None, hx('x')]))
        call('usingFunctionDeclarations', *names)
    elif method == 'usingWebSearch':
        ops.append(['new', 'ws', 'WebSearch', rng.choice([None, seq([hx('a.com')])]), rng.choice([None, seq([hx('b.com')])])])
        call('usingWebSearch', rng.choice([{'ref': 'ws'}] * 4 + [None, hx('x')]))
    elif method == 'usingRequestOptions':
        ops.append(['new', 'ro', 'RequestOptions'])
        ops.append(['call', 'ro', 'setTimeout', rng.choice([1.5, 3, None])])
        call('usingRequestOptions', rng.choice([{'ref': 'ro'}] * 4 + [None, hx('x')]))
    elif method == 'usingTopLogprobs':
        for _ in range(rng.randint(1, 2)):
            call('usingTopLogprobs', *rng.choice([[], [None], [3], [hx('4')], [-1], [hx('x')], [2.5]]))
    elif method == 'asOutputMimeType':
        call('asOutputMimeType', rng.choice([hx('application/json'), hx('text/plain'), hx('image/png'), hx('bad'), hx(''), 5, None]))
    elif method == 'asOutputSchema':
        call('asOutputSchema', rng.choice([arr([('type', hx('object'))]), arr([]), seq([]), hx('x'), None]))
    elif method == 'asOutputModalities':
        call('asOutputModalities', *pb_modalities(rng))
    elif method == 'asOutputFileType':
        call('asOutputFileType', rng.choice([ai_enum(FILETYPE_ENUM, 'inline'), ai_enum(FILETYPE_ENUM, 'remote'), hx('inline'), None]))
    elif method == 'asOutputMediaOrientation':
        call('asOutputMediaOrientation', rng.choice([ai_enum(ORIENT_ENUM, 'square'), ai_enum(ORIENT_ENUM, 'landscape'),
                                                    ai_enum(ORIENT_ENUM, 'portrait'), hx('square'), None]))
        if rng.random() < .5:
            call('asOutputMediaAspectRatio', rng.choice([hx('1:1'), hx('16:9'), hx('9:16'), hx('4:3')]))
    elif method == 'asOutputMediaAspectRatio':
        if rng.random() < .4:
            call('asOutputMediaOrientation', ai_enum(ORIENT_ENUM, rng.choice(['square', 'landscape', 'portrait'])))
        call('asOutputMediaAspectRatio', rng.choice([hx('1:1'), hx('16:9'), hx('9:16'), hx('bad'), hx(''), hx('3:2'), 5, None]))
    elif method == 'asOutputSpeechVoice':
        call('asOutputSpeechVoice', pb_value(rng))
    elif method == 'asJsonResponse':
        call('asJsonResponse', *rng.choice([[], [None], [arr([('type', hx('object'))])], [arr([])], [hx('x')], [5]]))
    elif method == 'inferCapabilityFromOutputModalities':
        if rng.random() < .85:
            call('asOutputModalities', *pb_modalities(rng, rng.choice([0, 1, 1, 1, 2])))
        call('inferCapabilityFromOutputModalities')
    elif method == 'appendPartToMessages':
        for i in range(rng.randint(1, 3)):
            build_part(rng, f'ap{i}', ops, force_kind=rng.choice(['text', 'file', 'fc', 'fr']))
            call('appendPartToMessages', {'ref': f'ap{i}'} if rng.random() < .93 else rng.choice([None, hx('x')]))
    elif method == 'normalizePreferenceIdentifier':
        for _ in range(rng.randint(1, 3)):
            call(method, *rng.choice([[hx('m')], [hx('  m  ')], [hx('')], [hx('  ')], [None], [5], [hx(''), hx('custom msg')],
                                      [None, hx('other')], [hx('x'), 5]]))
    elif method == 'createProviderModelPreferenceKey':
        call(method, rng.choice([hx('p'), 5, None]), rng.choice([hx('m'), hx(''), 7, None]))
    elif method == 'createModelPreferenceKey':
        call(method, rng.choice([hx('m'), hx(''), 7, None, True]))
    elif method == 'parseMessage':
        inp = pb_prompt(rng, ops)
        call('parseMessage', inp, rng.choice([ai_enum(ROLE_ENUM, 'user'), ai_enum(ROLE_ENUM, 'model'), ai_enum(ROLE_ENUM, 'user'), hx('user'), None]))
    elif method == 'validateMessages':
        k = rng.random()
        if k < .35:
            call('withHistory', *pb_msg_refs(rng, ops, 'vh'))
        elif k < .6:
            call('withText', hx('more'))
    elif method == 'isMessagesList':
        refs = pb_msg_refs(rng, ops, 'ml')
        call('isMessagesList', rng.choice([seq(refs), seq(refs), seq([]), arr([('k', refs[0] if refs else 1)]), hx('x'), None, seq([hx('a')]), 5]))
    elif method == 'includeOutputModalities':
        if rng.random() < .6:
            call('asOutputModalities', *pb_modalities(rng, rng.choice([1, 2, 3])))
        call('includeOutputModalities', *pb_modalities(rng))
    if probes:
        call('validateMessages')
    return {'ai_http': 1, 'ops': ops}



# ---- SimplePie\HTTP\RawTextResponse / Psr7Response ----------------------------

HDR_NAMES = ['Content-Type', 'content-type', 'X-Test', 'x-test', 'Location', 'ACCEPT', 'accept', '123', 'a b', '']


def sp_name(rng):
    return rng.choice([hx(n) for n in HDR_NAMES] + [5, None, True, seq([])])


def sp_value(rng):
    return rng.choice([hx('v'), hx('a, b'), hx(''), 5, 1.5, True, None, seq([hx('x'), hx('y')]), seq([]),
                       arr([('k', hx('v'))]), seq([5, hx('z')])])


def raw_text_program(rng, method):
    ops = [['new', 'r', 'RawTextResponse', rng.choice([hx('<rss/>'), hx(''), hx('body\nx'), 5, None]) if rng.random() < .1 else hx('<rss/>'),
            rng.choice([hx('/tmp/feed.xml'), hx('http://x/y'), hx(''), 7]) if rng.random() < .15 else hx('/tmp/feed.xml')]]
    for i in range(rng.randint(0, 3)):
        ops.append(['callto', 'r', 'r', 'with_header', sp_name(rng), sp_value(rng)])
    if method == 'with_header':
        ops.append(['callto', 'r2', 'r', 'with_header', sp_name(rng), sp_value(rng)])
        ops.append(['call', 'r2', 'get_headers'])
        ops.append(['call', 'r', 'get_headers'])
    elif method in ('has_header', 'get_header', 'get_header_line'):
        for _ in range(rng.randint(1, 4)):
            ops.append(['call', 'r', method, sp_name(rng)])
    elif method != '__construct':
        ops.append(['call', 'r', method])
    return {'ai_http': 1, 'ops': ops}


def psr7_response_program(rng, method):
    st = rng.choice([200, 200, 301, 404, 500, 204])
    hdrs = arr([(rng.choice(['Content-Type', 'x-test', 'Location', 'X-Empty']), seq([hx(v) for v in rng.choice([['a'], ['a', 'b'], ['text/html']])]))
                for _ in range(rng.randint(0, 3))])
    resp = {'psr_response': [st, hdrs, rng.choice([hx('<feed/>'), hx(''), hx('payload')])]}
    if rng.random() < .1:
        resp = rng.choice([{'psr_response_plain': 1}, None, hx('x')])
    ops = [['new', 'r', 'Psr7Response', resp, rng.choice([hx('http://perm/'), hx(''), 5]) if rng.random() < .1 else hx('http://perm/'),
            hx('http://req/') if rng.random() < .9 else rng.choice([None, 7])]]
    if method == 'with_header':
        for _ in range(rng.randint(1, 3)):
            ops.append(['callto', 'r2', 'r', 'with_header', rng.choice([hx(n) for n in HDR_NAMES[:8]] + [5, None]),
                        rng.choice([hx('v'), seq([hx('a'), hx('b')]), hx(''), 5, None, seq([]), arr([('k', hx('v'))])])])
            ops.append(['call', 'r2', 'get_headers'])
        ops.append(['call', 'r', 'get_headers'])
    elif method in ('has_header', 'get_header', 'get_header_line'):
        for _ in range(rng.randint(1, 4)):
            ops.append(['call', 'r', method, rng.choice([hx(n) for n in HDR_NAMES[:8]] + [5, None, hx('X-Empty')])])
    elif method != '__construct':
        ops.append(['call', 'r', method])
    return {'ai_http': 1, 'ops': ops}



# ---- SimplePie\File ---------------------------------------------------------------

SP_FILES = {'feed.xml': hx('<?xml version="1.0"?><rss/>'), 'ws.xml': hx(' \n\t<rss/>'), 'vt.xml': hx('\x0b\x0c<a/>'),
            'nel.xml': hx(b'\x85<a/>'), 'plain.txt': hx('no angle bracket here'), 'empty.xml': hx(''),
            'ws_only.xml': hx('   \n'), 'two.xml': hx('\n\n  <a/>  <b/>')}


def sp_ctor_url(rng):
    return rng.choice([{'tmp_path': n} for n in SP_FILES] + [hx('/nonexistent/wprs.xml'), hx(''), hx('0'), 5, None, True, hx('relative/none.xml')])


def sp_headers_value(rng):
    return rng.choice([hx('v'), hx('a, b ,c'), hx(''), seq([hx('x'), hx('y')]), 5, None, seq([]), hx(',')])


def sp_file_ops(rng, name='f'):
    """Ops producing SpFile `name`; the file comes from a constructor or fromResponse()."""
    ops = []
    if rng.random() < .45:
        args = [sp_ctor_url(rng)]
        if rng.random() < .3:
            args += [rng.choice([5, 10, hx('3'), None, hx('x')]), rng.choice([2, 5])]
            if rng.random() < .5:
                args += [rng.choice([None, seq([]), arr([('A', hx('b'))]), hx('x')]), rng.choice([None, hx('UA'), 5])]
        ops.append(['new', name, 'SpFile'] + args)
    else:
        if rng.random() < .6:
            ops.append(['new', 'src', 'RawTextResponse', rng.choice([hx('<rss/>'), hx(''), hx('b')]), rng.choice([hx('http://x/feed'), hx('/p')])])
            for _ in range(rng.randint(0, 3)):
                ops.append(['callto', 'src', 'src', 'with_header', rng.choice([hx(n) for n in HDR_NAMES[:7]]),
                            rng.choice([hx('v'), seq([hx('a'), hx('b')]), seq([hx('x, y')]), seq([]), 5])])
        else:
            hdrs = arr([(rng.choice(['Content-Type', 'x-test', 'Location']), seq([hx(v) for v in rng.choice([['a'], ['a', 'b'], ['t/h']])]))
                        for _ in range(rng.randint(0, 3))])
            ops.append(['new', 'src', 'Psr7Response', {'psr_response': [rng.choice([200, 301, 404]), hdrs, hx('<feed/>')]},
                        hx('http://perm/'), hx('http://req/')])
        ops.append(['staticto', name, 'SpFile', 'fromResponse', {'ref': 'src'} if rng.random() < .93 else rng.choice([None, hx('x')])])
    return ops


def sp_file_program(rng, method):
    ops = sp_file_ops(rng)
    nm = lambda: rng.choice([hx(n) for n in HDR_NAMES[:8]] + [5, None, hx('X-Test')])
    if method == 'with_header':
        for _ in range(rng.randint(1, 3)):
            ops.append(['callto', 'f', 'f', 'with_header', nm(), sp_headers_value(rng)])
        ops.append(['call', 'f', 'get_headers'])
    elif method in ('has_header', 'get_header', 'get_header_line'):
        if rng.random() < .5:
            ops.append(['callto', 'f', 'f', 'with_header', hx('X-Test'), sp_headers_value(rng)])
        for _ in range(rng.randint(1, 4)):
            ops.append(['call', 'f', method, nm()])
    elif method == 'set_headers':
        d = rng.choice([arr([('a', seq([hx('1'), hx('2')])), ('B', seq([hx('x')]))]), arr([]), arr([('a', hx('str'))]), hx('x'), None,
                        arr([('a', seq([5, None, True]))])])
        ops.append(['call', 'f', 'set_headers', d])
        ops.append(['call', 'f', 'get_headers'])
    elif method == 'flatten_headers':
        d = rng.choice([arr([('a', seq([hx('1'), hx('2')])), ('B', seq([hx('x')]))]), arr([]), arr([('a', hx('s'))]), hx('x'), None])
        ops.append(['call', 'f', 'flatten_headers', d])
    elif method == 'maybe_update_headers':
        ops.append(['call', 'f', 'maybe_update_headers'])
        ops.append(['call', 'f', 'get_headers'])
    elif method == 'fromResponse':
        pass
    elif method != '__construct':
        ops.append(['call', 'f', method])
    return {'ai_http': 1, 'ops': ops, 'files': SP_FILES}



# ---- SimplePie\Registry / Sanitize -----------------------------------------------

SP_TYPES = ['SimplePie\\Cache', 'SimplePie\\Locator', 'SimplePie\\Parser', 'SimplePie\\File', 'SimplePie\\Sanitize', 'SimplePie\\Item',
            'SimplePie\\Author', 'SimplePie\\Category', 'SimplePie\\Enclosure', 'SimplePie\\Caption', 'SimplePie\\Copyright',
            'SimplePie\\Credit', 'SimplePie\\Rating', 'SimplePie\\Restriction', 'SimplePie\\Content\\Type\\Sniffer', 'SimplePie\\Source',
            'SimplePie\\Misc', 'SimplePie\\XML\\Declaration\\Parser', 'SimplePie\\Parse\\Date']
SP_LEGACY = ['Cache', 'Locator', 'Parser', 'File', 'Sanitize', 'Item', 'Author', 'Category', 'Enclosure', 'Caption', 'Copyright', 'Credit',
             'Rating', 'Restriction', 'Content_Type_Sniffer', 'Source', 'Misc', 'XML_Declaration_Parser', 'Parse_Date']
SP_SUBS = ['Wprs_Sp_Sub_' + n for n in ['Cache', 'Locator', 'Parser', 'File', 'Sanitize', 'Item', 'Author', 'Category', 'Enclosure', 'Caption',
                                         'Copyright', 'Credit', 'Rating', 'Restriction', 'Sniffer', 'Source', 'Misc', 'DeclarationParser', 'Date']]


def sp_type(rng):
    return rng.choice([hx(t) for t in SP_TYPES] * 2 + [hx(t) for t in SP_LEGACY] + [hx('bogus'), hx(''), 5, None, hx('simplepie\\author')])


def sp_class(rng):
    return rng.choice([hx(c) for c in SP_SUBS] * 3 + [hx(t) for t in SP_TYPES[:6]] + [hx('stdClass'), hx('ArrayObject'), hx('NoSuchClass'),
                                                                                          hx(''), hx('\\' + SP_SUBS[6]), hx(SP_SUBS[6].lower()), 5, None])


def sp_registry_program(rng, method):
    ops = [['new', 'g', 'SpRegistry']]
    if method == 'register':
        for _ in range(rng.randint(1, 5)):
            i = rng.randrange(len(SP_TYPES))
            if rng.random() < .6:
                ops.append(['call', 'g', 'register', hx(SP_TYPES[i]) if rng.random() < .6 else hx(SP_LEGACY[i]), hx(SP_SUBS[i]) if rng.random() < .8 else sp_class(rng),
                            *([rng.choice([True, False, 1, hx('x'), None])] if rng.random() < .4 else [])])
            else:
                ops.append(['call', 'g', 'register', sp_type(rng), sp_class(rng), *([True] if rng.random() < .3 else [])])
    elif method == 'get_class':
        for _ in range(rng.randint(0, 3)):
            i = rng.randrange(len(SP_TYPES))
            ops.append(['call', 'g', 'register', hx(SP_TYPES[i]), hx(SP_SUBS[i])])
        for _ in range(rng.randint(1, 4)):
            ops.append(['call', 'g', 'get_class', sp_type(rng)])
    elif method == 'create':
        for _ in range(rng.randint(1, 3)):
            t = rng.choice([hx('SimplePie\\Author'), hx('Author'), hx('SimplePie\\Category'), hx('Category'), hx('SimplePie\\Caption'),
                            hx('SimplePie\\Credit'), hx('SimplePie\\Rating'), hx('SimplePie\\Restriction'), hx('SimplePie\\Copyright'),
                            hx('SimplePie\\Sanitize'), hx('Sanitize'), hx('bogus'), hx(''), 5])
            params = rng.choice([[], [seq([hx('N'), hx('http://l'), hx('e@x')])], [seq([hx('a')])], [seq([None, None, hx('z')])], [hx('x')], [seq([seq([])])], []])
            ops.append(['call', 'g', 'create', t, *params])
    return {'ai_http': 1, 'ops': ops}


def sp_domains(rng):
    pool = ['example.com', 'www.example.com', 'a.b.example.org', ' padded.com ', '.dot.com.', 'EXAMPLE.COM', 'com', '', '1.2.3', '123', 'a..b', '*.x.com', 'x.com\n']
    items = [hx(rng.choice(pool)) for _ in range(rng.randint(0, 4))]
    if rng.random() < .08:
        items.append(rng.choice([5, None, seq([])]))
    return seq(items)


def sp_sanitize_program(rng, method):
    ops = [['new', 's', 'SpSanitize']]
    call = lambda m, *a: ops.append(['call', 's', m, *a])
    if rng.random() < .3 and method != '__construct':
        call('set_https_domains', sp_domains(rng))
    if method == '__construct':
        pass
    elif method == 'remove_div':
        for _ in range(rng.randint(1, 2)):
            call('remove_div', *rng.choice([[], [True], [False], [0], [hx('0')], [hx('x')], [None], [seq([])], [1.5]]))
    elif method == 'set_image_handler':
        call('set_image_handler', *rng.choice([[], [hx('http://img/?u=')], [hx('')], [hx('0')], [False], [True], [5], [0], [None], [1.5]]))
    elif method == 'set_registry':
        ops.append(['new', 'g', 'SpRegistry'])
        if rng.random() < .5:
            ops.append(['call', 'g', 'register', hx('SimplePie\\Author'), hx('Wprs_Sp_Sub_Author')])
        call('set_registry', rng.choice([{'ref': 'g'}] * 4 + [None, hx('x')]))
    elif method == 'pass_cache_data':
        args = [rng.choice([True, False, 0, hx('x'), None, seq([])]) if rng.random() < .85 else True,
                rng.choice([hx('./cache'), hx('/tmp/c'), hx(''), hx('0'), 5, None]),
                rng.choice([hx('md5'), hx('sha1'), hx(''), 5, None, seq([]), hx('strtolower')]),
                rng.choice([hx('SimplePie\\Cache'), hx('x'), 5, None]),
                rng.choice([None, None, hx('x')])]
        call('pass_cache_data', *args[:rng.randint(0, 5)])
    elif method == 'pass_file_data':
        args = [rng.choice([hx('SimplePie\\File'), hx('x'), 5, None]), rng.choice([10, 0, 30, hx('5'), None, hx('x'), 2.5, True]),
                rng.choice([hx('UA/1'), hx(''), hx('0'), 5, None]), rng.choice([True, False, 1, None, hx('x')]),
                rng.choice([seq([]), arr([('a', 1)]), None, hx('x')])]
        if rng.random() < .3:
            call('pass_file_data', *args[:rng.randint(0, 5)])
        call('pass_file_data', *args[:rng.randint(0, 5)])
    elif method in ('strip_htmltags', 'strip_attributes', 'rename_attributes'):
        for _ in range(rng.randint(1, 2)):
            call(method, *rng.choice([[], [hx('a,b,c')], [hx('')], [hx('0')], [seq([hx('x'), hx('y')])], [seq([])], [None], [False], [5], [True], [hx('single')],
                                      [arr([('k', hx('v'))])], [hx(',')]]))
    elif method == 'add_attributes':
        call('add_attributes', *rng.choice([[], [arr([('a', arr([('x', hx('y'))]))])], [arr([])], [hx('x')], [None], [seq([])]]))
    elif method in ('encode_instead_of_strip', 'strip_comments'):
        call(method, *rng.choice([[], [True], [False], [1], [hx('x')], [None], [seq([])]]))
    elif method == 'set_output_encoding':
        call(method, *rng.choice([[], [hx('ISO-8859-1')], [hx('')], [5], [None], [seq([])]]))
    elif method == 'set_url_replacements':
        call(method, *rng.choice([[], [None], [arr([('a', hx('href'))])], [arr([])], [hx('x')], [5], [seq([hx('q')])]]))
    elif method == 'set_https_domains':
        for _ in range(rng.randint(1, 2)):
            call(method, rng.choice([sp_domains(rng), sp_domains(rng), seq([]), hx('x'), None]))
    elif method == 'is_https_domain':
        call('set_https_domains', sp_domains(rng))
        for _ in range(rng.randint(1, 4)):
            call(method, rng.choice([hx('example.com'), hx('www.example.com'), hx('sub.www.example.com'), hx('other.org'), hx(''), hx('.example.com.'),
                                     hx('a.b.example.org'), hx('padded.com'), hx('com'), 5, None, hx('1.2.3'), hx('EXAMPLE.com')]))
    elif method == 'https_url':
        call('set_https_domains', sp_domains(rng))
        for _ in range(rng.randint(1, 4)):
            call(method, rng.choice([hx('http://example.com/x'), hx('HTTP://www.example.com/'), hx('http://other.org/'), hx('https://example.com/'),
                                     hx('http://'), hx('http:///path'), hx('http://u:p@example.com:80/p?q#f'), hx('ftp://example.com'), hx(''),
                                     hx('http://padded.com'), hx('http://a.b.example.org/z'), hx('http://exa mple.com/'), hx('http://1.2.3/'),
                                     hx('http://example.com:abc/'), hx('//example.com/'), 5, None]))
    call('strip_htmltags') if False else None
    return {'ai_http': 1, 'ops': ops}


def sp_cache_program(rng, method):
    if method == '__construct':
        return {'ai_http': 1, 'ops': [['new', 'c', 'SpCache']]}
    if method == 'parse_URL':
        urls = [
            'mysql://user:pass@localhost:3306/db?prefix=wp_&a=1&b[0]=x',
            'redis://127.0.0.1:6379?timeout=5',
            'file:///tmp/cache',
            '/var/tmp/simplepie',
            'http:///bad',
            'memcached://host?a=1&a=2',
            '',
            'scheme://host/path#frag',
        ]
        u = rng.choice([hx(x) for x in urls] + [123, None])
        return {'ai_http': 1, 'ops': [['static', 'SpCache', 'parse_URL', u]]}
    ops = [['static', 'DummyPsr16', 'resetCacheHandlers']]
    if method == 'register':
        scheme = rng.choice([hx('custom'), hx('custom2'), hx('mysql'), hx('')])
        cls = rng.choice([hx('SimplePie\\Cache\\File'), hx('NoSuchCacheClass'), hx('')])
        ops.append(['static', 'SpCache', 'register', scheme, cls])
        ops.append(['static', 'SpCache', 'get_handler', rng.choice([hx('custom://loc'), hx('custom2:loc'), hx('/tmp')]), hx('fn'), hx('spc')])
        ops.append(['static', 'DummyPsr16', 'resetCacheHandlers'])
        return {'ai_http': 1, 'ops': ops}
    if method == 'create':
        ops.append(['staticto', 'c', 'DummyPsr16', 'makeCache'])
        loc = rng.choice([hx('/tmp/sp'), hx('plain'), hx('unknown://x'), None])
        ops.append(['call', 'c', 'create', loc, rng.choice([hx('feed1'), hx('')]), rng.choice([hx('spc'), hx('spi')])])
        return {'ai_http': 1, 'ops': ops}
    # get_handler
    loc = rng.choice([hx('/tmp/sp'), hx('plain'), hx('unknown://x'), None])
    ops.append(['static', 'SpCache', 'get_handler', loc, rng.choice([hx('feed1'), hx('')]), rng.choice([hx('spc'), hx('spi'), 1])])
    return {'ai_http': 1, 'ops': ops}


def sp_cache_file_program(rng, method):
    files = {'cache/.keep': hx('')}
    loc = {'tmp_path': 'cache'} if rng.random() < .8 else {'tmp_path': 'missing_dir'}
    fname = rng.choice(['item1', 'item2', 'feed_a'])
    ext = rng.choice(['spc', 'spi'])
    ops = [['new', 'f', 'SpCacheFile', loc, hx(fname), hx(ext)]]
    if method == '__construct':
        if rng.random() < .2:
            ops = [['new', 'f', 'SpCacheFile', rng.choice([None, 123, hx('/a')]), rng.choice([hx('b'), None]), rng.choice([hx('spc'), 1, None])]]
        return {'ai_http': 1, 'files': files, 'ops': ops}
    if method == 'save':
        val = rng.choice([arr([('a', 1), ('b', 'hi')]), arr([]), hx('plain'), 42, True])
        ops.extend([['call', 'f', 'save', val], ['call', 'f', 'load'], ['call', 'f', 'unlink']])
    elif method == 'load':
        if rng.random() < .7:
            ops.append(['call', 'f', 'save', rng.choice([arr([('k', 'v')]), hx('hello'), 99])])
        ops.extend([['call', 'f', 'load'], ['call', 'f', 'unlink']])
    elif method == 'mtime':
        if rng.random() < .7:
            ops.append(['call', 'f', 'save', arr([('x', 1)])])
            ops.append(['static', 'DummyPsr16', 'setMtime', {'tmp_path': f'cache/{fname}.{ext}'}, 1700000000])
        ops.extend([['call', 'f', 'mtime'], ['call', 'f', 'unlink']])
    elif method == 'touch':
        ops.extend([['call', 'f', 'touch'], ['call', 'f', 'unlink']])
    elif method == 'unlink':
        if rng.random() < .6:
            ops.append(['call', 'f', 'save', arr([('x', 1)])])
        ops.extend([['call', 'f', 'unlink'], ['call', 'f', 'unlink']])
    return {'ai_http': 1, 'files': files, 'ops': ops}


def sp_name_filter_program(rng, method):
    cb = rng.choice([hx('strtolower'), hx('strtoupper'), hx('trim'), hx('strrev'), hx('base64_encode'),
                     hx('strlen'), hx('not_a_real_fn_xyz'), 123, None])
    ops = [['new', 'nf', 'SpCallableNameFilter', cb]]
    if method == 'filter':
        inp = rng.choice([hx('  Hello World!  '), hx('AbC123'), hx(''), 42, None])
        ops.append(['call', 'nf', 'filter', inp])
    return {'ai_http': 1, 'ops': ops}


def sp_base_data_cache_program(rng, method):
    files = {'cache/.keep': hx('')}
    loc = {'tmp_path': 'cache'} if rng.random() < .85 else {'tmp_path': 'no_such_dir'}
    ops = [['new', 'f', 'SpCacheFile', loc, hx('bdc'), hx('spc')],
           ['new', 'dc', 'SpBaseDataCache', {'ref': 'f'} if rng.random() < .9 else rng.choice([None, hx('bad')])]]
    if method == 'set_data':
        val = rng.choice([arr([('a', 1), ('b', 'x')]), arr([]), hx('bad'), None])
        ttl = rng.choice([None, 3600, 0, -10, hx('bad')])
        ops.extend([['call', 'dc', 'set_data', rng.choice([hx('k1'), None]), val, ttl],
                    ['call', 'dc', 'get_data', hx('k1'), hx('def')],
                    ['call', 'dc', 'delete_data', hx('k1')]])
    elif method == 'get_data':
        mode = rng.choice(['fresh', 'expired', 'no_exp', 'scalar', 'empty'])
        if mode == 'fresh':
            ops.append(['call', 'dc', 'set_data', hx('k1'), arr([('ok', True)]), 3600])
        elif mode == 'expired':
            ops.append(['call', 'dc', 'set_data', hx('k1'), arr([('old', 1)]), -60])
        elif mode == 'no_exp':
            ops.append(['call', 'f', 'save', arr([('raw', 1)])])
        elif mode == 'scalar':
            ops.append(['call', 'f', 'save', hx('not-an-array')])
        ops.extend([['call', 'dc', 'get_data', rng.choice([hx('k1'), None]), rng.choice([None, hx('fallback'), arr([('d', 1)])])],
                    ['call', 'dc', 'delete_data', hx('k1')]])
    elif method == 'delete_data':
        if rng.random() < .6:
            ops.append(['call', 'dc', 'set_data', hx('k1'), arr([('a', 1)]), 3600])
        ops.extend([['call', 'dc', 'delete_data', rng.choice([hx('k1'), None])],
                    ['call', 'dc', 'delete_data', hx('k1')]])
    return {'ai_http': 1, 'files': files, 'ops': ops}


def sp_psr16_program(rng, method):
    init = arr([('arr', arr([('x', 1)])), ('str', 'not-array'), ('num', 7), ('empty', arr([]))])
    ops = [['new', 'd', 'DummyPsr16', init],
           ['new', 'p', 'SpPsr16', {'ref': 'd'} if rng.random() < .9 else rng.choice([None, hx('bad')])]]
    if method == 'get_data':
        k = rng.choice([hx('arr'), hx('str'), hx('num'), hx('empty'), hx('missing'), None])
        default = rng.choice([None, hx('def'), arr([('x', 1)]), arr([])])
        ops.append(['call', 'p', 'get_data', k, default])
    elif method == 'set_data':
        k = rng.choice([hx('k1'), hx('arr'), None])
        val = rng.choice([arr([('v', 2)]), arr([]), hx('bad'), None])
        ttl = rng.choice([None, 60, 0, hx('bad')])
        ops.extend([['call', 'p', 'set_data', k, val, ttl],
                    ['call', 'p', 'get_data', hx('k1'), hx('def')]])
    elif method == 'delete_data':
        k = rng.choice([hx('arr'), hx('missing'), None])
        ops.extend([['call', 'p', 'delete_data', k],
                    ['call', 'p', 'get_data', hx('arr'), hx('gone')]])
    return {'ai_http': 1, 'ops': ops}


def sp_date_program(rng, method):
    w3c_samples = [
        '2024-01-15T12:34:56Z', '2024-01-15t12:34:56.789+02:30', '2024-01-15 12:34:56-05:00',
        '2024-01-15', '2024-01', '2024', '20240115T123456Z', '2024-01-15T12Z',
        '2024-01-15T12:34+0100', '2024-01-15\t08:09:10.5Z', '2024-01-15T12:34:56',
        'not-a-date', '', '99-01-01',
    ]
    rfc2822_samples = [
        'Mon, 15 Jan 2024 12:34:56 +0000', 'Wed, 02 Oct 2002 08:00:00 EST',
        '15 Jan 2024 12:34:56 -0500', 'Fri, 1 Jan 99 00:00 GMT',
        'Sun, 5 May 24 09:08:07 +0200 (CEST)', 'lundi, 15 janvier 2024 10:20:30 CET',
        'Montag, 15 März 2024 10:20:30 MEZ', 'Thu, 19 Nov 1981 08:52:00 UTC',
        'Mon, 15 Jan 2024 12:34:56 ZZZ', 'invalid date', '',
    ]
    rfc850_samples = [
        'Sunday, 06-Nov-94 08:49:37 GMT', 'Monday, 15-Jan-24 12:34:56 EST',
        'Friday, 1-May-50 00:00:00 UTC', 'Saturday, 31-Dec-49 23:59:59 PST',
        'Sunday, 06-Nov-1994 08:49:37 GMT', 'bad', '',
    ]
    asctime_samples = [
        'Sun Nov  6 08:49:37 1994', 'Mon Jan 15 12:34:56 2024',
        'Fri May 1 00:00:00 2020\n', 'Wed Oct 21 07:28:00 2015',
        'bad asctime', '',
    ]
    strtotime_samples = [
        '2024-01-15 12:34:56', '2024-01-15', '2024/03/20', '15 January 2024',
        'March 5, 2023', '@1700000000', 'Wed, 21 Oct 2015 07:28:00 GMT',
        'not a valid date string', '',
    ]
    comment_samples = [
        'Mon, 15 Jan 2024 (comment) 12:34:56 +0000',
        'a (outer (nested) still) b',
        'escaped \\(not comment\\) ok',
        'unclosed (comment here',
        'no comments at all',
        '',
    ]
    if method == '__construct':
        return {'ai_http': 1, 'ops': [['new', 'd', 'SpDate']]}
    if method == 'get':
        return {'ai_http': 1, 'ops': [['static', 'SpDate', 'get']]}
    ops = [['new', 'd', 'SpDate']]
    if method == 'add_callback':
        cb = rng.choice([hx('WprsDateCb::fixed'), hx('WprsDateCb::miss'), seq([hx('WprsDateCb'), hx('fixed')]), hx('not_a_callable'), 123, None])
        ops.append(['call', 'd', 'add_callback', cb])
        ops.append(['call', 'd', 'parse', rng.choice([hx('2024-01-15T12:00:00Z'), hx('unparseable')])])
    elif method == 'parse':
        if rng.random() < .25:
            ops.append(['call', 'd', 'add_callback', rng.choice([hx('WprsDateCb::fixed'), hx('WprsDateCb::miss')])])
        sample = rng.choice(w3c_samples + rfc2822_samples + rfc850_samples + asctime_samples + strtotime_samples)
        ops.append(['call', 'd', 'parse', hx(sample) if rng.random() < .92 else rng.choice([None, 123])])
    elif method == 'date_w3cdtf':
        sample = rng.choice(w3c_samples)
        ops.append(['call', 'd', 'date_w3cdtf', hx(sample) if rng.random() < .92 else rng.choice([None, 42])])
    elif method == 'remove_rfc2822_comments':
        sample = rng.choice(comment_samples)
        ops.append(['call', 'd', 'remove_rfc2822_comments', hx(sample) if rng.random() < .92 else rng.choice([None, 42])])
    elif method == 'date_rfc2822':
        sample = rng.choice(rfc2822_samples)
        ops.append(['call', 'd', 'date_rfc2822', hx(sample) if rng.random() < .92 else rng.choice([None, 42])])
    elif method == 'date_rfc850':
        sample = rng.choice(rfc850_samples)
        ops.append(['call', 'd', 'date_rfc850', hx(sample) if rng.random() < .92 else rng.choice([None, 42])])
    elif method == 'date_asctime':
        sample = rng.choice(asctime_samples)
        ops.append(['call', 'd', 'date_asctime', hx(sample) if rng.random() < .92 else rng.choice([None, 42])])
    elif method == 'date_strtotime':
        sample = rng.choice(strtotime_samples)
        ops.append(['call', 'd', 'date_strtotime', hx(sample) if rng.random() < .92 else rng.choice([None, 42])])
    return {'ai_http': 1, 'ops': ops}


def sp_decode_entities_program(rng, method):
    samples = [
        'Hello &amp; World &lt;tag&gt; &quot;hi&quot; &apos;ok&apos;',
        '&copy; &nbsp; &euro; &mdash; &hellip; &trade;',
        '&#65; &#x41; &#X42; &#128; &#x80; &#x93; &#13; &#0; &#99999999999999999999;',
        '&amp &lt &gt &copy &nbsp &unknown; & &; &#; &#x;',
        'a&Aacute;b&eacute;c&uuml;d&ntilde;e&alpha;f&Omega;g',
        'plain text without entities',
        '',
    ]
    s = hx(rng.choice(samples))
    if method == '__construct':
        arg = s if rng.random() < .9 else rng.choice([None, 123, arr([])])
        return {'ai_http': 1, 'ops': [['new', 'e', 'SpDecodeEntities', arg]]}
    ops = [['new', 'e', 'SpDecodeEntities', s]]
    if method == 'parse':
        ops.append(['call', 'e', 'parse'])
    elif method == 'consume':
        for _ in range(rng.randint(1, 5)):
            ops.append(['call', 'e', 'consume'])
    elif method == 'consume_range':
        ops.append(['call', 'e', 'consume_range', rng.choice([hx('Helo '), hx('0123456789'), hx('&amp;'), hx(''), None])])
    elif method == 'unconsume':
        ops.extend([['call', 'e', 'consume'], ['call', 'e', 'consume'], ['call', 'e', 'unconsume'], ['call', 'e', 'consume']])
    elif method == 'entity':
        ops.extend([['call', 'e', 'consume'], ['call', 'e', 'entity'], ['call', 'e', 'parse']])
    return {'ai_http': 1, 'ops': ops}


def sp_file_client_program(rng, method):
    files = {'feed.xml': hx('<rss version="2.0"><channel><title>Hi</title></channel></rss>'), 'empty.xml': hx('')}
    ops = [['new', 'reg', 'SpRegistry']]
    opts = rng.choice([arr([]), arr([('timeout', 5), ('redirects', 3), ('useragent', hx('CustomUA/1.0'))]), hx('bad')])
    if method == '__construct':
        reg_arg = {'ref': 'reg'} if rng.random() < .85 else rng.choice([None, hx('bad')])
        ops.append(['new', 'fc', 'SpFileClient', reg_arg, opts])
        return {'ai_http': 1, 'files': files, 'ops': ops}
    ops.append(['new', 'fc', 'SpFileClient', {'ref': 'reg'}, arr([('useragent', hx('TestUA/1.0'))])])
    m = rng.choice([hx('GET'), hx('GET'), hx('GET'), hx('POST'), hx('HEAD'), None])
    url = rng.choice([{'tmp_path': 'feed.xml'}, {'tmp_path': 'empty.xml'}, {'tmp_path': 'missing.xml'}])
    hdrs = rng.choice([arr([]), arr([('Accept', hx('application/xml'))]), hx('bad')])
    ops.append(['call', 'fc', 'request', m, url, hdrs])
    return {'ai_http': 1, 'files': files, 'ops': ops}


def sp_psr18_client_program(rng, method):
    files = {'local.xml': hx('<feed><title>Local</title></feed>')}
    r200 = {'psr_response': [200, arr([('Content-Type', seq([hx('application/xml')]))]), hx('<rss/>')]}
    r301 = {'psr_response': [301, arr([('Location', seq([hx('https://example.com/moved')]))]), hx('')]}
    r302 = {'psr_response': [302, arr([('Location', seq([hx('https://example.com/temp')]))]), hx('')]}
    r404 = {'psr_response': [404, arr([]), hx('not found')]}
    scenario = rng.choice(['ok', '301', '302', 'loop', 'throw', 'local_ok', 'local_miss', 'bad_method'])
    if scenario == 'ok':
        resps, throw_msg, req_m, req_url = seq([r200]), None, hx('GET'), hx('https://example.com/feed')
    elif scenario == '301':
        resps, throw_msg, req_m, req_url = seq([r301, r200]), None, hx('GET'), hx('https://example.com/old')
    elif scenario == '302':
        resps, throw_msg, req_m, req_url = seq([r302, r200]), None, hx('GET'), hx('https://example.com/start')
    elif scenario == 'loop':
        resps, throw_msg, req_m, req_url = seq([r301, r301, r301, r301, r301, r301, r200]), None, hx('GET'), hx('https://example.com/loop')
    elif scenario == 'throw':
        resps, throw_msg, req_m, req_url = seq([]), hx('network down'), hx('GET'), hx('https://example.com/fail')
    elif scenario == 'local_ok':
        resps, throw_msg, req_m, req_url = seq([]), None, hx('GET'), {'tmp_path': 'local.xml'}
    elif scenario == 'local_miss':
        resps, throw_msg, req_m, req_url = seq([]), None, hx('GET'), {'tmp_path': 'nope.xml'}
    else:
        resps, throw_msg, req_m, req_url = seq([r200]), None, rng.choice([hx('POST'), hx('PUT'), None]), hx('https://example.com/feed')
    ops = [
        ['new', 'hc', 'DummyHttpClient', resps, throw_msg],
        ['new', 'rf', 'DummyReqFactory'],
        ['new', 'uf', 'DummyUriFactory'],
    ]
    if method == '__construct':
        a0 = {'ref': 'hc'} if rng.random() < .85 else None
        a1 = {'ref': 'rf'} if rng.random() < .85 else hx('bad')
        a2 = {'ref': 'uf'} if rng.random() < .85 else 123
        ops.append(['new', 'c', 'SpPsr18Client', a0, a1, a2])
        return {'ai_http': 1, 'files': files, 'ops': ops}
    ops.append(['new', 'c', 'SpPsr18Client', {'ref': 'hc'}, {'ref': 'rf'}, {'ref': 'uf'}])
    if method in ('getHttpClient', 'getRequestFactory', 'getUriFactory'):
        ops.append(['call', 'c', method])
    elif method == 'request':
        hdrs = rng.choice([arr([]), arr([('Accept', hx('application/xml'))]), hx('bad')]) if rng.random() < .9 else hx('bad')
        ops.append(['call', 'c', 'request', req_m, req_url, hdrs])
    return {'ai_http': 1, 'files': files, 'ops': ops}


def sp_misc_program(rng, method):
    if method == 'parse_date':
        s = rng.choice(['2024-01-15T12:34:56Z', 'Mon, 15 Jan 2024 12:34:56 +0000',
                        'Sunday, 06-Nov-94 08:49:37 GMT', 'Sun Nov  6 08:49:37 1994',
                        '2024-03-01', 'invalid', ''])
        return {'ai_http': 1, 'ops': [['static', 'SpMisc', 'parse_date', hx(s) if rng.random() < .9 else None]]}
    if method == 'entities_decode':
        s = rng.choice(['&amp;&lt;&gt;', '&#65;&#x42;&copy;', 'plain', '&unknown;', ''])
        return {'ai_http': 1, 'ops': [['static', 'SpMisc', 'entities_decode', hx(s) if rng.random() < .9 else None]]}
    if method == 'silence_errors':
        return {'ai_http': 1, 'ops': [['static', 'SpMisc', 'silence_errors', rng.choice([2, 8, 1024, hx('bad')]), rng.choice([hx('msg'), hx(''), None])]]}
    # get_element
    tag = rng.choice(['link', 'a', 'img', 'meta', 'DIV', 'p'])
    html = rng.choice([
        '<link rel="alternate" type="application/rss+xml" href="https://example.com/feed?a=1&amp;b=2" />',
        '<a href=\'https://a.test\' title="Hi &amp; Bye">Click</a><a href=plain>Two</a>',
        '<IMG SRC="x.png" alt="pic"><img src="y.png" />',
        '<div class="x" disabled>Hello\nWorld</div>',
        '<meta name="generator" content="WP"><p>no close',
        'no tags here',
        '',
    ])
    return {'ai_http': 1, 'ops': [['static', 'SpMisc', 'get_element', hx(tag) if rng.random() < .92 else None, hx(html) if rng.random() < .92 else None]]}


def provider_registry_program(rng, method):
    ops = [['new', 'r', 'ProviderRegistry']]
    reg_a = rng.random() < .75
    reg_b = rng.random() < .5
    if method != 'registerProvider':
        if reg_a:
            ops.append(['call', 'r', 'registerProvider', hx('WprsTestProviderA')])
        if reg_b:
            ops.append(['call', 'r', 'registerProvider', hx('WprsTestProviderB')])

    prov_arg = lambda: rng.choice([
        hx('test-a'), hx('test-b'), hx('WprsTestProviderA'), hx('WprsTestProviderB'),
        hx('unknown'), hx(''), 123, None,
    ])

    if method == 'registerProvider':
        cls = rng.choice([
            hx('WprsTestProviderA'), hx('WprsTestProviderB'),
            hx('stdClass'), hx('NonExistentProviderClass'), hx(''), 123, None,
        ])
        ops.append(['call', 'r', 'registerProvider', cls])
        if rng.random() < .4:
            ops.append(['call', 'r', 'registerProvider', cls])
        ops.append(['call', 'r', 'getRegisteredProviderIds'])
    elif method == 'getRegisteredProviderIds':
        ops.append(['call', 'r', 'getRegisteredProviderIds'])
    elif method in ('hasProvider', 'getProviderClassName', 'getProviderId', 'isProviderConfigured'):
        ops.append(['call', 'r', method, prov_arg()])
    elif method in ('findModelsMetadataForSupport', 'findProviderModelsMetadataForSupport'):
        cap = rng.choice([None, 'text_generation', 'image_generation', 'video_generation'])
        caps = seq([{'ai_enum': ['WordPress\\AiClient\\Providers\\Models\\Enums\\CapabilityEnum', cap]}]) if cap else seq([])
        ropts = []
        if rng.random() < .4:
            opt_name = rng.choice(['temperature', 'maxTokens'])
            ops.append(['new', 'ro', 'RequiredOption', {'ai_enum': ['WordPress\\AiClient\\Providers\\Models\\Enums\\OptionEnum', opt_name]}, 0.5])
            ropts = [{'ref': 'ro'}]
        ops.append(['new', 'mr', 'ModelRequirements', caps, seq(ropts)])
        mr_arg = {'ref': 'mr'} if rng.random() < .9 else rng.choice([None, hx('bad')])
        if method == 'findModelsMetadataForSupport':
            ops.append(['call', 'r', 'findModelsMetadataForSupport', mr_arg])
        else:
            ops.append(['call', 'r', 'findProviderModelsMetadataForSupport', prov_arg(), mr_arg])
    elif method == 'getProviderModel':
        mid = rng.choice([hx('m-text'), hx('m-img'), hx('missing'), 123, None])
        if rng.random() < .4:
            ops.append(['new', 'mc', 'ModelConfig'])
            ops.append(['call', 'r', 'getProviderModel', prov_arg(), mid, {'ref': 'mc'}])
        elif rng.random() < .15:
            ops.append(['call', 'r', 'getProviderModel', prov_arg(), mid, hx('bad')])
        else:
            ops.append(['call', 'r', 'getProviderModel', prov_arg(), mid])
    elif method == 'bindModelDependencies':
        kind = rng.choice(['capable', 'dummy', 'bad'])
        if kind == 'capable':
            ops.append(['new', 'm', 'CapableModel', hx('m-text'), hx('test-a')])
            ops.append(['call', 'r', 'bindModelDependencies', {'ref': 'm'}])
        elif kind == 'dummy':
            ops.append(['new', 'm', 'DummyModel', hx('m-1')])
            ops.append(['call', 'r', 'bindModelDependencies', {'ref': 'm'}])
        else:
            ops.append(['call', 'r', 'bindModelDependencies', rng.choice([None, hx('bad')])])
    elif method == 'setHttpTransporter':
        if rng.random() < .8:
            ops.append(['new', 't', 'DummyTransporter'])
            ops.append(['call', 'r', 'setHttpTransporter', {'ref': 't'}])
        else:
            ops.append(['call', 'r', 'setHttpTransporter', rng.choice([None, hx('bad'), 42])])
    elif method == 'setProviderRequestAuthentication':
        ops.append(['new', 'auth', 'ApiKeyRequestAuthentication', hx('secret-key')])
        auth_arg = {'ref': 'auth'} if rng.random() < .85 else rng.choice([None, hx('bad')])
        ops.append(['call', 'r', 'setProviderRequestAuthentication', prov_arg(), auth_arg])
        ops.append(['call', 'r', 'getProviderRequestAuthentication', hx('test-a')])
    elif method == 'getProviderRequestAuthentication':
        if rng.random() < .45:
            ops.append(['new', 'auth', 'ApiKeyRequestAuthentication', hx('k-123')])
            ops.append(['call', 'r', 'setProviderRequestAuthentication', hx('test-a'), {'ref': 'auth'}])
        ops.append(['call', 'r', 'getProviderRequestAuthentication', prov_arg()])
    return {'ai_http': 1, 'ops': ops}


def ai_client_program(rng, method):
    ops = [['static', 'AiClientReset', 'reset']]
    if method == 'defaultRegistry':
        ops.append(['static', 'AiClient', 'defaultRegistry'])
        if rng.random() < .5:
            ops.append(['static', 'AiClient', 'defaultRegistry'])
    elif method in ('setEventDispatcher', 'getEventDispatcher'):
        if rng.random() < .6:
            ops.append(['new', 'd', 'DummyDispatcher'])
            arg = {'ref': 'd'} if rng.random() < .75 else rng.choice([None, hx('bad'), 123])
            ops.append(['static', 'AiClient', 'setEventDispatcher', arg])
        ops.append(['static', 'AiClient', 'getEventDispatcher'])
    elif method in ('setCache', 'getCache'):
        if rng.random() < .6:
            ops.append(['new', 'c', 'DummyAiCache'])
            arg = {'ref': 'c'} if rng.random() < .75 else rng.choice([None, hx('bad'), 123])
            ops.append(['static', 'AiClient', 'setCache', arg])
        ops.append(['static', 'AiClient', 'getCache'])
    elif method == 'isConfigured':
        kind = rng.choice(['avail_true', 'avail_false', 'str_unknown', 'bad_obj', 'bad_int', 'bad_null'])
        if kind == 'avail_true':
            ops.append(['new', 'a', 'DummyAvailability', True])
            ops.append(['static', 'AiClient', 'isConfigured', {'ref': 'a'}])
        elif kind == 'avail_false':
            ops.append(['new', 'a', 'DummyAvailability', False])
            ops.append(['static', 'AiClient', 'isConfigured', {'ref': 'a'}])
        elif kind == 'str_unknown':
            ops.append(['static', 'AiClient', 'isConfigured', rng.choice([hx('test-a'), hx('unknown'), hx('')])])
        elif kind == 'bad_obj':
            ops.append(['new', 'd', 'DummyDispatcher'])
            ops.append(['static', 'AiClient', 'isConfigured', {'ref': 'd'}])
        elif kind == 'bad_int':
            ops.append(['static', 'AiClient', 'isConfigured', 42])
        else:
            ops.append(['static', 'AiClient', 'isConfigured', None])
    elif method == 'prompt':
        if rng.random() < .4:
            ops.append(['new', 'd', 'DummyDispatcher'])
            ops.append(['static', 'AiClient', 'setEventDispatcher', {'ref': 'd'}])
        p = rng.choice([hx('Hello'), None, hx(''), 123])
        if rng.random() < .4:
            ops.append(['new', 'r', 'ProviderRegistry'])
            ops.append(['static', 'AiClient', 'prompt', p, {'ref': 'r'}])
        elif rng.random() < .15:
            ops.append(['static', 'AiClient', 'prompt', p, hx('bad')])
        else:
            ops.append(['static', 'AiClient', 'prompt', p])
    elif method == 'message':
        ops.append(['static', 'AiClient', 'message', rng.choice([hx('hi'), None, hx(''), 123, seq([])])])
    else:
        # generateResult, generateTextResult, generateImageResult,
        # convertTextToSpeechResult, generateSpeechResult, generateVideoResult
        p = rng.choice([hx('Hello world'), hx(''), None])
        mk = rng.choice(['capable', 'dummy', 'config', 'null', 'bad'])
        if mk == 'capable':
            ops.append(['new', 'm', 'CapableModel', hx('m-1'), hx('test-a')])
            m_arg = {'ref': 'm'}
        elif mk == 'dummy':
            ops.append(['new', 'm', 'DummyModel', hx('m-dummy')])
            m_arg = {'ref': 'm'}
        elif mk == 'config':
            ops.append(['new', 'mc', 'ModelConfig'])
            m_arg = {'ref': 'mc'}
        elif mk == 'null':
            m_arg = None
        else:
            m_arg = rng.choice([hx('bad'), 42])
        if rng.random() < .35:
            ops.append(['new', 'r', 'ProviderRegistry'])
            ops.append(['static', 'AiClient', method, p, m_arg, {'ref': 'r'}])
        elif rng.random() < .15:
            ops.append(['static', 'AiClient', method, p, m_arg, hx('bad')])
        else:
            ops.append(['static', 'AiClient', method, p, m_arg])
    return {'ai_http': 1, 'ops': ops}


def sp_source_program(rng, method):
    NS_ATOM10 = 'http://www.w3.org/2005/Atom'
    NS_ATOM03 = 'http://purl.org/atom/ns#'
    NS_RSS20 = ''
    NS_RSS10 = 'http://purl.org/rss/1.0/'
    NS_DC11 = 'http://purl.org/dc/elements/1.1/'
    NS_ITUNES = 'http://www.itunes.com/dtds/podcast-1.0.dtd'
    NS_GEO = 'http://www.w3.org/2003/01/geo/wgs84_pos#'
    NS_GEORSS = 'http://www.georss.org/georss'
    IANA = 'http://www.iana.org/assignments/relation/'

    def el(data='', attribs=None, child=None, xml_base=None):
        pairs = [('data', hx(data))]
        if attribs is not None:
            pairs.append(('attribs', arr([('', arr([(k, hx(v)) for k, v in attribs.items()]))])))
        else:
            pairs.append(('attribs', arr([('', arr([]))])))
        if child is not None:
            pairs.append(('child', child))
        if xml_base is not None:
            pairs.append(('xml_base', hx(xml_base)))
        return arr(pairs)

    base = rng.choice(['https://example.com/feed/', 'https://blog.test/rss/'])
    ops = [['new', 'item', 'DummySpItem', hx(base)], ['new', 'reg', 'SpRegistry']]

    # Build a rich random source data array
    variant = rng.choice(['atom10', 'atom03', 'rss20', 'dc11', 'geo', 'itunes', 'empty'])
    child_pairs = []
    extra_pairs = []
    if variant == 'atom10':
        t_type = rng.choice(['text', 'html', 'xhtml'])
        atom_tags = [
            ('title', seq([el('  Atom Source Title  ', {'type': t_type})])),
            ('subtitle', seq([el('Atom Subtitle', {'type': 'text'})])),
            ('rights', seq([el('Copyright 2026', {'type': 'text'})])),
            ('logo', seq([el('logo.png', xml_base='https://cdn.example.com/')])),
            ('category', seq([
                el('', {'term': 'tech', 'scheme': 'https://example.com/cat', 'label': 'Technology'}),
                el('', {'term': 'tech', 'scheme': 'https://example.com/cat', 'label': 'Technology'}),
                el('', {'term': 'rust'}),
            ])),
            ('author', seq([
                el('', child=arr([(NS_ATOM10, arr([
                    ('name', seq([el('Alice')])),
                    ('uri', seq([el('/alice')])),
                    ('email', seq([el('alice@example.com')])),
                ]))])),
                el('', child=arr([(NS_ATOM10, arr([('name', seq([el('Alice')])), ('uri', seq([el('/alice')])), ('email', seq([el('alice@example.com')]))]))])),
            ])),
            ('contributor', seq([
                el('', child=arr([(NS_ATOM10, arr([('name', seq([el('Bob')])), ('email', seq([el('bob@example.com')]))]))])),
            ])),
            ('link', seq([
                el('', {'href': '/page1', 'rel': 'alternate'}),
                el('', {'href': '/self', 'rel': 'self'}),
                el('', {'href': '/page1', 'rel': IANA + 'alternate'}),
            ])),
        ]
        child_pairs.append((NS_ATOM10, arr(atom_tags)))
        extra_pairs.append(('xml_lang', hx('en-US')))
    elif variant == 'atom03':
        child_pairs.append((NS_ATOM03, arr([
            ('title', seq([el('Atom 0.3 Title', {'mode': 'escaped'})])),
            ('tagline', seq([el('Atom 0.3 Tagline', {'mode': 'escaped'})])),
            ('copyright', seq([el('(c) 2005', {'mode': 'escaped'})])),
            ('author', seq([el('', child=arr([(NS_ATOM03, arr([('name', seq([el('Carol')])), ('url', seq([el('/carol')]))]))]))])),
            ('contributor', seq([el('', child=arr([(NS_ATOM03, arr([('name', seq([el('Dan')]))]))]))])),
            ('link', seq([el('', {'href': '/a03'})])),
        ])))
    elif variant == 'rss20':
        child_pairs.append((NS_RSS20, arr([
            ('title', seq([el('RSS 2.0 Title')])),
            ('description', seq([el('RSS 2.0 Desc')])),
            ('copyright', seq([el('RSS Copy')])),
            ('language', seq([el('fr-FR')])),
            ('category', seq([el('News', {'domain': 'https://example.com/d'}), el('News', {'domain': 'https://example.com/d'})])),
            ('link', seq([el('https://example.com/rss-link')])),
        ])))
    elif variant == 'dc11':
        child_pairs.append((NS_DC11, arr([
            ('title', seq([el('DC Title')])),
            ('description', seq([el('DC Desc')])),
            ('rights', seq([el('DC Rights')])),
            ('language', seq([el('de')])),
            ('subject', seq([el('Science')])),
            ('creator', seq([el('Eve')])),
        ])))
    elif variant == 'geo':
        if rng.random() < .5:
            child_pairs.append((NS_GEO, arr([
                ('lat', seq([el('37.7749')])),
                ('long', seq([el('-122.4194')])),
            ])))
        else:
            pt = rng.choice(['40.7128 -74.0060', 'invalid', '10 20', '-33.8688 151.2093'])
            child_pairs.append((NS_GEORSS, arr([('point', seq([el(pt)]))])))
    elif variant == 'itunes':
        child_pairs.append((NS_ITUNES, arr([
            ('summary', seq([el('Podcast Summary')])),
            ('author', seq([el('Host Name')])),
            ('image', seq([el('', {'href': 'cover.jpg'})])),
        ])))
        child_pairs.append((NS_RSS10, arr([('title', seq([el('RSS10 Title')])), ('link', seq([el('/r10')]))])))

    data_pairs = [('child', arr(child_pairs))] + extra_pairs
    data_val = arr(data_pairs)

    if method == '__construct':
        a0 = {'ref': 'item'} if rng.random() < .85 else rng.choice([None, hx('bad')])
        a1 = data_val if rng.random() < .85 else rng.choice([None, hx('bad')])
        ops.append(['new', 's', 'SpSource', a0, a1])
        return {'ai_http': 1, 'ops': ops}

    ops.append(['new', 's', 'SpSource', {'ref': 'item'}, data_val])
    ops.append(['call', 's', 'set_registry', {'ref': 'reg'}])
    if method == 'set_registry':
        ops.append(['call', 's', 'set_registry', {'ref': 'reg'} if rng.random() < .75 else rng.choice([None, hx('bad')])])
    elif method == 'get_source_tags':
        ns = rng.choice([hx(NS_ATOM10), hx(NS_RSS20), hx(NS_DC11), hx('missing'), None])
        tag = rng.choice([hx('title'), hx('link'), hx('missing'), None])
        ops.append(['call', 's', 'get_source_tags', ns, tag])
    elif method == 'get_base':
        arg = rng.choice([arr([]), arr([('xml_base', hx('https://sub.example.com/'))]), hx('bad')])
        ops.append(['call', 's', 'get_base', arg])
    elif method == 'sanitize':
        ops.append(['call', 's', 'sanitize', rng.choice([hx('  hello  '), hx('/rel'), None]), rng.choice([1, 2, 16, 32]), rng.choice([hx(''), hx('https://other.test/')])])
    elif method in ('get_category', 'get_author', 'get_contributor'):
        ops.append(['call', 's', method, rng.choice([0, 1, 5, -1, hx('bad')])])
    elif method == 'get_link':
        ops.append(['call', 's', 'get_link', rng.choice([0, 1, 5]), rng.choice([hx('alternate'), hx('self'), hx(IANA + 'alternate'), hx('missing')])])
    elif method == 'get_links':
        ops.append(['call', 's', 'get_links', rng.choice([hx('alternate'), hx('self'), hx(IANA + 'alternate'), hx('missing'), None])])
    else:
        ops.append(['call', 's', method])
    return {'ai_http': 1, 'ops': ops}


def sp_parser_program(rng, method):
    ops = [['new', 'p', 'SpParser'], ['new', 'reg', 'SpRegistry']]
    if method == 'set_registry':
        ops.append(['call', 'p', 'set_registry', {'ref': 'reg'} if rng.random() < .8 else rng.choice([None, hx('bad')])])
        return {'ai_http': 1, 'ops': ops}
    ops.append(['call', 'p', 'set_registry', {'ref': 'reg'}])

    xml_samples = [
        '<rss version="2.0"><channel><title>Hello &amp; World</title><item><title>Post &copy; 1</title></item></channel></rss>',
        '<?xml version="1.0" encoding="UTF-8"?><feed xmlns="http://www.w3.org/2005/Atom" xml:base="https://example.com/base/" xml:lang="en"><title type="text">Atom Title</title><entry><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p class="a">Hi &amp; <br/>Bye</p></div></content></entry></feed>',
        '\xef\xbb\xbf<rss><channel><title>BOM Feed</title><description><![CDATA[<b>Raw</b>]]></description></channel></rss>',
        '<!DOCTYPE rss><rss><channel><title>A&nbsp;B</title></channel></rss>',
        '<rss xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:media="http://search.yahoo.com/mrss"><channel><dc:creator>Bob</dc:creator><media:title>Vid</media:title></channel></rss>',
        '<?xml version="1.0" encoding="US-ASCII"?><root><!-- comment --><a k="v"/>text</root>',
        '<rss><channel><title>Unclosed</channel></rss>',
        '<?xml version="bad"?><root/>',
        '',
    ]

    if method == 'split_ns':
        s = rng.choice([
            hx('http://www.w3.org/2005/Atom title'),
            hx('http://www.itunes.com/dtds/podcast-1.0.dtd author'),
            hx('HTTP://WWW.ITUNES.COM/DTDS/PODCAST-1.0.DTD author'),
            hx('http://search.yahoo.com/mrss content'),
            hx('http://video.search.yahoo.com/mrss/ thumbnail'),
            hx('http://www.rssboard.org/media-rss title'),
            hx('plain_tag'),
            hx(' leading_space'),
            hx(''),
            None,
        ])
        ops.append(['call', 'p', 'split_ns', s])
        return {'ai_http': 1, 'ops': ops}

    if method in ('tag_open', 'cdata', 'tag_close'):
        ops.append(['call', 'p', 'tag_open', None, hx('http://www.w3.org/2005/Atom feed'), arr([('http://www.w3.org/XML/1998/namespace lang', hx('en')), ('http://www.w3.org/XML/1998/namespace base', hx('https://example.com/a/'))])])
        ops.append(['call', 'p', 'tag_open', None, hx('http://www.w3.org/2005/Atom title'), arr([('type', hx('xhtml'))])])
        ops.append(['call', 'p', 'tag_open', None, hx('http://www.w3.org/1999/xhtml div'), arr([('class', hx('x"y'))])])
        ops.append(['call', 'p', 'cdata', None, hx("Hello 'world' & <ok>")])
        ops.append(['call', 'p', 'tag_close', None, hx('http://www.w3.org/1999/xhtml div')])
        ops.append(['call', 'p', 'tag_close', None, hx('http://www.w3.org/2005/Atom title')])
        ops.append(['call', 'p', 'tag_close', None, hx('http://www.w3.org/2005/Atom feed')])
        ops.append(['call', 'p', 'get_data'])
        return {'ai_http': 1, 'ops': ops}

    doc = rng.choice(xml_samples)
    enc = rng.choice(['UTF-8', 'US-ASCII', 'ISO-8859-1'])
    ops.append(['call', 'p', 'parse', hx(doc), hx(enc)])
    if method == 'parse':
        ops.append(['call', 'p', 'get_data'])
    elif method in ('get_error_code', 'get_error_string', 'get_current_line', 'get_current_column', 'get_current_byte', 'get_data'):
        ops.append(['call', 'p', method])
    return {'ai_http': 1, 'ops': ops}


def sp_item_program(rng, method):
    NS_ATOM10 = 'http://www.w3.org/2005/Atom'
    NS_ATOM03 = 'http://purl.org/atom/ns#'
    NS_RSS20 = ''
    NS_RSS10 = 'http://purl.org/rss/1.0/'
    NS_CONTENT = 'http://purl.org/rss/1.0/modules/content/'
    NS_DC11 = 'http://purl.org/dc/elements/1.1/'
    NS_ITUNES = 'http://www.itunes.com/dtds/podcast-1.0.dtd'
    NS_MEDIA = 'http://search.yahoo.com/mrss/'
    NS_GEO = 'http://www.w3.org/2003/01/geo/wgs84_pos#'
    NS_GEORSS = 'http://www.georss.org/georss'
    NS_RDF = 'http://www.w3.org/1999/02/22-rdf-syntax-ns#'
    IANA = 'http://www.iana.org/assignments/relation/'

    def el(data='', attribs=None, child=None, xml_base=None, xml_base_explicit=False):
        pairs = [('data', hx(data))]
        if attribs is not None:
            pairs.append(('attribs', arr([('', arr([(k, hx(v)) for k, v in attribs.items()]))])))
        else:
            pairs.append(('attribs', arr([('', arr([]))])))
        if child is not None:
            pairs.append(('child', child))
        if xml_base is not None:
            pairs.append(('xml_base', hx(xml_base)))
            pairs.append(('xml_base_explicit', xml_base_explicit))
        return arr(pairs)

    base = rng.choice(['https://example.com/feed/', 'https://blog.test/rss/'])
    ops = [['new', 'feed', 'DummySpFeed', hx(base)], ['new', 'reg', 'SpRegistry']]

    variant = rng.choice(['atom10', 'atom03', 'rss20', 'dc11', 'geo', 'media', 'empty'])
    child_pairs = []
    extra_pairs = []
    if variant == 'atom10':
        src_el = el('', child=arr([(NS_ATOM10, arr([
            ('title', seq([el('Origin Feed')])),
            ('author', seq([el('', child=arr([(NS_ATOM10, arr([('name', seq([el('SrcAuthor')]))]))]))])),
        ]))]))
        child_pairs.append((NS_ATOM10, arr([
            ('id', seq([el('urn:uuid:1234-5678')])),
            ('title', seq([el('Atom Item Title', {'type': 'text'})])),
            ('summary', seq([el('Atom Summary', {'type': 'text'})])),
            ('content', seq([el('<p>Full Atom Content</p>', {'type': 'html'})])),
            ('rights', seq([el('CC-BY 4.0', {'type': 'text'})])),
            ('published', seq([el('2024-06-15T10:30:00Z')])),
            ('updated', seq([el('2024-06-16T12:00:00Z')])),
            ('category', seq([
                el('', {'term': 'rust', 'scheme': 'https://example.com/t', 'label': 'Rust'}),
                el('', {'term': 'rust', 'scheme': 'https://example.com/t', 'label': 'Rust'}),
            ])),
            ('author', seq([
                el('', child=arr([(NS_ATOM10, arr([
                    ('name', seq([el('Alice')])),
                    ('uri', seq([el('/alice')])),
                    ('email', seq([el('alice@example.com')])),
                ]))])),
            ])),
            ('contributor', seq([
                el('', child=arr([(NS_ATOM10, arr([('name', seq([el('Bob')]))]))])),
            ])),
            ('link', seq([
                el('', {'href': '/post-1', 'rel': 'alternate'}),
                el('', {'href': '/ep1.mp3', 'rel': 'enclosure', 'type': 'audio/mpeg', 'length': '4096', 'title': 'Episode 1'}),
            ])),
            ('source', seq([src_el])),
        ])))
    elif variant == 'atom03':
        child_pairs.append((NS_ATOM03, arr([
            ('id', seq([el('tag:example.com,2024:1')])),
            ('title', seq([el('Atom 0.3 Title', {'mode': 'escaped'})])),
            ('summary', seq([el('A03 Summary', {'mode': 'escaped'})])),
            ('issued', seq([el('2024-01-20T08:00:00Z')])),
            ('author', seq([el('', child=arr([(NS_ATOM03, arr([('name', seq([el('Carol')])), ('url', seq([el('/carol')]))]))]))])),
            ('contributor', seq([el('', child=arr([(NS_ATOM03, arr([('name', seq([el('Dan')]))]))]))])),
            ('link', seq([
                el('', {'href': '/a03-post'}),
                el('', {'href': '/a03.mp3', 'rel': 'enclosure', 'type': 'audio/mpeg', 'length': '1024'}),
            ])),
        ])))
    elif variant == 'rss20':
        child_pairs.append((NS_RSS20, arr([
            ('title', seq([el('RSS Item Title')])),
            ('description', seq([el('RSS Item Desc')])),
            ('guid', seq([el('https://example.com/guid-1', {'isPermaLink': 'true'})])),
            ('link', seq([el('https://example.com/rss-item')])),
            ('pubDate', seq([el('Mon, 15 Jan 2024 12:34:56 +0000')])),
            ('author', seq([el('writer@example.com')])),
            ('category', seq([el('Tech', {'domain': 'https://example.com/cat'})])),
            ('enclosure', seq([el('', {'url': 'https://example.com/media.mp3', 'type': 'audio/mpeg', 'length': '2048'})])),
        ])))
        child_pairs.append((NS_CONTENT, arr([('encoded', seq([el('<p>Encoded HTML</p>')]))])))
    elif variant == 'dc11':
        child_pairs.append((NS_DC11, arr([
            ('title', seq([el('DC Item')])),
            ('description', seq([el('DC Desc')])),
            ('rights', seq([el('DC Rights')])),
            ('date', seq([el('2023-11-05T00:00:00Z')])),
            ('subject', seq([el('Physics')])),
            ('creator', seq([el('Eve')])),
        ])))
        extra_pairs.append(('attribs', arr([(NS_RDF, arr([('about', hx('https://example.com/rdf/1'))]))])))
    elif variant == 'geo':
        if rng.random() < .5:
            child_pairs.append((NS_GEO, arr([('lat', seq([el('51.5074')])), ('lon', seq([el('-0.1278')]))])))
        else:
            pt = rng.choice(['35.6762 139.6503', 'bad', '-33.8688 151.2093'])
            child_pairs.append((NS_GEORSS, arr([('point', seq([el(pt)]))])))
    elif variant == 'media':
        child_pairs.append((NS_MEDIA, arr([
            ('thumbnail', seq([el('', {'url': '/thumb.jpg', 'width': '120', 'height': '90'})])),
        ])))
        child_pairs.append((NS_ITUNES, arr([('summary', seq([el('Show notes')])), ('author', seq([el('Podcaster')]))])))
        child_pairs.append((NS_RSS10, arr([('title', seq([el('RSS10 Item')])), ('link', seq([el('/r10')]))])))

    data_val = arr([('child', arr(child_pairs))] + extra_pairs)

    if method == '__construct':
        a0 = {'ref': 'feed'} if rng.random() < .85 else rng.choice([None, hx('bad')])
        a1 = data_val if rng.random() < .85 else rng.choice([None, hx('bad')])
        ops.append(['new', 'it', 'SpItem', a0, a1])
        return {'ai_http': 1, 'ops': ops}

    ops.append(['new', 'it', 'SpItem', {'ref': 'feed'}, data_val])
    ops.append(['call', 'it', 'set_registry', {'ref': 'reg'}])
    if method == 'set_registry':
        ops.append(['call', 'it', 'set_registry', {'ref': 'reg'} if rng.random() < .8 else rng.choice([None, hx('bad')])])
    elif method == 'set_sanitize':
        if rng.random() < .8:
            ops.append(['new', 'san', 'SpSanitize'])
            ops.append(['call', 'it', 'set_sanitize', {'ref': 'san'}])
        else:
            ops.append(['call', 'it', 'set_sanitize', rng.choice([None, hx('bad')])])
    elif method == 'get_item_tags':
        ops.append(['call', 'it', 'get_item_tags', rng.choice([hx(NS_ATOM10), hx(NS_RSS20), hx('missing'), None]), rng.choice([hx('title'), hx('link'), None])])
    elif method == 'get_base':
        arg = rng.choice([arr([]), arr([('xml_base', hx('https://sub.example.com/')), ('xml_base_explicit', True)]), hx('bad')])
        ops.append(['call', 'it', 'get_base', arg])
    elif method == 'sanitize':
        ops.append(['call', 'it', 'sanitize', rng.choice([hx('  hi  '), hx('/rel'), None]), rng.choice([1, 2, 16, hx('bad')]), rng.choice([hx(''), hx('https://x.test/')])])
    elif method == 'get_id':
        ops.append(['call', 'it', 'get_id', rng.choice([False, True, None]), rng.choice([hx('md5'), hx('sha1'), False, hx('nonexistent_fn_xyz')])])
    elif method in ('get_description', 'get_content'):
        ops.append(['call', 'it', method, rng.choice([False, True, None])])
    elif method in ('get_category', 'get_author', 'get_contributor', 'get_enclosure'):
        ops.append(['call', 'it', method, rng.choice([0, 1, 5, hx('bad')])])
    elif method in ('get_date', 'get_updated_date', 'get_gmdate', 'get_updated_gmdate'):
        ops.append(['call', 'it', method, rng.choice([hx('Y-m-d H:i:s'), hx('U'), hx(''), hx('j F Y, g:i a'), None])])
    elif method == 'get_local_date':
        ops.append(['call', 'it', method, rng.choice([hx('%Y-%m-%d %H:%M:%S'), hx('%F'), hx(''), None])])
    elif method == 'get_link':
        ops.append(['call', 'it', 'get_link', rng.choice([0, 1, 5]), rng.choice([hx('alternate'), hx('enclosure'), hx(IANA + 'alternate'), hx('missing')])])
    elif method == 'get_links':
        ops.append(['call', 'it', 'get_links', rng.choice([hx('alternate'), hx('enclosure'), hx(IANA + 'alternate'), None])])
    else:
        ops.append(['call', 'it', method])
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
    'RequiredOption': required_option_program,
    'SupportedOption': supported_option_program,
    'ModelMetadata': model_metadata_program,
    'ProviderMetadata': provider_metadata_program,
    'ProviderModelsMetadata': provider_models_program,
    'TokenUsage': token_usage_program,
    'MessagePart': message_part_program,
    'Message': message_program,
    'ModelMessage': model_message_program,
    'UserMessage': user_message_program,
    'Candidate': candidate_program,
    'GenerativeAiResult': gen_result_program,
    'GenerativeAiOperation': gen_op_program,
    'ModelRequirements': model_req_program,
    'MessageBuilder': msg_builder_program,
    'PromptBuilder': pb_program,
    'RawTextResponse': raw_text_program,
    'SpRegistry': sp_registry_program,
    'SpSanitize': sp_sanitize_program,
    'SpFile': sp_file_program,
    'Psr7Response': psr7_response_program,
    'SpCache': sp_cache_program,
    'SpCacheFile': sp_cache_file_program,
    'SpCallableNameFilter': sp_name_filter_program,
    'SpBaseDataCache': sp_base_data_cache_program,
    'SpPsr16': sp_psr16_program,
    'SpDate': sp_date_program,
    'SpDecodeEntities': sp_decode_entities_program,
    'SpFileClient': sp_file_client_program,
    'SpPsr18Client': sp_psr18_client_program,
    'SpMisc': sp_misc_program,
    'SpSource': sp_source_program,
    'SpParser': sp_parser_program,
    'SpItem': sp_item_program,
    'ProviderRegistry': provider_registry_program,
    'AiClient': ai_client_program,
    'BeforeGenerateResultEvent': before_event_program,
    'AfterGenerateResultEvent': after_event_program,
}
